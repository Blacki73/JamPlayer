//! Stimmentferner: entfernt mittig abgemischte Anteile (L−R), Bass bleibt erhalten.

use crate::biquad::{Coeffs, State};

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct VoiceRemoverSettings {
    pub enabled: bool,
    /// Bis zu dieser Frequenz bleibt der Mittenanteil erhalten (Bass, Bassdrum), 0 = aus.
    pub keep_bass_hz: f32,
}

impl Default for VoiceRemoverSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            keep_bass_hz: 150.0,
        }
    }
}

pub struct VoiceRemover {
    fs: f64,
    channels: usize,
    s: VoiceRemoverSettings,
    lp: Coeffs,
    state: [State; 2],
}

impl VoiceRemover {
    pub fn new(fs: f32, channels: usize) -> Self {
        Self {
            fs: f64::from(fs),
            channels,
            s: VoiceRemoverSettings {
                enabled: false,
                keep_bass_hz: -1.0,
            },
            lp: Coeffs::IDENTITY,
            state: [State::default(); 2],
        }
    }

    pub fn set(&mut self, s: VoiceRemoverSettings) {
        if s.keep_bass_hz != self.s.keep_bass_hz {
            self.lp = if s.keep_bass_hz > 0.0 {
                Coeffs::low_pass(
                    f64::from(s.keep_bass_hz.clamp(20.0, 1000.0)),
                    std::f64::consts::FRAC_1_SQRT_2,
                    self.fs,
                )
            } else {
                Coeffs::IDENTITY
            };
        }
        self.s = s;
    }

    pub fn reset(&mut self) {
        self.state.iter_mut().for_each(|s| s.reset());
    }

    /// Wirkt nur bei mindestens zwei Kanälen (auf die ersten beiden).
    pub fn process(&mut self, buf: &mut [f32]) {
        if !self.s.enabled || self.channels < 2 {
            return;
        }
        let keep = self.s.keep_bass_hz > 0.0;
        for frame in buf.chunks_exact_mut(self.channels) {
            let (l, r) = (f64::from(frame[0]), f64::from(frame[1]));
            let side = (l - r) / 2.0;
            let bass = if keep {
                let y = self.state[0].process(&self.lp, (l + r) / 2.0);
                self.state[1].process(&self.lp, y)
            } else {
                0.0
            };
            frame[0] = (side + bass) as f32;
            frame[1] = (-side + bass) as f32;
        }
        self.state.iter_mut().for_each(|s| s.flush_denormals());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_center_keeps_sides() {
        let mut v = VoiceRemover::new(44_100.0, 2);
        v.set(VoiceRemoverSettings {
            enabled: true,
            keep_bass_hz: 0.0,
        });
        // Mitte (gleich auf beiden Kanälen) → 0, Seite (nur links) → bleibt
        let mut buf = vec![0.5, 0.5, 0.3, 0.0];
        v.process(&mut buf);
        assert_eq!(&buf[..2], &[0.0, 0.0]);
        assert!((buf[2] - 0.15).abs() < 1e-6 && (buf[3] + 0.15).abs() < 1e-6);
    }
}
