//! Cover der Titel (W3): aus dem Tag (eingebettet) oder als Bilddatei im Ordner – über den
//! Verweis der Bibliothek, sonst direkt aus der Datei. Zwischenspeicher im Speicher (zuletzt
//! benutzte zuerst, Größe begrenzt) und auf der Platte (`$XDG_CACHE_HOME/jamplayer/covers`,
//! PNG, höchstens [`MAX_EDGE`] Pixel Kantenlänge); die Datei auf der Platte dient auch als
//! `mpris:artUrl`.
//!
//! Ein Eintrag gilt, solange Größe und Änderungszeit der Titeldatei gleich sind (Schlüssel der
//! Plattendatei: FNV-1a über Pfad, Größe und Änderungszeit).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use jam_library::{Cover, LibraryService};
use jam_render::{ScaledImage, Surface};

/// Größte Kantenlänge eines gespeicherten Covers (größere werden verkleinert).
pub const MAX_EDGE: u32 = 600;
/// Grenze des Speichers für Cover im Speicher (Bytes).
pub const MEM_LIMIT: usize = 48 << 20;
/// Höchstzahl der Einträge im Speicher (auch Titel ohne Cover).
pub const MEM_ENTRIES: usize = 512;
/// Höchstzahl der Dateien im Plattenspeicher; darüber fallen die ältesten weg.
pub const DISK_FILES: usize = 2000;

/// Bild aus PNG- oder JPEG-Daten. H2: Bilder kommen aus fremden Dateien (Tags, Ordner) und
/// werden auch im Oberflächen-Thread gelesen – eine Panik der Dekoder ergibt „kein Bild“.
pub fn decode_image(data: &[u8]) -> Option<Surface> {
    jam_core::guard("Bild lesen", || decode_image_unguarded(data))
        .ok()
        .flatten()
}

fn decode_image_unguarded(data: &[u8]) -> Option<Surface> {
    if data.starts_with(b"\x89PNG") {
        let img = jam_render::decode_png(data).ok()?;
        return Surface::from_rgba(img.width, img.height, &img.data);
    }
    if data.starts_with(&[0xFF, 0xD8]) {
        let mut dec = jpeg_decoder::Decoder::new(std::io::Cursor::new(data));
        // H2: Abmessungen prüfen, bevor der Dekoder Speicher anfordert
        dec.read_info().ok()?;
        let i = dec.info()?;
        if !jam_render::decode_size_ok(u32::from(i.width), u32::from(i.height)) {
            return None;
        }
        let px = dec.decode().ok()?;
        let info = dec.info()?;
        let (w, h) = (u32::from(info.width), u32::from(info.height));
        let rgba: Vec<u8> = match info.pixel_format {
            jpeg_decoder::PixelFormat::RGB24 => px
                .as_chunks::<3>()
                .0
                .iter()
                .flat_map(|p| [p[0], p[1], p[2], 255])
                .collect(),
            jpeg_decoder::PixelFormat::L8 => px.iter().flat_map(|&v| [v, v, v, 255]).collect(),
            _ => return None,
        };
        return Surface::from_rgba(w, h, &rgba);
    }
    None
}

/// Cover direkt aus der Datei: eingebettet, sonst ein Bild im Ordner (`cover`, `folder`,
/// `front`, `album`).
pub fn load_direct(track: &Path) -> Option<Surface> {
    if let Some(s) = jam_tags::fileinfo::read(track)
        .ok()
        .and_then(|i| i.cover)
        .and_then(|c| decode_image(&c.data))
    {
        return Some(s);
    }
    let file = jam_library::scan::folder_cover(track)?;
    decode_image(&std::fs::read(file).ok()?)
}

/// Auf höchstens [`MAX_EDGE`] verkleinern (Seitenverhältnis bleibt).
fn limit_size(s: Surface) -> Surface {
    let (w, h) = (s.width(), s.height());
    if w <= MAX_EDGE && h <= MAX_EDGE {
        return s;
    }
    let r = jam_render::fit_rect(
        w,
        h,
        jam_render::Rect::new(0, 0, MAX_EDGE as i32, MAX_EDGE as i32),
    );
    jam_render::resample(&s, r.w as u32, r.h as u32).unwrap_or(s)
}

/// Stand einer Datei: (Größe, Änderungszeit in ns).
fn stamp(path: &Path) -> Option<(u64, i64)> {
    let f = jam_library::scan::stat(path)?;
    Some((f.size, f.mtime_ns))
}

/// FNV-1a 64 über Pfad, Größe und Änderungszeit.
fn key_hash(path: &Path, st: (u64, i64)) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let bytes = path.as_os_str().as_encoded_bytes();
    for b in bytes
        .iter()
        .copied()
        .chain(st.0.to_le_bytes())
        .chain(st.1.to_le_bytes())
    {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// Ordner des Plattenspeichers zur Standard-Sitzung: `$XDG_CACHE_HOME/jamplayer/covers`
/// (sonst `~/.cache/jamplayer/covers`).
pub fn default_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))?;
    Some(base.join("jamplayer").join("covers"))
}

struct Entry {
    stamp: (u64, i64),
    img: Option<Arc<ScaledImage>>,
    disk: Option<PathBuf>,
    used: u64,
}

/// Zwischenspeicher der Cover (siehe Moduldoku).
pub struct CoverStore {
    mem: HashMap<PathBuf, Entry>,
    clock: u64,
    disk: Option<PathBuf>,
    limit: usize,
}

impl std::fmt::Debug for CoverStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CoverStore")
            .field("entries", &self.mem.len())
            .field("disk", &self.disk)
            .finish()
    }
}

impl Default for CoverStore {
    fn default() -> Self {
        CoverStore::new(None)
    }
}

impl CoverStore {
    /// Neu; `disk` = Ordner des Plattenspeichers (`None`: nur im Speicher).
    pub fn new(disk: Option<PathBuf>) -> Self {
        if let Some(d) = &disk {
            prune_disk(d, DISK_FILES);
        }
        CoverStore {
            mem: HashMap::new(),
            clock: 0,
            disk,
            limit: MEM_LIMIT,
        }
    }

    /// Grenze des Speichers ändern (Tests).
    #[cfg(test)]
    pub fn set_limit(&mut self, bytes: usize) {
        self.limit = bytes;
    }

    /// Ordner des Plattenspeichers.
    pub fn disk_dir(&self) -> Option<&Path> {
        self.disk.as_deref()
    }

    /// Cover zur Titeldatei `track`; `None` = keins.
    pub fn get(&mut self, track: &Path, lib: Option<&LibraryService>) -> Option<Arc<ScaledImage>> {
        self.entry(track, lib)?.img.clone()
    }

    /// Datei des Covers im Plattenspeicher (für `mpris:artUrl`); `None` ohne Cover oder ohne
    /// Plattenspeicher.
    pub fn disk_file(&mut self, track: &Path, lib: Option<&LibraryService>) -> Option<PathBuf> {
        self.entry(track, lib)?.disk.clone()
    }

    /// Belegter Speicher der Cover (Bytes).
    pub fn bytes(&self) -> usize {
        self.mem
            .values()
            .filter_map(|e| e.img.as_ref())
            .map(|i| i.bytes())
            .sum()
    }

    /// Ist das Cover zu `track` im Speicher?
    #[cfg(test)]
    pub fn contains(&self, track: &Path) -> bool {
        self.mem.contains_key(track)
    }

    fn entry(&mut self, track: &Path, lib: Option<&LibraryService>) -> Option<&Entry> {
        let st = stamp(track)?;
        self.clock += 1;
        let now = self.clock;
        let fresh = self.mem.get(track).is_some_and(|e| e.stamp == st);
        if !fresh {
            let e = self.load(track, st, lib);
            self.mem.insert(track.to_path_buf(), e);
            self.evict(track);
        }
        let e = self.mem.get_mut(track)?;
        e.used = now;
        Some(e)
    }

    /// Laden: Plattenspeicher, sonst die Quelle (Verweis der Bibliothek bzw. direkt).
    fn load(&self, track: &Path, st: (u64, i64), lib: Option<&LibraryService>) -> Entry {
        let file = self
            .disk
            .as_ref()
            .map(|d| d.join(format!("{:016x}.png", key_hash(track, st))));
        let mut img = None;
        if let Some(f) = file.as_ref().filter(|f| f.is_file()) {
            img = std::fs::read(f).ok().and_then(|d| decode_image(&d));
        }
        let mut disk = img.is_some().then(|| file.clone()).flatten();
        if img.is_none() {
            img = load_source(track, lib).map(limit_size);
            if let (Some(i), Some(f)) = (&img, &file) {
                if write_png(f, i).is_ok() {
                    disk = Some(f.clone());
                }
            }
        }
        Entry {
            stamp: st,
            img: img.map(|i| Arc::new(ScaledImage::new(i))),
            disk,
            used: 0,
        }
    }

    /// Zuletzt benutzte behalten, bis Speicher und Anzahl passen (`keep` bleibt immer).
    fn evict(&mut self, keep: &Path) {
        while self.mem.len() > 1 && (self.bytes() > self.limit || self.mem.len() > MEM_ENTRIES) {
            let Some(old) = self
                .mem
                .iter()
                .filter(|(p, _)| p.as_path() != keep)
                .min_by_key(|(_, e)| e.used)
                .map(|(p, _)| p.clone())
            else {
                break;
            };
            self.mem.remove(&old);
        }
    }
}

/// Cover aus der Quelle: Verweis der Bibliothek (W1), sonst direkt.
fn load_source(track: &Path, lib: Option<&LibraryService>) -> Option<Surface> {
    let cover = lib.and_then(|l| l.read(|l| l.get(track).map(|t| t.cover.clone())));
    match cover {
        // laut Bibliothek keins: nur das Ordnerbild prüfen (kann später dazugekommen sein)
        Some(Cover::None) => {
            let f = jam_library::scan::folder_cover(track)?;
            decode_image(&std::fs::read(f).ok()?)
        }
        Some(Cover::File(f)) => std::fs::read(f)
            .ok()
            .and_then(|d| decode_image(&d))
            .or_else(|| load_direct(track)),
        Some(Cover::Embedded) | None => load_direct(track),
    }
}

/// Als PNG schreiben (Zwischendatei, dann umbenennen).
pub(crate) fn write_png(file: &Path, s: &Surface) -> std::io::Result<()> {
    if let Some(d) = file.parent() {
        std::fs::create_dir_all(d)?;
    }
    let data = jam_render::encode_png(s.width(), s.height(), &s.to_rgba())
        .map_err(|e| std::io::Error::other(e.to_string()))?;
    let tmp = file.with_extension("png.tmp");
    std::fs::write(&tmp, data)?;
    std::fs::rename(&tmp, file)
}

/// Höchstens `max` Dateien im Plattenspeicher behalten (die ältesten fallen weg).
fn prune_disk(dir: &Path, max: usize) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = rd
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "png"))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    if files.len() <= max {
        return;
    }
    files.sort();
    for (_, p) in &files[..files.len() - max] {
        let _ = std::fs::remove_file(p);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn png(w: u32, h: u32, rgb: [u8; 3]) -> Vec<u8> {
        let px: Vec<u8> = (0..w * h)
            .flat_map(|_| [rgb[0], rgb[1], rgb[2], 255])
            .collect();
        jam_render::encode_png(w, h, &px).unwrap()
    }

    fn tmp(name: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("jamplayer-covers-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn folder_cover_memory_and_disk() {
        let d = tmp("folder");
        let music = d.join("album");
        std::fs::create_dir_all(&music).unwrap();
        let track = music.join("01.wav");
        std::fs::write(&track, b"RIFF....").unwrap();
        // 1200×600 rot → verkleinert auf 600×300
        std::fs::write(music.join("cover.png"), png(1200, 600, [200, 0, 0])).unwrap();
        let mut store = CoverStore::new(Some(d.join("cache")));
        let img = store.get(&track, None).unwrap();
        assert_eq!((img.source().width(), img.source().height()), (600, 300));
        assert_eq!(img.source().pixel(10, 10), Some([0, 0, 200, 255]));
        // zweites Mal aus dem Speicher (dasselbe Bild)
        assert!(Arc::ptr_eq(&img, &store.get(&track, None).unwrap()));
        // Plattendatei für MPRIS, lesbar als PNG
        let f = store.disk_file(&track, None).unwrap();
        assert!(f.starts_with(d.join("cache")));
        let back = decode_image(&std::fs::read(&f).unwrap()).unwrap();
        assert_eq!((back.width(), back.height()), (600, 300));
        // neuer Speicher: aus der Plattendatei, auch ohne das Ordnerbild
        std::fs::remove_file(music.join("cover.png")).unwrap();
        let mut again = CoverStore::new(Some(d.join("cache")));
        assert!(again.get(&track, None).is_some());
        // Titeldatei geändert: Eintrag ungültig, ohne Ordnerbild kein Cover
        std::fs::write(&track, b"RIFF........").unwrap();
        assert!(again.get(&track, None).is_none());
        assert!(again.disk_file(&track, None).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn memory_is_limited_lru() {
        let d = tmp("lru");
        let mut store = CoverStore::new(None);
        // jedes Cover 100×100 ≈ 40 KB; Grenze für gut zwei
        store.set_limit(90_000);
        let tracks: Vec<PathBuf> = (0..4)
            .map(|k| {
                let dir = d.join(format!("a{k}"));
                std::fs::create_dir_all(&dir).unwrap();
                std::fs::write(dir.join("folder.png"), png(100, 100, [k * 50, 0, 0])).unwrap();
                let t = dir.join("t.wav");
                std::fs::write(&t, b"x").unwrap();
                t
            })
            .collect();
        store.get(&tracks[0], None).unwrap();
        store.get(&tracks[1], None).unwrap();
        // 0 wieder benutzt → 1 ist am längsten unbenutzt
        store.get(&tracks[0], None).unwrap();
        store.get(&tracks[2], None).unwrap();
        assert!(store.bytes() <= 90_000, "{}", store.bytes());
        assert!(store.contains(&tracks[0]));
        assert!(!store.contains(&tracks[1]));
        assert!(store.contains(&tracks[2]));
        // ohne Plattenspeicher keine Datei für MPRIS
        assert!(store.disk_file(&tracks[3], None).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn disk_is_pruned() {
        let d = tmp("prune");
        for k in 0..5 {
            std::fs::write(d.join(format!("{k}.png")), b"x").unwrap();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        prune_disk(&d, 3);
        let left: Vec<_> = std::fs::read_dir(&d).unwrap().flatten().collect();
        assert_eq!(left.len(), 3);
        assert!(!d.join("0.png").exists());
        let _ = std::fs::remove_dir_all(&d);
    }
}
