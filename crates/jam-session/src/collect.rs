//! Einträge aus Dateien, Ordnern, Playlists und URLs sammeln.

use std::collections::HashSet;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use encoding_rs::Encoding;
use jam_playlist::formats::{self, Format};
use jam_playlist::playlist::natural_cmp;
use jam_playlist::{Entry, Location};

/// Dateiendungen, die beim Durchsuchen von Ordnern als Audio gelten (Phase 1/9).
pub const AUDIO_EXTENSIONS: &[&str] = &[
    "mp1", "mp2", "mp3", "flac", "ogg", "oga", "wav", "wave", "aif", "aiff", "aifc", "caf", "m4a",
    "m4b", "mp4", "mka", "mkv", "webm",
];

pub fn is_audio(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| AUDIO_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

#[derive(Debug, Default)]
pub struct Collected {
    pub entries: Vec<Entry>,
    /// Nicht lesbare Pfade mit Grund.
    pub errors: Vec<(PathBuf, String)>,
}

/// Sammelt Einträge: Ordner rekursiv (natürlich sortiert; Dateien, die ein CUE-Sheet im selben
/// Ordner abdeckt, erscheinen nur als dessen Titel), Playlist-Dateien, einzelne Dateien
/// (immer übernommen) und URLs.
pub fn collect<S: AsRef<OsStr>>(inputs: &[S], fallback: &'static Encoding) -> Collected {
    let mut out = Collected::default();
    for input in inputs {
        let input = input.as_ref();
        let path = match input.to_str() {
            Some(s) if s.contains("://") => match formats::resolve(s, Path::new("")) {
                Some(Location::File(p)) => p,
                Some(Location::Url(u)) => {
                    out.entries.push(Entry::url(u));
                    continue;
                }
                None => continue,
            },
            // Pfade unverändert übernehmen (auch nicht als UTF-8 darstellbare)
            _ => PathBuf::from(input),
        };
        if path.is_dir() {
            scan_dir(&path, fallback, &mut out);
        } else if Format::from_path(&path).is_some() {
            match formats::read(&path, fallback) {
                Ok(e) => out.entries.extend(e),
                Err(e) => out.errors.push((path, e.to_string())),
            }
        } else if path.exists() {
            out.entries.push(Entry::file(path));
        } else {
            out.errors.push((path, "nicht gefunden".into()));
        }
    }
    out
}

fn scan_dir(dir: &Path, fallback: &'static Encoding, out: &mut Collected) {
    let mut items: Vec<PathBuf> = match std::fs::read_dir(dir) {
        Ok(rd) => rd.filter_map(|e| e.ok().map(|e| e.path())).collect(),
        Err(e) => {
            out.errors.push((dir.to_path_buf(), e.to_string()));
            return;
        }
    };
    items.sort_by(|a, b| natural_cmp(&a.to_string_lossy(), &b.to_string_lossy()));

    let mut covered: HashSet<PathBuf> = HashSet::new();
    let mut cue_entries = Vec::new();
    for p in items
        .iter()
        .filter(|p| Format::from_path(p) == Some(Format::Cue))
    {
        match formats::read(p, fallback) {
            Ok(entries) => {
                // nur übernehmen, wenn die referenzierten Dateien da sind
                if !entries.is_empty()
                    && entries.iter().all(|e| {
                        e.location
                            .as_ref()
                            .and_then(Location::as_path)
                            .is_some_and(Path::exists)
                    })
                {
                    for e in &entries {
                        if let Some(Location::File(f)) = &e.location {
                            covered.insert(f.clone());
                        }
                    }
                    cue_entries.extend(entries);
                }
            }
            Err(e) => out.errors.push((p.clone(), e.to_string())),
        }
    }
    out.entries.extend(cue_entries);
    for p in &items {
        if p.is_file() && is_audio(p) && !covered.contains(p) {
            out.entries.push(Entry::file(p.clone()));
        }
    }
    for p in &items {
        if p.is_dir() {
            scan_dir(p, fallback, out);
        }
    }
}
