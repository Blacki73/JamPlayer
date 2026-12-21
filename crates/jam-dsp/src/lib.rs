//! Klangbearbeitung von JamPlayer: Equalizer, Effekte, Lautstärke-Kennlinien, Begrenzer.
//! Alle Algorithmen sind eigene Umsetzungen öffentlich dokumentierter Verfahren.
#![forbid(unsafe_code)]

pub mod biquad;
pub mod chain;
pub mod effects;
pub mod eq;
pub mod limiter;
pub mod settings;
pub mod stretch;
pub mod volume;

pub use chain::{DspChain, DspDesign};
pub use eq::{EqDesign, EqSettings, BANDS, BAND_FREQS, GAIN_RANGE_DB};
pub use settings::{balance_gains, builtin_presets, window_presets, DspSettings, EqPreset};
pub use volume::VolumeCurve;
