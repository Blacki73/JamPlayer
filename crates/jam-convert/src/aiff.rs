//! Eigener AIFF-Schreiber (F5; PCM 16/24 bit, Big Endian).
//!
//! Aufbau nach Apple „Audio Interchange File Format“ 1.3: `FORM`-Chunk mit Typ `AIFF`,
//! `COMM` (Kanäle, Anzahl der Frames, Bits, Abtastrate als 80-bit-Gleitkommazahl) und `SSND`
//! (Offset 0, Blockgröße 0, Samples). Frames und Längen werden beim Abschließen eingetragen.
//! Tags (ID3v2 im `ID3 `-Chunk) schreibt danach `jam-tags`.

use std::fs::File;
use std::io::{self, BufWriter, Seek, SeekFrom, Write};
use std::path::Path;

use crate::pcm::to_be;

/// Schreibt eine AIFF-Datei in Blöcken.
pub struct AiffWriter {
    out: BufWriter<File>,
    bits: u8,
    channels: u16,
    data_bytes: u64,
    buf: Vec<u8>,
}

/// Stelle der Frame-Anzahl im `COMM`-Chunk.
const FRAMES_AT: u64 = 12 + 8 + 2;
/// Stelle der Länge des `SSND`-Chunks.
const SSND_LEN_AT: u64 = 12 + 26 + 4;
/// Länge des Kopfs bis zu den Samples.
const HEADER: u64 = 12 + 26 + 16;

/// `rate` als 80-bit-Gleitkommazahl (IEEE 754 erweitert, Big Endian).
pub fn extended(rate: u32) -> [u8; 10] {
    let mut b = [0u8; 10];
    if rate == 0 {
        return b;
    }
    let m = u64::from(rate);
    let e = 63 - m.leading_zeros();
    let mantissa = m << (63 - e);
    b[..2].copy_from_slice(&(16383 + e as u16).to_be_bytes());
    b[2..].copy_from_slice(&mantissa.to_be_bytes());
    b
}

impl AiffWriter {
    /// Datei `path` anlegen (überschreibt) und den Kopf schreiben.
    pub fn create(path: &Path, rate: u32, channels: u16, bits: u8) -> io::Result<AiffWriter> {
        if !(bits == 16 || bits == 24) || channels == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "nur 16/24 bit, mindestens 1 Kanal",
            ));
        }
        let mut out = BufWriter::new(File::create(path)?);
        out.write_all(b"FORM")?;
        out.write_all(&0u32.to_be_bytes())?;
        out.write_all(b"AIFF")?;
        out.write_all(b"COMM")?;
        out.write_all(&18u32.to_be_bytes())?;
        out.write_all(&channels.to_be_bytes())?;
        out.write_all(&0u32.to_be_bytes())?;
        out.write_all(&u16::from(bits).to_be_bytes())?;
        out.write_all(&extended(rate))?;
        out.write_all(b"SSND")?;
        out.write_all(&8u32.to_be_bytes())?;
        out.write_all(&0u32.to_be_bytes())?;
        out.write_all(&0u32.to_be_bytes())?;
        Ok(AiffWriter {
            out,
            bits,
            channels,
            data_bytes: 0,
            buf: Vec::new(),
        })
    }

    /// Verschachtelte Samples anhängen.
    pub fn write(&mut self, samples: &[i32]) -> io::Result<()> {
        self.buf.clear();
        to_be(samples, self.bits, &mut self.buf);
        self.out.write_all(&self.buf)?;
        self.data_bytes += self.buf.len() as u64;
        Ok(())
    }

    /// Längen eintragen und schließen.
    pub fn finish(mut self) -> io::Result<()> {
        if self.data_bytes % 2 == 1 {
            self.out.write_all(&[0])?;
        }
        let too_big = || io::Error::new(io::ErrorKind::InvalidData, "AIFF größer als 4 GiB");
        let frame = u64::from(self.bits / 8) * u64::from(self.channels);
        let frames = u32::try_from(self.data_bytes / frame).map_err(|_| too_big())?;
        let ssnd = u32::try_from(self.data_bytes + 8).map_err(|_| too_big())?;
        let total = self.out.stream_position()?;
        let form = u32::try_from(total - 8).map_err(|_| too_big())?;
        debug_assert!(total >= HEADER);
        self.out.seek(SeekFrom::Start(FRAMES_AT))?;
        self.out.write_all(&frames.to_be_bytes())?;
        self.out.seek(SeekFrom::Start(SSND_LEN_AT))?;
        self.out.write_all(&ssnd.to_be_bytes())?;
        self.out.seek(SeekFrom::Start(4))?;
        self.out.write_all(&form.to_be_bytes())?;
        self.out.flush()?;
        self.out.get_ref().sync_all()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_as_extended() {
        // 44100 = 0xAC44 · 2^0 → Exponent 16383 + 15
        assert_eq!(extended(44100), [0x40, 0x0E, 0xAC, 0x44, 0, 0, 0, 0, 0, 0]);
        assert_eq!(extended(48000)[..4], [0x40, 0x0E, 0xBB, 0x80]);
        assert_eq!(extended(1), [0x3F, 0xFF, 0x80, 0, 0, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn header_and_lengths() {
        let dir = std::env::temp_dir().join(format!("jam-conv-aiff-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("a.aiff");
        let mut w = AiffWriter::create(&p, 48000, 1, 24).unwrap();
        w.write(&[1, -1, 0x123456]).unwrap();
        w.finish().unwrap();
        let d = std::fs::read(&p).unwrap();
        // 54 Kopf + 9 Daten + 1 Füllbyte
        assert_eq!(d.len(), 64);
        assert_eq!(&d[0..4], b"FORM");
        assert_eq!(u32::from_be_bytes(d[4..8].try_into().unwrap()), 56);
        assert_eq!(&d[8..16], b"AIFFCOMM");
        assert_eq!(u32::from_be_bytes(d[22..26].try_into().unwrap()), 3);
        assert_eq!(&d[38..42], b"SSND");
        assert_eq!(u32::from_be_bytes(d[42..46].try_into().unwrap()), 17);
        assert_eq!(d[54..63], [0, 0, 1, 0xFF, 0xFF, 0xFF, 0x12, 0x34, 0x56]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
