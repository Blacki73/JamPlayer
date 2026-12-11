//! Titelinformationen.

use std::path::PathBuf;
use std::time::Duration;

use crate::{AudioSpec, ReplayGain};

/// Eindeutige Kennung eines Titels innerhalb einer Player-Sitzung.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TrackId(pub u64);

/// Beim Öffnen ermittelte Informationen über einen Titel.
#[derive(Debug, Clone, PartialEq)]
pub struct TrackInfo {
    pub id: TrackId,
    pub path: PathBuf,
    /// Format der Quelle (vor Resampling/Kanalanpassung).
    pub source_spec: AudioSpec,
    pub bits_per_sample: Option<u32>,
    pub duration: Option<Duration>,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub replay_gain: ReplayGain,
    /// Lautsprecherbelegung der Quelle (Reihenfolge der Kanäle).
    pub channel_layout: Vec<crate::Speaker>,
}

impl TrackInfo {
    /// Anzeigename: „Interpret – Titel“, sonst der Dateiname.
    pub fn display_name(&self) -> String {
        match (&self.artist, &self.title) {
            (Some(a), Some(t)) => format!("{a} – {t}"),
            (None, Some(t)) => t.clone(),
            _ => self
                .path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| self.path.display().to_string()),
        }
    }
}
