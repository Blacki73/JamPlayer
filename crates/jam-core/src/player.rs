//! Zustand und Ereignisse des Players.

use std::path::PathBuf;
use std::time::Duration;

use crate::{TrackId, TrackInfo};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerState {
    Stopped,
    Playing,
    Paused,
}

/// Ereignisse, die die Wiedergabe-Engine an die Oberfläche meldet.
#[derive(Debug, Clone, PartialEq)]
pub enum PlayerEvent {
    /// Der Titel ist ab jetzt hörbar (Zeitpunkt der Ausgabe, nicht der Dekodierung).
    TrackStarted(TrackInfo),
    /// Aktuelle Wiedergabeposition des hörbaren Titels.
    Position {
        track: TrackId,
        position: Duration,
        duration: Option<Duration>,
    },
    StateChanged(PlayerState),
    /// Ein Titel konnte nicht geöffnet oder dekodiert werden; die Wiedergabe geht mit dem nächsten weiter.
    TrackError {
        path: PathBuf,
        message: String,
    },
    /// Alle Titel der Warteschlange wurden vollständig ausgegeben.
    QueueFinished,
}
