//! Rohe Elementarströme (F3, Rückfragen 384/385): AC-3 und E-AC-3 (ATSC A/52 bzw. ETSI
//! TS 102 366) sowie DTS-Kern (ETSI TS 102 114), auch DTS in einer WAV-Datei („DTS-CD“, 14 Bit
//! in 16-Bit-PCM oder 16 Bit roh).
//!
//! Hier steht nur der Kopf je Rahmen: Rahmengrenzen, Abtastrate, Samples je Rahmen,
//! Kanalbelegung und Bitrate. Daraus bauen `jam-audio` den Sprungindex und die Dateiinfo die
//! technischen Daten; dekodiert wird in `jam-audio`.

use std::path::Path;

/// Art des Stroms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamKind {
    Ac3,
    /// E-AC-3 (Dolby Digital Plus)
    Eac3,
    Dts,
}

impl StreamKind {
    pub fn name(self) -> &'static str {
        match self {
            StreamKind::Ac3 => "AC-3 (Dolby Digital)",
            StreamKind::Eac3 => "E-AC-3 (Dolby Digital Plus)",
            StreamKind::Dts => "DTS",
        }
    }
}

/// Lautsprecher in WAVE-Bitreihenfolge (Bitnummer der Kanalmaske).
pub mod speaker {
    pub const FL: u8 = 0;
    pub const FR: u8 = 1;
    pub const FC: u8 = 2;
    pub const LFE: u8 = 3;
    pub const BC: u8 = 8;
    pub const SL: u8 = 9;
    pub const SR: u8 = 10;
}

/// Kopf eines Rahmens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameHeader {
    pub kind: StreamKind,
    /// Länge des Rahmens in der Datei (Bytes)
    pub len: usize,
    pub sample_rate: u32,
    /// Samples je Kanal
    pub samples: u32,
    /// Beginnt eine neue Zugriffseinheit (E-AC-3: unabhängiger Teilstrom 0; sonst immer)
    pub unit_start: bool,
    /// WAVE-Kanalmaske der Hauptkanäle samt LFE (0: unbekannt)
    pub channel_mask: u32,
    /// Nennbitrate in bit/s, falls im Kopf
    pub bitrate: Option<u32>,
}

impl FrameHeader {
    pub fn channels(&self) -> u32 {
        self.channel_mask.count_ones()
    }
}

/// Ein Rahmen im Puffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Frame {
    pub offset: usize,
    pub header: FrameHeader,
}

/// Ein ganzer Strom: alle Rahmen in Dateireihenfolge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stream {
    pub kind: StreamKind,
    /// DTS in einer WAV-Datei
    pub in_wav: bool,
    pub frames: Vec<Frame>,
    pub sample_rate: u32,
    pub channel_mask: u32,
    /// Samples je Kanal insgesamt (Summe der Zugriffseinheiten)
    pub total_samples: u64,
    /// Bytes der Audiodaten (erster bis letzter Rahmen)
    pub audio_bytes: u64,
}

impl Stream {
    pub fn channels(&self) -> u32 {
        self.channel_mask.count_ones()
    }

    /// Mittlere Bitrate in bit/s.
    pub fn bitrate(&self) -> Option<u32> {
        if self.total_samples == 0 || self.sample_rate == 0 {
            return None;
        }
        let secs = self.total_samples as f64 / f64::from(self.sample_rate);
        Some((self.audio_bytes as f64 * 8.0 / secs).round() as u32)
    }
}

fn mask(bits: &[u8]) -> u32 {
    bits.iter().fold(0, |m, &b| m | (1 << b))
}

use speaker::*;

/// Kanalmaske für AC-3/E-AC-3 `acmod` (A/52 Tabelle 5.8) und `lfeon`.
pub fn ac3_mask(acmod: u8, lfe: bool) -> u32 {
    let m = match acmod {
        // 1+1 (zwei Mono-Programme): als links/rechts
        0 | 2 => mask(&[FL, FR]),
        1 => mask(&[FC]),
        3 => mask(&[FL, FR, FC]),
        4 => mask(&[FL, FR, BC]),
        5 => mask(&[FL, FR, FC, BC]),
        6 => mask(&[FL, FR, SL, SR]),
        _ => mask(&[FL, FR, FC, SL, SR]),
    };
    if lfe {
        m | 1 << LFE
    } else {
        m
    }
}

/// Lautsprecher je DTS-Kanal in Stromreihenfolge (`AMODE` 0–9, ETSI TS 102 114 Tabelle 5-4);
/// `None` für die seltenen Anordnungen mit mehr als fünf Hauptkanälen.
pub fn dts_order(amode: u8, lfe: bool) -> Option<Vec<u8>> {
    let mut v = match amode {
        0 => vec![FC],
        1..=4 => vec![FL, FR],
        5 => vec![FC, FL, FR],
        6 => vec![FL, FR, BC],
        7 => vec![FC, FL, FR, BC],
        8 => vec![FL, FR, SL, SR],
        9 => vec![FC, FL, FR, SL, SR],
        _ => return None,
    };
    if lfe {
        v.push(LFE);
    }
    Some(v)
}

/// Bitleser (MSB zuerst).
struct Bits<'a> {
    b: &'a [u8],
    pos: usize,
}

impl Bits<'_> {
    fn read(&mut self, n: usize) -> Option<u32> {
        let mut v = 0u32;
        for _ in 0..n {
            let byte = *self.b.get(self.pos / 8)?;
            v = (v << 1) | u32::from((byte >> (7 - self.pos % 8)) & 1);
            self.pos += 1;
        }
        Some(v)
    }
}

const AC3_KBPS: [u32; 19] = [
    32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384, 448, 512, 576, 640,
];

/// Kopf eines AC-3- oder E-AC-3-Rahmens am Anfang von `b`.
pub fn parse_ac3(b: &[u8]) -> Option<FrameHeader> {
    if b.len() < 8 || b[0] != 0x0B || b[1] != 0x77 {
        return None;
    }
    let bsid = b[5] >> 3;
    if bsid <= 10 {
        let fscod = b[4] >> 6;
        let code = usize::from(b[4] & 0x3f);
        let kbps = *AC3_KBPS.get(code / 2)?;
        let (rate, len) = match fscod {
            0 => (48_000, kbps as usize * 4),
            1 => {
                let words = (kbps as usize * 1_536_000) / (44_100 * 16) + (code & 1);
                (44_100, words * 2)
            }
            2 => (32_000, kbps as usize * 6),
            _ => return None,
        };
        let mut r = Bits { b, pos: 48 };
        let acmod = r.read(3)? as u8;
        if acmod & 1 != 0 && acmod != 1 {
            r.read(2)?; // cmixlev
        }
        if acmod & 4 != 0 {
            r.read(2)?; // surmixlev
        }
        if acmod == 2 {
            r.read(2)?; // dsurmod
        }
        let lfe = r.read(1)? == 1;
        Some(FrameHeader {
            kind: StreamKind::Ac3,
            len,
            sample_rate: rate,
            samples: 1536,
            unit_start: true,
            channel_mask: ac3_mask(acmod, lfe),
            bitrate: Some(kbps * 1000),
        })
    } else if (11..=16).contains(&bsid) {
        let strmtyp = b[2] >> 6;
        if strmtyp == 3 {
            return None;
        }
        let substream = (b[2] >> 3) & 7;
        let frmsiz = (usize::from(b[2] & 7) << 8) | usize::from(b[3]);
        let fscod = b[4] >> 6;
        let code2 = (b[4] >> 4) & 3;
        const RATES: [u32; 3] = [48_000, 44_100, 32_000];
        let (rate, blocks) = if fscod == 3 {
            (*RATES.get(usize::from(code2))? / 2, 6)
        } else {
            (RATES[usize::from(fscod)], [1, 2, 3, 6][usize::from(code2)])
        };
        let acmod = (b[4] >> 1) & 7;
        let lfe = b[4] & 1 == 1;
        let len = (frmsiz + 1) * 2;
        let samples = blocks * 256;
        Some(FrameHeader {
            kind: StreamKind::Eac3,
            len,
            sample_rate: rate,
            samples,
            unit_start: strmtyp != 1 && substream == 0,
            channel_mask: ac3_mask(acmod, lfe),
            bitrate: Some((len as u64 * 8 * u64::from(rate) / u64::from(samples)) as u32),
        })
    } else {
        None
    }
}

/// Form eines DTS-Rahmens im Puffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DtsWire {
    Be16,
    Le16,
    Be14,
    Le14,
}

/// Form an der Synchronkennung am Anfang von `b`.
pub fn dts_wire(b: &[u8]) -> Option<DtsWire> {
    match b.get(..6)? {
        [0x7F, 0xFE, 0x80, 0x01, ..] => Some(DtsWire::Be16),
        [0xFE, 0x7F, 0x01, 0x80, ..] => Some(DtsWire::Le16),
        [0x1F, 0xFF, 0xE8, 0x00, 0x07, f] if f & 0xF0 == 0xF0 => Some(DtsWire::Be14),
        [0xFF, 0x1F, 0x00, 0xE8, f, 0x07] if f & 0xF0 == 0xF0 => Some(DtsWire::Le14),
        _ => None,
    }
}

/// Die ersten `n` Bytes des Rahmens im Bitstrom-Bereich (16 Bit, big endian).
fn dts_raw(b: &[u8], wire: DtsWire, n: usize) -> Vec<u8> {
    match wire {
        DtsWire::Be16 => b.iter().take(n).copied().collect(),
        DtsWire::Le16 => b
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|w| [w[1], w[0]])
            .take(n)
            .collect(),
        DtsWire::Be14 | DtsWire::Le14 => {
            // je 16-Bit-Wort 14 Nutzbits
            let mut out = Vec::with_capacity(n);
            let (mut acc, mut bits) = (0u32, 0u32);
            for w in b.as_chunks::<2>().0 {
                let v = if wire == DtsWire::Be14 {
                    u16::from_be_bytes(*w)
                } else {
                    u16::from_le_bytes(*w)
                };
                acc = (acc << 14) | u32::from(v & 0x3FFF);
                bits += 14;
                while bits >= 8 {
                    bits -= 8;
                    out.push((acc >> bits) as u8);
                    if out.len() == n {
                        return out;
                    }
                }
                acc &= (1 << bits) - 1;
            }
            out
        }
    }
}

const DTS_RATES: [u32; 16] = [
    0, 8000, 16000, 32000, 0, 0, 11025, 22050, 44100, 0, 0, 12000, 24000, 48000, 0, 0,
];
const DTS_KBPS: [u32; 29] = [
    32, 56, 64, 96, 112, 128, 192, 224, 256, 320, 384, 448, 512, 576, 640, 768, 960, 1024, 1152,
    1280, 1344, 1408, 1411, 1472, 1536, 1920, 2048, 3072, 3840,
];

/// Kopf eines DTS-Kernrahmens am Anfang von `b` (alle vier Formen).
pub fn parse_dts(b: &[u8]) -> Option<FrameHeader> {
    let wire = dts_wire(b)?;
    let raw = dts_raw(b, wire, 16);
    let mut r = Bits { b: &raw, pos: 32 };
    let _ftype = r.read(1)?;
    let _short = r.read(5)?;
    let _cpf = r.read(1)?;
    let nblks = r.read(7)?;
    let fsize = r.read(14)? as usize + 1;
    let amode = r.read(6)? as u8;
    let sfreq = r.read(4)? as usize;
    let rate_idx = r.read(5)? as usize;
    // MIX, DYNF, TIMEF, AUXF, HDCD, EXT_AUDIO_ID (3), EXT_AUDIO, ASPF
    r.read(10)?;
    let lff = r.read(2)?;
    let rate = DTS_RATES[sfreq];
    if nblks < 5 || fsize < 96 || rate == 0 {
        return None;
    }
    let len = match wire {
        DtsWire::Be16 | DtsWire::Le16 => fsize,
        // 14 Nutzbits je 16 Bit, auf ganze Wörter aufgerundet
        DtsWire::Be14 | DtsWire::Le14 => (fsize * 8).div_ceil(14) * 2,
    };
    let order = dts_order(amode, lff != 0);
    Some(FrameHeader {
        kind: StreamKind::Dts,
        len,
        sample_rate: rate,
        samples: (nblks + 1) * 32,
        unit_start: true,
        channel_mask: order.map(|o| mask(&o)).unwrap_or(0),
        bitrate: DTS_KBPS.get(rate_idx).map(|k| k * 1000),
    })
}

/// Kopf an der Stelle `b` (Art wie `kind`).
fn parse(kind: StreamKind, b: &[u8]) -> Option<FrameHeader> {
    match kind {
        StreamKind::Ac3 | StreamKind::Eac3 => parse_ac3(b),
        StreamKind::Dts => parse_dts(b),
    }
}

/// Größte Lücke (Bytes), die beim Suchen des nächsten Rahmens übersprungen wird (Füllbytes,
/// Beschädigung).
const MAX_GAP: usize = 64 * 1024;

/// Sucht alle Rahmen in `data` ab `start` bis `end`. Der erste Rahmen muss bei `start` liegen.
fn scan_frames(data: &[u8], start: usize, end: usize) -> Option<Stream> {
    let first = parse_ac3(&data[start..end]).or_else(|| parse_dts(&data[start..end]))?;
    let kind = first.kind;
    let mut frames = Vec::new();
    let mut pos = start;
    let mut total = 0u64;
    let mut last_end = start;
    while pos < end {
        let h = parse(kind, &data[pos..end]).filter(|h| {
            // AC-3 und E-AC-3 im selben Strom (Teilströme) zulassen
            pos + h.len <= end && (h.kind == kind || kind != StreamKind::Dts)
        });
        match h {
            Some(h) => {
                if h.unit_start {
                    total += u64::from(h.samples);
                }
                frames.push(Frame {
                    offset: pos,
                    header: h,
                });
                pos += h.len;
                last_end = pos;
            }
            None => {
                // nächsten Rahmen suchen (Füllbytes, kaputte Stelle); Schluss am Ende
                let limit = (pos + MAX_GAP).min(end);
                match (pos + 1..limit).find(|&p| parse(kind, &data[p..end]).is_some()) {
                    Some(p) => pos = p,
                    None => break,
                }
            }
        }
    }
    let unit = frames.iter().find(|f| f.header.unit_start)?;
    let kind = if frames.iter().any(|f| f.header.kind == StreamKind::Eac3) {
        StreamKind::Eac3
    } else {
        kind
    };
    Some(Stream {
        kind,
        in_wav: false,
        sample_rate: unit.header.sample_rate,
        channel_mask: unit.header.channel_mask,
        frames,
        total_samples: total,
        audio_bytes: (last_end - start) as u64,
    })
}

/// Länge eines ID3v2-Tags am Anfang (0 ohne).
fn id3v2_len(head: &[u8]) -> usize {
    if head.len() >= 10 && &head[..3] == b"ID3" {
        let size = head[6..10]
            .iter()
            .fold(0usize, |a, &b| (a << 7) | usize::from(b & 0x7f));
        let footer = if head[5] & 0x10 != 0 { 10 } else { 0 };
        10 + size + footer
    } else {
        0
    }
}

/// Lage des `data`-Abschnitts einer WAV-Datei mit 16-Bit-PCM-Stereo.
fn wav_data(data: &[u8]) -> Option<(usize, usize)> {
    if data.len() < 12 || &data[..4] != b"RIFF" || &data[8..12] != b"WAVE" {
        return None;
    }
    let mut p = 12;
    let mut pcm16 = false;
    while p + 8 <= data.len() {
        let id = &data[p..p + 4];
        let n = u32::from_le_bytes(data[p + 4..p + 8].try_into().ok()?) as usize;
        let body = p + 8;
        if id == b"fmt " {
            let f = data.get(body..body + 16)?;
            let tag = u16::from_le_bytes([f[0], f[1]]);
            let ch = u16::from_le_bytes([f[2], f[3]]);
            let bits = u16::from_le_bytes([f[14], f[15]]);
            pcm16 = (tag == 1 || tag == 0xFFFE) && ch == 2 && bits == 16;
        } else if id == b"data" {
            return pcm16.then_some((body, (body + n).min(data.len())));
        }
        p = body.checked_add(n)?.checked_add(n & 1)?;
    }
    None
}

/// Erkennt einen Elementarstrom in `data` (ganze Datei): AC-3/E-AC-3 oder DTS am Anfang
/// (auch hinter einem ID3v2-Tag) oder DTS im `data`-Abschnitt einer WAV-Datei. Verlangt
/// mindestens zwei aufeinanderfolgende Rahmen (bzw. einen, wenn die Datei nur einen enthält).
pub fn scan(data: &[u8]) -> Option<Stream> {
    if let Some((start, end)) = wav_data(data) {
        // DTS-CD: Strom beginnt am Anfang der Daten (selten nach wenigen Nullwörtern)
        let lim = (start + 4096).min(end);
        let at = (start..lim)
            .step_by(2)
            .find(|&p| dts_wire(&data[p..end]).is_some())?;
        let mut s = scan_frames(data, at, end)?;
        if s.kind != StreamKind::Dts || !plausible(&s) {
            return None;
        }
        s.in_wav = true;
        return Some(s);
    }
    let start = id3v2_len(data);
    if start >= data.len() {
        return None;
    }
    let s = scan_frames(data, start, data.len())?;
    plausible(&s).then_some(s)
}

/// Ein Strom gilt als erkannt, wenn sich die ersten Rahmen lückenlos aneinanderreihen.
fn plausible(s: &Stream) -> bool {
    match s.frames.as_slice() {
        [] => false,
        [one] => one.header.len as u64 == s.audio_bytes,
        [a, b, ..] => a.offset + a.header.len == b.offset,
    }
}

/// Liest höchstens so viel, wie zum Erkennen nötig ist, und prüft, ob `path` ein
/// Elementarstrom ist (ohne die ganze Datei zu lesen).
pub fn sniff_file(path: &Path) -> Option<StreamKind> {
    use std::io::Read;
    let mut f = std::fs::File::open(path).ok()?;
    let mut head = Vec::with_capacity(64 * 1024);
    (&mut f).take(64 * 1024).read_to_end(&mut head).ok()?;
    let id3 = id3v2_len(&head);
    if id3 > head.len().saturating_sub(16) {
        // langes ID3v2-Tag: dahinter nachlesen
        let mut rest = Vec::new();
        let mut f = std::fs::File::open(path).ok()?;
        (&mut f)
            .take((id3 + 64 * 1024) as u64)
            .read_to_end(&mut rest)
            .ok()?;
        head = rest;
    }
    let start = if wav_data(&head).is_some() {
        let (s, e) = wav_data(&head)?;
        let lim = (s + 4096).min(e);
        (s..lim)
            .step_by(2)
            .find(|&p| dts_wire(&head[p..e]).is_some())?
    } else {
        id3
    };
    let b = head.get(start..)?;
    let h = parse_ac3(b).or_else(|| parse_dts(b))?;
    if wav_data(&head).is_some() && h.kind != StreamKind::Dts {
        return None;
    }
    // zweiter Rahmen direkt dahinter (falls im gelesenen Stück)
    match b.get(h.len..) {
        Some(next) if next.len() >= 16 => {
            let ok = match h.kind {
                StreamKind::Dts => parse_dts(next).is_some(),
                _ => parse_ac3(next).is_some(),
            };
            ok.then_some(h.kind)
        }
        _ => Some(h.kind),
    }
}

/// Liest und scannt die ganze Datei.
pub fn read_file(path: &Path) -> std::io::Result<Option<(Vec<u8>, Stream)>> {
    let data = std::fs::read(path)?;
    Ok(scan(&data).map(|s| (data, s)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Minimaler AC-3-Rahmen: 48 kHz, 192 kbit/s, `acmod`, `lfeon`.
    fn ac3_frame(acmod: u8, lfe: bool) -> Vec<u8> {
        let mut f = vec![0u8; 768];
        f[0] = 0x0B;
        f[1] = 0x77;
        f[4] = 20; // fscod 0, frmsizecod 20 → 192 kbit/s
        f[5] = 8 << 3; // bsid 8
                       // acmod (3) + Mischpegel je nach acmod + lfeon
        let mut bits: Vec<u8> = (0..3).rev().map(|i| (acmod >> i) & 1).collect();
        if acmod & 1 != 0 && acmod != 1 {
            bits.extend([0, 0]);
        }
        if acmod & 4 != 0 {
            bits.extend([0, 0]);
        }
        if acmod == 2 {
            bits.extend([0, 0]);
        }
        bits.push(u8::from(lfe));
        for (i, b) in bits.iter().enumerate() {
            f[6 + i / 8] |= b << (7 - i % 8);
        }
        f
    }

    #[test]
    fn ac3_header_and_layout() {
        let h = parse_ac3(&ac3_frame(7, true)).unwrap();
        assert_eq!(h.len, 768);
        assert_eq!(h.sample_rate, 48_000);
        assert_eq!(h.bitrate, Some(192_000));
        assert_eq!(h.channels(), 6);
        assert_eq!(h.channel_mask, 0b110_0000_1111);
        assert_eq!(parse_ac3(&ac3_frame(2, false)).unwrap().channel_mask, 0b11);
        assert_eq!(parse_ac3(&ac3_frame(1, false)).unwrap().channel_mask, 0b100);
    }

    #[test]
    fn ac3_stream_scan_and_gap() {
        let mut data = b"ID3\x03\0\0\0\0\0\x02xx".to_vec();
        for _ in 0..3 {
            data.extend(ac3_frame(2, false));
        }
        data.extend([0u8; 10]); // Füllbytes
        data.extend(ac3_frame(2, false));
        let s = scan(&data).unwrap();
        assert_eq!(s.kind, StreamKind::Ac3);
        assert_eq!(s.frames.len(), 4);
        assert_eq!(s.total_samples, 4 * 1536);
        assert_eq!(s.frames[3].offset, 12 + 3 * 768 + 10);
        assert!(scan(&data[12 + 5..]).is_none(), "ohne Rahmenanfang");
        assert!(scan(b"0123456789").is_none());
    }

    #[test]
    fn ac3_44k_frame_sizes() {
        let mut f = ac3_frame(2, false);
        f[4] = 0x40; // fscod 1, frmsizecod 0 → 32 kbit/s, 69 Wörter
        assert_eq!(parse_ac3(&f).unwrap().len, 138);
        f[4] = 0x41;
        assert_eq!(parse_ac3(&f).unwrap().len, 140);
    }

    /// DTS-Kopf (16 Bit big endian): 48 kHz, 512 Samples, 5.1.
    fn dts_frame() -> Vec<u8> {
        let fsize = 1006usize;
        let mut f = vec![0u8; fsize];
        f[..4].copy_from_slice(&[0x7F, 0xFE, 0x80, 0x01]);
        let fields: [(u32, usize); 9] = [
            (1, 1),                   // FTYPE
            (31, 5),                  // SHORT
            (0, 1),                   // CPF
            (15, 7),                  // NBLKS
            ((fsize - 1) as u32, 14), // FSIZE
            (9, 6),                   // AMODE
            (13, 4),                  // SFREQ 48 kHz
            (15, 5),                  // RATE 768 kbit/s
            (0, 10),                  // Flags
        ];
        let mut pos = 32;
        let mut put = |v: u32, n: usize| {
            for i in (0..n).rev() {
                f[pos / 8] |= (((v >> i) & 1) as u8) << (7 - pos % 8);
                pos += 1;
            }
        };
        for (v, n) in fields {
            put(v, n);
        }
        put(2, 2); // LFF
        f
    }

    #[test]
    fn dts_header_all_wires() {
        let be = dts_frame();
        let h = parse_dts(&be).unwrap();
        assert_eq!(h.sample_rate, 48_000);
        assert_eq!(h.samples, 512);
        assert_eq!(h.len, 1006);
        assert_eq!(h.bitrate, Some(768_000));
        assert_eq!(h.channel_mask, 0b110_0000_1111);
        assert_eq!(dts_order(9, true).unwrap(), vec![FC, FL, FR, SL, SR, LFE]);
        let le: Vec<u8> = be
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|w| [w[1], w[0]])
            .collect();
        assert_eq!(parse_dts(&le).unwrap().len, 1006);
        // 14 Bit: Bits in 14er-Gruppen auf 16-Bit-Wörter, Vorzeichen in den obersten zwei
        let mut w14 = Vec::new();
        let (mut acc, mut n) = (0u64, 0);
        for &b in &be {
            acc = (acc << 8) | u64::from(b);
            n += 8;
            while n >= 14 {
                n -= 14;
                let v = ((acc >> n) & 0x3FFF) as u16;
                let v = if v & 0x2000 != 0 { v | 0xC000 } else { v };
                w14.push(v);
            }
        }
        if n > 0 {
            w14.push(((acc << (14 - n)) & 0x3FFF) as u16);
        }
        let b14: Vec<u8> = w14.iter().flat_map(|w| w.to_be_bytes()).collect();
        let l14: Vec<u8> = w14.iter().flat_map(|w| w.to_le_bytes()).collect();
        let h14 = parse_dts(&b14).unwrap();
        assert_eq!(h14.len, b14.len());
        assert_eq!(parse_dts(&l14).unwrap(), h14);
        // in WAV
        let mut wav =
            b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x02\0\x44\xac\0\0\x10\xb1\x02\0\x04\0\x10\0data"
                .to_vec();
        let body: Vec<u8> = [l14.clone(), l14.clone()].concat();
        wav.extend((body.len() as u32).to_le_bytes());
        wav.extend(&body);
        let s = scan(&wav).unwrap();
        assert!(s.in_wav);
        assert_eq!(s.frames.len(), 2);
        assert_eq!(s.total_samples, 1024);
    }
}
