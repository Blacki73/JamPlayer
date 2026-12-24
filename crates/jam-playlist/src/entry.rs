//! Einträge einer Playlist.

use std::path::{Path, PathBuf};
use std::time::Duration;

/// Eindeutige Kennung eines Eintrags innerhalb seiner Playlist (0 = noch nicht eingefügt).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct EntryId(pub u64);

/// Wo die Audiodaten liegen.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Location {
    File(PathBuf),
    /// Netzadresse (Internetradio, Streams) – Wiedergabe ab Phase 11.
    Url(String),
}

impl Location {
    pub fn as_path(&self) -> Option<&Path> {
        match self {
            Location::File(p) => Some(p),
            Location::Url(_) => None,
        }
    }

    /// Dateiname bzw. URL für die Anzeige.
    pub fn display_name(&self) -> String {
        match self {
            Location::File(p) => p
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| p.to_string_lossy().into_owned()),
            Location::Url(u) => u.clone(),
        }
    }
}

/// Abschnitt einer Datei (z. B. ein Titel aus einem CUE-Sheet).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Range {
    pub start: Duration,
    /// `None` = bis zum Dateiende.
    pub end: Option<Duration>,
}

/// Ein Playlist-Eintrag mit zwischengespeicherten Metadaten.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Entry {
    pub id: EntryId,
    pub location: Option<Location>,
    pub range: Option<Range>,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub genre: Option<String>,
    pub date: Option<String>,
    pub track_number: Option<u32>,
    /// Album-Interpret, CD-Nummer, Komponist, Verlag (Vorgabe-Metadaten aus `.aimppl4`, X6)
    pub album_artist: Option<String>,
    pub disc_number: Option<u32>,
    pub composer: Option<String>,
    pub publisher: Option<String>,
    pub duration: Option<Duration>,
    /// CUE-Sheet, aus dem der Eintrag stammt (für den Export in Formate ohne Abschnitte).
    pub cue_sheet: Option<PathBuf>,
    /// Texter und Stimmung (Vorgabe-Metadaten aus `.aimppl4` Felder 21/22, H5c)
    pub lyricist: Option<String>,
    pub mood: Option<String>,
    /// Deaktiviert: beim Weiterschalten überspringen (`.aimppl4` Feld 18 = 0, XSPF `state` 10;
    /// H5c). Ausdrücklich gewählt (Doppelklick) spielt er trotzdem.
    pub disabled: bool,
}

impl Entry {
    pub fn file(path: impl Into<PathBuf>) -> Self {
        Self {
            location: Some(Location::File(path.into())),
            ..Default::default()
        }
    }

    pub fn url(url: impl Into<String>) -> Self {
        Self {
            location: Some(Location::Url(url.into())),
            ..Default::default()
        }
    }

    /// „Interpret – Titel“, sonst Titel, sonst Dateiname.
    pub fn display_name(&self) -> String {
        match (&self.artist, &self.title) {
            (Some(a), Some(t)) => format!("{a} – {t}"),
            (None, Some(t)) => t.clone(),
            _ => self
                .location
                .as_ref()
                .map(Location::display_name)
                .unwrap_or_default(),
        }
    }

    /// Gleiche Quelle (Ort und Abschnitt)?
    pub fn same_source(&self, other: &Entry) -> bool {
        self.location == other.location && self.range == other.range
    }
}
