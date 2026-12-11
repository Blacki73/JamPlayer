//! Wiedergabe-Einstellungen, die an Titelgrenzen wirken (ReplayGain, Übergänge, Stille).
//! Standardwerte sind eigene Festlegungen; die des Originals sind **[UNBESTÄTIGT]**.

/// ReplayGain-Lautheitswerte eines Titels (aus Tags).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ReplayGain {
    pub track_gain_db: Option<f32>,
    pub track_peak: Option<f32>,
    pub album_gain_db: Option<f32>,
    pub album_peak: Option<f32>,
}

impl ReplayGain {
    /// Liest einen Tag-Wert wie „-6.48 dB“ oder „0.988525“.
    pub fn parse_value(s: &str) -> Option<f32> {
        let token = s.split_whitespace().next()?;
        let v: f32 = token.trim_end_matches("dB").parse().ok()?;
        v.is_finite().then_some(v)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum ReplayGainMode {
    #[default]
    Off,
    /// Titelwert (ersatzweise Albumwert).
    Track,
    /// Albumwert (ersatzweise Titelwert).
    Album,
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ReplayGainSettings {
    pub mode: ReplayGainMode,
    /// Zusätzliche Verstärkung für Titel mit ReplayGain-Tags (dB).
    pub preamp_db: f32,
    /// Verstärkung für Titel ohne ReplayGain-Tags (dB).
    pub fallback_db: f32,
    /// Verstärkung so begrenzen, dass der Spitzenwert (Tag) nicht über 1,0 steigt.
    pub prevent_clipping: bool,
}

impl Default for ReplayGainSettings {
    fn default() -> Self {
        Self {
            mode: ReplayGainMode::Off,
            preamp_db: 0.0,
            fallback_db: 0.0,
            prevent_clipping: true,
        }
    }
}

impl ReplayGainSettings {
    /// Linearer Verstärkungsfaktor für einen Titel.
    pub fn gain(&self, rg: &ReplayGain) -> f32 {
        let (gain, peak) = match self.mode {
            ReplayGainMode::Off => return 1.0,
            ReplayGainMode::Track => (
                rg.track_gain_db.or(rg.album_gain_db),
                rg.track_peak.or(rg.album_peak),
            ),
            ReplayGainMode::Album => (
                rg.album_gain_db.or(rg.track_gain_db),
                rg.album_peak.or(rg.track_peak),
            ),
        };
        let db = match gain {
            Some(g) => g + self.preamp_db,
            None => self.fallback_db,
        };
        let mut g = 10f32.powf(db / 20.0);
        if let (true, Some(p), Some(_)) = (self.prevent_clipping, peak, gain) {
            if p > 0.0 {
                g = g.min(1.0 / p);
            }
        }
        g
    }
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SilenceSettings {
    pub enabled: bool,
    /// Schwelle in dBFS, darunter gilt ein Frame als still.
    pub threshold_db: f32,
}

impl Default for SilenceSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            threshold_db: -60.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct PlaybackSettings {
    pub replay_gain: ReplayGainSettings,
    /// Stille am Anfang und Ende jedes Titels entfernen.
    pub silence: SilenceSettings,
    /// Überblendung zwischen automatisch aufeinanderfolgenden Titeln (ms, 0 = lückenlos).
    pub crossfade_ms: u32,
    /// Pause zwischen Titeln (ms); nur ohne Überblendung.
    pub gap_ms: u32,
    /// Aus-/Einblenden bei Pause und Fortsetzen (ms).
    pub pause_fade_ms: u32,
    /// Kurzes Aus-/Einblenden bei Springen, Stopp und manuellem Titelwechsel gegen Knackser (ms).
    pub declick_ms: u32,
    /// Tempo ohne Tonhöhenänderung (1.0 = normal, 0.5–2.0).
    pub tempo: f32,
    /// Tonhöhe in Halbtönen ohne Tempoänderung (−12 – +12).
    pub pitch_semitones: f32,
    /// Geschwindigkeit, Tempo und Tonhöhe gemeinsam (1.0 = normal, 0.5–2.0).
    pub speed: f32,
    /// Kanalzuordnung (Heruntermischen, Mono, Seiten tauschen).
    pub channels: crate::ChannelSettings,
}

impl Default for PlaybackSettings {
    fn default() -> Self {
        Self {
            replay_gain: ReplayGainSettings::default(),
            silence: SilenceSettings::default(),
            crossfade_ms: 0,
            gap_ms: 0,
            pause_fade_ms: 15,
            declick_ms: 5,
            tempo: 1.0,
            pitch_semitones: 0.0,
            speed: 1.0,
            channels: crate::ChannelSettings {
                mode: crate::ChannelMode::Auto,
                swap_left_right: false,
                mix_lfe: false,
            },
        }
    }
}

impl PlaybackSettings {
    /// Ohne jede Signalveränderung (für Tests und Bit-Vergleiche).
    pub const EXACT: PlaybackSettings = PlaybackSettings {
        replay_gain: ReplayGainSettings {
            mode: ReplayGainMode::Off,
            preamp_db: 0.0,
            fallback_db: 0.0,
            prevent_clipping: true,
        },
        silence: SilenceSettings {
            enabled: false,
            threshold_db: -60.0,
        },
        crossfade_ms: 0,
        gap_ms: 0,
        pause_fade_ms: 0,
        declick_ms: 0,
        tempo: 1.0,
        pitch_semitones: 0.0,
        speed: 1.0,
        channels: crate::ChannelSettings {
            mode: crate::ChannelMode::Auto,
            swap_left_right: false,
            mix_lfe: false,
        },
    };

    fn stretch_key(&self) -> (f32, f32, f32) {
        (self.tempo, self.pitch_semitones, self.speed)
    }

    /// Unterscheiden sich Tempo, Tonhöhe oder Geschwindigkeit?
    pub fn stretch_differs(&self, other: &PlaybackSettings) -> bool {
        self.stretch_key() != other.stretch_key()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_tag_values() {
        assert_eq!(ReplayGain::parse_value("-6.48 dB"), Some(-6.48));
        assert_eq!(ReplayGain::parse_value("+2.10dB"), Some(2.1));
        assert_eq!(ReplayGain::parse_value(" 0.988525 "), Some(0.988_525));
        assert_eq!(ReplayGain::parse_value("abc"), None);
    }

    #[test]
    fn gain_selection_and_clipping() {
        let rg = ReplayGain {
            track_gain_db: Some(-6.0),
            track_peak: Some(0.5),
            album_gain_db: Some(6.0),
            album_peak: Some(0.9),
        };
        let mut s = ReplayGainSettings::default();
        assert_eq!(s.gain(&rg), 1.0);
        s.mode = ReplayGainMode::Track;
        assert!((s.gain(&rg) - 0.501_187).abs() < 1e-5);
        s.mode = ReplayGainMode::Album;
        // +6 dB wäre ×1,995, Spitze 0,9 erlaubt höchstens ×1,111
        assert!((s.gain(&rg) - 1.0 / 0.9).abs() < 1e-5);
        s.prevent_clipping = false;
        assert!((s.gain(&rg) - 1.995_262).abs() < 1e-4);
        s.fallback_db = -3.0;
        assert!((s.gain(&ReplayGain::default()) - 0.707_946).abs() < 1e-5);
    }
}
