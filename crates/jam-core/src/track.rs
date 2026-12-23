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
    /// Album-Interpret.
    pub album_artist: Option<String>,
    pub genre: Option<String>,
    /// Datum bzw. Jahr wie im Tag (z. B. `2026` oder `2026-01-31`).
    pub date: Option<String>,
    pub track_number: Option<u32>,
    pub comment: Option<String>,
    pub replay_gain: ReplayGain,
    /// Lautsprecherbelegung der Quelle (Reihenfolge der Kanäle).
    pub channel_layout: Vec<crate::Speaker>,
    /// Beginn des abgespielten Abschnitts in der Datei (0 = ganze Datei).
    pub start: Duration,
    /// Ende des Abschnitts (`None` = Dateiende).
    pub end: Option<Duration>,
    /// Kennung des Aufrufers aus [`TrackSource::tag`].
    pub tag: u64,
}

/// Was abgespielt werden soll: eine Datei oder ein Abschnitt daraus (z. B. CUE-Titel).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TrackSource {
    pub path: PathBuf,
    pub start: Duration,
    pub end: Option<Duration>,
    /// Frei wählbare Kennung (z. B. Playlist-Eintrag); kommt in [`TrackInfo::tag`] zurück.
    pub tag: u64,
}

impl TrackSource {
    pub fn file(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            start: Duration::ZERO,
            end: None,
            tag: 0,
        }
    }
}

impl From<PathBuf> for TrackSource {
    fn from(path: PathBuf) -> Self {
        Self::file(path)
    }
}

impl From<&std::path::Path> for TrackSource {
    fn from(path: &std::path::Path) -> Self {
        Self::file(path)
    }
}

impl TrackInfo {
    /// Quelle, aus der dieser Titel geöffnet wurde.
    pub fn source(&self) -> TrackSource {
        TrackSource {
            path: self.path.clone(),
            start: self.start,
            end: self.end,
            tag: self.tag,
        }
    }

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

/// Dateiendungen, die beim Durchsuchen von Ordnern als Audio gelten (Phase 1/9; seit W1 hier,
/// gemeinsam für Playlists und Bibliothek). F2: WavPack, TTA, Monkey's Audio; F3: Musepack,
/// AC-3/E-AC-3, DTS; F4: Opus (Entscheidung 386), DSD, Tracker-Module, MIDI.
pub const AUDIO_EXTENSIONS: &[&str] = &[
    "mp1", "mp2", "mp3", "flac", "ogg", "oga", "wav", "wave", "aif", "aiff", "aifc", "caf", "m4a",
    "m4b", "mp4", "mka", "mkv", "webm", "wv", "tta", "ape", "mpc", "ac3", "eac3", "ec3", "dts",
    "opus", "dsf", "dff", "mod", "s3m", "xm", "it", "mid", "midi", "kar", "rmi",
];

/// Hat `path` eine Audio-Endung ([`AUDIO_EXTENSIONS`], Groß-/Kleinschreibung egal)?
pub fn is_audio(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| AUDIO_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}
