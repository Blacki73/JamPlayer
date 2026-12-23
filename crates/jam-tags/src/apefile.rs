//! APEv2 und ID3v1 am Dateiende für Formate, die `lofty` nicht kennt (TTA; F2, Rückfrage 380).
//!
//! Gelesen und geschrieben wird nur der Anhang; die Schlüssel-Zuordnung (Titel, Interpret …)
//! übernimmt `lofty` (`ApeTag` ⇄ `Tag`), damit gelten dieselben Regeln wie bei `.ape` und
//! `.wv`. Bilder (`Cover Art (Front)`) überträgt `lofty` zwischen `ApeTag` und `Tag` nicht;
//! dafür [`cover`] und [`set_cover`] (auch für `.ape`/`.wv`).
//!
//! Aufbau am Ende: `[Audio] [APEv2: Kopf? Einträge Fuß] [ID3v1: 128 Byte "TAG"…]`.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

use lofty::ape::{ApeItem, ApeTag};
use lofty::config::WriteOptions;
use lofty::id3::v1::Id3v1Tag;
use lofty::picture::{MimeType, Picture, PictureType};
use lofty::tag::{ItemValue, Tag, TagExt};

/// Schlüssel des vorderen Titelbilds in APEv2.
pub const COVER_FRONT: &str = "Cover Art (Front)";

const APE_MAGIC: &[u8; 8] = b"APETAGEX";
/// Größte angenommene APEv2-Größe (beschädigte Längenangaben)
const MAX_APE: u64 = 64 << 20;

/// Lage der Anhänge in einer Datei.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trailer {
    /// Ende der Audiodaten (= Anfang des ersten Anhangs)
    pub audio_end: u64,
    /// APEv2 (Byte-Bereich samt Kopf und Fuß)
    pub ape: Option<std::ops::Range<u64>>,
    /// ID3v1 (die 128 Bytes)
    pub id3v1: Option<[u8; 128]>,
}

/// Anhänge am Ende von `f` suchen.
pub fn scan<R: Read + Seek>(f: &mut R) -> std::io::Result<Trailer> {
    let len = f.seek(SeekFrom::End(0))?;
    let mut end = len;
    let mut id3v1 = None;
    if len >= 128 {
        let mut b = [0u8; 128];
        f.seek(SeekFrom::Start(len - 128))?;
        f.read_exact(&mut b)?;
        if &b[..3] == b"TAG" {
            id3v1 = Some(b);
            end = len - 128;
        }
    }
    let mut ape = None;
    if end >= 32 {
        let mut foot = [0u8; 32];
        f.seek(SeekFrom::Start(end - 32))?;
        f.read_exact(&mut foot)?;
        if &foot[..8] == APE_MAGIC {
            let size = u64::from(u32::from_le_bytes(foot[12..16].try_into().expect("4")));
            let flags = u32::from_le_bytes(foot[20..24].try_into().expect("4"));
            let header = if flags & (1 << 31) != 0 { 32 } else { 0 };
            let total = size + header;
            if (32..=MAX_APE).contains(&size) && total <= end {
                ape = Some(end - total..end);
                end -= total;
            }
        }
    }
    Ok(Trailer {
        audio_end: end,
        ape,
        id3v1,
    })
}

/// APEv2-Einträge aus `bytes` (Fuß am Ende, Kopf optional) als `lofty`-Tag. Unlesbare
/// Einträge werden übersprungen.
pub fn parse_ape(bytes: &[u8]) -> ApeTag {
    let mut tag = ApeTag::new();
    let Some(foot) = bytes.len().checked_sub(32).map(|p| &bytes[p..]) else {
        return tag;
    };
    let count = u32::from_le_bytes(foot[16..20].try_into().expect("4"));
    let mut p = if bytes.starts_with(APE_MAGIC) { 32 } else { 0 };
    let items_end = bytes.len() - 32;
    for _ in 0..count {
        let Some(head) = bytes.get(p..p + 8).filter(|_| p + 8 <= items_end) else {
            break;
        };
        let size = u32::from_le_bytes(head[..4].try_into().expect("4")) as usize;
        let flags = u32::from_le_bytes(head[4..8].try_into().expect("4"));
        let key_start = p + 8;
        let Some(nul) = bytes[key_start..items_end].iter().position(|&b| b == 0) else {
            break;
        };
        let key = String::from_utf8_lossy(&bytes[key_start..key_start + nul]).into_owned();
        let v_start = key_start + nul + 1;
        let Some(value) = v_start
            .checked_add(size)
            .filter(|&e| e <= items_end)
            .map(|e| &bytes[v_start..e])
        else {
            break;
        };
        p = v_start + size;
        let value = match (flags >> 1) & 3 {
            0 => ItemValue::Text(String::from_utf8_lossy(value).into_owned()),
            1 => ItemValue::Binary(value.to_vec()),
            2 => ItemValue::Locator(String::from_utf8_lossy(value).into_owned()),
            _ => continue,
        };
        if let Ok(item) = ApeItem::new(key, value) {
            tag.insert(item);
        }
    }
    tag
}

/// ID3v1 (128 Byte, „TAG“ am Anfang) als `lofty`-Tag.
pub fn parse_id3v1(b: &[u8; 128]) -> Id3v1Tag {
    let text = |r: &[u8]| {
        let end = r.iter().position(|&c| c == 0).unwrap_or(r.len());
        // Latin-1
        let s: String = r[..end].iter().map(|&c| char::from(c)).collect();
        Some(s.trim_end().to_owned()).filter(|s| !s.is_empty())
    };
    let mut t = Id3v1Tag::new();
    t.title = text(&b[3..33]);
    t.artist = text(&b[33..63]);
    t.album = text(&b[63..93]);
    t.year = text(&b[93..97]).and_then(|y| y.parse().ok());
    if b[125] == 0 && b[126] != 0 {
        t.comment = text(&b[97..125]);
        t.track_number = Some(b[126]);
    } else {
        t.comment = text(&b[97..127]);
    }
    t.genre = (b[127] != 255).then_some(b[127]);
    t
}

/// APEv2 am Ende der Datei (`lofty`-Form) und das ID3v1, soweit vorhanden.
pub fn read_raw(path: &Path) -> std::io::Result<(Option<ApeTag>, Option<Id3v1Tag>)> {
    let mut f = File::open(path)?;
    let tr = scan(&mut f)?;
    let ape = match &tr.ape {
        Some(r) => {
            let mut b = vec![0u8; (r.end - r.start) as usize];
            f.seek(SeekFrom::Start(r.start))?;
            f.read_exact(&mut b)?;
            Some(parse_ape(&b))
        }
        None => None,
    };
    Ok((ape, tr.id3v1.map(|b| parse_id3v1(&b))))
}

/// Tags am Ende der Datei: APEv2 (Haupttag) und ID3v1, soweit vorhanden.
pub fn read_tags(path: &Path) -> std::io::Result<(Option<Tag>, Option<Tag>)> {
    let (ape, id3) = read_raw(path)?;
    Ok((ape.map(Tag::from), id3.map(Tag::from)))
}

/// Vorderes Titelbild aus einem APEv2 (sonst das erste Bild).
pub fn cover(ape: &ApeTag) -> Option<Picture> {
    let pic = |k: &str| match ape.get(k).map(|i| i.value()) {
        Some(ItemValue::Binary(b)) => Picture::from_ape_bytes(k, b).ok(),
        _ => None,
    };
    pic(COVER_FRONT).or_else(|| lofty::ape::APE_PICTURE_TYPES.iter().find_map(|k| pic(k)))
}

/// Setzt das vordere Titelbild (Beschreibung leer, Inhalt `\0` + Bilddaten).
pub fn set_cover(ape: &mut ApeTag, data: &[u8], mime: Option<&str>) {
    ape.remove(COVER_FRONT);
    let mut b = Picture::unchecked(data.to_vec()).pic_type(PictureType::CoverFront);
    if let Some(m) = mime {
        b = b.mime_type(MimeType::from_str(m));
    }
    if let Ok(item) = ApeItem::new(
        COVER_FRONT.to_owned(),
        ItemValue::Binary(b.build().as_ape_bytes()),
    ) {
        ape.insert(item);
    }
}

/// Schreibt `ape` als neuen APEv2-Anhang (ersetzt einen vorhandenen). Ein vorhandenes ID3v1
/// bleibt dahinter: neu aus `id3v1`, ohne `id3v1` unverändert; ein fehlendes wird nicht
/// angelegt. Die Datei wird neben dem Original erzeugt und dann umbenannt.
pub fn write_tags(path: &Path, ape: &ApeTag, id3v1: Option<&Tag>) -> std::io::Result<()> {
    let mut f = File::open(path)?;
    let tr = scan(&mut f)?;
    let mut tail = Vec::new();
    ape.dump_to(&mut tail, WriteOptions::default())
        .map_err(std::io::Error::other)?;
    match (tr.id3v1, id3v1) {
        (Some(_), Some(t)) => {
            Id3v1Tag::from(t.clone())
                .dump_to(&mut tail, WriteOptions::default())
                .map_err(std::io::Error::other)?;
        }
        (Some(old), None) => tail.extend_from_slice(&old),
        (None, _) => {}
    }
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let tmp = path.with_file_name(format!(".{name}.jamtag"));
    let res = (|| {
        let mut out = File::create(&tmp)?;
        f.seek(SeekFrom::Start(0))?;
        std::io::copy(&mut (&mut f).take(tr.audio_end), &mut out)?;
        out.write_all(&tail)?;
        out.sync_all()?;
        if let Ok(m) = std::fs::metadata(path) {
            let _ = std::fs::set_permissions(&tmp, m.permissions());
        }
        std::fs::rename(&tmp, path)
    })();
    if res.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    res
}

/// Technische Daten einer TTA-Datei aus dem Kopf (`TTA1`, auch hinter ID3v2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TtaHeader {
    pub channels: u16,
    pub bits: u16,
    pub sample_rate: u32,
    pub samples: u32,
    /// Lage des Kopfes in der Datei
    pub offset: u64,
}

/// TTA-Kopf lesen; `None`, wenn die Datei keiner ist.
pub fn tta_header(path: &Path) -> Option<TtaHeader> {
    let mut f = File::open(path).ok()?;
    let mut b = [0u8; 22];
    f.read_exact(&mut b[..10]).ok()?;
    let mut offset = 0u64;
    if &b[..3] == b"ID3" {
        let size = b[6..10]
            .iter()
            .fold(0u64, |a, &x| (a << 7) | u64::from(x & 0x7f));
        offset = 10 + size + if b[5] & 0x10 != 0 { 10 } else { 0 };
    }
    f.seek(SeekFrom::Start(offset)).ok()?;
    f.read_exact(&mut b).ok()?;
    if &b[..4] != b"TTA1" {
        return None;
    }
    let u16_at = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]);
    let u32_at = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().expect("4"));
    Some(TtaHeader {
        channels: u16_at(6),
        bits: u16_at(8),
        sample_rate: u32_at(10),
        samples: u32_at(14),
        offset,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use lofty::prelude::ItemKey;
    use lofty::tag::{Accessor, TagType};

    struct Tmp(std::path::PathBuf);
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn tmp(name: &str) -> Tmp {
        let d = std::env::temp_dir().join(format!("jam-apefile-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Tmp(d)
    }

    fn sample_tag() -> Tag {
        let mut t = Tag::new(TagType::Ape);
        t.set_title("Grüße aus Köln".into());
        t.set_artist("Ä".into());
        t.insert_text(ItemKey::TrackNumber, "3".into());
        t
    }

    #[test]
    fn round_trip_keeps_audio_and_id3v1() {
        let d = tmp("rt");
        let p = d.0.join("a.tta");
        let mut body = b"TTA1".to_vec();
        body.extend((0..1000u32).map(|i| (i % 251) as u8));
        let mut id3 = [0u8; 128];
        id3[..3].copy_from_slice(b"TAG");
        id3[3..8].copy_from_slice(b"Alt  ");
        id3[127] = 255;
        let mut file = body.clone();
        file.extend_from_slice(&id3);
        std::fs::write(&p, &file).unwrap();
        // erstes Schreiben: neues APEv2 vor dem ID3v1
        let t = sample_tag();
        let mut ape = ApeTag::from(t.clone());
        set_cover(&mut ape, b"\x89PNG\r\n\x1a\n\x01\x02", Some("image/png"));
        write_tags(&p, &ape, Some(&t)).unwrap();
        let (raw, _) = read_raw(&p).unwrap();
        let pic = cover(&raw.unwrap()).unwrap();
        assert_eq!(pic.data(), b"\x89PNG\r\n\x1a\n\x01\x02");
        assert_eq!(pic.pic_type(), PictureType::CoverFront);
        let (ape, v1) = read_tags(&p).unwrap();
        let ape = ape.unwrap();
        assert_eq!(ape.title().as_deref(), Some("Grüße aus Köln"));
        assert_eq!(ape.artist().as_deref(), Some("Ä"));
        assert_eq!(ape.get_string(ItemKey::TrackNumber), Some("3"));
        // ID3v1 mit den neuen Werten (Latin-1), Audio unverändert
        let v1 = v1.unwrap();
        assert_eq!(v1.title().as_deref(), Some("Grüße aus Köln"));
        let all = std::fs::read(&p).unwrap();
        assert_eq!(&all[..body.len()], &body[..]);
        assert_eq!(&all[all.len() - 128..all.len() - 125], b"TAG");
        // zweites Schreiben ersetzt, wächst nicht (Bild bleibt über `Tag` erhalten)
        let len1 = all.len();
        let (again, _) = read_tags(&p).unwrap();
        write_tags(&p, &ApeTag::from(again.unwrap()), None).unwrap();
        assert_eq!(std::fs::metadata(&p).unwrap().len() as usize, len1);
        assert_eq!(
            &std::fs::read(&p).unwrap()[len1 - 125..len1 - 120],
            b"Gr\xfc\xdfe"
        );
        // ohne ID3v1 wird keins angelegt
        std::fs::write(&p, &body).unwrap();
        let mut t = Tag::new(TagType::Ape);
        t.set_title("x".into());
        write_tags(&p, &ApeTag::from(t), None).unwrap();
        let (ape, v1) = read_tags(&p).unwrap();
        assert_eq!(ape.unwrap().title().as_deref(), Some("x"));
        assert!(v1.is_none());
        assert_eq!(
            scan(&mut File::open(&p).unwrap()).unwrap().audio_end,
            body.len() as u64
        );
    }

    #[test]
    fn damaged_trailers_do_not_panic() {
        let mut foot = b"APETAGEX".to_vec();
        foot.extend_from_slice(&2000u32.to_le_bytes());
        foot.extend_from_slice(&u32::MAX.to_le_bytes());
        foot.extend_from_slice(&5u32.to_le_bytes());
        foot.extend_from_slice(&[0; 12]);
        let mut c = std::io::Cursor::new(foot.clone());
        let tr = scan(&mut c).unwrap();
        assert_eq!(tr.ape, None);
        // Eintrag mit falscher Länge
        let mut b = Vec::new();
        b.extend_from_slice(&1000u32.to_le_bytes());
        b.extend_from_slice(&0u32.to_le_bytes());
        b.extend_from_slice(b"Title\0abc");
        let mut f2 = foot.clone();
        f2[12..16].copy_from_slice(&((b.len() + 32) as u32).to_le_bytes());
        b.extend_from_slice(&f2);
        assert_eq!(parse_ape(&b).len(), 0);
        assert_eq!(parse_ape(b"kurz").len(), 0);
        for n in 0..b.len() {
            let _ = parse_ape(&b[..n]);
            let _ = scan(&mut std::io::Cursor::new(&b[..n]));
        }
    }

    #[test]
    fn id3v1_fields() {
        let mut b = [0u8; 128];
        b[..3].copy_from_slice(b"TAG");
        b[3..8].copy_from_slice(b"Titel");
        b[93..97].copy_from_slice(b"1999");
        b[97..100].copy_from_slice(b"Kom");
        b[126] = 7;
        b[127] = 17;
        let t = parse_id3v1(&b);
        assert_eq!(t.title.as_deref(), Some("Titel"));
        assert_eq!(t.year, Some(1999));
        assert_eq!(t.comment.as_deref(), Some("Kom"));
        assert_eq!(t.track_number, Some(7));
        assert_eq!(t.genre, Some(17));
    }
}
