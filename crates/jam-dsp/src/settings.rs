//! Gesamteinstellungen der Klangbearbeitung und mitgelieferte EQ-Voreinstellungen.

use crate::effects::{
    BassSettings, EchoSettings, EnhancerSettings, ModSettings, ReverbSettings, VoiceRemoverSettings,
};
use crate::eq::{EqSettings, BANDS};
use crate::volume::VolumeCurve;

/// Alle Einstellungen der Echtzeit-Kette (reine Daten, kopierbar).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct DspSettings {
    pub eq: EqSettings,
    pub bass: BassSettings,
    pub enhancer: EnhancerSettings,
    pub voice_remover: VoiceRemoverSettings,
    pub chorus: ModSettings,
    pub flanger: ModSettings,
    pub echo: EchoSettings,
    pub reverb: ReverbSettings,
    pub volume_curve: VolumeCurve,
    /// Begrenzer gegen Übersteuerung.
    pub limiter: bool,
    /// Balance −1 (nur links) … 0 (Mitte) … +1 (nur rechts) (`prvBalance`, U5).
    pub balance: f32,
}

/// Verstärkung (links, rechts) für die Balance `b` (−1 … +1): die Gegenseite wird linear
/// abgesenkt, die eigene bleibt voll (Festlegung U5).
pub fn balance_gains(b: f32) -> (f32, f32) {
    let b = if b.is_finite() {
        b.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    (1.0 - b.max(0.0), 1.0 + b.min(0.0))
}

impl Default for DspSettings {
    fn default() -> Self {
        Self {
            eq: EqSettings::default(),
            bass: BassSettings::default(),
            enhancer: EnhancerSettings::default(),
            voice_remover: VoiceRemoverSettings::default(),
            chorus: ModSettings::CHORUS,
            flanger: ModSettings::FLANGER,
            echo: EchoSettings::default(),
            reverb: ReverbSettings::default(),
            volume_curve: VolumeCurve::default(),
            limiter: true,
            balance: 0.0,
        }
    }
}

/// Eine benannte EQ-Voreinstellung.
#[derive(Debug, Clone, PartialEq)]
pub struct EqPreset {
    pub name: &'static str,
    pub preamp_db: f32,
    pub gains_db: [f32; BANDS],
}

/// Eigene Voreinstellungen von JamPlayer. (Die Presets des Originals werden nicht übernommen;
/// ihr Import aus Preset-Dateien folgt, sobald das Dateiformat spezifiziert ist.)
pub fn builtin_presets() -> Vec<EqPreset> {
    let curve = |f: fn(f32) -> f32| -> [f32; BANDS] {
        std::array::from_fn(|b| (f(crate::eq::BAND_FREQS[b].log2()) * 10.0).round() / 10.0)
    };
    vec![
        EqPreset {
            name: "Neutral",
            preamp_db: 0.0,
            gains_db: [0.0; BANDS],
        },
        EqPreset {
            name: "Bass+",
            preamp_db: -4.0,
            gains_db: curve(|o| (6.0 - (o - 5.0) * 1.5).clamp(0.0, 6.0)),
        },
        EqPreset {
            name: "Höhen+",
            preamp_db: -3.0,
            gains_db: curve(|o| ((o - 11.0) * 2.0).clamp(0.0, 5.0)),
        },
        EqPreset {
            name: "Loudness",
            preamp_db: -4.0,
            gains_db: curve(|o| {
                if o < 7.0 {
                    (7.0 - o) * 1.5
                } else if o > 12.0 {
                    (o - 12.0) * 1.5
                } else {
                    0.0
                }
            }),
        },
        EqPreset {
            name: "Stimme",
            preamp_db: -2.0,
            gains_db: curve(|o| {
                let d = o - 10.5; // um ~1,4 kHz
                (3.5 - d * d * 1.2).max(-2.0)
            }),
        },
        EqPreset {
            name: "Kopfhörer",
            preamp_db: -2.0,
            gains_db: curve(|o| {
                if o < 6.5 {
                    2.0
                } else if o > 12.5 {
                    -1.0
                } else {
                    0.0
                }
            }),
        },
    ]
}

/// Voreinstellungen des Equalizer-Fensters (U5, Werte eigene Festlegung von JamPlayer) für
/// die 20 Bänder 31 Hz … 22 kHz.
pub fn window_presets() -> Vec<EqPreset> {
    #[rustfmt::skip]
    let list: [(&'static str, f32, [f32; BANDS]); 8] = [
        ("Flat", 0.0, [0.0; BANDS]),
        ("Rock", -3.0, [5.0, 4.5, 4.0, 3.0, 2.0, 0.5, -1.0, -2.0, -2.5, -1.5, 0.0, 1.0, 2.5, 3.5, 4.0, 4.5, 4.5, 4.0, 3.5, 3.0]),
        ("Pop", -2.0, [-1.5, -1.0, 0.0, 1.0, 2.0, 3.0, 3.5, 3.5, 3.0, 2.0, 1.0, 0.0, -0.5, -1.0, -1.0, -0.5, 0.0, 0.5, 1.0, 1.0]),
        ("Jazz", -2.0, [3.0, 3.0, 2.5, 2.0, 1.5, 1.0, 0.0, -1.0, -1.5, -1.0, 0.0, 1.0, 1.5, 2.0, 2.5, 3.0, 3.0, 2.5, 2.0, 2.0]),
        ("Klassik", -2.0, [3.5, 3.0, 2.5, 2.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -0.5, -1.0, -1.5, -1.0, 0.0, 1.5, 2.5, 3.0]),
        ("Bass", -5.0, [7.0, 7.0, 6.5, 6.0, 5.0, 3.5, 2.0, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
        ("Höhen", -5.0, [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.5, 1.5, 3.0, 4.5, 5.5, 6.5, 7.0, 7.0, 7.0]),
        ("Stimme", -3.0, [-4.0, -4.0, -3.5, -3.0, -2.0, -1.0, 0.0, 1.5, 3.0, 4.0, 4.5, 4.5, 4.0, 3.0, 2.0, 1.0, 0.0, -1.0, -2.0, -3.0]),
    ];
    list.into_iter()
        .map(|(name, preamp_db, gains_db)| EqPreset {
            name,
            preamp_db,
            gains_db,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_presets_in_range() {
        let p = window_presets();
        let names: Vec<_> = p.iter().map(|p| p.name).collect();
        assert_eq!(
            names,
            ["Flat", "Rock", "Pop", "Jazz", "Klassik", "Bass", "Höhen", "Stimme"]
        );
        assert_eq!(p[0].gains_db, [0.0; BANDS]);
        for p in &p {
            assert!(p
                .gains_db
                .iter()
                .all(|g| g.abs() <= crate::eq::GAIN_RANGE_DB));
            assert!(p.preamp_db.abs() <= crate::eq::GAIN_RANGE_DB);
        }
    }

    #[test]
    fn presets_in_range() {
        for p in builtin_presets() {
            assert!(p
                .gains_db
                .iter()
                .all(|g| g.abs() <= crate::eq::GAIN_RANGE_DB));
        }
        assert_eq!(builtin_presets()[0].gains_db, [0.0; BANDS]);
    }
}
