//! Einstellungen der Formate, die beim Öffnen einer Datei gelten (F4): Zielrate der
//! DSD-Wandlung und SoundFont für MIDI. Gilt prozessweit; die Anwendung setzt sie beim Start
//! und nach jeder Änderung in den Einstellungen (wirkt ab dem nächsten geöffneten Titel).

use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};

/// Zielrate der DSD → PCM-Wandlung als Vielfaches der Grundrate (44,1 bzw. 48 kHz).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DsdRate {
    /// 88,2 kHz (DSD64 ÷ 32) bzw. 96 kHz
    #[default]
    X2,
    /// 176,4 kHz (DSD64 ÷ 16) bzw. 192 kHz
    X4,
}

impl DsdRate {
    pub fn factor(self) -> u32 {
        match self {
            DsdRate::X2 => 2,
            DsdRate::X4 => 4,
        }
    }
}

/// Format-Einstellungen.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FormatOptions {
    pub dsd_rate: DsdRate,
    /// DSD um +6 dB anheben, mit Begrenzer (F6c, Antwort 392; Vorgabe aus)
    pub dsd_boost: bool,
    /// DSD als DoP ausgeben (H5, Rückfrage 447; Vorgabe aus): nur ohne Klangbearbeitung,
    /// Lautstärke 100 %, ohne Blenden/Mischen und mit passendem Gerät
    pub dsd_dop: bool,
    /// SoundFont (SF2) für MIDI; `None` = keine gewählt (MIDI wird mit Meldung abgelehnt).
    pub soundfont: Option<PathBuf>,
}

static OPTIONS: RwLock<Option<FormatOptions>> = RwLock::new(None);

/// Einstellungen setzen (Anwendung).
pub fn set_options(o: FormatOptions) {
    if let Ok(mut g) = OPTIONS.write() {
        *g = Some(o);
    }
}

/// Aktuelle Einstellungen.
pub fn options() -> FormatOptions {
    OPTIONS
        .read()
        .ok()
        .and_then(|g| g.clone())
        .unwrap_or_default()
}

/// Ordner der SoundFonts der Distribution (Debian: `fluid-soundfont-gm`, `timgm6mb-soundfont`).
pub const SOUNDFONT_DIR: &str = "/usr/share/sounds/sf2";
/// Bevorzugte Dateien in [`SOUNDFONT_DIR`] (Antwort 396), danach die erste `.sf2`.
pub const SOUNDFONT_PREFERRED: [&str; 3] = ["default-GM.sf2", "FluidR3_GM.sf2", "TimGM6mb.sf2"];

/// SoundFont in `dir` nach [`SOUNDFONT_PREFERRED`], sonst die erste `.sf2` (nach Namen).
pub fn soundfont_in(dir: &std::path::Path) -> Option<PathBuf> {
    for name in SOUNDFONT_PREFERRED {
        let p = dir.join(name);
        if p.is_file() {
            return Some(p);
        }
    }
    let mut all: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("sf2"))
        })
        .collect();
    all.sort();
    all.into_iter().next()
}

/// SoundFont für MIDI: die gewählte, sonst automatisch aus [`SOUNDFONT_DIR`] (F6c).
pub fn effective_soundfont() -> Option<PathBuf> {
    options()
        .soundfont
        .or_else(|| soundfont_in(std::path::Path::new(SOUNDFONT_DIR)))
}

type Cached = Option<(PathBuf, std::time::SystemTime, Arc<rustysynth::SoundFont>)>;
static SOUNDFONT: Mutex<Cached> = Mutex::new(None);

/// Prüft schnell, ob `path` eine lesbare SoundFont ist (Kennung `RIFF`…`sfbk`); geladen wird
/// sie erst beim ersten MIDI-Titel.
pub fn check_soundfont(path: &std::path::Path) -> crate::Result<()> {
    use std::io::Read;
    let mut head = [0u8; 12];
    std::fs::File::open(path)?.read_exact(&mut head)?;
    if &head[..4] == b"RIFF" && &head[8..12] == b"sfbk" {
        Ok(())
    } else {
        Err(crate::AudioError::Unsupported(format!(
            "{}: keine SoundFont (SF2)",
            path.display()
        )))
    }
}

/// Geladene SoundFont zu `path` (zwischengespeichert, neu geladen nach Änderung der Datei).
pub(crate) fn soundfont(path: &std::path::Path) -> crate::Result<Arc<rustysynth::SoundFont>> {
    let mtime = std::fs::metadata(path)?.modified()?;
    let mut g = SOUNDFONT
        .lock()
        .map_err(|_| crate::AudioError::Decode("SoundFont-Speicher gesperrt".into()))?;
    if let Some((p, t, sf)) = g.as_ref() {
        if p == path && *t == mtime {
            return Ok(sf.clone());
        }
    }
    let mut f = std::io::BufReader::new(std::fs::File::open(path)?);
    let sf = rustysynth::SoundFont::new(&mut f)
        .map_err(|e| crate::AudioError::Decode(format!("SoundFont {}: {e:?}", path.display())))?;
    let sf = Arc::new(sf);
    *g = Some((path.to_path_buf(), mtime, sf.clone()));
    Ok(sf)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reihenfolge der automatischen Suche (Antwort 396).
    #[test]
    fn soundfont_search_order() {
        let dir = std::env::temp_dir().join(format!("jam-sf2-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(soundfont_in(&dir), None);
        assert_eq!(soundfont_in(&dir.join("fehlt")), None);
        std::fs::write(dir.join("notiz.txt"), b"x").unwrap();
        std::fs::write(dir.join("b.SF2"), b"x").unwrap();
        std::fs::write(dir.join("a.sf2"), b"x").unwrap();
        assert_eq!(soundfont_in(&dir), Some(dir.join("a.sf2")));
        std::fs::write(dir.join("TimGM6mb.sf2"), b"x").unwrap();
        assert_eq!(soundfont_in(&dir), Some(dir.join("TimGM6mb.sf2")));
        std::fs::write(dir.join("FluidR3_GM.sf2"), b"x").unwrap();
        assert_eq!(soundfont_in(&dir), Some(dir.join("FluidR3_GM.sf2")));
        std::fs::write(dir.join("default-GM.sf2"), b"x").unwrap();
        assert_eq!(soundfont_in(&dir), Some(dir.join("default-GM.sf2")));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
