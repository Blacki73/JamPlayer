//! Bassanhebung (Tiefen-Kuhschwanzfilter).

use crate::biquad::{Coeffs, State};

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct BassSettings {
    pub enabled: bool,
    /// Anhebung in dB (0–15).
    pub gain_db: f32,
    /// Eckfrequenz in Hz (40–250).
    pub freq_hz: f32,
}

impl Default for BassSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            gain_db: 6.0,
            freq_hz: 100.0,
        }
    }
}

pub struct Bass {
    fs: f64,
    channels: usize,
    s: BassSettings,
    coeffs: Coeffs,
    states: Vec<State>,
}

impl Bass {
    pub fn new(fs: f32, channels: usize) -> Self {
        Self {
            fs: f64::from(fs),
            channels,
            s: BassSettings {
                enabled: false,
                gain_db: 0.0,
                freq_hz: 0.0,
            },
            coeffs: Coeffs::IDENTITY,
            states: vec![State::default(); channels],
        }
    }

    pub fn set(&mut self, s: BassSettings) {
        if s == self.s {
            return;
        }
        self.coeffs = if s.enabled {
            Coeffs::low_shelf(
                f64::from(s.freq_hz.clamp(40.0, 250.0)),
                f64::from(s.gain_db.clamp(0.0, 15.0)),
                self.fs,
            )
        } else {
            Coeffs::IDENTITY
        };
        self.s = s;
    }

    pub fn reset(&mut self) {
        self.states.iter_mut().for_each(|s| s.reset());
    }

    pub fn process(&mut self, buf: &mut [f32]) {
        if self.coeffs.is_identity() {
            return;
        }
        for frame in buf.chunks_exact_mut(self.channels) {
            for (c, s) in frame.iter_mut().enumerate() {
                *s = self.states[c].process(&self.coeffs, f64::from(*s)) as f32;
            }
        }
        self.states.iter_mut().for_each(|s| s.flush_denormals());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boosts_low_frequencies() {
        let mut b = Bass::new(44_100.0, 1);
        b.set(BassSettings {
            enabled: true,
            gain_db: 12.0,
            freq_hz: 100.0,
        });
        assert!((b.coeffs.magnitude_db(20.0, 44_100.0) - 12.0).abs() < 0.5);
        assert!(b.coeffs.magnitude_db(5_000.0, 44_100.0).abs() < 0.1);
    }
}
