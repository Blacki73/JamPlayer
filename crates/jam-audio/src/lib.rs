//! Audio-Kern von JamPlayer: Dekodierung, Formatanpassung, Ringpuffer und Ausgabe.
//!
//! Aufbau (siehe docs/PLAN.md, Phase 1):
//! ```text
//! Datei ─► FileDecoder ─► Converter ─► Ringpuffer ─► OutputPipe ─► Gerät (cpal/ALSA)
//!          (symphonia)    (Kanäle,      (rtrb,         (Lautstärke,     oder Offline-
//!                          Resampling)   lock-frei)     Pause, Seek)     Rendering
//! ```
//! Steuerung und Ereignisse laufen über [`Player`].
#![forbid(unsafe_code)]

pub mod convert;
pub mod decoder;
pub mod devices;
pub mod dop;
pub mod dsd;
pub mod error;
pub mod formats;
pub mod lossless;
pub mod lossy;
pub mod midi;
mod mpc7;
pub mod tracker;
pub mod transitions;
mod tta8;

pub use convert::Converter;
pub use decoder::FileDecoder;
pub use error::{AudioError, Result};
pub mod output;
pub mod pipe;
pub mod player;
pub mod stream;
pub mod vis;

pub use devices::{short_list, DeviceKind};
pub use output::{list_devices, take_alsa_messages, DeviceEntry, DeviceOutput};
pub use pipe::OutputPipe;
pub use player::{render_until_finished, Player};
pub use stream::{is_stream_url, OpenedStream, SeekSource, StreamOpener};
pub use vis::VisTap;
