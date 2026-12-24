//! Verlustfreie Formate neben symphonia (F2, Rückfragen 376–379): WavPack (`oxideav-wavpack`,
//! auch Hybrid mit `.wvc`), TTA (`oxideav-tta`, 8 Bit eigene Umsetzung `tta8`, F6c) und
//! Monkey's Audio (`oxideav-ape`).
//!
//! Die Crates arbeiten auf dem Bytepuffer der ganzen Datei; die Datei wird beim Öffnen gelesen.
//! Dekodiert wird je Block bzw. Rahmen; Spulen ist sample-genau, die Länge steht im Format
//! (kein Auffüllen, also lückenlos). Beschädigte Daten ergeben Fehler, keine Panik.

use std::path::Path;

use crate::error::{AudioError, Result};

/// Erkanntes Format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    WavPack,
    Tta,
    Ape,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::WavPack => "WavPack",
            Kind::Tta => "TTA",
            Kind::Ape => "Monkey's Audio",
        }
    }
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

/// Format an der Kennung `m` (die ersten vier Bytes des Datenstroms).
fn magic_kind(m: &[u8]) -> Option<Kind> {
    match m {
        b"wvpk" => Some(Kind::WavPack),
        b"TTA1" => Some(Kind::Tta),
        b"MAC " | b"MACF" => Some(Kind::Ape),
        _ => None,
    }
}

/// Format an der Kennung erkennen (auch hinter einem ID3v2-Tag, soweit `head` reicht).
pub fn sniff(head: &[u8]) -> Option<Kind> {
    let skip = id3v2_len(head);
    magic_kind(head.get(skip..skip.checked_add(4)?)?)
}

/// Format der Datei `path` (`None`: keines der drei).
pub fn sniff_file(path: &Path) -> Option<Kind> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(path).ok()?;
    let mut head = Vec::with_capacity(64);
    (&mut f).take(64).read_to_end(&mut head).ok()?;
    let skip = id3v2_len(&head);
    let mut m = [0u8; 4];
    match head.get(skip..skip + 4) {
        Some(s) => m.copy_from_slice(s),
        None => {
            f.seek(SeekFrom::Start(skip as u64)).ok()?;
            f.read_exact(&mut m).ok()?;
        }
    }
    magic_kind(&m)
}

/// Obergrenze für einen auf einmal dekodierten Block (Samples über alle Kanäle), gegen
/// riesige Zuteilungen aus beschädigten Kopfdaten.
const MAX_BLOCK_SAMPLES: u64 = 1 << 26;

enum Source {
    WavPack {
        data: Vec<u8>,
        wvc: Option<Vec<u8>>,
        index: oxideav_wavpack::StreamIndex,
        first: u64,
    },
    Tta {
        data: Vec<u8>,
        header: oxideav_tta::StreamHeader,
        frames: Vec<oxideav_tta::FrameDescriptor>,
        frame_len: u64,
    },
    Ape {
        data: Vec<u8>,
        info: oxideav_ape::FileInfo,
    },
    /// TTA mit 8 Bit (eigene Dekodierung, Antwort 377)
    Tta8 {
        data: Vec<u8>,
        tta: crate::tta8::Tta,
    },
}

/// Technische Daten des Stroms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamFormat {
    pub kind: Kind,
    pub sample_rate: u32,
    pub channels: u16,
    /// Anzeige-Bittiefe (bei WavPack ohne Verschiebung)
    pub bits: u32,
    pub float: bool,
    /// Frames insgesamt
    pub frames: u64,
    /// WAVE-Lautsprechermaske, falls bekannt
    pub channel_mask: Option<u32>,
    /// Verlustbehaftet (WavPack-Hybrid ohne `.wvc`)
    pub lossy: bool,
}

/// Dekoder für eine Datei in einem der drei Formate.
pub struct Lossless {
    src: Source,
    pub format: StreamFormat,
    /// Bits für die Umrechnung in `f32` (Containerbreite)
    scale_bits: u32,
    /// nächstes auszugebendes Frame
    pos: u64,
    buf: Vec<i32>,
}

fn dec<E: std::fmt::Display>(e: E) -> AudioError {
    AudioError::Decode(e.to_string())
}

fn check_layout(rate: u32, channels: u16, bits: u32) -> Result<()> {
    if rate == 0 || channels == 0 || !(1..=32).contains(&bits) {
        return Err(AudioError::Decode(format!(
            "ungültiger Kopf ({rate} Hz, {channels} Kanäle, {bits} Bit)"
        )));
    }
    Ok(())
}

impl Lossless {
    /// Öffnet `path` (Format `kind`, siehe [`sniff_file`]).
    pub fn open(path: &Path, kind: Kind) -> Result<Lossless> {
        let data = std::fs::read(path)?;
        match kind {
            Kind::WavPack => {
                let wvc_path = path.with_extension("wvc");
                let wvc = if wvc_path.is_file() {
                    Some(std::fs::read(&wvc_path)?)
                } else {
                    None
                };
                Self::wavpack(data, wvc)
            }
            Kind::Tta => Self::tta(data),
            Kind::Ape => Self::ape(data),
        }
    }

    fn wavpack(data: Vec<u8>, wvc: Option<Vec<u8>>) -> Result<Lossless> {
        let index = oxideav_wavpack::StreamIndex::scan(&data).map_err(dec)?;
        if !index.is_seekable() {
            return Err(AudioError::Decode(
                "WavPack: Blockkette unterbrochen".into(),
            ));
        }
        let block = oxideav_wavpack::first_audio_block(&data)
            .map_err(dec)?
            .ok_or_else(|| AudioError::Decode("WavPack: keine Audiodaten".into()))?;
        let flags = block.header().flags;
        if flags.is_dsd() {
            return Err(AudioError::Unsupported("DSD in WavPack".into()));
        }
        let float = block.is_float();
        let rate = oxideav_wavpack::stream_sample_rate(&data)
            .map_err(dec)?
            .ok_or_else(|| AudioError::Unsupported("WavPack: Abtastrate unbekannt".into()))?;
        let channels = u16::try_from(index.channels())
            .map_err(|_| AudioError::Unsupported("WavPack: zu viele Kanäle".into()))?;
        let mask = oxideav_wavpack::stream_channel_geometry(&data)
            .ok()
            .flatten()
            .map(|g| g.mask)
            .filter(|&m| m != 0);
        let container = u32::from(flags.bytes_per_sample()) * 8;
        let bits = if float {
            32
        } else {
            u32::from(flags.effective_bit_depth()).max(1)
        };
        check_layout(rate, channels, container)?;
        let lossy = flags.is_lossy() && wvc.is_none();
        let first = index.first_frame();
        let format = StreamFormat {
            kind: Kind::WavPack,
            sample_rate: rate,
            channels,
            bits,
            float,
            frames: index.frame_count(),
            channel_mask: mask,
            lossy,
        };
        Ok(Lossless {
            src: Source::WavPack {
                data,
                wvc,
                index,
                first,
            },
            format,
            scale_bits: container,
            pos: 0,
            buf: Vec::new(),
        })
    }

    fn tta(data: Vec<u8>) -> Result<Lossless> {
        let at = id3v2_len(&data);
        if data.get(at..at + 4) == Some(b"TTA1") && data.get(at + 8..at + 10) == Some(&[8, 0]) {
            return Self::tta8(data, at);
        }
        let (header, frames) = {
            let d = oxideav_tta::Decoder::new(&data).map_err(|e| match e {
                oxideav_tta::Error::UnsupportedBitDepth(b) => {
                    AudioError::Unsupported(format!("TTA mit {b} Bit"))
                }
                oxideav_tta::Error::PasswordRequired => {
                    AudioError::Unsupported("verschlüsseltes TTA".into())
                }
                e => dec(e),
            })?;
            (d.header, d.frames.clone())
        };
        let bits = u32::from(header.bits_per_sample);
        check_layout(header.sample_rate, header.channels, bits)?;
        let frame_len = u64::from(header.regular_frame_samples().max(1));
        let format = StreamFormat {
            kind: Kind::Tta,
            sample_rate: header.sample_rate,
            channels: header.channels,
            bits,
            float: false,
            frames: u64::from(header.total_samples),
            channel_mask: None,
            lossy: false,
        };
        Ok(Lossless {
            src: Source::Tta {
                data,
                header,
                frames,
                frame_len,
            },
            format,
            scale_bits: bits,
            pos: 0,
            buf: Vec::new(),
        })
    }

    fn tta8(data: Vec<u8>, at: usize) -> Result<Lossless> {
        let tta = crate::tta8::Tta::parse(&data, at)?;
        check_layout(tta.sample_rate, tta.channels, 8)?;
        let format = StreamFormat {
            kind: Kind::Tta,
            sample_rate: tta.sample_rate,
            channels: tta.channels,
            bits: 8,
            float: false,
            frames: u64::from(tta.total),
            channel_mask: None,
            lossy: false,
        };
        Ok(Lossless {
            src: Source::Tta8 { data, tta },
            format,
            scale_bits: 8,
            pos: 0,
            buf: Vec::new(),
        })
    }

    fn ape(mut data: Vec<u8>) -> Result<Lossless> {
        let junk = id3v2_len(&data);
        // Gleitkomma (H5, Rückfrage 446): Kennung `MACF`, sonst wie 32 Bit Ganzzahl; die Wörter
        // werden nach dem Dekodieren zurückgewandelt (`ape_float`)
        let float = data.get(junk..junk + 4) == Some(b"MACF");
        if float {
            data[junk + 3] = b' ';
        }
        let info = oxideav_ape::FileInfo::parse_at(&data, junk).map_err(dec)?;
        // Prüft auch, dass die Daten vollständig sind
        oxideav_ape::ApeDecoder::from_parsed(&data, info.clone()).map_err(dec)?;
        let bits = u32::from(info.bits_per_sample);
        if float && bits != 32 {
            return Err(AudioError::Decode(
                "Monkey's Audio: Gleitkomma ohne 32 Bit".into(),
            ));
        }
        check_layout(info.sample_rate, info.channels, bits)?;
        let mask = wav_channel_mask(&info.wav_header);
        let format = StreamFormat {
            kind: Kind::Ape,
            sample_rate: info.sample_rate,
            channels: info.channels,
            bits,
            float,
            frames: info.total_blocks(),
            channel_mask: mask,
            lossy: false,
        };
        Ok(Lossless {
            src: Source::Ape { data, info },
            format,
            scale_bits: bits,
            pos: 0,
            buf: Vec::new(),
        })
    }

    /// Hängt die nächsten Samples (verschachtelt, `f32`) an `out` an; `Ok(false)` am Ende.
    pub fn decode_next(&mut self, out: &mut Vec<f32>) -> Result<bool> {
        if self.pos >= self.format.frames {
            return Ok(false);
        }
        let ch = usize::from(self.format.channels);
        let skip = self.decode_block()?;
        let have = (self.buf.len() / ch) as u64;
        if skip >= have {
            return Err(AudioError::Decode("Block kürzer als angegeben".into()));
        }
        let take = (have - skip).min(self.format.frames - self.pos);
        let from = skip as usize * ch;
        let to = from + take as usize * ch;
        if self.format.float {
            out.extend(self.buf[from..to].iter().map(|&s| f32::from_bits(s as u32)));
        } else {
            let scale = 1.0 / (1u64 << (self.scale_bits - 1)) as f32;
            out.extend(self.buf[from..to].iter().map(|&s| s as f32 * scale));
        }
        self.pos += take;
        Ok(true)
    }

    /// Dekodiert den Block bzw. Rahmen mit `self.pos` nach `self.buf`; liefert, wie viele
    /// Frames am Anfang vor `self.pos` liegen.
    fn decode_block(&mut self) -> Result<u64> {
        let ch = u64::from(self.format.channels);
        match &self.src {
            Source::WavPack {
                data,
                wvc,
                index,
                first,
            } => {
                let abs = first + self.pos;
                let set = index
                    .set_for_frame(abs)
                    .ok_or_else(|| AudioError::Decode("WavPack: Position ohne Block".into()))?;
                let n = set.end_frame() - abs;
                if n.saturating_mul(ch) > MAX_BLOCK_SAMPLES {
                    return Err(AudioError::Decode("WavPack: Block zu groß".into()));
                }
                self.buf = match wvc {
                    Some(c) => oxideav_wavpack::decode_range_with_correction_bounded(
                        data,
                        index,
                        c,
                        abs,
                        n,
                        MAX_BLOCK_SAMPLES,
                    ),
                    None => oxideav_wavpack::decode_range_bounded(
                        data,
                        index,
                        abs,
                        n,
                        MAX_BLOCK_SAMPLES,
                    ),
                }
                .map_err(dec)?;
                Ok(0)
            }
            Source::Tta {
                data,
                header,
                frames,
                frame_len,
            } => {
                let i = (self.pos / frame_len) as usize;
                let fd = frames
                    .get(i)
                    .ok_or_else(|| AudioError::Decode("TTA: Rahmen fehlt".into()))?;
                let start = usize::try_from(fd.file_offset).map_err(dec)?;
                let end = start.saturating_add(fd.disk_size as usize);
                let bytes = data
                    .get(start..end)
                    .ok_or_else(|| AudioError::Decode("TTA: Datei gekürzt".into()))?;
                self.buf = oxideav_tta::decode_frame(header, fd, bytes).map_err(dec)?;
                Ok(self.pos - i as u64 * frame_len)
            }
            Source::Tta8 { data, tta } => {
                let len = u64::from(tta.frame_len);
                let i = (self.pos / len) as usize;
                self.buf = tta.decode_frame(data, i)?;
                Ok(self.pos - i as u64 * len)
            }
            Source::Ape { data, info } => {
                let per = u64::from(info.blocks_per_frame.max(1));
                let i = u32::try_from(self.pos / per).map_err(dec)?;
                let bytes = oxideav_ape::ApeDecoder::from_parsed(data, info.clone())
                    .map_err(dec)?
                    .with_output_limit(MAX_BLOCK_SAMPLES * 4)
                    .decode_frame_bytes(i)
                    .map_err(dec)?;
                self.buf = pcm_to_i32(&bytes, info.bits_per_sample);
                if self.format.float {
                    for s in &mut self.buf {
                        *s = ape_float(*s as u32) as i32;
                    }
                }
                Ok(self.pos - u64::from(i) * per)
            }
        }
    }

    /// Springt genau zu Frame `frame` (höchstens ans Ende); liefert die neue Lage.
    pub fn seek_frame(&mut self, frame: u64) -> u64 {
        self.pos = frame.min(self.format.frames);
        self.pos
    }
}

/// Gleitkomma-APE (`MACF`): dekodiertes 32-Bit-Wort → IEEE-754-Bits. Ermittelt durch
/// Beobachtung des Werkzeugs `mac` an eigenen Dateien (alle Bitmuster, Rückfrage 446): das Wort
/// ist `f ^ 0x3C000000`, bei gesetztem Vorzeichen zusätzlich mit umgekehrtem Betrag
/// (`^ 0x7FFFFFFF`), damit benachbarte Werte benachbarte Ganzzahlen bleiben.
fn ape_float(w: u32) -> u32 {
    let t = w ^ 0x3C00_0000;
    if t & 0x8000_0000 != 0 {
        t ^ 0x7FFF_FFFF
    } else {
        t
    }
}

/// WAV-PCM (wie im `data`-Abschnitt: 8 Bit ohne Vorzeichen, sonst mit, little endian) → i32.
fn pcm_to_i32(b: &[u8], bits: u16) -> Vec<i32> {
    match bits.div_ceil(8) {
        1 => b.iter().map(|&x| i32::from(x) - 128).collect(),
        2 => b
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&s| i32::from(i16::from_le_bytes(s)))
            .collect(),
        3 => b
            .as_chunks::<3>()
            .0
            .iter()
            .map(|s| i32::from_le_bytes([0, s[0], s[1], s[2]]) >> 8)
            .collect(),
        _ => b
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&s| i32::from_le_bytes(s))
            .collect(),
    }
}

/// Lautsprechermaske aus einem gespeicherten WAV-Kopf (WAVE_FORMAT_EXTENSIBLE).
fn wav_channel_mask(h: &[u8]) -> Option<u32> {
    let mut p = 12;
    while p + 8 <= h.len() {
        let n = u32::from_le_bytes(h[p + 4..p + 8].try_into().ok()?) as usize;
        if &h[p..p + 4] == b"fmt " {
            let c = h.get(p + 8..p + 8 + n)?;
            if n >= 24 && u16::from_le_bytes([c[0], c[1]]) == 0xFFFE {
                return Some(u32::from_le_bytes(c[20..24].try_into().ok()?)).filter(|&m| m != 0);
            }
            return None;
        }
        p = p.checked_add(8 + n + (n & 1))?;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sniff_magic_and_id3() {
        assert_eq!(sniff(b"wvpk...."), Some(Kind::WavPack));
        assert_eq!(sniff(b"TTA1\x01\x00"), Some(Kind::Tta));
        assert_eq!(sniff(b"MAC \x96\x0f"), Some(Kind::Ape));
        assert_eq!(sniff(b"MACF\x96\x0f"), Some(Kind::Ape));
        assert_eq!(sniff(b"RIFF...."), None);
        assert_eq!(sniff(b""), None);
        // ID3v2 mit 5 Byte Inhalt, danach TTA1
        let mut v = b"ID3\x04\x00\x00\x00\x00\x00\x05".to_vec();
        v.extend_from_slice(&[0; 5]);
        v.extend_from_slice(b"TTA1");
        assert_eq!(sniff(&v), Some(Kind::Tta));
        // Kennung jenseits der ersten 64 Byte (Datei)
        let dir = std::env::temp_dir().join(format!("jam-sniff-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("x.bin");
        let mut d = b"ID3\x04\x00\x00\x00\x00\x01\x00".to_vec();
        d.resize(138, 0);
        d.extend_from_slice(b"MAC \x96\x0f");
        std::fs::write(&f, &d).unwrap();
        assert_eq!(sniff_file(&f), Some(Kind::Ape));
        std::fs::write(&f, b"ID3").unwrap();
        assert_eq!(sniff_file(&f), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn garbage_is_error_not_panic() {
        for d in [
            b"wvpk".to_vec(),
            b"TTA1\x01\x00\x02\x00\x10\x00".to_vec(),
            b"MAC \x96\x0f\x98".to_vec(),
            b"MACF\x96\x0f".to_vec(),
        ] {
            assert!(Lossless::wavpack(d.clone(), None).is_err());
            assert!(Lossless::tta(d.clone()).is_err());
            assert!(Lossless::ape(d).is_err());
        }
    }

    #[test]
    fn pcm_conversion() {
        assert_eq!(pcm_to_i32(&[0, 128, 255], 8), vec![-128, 0, 127]);
        assert_eq!(
            pcm_to_i32(&[0xff, 0x7f, 0x00, 0x80], 16),
            vec![32767, -32768]
        );
        assert_eq!(pcm_to_i32(&[0xff, 0xff, 0xff], 24), vec![-1]);
        assert_eq!(pcm_to_i32(&[1, 0, 0, 0x80], 32), vec![i32::MIN + 1]);
    }

    #[test]
    fn mask_from_wav_header() {
        let mut h = b"RIFF\0\0\0\0WAVEfmt \x28\0\0\0".to_vec();
        let mut fmt = vec![0u8; 40];
        fmt[0..2].copy_from_slice(&0xFFFEu16.to_le_bytes());
        fmt[20..24].copy_from_slice(&0x3Fu32.to_le_bytes());
        h.extend_from_slice(&fmt);
        assert_eq!(wav_channel_mask(&h), Some(0x3F));
        assert_eq!(wav_channel_mask(b"RIFF"), None);
    }
}
