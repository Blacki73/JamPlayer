//! Hall nach dem bekannten Schroeder/Moorer-Aufbau (8 Kammfilter mit Dämpfung, 4 Allpässe
//! je Kanal; Verzögerungszeiten des gemeinfreien „Freeverb“-Entwurfs, auf fs skaliert).

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ReverbSettings {
    pub enabled: bool,
    /// Raumgröße 0.0–1.0.
    pub room_size: f32,
    /// Dämpfung der Höhen 0.0–1.0.
    pub damping: f32,
    /// Stereobreite 0.0–1.0.
    pub width: f32,
    /// Hallanteil 0.0–1.0.
    pub mix: f32,
}

impl Default for ReverbSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            room_size: 0.5,
            damping: 0.5,
            width: 1.0,
            mix: 0.3,
        }
    }
}

const COMBS: [usize; 8] = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
const ALLPASSES: [usize; 4] = [556, 441, 341, 225];
const STEREO_SPREAD: usize = 23;
const INPUT_GAIN: f32 = 0.015;

struct Comb {
    buf: Vec<f32>,
    pos: usize,
    store: f32,
}

impl Comb {
    fn process(&mut self, x: f32, feedback: f32, damp: f32) -> f32 {
        let y = self.buf[self.pos];
        self.store = y * (1.0 - damp) + self.store * damp;
        if self.store.abs() < 1e-20 {
            self.store = 0.0;
        }
        self.buf[self.pos] = x + self.store * feedback;
        self.pos = (self.pos + 1) % self.buf.len();
        y
    }
}

struct Allpass {
    buf: Vec<f32>,
    pos: usize,
}

impl Allpass {
    fn process(&mut self, x: f32) -> f32 {
        let b = self.buf[self.pos];
        let y = b - x;
        self.buf[self.pos] = x + b * 0.5;
        self.pos = (self.pos + 1) % self.buf.len();
        y
    }
}

struct Tank {
    combs: Vec<Comb>,
    allpasses: Vec<Allpass>,
}

impl Tank {
    fn new(fs: f32, spread: usize) -> Self {
        let scale = |n: usize| (((n + spread) as f32) * fs / 44_100.0).round().max(1.0) as usize;
        Self {
            combs: COMBS
                .iter()
                .map(|n| Comb {
                    buf: vec![0.0; scale(*n)],
                    pos: 0,
                    store: 0.0,
                })
                .collect(),
            allpasses: ALLPASSES
                .iter()
                .map(|n| Allpass {
                    buf: vec![0.0; scale(*n)],
                    pos: 0,
                })
                .collect(),
        }
    }

    fn process(&mut self, x: f32, feedback: f32, damp: f32) -> f32 {
        let mut y: f32 = self
            .combs
            .iter_mut()
            .map(|c| c.process(x, feedback, damp))
            .sum();
        for a in &mut self.allpasses {
            y = a.process(y);
        }
        y
    }

    fn clear(&mut self) {
        for c in &mut self.combs {
            c.buf.fill(0.0);
            c.store = 0.0;
        }
        for a in &mut self.allpasses {
            a.buf.fill(0.0);
        }
    }
}

pub struct Reverb {
    channels: usize,
    s: ReverbSettings,
    left: Tank,
    right: Tank,
}

impl Reverb {
    pub fn new(fs: f32, channels: usize) -> Self {
        Self {
            channels,
            s: ReverbSettings::default(),
            left: Tank::new(fs, 0),
            right: Tank::new(fs, STEREO_SPREAD),
        }
    }

    pub fn set(&mut self, s: ReverbSettings) {
        if s.enabled && !self.s.enabled {
            self.reset();
        }
        self.s = s;
    }

    pub fn reset(&mut self) {
        self.left.clear();
        self.right.clear();
    }

    /// Bearbeitet die ersten beiden Kanäle (Mono: einen); weitere Kanäle bleiben trocken.
    pub fn process(&mut self, buf: &mut [f32]) {
        if !self.s.enabled {
            return;
        }
        let feedback = self.s.room_size.clamp(0.0, 1.0) * 0.28 + 0.7;
        let damp = self.s.damping.clamp(0.0, 1.0) * 0.4;
        let mix = self.s.mix.clamp(0.0, 1.0);
        let width = self.s.width.clamp(0.0, 1.0);
        let wet1 = mix * (width / 2.0 + 0.5);
        let wet2 = mix * ((1.0 - width) / 2.0);
        let dry = 1.0 - mix * 0.5;
        for frame in buf.chunks_exact_mut(self.channels) {
            if self.channels == 1 {
                let x = frame[0];
                let y = self.left.process(x * INPUT_GAIN, feedback, damp);
                frame[0] = x * dry + y * mix;
                continue;
            }
            let (l, r) = (frame[0], frame[1]);
            let input = (l + r) * INPUT_GAIN;
            let yl = self.left.process(input, feedback, damp);
            let yr = self.right.process(input, feedback, damp);
            frame[0] = l * dry + yl * wet1 + yr * wet2;
            frame[1] = r * dry + yr * wet1 + yl * wet2;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tail_decays_and_stays_finite() {
        let fs = 44_100.0;
        let mut r = Reverb::new(fs, 2);
        r.set(ReverbSettings {
            enabled: true,
            room_size: 1.0,
            damping: 0.0,
            ..Default::default()
        });
        let mut buf = vec![0.0f32; 44_100 * 2 * 8];
        buf[0] = 1.0;
        buf[1] = 1.0;
        r.process(&mut buf);
        assert!(buf.iter().all(|v| v.is_finite()));
        let energy = |x: &[f32]| x.iter().map(|v| v * v).sum::<f32>();
        let early = energy(&buf[44_100..44_100 * 2]);
        let late = energy(&buf[44_100 * 14..]);
        assert!(early > 0.0, "Hallfahne vorhanden");
        assert!(late < early * 0.01, "Hall klingt ab: {late} vs {early}");
    }
}
