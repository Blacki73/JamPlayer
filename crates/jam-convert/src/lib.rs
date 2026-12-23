//! Konverter (X4, JamPlayer-Festlegung), Grundstufe.
//!
//! - [`format`]: Zielformate und ihre Verfügbarkeit. Eingebaut (Vorgabe, F5): WAV ([`wav`]),
//!   AIFF ([`aiff`]), FLAC ([`flac`]) und WavPack ([`wavpack`]); extern über die Programme
//!   `flac`, `wavpack`, `mac`, `oggenc`, `lame`, `opusenc`, je Format wählbar.
//! - [`pcm`]: `f32` → Ganzzahlen, wahlweise mit TPDF-Dither.
//! - [`template`]: Zielname aus einer Vorlage wie `%Artist%/%Album%/%TrackNumber% - %Title%`,
//!   ungültige Zeichen ersetzt, freie Namen mit „ (2)“ usw.
//! - [`job`]: eine Datei umwandeln: über `jam-audio` zu PCM dekodieren, wahlweise die
//!   Abtastrate wandeln, über eine Pipe an den Encoder geben, Tags und Titelbild übernehmen.
//! - [`batch`]: viele Dateien mit N gleichzeitigen Aufträgen, Fortschritt, Abbrechen,
//!   Fehlerliste.
#![forbid(unsafe_code)]

pub mod aiff;
pub mod batch;
pub mod flac;
pub mod format;
pub mod job;
pub mod pcm;
pub mod template;
pub mod wav;
pub mod wavpack;

pub use batch::{Batch, FileState, FileStatus};
pub use format::{Encoders, Engine, Format, Mp3Mode};
pub use job::Options;
