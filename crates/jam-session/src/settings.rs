//! Einstellungen der Oberfläche (V5, JamPlayer-Festlegung, Rückfrage 213): eigene Datei
//! `settings.json` **neben der Sitzungsdatei**, also im Standardfall
//! `$XDG_CONFIG_HOME/jamplayer/settings.json` (sonst `~/.config/jamplayer/settings.json`).
//!
//! Hier stehen Vorlieben, die nicht zum Wiedergabestand gehören: Sprache, Ausgabegerät,
//! Lautstärkeschritt, „Immer im Vordergrund“ und geänderte Tastenkürzel. Was schon in der
//! Sitzung steht (Skin, ReplayGain und Übergänge, Schnellinfo, Schließen in den Infobereich),
//! bleibt dort. Fehlende Felder bekommen ihre Vorgabe, unbekannte werden überlesen.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::state::Error;

/// Aktuelle Version der Einstellungsdatei.
pub const SETTINGS_VERSION: u32 = 1;
/// Name der Datei neben der Sitzungsdatei.
pub const SETTINGS_FILE: &str = "settings.json";
/// Vorgabe des Lautstärkeschritts in Prozent (`[Player] VolumeInc=2`).
pub const DEFAULT_VOLUME_STEP: u32 = 2;
/// Erlaubte Lautstärkeschritte in Prozent.
pub const VOLUME_STEPS: [u32; 5] = [1, 2, 5, 10, 20];

/// Gespeicherte Einstellungen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub version: u32,
    /// Sprache der Oberfläche (`de`, `en`); fehlt = aus `LANG`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// Ausgabegerät (Kennung aus `jam_audio::list_devices`); fehlt = Standardgerät. Wirkt
    /// beim nächsten Start; `--device` hat Vorrang.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output_device: Option<String>,
    /// Lautstärkeschritt in Prozent (Tasten +/−, Mausrad am Symbol, Skin-Aktionen).
    pub volume_step: u32,
    /// Hauptfenster immer im Vordergrund.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub always_on_top: bool,
    /// Geänderte lokale Tastenkürzel: Aktion → Taste (z. B. `"settings": "Ctrl+P"`, leer =
    /// keine Taste); nicht genannte Aktionen haben ihre Vorgabe.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub shortcuts: BTreeMap<String, String>,
    /// Musikordner der Bibliothek (W1); als Text, Ordner ohne UTF-8-Namen nimmt der Dialog
    /// nicht an.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub library_folders: Vec<String>,
    /// Bewertungen auch in die Tags der Dateien schreiben (W1, Vorgabe aus).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub library_write_ratings: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION,
            language: None,
            output_device: None,
            volume_step: DEFAULT_VOLUME_STEP,
            always_on_top: false,
            shortcuts: BTreeMap::new(),
            library_folders: Vec::new(),
            library_write_ratings: false,
        }
    }
}

impl Settings {
    /// Als JSON (eingerückt).
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    /// Aus JSON; ein ungültiger Lautstärkeschritt fällt auf die Vorgabe zurück.
    pub fn from_json(text: &str) -> Result<Self, Error> {
        let mut s: Settings =
            serde_json::from_str(text).map_err(|e| Error::Format(e.to_string()))?;
        if !(1..=50).contains(&s.volume_step) {
            s.volume_step = DEFAULT_VOLUME_STEP;
        }
        Ok(s)
    }

    /// Schreibt die Datei (Ordner anlegen, erst in eine Zwischendatei).
    pub fn save(&self, path: &Path) -> Result<(), Error> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(Error::Io)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, self.to_json()).map_err(Error::Io)?;
        std::fs::rename(&tmp, path).map_err(Error::Io)
    }

    /// Liest die Datei; ohne Datei die Vorgaben.
    pub fn load(path: &Path) -> Result<Self, Error> {
        match std::fs::read_to_string(path) {
            Ok(text) => Self::from_json(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(Error::Io(e)),
        }
    }
}

/// Ort der Einstellungen zur Sitzungsdatei `session` (gleicher Ordner).
pub fn path_for(session: &Path) -> PathBuf {
    session
        .parent()
        .map_or_else(|| PathBuf::from(SETTINGS_FILE), |d| d.join(SETTINGS_FILE))
}

/// Standardort: neben der Standard-Sitzungsdatei.
pub fn default_path() -> Option<PathBuf> {
    crate::state::default_path().map(|p| path_for(&p))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_round_trip() {
        let d = Settings::default();
        assert_eq!(d.volume_step, 2);
        // Vorgaben bleiben knapp
        let json = d.to_json();
        assert!(!json.contains("language") && !json.contains("shortcuts"));
        assert!(!json.contains("library"));
        let mut s = d.clone();
        s.language = Some("en".into());
        s.output_device = Some("hw:1".into());
        s.volume_step = 5;
        s.always_on_top = true;
        s.shortcuts.insert("settings".into(), "Ctrl+Comma".into());
        s.library_folders = vec!["/home/u/Musik".into()];
        s.library_write_ratings = true;
        assert_eq!(Settings::from_json(&s.to_json()).unwrap(), s);
    }

    #[test]
    fn tolerant_reading() {
        let s = Settings::from_json(r#"{"volume_step": 0, "future": 1}"#).unwrap();
        assert_eq!(s.volume_step, DEFAULT_VOLUME_STEP);
        assert_eq!(Settings::from_json("{}").unwrap(), Settings::default());
        assert!(Settings::from_json("[").is_err());
    }

    #[test]
    fn file_next_to_session() {
        assert_eq!(
            path_for(Path::new("/x/jamplayer/session.json")),
            PathBuf::from("/x/jamplayer/settings.json")
        );
        let dir = std::env::temp_dir().join(format!("jam-settings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let p = dir.join("a/settings.json");
        assert_eq!(Settings::load(&p).unwrap(), Settings::default());
        let s = Settings {
            language: Some("de".into()),
            ..Settings::default()
        };
        s.save(&p).unwrap();
        assert_eq!(Settings::load(&p).unwrap(), s);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
