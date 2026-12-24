//! Liedtext eines Titels aus allen Quellen (X5, synchroner Liedtext, JamPlayer-Festlegung,
//! Antwort 230).
//!
//! Reihenfolge (die erste vorhandene Quelle gilt):
//! 1. ID3v2-Rahmen `SYLT` (MP3, WAV, AIFF) mit Zeitformat Millisekunden oder MPEG-Frames
//!    (Frames → ms über die Abtastrate und die Samples je Frame des ersten MPEG-Rahmens;
//!    ohne MPEG-Daten entfällt ein Frame-`SYLT`);
//! 2. Liedtext-Tag (USLT/`LYRICS`) mit LRC-Zeitmarken;
//! 3. Datei `<Name>.lrc` neben der Audiodatei (gleicher Name, Endung `.lrc` oder `.LRC`;
//!    UTF-8 mit oder ohne BOM, sonst Latin-1);
//! 4. Liedtext-Tag ohne Zeitmarken.
//!
//! Mehrere `SYLT`-Rahmen: der erste mit Inhaltsart „Liedtext“, sonst der erste überhaupt.

use std::fs::File;
use std::path::{Path, PathBuf};

use lofty::config::{ParseOptions, ParsingMode};
use lofty::file::{AudioFile, FileType};
use lofty::id3::v2::{
    Frame, FrameFlags, Id3v2Tag, SyncTextContentType, SynchronizedTextFrame, TimestampFormat,
};
use lofty::iff::aiff::AiffFile;
use lofty::iff::wav::WavFile;
use lofty::mpeg::{Layer, MpegFile, MpegVersion};

use crate::lrc::{self, Synced};

/// Herkunft des Liedtexts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Source {
    /// ID3-`SYLT`
    Sylt,
    /// Liedtext-Tag mit Zeitmarken
    TagTimed,
    /// `.lrc`-Datei neben der Audiodatei
    LrcFile,
    /// Liedtext-Tag ohne Zeitmarken
    Tag,
    /// kein Liedtext
    #[default]
    None,
}

/// Liedtext eines Titels mit Herkunft.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lyrics {
    pub synced: Synced,
    pub source: Source,
}

/// Liedtext von `path`; `tag` ist der Liedtext-Tag (z. B. aus [`crate::fileinfo::read`]).
pub fn load(path: &Path, tag: &str) -> Lyrics {
    if let Some(s) = sylt(path).filter(|s| !s.text.trim().is_empty()) {
        return Lyrics {
            synced: s,
            source: Source::Sylt,
        };
    }
    let from_tag = lrc::parse(tag);
    if from_tag.is_timed() {
        return Lyrics {
            synced: from_tag,
            source: Source::TagTimed,
        };
    }
    if let Some(s) = sidecar_text(path)
        .map(|t| lrc::parse(&t))
        .filter(|s| !s.text.trim().is_empty())
    {
        return Lyrics {
            synced: s,
            source: Source::LrcFile,
        };
    }
    if from_tag.text.trim().is_empty() {
        return Lyrics::default();
    }
    Lyrics {
        synced: from_tag,
        source: Source::Tag,
    }
}

/// Mögliche `.lrc`-Dateien zu `path` (gleicher Name, Endung `.lrc` bzw. `.LRC`).
pub fn sidecar_paths(path: &Path) -> [PathBuf; 2] {
    [path.with_extension("lrc"), path.with_extension("LRC")]
}

/// Inhalt der `.lrc`-Datei zu `path` (BOM entfernt; kein UTF-8 → Latin-1).
fn sidecar_text(path: &Path) -> Option<String> {
    let bytes = sidecar_paths(path)
        .iter()
        .filter(|p| p.as_path() != path)
        .find_map(|p| std::fs::read(p).ok())?;
    Some(decode(&bytes))
}

fn decode(bytes: &[u8]) -> String {
    let b = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    match std::str::from_utf8(b) {
        Ok(s) => s.to_owned(),
        Err(_) => b.iter().map(|&c| char::from(c)).collect(),
    }
}

/// Samples je MPEG-Rahmen.
fn samples_per_frame(version: MpegVersion, layer: Layer) -> u32 {
    match (layer, version) {
        (Layer::Layer1, _) => 384,
        (Layer::Layer2, _) | (Layer::Layer3, MpegVersion::V1) => 1152,
        (Layer::Layer3, _) => 576,
    }
}

/// Synchroner Liedtext aus einem ID3v2-`SYLT`-Rahmen der Datei; `None` ohne Rahmen.
/// H2: Panik im Leser → `None`.
pub fn sylt(path: &Path) -> Option<Synced> {
    jam_core::guard("Liedtext lesen", || sylt_unguarded(path))
        .ok()
        .flatten()
}

fn sylt_unguarded(path: &Path) -> Option<Synced> {
    let ft = lofty::probe::Probe::open(path)
        .ok()?
        .guess_file_type()
        .ok()?
        .file_type()?;
    let mut file = File::open(path).ok()?;
    let opts = ParseOptions::new().parsing_mode(ParsingMode::Relaxed);
    // (Tag, ms je Frame bei Zeitformat MPEG)
    let (tag, frame_ms): (Id3v2Tag, Option<f64>) = match ft {
        FileType::Mpeg => {
            let m = MpegFile::read_from(&mut file, opts).ok()?;
            let p = m.properties();
            let ms = (p.sample_rate() > 0).then(|| {
                f64::from(samples_per_frame(*p.version(), *p.layer())) * 1000.0
                    / f64::from(p.sample_rate())
            });
            (m.id3v2()?.clone(), ms)
        }
        FileType::Wav => {
            let opts = ParseOptions::new()
                .parsing_mode(ParsingMode::Relaxed)
                .read_properties(false);
            (
                WavFile::read_from(&mut file, opts).ok()?.id3v2()?.clone(),
                None,
            )
        }
        FileType::Aiff => {
            let opts = ParseOptions::new()
                .parsing_mode(ParsingMode::Relaxed)
                .read_properties(false);
            (
                AiffFile::read_from(&mut file, opts).ok()?.id3v2()?.clone(),
                None,
            )
        }
        _ => return None,
    };
    let frames: Vec<SynchronizedTextFrame<'_>> = tag
        .iter()
        .filter_map(|f| match f {
            Frame::Binary(b) if b.id().as_str() == "SYLT" => {
                SynchronizedTextFrame::parse(&b.data, ParsingMode::Relaxed, FrameFlags::default())
                    .ok()
            }
            _ => None,
        })
        .collect();
    let f = frames
        .iter()
        .find(|f| f.content_type == SyncTextContentType::Lyrics)
        .or(frames.first())?;
    let to_ms = |t: u32| -> Option<u64> {
        match f.timestamp_format {
            TimestampFormat::MS => Some(u64::from(t)),
            TimestampFormat::MPEG => frame_ms.map(|ms| (f64::from(t) * ms).round() as u64),
        }
    };
    let entries: Vec<(u64, String)> = f
        .content
        .iter()
        .map(|(t, s)| to_ms(*t).map(|ms| (ms, s.clone())))
        .collect::<Option<_>>()?;
    Some(Synced::from_entries(&entries))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_lengths() {
        assert_eq!(samples_per_frame(MpegVersion::V1, Layer::Layer3), 1152);
        assert_eq!(samples_per_frame(MpegVersion::V2, Layer::Layer3), 576);
        assert_eq!(samples_per_frame(MpegVersion::V2_5, Layer::Layer3), 576);
        assert_eq!(samples_per_frame(MpegVersion::V2, Layer::Layer2), 1152);
        assert_eq!(samples_per_frame(MpegVersion::V1, Layer::Layer1), 384);
    }

    #[test]
    fn decode_bom_and_latin1() {
        assert_eq!(decode(b"\xEF\xBB\xBF[00:01]\xC3\xA4"), "[00:01]ä");
        assert_eq!(decode(b"[00:01]\xE4"), "[00:01]ä");
    }
}
