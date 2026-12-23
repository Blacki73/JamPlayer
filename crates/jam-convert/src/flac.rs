//! Eingebauter FLAC-Encoder (F5, Rückfrage 399) über `flac-codec` (reines Rust,
//! `forbid(unsafe_code)`, MIT/Apache-2.0).
//!
//! Die Stufen 0–8 folgen den Voreinstellungen des Referenz-Encoders (Blockgröße, Mitte/Seite,
//! höchste LPC-Ordnung, höchste Partitionsordnung); die Fensterfunktionen der hohen Stufen
//! (mehrere Apodisationen) kennt `flac-codec` nicht, dort gilt dessen Vorgabe. STREAMINFO
//! (Länge, MD5) und SEEKTABLE trägt der Encoder beim Abschließen ein; 4 KiB Polster bleiben
//! für die Tags, die `jam-tags` danach schreibt.

use std::fs::File;
use std::io::{self, BufWriter, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::{Arc, Mutex};

use flac_codec::encode::{FlacSampleWriter, Options};

/// Voreinstellung einer Stufe: Blockgröße, Mitte/Seite (`None`: aus; `Some(true)`: schnelle
/// Auswahl), höchste LPC-Ordnung (`None`: nur feste Prädiktoren), höchste Partitionsordnung.
fn preset(level: u8) -> (u16, Option<bool>, Option<u8>, u32) {
    match level {
        0 => (1152, None, None, 3),
        1 => (1152, Some(true), None, 3),
        2 => (1152, Some(false), None, 3),
        3 => (4096, None, Some(6), 4),
        4 => (4096, Some(false), Some(8), 4),
        5 => (4096, Some(false), Some(8), 5),
        6 => (4096, Some(false), Some(8), 6),
        7 => (4096, Some(false), Some(12), 6),
        _ => (4096, Some(false), Some(12), 6),
    }
}

/// Optionen für Stufe `level` (0…8).
pub fn options(level: u8) -> Result<Options, String> {
    let (block, ms, lpc, part) = preset(level);
    let e = |e: flac_codec::encode::OptionsError| format!("FLAC: {e:?}");
    Ok(Options::default()
        .block_size(block)
        .map_err(e)?
        .max_lpc_order(lpc)
        .map_err(e)?
        .max_partition_order(part)
        .map_err(e)?
        .mid_side(ms.is_some())
        .fast_channel_correlation(ms == Some(true))
        .overwrite())
}

/// Gepufferte Datei, die beim Freigeben (der Encoder gibt sie in `finalize` frei) leert,
/// auf die Platte bringt und einen Fehler dabei meldet statt ihn zu verschlucken.
struct Out {
    inner: BufWriter<File>,
    err: Arc<Mutex<Option<String>>>,
}

impl Write for Out {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.inner.write(b)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

impl Seek for Out {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        self.inner.seek(to)
    }
}

impl Drop for Out {
    fn drop(&mut self) {
        let r = self
            .inner
            .flush()
            .and_then(|()| self.inner.get_ref().sync_all());
        if let (Err(e), Ok(mut slot)) = (r, self.err.lock()) {
            *slot = Some(e.to_string());
        }
    }
}

/// Schreibt eine FLAC-Datei in Blöcken.
pub struct FlacWriter {
    w: FlacSampleWriter<Out>,
    err: Arc<Mutex<Option<String>>>,
    frames: u64,
    channels: u64,
}

impl FlacWriter {
    /// Datei `path` anlegen (überschreibt).
    pub fn create(
        path: &Path,
        level: u8,
        rate: u32,
        channels: u16,
        bits: u8,
    ) -> Result<FlacWriter, String> {
        let ch = u8::try_from(channels)
            .ok()
            .filter(|c| (1..=8).contains(c))
            .ok_or("FLAC: 1 bis 8 Kanäle")?;
        let file = File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let err = Arc::new(Mutex::new(None));
        let out = Out {
            inner: BufWriter::with_capacity(1 << 16, file),
            err: Arc::clone(&err),
        };
        let w = FlacSampleWriter::new(out, options(level)?, rate, u32::from(bits), ch, None)
            .map_err(|e| format!("FLAC: {e}"))?;
        Ok(FlacWriter {
            w,
            err,
            frames: 0,
            channels: u64::from(channels),
        })
    }

    /// Verschachtelte Samples anhängen.
    pub fn write(&mut self, samples: &[i32]) -> Result<(), String> {
        self.frames += samples.len() as u64 / self.channels;
        self.w.write(samples).map_err(|e| format!("FLAC: {e}"))
    }

    /// STREAMINFO, SEEKTABLE eintragen und schließen.
    pub fn finish(self) -> Result<(), String> {
        if self.frames == 0 {
            return Err("FLAC: keine Samples".into());
        }
        self.w.finalize().map_err(|e| format!("FLAC: {e}"))?;
        // `finalize` hat die Datei freigegeben (geleert und gesichert)
        match self.err.lock().ok().and_then(|mut s| s.take()) {
            Some(e) => Err(format!("FLAC: {e}")),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_levels_are_valid() {
        for l in 0..=9 {
            assert!(options(l).is_ok(), "Stufe {l}");
        }
    }
}
