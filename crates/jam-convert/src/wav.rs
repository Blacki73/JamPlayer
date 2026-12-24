//! Eigener WAV-Schreiber (PCM 16/24 bit, Little Endian).
//!
//! Bis 2 Kanäle und 16 bit `WAVE_FORMAT_PCM`, sonst `WAVE_FORMAT_EXTENSIBLE` mit der
//! Standard-Kanalmaske der ersten N Lautsprecher. Die Längen im Kopf werden beim
//! Abschließen eingetragen.

use std::fs::File;
use std::io::{self, BufWriter, Seek, SeekFrom, Write};
use std::path::Path;

/// PCM-Untertyp-GUID von `WAVE_FORMAT_EXTENSIBLE` (ohne die ersten 2 Bytes = Formatcode 1).
const PCM_GUID_TAIL: [u8; 14] = [
    0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71,
];

/// Kopf einer WAV-Datei bis einschließlich der Länge des `data`-Chunks; `data_len`
/// `u32::MAX` heißt „Länge offen“ (Strom, dann auch die RIFF-Länge `u32::MAX`).
pub fn header(rate: u32, channels: u16, bits: u8, data_len: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity(68);
    let block = u16::from(bits / 8) * channels;
    let extensible = channels > 2 || bits > 16;
    let fmt_len: u32 = if extensible { 40 } else { 16 };
    let riff = if data_len == u32::MAX {
        u32::MAX
    } else {
        (4 + 8 + fmt_len + 8).saturating_add(data_len)
    };
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&fmt_len.to_le_bytes());
    out.extend_from_slice(&(if extensible { 0xFFFEu16 } else { 1 }).to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * u32::from(block)).to_le_bytes());
    out.extend_from_slice(&block.to_le_bytes());
    out.extend_from_slice(&u16::from(bits).to_le_bytes());
    if extensible {
        out.extend_from_slice(&22u16.to_le_bytes());
        out.extend_from_slice(&u16::from(bits).to_le_bytes());
        let mask: u32 = if channels >= 18 {
            0x3FFFF
        } else {
            (1u32 << channels) - 1
        };
        out.extend_from_slice(&mask.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&PCM_GUID_TAIL);
    }
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    out
}

/// Schreibt eine WAV-Datei in Blöcken.
pub struct WavWriter {
    out: BufWriter<File>,
    bits: u8,
    data_bytes: u64,
    /// Stelle der RIFF-Länge und der data-Länge
    riff_at: u64,
    data_at: u64,
}

impl WavWriter {
    /// Datei `path` anlegen (überschreibt) und den Kopf schreiben.
    pub fn create(path: &Path, rate: u32, channels: u16, bits: u8) -> io::Result<WavWriter> {
        if !(bits == 16 || bits == 24) || channels == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "nur 16/24 bit, mindestens 1 Kanal",
            ));
        }
        let head = header(rate, channels, bits, 0);
        let mut out = BufWriter::new(File::create(path)?);
        out.write_all(&head)?;
        let riff_at = 4;
        let data_at = head.len() as u64 - 4;
        Ok(WavWriter {
            out,
            bits,
            data_bytes: 0,
            riff_at,
            data_at,
        })
    }

    /// Verschachtelte Samples (−1…1) anhängen.
    pub fn write(&mut self, samples: &[f32]) -> io::Result<()> {
        let mut buf = Vec::with_capacity(samples.len() * usize::from(self.bits / 8));
        encode_pcm(samples, self.bits, &mut buf);
        self.out.write_all(&buf)?;
        self.data_bytes += buf.len() as u64;
        Ok(())
    }

    /// Verschachtelte Ganzzahlen (16/24 bit wie beim Anlegen) anhängen.
    pub fn write_int(&mut self, samples: &[i32]) -> io::Result<()> {
        let mut buf = Vec::with_capacity(samples.len() * usize::from(self.bits / 8));
        crate::pcm::to_le(samples, self.bits, &mut buf);
        self.out.write_all(&buf)?;
        self.data_bytes += buf.len() as u64;
        Ok(())
    }

    /// Längen eintragen und schließen.
    pub fn finish(mut self) -> io::Result<()> {
        // Füllbyte bei ungerader Länge (24 bit, ungerade Kanal-/Framezahl)
        if self.data_bytes % 2 == 1 {
            self.out.write_all(&[0])?;
        }
        let data = u32::try_from(self.data_bytes)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "WAV größer als 4 GiB"))?;
        let total = self.out.stream_position()?;
        self.out.seek(SeekFrom::Start(self.data_at))?;
        self.out.write_all(&data.to_le_bytes())?;
        self.out.seek(SeekFrom::Start(self.riff_at))?;
        self.out.write_all(&((total - 8) as u32).to_le_bytes())?;
        self.out.flush()?;
        self.out.get_ref().sync_all()
    }
}

/// `f32` (−1…1) als vorzeichenbehaftete Ganzzahlen mit `bits` (16/24), Little Endian, an
/// `out` anhängen. Gerundet, nicht gedithert: eine 16-bit-Quelle kommt bitgenau zurück.
pub fn encode_pcm(samples: &[f32], bits: u8, out: &mut Vec<u8>) {
    match bits {
        24 => {
            for &x in samples {
                let v = (f64::from(x) * 8_388_608.0)
                    .round()
                    .clamp(-8_388_608.0, 8_388_607.0) as i32;
                out.extend_from_slice(&v.to_le_bytes()[..3]);
            }
        }
        _ => {
            for &x in samples {
                let v = (f64::from(x) * 32768.0).round().clamp(-32768.0, 32767.0) as i16;
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pcm_rounding_and_limits() {
        let mut b = Vec::new();
        encode_pcm(&[0.0, 1.0, -1.0, 0.5, 1.0 / 32768.0], 16, &mut b);
        assert_eq!(b, [0, 0, 0xFF, 0x7F, 0, 0x80, 0, 0x40, 1, 0]);
        b.clear();
        encode_pcm(&[-1.0 / 8_388_608.0, 2.0], 24, &mut b);
        assert_eq!(b, [0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x7F]);
    }

    #[test]
    fn header_and_lengths() {
        let dir = std::env::temp_dir().join(format!("jam-conv-wav-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("a.wav");
        let mut w = WavWriter::create(&p, 48000, 1, 24).unwrap();
        w.write(&[0.25; 3]).unwrap();
        w.finish().unwrap();
        let d = std::fs::read(&p).unwrap();
        // 12 RIFF + 48 fmt (extensible) + 8 data-Kopf + 9 Daten + 1 Füllbyte
        assert_eq!(d.len(), 78);
        assert_eq!(&d[0..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(d[4..8].try_into().unwrap()), 70);
        assert_eq!(u16::from_le_bytes(d[20..22].try_into().unwrap()), 0xFFFE);
        assert_eq!(&d[60..64], b"data");
        assert_eq!(u32::from_le_bytes(d[64..68].try_into().unwrap()), 9);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
