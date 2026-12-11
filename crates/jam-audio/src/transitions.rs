//! Bearbeitung an Titelgrenzen (im Steuerthread, nicht echtzeitkritisch):
//! ReplayGain-Verstärkung, Stilleentferner und Überblendung.

/// Pro Titel: Verstärkung und Stilleentferner.
pub struct TrackShaper {
    channels: usize,
    gain: f32,
    silence: Option<f32>,
    trimming_start: bool,
    /// Zurückgehaltene stille Frames (könnten das Titelende sein).
    hold: Vec<f32>,
    hold_cap: usize,
}

impl TrackShaper {
    /// `silence_threshold`: Schwelle (linear) oder `None` = Stilleentferner aus.
    /// `hold_cap_samples`: längere Stille gilt nicht mehr als Titelende und wird ausgegeben.
    pub fn new(
        channels: usize,
        gain: f32,
        silence_threshold: Option<f32>,
        hold_cap_samples: usize,
    ) -> Self {
        Self {
            channels,
            gain,
            silence: silence_threshold,
            trimming_start: silence_threshold.is_some(),
            hold: Vec::new(),
            hold_cap: hold_cap_samples,
        }
    }

    /// Nach einem Seek: Anfang nicht als Stille abschneiden.
    pub fn without_start_trim(mut self) -> Self {
        self.trimming_start = false;
        self
    }

    fn loud_frame(&self, frame: &[f32], thr: f32) -> bool {
        frame.iter().any(|s| s.abs() > thr)
    }

    /// Bearbeitet `input` und hängt das Ergebnis an `out` an.
    pub fn process(&mut self, input: &mut [f32], out: &mut Vec<f32>) {
        if self.gain != 1.0 {
            input.iter_mut().for_each(|s| *s *= self.gain);
        }
        let Some(thr) = self.silence else {
            out.extend_from_slice(input);
            return;
        };
        let ch = self.channels;
        let frames = input.len() / ch;
        let mut start = 0;
        if self.trimming_start {
            match (0..frames).find(|&f| self.loud_frame(&input[f * ch..(f + 1) * ch], thr)) {
                None => return,
                Some(f) => {
                    start = f;
                    self.trimming_start = false;
                }
            }
        }
        let last_loud = (start..frames)
            .rev()
            .find(|&f| self.loud_frame(&input[f * ch..(f + 1) * ch], thr));
        match last_loud {
            None => {
                self.hold.extend_from_slice(&input[start * ch..]);
                if self.hold.len() > self.hold_cap {
                    out.append(&mut self.hold);
                }
            }
            Some(l) => {
                out.append(&mut self.hold);
                out.extend_from_slice(&input[start * ch..(l + 1) * ch]);
                self.hold.extend_from_slice(&input[(l + 1) * ch..]);
            }
        }
    }

    /// Titelende: zurückgehaltene Stille verwerfen.
    pub fn finish(&mut self) {
        self.hold.clear();
    }
}

/// Überblendung: hält das Ende des laufenden Titels zurück und mischt es mit dem Anfang des
/// nächsten (Kurven gleicher Leistung).
pub struct Crossfader {
    len: usize,
    hold: Vec<f32>,
    tail: Vec<f32>,
    tail_pos: usize,
    channels: usize,
}

impl Crossfader {
    pub fn new(len_samples: usize, channels: usize) -> Self {
        Self {
            len: len_samples / channels * channels,
            hold: Vec::new(),
            tail: Vec::new(),
            tail_pos: 0,
            channels,
        }
    }

    pub fn enabled(&self) -> bool {
        self.len > 0
    }

    pub fn set_len(&mut self, len_samples: usize) {
        self.len = len_samples / self.channels * self.channels;
    }

    /// Normale Daten des laufenden Titels: ggf. mit dem Ende des Vorgängers mischen,
    /// die letzten `len` Samples zurückhalten.
    pub fn push(&mut self, input: &mut [f32], out: &mut Vec<f32>) {
        self.mix_tail(input);
        if self.len == 0 && self.hold.is_empty() {
            out.extend_from_slice(input);
            return;
        }
        self.hold.extend_from_slice(input);
        if self.hold.len() > self.len {
            let excess = self.hold.len() - self.len;
            out.extend(self.hold.drain(..excess));
        }
    }

    fn mix_tail(&mut self, input: &mut [f32]) {
        if self.tail_pos >= self.tail.len() {
            return;
        }
        let ch = self.channels;
        let total = (self.tail.len() / ch).max(1) as f32;
        for frame in input.chunks_exact_mut(ch) {
            if self.tail_pos >= self.tail.len() {
                break;
            }
            let t = (self.tail_pos / ch) as f32 / total;
            let (fo, fi) = (
                (t * std::f32::consts::FRAC_PI_2).cos(),
                (t * std::f32::consts::FRAC_PI_2).sin(),
            );
            for s in frame.iter_mut() {
                *s = self.tail[self.tail_pos] * fo + *s * fi;
                self.tail_pos += 1;
            }
        }
        if self.tail_pos >= self.tail.len() {
            self.tail.clear();
            self.tail_pos = 0;
        }
    }

    /// Titel zu Ende, ein Nachfolger folgt: zurückgehaltenes Ende wird überblendet.
    /// Ein noch nicht vollständig gemischtes älteres Ende wird zuvor ausgeblendet ausgegeben.
    pub fn track_ended_with_next(&mut self, out: &mut Vec<f32>) {
        self.flush_tail(out);
        std::mem::swap(&mut self.tail, &mut self.hold);
        self.hold.clear();
        self.tail_pos = 0;
    }

    /// Ende ohne Nachfolger bzw. Abbruch: alles Zurückgehaltene unverändert ausgeben.
    pub fn flush(&mut self, out: &mut Vec<f32>) {
        self.flush_tail(out);
        out.append(&mut self.hold);
    }

    fn flush_tail(&mut self, out: &mut Vec<f32>) {
        if self.tail_pos < self.tail.len() {
            let mut silence = vec![0.0; self.tail.len() - self.tail_pos];
            self.mix_tail(&mut silence);
            self.push_raw(&silence, out);
        }
    }

    fn push_raw(&mut self, data: &[f32], out: &mut Vec<f32>) {
        self.hold.extend_from_slice(data);
        if self.hold.len() > self.len {
            let excess = self.hold.len() - self.len;
            out.extend(self.hold.drain(..excess));
        }
    }

    /// Springen/Stopp: alles verwerfen.
    pub fn clear(&mut self) {
        self.hold.clear();
        self.tail.clear();
        self.tail_pos = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shaper_trims_start_and_end_silence() {
        let mut s = TrackShaper::new(1, 1.0, Some(0.01), 1000);
        let mut out = Vec::new();
        s.process(&mut [0.0, 0.0, 0.5, 0.0], &mut out);
        s.process(&mut [0.0, 0.3, 0.0, 0.0], &mut out);
        s.process(&mut [0.001, 0.0], &mut out);
        s.finish();
        // Stille in der Mitte bleibt, am Anfang/Ende nicht
        assert_eq!(out, vec![0.5, 0.0, 0.0, 0.3]);
    }

    #[test]
    fn shaper_releases_long_silence() {
        let mut s = TrackShaper::new(1, 1.0, Some(0.01), 4);
        let mut out = Vec::new();
        s.process(&mut [0.5], &mut out);
        s.process(&mut [0.0; 6], &mut out);
        assert_eq!(out.len(), 7, "zu lange Stille ist kein Titelende");
    }

    #[test]
    fn shaper_applies_gain() {
        let mut s = TrackShaper::new(2, 0.5, None, 0);
        let mut out = Vec::new();
        s.process(&mut [1.0, -1.0], &mut out);
        assert_eq!(out, vec![0.5, -0.5]);
    }

    #[test]
    fn crossfade_overlaps_and_preserves_power() {
        let len = 100;
        let mut x = Crossfader::new(len, 1);
        let mut out = Vec::new();
        x.push(&mut vec![1.0; 300], &mut out);
        assert_eq!(out.len(), 200, "Ende zurückgehalten");
        x.track_ended_with_next(&mut out);
        x.push(&mut vec![1.0; 300], &mut out);
        x.flush(&mut out);
        // 300 + 300 − 100 Überlappung
        assert_eq!(out.len(), 500);
        // gleiche Leistung bei unkorrelierten Signalen ⇒ bei gleichen Signalen max. +3 dB
        let mid = out[250];
        assert!(mid > 1.0 && mid < 1.42, "Mitte der Überblendung {mid}");
        assert!((out[200] - 1.0).abs() < 1e-6, "Anfang: nur alter Titel");
    }

    #[test]
    fn crossfade_disabled_is_passthrough() {
        let mut x = Crossfader::new(0, 2);
        let mut out = Vec::new();
        x.push(&mut [0.1, 0.2], &mut out);
        x.track_ended_with_next(&mut out);
        x.push(&mut [0.3, 0.4], &mut out);
        assert_eq!(out, vec![0.1, 0.2, 0.3, 0.4]);
    }
}
