//! Bewertung 0–5 in die Datei schreiben (W1, JamPlayer-Festlegung, Rückfrage 221). Nur auf
//! Wunsch (Einstellung „Bewertung in Tags schreiben“, Vorgabe aus).
//!
//! - **ID3v2** (MP3): Rahmen `POPM` mit der verbreiteten Kennung
//!   [`POPM_EMAIL`] und den üblichen Stufen 1/64/128/196/255 für 1–5 Sterne; 0 entfernt den
//!   Rahmen dieser Kennung (Rahmen anderer Kennungen bleiben).
//! - **Vorbis-Kommentar** (FLAC, Ogg Vorbis, Ogg Opus): Feld `FMPS_RATING` als Anteil
//!   `0.2` … `1.0`; 0 entfernt das Feld.
//! - Andere Formate: [`WriteError::ReadOnly`].
//!
//! Wie bei [`crate::fileinfo::write_tags`] wird nur geschrieben, wenn die Datei noch dem
//! gelesenen Stand entspricht (sofern einer übergeben wird).

use std::fs::OpenOptions;
use std::io::{Seek, SeekFrom};
use std::path::Path;

use lofty::config::{ParseOptions, WriteOptions};
use lofty::file::{AudioFile, FileType};
use lofty::flac::FlacFile;
use lofty::id3::v2::{Frame, Id3v2Tag, PopularimeterFrame};
use lofty::mpeg::MpegFile;
use lofty::ogg::tag::VorbisComments;
use lofty::ogg::{OpusFile, VorbisFile};

use crate::fileinfo::{Stamp, WriteError};

/// Kennung im `POPM`-Rahmen (von vielen Programmen gelesen).
pub const POPM_EMAIL: &str = "Windows Media Player 9 Series";
/// Feld im Vorbis-Kommentar.
pub const FMPS_KEY: &str = "FMPS_RATING";

/// `POPM`-Wert für 1–5 Sterne (0 = keine Bewertung).
pub fn popm_value(stars: u8) -> u8 {
    match stars {
        0 => 0,
        1 => 1,
        2 => 64,
        3 => 128,
        4 => 196,
        _ => 255,
    }
}

/// Sterne aus einem `POPM`-Wert (Bereiche wie bei den verbreiteten Lesern).
pub fn stars_from_popm(v: u8) -> u8 {
    match v {
        0 => 0,
        1..=31 => 1,
        32..=95 => 2,
        96..=159 => 3,
        160..=223 => 4,
        _ => 5,
    }
}

/// `FMPS_RATING`-Text für 1–5 Sterne.
pub fn fmps_value(stars: u8) -> String {
    format!("{:.1}", f32::from(stars.min(5)) / 5.0)
}

/// Sterne aus einem `FMPS_RATING`-Text (0.0–1.0, gerundet).
pub fn stars_from_fmps(s: &str) -> Option<u8> {
    let v: f32 = s.trim().parse().ok()?;
    (0.0..=1.0).contains(&v).then(|| (v * 5.0).round() as u8)
}

fn failed(e: impl std::fmt::Display) -> WriteError {
    WriteError::Failed(e.to_string())
}

fn rewind(f: &mut std::fs::File) -> Result<&mut std::fs::File, WriteError> {
    f.seek(SeekFrom::Start(0)).map_err(failed)?;
    Ok(f)
}

fn set_popm(tag: &mut Id3v2Tag, stars: u8) {
    tag.retain(|f| !matches!(f, Frame::Popularimeter(p) if p.email == POPM_EMAIL));
    if stars > 0 {
        tag.insert(Frame::Popularimeter(PopularimeterFrame::new(
            POPM_EMAIL,
            popm_value(stars),
            0,
        )));
    }
}

fn set_fmps(vc: &mut VorbisComments, stars: u8) {
    let _ = vc.remove(FMPS_KEY).count();
    if stars > 0 {
        vc.insert(FMPS_KEY.to_owned(), fmps_value(stars));
    }
}

/// Schreibt die Bewertung `stars` (0–5) in die Datei `path`. Mit `stamp` nur, wenn die Datei
/// unverändert ist. Liefert den neuen Stand.
pub fn write_rating(path: &Path, stamp: Option<Stamp>, stars: u8) -> Result<Stamp, WriteError> {
    let stars = stars.min(5);
    if let Some(st) = stamp {
        if Stamp::of(path).map_err(failed)? != st {
            return Err(WriteError::Changed);
        }
    }
    let ft = lofty::probe::Probe::open(path)
        .and_then(|p| p.guess_file_type().map_err(Into::into))
        .map_err(failed)?
        .file_type();
    let opts = ParseOptions::new();
    let mut file = OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)
        .map_err(failed)?;
    match ft {
        Some(FileType::Mpeg) => {
            let mut m = MpegFile::read_from(&mut file, opts).map_err(failed)?;
            let mut tag = m.id3v2_mut().map(std::mem::take).unwrap_or_default();
            set_popm(&mut tag, stars);
            m.set_id3v2(tag);
            m.save_to(rewind(&mut file)?, WriteOptions::default())
                .map_err(failed)?;
        }
        Some(FileType::Flac) => {
            let mut m = FlacFile::read_from(&mut file, opts).map_err(failed)?;
            let mut vc = m
                .vorbis_comments_mut()
                .map(std::mem::take)
                .unwrap_or_default();
            set_fmps(&mut vc, stars);
            m.set_vorbis_comments(vc);
            m.save_to(rewind(&mut file)?, WriteOptions::default())
                .map_err(failed)?;
        }
        Some(FileType::Vorbis) => {
            let mut m = VorbisFile::read_from(&mut file, opts).map_err(failed)?;
            set_fmps(m.vorbis_comments_mut(), stars);
            m.save_to(rewind(&mut file)?, WriteOptions::default())
                .map_err(failed)?;
        }
        Some(FileType::Opus) => {
            let mut m = OpusFile::read_from(&mut file, opts).map_err(failed)?;
            set_fmps(m.vorbis_comments_mut(), stars);
            m.save_to(rewind(&mut file)?, WriteOptions::default())
                .map_err(failed)?;
        }
        _ => return Err(WriteError::ReadOnly),
    }
    drop(file);
    Stamp::of(path).map_err(failed)
}

/// Bewertung aus der Datei (`POPM` bzw. `FMPS_RATING`, siehe oben); `None`, wenn keine da ist
/// oder das Format keine kennt. `POPM` mit [`POPM_EMAIL`] hat Vorrang vor anderen Kennungen.
/// H2: Panik im Leser → `None`.
pub fn read_rating(path: &Path) -> Option<u8> {
    jam_core::guard("Bewertung lesen", || read_rating_unguarded(path))
        .ok()
        .flatten()
}

fn read_rating_unguarded(path: &Path) -> Option<u8> {
    let ft = lofty::probe::Probe::open(path)
        .ok()?
        .guess_file_type()
        .ok()?
        .file_type()?;
    let mut file = std::fs::File::open(path).ok()?;
    let opts = ParseOptions::new().read_properties(false);
    let fmps = |vc: Option<&VorbisComments>| vc?.get(FMPS_KEY).and_then(stars_from_fmps);
    match ft {
        FileType::Mpeg => {
            let m = MpegFile::read_from(&mut file, opts).ok()?;
            let popm: Vec<&PopularimeterFrame<'_>> = m
                .id3v2()?
                .iter()
                .filter_map(|f| match f {
                    Frame::Popularimeter(p) => Some(p),
                    _ => None,
                })
                .collect();
            let p = popm
                .iter()
                .find(|p| p.email == POPM_EMAIL)
                .or(popm.first())?;
            Some(stars_from_popm(p.rating))
        }
        FileType::Flac => fmps(FlacFile::read_from(&mut file, opts).ok()?.vorbis_comments()),
        FileType::Vorbis => fmps(Some(
            VorbisFile::read_from(&mut file, opts)
                .ok()?
                .vorbis_comments(),
        )),
        FileType::Opus => fmps(Some(
            OpusFile::read_from(&mut file, opts).ok()?.vorbis_comments(),
        )),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn value_mapping() {
        for s in 0..=5 {
            assert_eq!(stars_from_popm(popm_value(s)), s);
            assert_eq!(stars_from_fmps(&fmps_value(s)), Some(s));
        }
        assert_eq!(fmps_value(4), "0.8");
        assert_eq!(stars_from_fmps("x"), None);
        assert_eq!(stars_from_fmps("1.5"), None);
        assert_eq!(stars_from_popm(250), 5);
    }
}
