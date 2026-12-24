//! ID3v2 in HLS-Segmenten (Y2): Länge des Kopfblocks (vor rohem AAC/MP3) und Titel/Interpret
//! (`TIT2`, `TPE1`) für die Anzeige. Nur v2.3 und v2.4; sonst nichts.
//!
//! Stream-Aufnahme (Y3): [`encode`] schreibt einen ID3v2.4-Block (UTF-8) mit Titel,
//! Interpret, Album und Kommentar vor rohes MP3/AAC.

/// Länge eines ID3v2-Blocks am Anfang von `data` (mit Kopf und ggf. Fußzeile).
pub fn tag_len(data: &[u8]) -> Option<usize> {
    if data.len() < 10 || &data[..3] != b"ID3" {
        return None;
    }
    let size = syncsafe(&data[6..10])?;
    let footer = if data[5] & 0x10 != 0 { 10 } else { 0 };
    Some(10 + size + footer)
}

fn syncsafe(b: &[u8]) -> Option<usize> {
    if b.iter().any(|x| x & 0x80 != 0) {
        return None;
    }
    Some(b.iter().fold(0usize, |a, &x| (a << 7) | usize::from(x)))
}

fn text(frame: &[u8]) -> Option<String> {
    let (&enc, rest) = frame.split_first()?;
    let s = match enc {
        0 => rest.iter().map(|&b| char::from(b)).collect(),
        3 => String::from_utf8_lossy(rest).into_owned(),
        1 | 2 => {
            let (be, body) = match rest {
                [0xFE, 0xFF, r @ ..] => (true, r),
                [0xFF, 0xFE, r @ ..] => (false, r),
                r => (enc == 2, r),
            };
            let units: Vec<u16> = body
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| {
                    if be {
                        u16::from_be_bytes([c[0], c[1]])
                    } else {
                        u16::from_le_bytes([c[0], c[1]])
                    }
                })
                .collect();
            String::from_utf16_lossy(&units)
        }
        _ => return None,
    };
    let s = s.trim_end_matches('\0').trim().to_owned();
    (!s.is_empty()).then_some(s)
}

/// (Interpret, Titel) aus einem ID3v2.3/2.4-Block.
pub fn artist_title(tag: &[u8]) -> (Option<String>, Option<String>) {
    let (mut artist, mut title) = (None, None);
    let Some(len) = tag_len(tag) else {
        return (None, None);
    };
    let major = tag[3];
    if !(3..=4).contains(&major) {
        return (None, None);
    }
    let end = len.min(tag.len());
    let mut i: usize = 10;
    if tag[5] & 0x40 != 0 {
        // erweiterter Kopf
        let ext = if major == 4 {
            syncsafe(tag.get(10..14).unwrap_or(&[0x80])).unwrap_or(usize::MAX)
        } else {
            tag.get(10..14)
                .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize + 4)
                .unwrap_or(usize::MAX)
        };
        i = i.saturating_add(ext);
    }
    // BUG-046: `i` kann nach einem riesigen erweiterten Kopf usize::MAX sein – nicht addieren
    while end.checked_sub(i).is_some_and(|rest| rest >= 10) {
        let id = &tag[i..i + 4];
        if id[0] == 0 {
            break;
        }
        let size = if major == 4 {
            syncsafe(&tag[i + 4..i + 8])
        } else {
            Some(u32::from_be_bytes([tag[i + 4], tag[i + 5], tag[i + 6], tag[i + 7]]) as usize)
        };
        let Some(size) = size else { break };
        let body = &tag[(i + 10).min(end)..(i + 10).saturating_add(size).min(end)];
        match id {
            b"TIT2" => title = text(body),
            b"TPE1" => artist = text(body),
            _ => {}
        }
        i = i.saturating_add(10 + size);
    }
    (artist, title)
}

/// Text für die Anzeige („Interpret - Titel“ bzw. nur der Titel).
pub fn display(tag: &[u8]) -> Option<String> {
    match artist_title(tag) {
        (Some(a), Some(t)) => Some(format!("{a} - {t}")),
        (None, Some(t)) => Some(t),
        _ => None,
    }
}

fn syncsafe_bytes(n: usize) -> [u8; 4] {
    [
        ((n >> 21) & 0x7F) as u8,
        ((n >> 14) & 0x7F) as u8,
        ((n >> 7) & 0x7F) as u8,
        (n & 0x7F) as u8,
    ]
}

/// Felder für [`encode`] (leer = weglassen).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Fields {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub comment: String,
}

/// ID3v2.4-Block mit `TIT2`, `TPE1`, `TALB` und `COMM` (Sprache `und`), Text in UTF-8;
/// leer, wenn kein Feld gesetzt ist.
pub fn encode(f: &Fields) -> Vec<u8> {
    let mut frames = Vec::new();
    let mut frame = |id: &[u8; 4], body: Vec<u8>| {
        frames.extend_from_slice(id);
        frames.extend_from_slice(&syncsafe_bytes(body.len()));
        frames.extend_from_slice(&[0, 0]);
        frames.extend(body);
    };
    for (id, v) in [
        (b"TIT2", &f.title),
        (b"TPE1", &f.artist),
        (b"TALB", &f.album),
    ] {
        let v = v.trim();
        if !v.is_empty() {
            let mut b = vec![3];
            b.extend_from_slice(v.as_bytes());
            frame(id, b);
        }
    }
    let c = f.comment.trim();
    if !c.is_empty() {
        // Kodierung, Sprache, leere Kurzbeschreibung, Text
        let mut b = vec![3, b'u', b'n', b'd', 0];
        b.extend_from_slice(c.as_bytes());
        frame(b"COMM", b);
    }
    if frames.is_empty() {
        return frames;
    }
    let mut out = b"ID3\x04\x00\x00".to_vec();
    out.extend_from_slice(&syncsafe_bytes(frames.len()));
    out.extend(frames);
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// ID3v2.4-Block mit `TPE1`/`TIT2` (UTF-8).
    pub(crate) fn tag(artist: &str, title: &str) -> Vec<u8> {
        let mut frames = Vec::new();
        for (id, v) in [(b"TPE1", artist), (b"TIT2", title)] {
            let size = v.len() + 1;
            frames.extend_from_slice(id);
            for k in [21, 14, 7, 0] {
                frames.push(((size >> k) & 0x7F) as u8);
            }
            frames.extend_from_slice(&[0, 0, 3]);
            frames.extend_from_slice(v.as_bytes());
        }
        let mut t = b"ID3\x04\x00\x00".to_vec();
        for k in [21, 14, 7, 0] {
            t.push(((frames.len() >> k) & 0x7F) as u8);
        }
        t.extend(frames);
        t
    }

    /// BUG-046 (H1-Fund `tags-id3`): erweiterter v2.4-Kopf mit ungültiger Länge (Bit 7 gesetzt)
    /// ergab Position usize::MAX; `i + 10` lief über (Debug: Panik, Release: Index-Panik).
    #[test]
    fn huge_extended_header_does_not_panic() {
        let mut t = b"ID3\x04\x00\x40\x00\x00\x01\x00\x80\x00\x00\x00".to_vec();
        t.resize(140, 0x41);
        assert_eq!(artist_title(&t), (None, None));
        assert_eq!(display(&t), None);
        // v2.3: Länge 0xFFFF_FFFF + 4
        let mut t = b"ID3\x03\x00\x40\x00\x00\x01\x00\xFF\xFF\xFF\xFF".to_vec();
        t.resize(140, 0x41);
        assert_eq!(artist_title(&t), (None, None));
    }

    #[test]
    fn titles_from_id3() {
        let t = tag("Gruppe Ä", "Lied");
        assert_eq!(tag_len(&t), Some(t.len()));
        assert_eq!(display(&t).as_deref(), Some("Gruppe Ä - Lied"));
        // v2.3 mit UTF-16 und BOM
        let mut f = b"TIT2".to_vec();
        let body: Vec<u8> = [1u8, 0xFF, 0xFE]
            .into_iter()
            .chain("Ö".encode_utf16().flat_map(|u| u.to_le_bytes()))
            .collect();
        f.extend_from_slice(&(body.len() as u32).to_be_bytes());
        f.extend_from_slice(&[0, 0]);
        f.extend(body);
        let mut t = b"ID3\x03\x00\x00\x00\x00\x00\x00".to_vec();
        t[9] = f.len() as u8;
        t.extend(f);
        assert_eq!(artist_title(&t), (None, Some("Ö".into())));
        assert_eq!(tag_len(b"nichts"), None);
    }

    #[test]
    fn encode_round_trip() {
        let t = encode(&Fields {
            title: "Lied".into(),
            artist: "Gruppe Ä".into(),
            album: "Sender".into(),
            comment: "aufgenommen".into(),
        });
        assert_eq!(tag_len(&t), Some(t.len()));
        assert_eq!(display(&t).as_deref(), Some("Gruppe Ä - Lied"));
        assert!(encode(&Fields::default()).is_empty());
    }
}
