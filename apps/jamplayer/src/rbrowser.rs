//! Radio-Browser im Hauptprogramm (Y3b): der gemeinsame API-Client, der Logo-Speicher und
//! das Verzeichnis der aus dem Browser gestarteten Sender.
//!
//! Wird ein Sender aus dem Browser (oder als Favorit) gespielt, merkt sich das Verzeichnis
//! Name und Logo-Adresse zur Abspieladresse. Hauptfenster, Infobox und MPRIS zeigen dann das
//! Logo als Cover-Ersatz, sobald es im Plattenspeicher liegt (geladen wird im Hintergrund).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use jam_net::logos::{self, LogoCache, LogoKind};
use jam_net::radiobrowser::{Discovery, RadioBrowser, Station};
use jam_net::Client;
use jam_render::{ScaledImage, Surface};
use jam_session::settings::RadioFavorite;

static BROWSER: Mutex<Option<Arc<RadioBrowser>>> = Mutex::new(None);
static CACHE: OnceLock<Option<LogoCache>> = OnceLock::new();
/// Abspieladresse → Logo-Adresse
static KNOWN: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
/// Logo-Adresse → Bild und Datei für MPRIS (`None` = nicht lesbar)
type Logo = Option<(Arc<ScaledImage>, PathBuf)>;
static LOGOS: OnceLock<Mutex<HashMap<String, Logo>>> = OnceLock::new();

/// Der Client (Serverwahl laut Doku bzw. `JAMPLAYER_RADIOBROWSER`).
pub fn browser() -> Arc<RadioBrowser> {
    BROWSER
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_or_insert_with(|| Arc::new(RadioBrowser::new(Client::new(), Discovery::from_env())))
        .clone()
}

/// Client ersetzen (Tests: eigene Attrappe).
#[cfg(test)]
pub fn set_browser(b: RadioBrowser) {
    *BROWSER.lock().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(b));
}

/// Logo-Speicher (`None` ohne Cache-Ordner).
pub fn cache() -> Option<&'static LogoCache> {
    CACHE
        .get_or_init(|| logos::default_dir().map(|d| LogoCache::new(d, logos::DEFAULT_LIMIT)))
        .as_ref()
}

fn known() -> std::sync::MutexGuard<'static, HashMap<String, String>> {
    KNOWN
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

fn logos_map() -> std::sync::MutexGuard<'static, HashMap<String, Logo>> {
    LOGOS
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

/// Sender merken (Abspieladresse → Logo).
pub fn register(play_url: &str, favicon: &str) {
    if !favicon.trim().is_empty() {
        known().insert(play_url.trim().to_owned(), favicon.trim().to_owned());
    }
}

/// Favoriten merken (beim Start: Logos auch für Einträge der Playlist „Radio“).
pub fn register_favorites(favs: &[RadioFavorite]) {
    for f in favs {
        register(&f.url, &f.favicon);
    }
}

/// Logo zur Logo-Adresse aus dem Plattenspeicher (einmal gelesen, dann im Speicher).
pub fn logo(favicon: &str) -> Option<Arc<ScaledImage>> {
    logo_entry(favicon).map(|l| l.0)
}

fn logo_entry(favicon: &str) -> Option<(Arc<ScaledImage>, PathBuf)> {
    let fav = favicon.trim();
    if fav.is_empty() {
        return None;
    }
    if let Some(e) = logos_map().get(fav) {
        return e.clone();
    }
    // noch nicht geladen: nichts merken, damit ein späterer Download zählt
    let file = cache()?.cached(fav)?;
    let e = load_logo(&file);
    logos_map().insert(fav.to_owned(), e.clone());
    e
}

/// Logo-Datei gelesen und als Bild bereit (für MPRIS ein PNG bzw. JPEG).
fn load_logo(file: &Path) -> Logo {
    let data = std::fs::read(file).ok()?;
    let img = decode_logo(&data)?;
    let art = match logos::sniff(&data) {
        Some(LogoKind::Ico) => {
            let png = file.with_extension("png");
            crate::covers::write_png(&png, &img).ok()?;
            png
        }
        _ => file.to_path_buf(),
    };
    Some((Arc::new(ScaledImage::new(img)), art))
}

/// Logo nach dem Laden im Hintergrund übernehmen; `true`, wenn es lesbar ist.
pub fn logo_loaded(favicon: &str, file: &Path) -> bool {
    let e = load_logo(file);
    let ok = e.is_some();
    logos_map().insert(favicon.trim().to_owned(), e);
    ok
}

/// Logo des laufenden Senders (Cover-Ersatz).
pub fn stream_logo(play_url: &Path) -> Option<Arc<ScaledImage>> {
    let fav = known().get(play_url.to_str()?.trim()).cloned()?;
    logo(&fav)
}

/// Logo-Datei des laufenden Senders (`mpris:artUrl`).
pub fn stream_logo_file(play_url: &Path) -> Option<PathBuf> {
    let fav = known().get(play_url.to_str()?.trim()).cloned()?;
    logo_entry(&fav).map(|l| l.1)
}

/// Favorit zu einem Sender.
pub fn favorite_of(s: &Station) -> RadioFavorite {
    RadioFavorite {
        uuid: s.stationuuid.clone(),
        name: s.name.clone(),
        url: s.play_url().to_owned(),
        favicon: s.favicon.trim().to_owned(),
        countrycode: s.countrycode.clone(),
        codec: s.codec.clone(),
        bitrate: s.bitrate,
        tags: s.tags.clone(),
    }
}

/// Sender zu einem Favoriten (Anzeige ohne Netz).
pub fn station_of(f: &RadioFavorite) -> Station {
    Station {
        stationuuid: f.uuid.clone(),
        name: f.name.clone(),
        url: f.url.clone(),
        url_resolved: f.url.clone(),
        codec: f.codec.clone(),
        bitrate: f.bitrate,
        favicon: f.favicon.clone(),
        tags: f.tags.clone(),
        countrycode: f.countrycode.clone(),
        lastcheckok: true,
        ..Station::default()
    }
}

/// Bild aus PNG, JPEG oder ICO.
pub fn decode_logo(data: &[u8]) -> Option<Surface> {
    match logos::sniff(data)? {
        LogoKind::Ico => decode_ico(data),
        _ => crate::covers::decode_image(data),
    }
}

fn le16(d: &[u8], i: usize) -> Option<u32> {
    Some(u32::from(u16::from_le_bytes([*d.get(i)?, *d.get(i + 1)?])))
}

fn le32(d: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(i..i + 4)?.try_into().ok()?))
}

/// ICO: größtes Bild; PNG darin oder unkomprimiertes BMP mit 32 bzw. 24 Bit.
pub fn decode_ico(d: &[u8]) -> Option<Surface> {
    let n = le16(d, 4)? as usize;
    let mut best: Option<(u32, usize, usize)> = None;
    for k in 0..n.min(64) {
        let e = 6 + 16 * k;
        let w = match *d.get(e)? {
            0 => 256,
            v => u32::from(v),
        };
        let h = match *d.get(e + 1)? {
            0 => 256,
            v => u32::from(v),
        };
        let (size, off) = (le32(d, e + 8)? as usize, le32(d, e + 12)? as usize);
        if off.checked_add(size)? <= d.len() && best.is_none_or(|b| w * h > b.0) {
            best = Some((w * h, off, size));
        }
    }
    let (_, off, size) = best?;
    let img = &d[off..off + size];
    if img.starts_with(b"\x89PNG") {
        return crate::covers::decode_image(img);
    }
    let hdr = le32(img, 0)? as usize;
    let w = le32(img, 4)? as i32;
    let h2 = le32(img, 8)? as i32;
    let bpp = le16(img, 14)?;
    let comp = le32(img, 16)?;
    let (w, h) = (w.unsigned_abs(), (h2.unsigned_abs() / 2));
    if comp != 0 || w == 0 || h == 0 || w > 256 || h > 256 || !(bpp == 32 || bpp == 24) {
        return None;
    }
    let stride = (w * bpp / 8).div_ceil(4) * 4;
    let mask_stride = w.div_ceil(32) * 4;
    let px = hdr;
    let mask = px + (stride * h) as usize;
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    let mut any_alpha = false;
    for y in 0..h {
        let src_row = px + ((h - 1 - y) * stride) as usize;
        let mrow = mask + ((h - 1 - y) * mask_stride) as usize;
        for x in 0..w {
            let o = (y * w + x) as usize * 4;
            let s = src_row + (x * bpp / 8) as usize;
            let p = img.get(s..s + (bpp / 8) as usize)?;
            let a = if bpp == 32 {
                any_alpha |= p[3] != 0;
                p[3]
            } else {
                let bit = img
                    .get(mrow + (x / 8) as usize)
                    .map_or(0, |b| b >> (7 - x % 8) & 1);
                if bit == 1 {
                    0
                } else {
                    255
                }
            };
            rgba[o..o + 4].copy_from_slice(&[p[2], p[1], p[0], a]);
        }
    }
    if bpp == 32 && !any_alpha {
        for p in rgba.as_chunks_mut::<4>().0 {
            p[3] = 255;
        }
    }
    Surface::from_rgba(w, h, &rgba)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// ICO mit einem 2×2-BMP (32 Bit, rot/grün/blau/weiß).
    pub(crate) fn ico() -> Vec<u8> {
        let mut bmp = Vec::new();
        bmp.extend_from_slice(&40u32.to_le_bytes());
        bmp.extend_from_slice(&2u32.to_le_bytes());
        bmp.extend_from_slice(&4u32.to_le_bytes());
        bmp.extend_from_slice(&1u16.to_le_bytes());
        bmp.extend_from_slice(&32u16.to_le_bytes());
        bmp.extend_from_slice(&[0u8; 24]);
        // unten: blau, weiß; oben: rot, grün (BGRA)
        for p in [
            [255, 0, 0, 255],
            [255, 255, 255, 255],
            [0, 0, 255, 255],
            [0, 255, 0, 255],
        ] {
            bmp.extend_from_slice(&p);
        }
        bmp.extend_from_slice(&[0u8; 8]);
        let mut d = vec![0, 0, 1, 0, 1, 0, 2, 2, 0, 0, 1, 0, 32, 0];
        d.extend_from_slice(&(bmp.len() as u32).to_le_bytes());
        d.extend_from_slice(&22u32.to_le_bytes());
        d.extend(bmp);
        d
    }

    #[test]
    fn decode_ico_bmp_and_png() {
        let s = decode_ico(&ico()).unwrap();
        assert_eq!((s.width(), s.height()), (2, 2));
        let rgba = s.to_rgba();
        assert_eq!(&rgba[0..4], &[255, 0, 0, 255]);
        assert_eq!(&rgba[4..8], &[0, 255, 0, 255]);
        assert_eq!(&rgba[8..12], &[0, 0, 255, 255]);
        assert!(decode_logo(&ico()).is_some());
        assert!(decode_logo(b"<svg/>").is_none());
        // PNG im ICO
        let png = crate::covers::tests::png(3, 3, [1, 2, 3]);
        let mut d = vec![0, 0, 1, 0, 1, 0, 3, 3, 0, 0, 1, 0, 32, 0];
        d.extend_from_slice(&(png.len() as u32).to_le_bytes());
        d.extend_from_slice(&22u32.to_le_bytes());
        d.extend(png);
        assert_eq!(decode_ico(&d).unwrap().width(), 3);
        // kaputt: kein Absturz
        assert!(decode_ico(&d[..30]).is_none());
    }

    #[test]
    fn favorites_and_stations() {
        let st = Station {
            stationuuid: "u".into(),
            name: "N".into(),
            url: "http://h/a.pls".into(),
            url_resolved: "http://h/a".into(),
            favicon: " http://h/logo.png ".into(),
            bitrate: 96,
            ..Station::default()
        };
        let f = favorite_of(&st);
        assert_eq!(f.url, "http://h/a");
        assert_eq!(f.favicon, "http://h/logo.png");
        let back = station_of(&f);
        assert_eq!(back.play_url(), "http://h/a");
        assert_eq!(back.bitrate, 96);
    }
}
