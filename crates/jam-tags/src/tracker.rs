//! Tracker-Module MOD/S3M/XM/IT (F4, Rückfrage 394): Erkennung an der Kennung, Laden über
//! `xmrs` (dasselbe Modell, das `xmrsplayer` in `jam-audio` abspielt), Titel, Instrumente und
//! Dauer (Zeitleiste des Moduls: Sprünge und Musterschleifen sind aufgelöst, eine Wiederholung
//! des Liedes endet die Zeitleiste).

use std::path::Path;
use std::time::Duration;

pub use xmrs::prelude::Module;

/// Modul-Format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModKind {
    /// ProTracker und Verwandte (31 Samples, Kennung bei Byte 1080)
    Mod,
    /// Scream Tracker 3
    S3m,
    /// FastTracker 2
    Xm,
    /// Impulse Tracker
    It,
}

impl ModKind {
    /// Formatname für die Dateiinfo.
    pub fn name(self) -> &'static str {
        match self {
            ModKind::Mod => "ProTracker-Modul (MOD)",
            ModKind::S3m => "Scream Tracker 3 (S3M)",
            ModKind::Xm => "FastTracker 2 (XM)",
            ModKind::It => "Impulse Tracker (IT)",
        }
    }
}

/// Kennung bei Byte 1080 eines MOD mit 31 Samples.
fn mod_tag(t: &[u8]) -> bool {
    match t {
        b"M.K." | b"M!K!" | b"M&K!" | b"FLT4" | b"FLT8" | b"CD81" | b"OKTA" | b"OCTA" | b"N.T." => {
            true
        }
        [d, b'C', b'H', b'N'] => d.is_ascii_digit(),
        [a, b, b'C', b'H'] | [a, b, b'C', b'N'] => a.is_ascii_digit() && b.is_ascii_digit(),
        [b'T', b'D', b'Z', d] => d.is_ascii_digit(),
        _ => false,
    }
}

/// Format an der Kennung erkennen (`head`: mindestens die ersten 1084 Bytes, sonst nur
/// S3M/XM/IT). MODs ohne Kennung (Soundtracker mit 15 Samples) werden nicht erkannt.
pub fn sniff(head: &[u8]) -> Option<ModKind> {
    if head.starts_with(b"Extended Module: ") {
        Some(ModKind::Xm)
    } else if head.starts_with(b"IMPM") {
        Some(ModKind::It)
    } else if head.get(44..48) == Some(b"SCRM") {
        Some(ModKind::S3m)
    } else if head.get(1080..1084).is_some_and(mod_tag) {
        Some(ModKind::Mod)
    } else {
        None
    }
}

/// Wie [`sniff`] für eine Datei.
pub fn sniff_file(path: &Path) -> Option<ModKind> {
    use std::io::Read;
    let mut head = Vec::with_capacity(1084);
    std::fs::File::open(path)
        .ok()?
        .take(1084)
        .read_to_end(&mut head)
        .ok()?;
    sniff(&head)
}

/// Modul aus Bytes laden (Format wie erkannt).
pub fn load(kind: ModKind, bytes: &[u8]) -> Result<Module, String> {
    let r = match kind {
        ModKind::Mod => Module::load_mod(bytes),
        ModKind::S3m => Module::load_s3m(bytes),
        ModKind::Xm => Module::load_xm(bytes),
        ModKind::It => Module::load_it(bytes),
    };
    r.map_err(|e| format!("{}: {e:?}", kind.name()))
}

/// Dauer des ersten Liedes aus der Zeitleiste (Zeilen × Ticks × 2,5 s / BPM).
pub fn duration(m: &Module) -> Duration {
    let secs: f64 = m
        .timeline_map
        .entries
        .iter()
        .filter(|e| e.song == 0)
        .map(|e| f64::from(e.speed_at_row) * 2.5 / (e.bpm_at_row as f64).max(1.0))
        .sum();
    Duration::from_secs_f64(secs.max(0.0))
}

/// Angaben für Dateiinfo und Bibliothek.
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleInfo {
    pub kind: ModKind,
    /// Liedtitel aus dem Modul (leer = keiner).
    pub title: String,
    /// Namen der Instrumente bzw. Samples (leere ausgelassen).
    pub instruments: Vec<String>,
    /// Nachricht des Moduls (IT), sonst leer.
    pub message: String,
    pub duration: Duration,
}

fn clean(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .trim()
        .to_owned()
}

/// Modul lesen und beschreiben.
pub fn read(path: &Path) -> Result<ModuleInfo, String> {
    let kind = sniff_file(path).ok_or("kein Tracker-Modul")?;
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let m = load(kind, &bytes)?;
    Ok(ModuleInfo {
        kind,
        title: clean(&m.name),
        instruments: m
            .instrument
            .iter()
            .map(|i| clean(&i.name))
            .filter(|s| !s.is_empty())
            .collect(),
        message: m.comment.trim().to_owned(),
        duration: duration(&m),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sniffs_by_magic() {
        assert_eq!(sniff(b"Extended Module: x"), Some(ModKind::Xm));
        assert_eq!(sniff(b"IMPMabc"), Some(ModKind::It));
        let mut s3m = vec![0u8; 48];
        s3m[44..48].copy_from_slice(b"SCRM");
        assert_eq!(sniff(&s3m), Some(ModKind::S3m));
        let mut m = vec![0u8; 1084];
        m[1080..].copy_from_slice(b"M.K.");
        assert_eq!(sniff(&m), Some(ModKind::Mod));
        m[1080..].copy_from_slice(b"12CH");
        assert_eq!(sniff(&m), Some(ModKind::Mod));
        m[1080..].copy_from_slice(b"ABCD");
        assert_eq!(sniff(&m), None);
        assert_eq!(sniff(b"short"), None);
    }
}
