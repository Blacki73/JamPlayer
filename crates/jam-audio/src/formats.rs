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
