//! Eingebauter WavPack-Encoder, verlustfrei (F5, Rückfrage 399), über `oxideav-wavpack`
//! (reines Rust, MIT; schon Dekoder seit F2).
//!
//! Gesammelt wird in Blöcken zu [`DEFAULT_BLOCK_SAMPLES`] Frames; Mono und Stereo gehen durch
//! die Modus-Suche des Crates (`encode_block_*_best`, Stereo auch Mitte/Seite), mehr Kanäle
//! als Mitglieder-Sätze (`encode_multichannel_stream_best_at`). Die Stufe ist die Obergrenze
//! der Suche: 0 schnell, 1 normal, 2 hoch, 3 sehr hoch (`DecorrProfile`). Die Abtastrate
//! stempelt `set_stream_sample_rate` in jeden Block. Weil die Länge erst am Ende feststeht,
//! steht in den Köpfen zunächst „unbekannt“; beim Abschließen wird die Gesamtzahl der Frames
//! in alle Blockköpfe eingetragen (Feld außerhalb der Prüfsumme). Tags (APEv2) schreibt
//! danach `jam-tags`.

use std::fs::File;
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::path::Path;

use oxideav_wavpack::{
    encode_block_mono_best, encode_block_stereo_best, encode_multichannel_stream_best_at,
    set_stream_sample_rate, DecorrProfile, DEFAULT_BLOCK_SAMPLES,
};

/// Kopfwert für „Länge unbekannt“.
const UNKNOWN: u32 = 0xFFFF_FFFF;
/// Stelle der Gesamtlänge im Blockkopf.
const TOTAL_AT: u64 = 12;

/// Suchtiefe einer Stufe.
fn profile(level: u8) -> DecorrProfile {
    match level {
        0 => DecorrProfile::Fast,
        1 => DecorrProfile::Normal,
        2 => DecorrProfile::High,
        _ => DecorrProfile::Extra,
    }
}

/// Schreibt eine WavPack-Datei in Blöcken.
pub struct WavPackWriter {
    out: BufWriter<File>,
    channels: usize,
    bytes: u8,
    profile: DecorrProfile,
    rate: u32,
    buf: Vec<i32>,
    /// Frames bis zum nächsten Block
    index: u32,
    /// Lage der Blockköpfe in der Datei
    blocks: Vec<u64>,
    pos: u64,
}

impl WavPackWriter {
    /// Datei `path` anlegen (überschreibt).
    pub fn create(
        path: &Path,
        level: u8,
        rate: u32,
        channels: u16,
        bits: u8,
    ) -> Result<WavPackWriter, String> {
        if channels == 0 || !(bits == 16 || bits == 24) {
            return Err("WavPack: 16/24 bit, mindestens 1 Kanal".into());
        }
        let file = File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(WavPackWriter {
            out: BufWriter::with_capacity(1 << 16, file),
            channels: usize::from(channels),
            bytes: bits / 8,
            profile: profile(level),
            rate,
            buf: Vec::new(),
            index: 0,
            blocks: Vec::new(),
            pos: 0,
        })
    }

    /// Verschachtelte Samples anhängen.
    pub fn write(&mut self, samples: &[i32]) -> Result<(), String> {
        self.buf.extend_from_slice(samples);
        let block = DEFAULT_BLOCK_SAMPLES * self.channels;
        if self.buf.len() >= block {
            let whole = self.buf.len() / block * block;
            let rest = self.buf.split_off(whole);
            let full = std::mem::replace(&mut self.buf, rest);
            for chunk in full.chunks(block) {
                self.encode(chunk)?;
            }
        }
        Ok(())
    }

    fn encode(&mut self, pcm: &[i32]) -> Result<(), String> {
        let e = |e: oxideav_wavpack::Error| format!("WavPack: {e}");
        let data = match self.channels {
            1 => encode_block_mono_best(pcm, self.profile, self.bytes, self.index, UNKNOWN),
            2 => encode_block_stereo_best(pcm, self.profile, self.bytes, self.index, UNKNOWN),
            n => encode_multichannel_stream_best_at(
                pcm,
                n,
                DEFAULT_BLOCK_SAMPLES,
                self.bytes,
                self.index,
                UNKNOWN,
                self.profile,
            ),
        }
        .map_err(e)?;
        let data = set_stream_sample_rate(&data, self.rate).map_err(e)?;
        // Blockköpfe merken („wvpk“, Länge ab Byte 8)
        let mut off = 0usize;
        while off + 8 <= data.len() && &data[off..off + 4] == b"wvpk" {
            self.blocks.push(self.pos + off as u64);
            let ck =
                u32::from_le_bytes([data[off + 4], data[off + 5], data[off + 6], data[off + 7]]);
            off += 8 + ck as usize;
        }
        self.out
            .write_all(&data)
            .map_err(|e| format!("WavPack: {e}"))?;
        self.pos += data.len() as u64;
        let frames = u32::try_from(pcm.len() / self.channels).unwrap_or(u32::MAX);
        self.index = self
            .index
            .checked_add(frames)
            .filter(|i| *i < UNKNOWN)
            .ok_or("WavPack: zu lang")?;
        Ok(())
    }

    /// Rest kodieren, Gesamtlänge eintragen und schließen.
    pub fn finish(mut self) -> Result<(), String> {
        let rest = std::mem::take(&mut self.buf);
        if !rest.is_empty() {
            self.encode(&rest)?;
        }
        if self.index == 0 {
            return Err("WavPack: keine Samples".into());
        }
        let io = |e: std::io::Error| format!("WavPack: {e}");
        let total = self.index.to_le_bytes();
        for at in &self.blocks {
            self.out.seek(SeekFrom::Start(at + TOTAL_AT)).map_err(io)?;
            self.out.write_all(&total).map_err(io)?;
        }
        self.out.flush().map_err(io)?;
        self.out.get_ref().sync_all().map_err(io)
    }
}
