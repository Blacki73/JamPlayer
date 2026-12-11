//! Verzögerungsleitung mit fester Maximallänge (keine Allokation nach dem Anlegen).

pub struct DelayLine {
    buf: Vec<f32>,
    pos: usize,
}

impl DelayLine {
    pub fn new(max_samples: usize) -> Self {
        Self {
            buf: vec![0.0; max_samples.max(2) + 2],
            pos: 0,
        }
    }

    pub fn push(&mut self, x: f32) {
        self.pos = if self.pos == 0 {
            self.buf.len() - 1
        } else {
            self.pos - 1
        };
        self.buf[self.pos] = x;
    }

    /// Wert vor `d` Samples (ganzzahlig, 1 = zuletzt geschriebener).
    pub fn tap(&self, d: usize) -> f32 {
        let d = d.clamp(1, self.buf.len() - 1) - 1;
        self.buf[(self.pos + d) % self.buf.len()]
    }

    /// Wert vor `d` Samples mit linearer Interpolation (d ≥ 1).
    pub fn tap_frac(&self, d: f32) -> f32 {
        let d = d.clamp(1.0, (self.buf.len() - 2) as f32);
        let i = d.floor();
        let frac = d - i;
        let a = self.tap(i as usize);
        let b = self.tap(i as usize + 1);
        a + (b - a) * frac
    }

    pub fn clear(&mut self) {
        self.buf.fill(0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taps() {
        let mut d = DelayLine::new(8);
        for x in 1..=5 {
            d.push(x as f32);
        }
        assert_eq!(d.tap(1), 5.0);
        assert_eq!(d.tap(3), 3.0);
        assert_eq!(d.tap_frac(1.5), 4.5);
    }
}
