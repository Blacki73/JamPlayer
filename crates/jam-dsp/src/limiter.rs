//! Begrenzer gegen Übersteuerung: sofortige Absenkung, weiche Rückkehr.
//! Unterhalb der Schwelle bleibt das Signal unverändert (bit-genau).

pub const THRESHOLD: f32 = 0.98;
const RELEASE_MS: f32 = 100.0;

pub struct Limiter {
    channels: usize,
    /// f64: in f32 bliebe die Rückkehr kurz vor 1,0 stehen (Schritt < Rechengenauigkeit).
    gain: f64,
    release: f64,
    /// Anzahl Blöcke, in denen begrenzt wurde (Diagnose).
    pub activations: u64,
}

impl Limiter {
    pub fn new(fs: f32, channels: usize) -> Self {
        Self {
            channels,
            gain: 1.0,
            release: 1.0 - (-1.0 / (f64::from(RELEASE_MS) / 1000.0 * f64::from(fs))).exp(),
            activations: 0,
        }
    }

    pub fn process(&mut self, buf: &mut [f32]) {
        let mut hit = false;
        for frame in buf.chunks_exact_mut(self.channels) {
            let peak = frame.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            if f64::from(peak) * self.gain > f64::from(THRESHOLD) {
                self.gain = f64::from(THRESHOLD) / f64::from(peak);
                hit = true;
            }
            if self.gain < 1.0 {
                let g = self.gain as f32;
                for s in frame.iter_mut() {
                    *s *= g;
                }
                self.gain += (1.0 - self.gain) * self.release;
                if self.gain > 0.9999 {
                    self.gain = 1.0;
                }
            }
        }
        if hit {
            self.activations += 1;
        }
    }

    pub fn reset(&mut self) {
        self.gain = 1.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn below_threshold_is_untouched() {
        let mut l = Limiter::new(44_100.0, 2);
        let input: Vec<f32> = (0..1000).map(|i| (i as f32 * 0.1).sin() * 0.9).collect();
        let mut buf = input.clone();
        l.process(&mut buf);
        assert_eq!(buf, input);
    }

    #[test]
    fn never_exceeds_threshold_and_recovers() {
        let mut l = Limiter::new(44_100.0, 1);
        let mut buf: Vec<f32> = (0..44_100).map(|i| (i as f32 * 0.05).sin() * 3.0).collect();
        l.process(&mut buf);
        assert!(buf.iter().all(|v| v.abs() <= THRESHOLD + 1e-6));
        let mut quiet = vec![0.1f32; 44_100];
        l.process(&mut quiet);
        assert_eq!(quiet[44_099], 0.1, "Verstärkung kehrt auf 1 zurück");
    }
}
