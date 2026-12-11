//! Anpassung eines Datenstroms an das Ausgabeformat: Kanalzahl und Abtastrate.
//!
//! Der Konverter bleibt über Titelgrenzen hinweg bestehen, solange sich das Quellformat
//! nicht ändert. Dadurch bleibt auch die Wiedergabe mit Resampling lückenlos (gapless).

use jam_core::AudioSpec;
use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Indexing, Resampler};

use crate::error::{AudioError, Result};

const CHUNK_FRAMES: usize = 1024;
const SQRT_HALF: f32 = std::f32::consts::FRAC_1_SQRT_2;

/// Wandelt verschachtelte `f32`-Samples von `input`- nach `output`-Format.
pub struct Converter {
    input: AudioSpec,
    output: AudioSpec,
    mapped: Vec<f32>,
    resampler: Option<ResampleState>,
}

struct ResampleState {
    fft: Fft<f32>,
    channels: usize,
    pending: Vec<f32>,
    out_buf: Vec<f32>,
    /// Am Anfang zu verwerfende Frames (Filterlatenz).
    delay_left: usize,
    frames_in: u64,
    frames_out: u64,
    ratio: (u64, u64),
}

impl Converter {
    pub fn new(input: AudioSpec, output: AudioSpec) -> Result<Self> {
        if input.channels == 0 || output.channels == 0 {
            return Err(AudioError::Unsupported("0 Kanäle".into()));
        }
        let resampler = if input.sample_rate != output.sample_rate {
            let ch = usize::from(output.channels);
            let fft = Fft::<f32>::new(
                input.sample_rate as usize,
                output.sample_rate as usize,
                CHUNK_FRAMES,
                ch,
                FixedSync::Input,
            )
            .map_err(|e| AudioError::Unsupported(format!("Resampler: {e}")))?;
            let out_buf = vec![0.0; fft.output_frames_max() * ch];
            Some(ResampleState {
                delay_left: fft.output_delay(),
                fft,
                channels: ch,
                pending: Vec::with_capacity(CHUNK_FRAMES * ch * 2),
                out_buf,
                frames_in: 0,
                frames_out: 0,
                ratio: (u64::from(output.sample_rate), u64::from(input.sample_rate)),
            })
        } else {
            None
        };
        Ok(Self {
            input,
            output,
            mapped: Vec::new(),
            resampler,
        })
    }

    pub fn input_spec(&self) -> AudioSpec {
        self.input
    }

    pub fn output_spec(&self) -> AudioSpec {
        self.output
    }

    /// Wandelt `input` und hängt das Ergebnis an `out` an. Wegen der Blockverarbeitung des
    /// Resamplers kann die Ausgabe verzögert erscheinen; [`Converter::flush`] liefert den Rest.
    pub fn process(&mut self, input: &[f32], out: &mut Vec<f32>) -> Result<()> {
        let mut mapped = std::mem::take(&mut self.mapped);
        mapped.clear();
        map_channels(
            input,
            usize::from(self.input.channels),
            usize::from(self.output.channels),
            &mut mapped,
        );
        let r = match &mut self.resampler {
            None => {
                out.extend_from_slice(&mapped);
                Ok(())
            }
            Some(rs) => {
                rs.pending.extend_from_slice(&mapped);
                rs.frames_in += (mapped.len() / rs.channels) as u64;
                rs.run_full_chunks(out)
            }
        };
        self.mapped = mapped;
        r
    }

    /// Gibt alle noch im Resampler gepufferten Samples aus (Ende des Datenstroms).
    pub fn flush(&mut self, out: &mut Vec<f32>) -> Result<()> {
        match &mut self.resampler {
            None => Ok(()),
            Some(rs) => rs.flush(out),
        }
    }
}

impl ResampleState {
    fn expected_out(&self) -> u64 {
        (self.frames_in * self.ratio.0).div_ceil(self.ratio.1)
    }

    fn run_full_chunks(&mut self, out: &mut Vec<f32>) -> Result<()> {
        let need = self.fft.input_frames_next() * self.channels;
        let mut consumed = 0;
        while self.pending.len() - consumed >= need {
            let end = consumed + need;
            let chunk = std::mem::take(&mut self.pending);
            let r = self.run_chunk(&chunk[consumed..end], None, out, u64::MAX);
            self.pending = chunk;
            r?;
            consumed = end;
        }
        self.pending.drain(..consumed);
        Ok(())
    }

    fn flush(&mut self, out: &mut Vec<f32>) -> Result<()> {
        self.run_full_chunks(out)?;
        let expected = self.expected_out();
        let need_frames = self.fft.input_frames_next();
        let mut chunk = std::mem::take(&mut self.pending);
        let mut partial = chunk.len() / self.channels;
        chunk.resize(need_frames * self.channels, 0.0);
        // Rest + Stille einspeisen, bis die erwartete Gesamtzahl an Frames erreicht ist.
        let mut guard = 0;
        while self.frames_out < expected && guard < 64 {
            self.run_chunk(&chunk, Some(partial), out, expected)?;
            chunk.iter_mut().for_each(|s| *s = 0.0);
            partial = 0;
            guard += 1;
        }
        chunk.clear();
        self.pending = chunk;
        Ok(())
    }

    fn run_chunk(
        &mut self,
        input: &[f32],
        partial: Option<usize>,
        out: &mut Vec<f32>,
        limit: u64,
    ) -> Result<()> {
        let ch = self.channels;
        let in_frames = input.len() / ch;
        let out_cap = self.out_buf.len() / ch;
        let in_adapter = InterleavedSlice::new(input, ch, in_frames)
            .map_err(|e| AudioError::Decode(format!("Resampler-Eingabe: {e}")))?;
        let mut out_adapter = InterleavedSlice::new_mut(&mut self.out_buf, ch, out_cap)
            .map_err(|e| AudioError::Decode(format!("Resampler-Ausgabe: {e}")))?;
        let indexing = Indexing {
            input_offset: 0,
            output_offset: 0,
            partial_len: partial,
            active_channels_mask: None,
        };
        let (_, written) = self
            .fft
            .process_into_buffer(&in_adapter, &mut out_adapter, Some(&indexing))
            .map_err(|e| AudioError::Decode(format!("Resampler: {e}")))?;
        let skip = self.delay_left.min(written);
        self.delay_left -= skip;
        let available = (written - skip) as u64;
        let take = available.min(limit.saturating_sub(self.frames_out)) as usize;
        out.extend_from_slice(&self.out_buf[skip * ch..(skip + take) * ch]);
        self.frames_out += take as u64;
        Ok(())
    }
}

/// Einfache Kanalanpassung (Phase 1). Vollständiges Remapping mit Lautsprecherpositionen folgt in jam-dsp.
fn map_channels(input: &[f32], in_ch: usize, out_ch: usize, out: &mut Vec<f32>) {
    if in_ch == out_ch {
        out.extend_from_slice(input);
        return;
    }
    out.reserve(input.len() / in_ch * out_ch);
    for frame in input.chunks_exact(in_ch) {
        match (in_ch, out_ch) {
            (1, _) => {
                out.push(frame[0]);
                out.push(frame[0]);
                out.extend(std::iter::repeat_n(0.0, out_ch - 2));
            }
            (_, 1) => out.push(frame.iter().sum::<f32>() / in_ch as f32),
            (i, 2) if i > 2 => {
                // Annahme: Reihenfolge FL, FR, FC, LFE, BL, BR, SL, SR (WAVE/FLAC-Standard). LFE entfällt.
                let c = frame[2] * SQRT_HALF;
                let mut l = frame[0] + c;
                let mut r = frame[1] + c;
                for (k, s) in frame.iter().enumerate().skip(4) {
                    if k % 2 == 0 {
                        l += s * SQRT_HALF;
                    } else {
                        r += s * SQRT_HALF;
                    }
                }
                let norm = 1.0 / (1.0 + SQRT_HALF + SQRT_HALF * ((i - 4) / 2) as f32);
                out.push(l * norm);
                out.push(r * norm);
            }
            _ => {
                let n = in_ch.min(out_ch);
                out.extend_from_slice(&frame[..n]);
                out.extend(std::iter::repeat_n(0.0, out_ch - n));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passthrough_is_identity() {
        let mut c = Converter::new(AudioSpec::new(48_000, 2), AudioSpec::new(48_000, 2)).unwrap();
        let input: Vec<f32> = (0..200).map(|i| i as f32 / 200.0).collect();
        let mut out = Vec::new();
        c.process(&input, &mut out).unwrap();
        c.flush(&mut out).unwrap();
        assert_eq!(out, input);
    }

    #[test]
    fn mono_to_stereo_duplicates() {
        let mut c = Converter::new(AudioSpec::new(44_100, 1), AudioSpec::new(44_100, 2)).unwrap();
        let mut out = Vec::new();
        c.process(&[0.1, -0.2], &mut out).unwrap();
        assert_eq!(out, vec![0.1, 0.1, -0.2, -0.2]);
    }

    #[test]
    fn stereo_to_mono_averages() {
        let mut c = Converter::new(AudioSpec::new(44_100, 2), AudioSpec::new(44_100, 1)).unwrap();
        let mut out = Vec::new();
        c.process(&[0.2, 0.4, -1.0, 1.0], &mut out).unwrap();
        assert!((out[0] - 0.3).abs() < 1e-6 && out[1].abs() < 1e-6);
    }

    fn zero_crossings(x: &[f32]) -> usize {
        x.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count()
    }

    #[test]
    fn resample_keeps_length_and_pitch() {
        let (rin, rout) = (44_100u32, 48_000u32);
        let f = 1000.0f32;
        let n = rin as usize * 2; // 2 s mono
        let input: Vec<f32> = (0..n)
            .map(|i| 0.5 * (2.0 * std::f32::consts::PI * f * i as f32 / rin as f32).sin())
            .collect();
        let mut c = Converter::new(AudioSpec::new(rin, 1), AudioSpec::new(rout, 1)).unwrap();
        let mut out = Vec::new();
        // in ungleichmäßigen Blöcken einspeisen, wie es ein Decoder tut
        for part in input.chunks(1152) {
            c.process(part, &mut out).unwrap();
        }
        c.flush(&mut out).unwrap();
        assert_eq!(
            out.len(),
            rout as usize * 2,
            "Länge muss exakt skaliert werden"
        );
        // Tonhöhe: 1 kHz → 1000 Nulldurchgänge pro Sekunde
        let mid = &out[rout as usize / 2..rout as usize * 3 / 2];
        let zc = zero_crossings(mid);
        assert!((999..=1001).contains(&zc), "Nulldurchgänge: {zc}");
        // Amplitude erhalten (RMS eines Sinus = A/√2)
        let rms = (mid.iter().map(|s| s * s).sum::<f32>() / mid.len() as f32).sqrt();
        assert!((rms - 0.5 * SQRT_HALF).abs() < 0.01, "RMS {rms}");
        // Phase: keine Verschiebung durch Filterlatenz (Vergleich mit idealem Sinus)
        let k = rout as usize;
        let ideal = 0.5 * (2.0 * std::f32::consts::PI * f * k as f32 / rout as f32).sin();
        assert!(
            (out[k] - ideal).abs() < 0.02,
            "Phase: {} vs {}",
            out[k],
            ideal
        );
    }
}
