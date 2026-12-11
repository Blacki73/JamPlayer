//! Chorus und Flanger: per LFO modulierte Verzögerung (rechter Kanal mit 90° Phasenversatz).

use super::delay::DelayLine;

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ModSettings {
    pub enabled: bool,
    /// Grundverzögerung in ms.
    pub delay_ms: f32,
    /// Modulationstiefe in ms.
    pub depth_ms: f32,
    /// LFO-Frequenz in Hz.
    pub rate_hz: f32,
    /// Rückkopplung −0.95–0.95.
    pub feedback: f32,
    /// Effektanteil 0.0–1.0.
    pub mix: f32,
}

impl ModSettings {
    pub const CHORUS: ModSettings = ModSettings {
        enabled: false,
        delay_ms: 15.0,
        depth_ms: 5.0,
        rate_hz: 0.8,
        feedback: 0.1,
        mix: 0.5,
    };
    pub const FLANGER: ModSettings = ModSettings {
        enabled: false,
        delay_ms: 1.0,
        depth_ms: 2.0,
        rate_hz: 0.25,
        feedback: 0.6,
        mix: 0.5,
    };
}

/// Größte zulässige Gesamtverzögerung (Grund + Tiefe) in ms.
pub const MAX_MOD_MS: f32 = 50.0;

pub struct Modulation {
    fs: f32,
    channels: usize,
    s: ModSettings,
    lines: Vec<DelayLine>,
    phase: f32,
}

impl Modulation {
    pub fn new(fs: f32, channels: usize, defaults: ModSettings) -> Self {
        let max = (MAX_MOD_MS / 1000.0 * fs) as usize + 4;
        Self {
            fs,
            channels,
            s: defaults,
            lines: (0..channels).map(|_| DelayLine::new(max)).collect(),
            phase: 0.0,
        }
    }

    pub fn set(&mut self, s: ModSettings) {
        if s.enabled && !self.s.enabled {
            self.reset();
        }
        self.s = s;
    }

    pub fn reset(&mut self) {
        self.lines.iter_mut().for_each(|l| l.clear());
        self.phase = 0.0;
    }

    pub fn process(&mut self, buf: &mut [f32]) {
        if !self.s.enabled {
            return;
        }
        let ms = self.fs / 1000.0;
        let base = self.s.delay_ms.clamp(0.1, MAX_MOD_MS) * ms;
        let depth = self
            .s
            .depth_ms
            .clamp(0.0, MAX_MOD_MS - self.s.delay_ms.max(0.1))
            * ms;
        let inc = self.s.rate_hz.clamp(0.01, 20.0) / self.fs;
        let fb = self.s.feedback.clamp(-0.95, 0.95);
        let mix = self.s.mix.clamp(0.0, 1.0);
        for frame in buf.chunks_exact_mut(self.channels) {
            for (c, s) in frame.iter_mut().enumerate() {
                let ph = self.phase + if c % 2 == 1 { 0.25 } else { 0.0 };
                let lfo = 0.5 + 0.5 * (std::f32::consts::TAU * ph).sin();
                let line = &mut self.lines[c];
                let delayed = line.tap_frac(1.0 + base + depth * lfo);
                line.push(*s + delayed * fb);
                *s = (*s + delayed * mix) / (1.0 + mix);
            }
            self.phase = (self.phase + inc).fract();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_is_bounded_and_modulated() {
        let fs = 44_100.0;
        let mut m = Modulation::new(fs, 2, ModSettings::FLANGER);
        m.set(ModSettings {
            enabled: true,
            feedback: 0.95,
            ..ModSettings::FLANGER
        });
        let input: Vec<f32> = (0..fs as usize * 4)
            .flat_map(|i| {
                let v = (i as f32 * 0.07).sin() * 0.5;
                [v, v]
            })
            .collect();
        let mut buf = input.clone();
        m.process(&mut buf);
        assert!(buf.iter().all(|v| v.is_finite() && v.abs() < 10.0));
        assert!(buf.iter().zip(&input).any(|(a, b)| (a - b).abs() > 0.05));
    }
}
