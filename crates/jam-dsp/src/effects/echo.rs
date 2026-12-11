//! Echo: Verzögerung mit Rückkopplung.

use super::delay::DelayLine;

pub const MAX_DELAY_MS: f32 = 2000.0;

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct EchoSettings {
    pub enabled: bool,
    /// Verzögerung in ms (1–2000).
    pub delay_ms: f32,
    /// Rückkopplung 0.0–0.95.
    pub feedback: f32,
    /// Anteil des Echos 0.0–1.0.
    pub mix: f32,
}

impl Default for EchoSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            delay_ms: 350.0,
            feedback: 0.4,
            mix: 0.35,
        }
    }
}

pub struct Echo {
    fs: f32,
    channels: usize,
    s: EchoSettings,
    lines: Vec<DelayLine>,
}

impl Echo {
    pub fn new(fs: f32, channels: usize) -> Self {
        let max = (MAX_DELAY_MS / 1000.0 * fs) as usize + 1;
        Self {
            fs,
            channels,
            s: EchoSettings::default(),
            lines: (0..channels).map(|_| DelayLine::new(max)).collect(),
        }
    }

    pub fn set(&mut self, s: EchoSettings) {
        if s.enabled && !self.s.enabled {
            self.reset();
        }
        self.s = s;
    }

    pub fn reset(&mut self) {
        self.lines.iter_mut().for_each(|l| l.clear());
    }

    pub fn process(&mut self, buf: &mut [f32]) {
        if !self.s.enabled {
            return;
        }
        let d = (self.s.delay_ms.clamp(1.0, MAX_DELAY_MS) / 1000.0 * self.fs).round() as usize;
        let fb = self.s.feedback.clamp(0.0, 0.95);
        let mix = self.s.mix.clamp(0.0, 1.0);
        for frame in buf.chunks_exact_mut(self.channels) {
            for (c, s) in frame.iter_mut().enumerate() {
                let line = &mut self.lines[c];
                let delayed = line.tap(d);
                line.push(*s + delayed * fb);
                *s += delayed * mix;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn impulse_repeats_with_feedback() {
        let mut e = Echo::new(1000.0, 1);
        e.set(EchoSettings {
            enabled: true,
            delay_ms: 100.0,
            feedback: 0.5,
            mix: 1.0,
        });
        let mut buf = vec![0.0f32; 400];
        buf[0] = 1.0;
        e.process(&mut buf);
        assert_eq!(buf[0], 1.0);
        assert!((buf[100] - 1.0).abs() < 1e-6);
        assert!((buf[200] - 0.5).abs() < 1e-6);
        assert!((buf[300] - 0.25).abs() < 1e-6);
        assert_eq!(buf[150], 0.0);
    }
}
