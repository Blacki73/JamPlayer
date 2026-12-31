//! 2D-Rendering ohne Fenster: PARGB-Bildpuffer, „source over“, Bilder in Rechtecke zeichnen
//! (Strecken, Kacheln, Zentrieren, 9-Slice, Tile Areas), Beschneiden, Einfärben (`ColorMode`),
//! PNG lesen und schreiben.
//!
//! Grundlage: `docs/spec/skin-layout.md` §4 und `docs/spec/skin-image-formats.md` §3/§4.
//! Mit dem Feature `window`: Fensterschicht ([`window`], winit + softbuffer, Testversion T1).
//! Eingabe folgt in T3 (docs/PLAN.md, Meilenstein Testversion).
//!
//! Pixel sind BGRA, vormultipliziert (PARGB), Zeilen von oben, ohne Auffüllung – dieselbe
//! Anordnung wie die Bildressourcen der Skins.
// Kein unsafe-Code außer dem einen begründeten Aufruf in `wl_parent` (V6, Rückfrage 217).
#![deny(unsafe_code)]
#![warn(missing_docs)]

mod compare;
pub mod dock;
mod draw;
#[cfg(feature = "window")]
pub mod icon;
mod png_io;
pub mod scale;
mod scaled;
mod tint;
#[cfg(feature = "window")]
pub mod window;
#[cfg(feature = "window")]
mod wl_parent;

pub use compare::{compare, CompareResult};
pub use draw::{FillMode, ImageView, TileAreas};
pub use png_io::{decode_png, encode_png, PngError, RgbaImage};
pub use scale::{fit_rect, resample, ScaledImage};
pub use scaled::clear_scaled_cache;
pub use tint::{hsl_to_rgb, rgb_to_hsl, tint_pixels, TintMode};

/// Name dieses Crates, für Diagnosezwecke.
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

/// Achsenparalleles Rechteck in ganzen Pixeln (Breite/Höhe ≥ 0 bei gültigen Rechtecken).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Rect {
    /// linke Kante
    pub x: i32,
    /// obere Kante
    pub y: i32,
    /// Breite
    pub w: i32,
    /// Höhe
    pub h: i32,
}

impl Rect {
    /// Neues Rechteck.
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Rect { x, y, w, h }
    }

    /// Rechte Kante (exklusiv).
    pub fn right(&self) -> i32 {
        self.x.saturating_add(self.w)
    }

    /// Untere Kante (exklusiv).
    pub fn bottom(&self) -> i32 {
        self.y.saturating_add(self.h)
    }

    /// Leer (Breite oder Höhe ≤ 0)?
    pub fn is_empty(&self) -> bool {
        self.w <= 0 || self.h <= 0
    }

    /// Schnittmenge (leer, wenn disjunkt).
    pub fn intersect(&self, o: &Rect) -> Rect {
        let x = self.x.max(o.x);
        let y = self.y.max(o.y);
        let r = self.right().min(o.right());
        let b = self.bottom().min(o.bottom());
        Rect::new(x, y, (r - x).max(0), (b - y).max(0))
    }

    /// Enthält den Punkt?
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.right() && y < self.bottom()
    }
}

/// Vormultiplizierte Farbe (B, G, R, A).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Pargb(pub [u8; 4]);

impl Pargb {
    /// Aus nicht vormultipliziertem ARGB `0xAARRGGBB`.
    pub fn from_argb(argb: u32) -> Self {
        let a = (argb >> 24) as u8;
        let r = (argb >> 16) as u8;
        let g = (argb >> 8) as u8;
        let b = argb as u8;
        Pargb([premul(b, a), premul(g, a), premul(r, a), a])
    }
}

/// `c · a / 255`, gerundet.
pub fn premul(c: u8, a: u8) -> u8 {
    div255(u32::from(c) * u32::from(a))
}

/// Ganzzahlige Division durch 255 mit Rundung (für Werte bis 255·255).
fn div255(v: u32) -> u8 {
    ((v + 128 + ((v + 128) >> 8)) >> 8) as u8
}

/// N5 (BUG-085): Zeile `src` über `dst` mischen (gleich lang, BGRA vormultipliziert); wie
/// `blend_over` je Pixel, ganz durchsichtige Pixel bleiben aus, deckende werden kopiert.
pub(crate) fn blend_row(dst: &mut [u8], src: &[u8]) {
    let d = dst.as_chunks_mut::<4>().0;
    let s = src.as_chunks::<4>().0;
    for (d, s) in d.iter_mut().zip(s) {
        if s[3] == 255 {
            *d = *s;
        } else if *s != [0; 4] {
            *d = blend_over(*d, *s);
        }
    }
}

/// „source over“ für einen Pixel (PARGB): `ziel = quelle + ziel · (255 − quelle.a) / 255`.
pub fn blend_over(dst: [u8; 4], src: [u8; 4]) -> [u8; 4] {
    let inv = 255 - u32::from(src[3]);
    if inv == 0 {
        return src;
    }
    let mut out = [0u8; 4];
    for i in 0..4 {
        out[i] = src[i].saturating_add(div255(u32::from(dst[i]) * inv));
    }
    out
}

/// Bildpuffer (BGRA, vormultipliziert).
///
/// D3 (`ui-scaling.md` §3): Ein Puffer kann einen Faktor s tragen ([`Surface::new_scaled`]).
/// Dann ist er in Gerätepixeln groß (`width`/`height`), alle zeichnenden Aufrufe nehmen aber
/// logische Koordinaten (Skin-Pixel, [`Surface::bounds`]) und rechnen Kanten mit
/// `round(x · s)` um ([`Surface::to_device`]). Bei s = 1 ist alles wie bisher.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Surface {
    width: u32,
    height: u32,
    data: Vec<u8>,
    /// Logische Größe (bei s = 1 gleich `width`/`height`).
    logical: (u32, u32),
    /// Faktor in Prozent (100 = 1,0).
    pct: u16,
}

/// Kleinster und größter Faktor in Prozent (`ui-scaling.md` §2.3).
pub const SCALE_RANGE: (u16, u16) = (100, 300);

/// D1: Faktor der Oberfläche in Prozent, den die Fensterschicht gerade benutzt.
static UI_PCT: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(100);
/// D2: gewählter Faktor (0 = automatisch).
static SCALE_SETTING: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(0);

/// D1: aktueller Faktor der Oberfläche in Prozent (100 = 1,0).
pub fn ui_scale_pct() -> u16 {
    UI_PCT.load(std::sync::atomic::Ordering::Relaxed)
}

/// D1: Faktor der Oberfläche setzen (Fensterschicht, Tests); auf [`SCALE_RANGE`] begrenzt.
/// Leert bei einer Änderung den Zwischenspeicher umgerechneter Bilder (§3.6).
pub fn set_ui_scale_pct(pct: u16) {
    let pct = pct.clamp(SCALE_RANGE.0, SCALE_RANGE.1);
    if UI_PCT.swap(pct, std::sync::atomic::Ordering::Relaxed) != pct {
        clear_scaled_cache();
    }
}

/// D2: gewählter Faktor: `None` = automatisch (Faktor des Systems), sonst Prozent.
pub fn scale_setting() -> Option<u16> {
    match SCALE_SETTING.load(std::sync::atomic::Ordering::Relaxed) {
        0 => None,
        p => Some(p),
    }
}

/// D2: Faktor wählen (`None` = automatisch); die Fensterschicht übernimmt ihn beim nächsten
/// Ereignis (Fenstergröße logisch · s, linke obere Ecke bleibt, §2.4).
pub fn set_scale_setting(pct: Option<u16>) {
    let v = pct.map_or(0, |p| p.clamp(SCALE_RANGE.0, SCALE_RANGE.1));
    SCALE_SETTING.store(v, std::sync::atomic::Ordering::Relaxed);
}

/// D1 (§2.2): Faktor in Prozent aus der Einstellung bzw. dem Faktor des Systems (`system`,
/// z. B. winit `scale_factor`; `None` = unbekannt = 1,0): auf zwei Nachkommastellen
/// gerundet und auf 1,0 … 3,0 begrenzt.
pub fn effective_scale(setting: Option<u16>, system: Option<f64>) -> u16 {
    let pct = match setting {
        Some(p) => f64::from(p),
        None => system
            .filter(|f| f.is_finite() && *f > 0.0)
            .map_or(100.0, |f| (f * 100.0).round()),
    };
    (pct.clamp(f64::from(SCALE_RANGE.0), f64::from(SCALE_RANGE.1))) as u16
}

/// Kante `v` (logisch) in Gerätepixeln bei `pct` Prozent: `round(v · s)`.
pub fn scale_edge(v: i32, pct: u16) -> i32 {
    if pct == 100 {
        return v;
    }
    (f64::from(v) * f64::from(pct) / 100.0).round() as i32
}

/// D1 (`ui-scaling.md` §4): Gerätepixel → logische Pixel (`round(v / s)`).
pub fn to_logical(v: i32, pct: u16) -> i32 {
    if pct == 100 {
        return v;
    }
    (f64::from(v) * 100.0 / f64::from(pct)).round() as i32
}

/// D1 (§4): Mauslage (Gerätepixel, gebrochen) → logische Pixel (geteilt durch s, abgerundet).
pub fn pointer_to_logical(x: f64, y: f64, pct: u16) -> (i32, i32) {
    let f = 100.0 / f64::from(pct);
    ((x * f).floor() as i32, (y * f).floor() as i32)
}

/// Rechteck nach der Kantenregel (`ui-scaling.md` §3.1) in Gerätepixel umrechnen.
pub fn scale_rect(r: Rect, pct: u16) -> Rect {
    if pct == 100 {
        return r;
    }
    let (x0, y0) = (scale_edge(r.x, pct), scale_edge(r.y, pct));
    let (x1, y1) = (
        scale_edge(r.x.saturating_add(r.w), pct),
        scale_edge(r.y.saturating_add(r.h), pct),
    );
    Rect::new(x0, y0, x1 - x0, y1 - y0)
}

/// Größe (logisch) in Gerätepixeln: `round(w · s)`, mindestens 1 bei w > 0.
pub fn scale_size((w, h): (u32, u32), pct: u16) -> (u32, u32) {
    let f = |v: u32| {
        if v == 0 {
            0
        } else {
            scale_edge(v.min(i32::MAX as u32) as i32, pct).max(1) as u32
        }
    };
    (f(w), f(h))
}

/// Größte erlaubte Fläche eines Bildpuffers (Pixel), Schutz vor übergroßen Anforderungen.
pub const MAX_PIXELS: u64 = 1 << 28;

/// H2: größte Fläche eines Bildes aus einer Datei (PNG, JPEG: Cover, Logos, Skin-Ressourcen):
/// 64 Mpx (z. B. 8192×8192, 256 MiB RGBA). Größere Angaben im Kopf werden abgelehnt, bevor
/// Speicher angefordert wird (ein kleines PNG/JPEG kann sonst Gigabytes verlangen).
pub const MAX_DECODE_PIXELS: u64 = 1 << 26;

/// Ist ein Bild `width`×`height` aus einer Datei zulässig ([`MAX_DECODE_PIXELS`])?
pub fn decode_size_ok(width: u32, height: u32) -> bool {
    u64::from(width) * u64::from(height) <= MAX_DECODE_PIXELS
}

impl Surface {
    /// Neuer, ganz durchsichtiger Puffer. `None`, wenn größer als [`MAX_PIXELS`].
    pub fn new(width: u32, height: u32) -> Option<Self> {
        let n = u64::from(width) * u64::from(height);
        if n > MAX_PIXELS {
            return None;
        }
        Some(Surface {
            width,
            height,
            data: vec![0; usize::try_from(n * 4).ok()?],
            logical: (width, height),
            pct: 100,
        })
    }

    /// D3: Puffer für die logische Größe `width`×`height` bei `pct` Prozent (Gerätegröße
    /// `round(width · s)`×`round(height · s)`); `pct` wird auf [`SCALE_RANGE`] begrenzt.
    pub fn new_scaled(width: u32, height: u32, pct: u16) -> Option<Self> {
        let pct = pct.clamp(SCALE_RANGE.0, SCALE_RANGE.1);
        let (dw, dh) = scale_size((width, height), pct);
        let mut s = Surface::new(dw, dh)?;
        s.logical = (width, height);
        s.pct = pct;
        Some(s)
    }

    /// D1: Puffer für ein Fenster der logischen Größe `width`×`height` beim aktuellen
    /// Faktor der Oberfläche ([`ui_scale_pct`]).
    pub fn for_ui(width: u32, height: u32) -> Option<Self> {
        Surface::new_scaled(width, height, ui_scale_pct())
    }

    /// D1: Puffer in Gerätepixeln bei `pct`: skalierte Puffer mit diesem Faktor bleiben, andere
    /// werden umgerechnet (Ersatz für Inhalte, die noch nicht skaliert zeichnen).
    pub fn into_device(self, pct: u16) -> Surface {
        if self.pct == pct || (pct == 100 && !self.is_scaled()) {
            return self;
        }
        let (w, h) = scale_size(self.logical, pct);
        let mut flat = self.clone();
        flat.logical = (flat.width, flat.height);
        flat.pct = 100;
        resample(&flat, w.max(1), h.max(1)).unwrap_or(self)
    }

    /// D5: Kopie in Gerätepixeln ohne Faktor (Breite/Höhe = logische Größe).
    pub fn flattened(&self) -> Surface {
        let mut s = self.clone();
        s.logical = (s.width, s.height);
        s.pct = 100;
        s
    }

    /// Faktor in Prozent (100 = ohne Skalierung).
    pub fn scale_pct(&self) -> u16 {
        self.pct
    }

    /// Faktor s (Gerätepixel je Skin-Pixel).
    pub fn scale(&self) -> f32 {
        f32::from(self.pct) / 100.0
    }

    /// Skaliert (s ≠ 1)?
    pub fn is_scaled(&self) -> bool {
        self.pct != 100
    }

    /// Logische Größe.
    pub fn logical_size(&self) -> (u32, u32) {
        self.logical
    }

    /// Logisches Rechteck in Gerätepixeln (Kantenregel).
    pub fn to_device(&self, r: Rect) -> Rect {
        scale_rect(r, self.pct)
    }

    /// Ganzer Puffer in Gerätepixeln.
    pub fn device_bounds(&self) -> Rect {
        Rect::new(0, 0, self.width as i32, self.height as i32)
    }

    /// Gerätepixel (BGRA, vormultipliziert); `None` außerhalb.
    pub fn device_pixel(&self, x: i32, y: i32) -> Option<[u8; 4]> {
        if !self.device_bounds().contains(x, y) {
            return None;
        }
        let i = (y as usize * self.width as usize + x as usize) * 4;
        let p = &self.data[i..i + 4];
        Some([p[0], p[1], p[2], p[3]])
    }

    /// Mischt einen Gerätepixel „source over“, nur innerhalb von `clip` (Gerätepixel).
    pub fn blend_device_pixel(&mut self, x: i32, y: i32, src: [u8; 4], clip: &Rect) {
        if src[3] == 0 && src == [0; 4] {
            return;
        }
        if !clip.contains(x, y) || !self.device_bounds().contains(x, y) {
            return;
        }
        let i = (y as usize * self.width as usize + x as usize) * 4;
        let d = [
            self.data[i],
            self.data[i + 1],
            self.data[i + 2],
            self.data[i + 3],
        ];
        self.data[i..i + 4].copy_from_slice(&blend_over(d, src));
    }

    /// Füllt ein Rechteck in Gerätepixeln („source over“), beschnitten auf `clip` (Geräte).
    pub fn fill_device_rect(&mut self, rect: Rect, color: Pargb, clip: &Rect) {
        let r = rect.intersect(clip).intersect(&self.device_bounds());
        self.fill_span_rows(r, color.0);
    }

    /// N5 (BUG-085): Fläche `r` (Geräte, schon beschnitten) zeilenweise mit `c` mischen;
    /// deckend ohne Mischung. Pixelgleich zu `blend_pixel` je Pixel, nur ohne Prüfungen je
    /// Pixel (große Flächen kosteten mehrere Millisekunden je Bild).
    fn fill_span_rows(&mut self, r: Rect, c: [u8; 4]) {
        if r.is_empty() || c == [0; 4] {
            return;
        }
        let w = self.width as usize;
        for y in r.y..r.bottom() {
            let a = (y as usize * w + r.x as usize) * 4;
            let b = a + r.w as usize * 4;
            let row = self.data[a..b].as_chunks_mut::<4>().0;
            if c[3] == 255 {
                row.fill(c);
            } else {
                for p in row {
                    *p = blend_over(*p, c);
                }
            }
        }
    }

    /// BUG-117 (`skin-text.md` v0.25, `BlendingModeOpacity`): zeichnet mit `draw` und mischt
    /// das Ergebnis im Rechteck `rect` (logisch) mit Deckkraft `alpha` (0–255) über den
    /// vorherigen Inhalt: neu = vorher + (gezeichnet − vorher) · alpha / 255. Bei
    /// vormultiplizierten Farben gleich „source over“ des Gezeichneten mit skalierter
    /// Deckkraft. Was `draw` außerhalb von `rect` zeichnet, bleibt voll deckend.
    pub fn with_opacity(&mut self, rect: Rect, alpha: u8, draw: impl FnOnce(&mut Surface)) {
        if alpha == 255 {
            draw(self);
            return;
        }
        let r = self.to_device(rect).intersect(&self.device_bounds());
        if r.is_empty() {
            draw(self);
            return;
        }
        let w = self.width as usize;
        let row = |y: i32| {
            let a = (y as usize * w + r.x as usize) * 4;
            a..a + r.w as usize * 4
        };
        let before: Vec<u8> = (r.y..r.bottom())
            .flat_map(|y| self.data[row(y)].to_vec())
            .collect();
        draw(self);
        let k = u32::from(alpha);
        let mut off = 0;
        for y in r.y..r.bottom() {
            for (d, &b) in self.data[row(y)].iter_mut().zip(&before[off..]) {
                let (b, n) = (u32::from(b), u32::from(*d));
                *d = if n >= b {
                    (b + ((n - b) * k + 127) / 255) as u8
                } else {
                    (b - ((b - n) * k + 127) / 255) as u8
                };
            }
            off += r.w as usize * 4;
        }
    }

    /// Aus vorhandenen Daten (Länge muss Breite·Höhe·4 sein).
    pub fn from_data(width: u32, height: u32, data: Vec<u8>) -> Option<Self> {
        let n = u64::from(width) * u64::from(height) * 4;
        (n == data.len() as u64 && n / 4 <= MAX_PIXELS).then_some(Surface {
            width,
            height,
            data,
            logical: (width, height),
            pct: 100,
        })
    }

    /// Breite des Puffers (Gerätepixel).
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Höhe des Puffers (Gerätepixel).
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Rohdaten (BGRA, vormultipliziert).
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// Ganzer Puffer als Rechteck (logisch).
    pub fn bounds(&self) -> Rect {
        Rect::new(0, 0, self.logical.0 as i32, self.logical.1 as i32)
    }

    /// Pixel (BGRA, vormultipliziert); `None` außerhalb. Skaliert: der Gerätepixel an der
    /// linken oberen Ecke des logischen Pixels.
    pub fn pixel(&self, x: i32, y: i32) -> Option<[u8; 4]> {
        if !self.bounds().contains(x, y) {
            return None;
        }
        self.device_pixel(scale_edge(x, self.pct), scale_edge(y, self.pct))
    }

    /// Setzt einen Pixel ohne Mischung (außerhalb: nichts); skaliert die ganze Fläche des
    /// logischen Pixels.
    pub fn set_pixel(&mut self, x: i32, y: i32, px: [u8; 4]) {
        if !self.bounds().contains(x, y) {
            return;
        }
        let d = self
            .to_device(Rect::new(x, y, 1, 1))
            .intersect(&self.device_bounds());
        for yy in d.y..d.bottom() {
            for xx in d.x..d.right() {
                let i = (yy as usize * self.width as usize + xx as usize) * 4;
                self.data[i..i + 4].copy_from_slice(&px);
            }
        }
    }

    /// Mischt einen Pixel „source over“, nur innerhalb von `clip` und des Puffers (logisch;
    /// skaliert die ganze Fläche des logischen Pixels).
    pub fn blend_pixel(&mut self, x: i32, y: i32, src: [u8; 4], clip: &Rect) {
        if src[3] == 0 && src == [0; 4] {
            return;
        }
        if !clip.contains(x, y) || !self.bounds().contains(x, y) {
            return;
        }
        if self.pct != 100 {
            let d = self.to_device(Rect::new(x, y, 1, 1));
            let c = self.to_device(*clip).intersect(&d);
            self.fill_device_rect(d, Pargb(src), &c);
            return;
        }
        let i = (y as usize * self.width as usize + x as usize) * 4;
        let d = [
            self.data[i],
            self.data[i + 1],
            self.data[i + 2],
            self.data[i + 3],
        ];
        self.data[i..i + 4].copy_from_slice(&blend_over(d, src));
    }

    /// Füllt ein Rechteck mit einer Farbe („source over“), beschnitten auf `clip`.
    /// Skaliert: Kanten nach `round(x · s)` (`ui-scaling.md` §3.1).
    pub fn fill_rect(&mut self, rect: Rect, color: Pargb, clip: &Rect) {
        if self.pct != 100 {
            let r = rect.intersect(clip).intersect(&self.bounds());
            if r.is_empty() {
                return;
            }
            let d = self.to_device(r);
            self.fill_device_rect(d, color, &d);
            return;
        }
        let r = rect.intersect(clip).intersect(&self.bounds());
        self.fill_span_rows(r, color.0);
    }

    /// Mit einer Farbe überschreiben (ohne Mischung).
    pub fn clear(&mut self, color: Pargb) {
        for p in self.data.as_chunks_mut::<4>().0 {
            p.copy_from_slice(&color.0);
        }
    }

    /// Rahmen für die Fensterschicht: je Pixel `0xAARRGGBB`, vormultipliziert, Zeilen von oben.
    /// Das ist das Format von softbuffer (untere 24 Bit RGB); das obere Byte ist Alpha für
    /// ARGB-Visuals (X11, Tiefe 32), die vormultiplizierte Werte erwarten. Pixelgleich zu
    /// [`Surface::data`], nur anders angeordnet.
    pub fn to_frame(&self) -> Vec<u32> {
        self.data
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| u32::from_le_bytes([p[0], p[1], p[2], p[3]]))
            .collect()
    }

    /// Daten als RGBA ohne Vormultiplikation (für PNG).
    pub fn to_rgba(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.data.len());
        for p in self.data.as_chunks::<4>().0 {
            let a = p[3];
            let un = |c: u8| -> u8 {
                if a == 0 {
                    0
                } else {
                    ((u32::from(c) * 255 + u32::from(a) / 2) / u32::from(a)).min(255) as u8
                }
            };
            out.extend_from_slice(&[un(p[2]), un(p[1]), un(p[0]), a]);
        }
        out
    }

    /// Aus RGBA ohne Vormultiplikation.
    pub fn from_rgba(width: u32, height: u32, rgba: &[u8]) -> Option<Self> {
        let mut data = Vec::with_capacity(rgba.len());
        for p in rgba.as_chunks::<4>().0 {
            let a = p[3];
            data.extend_from_slice(&[premul(p[2], a), premul(p[1], a), premul(p[0], a), a]);
        }
        Surface::from_data(width, height, data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Zufällige vormultiplizierte Pixel (auch ganz durchsichtig und deckend).
    fn noise(n: usize, mut seed: u32) -> Vec<u8> {
        let mut out = Vec::with_capacity(n * 4);
        for k in 0..n {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            let a = match k % 5 {
                0 => 0,
                1 => 255,
                _ => (seed >> 24) as u8,
            };
            for c in 0..3 {
                out.push(premul((seed >> (8 * c)) as u8, a));
            }
            out.push(a);
        }
        out
    }

    /// N5 (BUG-085): Flächen und Bilder zeilenweise gezeichnet sind pixelgleich zum Mischen
    /// Pixel für Pixel (`blend_pixel`), in allen Streckmodi, beschnitten und durchscheinend.
    #[test]
    fn fast_paths_match_per_pixel_blend() {
        let (w, h) = (37u32, 23u32);
        let base = noise((w * h) as usize, 7);
        let img_data = noise(11 * 9, 99);
        let img = ImageView::new(11, 9, &img_data).unwrap();
        let clip = Rect::new(3, 2, 30, 18);
        for color in [[0u8; 4], [10, 20, 30, 255], [5, 6, 7, 128], [40, 0, 0, 0]] {
            let mut fast = Surface::from_data(w, h, base.clone()).unwrap();
            fast.fill_rect(Rect::new(-4, 1, 40, 30), Pargb(color), &clip);
            let mut slow = Surface::from_data(w, h, base.clone()).unwrap();
            let r = Rect::new(-4, 1, 40, 30).intersect(&clip);
            for y in r.y..r.bottom() {
                for x in r.x..r.right() {
                    slow.blend_pixel(x, y, color, &clip);
                }
            }
            assert_eq!(fast, slow, "Fläche {color:?}");
        }
        for mode in [FillMode::Stretch, FillMode::Tile, FillMode::Center] {
            for (src, dst) in [
                (Rect::new(0, 0, 11, 9), Rect::new(1, 1, 33, 20)),
                (Rect::new(2, 1, 5, 6), Rect::new(-3, 4, 50, 7)),
                (Rect::new(0, 0, 11, 9), Rect::new(10, 5, 4, 3)),
            ] {
                let mut fast = Surface::from_data(w, h, base.clone()).unwrap();
                fast.draw_image(&img, src, dst, mode, &clip);
                let mut slow = Surface::from_data(w, h, base.clone()).unwrap();
                let area = dst.intersect(&clip).intersect(&slow.bounds());
                let (ox, oy) = (
                    dst.x + (dst.w - src.w).div_euclid(2),
                    dst.y + (dst.h - src.h).div_euclid(2),
                );
                let pos = |d: i32, s0: i32, sl: i32, dl: i32, o: i32, p: i32| match mode {
                    FillMode::Stretch => Some(
                        s0 + ((2 * i64::from(d) + 1) * i64::from(sl) / (2 * i64::from(dl))) as i32,
                    ),
                    FillMode::Tile => Some(s0 + d.rem_euclid(sl)),
                    FillMode::Center => (p - o >= 0 && p - o < sl).then_some(s0 + p - o),
                };
                for y in area.y..area.bottom() {
                    let Some(sy) = pos(y - dst.y, src.y, src.h, dst.h, oy, y) else {
                        continue;
                    };
                    for x in area.x..area.right() {
                        let Some(sx) = pos(x - dst.x, src.x, src.w, dst.w, ox, x) else {
                            continue;
                        };
                        let i = img.offset(sx, sy);
                        let p = [
                            img_data[i],
                            img_data[i + 1],
                            img_data[i + 2],
                            img_data[i + 3],
                        ];
                        slow.blend_pixel(x, y, p, &area);
                    }
                }
                assert_eq!(fast, slow, "Bild {mode:?} {src:?} → {dst:?}");
            }
        }
    }

    /// D6 (`ui-scaling.md` §7 Testfall 4): 560 × 230 wird bei 130 % 728 × 299 und zurück bei
    /// 100 % wieder 560 × 230; die Gerätelage der Ecke ergibt dieselbe logische Lage.
    #[test]
    fn window_size_follows_scale() {
        assert_eq!(scale_size((560, 230), 130), (728, 299));
        assert_eq!((to_logical(728, 130), to_logical(299, 130)), (560, 230));
        assert_eq!(scale_size((560, 230), 100), (560, 230));
        for x in [-377, 0, 377, 1919] {
            assert_eq!(to_logical(scale_edge(x, 130), 130), x);
        }
        // Wayland mit Faktor 1,5 (Testfall 6): Puffer = logische Größe · 1,5
        let s = Surface::new_scaled(560, 230, 150).unwrap();
        assert_eq!((s.width(), s.height()), (840, 345));
        assert_eq!(s.bounds(), Rect::new(0, 0, 560, 230));
    }

    /// D1 (§2.2/§2.3): Faktor aus Einstellung bzw. System, gerundet und begrenzt.
    #[test]
    fn effective_scale_rules() {
        assert_eq!(effective_scale(None, None), 100);
        assert_eq!(effective_scale(None, Some(1.3)), 130);
        assert_eq!(effective_scale(None, Some(1.333)), 133);
        assert_eq!(effective_scale(None, Some(4.0)), 300);
        assert_eq!(effective_scale(None, Some(0.5)), 100);
        assert_eq!(effective_scale(None, Some(f64::NAN)), 100);
        assert_eq!(effective_scale(Some(150), Some(2.0)), 150);
        assert_eq!(pointer_to_logical(13.9, 0.0, 130), (10, 0));
    }

    /// D1: Ersatz für Inhalte ohne skalierten Puffer – umgerechnet auf die Gerätegröße.
    #[test]
    fn into_device_upscales_plain_surfaces() {
        let s = Surface::new(10, 4).unwrap();
        let d = s.into_device(150);
        assert_eq!((d.width(), d.height()), (15, 6));
        let s = Surface::new_scaled(10, 4, 150).unwrap();
        let d = s.clone().into_device(150);
        assert_eq!(d, s);
        assert_eq!(Surface::new(3, 3).unwrap().into_device(100).width(), 3);
    }

    #[test]
    fn crate_name_is_set() {
        assert_eq!(super::CRATE_NAME, "jam-render");
    }

    #[test]
    fn div255_exact() {
        for v in 0..=(255u32 * 255) {
            let want = ((v as f64) / 255.0).round() as u32;
            assert_eq!(u32::from(div255(v)), want, "{v}");
        }
    }
}
