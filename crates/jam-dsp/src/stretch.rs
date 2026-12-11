//! Tempo, Tonhöhe und Geschwindigkeit.
//!
//! - Zeitdehnung ohne Tonhöhenänderung: WSOLA (Waveform Similarity Overlap-Add, öffentlich
//!   beschriebenes Verfahren), eigene Umsetzung.
//! - Tonhöhe: Dehnung um r, danach Resampling um r (gleiche Dauer, Tonhöhe × r).
//! - Geschwindigkeit: nur Resampling (Tempo und Tonhöhe ändern sich gemeinsam).
//!
//! Gesamt: Dauer ÷ (Tempo · Geschwindigkeit), Tonhöhe × (2^(Halbtöne/12) · Geschwindigkeit).

use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Async, FixedAsync, Indexing, Resampler, SincInterpolationParameters};

pub const TEMPO_RANGE: (f32, f32) = (0.5, 2.0);
pub const SPEED_RANGE: (f32, f32) = (0.5, 2.0);
pub const PITCH_RANGE_SEMITONES: f32 = 12.0;

/// WSOLA-Zeitdehnung, streamingfähig.
pub struct Wsola {
    ch: usize,
    n: usize,
    hop: usize,
    search: usize,
    factor: f64,
    window: Vec<f32>,
    input: Vec<f32>,
    /// Sollposition der nächsten Analyse (Frames, relativ zum Pufferanfang).
    pos: f64,
    /// Wo der natürliche Anschluss an den letzten Abschnitt beginnt (Frames).
    target: Option<usize>,
    acc: Vec<f32>,
    skip_out: usize,
    in_frames: u64,
    out_frames: u64,
}

impl Wsola {
    /// `factor` > 1 = schneller (kürzer), < 1 = langsamer.
    pub fn new(fs: f32, channels: usize, factor: f64) -> Self {
        let n = ((fs * 0.04) as usize).max(64) / 2 * 2;
        let hop = n / 2;
        let window = (0..n)
            .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos())
            .collect();
        Self {
            ch: channels,
            n,
            hop,
            search: n / 4,
            factor,
            window,
            // Vorlauf aus Stille, damit der Anfang nicht eingeblendet wird
            input: vec![0.0; hop * channels],
            pos: 0.0,
            target: None,
            acc: vec![0.0; n * channels],
            skip_out: hop,
            in_frames: 0,
            out_frames: 0,
        }
    }

    fn frames(&self) -> usize {
        self.input.len() / self.ch
    }

    fn mono(&self, f: usize) -> f32 {
        let s = &self.input[f * self.ch..(f + 1) * self.ch];
        s.iter().sum::<f32>()
    }

    /// Sucht im Bereich um `nominal` den Abschnitt, der am besten an `target` anschließt.
    fn best_start(&self, nominal: usize, target: usize) -> usize {
        let lo = nominal.saturating_sub(self.search);
        let hi = nominal + self.search;
        let len = self.n / 2;
        const STRIDE: usize = 4;
        let mut best = nominal;
        let mut best_score = f32::MIN;
        let mut c = lo;
        while c <= hi {
            let (mut corr, mut energy) = (0.0f32, 1e-9f32);
            let mut i = 0;
            while i < len {
                let x = self.mono(c + i);
                corr += x * self.mono(target + i);
                energy += x * x;
                i += STRIDE;
            }
            let score = corr / energy.sqrt();
            if score > best_score {
                best_score = score;
                best = c;
            }
            c += 2;
        }
        best
    }

    fn step(&mut self, out: &mut Vec<f32>) -> bool {
        let nominal = self.pos.round().max(0.0) as usize;
        let needed = (nominal + self.search + self.n).max(self.target.map_or(0, |t| t + self.n));
        if needed > self.frames() {
            return false;
        }
        let start = match self.target {
            None => nominal,
            Some(t) => self.best_start(nominal, t),
        };
        let ch = self.ch;
        for i in 0..self.n {
            let w = self.window[i];
            for c in 0..ch {
                self.acc[i * ch + c] += self.input[(start + i) * ch + c] * w;
            }
        }
        // die ersten `hop` Frames sind fertig
        let done = self.hop * ch;
        let skip = self.skip_out.min(self.hop);
        out.extend_from_slice(&self.acc[skip * ch..done]);
        self.out_frames += (self.hop - skip) as u64;
        self.skip_out -= skip;
        self.acc.copy_within(done.., 0);
        let len = self.acc.len();
        self.acc[len - done..].fill(0.0);

        let target = start + self.hop;
        self.pos += self.hop as f64 * self.factor;
        // verbrauchte Eingabe entfernen (nichts, was noch gesucht oder angeschlossen wird)
        let keep_from = (self.pos as usize).saturating_sub(self.search).min(target);
        if keep_from > 0 {
            self.input.drain(..keep_from * ch);
            self.pos -= keep_from as f64;
        }
        self.target = Some(target - keep_from);
        true
    }

    pub fn process(&mut self, input: &[f32], out: &mut Vec<f32>) {
        self.input.extend_from_slice(input);
        self.in_frames += (input.len() / self.ch) as u64;
        while self.step(out) {}
    }

    /// Ende des Datenstroms: Rest ausgeben, Gesamtlänge = Eingabe ÷ Faktor.
    pub fn flush(&mut self, out: &mut Vec<f32>) {
        let expected = (self.in_frames as f64 / self.factor).round() as u64;
        let pad = vec![0.0; (self.n + self.search) * 2 * self.ch];
        let mut guard = 0;
        while self.out_frames < expected && guard < 1000 {
            self.input.extend_from_slice(&pad);
            while self.step(out) {}
            guard += 1;
        }
        let excess = (self.out_frames.saturating_sub(expected)) as usize * self.ch;
        out.truncate(out.len().saturating_sub(excess));
        self.out_frames = expected;
    }
}

/// Resampler mit beliebigem Verhältnis (Ausgabe ÷ Eingabe), Latenz ausgeglichen.
struct VarResampler {
    rs: Async<f32>,
    ch: usize,
    pending: Vec<f32>,
    out_buf: Vec<f32>,
    delay_left: usize,
    ratio: f64,
    in_frames: u64,
    out_frames: u64,
}

impl VarResampler {
    fn new(ratio: f64, ch: usize) -> Option<Self> {
        let rs = Async::<f32>::new_sinc(
            ratio,
            1.0,
            &SincInterpolationParameters::default(),
            1024,
            ch,
            FixedAsync::Input,
        )
        .ok()?;
        Some(Self {
            out_buf: vec![0.0; rs.output_frames_max() * ch],
            delay_left: rs.output_delay(),
            rs,
            ch,
            pending: Vec::new(),
            ratio,
            in_frames: 0,
            out_frames: 0,
        })
    }

    fn run(&mut self, input: &[f32], partial: Option<usize>, out: &mut Vec<f32>, limit: u64) {
        let ch = self.ch;
        let cap = self.out_buf.len() / ch;
        let (Ok(i), Ok(mut o)) = (
            InterleavedSlice::new(input, ch, input.len() / ch),
            InterleavedSlice::new_mut(&mut self.out_buf, ch, cap),
        ) else {
            return;
        };
        let idx = Indexing {
            input_offset: 0,
            output_offset: 0,
            partial_len: partial,
            active_channels_mask: None,
        };
        let Ok((_, written)) = self.rs.process_into_buffer(&i, &mut o, Some(&idx)) else {
            return;
        };
        let skip = self.delay_left.min(written);
        self.delay_left -= skip;
        let take = ((written - skip) as u64).min(limit.saturating_sub(self.out_frames)) as usize;
        out.extend_from_slice(&self.out_buf[skip * ch..(skip + take) * ch]);
        self.out_frames += take as u64;
    }

    fn process(&mut self, input: &[f32], out: &mut Vec<f32>) {
        self.pending.extend_from_slice(input);
        self.in_frames += (input.len() / self.ch) as u64;
        let need = self.rs.input_frames_next() * self.ch;
        let mut used = 0;
        while self.pending.len() - used >= need {
            let chunk = self.pending[used..used + need].to_vec();
            self.run(&chunk, None, out, u64::MAX);
            used += need;
        }
        self.pending.drain(..used);
    }

    fn flush(&mut self, out: &mut Vec<f32>) {
        let expected = (self.in_frames as f64 * self.ratio).round() as u64;
        let need = self.rs.input_frames_next() * self.ch;
        let mut chunk = std::mem::take(&mut self.pending);
        let mut partial = chunk.len() / self.ch;
        chunk.resize(need, 0.0);
        let mut guard = 0;
        while self.out_frames < expected && guard < 64 {
            self.run(&chunk, Some(partial), out, expected);
            chunk.fill(0.0);
            partial = 0;
            guard += 1;
        }
    }
}

/// Tempo/Tonhöhe/Geschwindigkeit als eine Stufe. Bei neutralen Werten gar nicht anlegen
/// (siehe [`TempoPitch::is_neutral`]).
pub struct TempoPitch {
    wsola: Option<Wsola>,
    resampler: Option<VarResampler>,
    tmp: Vec<f32>,
}

impl TempoPitch {
    pub fn is_neutral(tempo: f32, pitch_semitones: f32, speed: f32) -> bool {
        tempo == 1.0 && pitch_semitones == 0.0 && speed == 1.0
    }

    /// Faktor, um den die Wiedergabe schneller läuft (Dauer ÷ Faktor).
    pub fn rate(tempo: f32, speed: f32) -> f64 {
        f64::from(tempo.clamp(TEMPO_RANGE.0, TEMPO_RANGE.1))
            * f64::from(speed.clamp(SPEED_RANGE.0, SPEED_RANGE.1))
    }

    pub fn new(fs: f32, channels: usize, tempo: f32, pitch_semitones: f32, speed: f32) -> Self {
        let t = f64::from(tempo.clamp(TEMPO_RANGE.0, TEMPO_RANGE.1));
        let s = f64::from(speed.clamp(SPEED_RANGE.0, SPEED_RANGE.1));
        let r = 2f64.powf(
            f64::from(pitch_semitones.clamp(-PITCH_RANGE_SEMITONES, PITCH_RANGE_SEMITONES)) / 12.0,
        );
        let a = t / r; // Dehnung
        let b = r * s; // Resampling: schneller um b
        Self {
            wsola: ((a - 1.0).abs() > 1e-9).then(|| Wsola::new(fs, channels, a)),
            resampler: if (b - 1.0).abs() > 1e-9 {
                VarResampler::new(1.0 / b, channels)
            } else {
                None
            },
            tmp: Vec::new(),
        }
    }

    pub fn process(&mut self, input: &[f32], out: &mut Vec<f32>) {
        match (&mut self.wsola, &mut self.resampler) {
            (None, None) => out.extend_from_slice(input),
            (Some(w), None) => w.process(input, out),
            (None, Some(r)) => r.process(input, out),
            (Some(w), Some(r)) => {
                self.tmp.clear();
                w.process(input, &mut self.tmp);
                r.process(&self.tmp, out);
            }
        }
    }

    pub fn flush(&mut self, out: &mut Vec<f32>) {
        match (&mut self.wsola, &mut self.resampler) {
            (None, None) => {}
            (Some(w), None) => w.flush(out),
            (None, Some(r)) => r.flush(out),
            (Some(w), Some(r)) => {
                self.tmp.clear();
                w.flush(&mut self.tmp);
                r.process(&self.tmp, out);
                r.flush(out);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FS: f32 = 44_100.0;

    fn sine(freq: f32, secs: f32) -> Vec<f32> {
        (0..(FS * secs) as usize)
            .flat_map(|i| {
                let v = (std::f64::consts::TAU * f64::from(freq) * i as f64 / f64::from(FS)).sin()
                    as f32
                    * 0.5;
                [v, v]
            })
            .collect()
    }

    fn run(tp: &mut TempoPitch, input: &[f32]) -> Vec<f32> {
        let mut out = Vec::new();
        for c in input.chunks(2 * 1000) {
            tp.process(c, &mut out);
        }
        tp.flush(&mut out);
        out
    }

    /// Frequenz über Nulldurchgänge im mittleren Teil (linker Kanal).
    fn freq(x: &[f32]) -> f32 {
        let left: Vec<f32> = x.chunks(2).map(|f| f[0]).collect();
        let a = left.len() / 4;
        let b = left.len() * 3 / 4;
        let zc = left[a..b]
            .windows(2)
            .filter(|w| w[0] < 0.0 && w[1] >= 0.0)
            .count();
        zc as f32 / ((b - a) as f32 / FS)
    }

    fn rms(x: &[f32]) -> f32 {
        let q = &x[x.len() / 4..x.len() * 3 / 4];
        (q.iter().map(|v| v * v).sum::<f32>() / q.len() as f32).sqrt()
    }

    #[test]
    fn tempo_changes_length_not_pitch() {
        let input = sine(440.0, 2.0);
        for t in [0.5f32, 0.8, 1.25, 2.0] {
            let mut tp = TempoPitch::new(FS, 2, t, 0.0, 1.0);
            let out = run(&mut tp, &input);
            let want = (88_200.0 / f64::from(t)).round() as usize;
            assert_eq!(out.len() / 2, want, "Tempo {t}: Länge");
            let f = freq(&out);
            assert!((f - 440.0).abs() < 4.0, "Tempo {t}: {f} Hz");
            let r = rms(&out);
            assert!((r - 0.3536).abs() < 0.04, "Tempo {t}: RMS {r}");
        }
    }

    #[test]
    fn pitch_changes_pitch_not_length() {
        let input = sine(440.0, 2.0);
        for (semis, want_f) in [(12.0f32, 880.0f32), (-12.0, 220.0), (7.0, 659.26)] {
            let mut tp = TempoPitch::new(FS, 2, 1.0, semis, 1.0);
            let out = run(&mut tp, &input);
            let len = out.len() / 2;
            assert!(
                (len as i64 - 88_200).abs() <= 2,
                "Tonhöhe {semis}: Länge {len}"
            );
            let f = freq(&out);
            assert!(
                (f - want_f).abs() < want_f * 0.01,
                "Tonhöhe {semis}: {f} Hz"
            );
        }
    }

    #[test]
    fn speed_changes_both() {
        let input = sine(440.0, 2.0);
        let mut tp = TempoPitch::new(FS, 2, 1.0, 0.0, 1.5);
        let out = run(&mut tp, &input);
        assert_eq!(out.len() / 2, 58_800);
        let f = freq(&out);
        assert!((f - 660.0).abs() < 5.0, "{f} Hz");
    }

    #[test]
    fn neutral_detection() {
        assert!(TempoPitch::is_neutral(1.0, 0.0, 1.0));
        assert!(!TempoPitch::is_neutral(1.0, 0.5, 1.0));
        assert_eq!(TempoPitch::rate(1.5, 2.0), 3.0);
    }
}

#[cfg(test)]
mod bench {
    use super::*;

    /// Durchsatz messen: `cargo test --release -p jam-dsp stretch_speed -- --ignored --nocapture`
    #[test]
    #[ignore = "Messung"]
    fn stretch_speed() {
        let fs = 44_100.0;
        let input: Vec<f32> = (0..44_100 * 60 * 2)
            .map(|i| ((i / 2) as f32 * 0.03).sin())
            .collect();
        for (t, p, s) in [(1.25f32, 0.0f32, 1.0f32), (1.0, 5.0, 1.0), (1.0, 0.0, 1.5)] {
            let mut tp = TempoPitch::new(fs, 2, t, p, s);
            let start = std::time::Instant::now();
            let mut out = Vec::new();
            for c in input.chunks(4096) {
                out.clear();
                tp.process(c, &mut out);
            }
            let secs = start.elapsed().as_secs_f64();
            println!(
                "Tempo {t}, Halbtöne {p}, Speed {s}: 60 s Audio in {secs:.2} s → {:.0}× Echtzeit",
                60.0 / secs
            );
        }
    }
}
