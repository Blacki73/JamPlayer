//! Grafischer 20-Band-Equalizer.
//!
//! Bandfrequenzen: Halboktav-Raster von 31 Hz bis 22 kHz. Die öffentlichen Angaben nennen
//! 20 Bänder inklusive 43 Hz und 22 kHz; das genaue Raster des Originals ist
//! **[UNBESTÄTIGT]** und wird in `docs/spec/config-files.md` durch Beobachtung geprüft.

use crate::biquad::{Coeffs, State};

pub const BANDS: usize = 20;

/// Mittenfrequenzen der Bänder in Hz.
pub const BAND_FREQS: [f32; BANDS] = [
    31.0, 43.0, 63.0, 87.0, 125.0, 175.0, 250.0, 350.0, 500.0, 700.0, 1_000.0, 1_400.0, 2_000.0,
    2_800.0, 4_000.0, 5_600.0, 8_000.0, 11_200.0, 16_000.0, 22_000.0,
];

/// Einstellbereich je Band und Vorverstärkung in dB.
pub const GAIN_RANGE_DB: f32 = 15.0;

/// Güte der Bandfilter. Breiter als das Halboktav-Raster (Q ≈ 2,87), damit nach der
/// Überlappungskorrektur (siehe [`EqDesign::new`]) kaum Welligkeit zwischen den Bändern bleibt.
const BAND_Q: f64 = std::f64::consts::SQRT_2;

/// Einstellungen des Equalizers (reine Daten, kopierbar).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct EqSettings {
    pub enabled: bool,
    /// Vorverstärkung in dB.
    pub preamp_db: f32,
    /// Verstärkung je Band in dB.
    pub gains_db: [f32; BANDS],
}

impl Default for EqSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            preamp_db: 0.0,
            gains_db: [0.0; BANDS],
        }
    }
}

impl EqSettings {
    /// Wirkt der Equalizer hörbar?
    pub fn is_active(&self) -> bool {
        self.enabled && (self.preamp_db != 0.0 || self.gains_db.iter().any(|g| *g != 0.0))
    }

    /// Begrenzt alle Werte auf den Einstellbereich.
    pub fn clamped(mut self) -> Self {
        self.preamp_db = self.preamp_db.clamp(-GAIN_RANGE_DB, GAIN_RANGE_DB);
        for g in &mut self.gains_db {
            *g = g.clamp(-GAIN_RANGE_DB, GAIN_RANGE_DB);
        }
        self
    }
}

/// Filterkoeffizienten eines Bandes. Bänder oberhalb 0,45·fs werden als Höhen-Kuhschwanz bei
/// 0,45·fs umgesetzt (z. B. 22 kHz bei 44,1 kHz Abtastrate).
pub fn band_coeffs(band: usize, gain_db: f64, fs: f64) -> Coeffs {
    let f = f64::from(BAND_FREQS[band]);
    let limit = 0.45 * fs;
    if f >= limit {
        Coeffs::high_shelf(limit, gain_db, fs)
    } else {
        Coeffs::peaking(f, BAND_Q, gain_db, fs)
    }
}

/// Messfrequenz eines Bandes (Mitte, bzw. Grenze für Kuhschwanz-Bänder).
fn probe_freq(band: usize, fs: f64) -> f64 {
    f64::from(BAND_FREQS[band]).min(0.45 * fs)
}

/// Fertig berechnete Filter für eine Abtastrate. Wird auf der Steuerseite erzeugt
/// (rechenintensiv) und im Echtzeitpfad nur übernommen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EqDesign {
    pub active: bool,
    pub preamp: f64,
    pub coeffs: [Coeffs; BANDS],
}

impl EqDesign {
    pub const BYPASS: EqDesign = EqDesign {
        active: false,
        preamp: 1.0,
        coeffs: [Coeffs::IDENTITY; BANDS],
    };

    /// Berechnet die Filter so, dass der Gesamtfrequenzgang an jeder Bandmitte dem
    /// eingestellten Wert entspricht (Ausgleich der Überlappung benachbarter Bänder).
    pub fn new(settings: &EqSettings, fs: f32) -> Self {
        if !settings.is_active() {
            return Self::BYPASS;
        }
        let s = settings.clamped();
        let fs = f64::from(fs);
        let target: [f64; BANDS] = std::array::from_fn(|b| f64::from(s.gains_db[b]));
        let limit = f64::from(GAIN_RANGE_DB) * 2.0;
        let mut g = target;
        if target.iter().any(|t| *t != 0.0) {
            for _ in 0..80 {
                let coeffs: [Coeffs; BANDS] = std::array::from_fn(|b| band_coeffs(b, g[b], fs));
                let mut max_err = 0.0f64;
                for i in 0..BANDS {
                    let f = probe_freq(i, fs);
                    let resp: f64 = coeffs.iter().map(|c| c.magnitude_db(f, fs)).sum();
                    let err = target[i] - resp;
                    max_err = max_err.max(err.abs());
                    g[i] = (g[i] + 0.5 * err).clamp(-limit, limit);
                }
                if max_err < 0.005 {
                    break;
                }
            }
        }
        Self {
            active: true,
            preamp: 10f64.powf(f64::from(s.preamp_db) / 20.0),
            coeffs: std::array::from_fn(|b| band_coeffs(b, g[b], fs)),
        }
    }

    /// Gesamtfrequenzgang in dB bei `freq` (für die Anzeige der EQ-Kurve).
    pub fn response_db(&self, freq: f32, fs: f32) -> f32 {
        if !self.active {
            return 0.0;
        }
        let mut db = 20.0 * self.preamp.log10();
        for c in &self.coeffs {
            db += c.magnitude_db(f64::from(freq), f64::from(fs));
        }
        db as f32
    }
}

/// Echtzeit-Verarbeitung des Equalizers.
pub struct Equalizer {
    channels: usize,
    design: EqDesign,
    states: Vec<[State; BANDS]>,
}

impl Equalizer {
    pub fn new(channels: usize) -> Self {
        Self {
            channels,
            design: EqDesign::BYPASS,
            states: vec![[State::default(); BANDS]; channels],
        }
    }

    /// Übernimmt einen fertigen Entwurf (ohne Allokation; Filterzustände bleiben erhalten).
    pub fn set_design(&mut self, d: &EqDesign) {
        if !self.design.active && d.active {
            self.reset();
        }
        self.design = *d;
    }

    pub fn reset(&mut self) {
        self.states.iter_mut().flatten().for_each(|st| st.reset());
    }

    pub fn is_active(&self) -> bool {
        self.design.active
    }

    pub fn process(&mut self, buf: &mut [f32]) {
        if !self.design.active {
            return;
        }
        let d = &self.design;
        let used: [bool; BANDS] = std::array::from_fn(|b| !d.coeffs[b].is_identity());
        for frame in buf.chunks_exact_mut(self.channels) {
            for (c, s) in frame.iter_mut().enumerate() {
                let st = &mut self.states[c];
                let mut x = f64::from(*s) * d.preamp;
                for b in 0..BANDS {
                    if used[b] {
                        x = st[b].process(&d.coeffs[b], x);
                    }
                }
                *s = x as f32;
            }
        }
        self.states
            .iter_mut()
            .flatten()
            .for_each(|st| st.flush_denormals());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eq_with(s: &EqSettings, fs: f32) -> Equalizer {
        let mut eq = Equalizer::new(2);
        eq.set_design(&EqDesign::new(s, fs));
        eq
    }

    /// Verstärkung eines Sinus in dB (Effektivwert der eingeschwungenen zweiten Hälfte).
    fn sine_gain_db(eq: &mut Equalizer, f: f32, fs: f32) -> f32 {
        let n = fs as usize;
        let input: Vec<f32> = (0..n)
            .flat_map(|i| {
                let v = (std::f64::consts::TAU * f64::from(f) * i as f64 / f64::from(fs)).sin()
                    as f32
                    * 0.1;
                [v, v]
            })
            .collect();
        let mut buf = input.clone();
        eq.process(&mut buf);
        let rms = |x: &[f32]| (x.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>()).sqrt();
        (20.0 * (rms(&buf[n..]) / rms(&input[n..])).log10()) as f32
    }

    #[test]
    fn flat_or_disabled_is_bit_exact_bypass() {
        let input: Vec<f32> = (0..1000).map(|i| (i as f32 * 0.01).sin()).collect();
        let mut buf = input.clone();
        let flat = EqSettings {
            enabled: true,
            ..Default::default()
        };
        eq_with(&flat, 44_100.0).process(&mut buf);
        assert_eq!(buf, input);
        let mut s = EqSettings::default();
        s.gains_db[5] = 10.0; // aber nicht eingeschaltet
        eq_with(&s, 44_100.0).process(&mut buf);
        assert_eq!(buf, input);
    }

    #[test]
    fn single_band_hits_its_gain() {
        let fs = 48_000.0;
        for (band, gain) in [(4usize, 9.0f32), (10, -12.0), (16, 6.0)] {
            let mut s = EqSettings {
                enabled: true,
                ..Default::default()
            };
            s.gains_db[band] = gain;
            let mut eq = eq_with(&s, fs);
            let got = sine_gain_db(&mut eq, BAND_FREQS[band], fs);
            assert!(
                (got - gain).abs() < 0.1,
                "Band {band}: {got} dB statt {gain}"
            );
            // eine Oktave daneben deutlich weniger Wirkung
            let off = sine_gain_db(&mut eq, BAND_FREQS[band] * 2.0, fs);
            assert!(
                off.abs() < gain.abs() * 0.35,
                "Band {band} zu breit: {off} dB"
            );
        }
    }

    #[test]
    fn all_bands_equal_gives_nearly_flat_response() {
        let fs = 44_100.0;
        let s = EqSettings {
            enabled: true,
            preamp_db: 0.0,
            gains_db: [6.0; BANDS],
        };
        let d = EqDesign::new(&s, fs);
        for f in BAND_FREQS.iter().take(BANDS - 1) {
            let r = d.response_db(*f, fs);
            assert!((r - 6.0).abs() < 0.05, "{f} Hz (Bandmitte): {r} dB");
        }
        // auch zwischen den Bändern nahezu eben (Raster 1 %)
        let mut f = 40.0f32;
        while f < 12_000.0 {
            let r = d.response_db(f, fs);
            assert!((r - 6.0).abs() < 0.5, "{f} Hz: {r} dB");
            f *= 1.01;
        }
    }

    #[test]
    fn zigzag_settings_are_accurate_and_extreme_ones_stable() {
        let zigzag = |amp: f32| EqSettings {
            enabled: true,
            preamp_db: 0.0,
            gains_db: std::array::from_fn(|b| if b % 2 == 0 { amp } else { -amp }),
        };
        for fs in [44_100.0, 48_000.0, 96_000.0] {
            // realistischer Zickzack: genau
            let s = zigzag(6.0);
            let d = EqDesign::new(&s, fs);
            for (b, f) in BAND_FREQS.iter().enumerate().take(BANDS - 1) {
                let r = d.response_db(*f, fs);
                assert!((r - s.gains_db[b]).abs() < 0.5, "fs {fs}, {f} Hz: {r} dB");
            }
            // extremer Zickzack (physikalisch nicht exakt erreichbar): stabil, Richtung stimmt
            let s = zigzag(GAIN_RANGE_DB);
            let d = EqDesign::new(&s, fs);
            for (b, f) in BAND_FREQS.iter().enumerate().skip(1).take(BANDS - 2) {
                let r = d.response_db(*f, fs);
                assert!(
                    r.signum() == s.gains_db[b].signum(),
                    "fs {fs}, {f} Hz: {r} dB"
                );
            }
            let mut eq = Equalizer::new(1);
            eq.set_design(&d);
            let mut buf: Vec<f32> = (0..48_000)
                .map(|i| if i == 0 { 1.0 } else { 0.0 })
                .collect();
            eq.process(&mut buf);
            assert!(buf.iter().all(|v| v.is_finite()));
            assert!(
                buf[47_000..].iter().all(|v| v.abs() < 1e-6),
                "Impulsantwort klingt nicht ab"
            );
        }
    }

    #[test]
    fn top_band_works_below_nyquist() {
        let fs = 44_100.0;
        let mut s = EqSettings {
            enabled: true,
            ..Default::default()
        };
        s.gains_db[BANDS - 1] = 6.0;
        let d = EqDesign::new(&s, fs);
        let r = d.response_db(21_000.0, fs);
        assert!(r > 4.0, "22-kHz-Band bei 44,1 kHz: {r} dB");
        assert!(d.response_db(1000.0, fs).abs() < 0.1);
    }

    #[test]
    fn preamp_scales() {
        let mut eq = Equalizer::new(1);
        eq.set_design(&EqDesign::new(
            &EqSettings {
                enabled: true,
                preamp_db: -6.0,
                gains_db: [0.0; BANDS],
            },
            44_100.0,
        ));
        let mut buf = vec![1.0f32; 4];
        eq.process(&mut buf);
        assert!((buf[0] - 0.501_187).abs() < 1e-5);
    }
}
