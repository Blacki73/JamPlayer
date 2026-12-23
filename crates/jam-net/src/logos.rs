//! Senderlogos des Radio-Browsers auf der Platte (Y3b): `$XDG_CACHE_HOME/jamplayer/radio-logos`
//! (sonst `~/.cache/jamplayer/radio-logos`), eine Datei je Adresse (FNV-1a über die Adresse,
//! Endung `.logo`). Angenommen werden nur PNG, JPEG und ICO (an den ersten Bytes erkannt) bis
//! [`MAX_FILE`] Bytes. Über [`DEFAULT_LIMIT`] Bytes fallen die am längsten nicht benutzten
//! Dateien weg; ein Treffer frischt die Änderungszeit auf.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::http::Client;

/// Größte Logodatei (Bytes).
pub const MAX_FILE: usize = 512 << 10;
/// Vorgabe der Größe des Speichers (Bytes).
pub const DEFAULT_LIMIT: u64 = 16 << 20;

/// Bildformat eines Logos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogoKind {
    Png,
    Jpeg,
    Ico,
}

/// Format an den ersten Bytes erkennen.
pub fn sniff(data: &[u8]) -> Option<LogoKind> {
    if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(LogoKind::Png)
    } else if data.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(LogoKind::Jpeg)
    } else if data.len() >= 6 && data[..4] == [0, 0, 1, 0] && data[4..6] != [0, 0] {
        Some(LogoKind::Ico)
    } else {
        None
    }
}

/// Standardordner.
pub fn default_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))?;
    Some(base.join("jamplayer").join("radio-logos"))
}

fn hash(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// Der Plattenspeicher.
#[derive(Debug, Clone)]
pub struct LogoCache {
    dir: PathBuf,
    limit: u64,
}

impl LogoCache {
    /// Speicher in `dir` mit höchstens `limit` Bytes.
    pub fn new(dir: PathBuf, limit: u64) -> LogoCache {
        LogoCache { dir, limit }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Datei zur Adresse (ob vorhanden oder nicht).
    pub fn file_for(&self, url: &str) -> PathBuf {
        self.dir.join(format!("{:016x}.logo", hash(url.trim())))
    }

    /// Vorhandene Datei zur Adresse (frischt die Änderungszeit auf).
    pub fn cached(&self, url: &str) -> Option<PathBuf> {
        let f = self.file_for(url);
        let file = std::fs::OpenOptions::new().append(true).open(&f).ok()?;
        let _ = file.set_modified(SystemTime::now());
        Some(f)
    }

    /// Logo zur Adresse: aus dem Speicher, sonst laden (blockiert; im Hintergrund aufrufen).
    pub fn fetch(&self, client: &Client, url: &str) -> Result<PathBuf, String> {
        if let Some(f) = self.cached(url) {
            return Ok(f);
        }
        let u = url.trim();
        if !(u.starts_with("http://") || u.starts_with("https://")) {
            return Err("keine HTTP-Adresse".into());
        }
        let data = client
            .get(u, &[("Accept", "image/png, image/jpeg, image/x-icon")])
            .and_then(|r| r.read_body(MAX_FILE))
            .map_err(|e| e.to_string())?;
        if sniff(&data).is_none() {
            return Err("kein PNG, JPEG oder ICO".into());
        }
        self.store(url, &data)
    }

    /// Daten zur Adresse ablegen (Format geprüft), dann aufräumen.
    pub fn store(&self, url: &str, data: &[u8]) -> Result<PathBuf, String> {
        if sniff(data).is_none() || data.len() > MAX_FILE {
            return Err("kein PNG, JPEG oder ICO".into());
        }
        std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        let f = self.file_for(url);
        let tmp = f.with_extension(format!("tmp{}", std::process::id()));
        std::fs::write(&tmp, data).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &f).map_err(|e| e.to_string())?;
        self.prune(Some(&f));
        Ok(f)
    }

    /// Belegte Bytes.
    pub fn bytes(&self) -> u64 {
        self.files().iter().map(|(_, n, _)| n).sum()
    }

    fn files(&self) -> Vec<(SystemTime, u64, PathBuf)> {
        let Ok(rd) = std::fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        rd.flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "logo"))
            .filter_map(|e| {
                let m = e.metadata().ok()?;
                Some((m.modified().ok()?, m.len(), e.path()))
            })
            .collect()
    }

    /// Älteste Dateien löschen, bis die Grenze passt (`keep` bleibt).
    pub fn prune(&self, keep: Option<&Path>) {
        let mut files = self.files();
        let mut total: u64 = files.iter().map(|(_, n, _)| n).sum();
        files.sort();
        for (_, n, p) in files {
            if total <= self.limit {
                break;
            }
            if Some(p.as_path()) == keep {
                continue;
            }
            if std::fs::remove_file(&p).is_ok() {
                total -= n;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sniff_formats() {
        assert_eq!(sniff(b"\x89PNG\r\n\x1a\nxxxx"), Some(LogoKind::Png));
        assert_eq!(sniff(&[0xFF, 0xD8, 0xFF, 0xE0]), Some(LogoKind::Jpeg));
        assert_eq!(sniff(&[0, 0, 1, 0, 1, 0, 16]), Some(LogoKind::Ico));
        assert_eq!(sniff(b"<svg xmlns"), None);
        assert_eq!(sniff(b"GIF89a"), None);
    }
}
