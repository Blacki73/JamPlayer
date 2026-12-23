//! Fragmentiertes MP4 (fMP4/CMAF) in HLS-Segmenten (Y6, Antwort 281): nur AAC-LC. Aus dem
//! Initialisierungsabschnitt (`#EXT-X-MAP`: `moov`) kommen Spur und `AudioSpecificConfig`,
//! aus jedem Segment (`moof` + `mdat`) die AAC-Rahmen; sie werden mit ADTS-Köpfen zu einem
//! Elementarstrom, den der Dekoder wie ADTS-AAC aus MPEG-TS liest.
//!
//! Boxen nach ISO/IEC 14496-12 (`moov/trak/tkhd`, `mdia/hdlr`, `minf/stbl/stsd/mp4a/esds`,
//! `mvex/trex`; `moof/traf/tfhd`, `trun`, `mdat`), Deskriptoren nach 14496-1, ADTS nach
//! 13818-7. HE-AAC (SBR/PS) und verschlüsselte Abtastwerte (`enca`, CENC) werden abgelehnt.

/// AAC-Angaben aus der `AudioSpecificConfig`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AacConfig {
    /// Audio Object Type (2 = AAC-LC)
    pub object_type: u8,
    /// Index der Abtastrate (ADTS)
    pub freq_index: u8,
    /// Kanalkonfiguration
    pub channels: u8,
}

/// Initialisierungsabschnitt: Audiospur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Init {
    pub track_id: u32,
    pub config: AacConfig,
    /// Vorgabe-Größe der Abtastwerte aus `trex` (0 = keine)
    pub default_size: u32,
}

/// Abtastraten der ADTS-Indizes 0…12.
const RATES: [u32; 13] = [
    96_000, 88_200, 64_000, 48_000, 44_100, 32_000, 24_000, 22_050, 16_000, 12_000, 11_025, 8_000,
    7_350,
];

/// Eine Box: Typ, Inhalt (ohne Kopf), Lage des Kopfes im Puffer.
struct Mp4Box<'a> {
    kind: [u8; 4],
    body: &'a [u8],
    start: usize,
}

/// Boxen in `data` (die erste beginnt bei `base` im umgebenden Puffer).
fn boxes(data: &[u8], base: usize) -> Result<Vec<Mp4Box<'_>>, String> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos + 8 <= data.len() {
        let size32 = u32::from_be_bytes(data[pos..pos + 4].try_into().expect("4"));
        let kind: [u8; 4] = data[pos + 4..pos + 8].try_into().expect("4");
        let (head, size) = match size32 {
            0 => (8, data.len() - pos),
            1 => {
                let b = data
                    .get(pos + 8..pos + 16)
                    .ok_or("fMP4: Box zu kurz (64 Bit)")?;
                let s = u64::from_be_bytes(b.try_into().expect("8"));
                (16, usize::try_from(s).map_err(|_| "fMP4: Box zu groß")?)
            }
            s => (8, s as usize),
        };
        if size < head || pos + size > data.len() {
            return Err(format!(
                "fMP4: Box „{}“ unvollständig",
                String::from_utf8_lossy(&kind)
            ));
        }
        out.push(Mp4Box {
            kind,
            body: &data[pos + head..pos + size],
            start: base + pos,
        });
        pos += size;
    }
    Ok(out)
}

fn child<'a>(data: &'a [u8], kind: &[u8; 4]) -> Result<Option<&'a [u8]>, String> {
    Ok(boxes(data, 0)?
        .into_iter()
        .find(|b| &b.kind == kind)
        .map(|b| b.body))
}

fn u32_at(d: &[u8], k: usize) -> Result<u32, String> {
    d.get(k..k + 4)
        .map(|b| u32::from_be_bytes(b.try_into().expect("4")))
        .ok_or_else(|| "fMP4: Box zu kurz".to_owned())
}

/// Sieht `data` nach fMP4 aus (erste Box `ftyp`, `styp`, `moof`, `moov`, `sidx`, `emsg`,
/// `prft`)?
pub fn is_fmp4(data: &[u8]) -> bool {
    data.len() >= 8
        && matches!(
            &data[4..8],
            b"ftyp" | b"styp" | b"moof" | b"moov" | b"sidx" | b"emsg" | b"prft"
        )
}

/// Länge eines Deskriptors (bis zu vier Bytes mit Fortsetzungsbit); Länge und Stelle danach.
fn desc_len(d: &[u8], mut pos: usize) -> Option<(usize, usize)> {
    let mut n = 0usize;
    for _ in 0..4 {
        let b = *d.get(pos)?;
        pos += 1;
        n = (n << 7) | usize::from(b & 0x7F);
        if b & 0x80 == 0 {
            return Some((n, pos));
        }
    }
    Some((n, pos))
}

/// `AudioSpecificConfig` aus dem Inhalt einer `esds`-Box.
fn esds_config(esds: &[u8]) -> Result<AacConfig, String> {
    let err = || "fMP4: esds unlesbar".to_owned();
    let d = esds.get(4..).ok_or_else(err)?;
    if d.first() != Some(&0x03) {
        return Err(err());
    }
    let (_, mut p) = desc_len(d, 1).ok_or_else(err)?;
    let flags = *d.get(p + 2).ok_or_else(err)?;
    p += 3;
    if flags & 0x80 != 0 {
        p += 2;
    }
    if flags & 0x40 != 0 {
        p += 1 + usize::from(*d.get(p).ok_or_else(err)?);
    }
    if flags & 0x20 != 0 {
        p += 2;
    }
    if d.get(p) != Some(&0x04) {
        return Err(err());
    }
    let (_, q) = desc_len(d, p + 1).ok_or_else(err)?;
    let oti = *d.get(q).ok_or_else(err)?;
    // 0x40 MPEG-4 Audio, 0x66…0x68 MPEG-2 AAC (Main, LC, SSR)
    if !matches!(oti, 0x40 | 0x66..=0x68) {
        return Err(format!("fMP4: kein AAC (Objekttyp 0x{oti:02X})"));
    }
    let p = q + 13;
    if d.get(p) != Some(&0x05) {
        return Err(err());
    }
    let (len, a) = desc_len(d, p + 1).ok_or_else(err)?;
    let asc = d.get(a..a + len).ok_or_else(err)?;
    parse_asc(asc)
}

/// `AudioSpecificConfig` lesen (14496-3 §1.6.2.1, nur die ersten Felder).
pub fn parse_asc(asc: &[u8]) -> Result<AacConfig, String> {
    let mut bits = asc
        .iter()
        .flat_map(|b| (0..8).rev().map(move |k| (b >> k) & 1));
    let mut take = |n: u32| -> Option<u32> {
        let mut v = 0u32;
        for _ in 0..n {
            v = (v << 1) | u32::from(bits.next()?);
        }
        Some(v)
    };
    let err = || "fMP4: AudioSpecificConfig zu kurz".to_owned();
    let mut ot = take(5).ok_or_else(err)?;
    if ot == 31 {
        ot = 32 + take(6).ok_or_else(err)?;
    }
    let mut fi = take(4).ok_or_else(err)?;
    if fi == 15 {
        let rate = take(24).ok_or_else(err)?;
        fi = RATES
            .iter()
            .position(|&r| r == rate)
            .ok_or_else(|| format!("fMP4: Abtastrate {rate} Hz nicht darstellbar"))?
            as u32;
    }
    let ch = take(4).ok_or_else(err)?;
    match ot {
        2 => {}
        5 | 29 => return Err("HLS: HE-AAC nicht unterstützt (nur AAC-LC)".into()),
        o => {
            return Err(format!(
                "HLS: AAC-Objekttyp {o} nicht unterstützt (nur AAC-LC)"
            ))
        }
    }
    if fi > 12 || ch == 0 || ch > 7 {
        return Err(format!(
            "fMP4: Abtastrate/Kanäle nicht unterstützt ({fi}/{ch})"
        ));
    }
    Ok(AacConfig {
        object_type: ot as u8,
        freq_index: fi as u8,
        channels: ch as u8,
    })
}

/// Initialisierungsabschnitt lesen: die erste Tonspur mit AAC.
pub fn parse_init(data: &[u8]) -> Result<Init, String> {
    let moov = child(data, b"moov")?.ok_or("fMP4: kein moov im Initialisierungsabschnitt")?;
    let mut defaults = Vec::new();
    if let Some(mvex) = child(moov, b"mvex")? {
        for b in boxes(mvex, 0)? {
            if &b.kind == b"trex" {
                defaults.push((u32_at(b.body, 4)?, u32_at(b.body, 16)?));
            }
        }
    }
    let mut why = "fMP4: keine Tonspur".to_owned();
    for trak in boxes(moov, 0)?.into_iter().filter(|b| &b.kind == b"trak") {
        let Some(tkhd) = child(trak.body, b"tkhd")? else {
            continue;
        };
        let track_id = u32_at(tkhd, if tkhd.first() == Some(&1) { 20 } else { 12 })?;
        let Some(mdia) = child(trak.body, b"mdia")? else {
            continue;
        };
        if child(mdia, b"hdlr")?.and_then(|h| h.get(8..12)) != Some(b"soun") {
            continue;
        }
        let stsd = child(mdia, b"minf")?
            .map(|m| child(m, b"stbl"))
            .transpose()?
            .flatten()
            .map(|s| child(s, b"stsd"))
            .transpose()?
            .flatten()
            .ok_or("fMP4: keine Beschreibung der Tonspur (stsd)")?;
        let entries = boxes(stsd.get(8..).unwrap_or_default(), 0)?;
        let Some(entry) = entries.first() else {
            continue;
        };
        match &entry.kind {
            b"mp4a" => {}
            b"enca" => {
                why = "HLS: verschlüsselte Abtastwerte (CENC) nicht unterstützt".into();
                continue;
            }
            k => {
                why = format!(
                    "HLS: Tonformat „{}“ in fMP4 nicht unterstützt (nur AAC-LC)",
                    String::from_utf8_lossy(k)
                );
                continue;
            }
        }
        // SampleEntry (8) + AudioSampleEntry (20; Version 1: +16, Version 2: +36)
        let version = entry
            .body
            .get(8..10)
            .map_or(0, |v| u16::from_be_bytes([v[0], v[1]]));
        let skip = 28
            + match version {
                1 => 16,
                2 => 36,
                _ => 0,
            };
        let esds = child(entry.body.get(skip..).unwrap_or_default(), b"esds")?
            .ok_or("fMP4: keine esds-Box (AudioSpecificConfig)")?;
        let config = esds_config(esds)?;
        let default_size = defaults
            .iter()
            .find(|(t, _)| *t == track_id)
            .map_or(0, |(_, s)| *s);
        return Ok(Init {
            track_id,
            config,
            default_size,
        });
    }
    Err(why)
}

/// ADTS-Kopf (7 Byte, ohne CRC) für einen Rahmen mit `len` Byte Nutzdaten.
pub fn adts_header(c: &AacConfig, len: usize) -> [u8; 7] {
    let full = len + 7;
    let profile = c.object_type - 1;
    [
        0xFF,
        0xF1,
        (profile << 6) | (c.freq_index << 2) | (c.channels >> 2),
        ((c.channels & 3) << 6) | ((full >> 11) & 3) as u8,
        ((full >> 3) & 0xFF) as u8,
        (((full & 7) << 5) as u8) | 0x1F,
        0xFC,
    ]
}

/// Ein Segment (`moof`/`mdat`, mehrfach möglich) zu ADTS-Rahmen; hängt an `out` an.
pub fn to_adts(init: &Init, data: &[u8], out: &mut Vec<u8>) -> Result<usize, String> {
    let top = boxes(data, 0)?;
    let mut frames = 0usize;
    for (i, moof) in top.iter().enumerate() {
        if &moof.kind != b"moof" {
            continue;
        }
        // erste mdat nach dieser moof: Ersatz, wenn trun keine Lage angibt
        let mdat = top[i + 1..]
            .iter()
            .find(|b| &b.kind == b"mdat")
            .map(|b| b.start + 8);
        let moof_start = moof.start;
        for traf in boxes(moof.body, 0)?
            .into_iter()
            .filter(|b| &b.kind == b"traf")
        {
            let parts = boxes(traf.body, 0)?;
            let Some(tfhd) = parts.iter().find(|b| &b.kind == b"tfhd") else {
                continue;
            };
            let flags = u32_at(tfhd.body, 0)? & 0xFF_FFFF;
            if u32_at(tfhd.body, 4)? != init.track_id {
                continue;
            }
            let mut p = 8;
            let mut base = moof_start;
            if flags & 0x1 != 0 {
                let b = tfhd.body.get(p..p + 8).ok_or("fMP4: tfhd zu kurz")?;
                base = usize::try_from(u64::from_be_bytes(b.try_into().expect("8")))
                    .map_err(|_| "fMP4: Lage zu groß")?;
                p += 8;
            }
            if flags & 0x2 != 0 {
                p += 4;
            }
            if flags & 0x8 != 0 {
                p += 4;
            }
            let mut default_size = init.default_size;
            if flags & 0x10 != 0 {
                default_size = u32_at(tfhd.body, p)?;
            }
            let mut next: Option<usize> = None;
            for trun in parts.iter().filter(|b| &b.kind == b"trun") {
                let t = trun.body;
                let tf = u32_at(t, 0)? & 0xFF_FFFF;
                let count = u32_at(t, 4)? as usize;
                let mut q = 8;
                let mut at = match next {
                    Some(n) => n,
                    None => mdat.ok_or("fMP4: keine mdat")?,
                };
                if tf & 0x1 != 0 {
                    let off = u32_at(t, q)? as i32;
                    at = base
                        .checked_add_signed(off as isize)
                        .ok_or("fMP4: Lage außerhalb")?;
                    q += 4;
                }
                if tf & 0x4 != 0 {
                    q += 4;
                }
                let per = [0x100, 0x200, 0x400, 0x800]
                    .iter()
                    .filter(|&&f| tf & f != 0)
                    .count()
                    * 4;
                let size_at = if tf & 0x100 != 0 { 4 } else { 0 };
                if count > 1 << 20 {
                    return Err("fMP4: zu viele Abtastwerte".into());
                }
                for k in 0..count {
                    let size = if tf & 0x200 != 0 {
                        u32_at(t, q + k * per + size_at)?
                    } else {
                        default_size
                    } as usize;
                    if size == 0 {
                        return Err("fMP4: Größe der Abtastwerte unbekannt".into());
                    }
                    let frame = data
                        .get(at..at + size)
                        .ok_or("fMP4: Abtastwert außerhalb des Segments")?;
                    if size + 7 >= 1 << 13 {
                        return Err("fMP4: AAC-Rahmen zu groß".into());
                    }
                    out.extend_from_slice(&adts_header(&init.config, size));
                    out.extend_from_slice(frame);
                    at += size;
                    frames += 1;
                }
                next = Some(at);
            }
        }
    }
    if frames == 0 {
        return Err("fMP4: keine AAC-Rahmen im Segment".into());
    }
    Ok(frames)
}

/// Eigene fMP4-Daten für Tests (Initialisierungsabschnitt, Segmente).
#[doc(hidden)]
pub mod build {
    /// Box mit Typ und Inhalt.
    pub fn mp4box(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut v = ((body.len() + 8) as u32).to_be_bytes().to_vec();
        v.extend_from_slice(kind);
        v.extend_from_slice(body);
        v
    }

    fn full(kind: &[u8; 4], version: u8, flags: u32, body: &[u8]) -> Vec<u8> {
        let mut b = vec![version];
        b.extend_from_slice(&flags.to_be_bytes()[1..]);
        b.extend_from_slice(body);
        mp4box(kind, &b)
    }

    /// Initialisierungsabschnitt mit einer Tonspur `track` (AAC, `asc`), ohne `trex`-Größe.
    pub fn init(track: u32, asc: &[u8]) -> Vec<u8> {
        let mut tkhd = vec![0u8; 12];
        tkhd.extend_from_slice(&track.to_be_bytes());
        tkhd.resize(80, 0);
        let mut hdlr = vec![0u8; 8];
        hdlr.extend_from_slice(b"soun");
        hdlr.resize(21, 0);
        // esds: ES_Descriptor(DecoderConfig(DecoderSpecificInfo))
        let mut dsi = vec![0x05, asc.len() as u8];
        dsi.extend_from_slice(asc);
        let mut dcd = vec![0x40, 0x15, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        dcd.extend(dsi);
        let mut dcd_full = vec![0x04, dcd.len() as u8];
        dcd_full.extend(dcd);
        let mut es = vec![0, 1, 0];
        es.extend(dcd_full);
        es.extend_from_slice(&[0x06, 1, 2]);
        let mut es_full = vec![0x03, es.len() as u8];
        es_full.extend(es);
        let esds = full(b"esds", 0, 0, &es_full);
        let mut mp4a = vec![0u8; 6];
        mp4a.extend_from_slice(&1u16.to_be_bytes());
        mp4a.extend_from_slice(&[0u8; 8]);
        mp4a.extend_from_slice(&2u16.to_be_bytes());
        mp4a.extend_from_slice(&16u16.to_be_bytes());
        mp4a.extend_from_slice(&[0u8; 4]);
        mp4a.extend_from_slice(&(44_100u32 << 16).to_be_bytes());
        mp4a.extend(esds);
        let mut stsd_body = 1u32.to_be_bytes().to_vec();
        stsd_body.extend(mp4box(b"mp4a", &mp4a));
        let stsd = full(b"stsd", 0, 0, &stsd_body);
        let stbl = mp4box(b"stbl", &stsd);
        let minf = mp4box(b"minf", &stbl);
        let mut mdia_b = full(b"hdlr", 0, 0, &hdlr[4..]);
        mdia_b.extend(minf);
        let mdia = mp4box(b"mdia", &mdia_b);
        let mut trak_b = full(b"tkhd", 0, 3, &tkhd[4..]);
        trak_b.extend(mdia);
        let trak = mp4box(b"trak", &trak_b);
        let mut trex = track.to_be_bytes().to_vec();
        trex.extend_from_slice(&[0, 0, 0, 1, 0, 0, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        let mvex = mp4box(b"mvex", &full(b"trex", 0, 0, &trex));
        let mut moov = full(b"mvhd", 0, 0, &[0u8; 96]);
        moov.extend(trak);
        moov.extend(mvex);
        let mut out = mp4box(b"ftyp", b"iso6\0\0\0\0iso6cmfc");
        out.extend(mp4box(b"moov", &moov));
        out
    }

    /// Segment mit den Rahmen `frames` der Spur `track` (`styp`, `moof` mit `trun` samt
    /// Größen und Lage, `mdat`).
    pub fn segment(track: u32, seq: u32, frames: &[Vec<u8>]) -> Vec<u8> {
        let mfhd = full(b"mfhd", 0, 0, &seq.to_be_bytes());
        let tfhd = full(b"tfhd", 0, 0x20000, &track.to_be_bytes());
        let tfdt = full(b"tfdt", 1, 0, &(u64::from(seq) * 1024).to_be_bytes());
        let trun_len = 8 + 4 + 4 + 4 + frames.len() * 4;
        let traf_len = 8 + tfhd.len() + tfdt.len() + trun_len;
        let moof_len = 8 + mfhd.len() + traf_len;
        let mut trun_b = (frames.len() as u32).to_be_bytes().to_vec();
        trun_b.extend_from_slice(&((moof_len + 8) as u32).to_be_bytes());
        for f in frames {
            trun_b.extend_from_slice(&(f.len() as u32).to_be_bytes());
        }
        let trun = full(b"trun", 0, 0x201, &trun_b);
        let mut traf_b = tfhd;
        traf_b.extend(tfdt);
        traf_b.extend(trun);
        let mut moof_b = mfhd;
        moof_b.extend(mp4box(b"traf", &traf_b));
        let moof = mp4box(b"moof", &moof_b);
        assert_eq!(moof.len(), moof_len);
        // Lage der Daten relativ zur moof (default-base-is-moof): hinter dem Kopf der mdat
        let mut out = mp4box(b"styp", b"msdh\0\0\0\0msdhmsix");
        out.extend(moof);
        out.extend(mp4box(b"mdat", &frames.concat()));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// AAC-LC, 44,1 kHz, mono
    const ASC: [u8; 2] = [0x12, 0x08];

    #[test]
    fn asc_and_adts() {
        let c = parse_asc(&ASC).unwrap();
        assert_eq!((c.object_type, c.freq_index, c.channels), (2, 4, 1));
        // explizite Abtastrate 8000 Hz (Index 15 + 24 Bit)
        let c = parse_asc(&[0x17, 0x80, 0x0F, 0xA0, 0x08]).unwrap();
        assert_eq!(c.freq_index, 11);
        assert!(parse_asc(&[0x2A, 0x08]).unwrap_err().contains("HE-AAC"));
        let h = adts_header(&parse_asc(&ASC).unwrap(), 4);
        assert_eq!(h[0..2], [0xFF, 0xF1]);
        // Profil LC (1), Index 4, Kanäle 1, Länge 11
        assert_eq!(h[2], 0x50);
        let len =
            ((usize::from(h[3]) & 3) << 11) | (usize::from(h[4]) << 3) | (usize::from(h[5]) >> 5);
        assert_eq!(len, 11);
    }

    #[test]
    fn init_and_segment_to_adts() {
        let init = parse_init(&build::init(2, &ASC)).unwrap();
        assert_eq!(init.track_id, 2);
        assert_eq!(init.config.freq_index, 4);
        let frames = vec![vec![1u8, 2, 3], vec![4u8; 10], vec![5u8]];
        let seg = build::segment(2, 7, &frames);
        assert!(is_fmp4(&seg));
        let mut out = Vec::new();
        assert_eq!(to_adts(&init, &seg, &mut out).unwrap(), 3);
        let mut want = Vec::new();
        for f in &frames {
            want.extend_from_slice(&adts_header(&init.config, f.len()));
            want.extend_from_slice(f);
        }
        assert_eq!(out, want);
        // fremde Spur: keine Rahmen
        let other = build::segment(3, 7, &frames);
        assert!(to_adts(&init, &other, &mut Vec::new()).is_err());
        // abgeschnitten
        assert!(to_adts(&init, &seg[..seg.len() - 2], &mut Vec::new()).is_err());
        // keine Tonspur
        assert!(parse_init(&build::mp4box(b"moov", &[])).is_err());
    }
}
