//! HLS-Playlists (Y2, RFC 8216, nur was Radio braucht): Master-Playlist mit Varianten
//! (`#EXT-X-STREAM-INF`, `BANDWIDTH`) und Media-Playlist (`#EXT-X-TARGETDURATION`,
//! `#EXT-X-MEDIA-SEQUENCE`, `#EXTINF`, `#EXT-X-DISCONTINUITY`, `#EXT-X-ENDLIST`). Verschlüsselte
//! Segmente (`#EXT-X-KEY` mit `METHOD` ≠ `NONE`) und fMP4 (`#EXT-X-MAP`) werden erkannt und als
//! nicht unterstützt gemeldet.

use std::time::Duration;

use crate::url::Url;

/// Eine Variante der Master-Playlist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Variant {
    /// Bit/s laut `BANDWIDTH`
    pub bandwidth: u64,
    pub uri: String,
}

/// Ein Segment der Media-Playlist.
#[derive(Debug, Clone, PartialEq)]
pub struct Segment {
    /// Folgenummer (`#EXT-X-MEDIA-SEQUENCE` + Index)
    pub seq: u64,
    pub uri: String,
    /// Dauer in Sekunden laut `#EXTINF`
    pub duration: f64,
    /// Titel aus `#EXTINF:<dauer>,<titel>`
    pub title: Option<String>,
    /// `#EXT-X-DISCONTINUITY` davor
    pub discontinuity: bool,
    /// Verschlüsselungsmethode (`AES-128`, `SAMPLE-AES` …), `None` = unverschlüsselt
    pub key: Option<String>,
}

/// Media-Playlist.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Media {
    pub target: Duration,
    pub segments: Vec<Segment>,
    /// `#EXT-X-ENDLIST`: keine weiteren Segmente
    pub ended: bool,
    /// `#EXT-X-MAP` (fMP4-Initialisierung)
    pub map: Option<String>,
}

/// Geparste Playlist.
#[derive(Debug, Clone, PartialEq)]
pub enum Playlist {
    Master(Vec<Variant>),
    Media(Media),
}

/// Sieht der Text nach HLS aus (`#EXTM3U` mit HLS-Tags)?
pub fn is_hls(text: &str) -> bool {
    let t = text.trim_start_matches('\u{feff}').trim_start();
    t.starts_with("#EXTM3U")
        && (t.contains("#EXT-X-STREAM-INF")
            || t.contains("#EXT-X-TARGETDURATION")
            || t.contains("#EXT-X-MEDIA-SEQUENCE"))
}

/// Wert eines Attributs (`NAME=wert` bzw. `NAME="wert"`) einer Attributliste.
pub fn attribute(list: &str, name: &str) -> Option<String> {
    let mut rest = list;
    while !rest.is_empty() {
        let (key, after) = rest.split_once('=')?;
        let (value, next) = if let Some(q) = after.strip_prefix('"') {
            let end = q.find('"')?;
            (&q[..end], q[end + 1..].trim_start_matches(','))
        } else {
            match after.find(',') {
                Some(i) => (&after[..i], &after[i + 1..]),
                None => (after, ""),
            }
        };
        if key.trim().eq_ignore_ascii_case(name) {
            return Some(value.to_owned());
        }
        rest = next;
    }
    None
}

/// Playlist parsen; Adressen werden gegen `base` aufgelöst.
pub fn parse(text: &str, base: &Url) -> Option<Playlist> {
    if !is_hls(text) {
        return None;
    }
    let resolve = |u: &str| base.join(u).map(|u| u.to_string()).ok();
    let mut variants = Vec::new();
    let mut media = Media::default();
    let mut seq = 0u64;
    let mut pending_inf: Option<(f64, Option<String>)> = None;
    let mut pending_bw: Option<u64> = None;
    let mut discontinuity = false;
    let mut key: Option<String> = None;
    let mut is_media = false;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("#EXT-X-STREAM-INF:") {
            pending_bw = attribute(rest, "BANDWIDTH").and_then(|v| v.parse().ok());
            if pending_bw.is_none() {
                pending_bw = Some(0);
            }
        } else if let Some(rest) = line.strip_prefix("#EXT-X-TARGETDURATION:") {
            is_media = true;
            let s: f64 = rest.trim().parse().unwrap_or(10.0);
            media.target = Duration::from_secs_f64(s.clamp(0.5, 60.0));
        } else if let Some(rest) = line.strip_prefix("#EXT-X-MEDIA-SEQUENCE:") {
            is_media = true;
            seq = rest.trim().parse().unwrap_or(0);
        } else if let Some(rest) = line.strip_prefix("#EXTINF:") {
            is_media = true;
            let (d, t) = match rest.split_once(',') {
                Some((d, t)) => (d, Some(t.trim().to_owned()).filter(|t| !t.is_empty())),
                None => (rest, None),
            };
            pending_inf = Some((d.trim().parse().unwrap_or(0.0), t));
        } else if line == "#EXT-X-DISCONTINUITY" {
            discontinuity = true;
        } else if line == "#EXT-X-ENDLIST" {
            media.ended = true;
        } else if let Some(rest) = line.strip_prefix("#EXT-X-KEY:") {
            key = attribute(rest, "METHOD").filter(|m| !m.eq_ignore_ascii_case("NONE"));
        } else if let Some(rest) = line.strip_prefix("#EXT-X-MAP:") {
            media.map = attribute(rest, "URI").and_then(|u| resolve(&u));
        } else if line.starts_with('#') {
            // andere Tags (Version, Programmdatum …) ohne Bedeutung für Radio
        } else if let Some(bw) = pending_bw.take() {
            if let Some(uri) = resolve(line) {
                variants.push(Variant { bandwidth: bw, uri });
            }
        } else if let Some((duration, title)) = pending_inf.take() {
            if let Some(uri) = resolve(line) {
                media.segments.push(Segment {
                    seq,
                    uri,
                    duration,
                    title,
                    discontinuity: std::mem::take(&mut discontinuity),
                    key: key.clone(),
                });
            }
            seq += 1;
        }
    }
    if !variants.is_empty() && !is_media {
        return Some(Playlist::Master(variants));
    }
    if media.target.is_zero() {
        media.target = Duration::from_secs(10);
    }
    Some(Playlist::Media(media))
}

/// Variante wählen: die höchste Bandbreite ≤ `max_bps` (ohne Grenze die höchste); passt keine,
/// die niedrigste.
pub fn choose(variants: &[Variant], max_bps: Option<u64>) -> Option<&Variant> {
    let fits = variants
        .iter()
        .filter(|v| max_bps.is_none_or(|m| v.bandwidth <= m))
        .max_by_key(|v| v.bandwidth);
    fits.or_else(|| variants.iter().min_by_key(|v| v.bandwidth))
}

/// Erstes Segment beim Einstieg: bei Live-Playlists drei Segmente vor dem Ende (RFC 8216
/// §6.3.3), sonst das erste.
pub fn start_index(m: &Media) -> usize {
    if m.ended {
        0
    } else {
        m.segments.len().saturating_sub(3)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> Url {
        Url::parse("http://127.0.0.1:8000/radio/master.m3u8").unwrap()
    }

    #[test]
    fn master_and_choice() {
        let text =
            "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=64000,CODECS=\"mp4a.40.2,x\"\nlow/a.m3u8\n\
                    #EXT-X-STREAM-INF:CODECS=\"mp4a.40.2\",BANDWIDTH=128000\nmid/a.m3u8\n\
                    #EXT-X-STREAM-INF:BANDWIDTH=256000\n/abs/high.m3u8\n";
        let Some(Playlist::Master(v)) = parse(text, &base()) else {
            panic!("keine Master-Playlist");
        };
        assert_eq!(v.len(), 3);
        assert_eq!(v[0].uri, "http://127.0.0.1:8000/radio/low/a.m3u8");
        assert_eq!(v[1].bandwidth, 128_000);
        assert_eq!(v[2].uri, "http://127.0.0.1:8000/abs/high.m3u8");
        assert_eq!(choose(&v, None).unwrap().bandwidth, 256_000);
        assert_eq!(choose(&v, Some(200_000)).unwrap().bandwidth, 128_000);
        assert_eq!(choose(&v, Some(10_000)).unwrap().bandwidth, 64_000);
    }

    #[test]
    fn media_with_discontinuity_key_and_titles() {
        let text = "#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-TARGETDURATION:6\n#EXT-X-MEDIA-SEQUENCE:41\n\
                    #EXTINF:6.0,Band - Lied\nseg41.ts\n#EXTINF:5.5,\nseg42.ts\n\
                    #EXT-X-DISCONTINUITY\n#EXT-X-KEY:METHOD=AES-128,URI=\"k\"\n#EXTINF:6,\nseg43.ts\n\
                    #EXT-X-KEY:METHOD=NONE\n#EXTINF:6,\nseg44.ts\n";
        let Some(Playlist::Media(m)) = parse(text, &base()) else {
            panic!("keine Media-Playlist");
        };
        assert_eq!(m.target, Duration::from_secs(6));
        assert!(!m.ended);
        let s = &m.segments;
        assert_eq!(s.len(), 4);
        assert_eq!((s[0].seq, s[3].seq), (41, 44));
        assert_eq!(s[0].title.as_deref(), Some("Band - Lied"));
        assert_eq!(s[1].title, None);
        assert_eq!(s[1].duration, 5.5);
        assert!(!s[1].discontinuity && s[2].discontinuity && !s[3].discontinuity);
        assert_eq!(s[2].key.as_deref(), Some("AES-128"));
        assert_eq!(s[3].key, None);
        assert_eq!(s[0].uri, "http://127.0.0.1:8000/radio/seg41.ts");
        assert_eq!(start_index(&m), 1);
        assert!(!is_hls("#EXTM3U\n#EXTINF:-1,Sender\nhttp://x/y\n"));
    }
}
