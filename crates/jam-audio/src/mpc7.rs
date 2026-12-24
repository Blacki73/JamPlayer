//! Musepack SV7 (H5, Rückfrage 445): gestreamte Dekodierung über die Bausteine von
//! `oxideav-musepack` (MIT; Kopf, Bitleser, Rahmen-Dekodierung samt Rekonstruktion, M/S).
//!
//! `oxideav_musepack::sv7_file_decode` dekodiert nur ganze Dateien, und seine Synthese
//! berechnet jeden Matrix-Koeffizienten neu (`cos` je Multiplikation, etwa 11-fache Echtzeit).
//! Hier:
//! - **Rahmenindex beim Öffnen:** jeder Rahmen beginnt mit seiner Länge in Bit (20 Bit), der
//!   Index entsteht also ohne Dekodieren.
//! - **Synthese** wie `oxideav_musepack::synthesis::SynthesisFilter` (ISO-Abbildung A.2, gleiche
//!   Fensterkoeffizienten, gleiche Rechenreihenfolge), aber mit vorab berechneter Matrix –
//!   bitgleiches Ergebnis, etwa 50-mal schneller.
//! - **Spulen:** Skalenfaktor-Gedächtnis und Rauschgenerator hängen von allen vorigen Rahmen ab;
//!   bis einen Rahmen vor dem Ziel wird deshalb nur der Bitstrom dekodiert (ohne Synthese, gut
//!   0,1 ms je Rahmen), der Rahmen davor füllt den Synthesespeicher (1024 Werte = 16 von 36
//!   Zeitschlitzen eines Rahmens). Das Ergebnis ist gleich dem Durchlauf ab Anfang.
//! - **Gapless** wie `decode_sv7_file`: die ersten 481 Samples (Synthese-Vorlauf) entfallen,
//!   die Länge folgt dem Kopf (Felder 13/14); danach der optionale Abschlussrahmen von `mppenc`
//!   und Rahmen aus Nullen (Nachklang der Filterbank).

use oxideav_musepack::cns::CnsPrng;
use oxideav_musepack::frame_reconstruct::SubbandMatrix;
use oxideav_musepack::huffman::Sv7BitReader;
use oxideav_musepack::ms_stereo::undo_ms_stereo_pinned;
use oxideav_musepack::sv7_header::{Sv7HeaderFields, SV7_SAMPLES_PER_FRAME};
use oxideav_musepack::sv7_header_encode::SV7_HEADER_BITS;
use oxideav_musepack::sv7_stereo_frame::{decode_sv7_stereo_frame, Sv7ScfMemory};
use oxideav_musepack::synthesis::{SYNTHESIS_PRIME_SAMPLES, SYNTHESIS_WINDOW};

use crate::error::{AudioError, Result};

/// Länge des Längenfelds vor jedem Rahmen.
const PREFIX_BITS: u64 = 20;
/// Länge des Abschlussfelds (Samples im letzten Rahmen).
const TRAILER_BITS: u64 = 11;
/// Samples je Rahmen und Kanal.
const FRAME: u64 = SV7_SAMPLES_PER_FRAME;
/// Höchstgröße einer SV7-Datei im Speicher (Rückfrage 438: wie Playlists großzügig).
pub const MAX_FILE: u64 = 1 << 30;

fn err(e: oxideav_musepack::Error) -> AudioError {
    AudioError::Decode(format!("Musepack SV7: {e}"))
}

/// Matrix `N[i][k] = cos((16 + i)(2k + 1)π / 64)` (ISO-Abbildung A.2), einmal berechnet.
fn matrix() -> &'static [[f64; 32]; 64] {
    static M: std::sync::OnceLock<[[f64; 32]; 64]> = std::sync::OnceLock::new();
    M.get_or_init(|| {
        let mut m = [[0.0; 32]; 64];
        for (i, row) in m.iter_mut().enumerate() {
            for (k, c) in row.iter_mut().enumerate() {
                // gleiche Formel und Reihenfolge wie `synthesis::matrix_coefficient`
                *c = (((16 + i) * (2 * k + 1)) as f64 * std::f64::consts::PI / 64.0).cos();
            }
        }
        m
    })
}

/// Synthesefilter eines Kanals (32 Teilbänder, Speicher `V` mit 1024 Werten).
#[derive(Clone)]
struct Synth {
    v: Box<[f64; 1024]>,
}

impl Synth {
    fn new() -> Synth {
        Synth {
            v: Box::new([0.0; 1024]),
        }
    }

    /// Ein Zeitschlitz: 32 Teilband-Samples → 32 PCM-Samples (Schritte 1–5).
    fn slot(&mut self, s: &[f64; 32], out: &mut [f64; 32]) {
        let m = matrix();
        self.v.copy_within(0..1024 - 64, 64);
        for (i, row) in m.iter().enumerate() {
            let mut acc = 0.0_f64;
            for (c, &x) in row.iter().zip(s) {
                acc += c * x;
            }
            self.v[i] = acc;
        }
        for (j, o) in out.iter_mut().enumerate() {
            let mut acc = 0.0_f64;
            for i in 0..16 {
                // U[i*32 + j] aus V (Schritt 3), gewichtet mit D (Schritt 4)
                let idx = j + 32 * i;
                let block = idx / 64;
                let within = idx % 64;
                let v = if within < 32 {
                    self.v[block * 128 + within]
                } else {
                    self.v[block * 128 + 96 + (within - 32)]
                };
                acc += v * SYNTHESIS_WINDOW[idx];
            }
            *o = acc;
        }
    }

    /// Ein Rahmen (36 Zeitschlitze) eines Kanals in `out` (1152 Samples).
    fn frame(&mut self, m: &SubbandMatrix, out: &mut [f64]) {
        let mut s = [0.0; 32];
        let mut o = [0.0; 32];
        for slot in 0..36 {
            for (k, sk) in s.iter_mut().enumerate() {
                *sk = m[k][slot];
            }
            self.slot(&s, &mut o);
            out[slot * 32..slot * 32 + 32].copy_from_slice(&o);
        }
    }
}

/// Gestreamter SV7-Dekoder (immer Stereo).
pub struct Sv7 {
    /// Strom nach dem Wortdreher (§4), mit 4 Bytes Nullen als Vorlauf für den Leser.
    data: Vec<u8>,
    /// Kopf.
    pub header: Sv7HeaderFields,
    /// Bitlage (Längenfeld) jedes Rahmens: erklärte Rahmen, dann ggf. der Abschlussrahmen.
    frames: Vec<u64>,
    /// nächster Rahmen
    next: usize,
    scf: Sv7ScfMemory,
    cns: CnsPrng,
    synth: [Synth; 2],
    /// rohe Samples je Kanal, die schon erzeugt (oder verworfen) wurden
    raw: u64,
    /// Ende der Ausgabe (rohe Samples, inkl. Vorlauf)
    end: u64,
    /// rohe Samples, die noch zu verwerfen sind (Vorlauf, Spulen)
    drop: u64,
}

impl Sv7 {
    /// Öffnet den Strom `bytes` (ab `MP+`).
    pub fn new(bytes: &[u8]) -> Result<Sv7> {
        let header = Sv7HeaderFields::parse(bytes).map_err(err)?;
        if header.true_gapless && u64::from(header.last_frame_samples) > FRAME {
            return Err(AudioError::Decode("Musepack SV7: ungültige Länge".into()));
        }
        if header.sample_rate_hz().is_none() {
            return Err(AudioError::Decode("Musepack SV7: Abtastrate".into()));
        }
        let mut data = oxideav_musepack::sv7_word_swap::word_swap_sv7_body(bytes);
        let real_bits = data.len() as u64 * 8;
        data.extend_from_slice(&[0u8; 4]);
        // Rahmenindex aus den Längenfeldern
        let mut frames = Vec::with_capacity(header.frame_count as usize + 1);
        let mut pos = SV7_HEADER_BITS;
        for _ in 0..header.frame_count {
            let len = read_at(&data, pos, PREFIX_BITS)
                .ok_or_else(|| AudioError::Decode("Musepack SV7: Datei zu kurz".into()))?;
            frames.push(pos);
            pos += PREFIX_BITS + len;
            if pos > real_bits {
                return Err(AudioError::Decode("Musepack SV7: Datei zu kurz".into()));
            }
        }
        if header.frame_count > 0 {
            pos += TRAILER_BITS;
            // Abschlussrahmen (mppenc), wenn ein plausibler folgt
            if let Some(len) = read_at(&data, pos, PREFIX_BITS) {
                if real_bits.saturating_sub(pos) >= PREFIX_BITS + 8
                    && pos + PREFIX_BITS + len <= real_bits
                {
                    frames.push(pos);
                }
            }
        }
        let prime = SYNTHESIS_PRIME_SAMPLES as u64;
        Ok(Sv7 {
            data,
            end: prime + header.effective_total_samples(),
            header,
            frames,
            next: 0,
            scf: Sv7ScfMemory::new(),
            cns: CnsPrng::new(),
            synth: [Synth::new(), Synth::new()],
            raw: 0,
            drop: prime,
        })
    }

    /// Samples je Kanal.
    pub fn total(&self) -> u64 {
        self.header.effective_total_samples()
    }

    /// Abtastrate.
    pub fn sample_rate(&self) -> u32 {
        self.header.sample_rate_hz().unwrap_or(44_100)
    }

    /// Rahmen `k` dekodieren (Bitstrom und Rekonstruktion); `None` = nicht dekodierbar.
    fn frame(&mut self, k: usize) -> Option<oxideav_musepack::sv7_stereo_frame::Sv7StereoFrame> {
        let pos = *self.frames.get(k)?;
        let declared = read_at(&self.data, pos, PREFIX_BITS)?;
        let body = pos + PREFIX_BITS;
        let byte = (body / 8) as usize;
        let mut r = Sv7BitReader::new(self.data.get(byte..)?);
        r.read_bits((body % 8) as u8).ok()?;
        let before = r.bits_remaining();
        let f = decode_sv7_stereo_frame(
            &mut r,
            self.header.max_band,
            self.header.mid_side,
            &mut self.scf,
            &mut self.cns,
        )
        .ok()?;
        (before - r.bits_remaining() == declared).then_some(f)
    }

    /// Hängt die nächsten Samples (verschachtelt, `f32`, −1…1) an; `Ok(false)` am Ende.
    pub fn next(&mut self, out: &mut Vec<f32>) -> Result<bool> {
        loop {
            if self.raw >= self.end {
                return Ok(false);
            }
            let mut pcm = [vec![0.0; FRAME as usize], vec![0.0; FRAME as usize]];
            let declared = self.header.frame_count as usize;
            let decoded = if self.next < self.frames.len() {
                let k = self.next;
                self.next += 1;
                match self.frame(k) {
                    Some(f) => Some(f),
                    // erklärte Rahmen müssen dekodierbar sein; der Abschlussrahmen nicht
                    None if k < declared => {
                        return Err(AudioError::Decode(format!(
                            "Musepack SV7: Rahmen {k} beschädigt"
                        )))
                    }
                    None => {
                        self.next = self.frames.len();
                        None
                    }
                }
            } else {
                None
            };
            match decoded {
                Some(mut f) => {
                    undo_ms_stereo_pinned(&mut f.channels, &f.ms_flags).map_err(err)?;
                    for c in 0..2 {
                        self.synth[c].frame(&f.channels[c], &mut pcm[c]);
                    }
                }
                None => {
                    // Nachklang: Rahmen aus Nullen
                    let zero: SubbandMatrix = [[0.0; 36]; 32];
                    for c in 0..2 {
                        self.synth[c].frame(&zero, &mut pcm[c]);
                    }
                }
            }
            let start = self.raw;
            self.raw += FRAME;
            let from = self.drop.min(FRAME);
            self.drop -= from;
            let to = (self.end - start).min(FRAME);
            if from >= to {
                continue;
            }
            out.reserve((to - from) as usize * 2);
            for i in from as usize..to as usize {
                for ch in &pcm {
                    out.push((ch[i] / 32768.0) as f32);
                }
            }
            return Ok(true);
        }
    }

    /// Springt zu Sample `frame` (je Kanal; höchstens ans Ende).
    pub fn seek(&mut self, frame: u64) -> Result<u64> {
        let target = frame.min(self.total());
        let raw = target + SYNTHESIS_PRIME_SAMPLES as u64;
        let f = (raw / FRAME) as usize;
        // einen Rahmen davor synthetisieren (füllt den Speicher der Filterbank)
        let start = f.saturating_sub(1);
        self.scf = Sv7ScfMemory::new();
        self.cns = CnsPrng::new();
        self.synth = [Synth::new(), Synth::new()];
        let declared = self.header.frame_count as usize;
        for k in 0..start.min(self.frames.len()) {
            if self.frame(k).is_none() && k < declared {
                return Err(AudioError::Decode(format!(
                    "Musepack SV7: Rahmen {k} beschädigt"
                )));
            }
        }
        self.next = start;
        self.raw = start as u64 * FRAME;
        self.drop = raw - self.raw;
        Ok(target)
    }
}

/// `n` (≤ 32) Bit ab Bitlage `pos` (MSB zuerst); `None` hinter dem Ende.
fn read_at(data: &[u8], pos: u64, n: u64) -> Option<u64> {
    let mut v = 0u64;
    for b in pos..pos + n {
        let byte = *data.get((b / 8) as usize)?;
        v = (v << 1) | u64::from((byte >> (7 - b % 8)) & 1);
    }
    Some(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use oxideav_musepack::sv7_pcm_encode::{encode_sv7_from_pcm_s16, Sv7EncoderSettings};

    fn tone(n: usize) -> Vec<i16> {
        (0..n)
            .flat_map(|i| {
                let t = i as f64 / 44_100.0;
                [
                    ((t * 440.0 * std::f64::consts::TAU).sin() * 8000.0) as i16,
                    ((t * 660.0 * std::f64::consts::TAU).sin() * 6000.0) as i16,
                ]
            })
            .collect()
    }

    fn all(d: &mut Sv7) -> Vec<f32> {
        let mut out = Vec::new();
        while d.next(&mut out).unwrap() {}
        out
    }

    /// Bitgleich mit `decode_sv7_file` (Referenz der Crate), Länge exakt, Spulen gleich dem
    /// Durchlauf; mehrere Längen (mit und ohne Abschlussrahmen).
    #[test]
    fn matches_crate_decoder_and_seeks_exactly() {
        for n in [1000usize, 1152 * 3, 1152 * 3 - 400, 9000] {
            let pcm = tone(n);
            let enc = encode_sv7_from_pcm_s16(&pcm, 2, 0, &Sv7EncoderSettings::default()).unwrap();
            let want = oxideav_musepack::sv7_file_decode::decode_sv7_file(&enc.bytes).unwrap();
            let mut d = Sv7::new(&enc.bytes).unwrap();
            assert_eq!(d.total(), n as u64);
            let got = all(&mut d);
            assert_eq!(got.len(), want.pcm.len(), "Länge bei {n}");
            for (i, (a, b)) in got.iter().zip(&want.pcm).enumerate() {
                assert_eq!(*a, (*b / 32768.0) as f32, "Sample {i} bei {n}");
            }
            for t in [0u64, 1, 700, 1152, (n as u64).saturating_sub(5), n as u64] {
                let at = d.seek(t).unwrap();
                let rest = all(&mut d);
                assert_eq!(rest[..], got[at as usize * 2..], "Spulen auf {t} bei {n}");
            }
        }
    }

    /// Beschädigte Dateien: Fehler, keine Panik.
    #[test]
    fn broken_files_are_errors() {
        let enc =
            encode_sv7_from_pcm_s16(&tone(5000), 2, 0, &Sv7EncoderSettings::default()).unwrap();
        assert!(Sv7::new(&enc.bytes[..40]).is_err());
        let mut bad = enc.bytes.clone();
        for b in bad.iter_mut().skip(60).step_by(7) {
            *b ^= 0x5a;
        }
        if let Ok(mut d) = Sv7::new(&bad) {
            let mut out = Vec::new();
            while let Ok(true) = d.next(&mut out) {}
        }
    }
}
