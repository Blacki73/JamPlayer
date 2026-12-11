//! Lautstärke-Kennlinien. Die genaue Kennlinie des Originals ist **[UNBESTÄTIGT]**;
//! hier: linear, logarithmisch (60 dB Regelbereich), logarithmisch mit Loudness-Ausgleich.

use crate::biquad::{Coeffs, State};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum VolumeCurve {
    Linear,
    #[default]
    Logarithmic,
    /// Logarithmisch; bei kleiner Lautstärke werden Tiefen und Höhen angehoben
    /// (gehörrichtige Lautstärke).
    Loudness,
}

/// Regelbereich der logarithmischen Kennlinien in dB.
pub const LOG_RANGE_DB: f32 = 60.0;
/// Maximale Anhebung der Tiefen (Höhen: halber Wert) bei Loudness.
pub const LOUDNESS_MAX_DB: f32 = 10.0;

impl VolumeCurve {
    /// Verstärkungsfaktor für die Reglerstellung `v` (0.0–1.0).
    pub fn gain(self, v: f32) -> f32 {
        let v = v.clamp(0.0, 1.0);
        match self {
            VolumeCurve::Linear => v,
            _ if v <= 0.0 => 0.0,
            _ => 10f32.powf(LOG_RANGE_DB * (v - 1.0) / 20.0),
        }
    }
}

/// Loudness-Filter (zwei Kuhschwanzfilter), nur bei [`VolumeCurve::Loudness`] aktiv.
pub struct Loudness {
    fs: f64,
    channels: usize,
    level: f32,
    low: Coeffs,
    high: Coeffs,
    states: Vec<[State; 2]>,
}

impl Loudness {
    pub fn new(fs: f32, channels: usize) -> Self {
        Self {
            fs: f64::from(fs),
            channels,
            level: 1.0,
            low: Coeffs::IDENTITY,
            high: Coeffs::IDENTITY,
            states: vec![[State::default(); 2]; channels],
        }
    }

    /// Setzt die Reglerstellung; Koeffizienten werden nur bei Änderung neu berechnet.
    pub fn set_level(&mut self, v: f32) {
        if (v - self.level).abs() < 0.002 {
            return;
        }
        self.level = v;
        let boost = f64::from((1.0 - v.clamp(0.0, 1.0)) * LOUDNESS_MAX_DB);
        self.low = Coeffs::low_shelf(100.0, boost, self.fs);
        self.high = Coeffs::high_shelf(10_000.0f64.min(0.4 * self.fs), boost / 2.0, self.fs);
    }

    pub fn process(&mut self, buf: &mut [f32]) {
        if self.low.is_identity() && self.high.is_identity() {
            return;
        }
        for frame in buf.chunks_exact_mut(self.channels) {
            for (c, s) in frame.iter_mut().enumerate() {
                let st = &mut self.states[c];
                let x = st[0].process(&self.low, f64::from(*s));
                *s = st[1].process(&self.high, x) as f32;
            }
        }
        for st in self.states.iter_mut().flatten() {
            st.flush_denormals();
        }
    }

    pub fn reset(&mut self) {
        self.states.iter_mut().flatten().for_each(|s| s.reset());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curves() {
        assert_eq!(VolumeCurve::Linear.gain(0.5), 0.5);
        assert_eq!(VolumeCurve::Logarithmic.gain(1.0), 1.0);
        assert_eq!(VolumeCurve::Logarithmic.gain(0.0), 0.0);
        let half = VolumeCurve::Logarithmic.gain(0.5);
        assert!((20.0 * half.log10() + 30.0).abs() < 1e-3, "Mitte = −30 dB");
        // monoton
        let mut last = -1.0;
        for i in 0..=100 {
            let g = VolumeCurve::Loudness.gain(i as f32 / 100.0);
            assert!(g > last || (i == 0 && g == 0.0));
            last = g;
        }
    }

    #[test]
    fn loudness_boosts_bass_at_low_volume_only() {
        let mut l = Loudness::new(48_000.0, 1);
        l.set_level(1.0);
        let mut buf = vec![0.5f32; 100];
        l.process(&mut buf);
        assert!(
            buf.iter().all(|v| *v == 0.5),
            "volle Lautstärke: unverändert"
        );
        l.set_level(0.2);
        assert!(l.low.magnitude_db(30.0, 48_000.0) > 7.0);
    }
}
