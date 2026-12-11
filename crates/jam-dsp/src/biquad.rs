//! Biquad-Filter nach den bekannten „Audio EQ Cookbook“-Formeln (R. Bristow-Johnson),
//! Transposed Direct Form II.

use std::f64::consts::PI;

/// Normierte Koeffizienten (a0 = 1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Coeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl Coeffs {
    pub const IDENTITY: Coeffs = Coeffs {
        b0: 1.0,
        b1: 0.0,
        b2: 0.0,
        a1: 0.0,
        a2: 0.0,
    };

    fn norm(b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) -> Self {
        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }

    fn w0(freq: f64, fs: f64) -> (f64, f64) {
        let w0 = 2.0 * PI * freq / fs;
        (w0.cos(), w0.sin())
    }

    /// Glockenfilter (Peaking EQ).
    pub fn peaking(freq: f64, q: f64, gain_db: f64, fs: f64) -> Self {
        if gain_db == 0.0 {
            return Self::IDENTITY;
        }
        let a = 10f64.powf(gain_db / 40.0);
        let (cw, sw) = Self::w0(freq, fs);
        let alpha = sw / (2.0 * q);
        Self::norm(
            1.0 + alpha * a,
            -2.0 * cw,
            1.0 - alpha * a,
            1.0 + alpha / a,
            -2.0 * cw,
            1.0 - alpha / a,
        )
    }

    /// Kuhschwanzfilter für Tiefen (Flankensteilheit S = 1).
    pub fn low_shelf(freq: f64, gain_db: f64, fs: f64) -> Self {
        if gain_db == 0.0 {
            return Self::IDENTITY;
        }
        let a = 10f64.powf(gain_db / 40.0);
        let (cw, sw) = Self::w0(freq, fs);
        let alpha = sw / 2.0 * std::f64::consts::SQRT_2;
        let sa = 2.0 * a.sqrt() * alpha;
        Self::norm(
            a * ((a + 1.0) - (a - 1.0) * cw + sa),
            2.0 * a * ((a - 1.0) - (a + 1.0) * cw),
            a * ((a + 1.0) - (a - 1.0) * cw - sa),
            (a + 1.0) + (a - 1.0) * cw + sa,
            -2.0 * ((a - 1.0) + (a + 1.0) * cw),
            (a + 1.0) + (a - 1.0) * cw - sa,
        )
    }

    /// Kuhschwanzfilter für Höhen (Flankensteilheit S = 1).
    pub fn high_shelf(freq: f64, gain_db: f64, fs: f64) -> Self {
        if gain_db == 0.0 {
            return Self::IDENTITY;
        }
        let a = 10f64.powf(gain_db / 40.0);
        let (cw, sw) = Self::w0(freq, fs);
        let alpha = sw / 2.0 * std::f64::consts::SQRT_2;
        let sa = 2.0 * a.sqrt() * alpha;
        Self::norm(
            a * ((a + 1.0) + (a - 1.0) * cw + sa),
            -2.0 * a * ((a - 1.0) + (a + 1.0) * cw),
            a * ((a + 1.0) + (a - 1.0) * cw - sa),
            (a + 1.0) - (a - 1.0) * cw + sa,
            2.0 * ((a - 1.0) - (a + 1.0) * cw),
            (a + 1.0) - (a - 1.0) * cw - sa,
        )
    }

    pub fn low_pass(freq: f64, q: f64, fs: f64) -> Self {
        let (cw, sw) = Self::w0(freq, fs);
        let alpha = sw / (2.0 * q);
        Self::norm(
            (1.0 - cw) / 2.0,
            1.0 - cw,
            (1.0 - cw) / 2.0,
            1.0 + alpha,
            -2.0 * cw,
            1.0 - alpha,
        )
    }

    pub fn high_pass(freq: f64, q: f64, fs: f64) -> Self {
        let (cw, sw) = Self::w0(freq, fs);
        let alpha = sw / (2.0 * q);
        Self::norm(
            (1.0 + cw) / 2.0,
            -(1.0 + cw),
            (1.0 + cw) / 2.0,
            1.0 + alpha,
            -2.0 * cw,
            1.0 - alpha,
        )
    }

    pub fn is_identity(&self) -> bool {
        *self == Self::IDENTITY
    }

    /// Betragsfrequenzgang in dB bei `freq` (für Anzeige und Tests).
    pub fn magnitude_db(&self, freq: f64, fs: f64) -> f64 {
        let w = 2.0 * PI * freq / fs;
        let (c1, s1, c2, s2) = (w.cos(), w.sin(), (2.0 * w).cos(), (2.0 * w).sin());
        let num_re = self.b0 + self.b1 * c1 + self.b2 * c2;
        let num_im = -(self.b1 * s1 + self.b2 * s2);
        let den_re = 1.0 + self.a1 * c1 + self.a2 * c2;
        let den_im = -(self.a1 * s1 + self.a2 * s2);
        let num = num_re * num_re + num_im * num_im;
        let den = den_re * den_re + den_im * den_im;
        10.0 * (num / den).log10()
    }
}

/// Filterzustand eines Kanals. Rechnet intern in f64 (stabil bei tiefen Frequenzen).
#[derive(Debug, Clone, Copy, Default)]
pub struct State {
    z1: f64,
    z2: f64,
}

impl State {
    #[inline]
    pub fn process(&mut self, c: &Coeffs, x: f64) -> f64 {
        let y = c.b0 * x + self.z1;
        self.z1 = c.b1 * x - c.a1 * y + self.z2;
        self.z2 = c.b2 * x - c.a2 * y;
        y
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Setzt winzige Restwerte auf 0 (verhindert langsame Denormal-Berechnungen in Stille).
    #[inline]
    pub fn flush_denormals(&mut self) {
        if self.z1.abs() < 1e-25 {
            self.z1 = 0.0;
        }
        if self.z2.abs() < 1e-25 {
            self.z2 = 0.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peaking_hits_gain_at_center() {
        let c = Coeffs::peaking(1000.0, 1.0, 6.0, 48_000.0);
        assert!((c.magnitude_db(1000.0, 48_000.0) - 6.0).abs() < 1e-9);
        assert!(c.magnitude_db(20.0, 48_000.0).abs() < 0.05);
    }

    #[test]
    fn shelves_reach_gain() {
        let fs = 44_100.0;
        let l = Coeffs::low_shelf(100.0, 9.0, fs);
        assert!((l.magnitude_db(10.0, fs) - 9.0).abs() < 0.1);
        assert!(l.magnitude_db(10_000.0, fs).abs() < 0.1);
        let h = Coeffs::high_shelf(8000.0, -6.0, fs);
        assert!((h.magnitude_db(20_000.0, fs) + 6.0).abs() < 0.3);
        assert!(h.magnitude_db(100.0, fs).abs() < 0.1);
    }

    #[test]
    fn processing_matches_analytic_response() {
        let fs = 48_000.0;
        let c = Coeffs::peaking(500.0, 2.0, -9.0, fs);
        let mut st = State::default();
        let mut peak = 0.0f64;
        for i in 0..48_000 {
            let x = (2.0 * PI * 500.0 * i as f64 / fs).sin();
            let y = st.process(&c, x);
            if i > 24_000 {
                peak = peak.max(y.abs());
            }
        }
        assert!((20.0 * peak.log10() + 9.0).abs() < 0.05);
    }
}
