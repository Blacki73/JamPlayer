//! Konverter (X4, JamPlayer-Festlegung), Grundstufe.
//!
//! - [`format`]: Zielformate (WAV mit eigenem Schreiber; FLAC, Ogg Vorbis, MP3, Opus über die
//!   Programme `flac`, `oggenc`, `lame`, `opusenc`) und ihre Verfügbarkeit.
//! - [`template`]: Zielname aus einer Vorlage wie `%Artist%/%Album%/%TrackNumber% - %Title%`,
//!   ungültige Zeichen ersetzt, freie Namen mit „ (2)“ usw.
//! - [`job`]: eine Datei umwandeln: über `jam-audio` zu PCM dekodieren, wahlweise die
//!   Abtastrate wandeln, über eine Pipe an den Encoder geben, Tags und Titelbild übernehmen.
//! - [`batch`]: viele Dateien mit N gleichzeitigen Aufträgen, Fortschritt, Abbrechen,
//!   Fehlerliste.
#![forbid(unsafe_code)]

pub mod batch;
pub mod format;
pub mod job;
pub mod template;
pub mod wav;

pub use batch::{Batch, FileState, FileStatus};
pub use format::{Encoders, Format, Mp3Mode};
pub use job::Options;
