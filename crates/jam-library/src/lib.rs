//! Musikbibliothek (W1, JamPlayer-Festlegung ohne Vorbild in der Spec, Rückfragen 219–221):
//! Musikordner einlesen (Tags, Dauer, Format, Größe, Änderungszeit, Cover-Verweis), Datenbank
//! mit Schemaversion, Überwachung der Ordner (inotify), Statistik (Wiedergaben, zuletzt
//! gespielt, hinzugefügt) und Bewertungen 0–5, Abfragen für Musikbibliothek (W2) und
//! intelligente Playlists (W5).
//!
//! - [`db::Library`] – Daten im Speicher, Laden/Speichern/Migration, Statistik.
//! - [`query`] – Gruppen, Suche, Filter, Sortierung.
//! - [`intern`] – geteilte Zeichenketten (X1).
//! - [`scan`] – Dateien finden und lesen.
//! - [`watch`] – Überwachung.
//! - [`stats::PlayTracker`] – Zählregel für Wiedergaben.
//! - [`service::LibraryService`] – alles zusammen mit Hintergrundthreads.
//! - [`sqlstore`] – Ablage in der gemeinsamen SQLite-Datenbank (H5d).
#![forbid(unsafe_code)]

pub mod db;
pub mod intern;
pub mod model;
pub mod query;
pub mod scan;
pub mod service;
pub mod smart;
pub mod sqlstore;
pub mod stats;
pub mod watch;

pub use db::{Library, LoadError, SCHEMA_VERSION};
pub use intern::Sym;
pub use model::{Cover, Scanned, Stats, Tags, Track, TrackId};
pub use query::{Filter, Group, GroupBy, Sort, SortKey};
pub use service::{LibraryService, Progress};
pub use smart::{Field, Limit, Op, Order, Preset, Rule, SmartPlaylist, SmartStore};
pub use stats::{Observation, PlayTracker};

/// Name dieses Crates, für Diagnosezwecke.
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

#[cfg(test)]
mod tests {
    #[test]
    fn crate_name_is_set() {
        assert_eq!(super::CRATE_NAME, "jam-library");
    }
}
