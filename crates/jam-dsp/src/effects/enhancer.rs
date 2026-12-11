//! Enhancer (Exciter): erzeugt aus dem Hochtonanteil weiche Obertöne und mischt sie zu.

use crate::biquad::{Coeffs, State};

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct EnhancerSettings {
    pub enabled: bool,
    /// Stärke 0.0–1.0.
    pub amount: f32,
}

impl Default for EnhancerSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            amount: 0.4,
        }
    }
}

const CUTOFF_HZ: f64 = 3_000.0;
const DRIVE: f32 = 4.0;

pub struct Enhancer {
    channels: usize,
    s: EnhancerSettings,
    hp: Coeffs,
    states: Vec<State>,
}

impl Enhancer {
    pub fn new(fs: f32, channels: usize) -> Self {
        let fs = f64::from(fs);
        Self {
            channels,
            s: EnhancerSettings::default(),
            hp: Coeffs::high_pass(CUTOFF_HZ.min(0.4 * fs), std::f64::consts::FRAC_1_SQRT_2, fs),
            states: vec![State::default(); channels],
        }
    }

    pub fn set(&mut self, s: EnhancerSettings) {
        self.s = s;
    }

    pub fn reset(&mut self) {
        self.states.iter_mut().for_each(|s| s.reset());
    }

    pub fn process(&mut self, buf: &mut [f32]) {
        if !self.s.enabled || self.s.amount <= 0.0 {
            return;
        }
        let amount = self.s.amount.clamp(0.0, 1.0);
        for frame in buf.chunks_exact_mut(self.channels) {
            for (c, s) in frame.iter_mut().enumerate() {
                let high = self.states[c].process(&self.hp, f64::from(*s)) as f32;
                let harm = (high * DRIVE).tanh() / DRIVE;
                *s += harm * amount;
            }
        }
        self.states.iter_mut().for_each(|s| s.flush_denormals());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_bass_alone_and_adds_highs() {
        let fs = 44_100.0;
        let mut e = Enhancer::new(fs, 1);
        e.set(EnhancerSettings {
            enabled: true,
            amount: 1.0,
        });
        let low: Vec<f32> = (0..44_100)
            .map(|i| (std::f32::consts::TAU * 50.0 * i as f32 / fs).sin() * 0.5)
            .collect();
        let mut buf = low.clone();
        e.process(&mut buf);
        let diff = buf[22_050..]
            .iter()
            .zip(&low[22_050..])
            .fold(0.0f32, |m, (a, b)| m.max((a - b).abs()));
        assert!(diff < 0.01, "Tiefen fast unverändert: {diff}");
        let high: Vec<f32> = (0..44_100)
            .map(|i| (std::f32::consts::TAU * 8000.0 * i as f32 / fs).sin() * 0.5)
            .collect();
        let mut buf = high.clone();
        e.process(&mut buf);
        let e_in: f32 = high.iter().map(|v| v * v).sum();
        let e_out: f32 = buf.iter().map(|v| v * v).sum();
        assert!(e_out > e_in * 1.1, "Höhen angehoben");
    }
}
