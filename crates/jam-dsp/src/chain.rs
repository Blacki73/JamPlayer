//! Echtzeit-Kette: läuft im Ausgabe-Callback, ohne Allokation, mit sofort wirksamen Reglern.
//!
//! Reihenfolge: EQ (mit Vorverstärkung) → Bass → Enhancer → Stimmentferner → Chorus →
//! Flanger → Echo → Hall → Lautstärke (Kennlinie, Loudness) → Begrenzer.

use crate::effects::{Bass, Echo, Enhancer, Modulation, Reverb, VoiceRemover};
use crate::eq::{EqDesign, Equalizer};
use crate::limiter::Limiter;
use crate::settings::DspSettings;
use crate::volume::{Loudness, VolumeCurve};

/// Einstellungen plus vorberechnete Filter für eine Abtastrate. Auf der Steuerseite mit
/// [`DspDesign::new`] erzeugen, in der Echtzeit-Kette mit [`DspChain::set_design`] übernehmen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DspDesign {
    pub settings: DspSettings,
    pub eq: EqDesign,
}

impl DspDesign {
    pub fn new(settings: &DspSettings, fs: f32) -> Self {
        Self {
            settings: *settings,
            eq: EqDesign::new(&settings.eq, fs),
        }
    }
}

pub struct DspChain {
    eq: Equalizer,
    bass: Bass,
    enhancer: Enhancer,
    voice: VoiceRemover,
    chorus: Modulation,
    flanger: Modulation,
    echo: Echo,
    reverb: Reverb,
    loudness: Loudness,
    limiter: Limiter,
    curve: VolumeCurve,
    limiter_on: bool,
    gain: f32,
    /// Balance: Zielwert und aktuelle Verstärkung (links, rechts), gleitend übernommen.
    balance: f32,
    bal_gain: (f32, f32),
    /// Vor dem ersten Block wird die Lautstärke direkt gesetzt (keine Rampe aus dem Nichts).
    primed: bool,
}

impl DspChain {
    pub fn new(fs: f32, channels: usize) -> Self {
        let d = DspSettings::default();
        let mut c = Self {
            eq: Equalizer::new(channels),
            bass: Bass::new(fs, channels),
            enhancer: Enhancer::new(fs, channels),
            voice: VoiceRemover::new(fs, channels),
            chorus: Modulation::new(fs, channels, d.chorus),
            flanger: Modulation::new(fs, channels, d.flanger),
            echo: Echo::new(fs, channels),
            reverb: Reverb::new(fs, channels),
            loudness: Loudness::new(fs, channels),
            limiter: Limiter::new(fs, channels),
            curve: d.volume_curve,
            limiter_on: d.limiter,
            gain: 1.0,
            balance: 0.0,
            bal_gain: (1.0, 1.0),
            primed: false,
        };
        c.set_design(&DspDesign::new(&d, fs));
        c
    }

    /// Übernimmt neue Einstellungen (echtzeittauglich).
    pub fn set_design(&mut self, d: &DspDesign) {
        let s = &d.settings;
        self.eq.set_design(&d.eq);
        self.bass.set(s.bass);
        self.enhancer.set(s.enhancer);
        self.voice.set(s.voice_remover);
        self.chorus.set(s.chorus);
        self.flanger.set(s.flanger);
        self.echo.set(s.echo);
        self.reverb.set(s.reverb);
        self.curve = s.volume_curve;
        self.limiter_on = s.limiter;
        self.balance = s.balance;
        if self.curve != VolumeCurve::Loudness {
            self.loudness.set_level(1.0);
        }
    }

    /// Löscht alle Filterzustände und Hallfahnen (z. B. nach Seek oder Titelwechsel per Klick).
    pub fn reset(&mut self) {
        self.eq.reset();
        self.bass.reset();
        self.enhancer.reset();
        self.voice.reset();
        self.chorus.reset();
        self.flanger.reset();
        self.echo.reset();
        self.reverb.reset();
        self.loudness.reset();
        self.limiter.reset();
    }

    /// Anzahl Blöcke, in denen der Begrenzer eingegriffen hat.
    pub fn limiter_activations(&self) -> u64 {
        self.limiter.activations
    }

    /// Bearbeitet `buf` (verschachtelt). `volume` ist die Reglerstellung 0.0–1.0; Änderungen
    /// werden über den Block gleitend übernommen (keine Knackser).
    pub fn process(&mut self, buf: &mut [f32], channels: usize, volume: f32) {
        self.process_effects(buf);
        self.process_volume(buf, channels, volume);
    }

    /// Erster Teil von [`DspChain::process`]: Klangbearbeitung ohne Lautstärke (Abgriff der
    /// Visualisierung liegt dazwischen, U4).
    pub fn process_effects(&mut self, buf: &mut [f32]) {
        self.eq.process(buf);
        self.bass.process(buf);
        self.enhancer.process(buf);
        self.voice.process(buf);
        self.chorus.process(buf);
        self.flanger.process(buf);
        self.echo.process(buf);
        self.reverb.process(buf);
    }

    /// Zweiter Teil von [`DspChain::process`]: Lautstärke, Loudness und Begrenzer.
    pub fn process_volume(&mut self, buf: &mut [f32], channels: usize, volume: f32) {
        let target = self.curve.gain(volume);
        if !self.primed {
            self.gain = target;
            self.primed = true;
        }
        if self.curve == VolumeCurve::Loudness {
            self.loudness.set_level(volume);
            self.loudness.process(buf);
        }
        if target != self.gain {
            let frames = (buf.len() / channels).max(1);
            let step = (target - self.gain) / frames as f32;
            for (i, frame) in buf.chunks_exact_mut(channels).enumerate() {
                let g = self.gain + step * (i + 1) as f32;
                frame.iter_mut().for_each(|s| *s *= g);
            }
            self.gain = target;
        } else if self.gain != 1.0 {
            buf.iter_mut().for_each(|s| *s *= self.gain);
        }
        self.apply_balance(buf, channels);
        if self.limiter_on {
            self.limiter.process(buf);
        }
    }
}

impl DspChain {
    /// Balance auf die ersten beiden Kanäle (vorne links/rechts); Mono bleibt unverändert.
    fn apply_balance(&mut self, buf: &mut [f32], channels: usize) {
        if channels < 2 {
            return;
        }
        let target = crate::settings::balance_gains(self.balance);
        if target == self.bal_gain && target == (1.0, 1.0) {
            return;
        }
        let frames = (buf.len() / channels).max(1);
        let (l0, r0) = self.bal_gain;
        let (dl, dr) = (
            (target.0 - l0) / frames as f32,
            (target.1 - r0) / frames as f32,
        );
        for (i, f) in buf.chunks_exact_mut(channels).enumerate() {
            let k = (i + 1) as f32;
            f[0] *= l0 + dl * k;
            f[1] *= r0 + dr * k;
        }
        self.bal_gain = target;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eq::EqSettings;

    #[test]
    fn balance_lowers_other_side() {
        assert_eq!(crate::settings::balance_gains(0.0), (1.0, 1.0));
        assert_eq!(crate::settings::balance_gains(-0.5), (1.0, 0.5));
        assert_eq!(crate::settings::balance_gains(1.0), (0.0, 1.0));
        let mut c = DspChain::new(44_100.0, 2);
        let s = DspSettings {
            balance: -0.5,
            limiter: false,
            ..DspSettings::default()
        };
        c.set_design(&DspDesign::new(&s, 44_100.0));
        let mut buf = vec![0.5f32; 2 * 64];
        c.process(&mut buf, 2, 1.0); // Rampe
        let mut buf = vec![0.5f32; 2 * 64];
        c.process(&mut buf, 2, 1.0);
        assert_eq!((buf[0], buf[1]), (0.5, 0.25));
    }

    #[test]
    fn default_chain_at_full_volume_is_bit_exact() {
        let mut c = DspChain::new(44_100.0, 2);
        let input: Vec<f32> = (0..4410).map(|i| (i as f32 * 0.01).sin() * 0.9).collect();
        let mut buf = input.clone();
        c.process(&mut buf, 2, 1.0);
        assert_eq!(buf, input);
    }

    #[test]
    fn volume_ramps_without_jump() {
        let mut c = DspChain::new(44_100.0, 1);
        c.set_design(&DspDesign::new(
            &DspSettings {
                volume_curve: VolumeCurve::Linear,
                ..Default::default()
            },
            44_100.0,
        ));
        c.process(&mut [0.0; 10], 1, 1.0); // erster Block setzt die Lautstärke direkt
        let mut buf = vec![0.5f32; 100];
        c.process(&mut buf, 1, 0.0);
        assert!(buf[0] > 0.49 && buf[99].abs() < 1e-6);
        assert!(
            buf.windows(2).all(|w| w[0] - w[1] < 0.0051),
            "gleichmäßige Rampe"
        );
    }

    #[test]
    fn everything_enabled_stays_finite_and_limited() {
        let fs = 48_000.0;
        let mut s = DspSettings {
            eq: EqSettings {
                enabled: true,
                preamp_db: 12.0,
                gains_db: [12.0; crate::eq::BANDS],
            },
            volume_curve: VolumeCurve::Loudness,
            ..Default::default()
        };
        s.bass.enabled = true;
        s.enhancer.enabled = true;
        s.voice_remover.enabled = true;
        s.chorus.enabled = true;
        s.flanger.enabled = true;
        s.echo.enabled = true;
        s.reverb.enabled = true;
        let mut c = DspChain::new(fs, 2);
        c.set_design(&DspDesign::new(&s, fs));
        // echtes Stereosignal (bei L = R würde der Stimmentferner alles auslöschen)
        let mut buf: Vec<f32> = (0..fs as usize * 2)
            .flat_map(|i| {
                let t = i as f32 * 0.03;
                [t.sin() * 0.8, (t * 1.7).cos() * 0.8]
            })
            .collect();
        for block in buf.chunks_mut(1024) {
            c.process(block, 2, 1.0);
        }
        assert!(buf
            .iter()
            .all(|v| v.is_finite() && v.abs() <= crate::limiter::THRESHOLD + 1e-6));
        assert!(c.limiter_activations() > 0);
    }
}
