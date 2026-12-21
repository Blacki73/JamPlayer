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
// `TrackStarted` trägt die Titelinformationen (seit T2 mit mehr Tag-Feldern); Ereignisse sind
// selten (je Titel bzw. alle 100 ms), die Größe ist unkritisch.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq)]
pub enum PlayerEvent {
    /// Der Decoder hat den Titel geöffnet und liest ihn (bis zu einer Pufferlänge, bevor er
    /// hörbar wird). Ab hier ist er für den Übergang fest eingeplant.
    TrackOpened {
        track: TrackId,
        tag: u64,
    },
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
        /// [`crate::TrackSource::tag`] der fehlerhaften Quelle (0, wenn unbekannt).
        tag: u64,
        message: String,
    },
    /// Alle Titel der Warteschlange wurden vollständig ausgegeben.
    QueueFinished,
}
