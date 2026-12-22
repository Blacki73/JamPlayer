//! Dateien finden und einlesen: Ordner durchlaufen, Stand (Größe, Änderungszeit), Kennung
//! des Inhalts, Tags und technische Daten (`jam-tags`), Cover-Verweis.

use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use crate::intern::Sym;
use crate::model::{Cover, Scanned, Tags};

/// Gelesene Bytes am Anfang und Ende der Datei für die Kennung.
pub const FINGERPRINT_CHUNK: u64 = 64 * 1024;

/// Eine gefundene Datei mit Stand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub path: PathBuf,
    pub size: u64,
    pub mtime_ns: i64,
}

/// Änderungszeit in Nanosekunden seit 1970.
pub fn mtime_ns(m: &std::fs::Metadata) -> i64 {
    m.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos().min(i64::MAX as u128) as i64)
}

/// Stand einer Datei; `None`, wenn sie fehlt oder keine Datei ist.
pub fn stat(path: &Path) -> Option<Found> {
    let m = std::fs::metadata(path).ok()?;
    m.is_file().then(|| Found {
        path: path.to_path_buf(),
        size: m.len(),
        mtime_ns: mtime_ns(&m),
    })
}

/// Alle Audiodateien unter `root` (rekursiv). Verknüpfte Ordner werden nicht betreten
/// (keine Schleifen), verknüpfte Dateien schon. `stop` bricht ab.
pub fn walk(root: &Path, stop: &dyn Fn() -> bool) -> Vec<Found> {
    let mut out = Vec::new();
    let mut dirs = vec![root.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        if stop() {
            break;
        }
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for e in rd.flatten() {
            let p = e.path();
            let Ok(ft) = e.file_type() else {
                continue;
            };
            if ft.is_dir() {
                dirs.push(p);
            } else if jam_core::track::is_audio(&p) {
                if let Some(f) = stat(&p) {
                    out.push(f);
                }
            }
        }
    }
    out
}

/// FNV-1a (64 Bit).
fn fnv(mut h: u64, bytes: &[u8]) -> u64 {
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    h
}

/// Kennung des Inhalts: Größe, die ersten und die letzten [`FINGERPRINT_CHUNK`] Bytes
/// (Rückfrage 220). Übersteht Umbenennen und Verschieben, nicht aber Ändern der Datei.
pub fn fingerprint(path: &Path) -> std::io::Result<u64> {
    let mut f = std::fs::File::open(path)?;
    let size = f.metadata()?.len();
    let mut h = fnv(0xcbf2_9ce4_8422_2325, &size.to_le_bytes());
    let mut buf = vec![0u8; FINGERPRINT_CHUNK as usize];
    let n = read_full(&mut f, &mut buf)?;
    h = fnv(h, &buf[..n]);
    if size > FINGERPRINT_CHUNK {
        f.seek(SeekFrom::Start(
            size.saturating_sub(FINGERPRINT_CHUNK)
                .max(FINGERPRINT_CHUNK),
        ))?;
        let n = read_full(&mut f, &mut buf)?;
        h = fnv(h, &buf[..n]);
    }
    Ok(h)
}

fn read_full(f: &mut std::fs::File, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut n = 0;
    while n < buf.len() {
        match f.read(&mut buf[n..])? {
            0 => break,
            k => n += k,
        }
    }
    Ok(n)
}

/// Coverbild im Ordner des Titels (Rückfrage 153): `cover`, `folder`, `front`, `album`
/// (`.jpg`, `.jpeg`, `.png`, Groß-/Kleinschreibung egal), erster Treffer in dieser
/// Reihenfolge.
pub fn folder_cover(track: &Path) -> Option<PathBuf> {
    cover_in(track.parent()?)
}

fn cover_in(dir: &Path) -> Option<PathBuf> {
    const NAMES: [&str; 4] = ["cover", "folder", "front", "album"];
    const EXTS: [&str; 3] = ["jpg", "jpeg", "png"];
    let mut found: Vec<(usize, PathBuf)> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            let stem = p.file_stem()?.to_str()?.to_ascii_lowercase();
            let ext = p.extension()?.to_str()?.to_ascii_lowercase();
            let rank = NAMES.iter().position(|n| *n == stem)?;
            EXTS.contains(&ext.as_str()).then_some((rank, p))
        })
        .collect();
    found.sort();
    found.into_iter().next().map(|(_, p)| p)
}

/// Merkt sich Ordnerbilder je Ordner während eines Durchlaufs.
#[derive(Debug, Default)]
pub struct CoverCache(HashMap<PathBuf, Option<PathBuf>>);

impl CoverCache {
    pub fn folder_cover(&mut self, track: &Path) -> Option<PathBuf> {
        let dir = track.parent()?;
        if let Some(c) = self.0.get(dir) {
            return c.clone();
        }
        let c = cover_in(dir);
        self.0.insert(dir.to_path_buf(), c.clone());
        c
    }
}

/// Titelnummer aus „7“ oder „7/12“.
fn track_number(s: &str) -> Option<u32> {
    s.split('/').next()?.trim().parse().ok()
}

/// Datei einlesen (Tags, Dauer, Format, Kennung, Cover).
pub fn read_file(path: &Path, covers: &mut CoverCache) -> std::io::Result<Scanned> {
    let found = stat(path)
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "keine Datei"))?;
    let info = jam_tags::fileinfo::read(path).map_err(std::io::Error::other)?;
    let t = &info.tags;
    let cover = if info.cover.is_some() {
        Cover::Embedded
    } else {
        covers.folder_cover(path).map_or(Cover::None, Cover::File)
    };
    Ok(Scanned {
        path: path.to_path_buf(),
        size: found.size,
        mtime_ns: found.mtime_ns,
        fingerprint: fingerprint(path)?,
        format: info.format.as_deref().map(Sym::from),
        duration_ms: info.duration.map(|d| d.as_millis() as u64),
        tags: Tags {
            title: t.title.trim().to_owned(),
            artist: t.artist.trim().into(),
            album: t.album.trim().into(),
            album_artist: t.album_artist.trim().into(),
            genre: t.genre.trim().into(),
            year: t.year.trim().into(),
            track: track_number(&t.track),
        },
        cover,
        rating: jam_tags::rating::read_rating(path).unwrap_or(0).min(5),
    })
}
