//! RIFF-INFO-Tags (`LIST`-Chunk mit Form `INFO`) in WAV-Dateien.
//!
//! Öffentliches Format (Microsoft RIFF, Multimedia Programming Interface): Datei `RIFF` <Größe>
//! `WAVE`, danach Chunks aus Kennung (4 Bytes), Größe (u32 LE) und Daten, auf gerade Länge
//! aufgefüllt. Ein `LIST`-Chunk mit Form `INFO` enthält Unter-Chunks wie `INAM` (Titel),
//! `IART` (Interpret), `IPRD` (Album), `IGNR` (Genre), `ICRD` (Datum), `ITRK`/`IPRT`
//! (Titelnummer), `ICMT` (Kommentar); Text nullterminiert.
//!
//! Anders als symphonia (liest nur Chunks vor `data`) wird die ganze Datei durchsucht; viele
//! Programme hängen `LIST INFO` hinter die Audiodaten.

use std::io::{self, Read, Seek, SeekFrom};

/// Häufige Tag-Felder.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BasicTags {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub genre: Option<String>,
    pub date: Option<String>,
    pub track_number: Option<u32>,
    pub comment: Option<String>,
}

impl BasicTags {
    /// Felder aus RIFF-INFO-Einträgen (Kennung, Text).
    pub fn from_riff_info(entries: &[([u8; 4], String)]) -> Self {
        let mut t = BasicTags::default();
        for (id, v) in entries {
            let v = v.trim();
            if v.is_empty() {
                continue;
            }
            let set = |f: &mut Option<String>| {
                if f.is_none() {
                    *f = Some(v.to_owned());
                }
            };
            match id {
                b"INAM" => set(&mut t.title),
                b"IART" => set(&mut t.artist),
                b"IPRD" => set(&mut t.album),
                b"IGNR" => set(&mut t.genre),
                b"ICRD" => set(&mut t.date),
                b"ICMT" => set(&mut t.comment),
                b"ITRK" | b"IPRT" if t.track_number.is_none() => {
                    // „3/12“ → 3
                    t.track_number = v.split('/').next().and_then(|n| n.trim().parse().ok())
                }
                _ => {}
            }
        }
        t
    }
}

/// Text eines INFO-Eintrags: bis zur ersten Null; UTF-8, sonst Latin-1.
fn text(data: &[u8]) -> String {
    let end = data.iter().position(|&b| b == 0).unwrap_or(data.len());
    let d = &data[..end];
    match std::str::from_utf8(d) {
        Ok(s) => s.to_owned(),
        Err(_) => d.iter().map(|&b| char::from(b)).collect(),
    }
}

/// Größte gelesene INFO-Liste (Schutz vor unsinnigen Größenfeldern).
const MAX_LIST: u32 = 1 << 20;

/// Liest alle RIFF-INFO-Einträge einer WAV-Datei (Reihenfolge der Datei). Keine RIFF/WAVE-Datei
/// oder kein INFO: leere Liste. Abgeschnittene Dateien liefern, was bis dahin lesbar war.
pub fn read_riff_info<R: Read + Seek>(r: &mut R) -> io::Result<Vec<([u8; 4], String)>> {
    let mut head = [0u8; 12];
    if r.read_exact(&mut head).is_err() || &head[0..4] != b"RIFF" || &head[8..12] != b"WAVE" {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    loop {
        let mut ch = [0u8; 8];
        if r.read_exact(&mut ch).is_err() {
            break;
        }
        let size = u32::from_le_bytes([ch[4], ch[5], ch[6], ch[7]]);
        let padded = u64::from(size) + u64::from(size & 1);
        if &ch[0..4] == b"LIST" && (4..=MAX_LIST).contains(&size) {
            let mut data = vec![0u8; size as usize];
            if r.read_exact(&mut data).is_err() {
                break;
            }
            if size & 1 == 1 {
                r.seek(SeekFrom::Current(1))?;
            }
            if &data[0..4] == b"INFO" {
                parse_info(&data[4..], &mut out);
            }
            continue;
        }
        if r.seek(SeekFrom::Current(padded as i64)).is_err() {
            break;
        }
    }
    Ok(out)
}

fn parse_info(mut d: &[u8], out: &mut Vec<([u8; 4], String)>) {
    while d.len() >= 8 {
        let id = [d[0], d[1], d[2], d[3]];
        let size = u32::from_le_bytes([d[4], d[5], d[6], d[7]]) as usize;
        let body = &d[8..];
        let n = size.min(body.len());
        out.push((id, text(&body[..n])));
        let skip = 8 + size + (size & 1);
        if skip > d.len() {
            break;
        }
        d = &d[skip..];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn chunk(id: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let mut v = id.to_vec();
        v.extend_from_slice(&(data.len() as u32).to_le_bytes());
        v.extend_from_slice(data);
        if data.len() % 2 == 1 {
            v.push(0);
        }
        v
    }

    fn wav(chunks: &[Vec<u8>]) -> Vec<u8> {
        let body: Vec<u8> = chunks.concat();
        let mut v = b"RIFF".to_vec();
        v.extend_from_slice(&((body.len() + 4) as u32).to_le_bytes());
        v.extend_from_slice(b"WAVE");
        v.extend_from_slice(&body);
        v
    }

    fn info(entries: &[(&[u8; 4], &str)]) -> Vec<u8> {
        let mut d = b"INFO".to_vec();
        for (id, s) in entries {
            let mut z = s.as_bytes().to_vec();
            z.push(0);
            d.extend(chunk(id, &z));
        }
        chunk(b"LIST", &d)
    }

    #[test]
    fn info_after_data_is_read() {
        let f = wav(&[
            chunk(b"fmt ", &[0; 16]),
            chunk(b"data", &[1, 2, 3]),
            info(&[
                (b"INAM", "Morning Light"),
                (b"IART", "Jam Test Band"),
                (b"IPRD", "First Album"),
                (b"ITRK", "1"),
                (b"ICRD", "2026"),
                (b"IGNR", "Test"),
            ]),
        ]);
        let e = read_riff_info(&mut Cursor::new(f)).unwrap();
        let t = BasicTags::from_riff_info(&e);
        assert_eq!(t.title.as_deref(), Some("Morning Light"));
        assert_eq!(t.artist.as_deref(), Some("Jam Test Band"));
        assert_eq!(t.album.as_deref(), Some("First Album"));
        assert_eq!(t.track_number, Some(1));
        assert_eq!(t.date.as_deref(), Some("2026"));
        assert_eq!(t.genre.as_deref(), Some("Test"));
    }

    #[test]
    fn latin1_and_garbage() {
        // „Café“ in Latin-1, ungerade Länge (aufgefüllt)
        let mut d = b"INFO".to_vec();
        d.extend(chunk(b"INAM", b"Caf\xE9\0"));
        d.extend(chunk(b"IART", b"A\0"));
        let f = wav(&[chunk(b"LIST", &d)]);
        let e = read_riff_info(&mut Cursor::new(f.clone())).unwrap();
        assert_eq!(e[0].1, "Café");
        assert_eq!(e[1].1, "A");
        assert!(read_riff_info(&mut Cursor::new(b"nonsense".to_vec()))
            .unwrap()
            .is_empty());
        // abgeschnitten: kein Absturz
        assert!(read_riff_info(&mut Cursor::new(f[..20].to_vec()))
            .unwrap()
            .is_empty());
    }
}
