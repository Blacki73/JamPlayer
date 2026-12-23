//! Tag-Lesen/-Schreiben (ID3v1/v2, APE, Vorbis, MP4) und Cover
//!
//! Status: RIFF-INFO-Tags in WAV lesen (Testversion T2). Übrige Formate liest vorerst
//! `jam-audio` über symphonia; Ausbau siehe docs/PLAN.md.
#![forbid(unsafe_code)]

pub mod apefile;
pub mod dsd;
pub mod elementary;
pub mod fileinfo;
pub mod lrc;
pub mod lyrics;
pub mod midi;
pub mod rating;
pub mod rawid3;
pub mod riff;
pub mod tracker;

pub use riff::{read_riff_info, BasicTags};

/// Name dieses Crates, für Diagnosezwecke.
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

#[cfg(test)]
mod tests {
    #[test]
    fn crate_name_is_set() {
        assert_eq!(super::CRATE_NAME, "jam-tags");
    }
}
