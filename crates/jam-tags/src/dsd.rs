//! DSD-Dateien (F4): Kopf von DSF (Sony „DSF File Format Specification“ 1.01) und DSDIFF
//! (Philips „DSDIFF File Format Specification“ 1.5), nach den öffentlichen Beschreibungen.
//!
//! - DSF: Little Endian; Chunks `DSD ` (Dateigröße, Zeiger auf das ID3v2-Tag), `fmt `
//!   (Kanalart, Abtastrate, Bitfolge, Samples je Kanal, Blockgröße), `data`. Die Daten liegen
//!   blockweise je Kanal (meist 4096 Byte), Bits LSB zuerst.
//! - DSDIFF: Big Endian; `FRM8`/`DSD ` mit `FVER`, `PROP`/`SND ` (`FS  `, `CHNL`, `CMPR`), dem
//!   Datenchunk `DSD ` (Bytes je Kanal abwechselnd, Bits MSB zuerst) oder `DST ` (komprimiert),
//!   `DIIN` (`DIAR` Interpret, `DITI` Titel) und dem verbreiteten, nicht genormten `ID3 `.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use lofty::tag::{Accessor, Tag, TagType};

/// Behälter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Container {
    Dsf,
    Dff,
}

/// Lautsprecher-Bits wie WAVE (`dwChannelMask`).
mod spk {
    pub const FL: u32 = 0x1;
    pub const FR: u32 = 0x2;
    pub const FC: u32 = 0x4;
    pub const LFE: u32 = 0x8;
    pub const BL: u32 = 0x10;
    pub const BR: u32 = 0x20;
}

/// Kopfdaten einer DSD-Datei.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DsdFile {
    pub container: Container,
    pub channels: u16,
    /// DSD-Abtastrate in Hz (2 822 400 = DSD64).
    pub rate: u32,
    /// 1-Bit-Samples je Kanal.
    pub frames: u64,
    /// Beginn der Audiodaten in der Datei.
    pub data_offset: u64,
    /// Länge der Audiodaten (Bytes, alle Kanäle).
    pub data_len: u64,
    /// Bytes je Kanal und Block (DSF, meist 4096); DSDIFF: 1 (Bytes abwechselnd).
    pub block: u32,
    /// Bits LSB zuerst (DSF mit 1 Bit je Sample).
    pub lsb_first: bool,
    /// DST-komprimiert (DSDIFF; dekodiert in jam-audio seit H5).
    pub dst: bool,
    /// Lautsprecher je Kanal in Dateireihenfolge (WAVE-Bit, 0 = unbekannt).
    pub speakers: Vec<u32>,
    /// ID3v2-Tag: Lage in der Datei (Anfang, Länge).
    pub id3: Option<(u64, u64)>,
    /// DSDIFF `DIIN`: Titel und Interpret.
    pub title: Option<String>,
    pub artist: Option<String>,
}

impl DsdFile {
    /// „DSD64“, „DSD128“ … (Vielfaches von 44,1 kHz) bzw. die Rate in kHz.
    pub fn rate_name(&self) -> String {
        if self.rate.is_multiple_of(44_100) {
            format!("DSD{}", self.rate / 44_100)
        } else {
            format!("DSD {} kHz", self.rate / 1000)
        }
    }

    /// Formatname für die Dateiinfo.
    pub fn format_name(&self) -> String {
        match (self.container, self.dst) {
            (Container::Dsf, _) => format!("DSF ({})", self.rate_name()),
            (Container::Dff, false) => format!("DSDIFF ({})", self.rate_name()),
            (Container::Dff, true) => format!("DSDIFF ({}, DST)", self.rate_name()),
        }
    }

    /// Dauer.
    pub fn duration(&self) -> std::time::Duration {
        std::time::Duration::from_secs_f64(self.frames as f64 / f64::from(self.rate.max(1)))
    }

    /// Bytes je Kanal (unkomprimiert, ohne Auffüllung des letzten DSF-Blocks).
    pub fn bytes_per_channel(&self) -> u64 {
        match self.container {
            Container::Dsf => self.frames.div_ceil(8),
            Container::Dff => self.data_len / u64::from(self.channels.max(1)),
        }
    }

    /// Lautsprechermaske, wenn alle Kanäle bekannt und verschieden sind.
    pub fn channel_mask(&self) -> Option<u32> {
        let m = self.speakers.iter().fold(0u32, |a, &s| a | s);
        (self.speakers.iter().all(|&s| s != 0) && m.count_ones() == self.speakers.len() as u32)
            .then_some(m)
    }
}

/// Behälter an der Kennung erkennen.
pub fn sniff(head: &[u8]) -> Option<Container> {
    match head.get(..4)? {
        b"DSD " => Some(Container::Dsf),
        b"FRM8" if head.get(12..16) == Some(b"DSD ") => Some(Container::Dff),
        _ => None,
    }
}

/// Wie [`sniff`] für eine Datei.
pub fn sniff_file(path: &Path) -> Option<Container> {
    let mut head = [0u8; 16];
    File::open(path).ok()?.read_exact(&mut head).ok()?;
    sniff(&head)
}

fn bad(s: &str) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, s.to_owned())
}

fn le32(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

fn le64(b: &[u8], o: usize) -> u64 {
    u64::from_le_bytes(b[o..o + 8].try_into().unwrap_or_default())
}

/// Kopf lesen.
pub fn parse(path: &Path) -> std::io::Result<DsdFile> {
    let mut f = File::open(path)?;
    let size = f.metadata()?.len();
    let mut head = [0u8; 16];
    f.read_exact(&mut head)?;
    match sniff(&head) {
        Some(Container::Dsf) => parse_dsf(&mut f, size),
        Some(Container::Dff) => parse_dff(&mut f, size),
        None => Err(bad("keine DSD-Datei")),
    }
}

/// DSF-Kanalart (1–7) → Lautsprecher.
fn dsf_speakers(kind: u32, channels: u16) -> Vec<u32> {
    use spk::*;
    let v: &[u32] = match kind {
        1 => &[FC],
        2 => &[FL, FR],
        3 => &[FL, FR, FC],
        4 => &[FL, FR, BL, BR],
        5 => &[FL, FR, FC, LFE],
        6 => &[FL, FR, FC, BL, BR],
        7 => &[FL, FR, FC, LFE, BL, BR],
        _ => &[],
    };
    if v.len() == usize::from(channels) {
        v.to_vec()
    } else {
        vec![0; usize::from(channels)]
    }
}

fn parse_dsf(f: &mut File, size: u64) -> std::io::Result<DsdFile> {
    let mut b = [0u8; 28 + 52 + 12];
    f.seek(SeekFrom::Start(0))?;
    f.read_exact(&mut b)?;
    if &b[28..32] != b"fmt " || &b[80..84] != b"data" {
        return Err(bad("DSF: Chunks fehlen"));
    }
    let meta = le64(&b, 20);
    let fmt = &b[28..80];
    let format_id = le32(fmt, 16);
    let kind = le32(fmt, 20);
    let channels = le32(fmt, 24);
    let rate = le32(fmt, 28);
    let bits = le32(fmt, 32);
    let frames = le64(fmt, 36);
    let block = le32(fmt, 44);
    if format_id != 0 || !(1..=6).contains(&channels) || rate == 0 || block == 0 {
        return Err(bad("DSF: Format nicht unterstützt"));
    }
    if bits != 1 && bits != 8 {
        return Err(bad("DSF: Bitfolge unbekannt"));
    }
    let data_len = le64(&b, 84).saturating_sub(12);
    let data_offset = 92;
    let channels = channels as u16;
    let id3 = (meta > 0 && meta < size).then(|| (meta, size - meta));
    Ok(DsdFile {
        container: Container::Dsf,
        channels,
        rate,
        frames,
        data_offset,
        data_len: data_len.min(size.saturating_sub(data_offset)),
        block,
        lsb_first: bits == 1,
        dst: false,
        speakers: dsf_speakers(kind, channels),
        id3,
        title: None,
        artist: None,
    })
}

fn be16(b: &[u8], o: usize) -> u16 {
    u16::from_be_bytes([b[o], b[o + 1]])
}

fn be32(b: &[u8], o: usize) -> u32 {
    u32::from_be_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

fn be64(b: &[u8], o: usize) -> u64 {
    u64::from_be_bytes(b[o..o + 8].try_into().unwrap_or_default())
}

/// DSDIFF-Kanalkennung → Lautsprecher.
fn dff_speaker(id: &[u8]) -> u32 {
    use spk::*;
    match id {
        b"SLFT" | b"MLFT" => FL,
        b"SRGT" | b"MRGT" => FR,
        b"C   " => FC,
        b"LFE " => LFE,
        b"LS  " => BL,
        b"RS  " => BR,
        _ => 0,
    }
}

/// Unterchunks (Kennung, Anfang der Daten, Länge) im Bereich `start..end`.
fn dff_chunks(f: &mut File, start: u64, end: u64) -> std::io::Result<Vec<([u8; 4], u64, u64)>> {
    let mut v = Vec::new();
    let mut pos = start;
    // BUG-049: `pos` kann nach einer riesigen Länge u64::MAX sein – nicht addieren
    while end.checked_sub(pos).is_some_and(|rest| rest >= 12) {
        f.seek(SeekFrom::Start(pos))?;
        let mut h = [0u8; 12];
        f.read_exact(&mut h)?;
        let len = be64(&h, 4);
        let id = [h[0], h[1], h[2], h[3]];
        v.push((id, pos + 12, len.min(end.saturating_sub(pos + 12))));
        pos = (pos + 12).saturating_add(len).saturating_add(len & 1);
    }
    Ok(v)
}

fn read_at(f: &mut File, pos: u64, len: u64, max: u64) -> std::io::Result<Vec<u8>> {
    let mut b = vec![0u8; len.min(max) as usize];
    f.seek(SeekFrom::Start(pos))?;
    f.read_exact(&mut b)?;
    Ok(b)
}

/// Text eines `DIAR`/`DITI`-Chunks (Länge u32, Text).
fn dff_text(b: &[u8]) -> Option<String> {
    let n = be32(b.get(..4)?, 0) as usize;
    let t = b.get(4..4 + n.min(b.len() - 4))?;
    let s = String::from_utf8(t.to_vec())
        .unwrap_or_else(|_| t.iter().map(|&c| char::from(c)).collect());
    let s = s.trim_matches(char::from(0)).trim().to_owned();
    (!s.is_empty()).then_some(s)
}

fn parse_dff(f: &mut File, size: u64) -> std::io::Result<DsdFile> {
    let mut h = [0u8; 16];
    f.seek(SeekFrom::Start(0))?;
    f.read_exact(&mut h)?;
    let end = be64(&h, 4).saturating_add(12).min(size);
    let mut d = DsdFile {
        container: Container::Dff,
        channels: 0,
        rate: 0,
        frames: 0,
        data_offset: 0,
        data_len: 0,
        block: 1,
        lsb_first: false,
        dst: false,
        speakers: Vec::new(),
        id3: None,
        title: None,
        artist: None,
    };
    let mut dst_frames = None;
    for (id, pos, len) in dff_chunks(f, 16, end)? {
        match &id {
            b"PROP" => {
                let b = read_at(f, pos, 4, len)?;
                if b != b"SND " {
                    continue;
                }
                for (sid, spos, slen) in dff_chunks(f, pos + 4, pos + len)? {
                    let b = read_at(f, spos, slen, 4096)?;
                    match &sid {
                        b"FS  " if b.len() >= 4 => d.rate = be32(&b, 0),
                        b"CHNL" if b.len() >= 2 => {
                            d.channels = be16(&b, 0);
                            d.speakers = (0..usize::from(d.channels))
                                .map(|k| b.get(2 + 4 * k..6 + 4 * k).map_or(0, dff_speaker))
                                .collect();
                        }
                        b"CMPR" if b.len() >= 4 => d.dst = &b[..4] == b"DST ",
                        _ => {}
                    }
                }
            }
            b"DSD " => {
                d.data_offset = pos;
                d.data_len = len;
            }
            b"DST " => {
                d.dst = true;
                d.data_offset = pos;
                d.data_len = len;
                for (sid, spos, slen) in dff_chunks(f, pos, pos + len)? {
                    if &sid == b"FRTE" && slen >= 6 {
                        let b = read_at(f, spos, 6, slen)?;
                        dst_frames = Some((be32(&b, 0), be16(&b, 4)));
                    }
                }
            }
            b"DIIN" => {
                for (sid, spos, slen) in dff_chunks(f, pos, pos + len)? {
                    let b = read_at(f, spos, slen, 4096)?;
                    match &sid {
                        b"DITI" => d.title = dff_text(&b),
                        b"DIAR" => d.artist = dff_text(&b),
                        _ => {}
                    }
                }
            }
            b"ID3 " | b"id3 " => d.id3 = Some((pos, len)),
            _ => {}
        }
    }
    if d.channels == 0 || d.rate == 0 || d.data_offset == 0 {
        return Err(bad("DSDIFF: Kopf unvollständig"));
    }
    d.frames = match (d.dst, dst_frames) {
        (true, Some((n, fps))) => u64::from(n) * u64::from(d.rate) / u64::from(fps.max(1)),
        (true, None) => 0,
        (false, _) => d.data_len / u64::from(d.channels) * 8,
    };
    Ok(d)
}

/// ID3v2-Tag `id3` (fertige Bytes, `ID3…`) in die DSF-Datei `path` schreiben (F6c, Antwort
/// 397): ersetzt ein vorhandenes Tag am Metadatenzeiger bzw. hängt es hinter den Daten an;
/// danach Dateigröße und Metadatenzeiger im `DSD `-Chunk. Die Audiodaten bleiben unberührt
/// (die Datei wird an Ort und Stelle gekürzt bzw. verlängert).
pub fn write_dsf_id3(path: &Path, id3: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let d = parse(path)?;
    if d.container != Container::Dsf {
        return Err(bad("nur DSF"));
    }
    let mut f = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)?;
    let size = f.metadata()?.len();
    let mut head = [0u8; 92];
    f.seek(SeekFrom::Start(0))?;
    f.read_exact(&mut head)?;
    // Ende der Audiodaten: vorhandenes Tag, sonst Ende des `data`-Chunks
    let data_end = 80u64.saturating_add(le64(&head, 84)).min(size);
    let audio_end = d.id3.map_or(data_end, |(pos, _)| pos.max(d.data_offset));
    if audio_end < d.data_offset {
        return Err(bad("DSF: Daten fehlen"));
    }
    f.set_len(audio_end)?;
    f.seek(SeekFrom::Start(audio_end))?;
    f.write_all(id3)?;
    let total = audio_end + id3.len() as u64;
    let meta = if id3.is_empty() { 0 } else { audio_end };
    f.seek(SeekFrom::Start(12))?;
    f.write_all(&total.to_le_bytes())?;
    f.write_all(&meta.to_le_bytes())?;
    f.sync_all()
}

/// Tags: ID3v2 (DSF, DSDIFF `ID3 `), bei DSDIFF ersatzweise Titel/Interpret aus `DIIN`.
pub fn read_tag(path: &Path, d: &DsdFile) -> Option<Tag> {
    let mut tag = d.id3.and_then(|(pos, len)| {
        let mut f = File::open(path).ok()?;
        let b = read_at(&mut f, pos, len, 64 << 20).ok()?;
        crate::rawid3::parse(&b)
    });
    if d.title.is_some() || d.artist.is_some() {
        let t = tag.get_or_insert_with(|| Tag::new(TagType::Id3v2));
        if t.title().is_none() {
            if let Some(s) = &d.title {
                t.set_title(s.clone());
            }
        }
        if t.artist().is_none() {
            if let Some(s) = &d.artist {
                t.set_artist(s.clone());
            }
        }
    }
    tag
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dsf_bytes(channels: u32, frames: u64, id3: &[u8]) -> Vec<u8> {
        let block = 4096u64;
        let blocks = frames.div_ceil(8).div_ceil(block);
        let data = blocks * block * u64::from(channels);
        let meta = if id3.is_empty() { 0 } else { 92 + data };
        let total = 92 + data + id3.len() as u64;
        let mut v = Vec::new();
        v.extend_from_slice(b"DSD ");
        v.extend_from_slice(&28u64.to_le_bytes());
        v.extend_from_slice(&total.to_le_bytes());
        v.extend_from_slice(&meta.to_le_bytes());
        v.extend_from_slice(b"fmt ");
        v.extend_from_slice(&52u64.to_le_bytes());
        for x in [
            1u32,
            0,
            if channels == 2 { 2 } else { 1 },
            channels,
            2_822_400,
            1,
        ] {
            v.extend_from_slice(&x.to_le_bytes());
        }
        v.extend_from_slice(&frames.to_le_bytes());
        v.extend_from_slice(&4096u32.to_le_bytes());
        v.extend_from_slice(&0u32.to_le_bytes());
        v.extend_from_slice(b"data");
        v.extend_from_slice(&(12 + data).to_le_bytes());
        v.resize(v.len() + data as usize, 0x69);
        v.extend_from_slice(id3);
        v
    }

    /// F6c: ID3v2 an eine DSF ohne Tag anhängen, ersetzen und entfernen.
    #[test]
    fn dsf_write_id3() {
        let dir = std::env::temp_dir().join(format!("jam-dsdw-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("w.dsf");
        let orig = dsf_bytes(1, 100_000, &[]);
        std::fs::write(&p, &orig).unwrap();
        let tag = b"ID3\x04\x00\x00\x00\x00\x00\x02ab";
        write_dsf_id3(&p, tag).unwrap();
        let d = parse(&p).unwrap();
        assert_eq!(d.id3, Some((orig.len() as u64, tag.len() as u64)));
        let now = std::fs::read(&p).unwrap();
        assert_eq!(&now[92..orig.len()], &orig[92..]);
        assert_eq!(le64(&now, 12), now.len() as u64);
        write_dsf_id3(&p, &tag[..10]).unwrap();
        assert_eq!(parse(&p).unwrap().id3, Some((orig.len() as u64, 10)));
        write_dsf_id3(&p, &[]).unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), orig);
        let dff = dir.join("x.dff");
        std::fs::write(&dff, b"FRM8\0\0\0\0\0\0\0\x04DSD ").unwrap();
        assert!(write_dsf_id3(&dff, tag).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn dsf_header() {
        let dir = std::env::temp_dir().join(format!("jam-dsd-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("a.dsf");
        std::fs::write(&p, dsf_bytes(2, 2_822_400, &[])).unwrap();
        let d = parse(&p).unwrap();
        assert_eq!(d.container, Container::Dsf);
        assert_eq!((d.channels, d.rate, d.frames), (2, 2_822_400, 2_822_400));
        assert_eq!(d.format_name(), "DSF (DSD64)");
        assert_eq!(d.channel_mask(), Some(3));
        assert!(d.lsb_first);
        assert_eq!(d.duration().as_secs(), 1);
        assert!(d.id3.is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// BUG-051 (H1-Fund `tags-file`, Fremd-Crate): lofty 0.26.0 rechnet bei einer DSF mit
    /// riesiger Dateigrößenangabe `u64::MAX + x` (Debug: Panik in `div_round`). Abgefangen in
    /// `fileinfo::read` (H2); die Datei liefert Fehler oder leere Tags, keine Panik nach außen.
    #[test]
    fn dsf_huge_size_field_is_caught() {
        let dir = std::env::temp_dir().join(format!("jam-dsdz-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("z.dsf");
        let mut b = dsf_bytes(2, 1000, &[]);
        b[12..20].copy_from_slice(&(u64::MAX / 3).to_le_bytes());
        std::fs::write(&p, &b).unwrap();
        let _ = crate::fileinfo::read(&p);
        let _ = crate::rating::read_rating(&p);
        let d = parse(&p).unwrap();
        assert_eq!(d.channels, 2);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// BUG-049 (H1-Fund `tags-file`/`decoder`): DSDIFF mit riesiger Chunk- bzw. Formlänge –
    /// `pos + 12` lief über (Debug: Panik; Release: Endlosschleife möglich). Jetzt Fehler.
    #[test]
    fn dff_huge_lengths_do_not_panic() {
        let dir = std::env::temp_dir().join(format!("jam-dsdh-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("h.dff");
        for form in [u64::MAX, 100] {
            let mut b = b"FRM8".to_vec();
            b.extend_from_slice(&form.to_be_bytes());
            b.extend_from_slice(b"DSD PROP");
            b.extend_from_slice(&(u64::MAX - 3).to_be_bytes());
            b.extend_from_slice(b"SND FS  ");
            b.extend_from_slice(&u64::MAX.to_be_bytes());
            b.resize(100, 0);
            std::fs::write(&p, &b).unwrap();
            assert!(parse(&p).is_err());
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn dff_speakers_and_text() {
        assert_eq!(dff_speaker(b"SLFT"), spk::FL);
        assert_eq!(dff_speaker(b"LFE "), spk::LFE);
        let mut b = 5u32.to_be_bytes().to_vec();
        b.extend_from_slice(b"Titel\0");
        assert_eq!(dff_text(&b).as_deref(), Some("Titel"));
        assert_eq!(sniff(b"FRM8\0\0\0\0\0\0\0\0DSD "), Some(Container::Dff));
        assert_eq!(sniff(b"RIFF"), None);
    }
}
