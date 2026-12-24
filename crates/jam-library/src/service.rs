//! Bibliothek im laufenden Programm: Einlesen im Hintergrund (mit Fortschritt, abbrechbar),
//! Überwachung der Musikordner, Statistik, Bewertungen und verzögertes Speichern.
//!
//! **Einlesen** ist inkrementell: Ordner durchlaufen (nur Größe und Änderungszeit), Titel
//! entfernen, deren Datei fehlt oder nicht mehr unter einem Musikordner liegt (ihre Statistik
//! bleibt verwaist erhalten), dann nur neue und geänderte Dateien lesen. Abbrechen behält das
//! bis dahin Gelesene; das nächste Einlesen macht dort weiter.
//!
//! **Übernahme** (H5e, Antwort 480): hat die Datenbank noch keine Bibliothek, aber es gibt
//! die bisherige `library.json`, steht die daraus gelesene Bibliothek sofort bereit; in die
//! Datenbank schreibt sie ein Hintergrund-Faden ([`Progress::importing`], Statuszeile
//! „Bibliothek wird übernommen …“). Die Marke `lib.created` kommt erst mit dem Abschluss;
//! bricht das Programm vorher ab, übernimmt der nächste Start erneut. Änderungen in der
//! Zwischenzeit haben eine neuere Generation und werden danach wie gewohnt geschrieben.
//! Ebenso im Hintergrund: der Neuaufbau des Suchindex nach der Migration auf Version 2.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::db::{write_atomic, Library, LoadError};
use crate::scan::{self, CoverCache};
use crate::sqlstore::LibraryDb;
use crate::watch::{Change, Watcher};

/// Mindestabstand zwischen zwei Speichervorgängen wegen Statistik ([`LibraryService::tick`]).
pub const SAVE_DELAY: Duration = Duration::from_secs(10);
/// Ruhezeit der Überwachung vor dem Einlesen geänderter Dateien.
pub const DEBOUNCE: Duration = Duration::from_millis(1000);

/// Name der Datei im Bibliotheksordner.
pub const LIBRARY_FILE: &str = "library.json";

/// Standardort (H5d): die gemeinsame Datenbank `$XDG_CONFIG_HOME/jamplayer/jamplayer.db`.
pub fn default_file() -> Option<PathBuf> {
    jam_store::paths::db_file()
}

/// Bisheriger Ort der JSON-Datei (Übernahme beim ersten Start):
/// `$XDG_DATA_HOME/jamplayer/library/library.json` (sonst
/// `~/.local/share/jamplayer/library/library.json`).
pub fn legacy_file() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_DATA_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            std::env::var_os("HOME")
                .filter(|v| !v.is_empty())
                .map(|h| PathBuf::from(h).join(".local/share"))
        })?;
    Some(base.join("jamplayer/library").join(LIBRARY_FILE))
}

/// Jetzt in Unix-Sekunden.
pub fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// Stand des Einlesens.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Progress {
    /// läuft gerade
    pub running: bool,
    /// Ordner werden noch durchsucht (Zahl der Dateien noch unbekannt)
    pub searching: bool,
    /// gelesene bzw. zu lesende Dateien
    pub done: usize,
    pub total: usize,
    /// zuletzt abgebrochen
    pub cancelled: bool,
    /// nicht lesbare Dateien im letzten Durchlauf
    pub errors: usize,
    /// H5e: die Bibliothek wird gerade in die Datenbank übernommen (Hintergrund)
    pub importing: bool,
}

struct Shared {
    lib: Mutex<Library>,
    /// Ort der Datei; `None` = nur im Speicher
    file: Option<PathBuf>,
    /// H5d: Verbindung zum Schreiben, wenn `file` eine Datenbank ist
    db: Option<Mutex<LibraryDb>>,
    /// Datei einer neueren Version: nicht überschreiben
    read_only: bool,
    roots: Mutex<Vec<PathBuf>>,
    progress: Mutex<Progress>,
    cancel: AtomicBool,
    /// Stand (Generation) der letzten Speicherung
    saved_gen: AtomicU64,
    last_save: Mutex<Instant>,
    /// Ein Einlesen zur Zeit
    scan_lock: Mutex<()>,
    /// H5e: Übernahme in die Datenbank läuft
    importing: AtomicBool,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Shared {
    fn save(&self) {
        let Some(file) = &self.file else {
            return;
        };
        if self.read_only {
            return;
        }
        if let Some(db) = &self.db {
            // H5d: nur die Änderungen, außerhalb der Sperre der Bibliothek. H5e: die Sperre
            // der Datenbank zuerst – ein zweites Speichern wartet, bis das erste fertig und
            // vermerkt ist (sonst schriebe es dieselben Zeilen, bei der Übernahme alle, noch
            // einmal)
            let db = lock(db);
            let pending = {
                let mut lib = lock(&self.lib);
                if !lib.is_dirty() && lib.change_log().is_empty() {
                    return;
                }
                lib.prune_pool();
                lib.pending()
            };
            let gen = pending.generation;
            match db.write(&pending) {
                Ok(()) => {
                    lock(&self.lib).mark_saved(gen);
                    self.saved_gen.store(gen, Ordering::Relaxed);
                }
                Err(e) => eprintln!("Bibliothek nicht gespeichert ({}): {e}", file.display()),
            }
            *lock(&self.last_save) = Instant::now();
            return;
        }
        let (text, gen) = {
            let lib = lock(&self.lib);
            if !lib.is_dirty() {
                return;
            }
            (lib.to_json(), lib.generation())
        };
        match write_atomic(file, &text) {
            Ok(()) => {
                lock(&self.lib).mark_saved(gen);
                self.saved_gen.store(gen, Ordering::Relaxed);
            }
            Err(e) => eprintln!("Bibliothek nicht gespeichert ({}): {e}", file.display()),
        }
        *lock(&self.last_save) = Instant::now();
    }

    fn under_roots(&self, p: &Path) -> bool {
        lock(&self.roots).iter().any(|r| p.starts_with(r))
    }

    /// Eine Datei lesen und übernehmen, falls neu oder geändert.
    fn index_one(&self, f: &scan::Found, covers: &mut CoverCache) -> Result<bool, ()> {
        if !lock(&self.lib).needs_update(&f.path, f.size, f.mtime_ns) {
            return Ok(false);
        }
        match scan::read_file(&f.path, covers) {
            Ok(s) => {
                lock(&self.lib).apply_scanned(s, unix_now());
                Ok(true)
            }
            Err(_) => Err(()),
        }
    }

    /// Vollständiges, inkrementelles Einlesen.
    fn full_scan(&self) {
        let _one = lock(&self.scan_lock);
        *lock(&self.progress) = Progress {
            running: true,
            searching: true,
            ..Progress::default()
        };
        let roots = lock(&self.roots).clone();
        let stop = || self.cancel.load(Ordering::Relaxed);
        let mut found = Vec::new();
        for r in &roots {
            found.extend(scan::walk(r, &stop));
        }
        if stop() {
            self.finish(true, 0);
            return;
        }
        let now = unix_now();
        let todo: Vec<scan::Found> = {
            let mut lib = lock(&self.lib);
            let present: std::collections::HashSet<&Path> =
                found.iter().map(|f| f.path.as_path()).collect();
            // nicht indexierte Einträge (W3) bleiben, solange die Datei da ist
            lib.remove_where(now, |t| {
                if t.unindexed {
                    return !t.path.exists();
                }
                !present.contains(t.path.as_path()) || !roots.iter().any(|r| t.path.starts_with(r))
            });
            lib.prune_orphans(now);
            found
                .iter()
                .filter(|f| lib.needs_update(&f.path, f.size, f.mtime_ns))
                .cloned()
                .collect()
        };
        {
            let mut p = lock(&self.progress);
            p.searching = false;
            p.total = todo.len();
        }
        let mut covers = CoverCache::default();
        let mut errors = 0;
        let mut last_save = Instant::now();
        for f in &todo {
            if stop() {
                self.finish(true, errors);
                return;
            }
            if self.index_one(f, &mut covers).is_err() {
                errors += 1;
            }
            lock(&self.progress).done += 1;
            // Zwischenstand sichern (großer erster Durchlauf)
            if last_save.elapsed() >= Duration::from_secs(30) {
                self.save();
                last_save = Instant::now();
            }
        }
        self.finish(false, errors);
    }

    fn finish(&self, cancelled: bool, errors: usize) {
        self.cancel.store(false, Ordering::Relaxed);
        {
            let mut p = lock(&self.progress);
            p.running = false;
            p.searching = false;
            p.cancelled = cancelled;
            p.errors = errors;
        }
        self.save();
    }

    /// Gemeldete Pfade der Überwachung abgleichen: zuerst Verschwundenes entfernen (damit
    /// Umbenennungen ihre Statistik mitnehmen), dann Neues und Geändertes lesen.
    fn update_paths(&self, paths: &BTreeSet<PathBuf>) {
        let now = unix_now();
        {
            let mut lib = lock(&self.lib);
            for p in paths {
                if !p.exists() && !lib.remove(p, now) {
                    lib.remove_under(p, now);
                }
            }
        }
        let mut covers = CoverCache::default();
        for p in paths {
            if !self.under_roots(p) {
                continue;
            }
            if p.is_dir() {
                for f in scan::walk(p, &|| false) {
                    let _ = self.index_one(&f, &mut covers);
                }
            } else if jam_core::track::is_audio(p) {
                if let Some(f) = scan::stat(p) {
                    let _ = self.index_one(&f, &mut covers);
                }
            } else if is_cover_name(p) {
                // Ordnerbild geändert: Titel des Ordners neu lesen
                let dir = p.parent().map(Path::to_path_buf).unwrap_or_default();
                let tracks: Vec<PathBuf> = lock(&self.lib)
                    .tracks()
                    .iter()
                    .filter(|t| t.path.parent() == Some(dir.as_path()))
                    .map(|t| t.path.clone())
                    .collect();
                for t in tracks {
                    if let Ok(s) = scan::read_file(&t, &mut covers) {
                        lock(&self.lib).apply_scanned(s, now);
                    }
                }
            }
        }
        self.save();
    }
}

fn is_cover_name(p: &Path) -> bool {
    let stem = p
        .file_stem()
        .and_then(|s| s.to_str())
        .map(str::to_ascii_lowercase);
    let ext = p
        .extension()
        .and_then(|s| s.to_str())
        .map(str::to_ascii_lowercase);
    matches!(
        stem.as_deref(),
        Some("cover" | "folder" | "front" | "album")
    ) && matches!(ext.as_deref(), Some("jpg" | "jpeg" | "png"))
}

/// Die Bibliothek mit Hintergrundarbeit. Beim `drop` (bzw. [`LibraryService::shutdown`])
/// enden Einlesen und Überwachung, Ungespeichertes wird geschrieben.
pub struct LibraryService {
    shared: Arc<Shared>,
    scanner: Mutex<Option<JoinHandle<()>>>,
    /// H5e: Übernahme in die Datenbank (Hintergrund)
    importer: Mutex<Option<JoinHandle<()>>>,
    watcher: Mutex<Option<Watcher>>,
    debounce: Duration,
}

impl LibraryService {
    /// Öffnet die Bibliothek aus `file` (`None` = nur im Speicher). Eine unlesbare Datei wird
    /// nicht überschrieben (nur im Speicher weiter); die Meldung kommt als zweiter Wert.
    pub fn open(file: Option<PathBuf>) -> (LibraryService, Option<String>) {
        Self::open_importing(file, None)
    }

    /// Wie [`LibraryService::open`]; H5d: ist `file` eine Datenbank ohne Bibliothek, wird
    /// `legacy` (`library.json` vom bisherigen Ort) übernommen – die Datei bleibt liegen.
    pub fn open_importing(
        file: Option<PathBuf>,
        legacy: Option<&Path>,
    ) -> (LibraryService, Option<String>) {
        let mut db = None;
        let (lib, read_only, warning) = match file.as_deref() {
            None => (Library::new(), false, None),
            Some(f) if jam_store::is_db(f) => match Self::open_db(f, legacy) {
                Ok((lib, writer)) => {
                    db = Some(Mutex::new(writer));
                    (lib, false, None)
                }
                Err(e) => {
                    let keep = matches!(e, LoadError::TooNew(_) | LoadError::Format(_));
                    (Library::new(), keep, Some(e.to_string()))
                }
            },
            Some(f) => match Library::load(f) {
                Ok(l) => (l, false, None),
                Err(e) => {
                    let keep = matches!(e, LoadError::TooNew(_) | LoadError::Format(_));
                    (Library::new(), keep, Some(e.to_string()))
                }
            },
        };
        let generation = lib.generation();
        let s = LibraryService {
            shared: Arc::new(Shared {
                lib: Mutex::new(lib),
                file,
                db,
                read_only,
                roots: Mutex::new(Vec::new()),
                progress: Mutex::new(Progress::default()),
                cancel: AtomicBool::new(false),
                saved_gen: AtomicU64::new(generation),
                last_save: Mutex::new(Instant::now()),
                scan_lock: Mutex::new(()),
                importing: AtomicBool::new(false),
            }),
            scanner: Mutex::new(None),
            importer: Mutex::new(None),
            watcher: Mutex::new(None),
            debounce: DEBOUNCE,
        };
        if s.shared.db.is_some() && lock(&s.shared.lib).change_log().is_all() {
            s.start_import();
        }
        (s, warning)
    }

    /// H5e: ganz geänderte Bibliothek (Übernahme, Neuaufbau) im Hintergrund schreiben.
    fn start_import(&self) {
        let sh = self.shared.clone();
        sh.importing.store(true, Ordering::Relaxed);
        let h = std::thread::Builder::new()
            .name("jam-library-import".into())
            .spawn(move || {
                if let Err(m) = jam_core::guard("Bibliothek übernehmen", || sh.save()) {
                    eprintln!("{m}");
                }
                sh.importing.store(false, Ordering::Relaxed);
            });
        match h {
            Ok(h) => *lock(&self.importer) = Some(h),
            Err(e) => {
                // ohne Faden: beim nächsten Speichern (spätestens beim Beenden)
                self.shared.importing.store(false, Ordering::Relaxed);
                eprintln!("Bibliothek: Übernahme im Hintergrund nicht möglich: {e}");
            }
        }
    }

    /// Läuft die Übernahme in die Datenbank noch?
    pub fn importing(&self) -> bool {
        self.shared.importing.load(Ordering::Relaxed)
    }

    /// Auf das Ende der Übernahme warten (Tests, Beenden).
    pub fn wait_import(&self) {
        let h = lock(&self.importer).take();
        if let Some(h) = h {
            let _ = h.join();
        }
    }

    /// Datenbank öffnen, ggf. `legacy` übernehmen, lesen; dazu eine Verbindung zum Schreiben.
    /// H5e: die Übernahme liest nur (≈ Startzeit mit JSON); geschrieben wird im Hintergrund.
    fn open_db(f: &Path, legacy: Option<&Path>) -> Result<(Library, LibraryDb), LoadError> {
        let mut writer = LibraryDb::open(f)?;
        if let Some(j) = legacy {
            match writer.pending_import(j) {
                Ok(Some(mut lib)) => {
                    eprintln!("Bibliothek wird übernommen aus {}", j.display());
                    lib.attach_index(crate::sqlstore::SearchIndex::open(f)?);
                    return Ok((lib, writer));
                }
                Ok(None) => {}
                // unlesbare alte Datei: nicht abbrechen, leer anfangen (Datei bleibt liegen)
                Err(e) => eprintln!("Bibliothek aus {} nicht übernommen: {e}", j.display()),
            }
        }
        let lib = LibraryDb::open(f)?.load()?;
        Ok((lib, writer))
    }

    /// Ruhezeit der Überwachung ändern (Tests).
    pub fn set_debounce(&mut self, d: Duration) {
        self.debounce = d;
    }

    /// Ort der Datei.
    pub fn file(&self) -> Option<&Path> {
        self.shared.file.as_deref()
    }

    /// Musikordner setzen: Überwachung neu, dann im Hintergrund einlesen.
    pub fn set_folders(&self, roots: Vec<PathBuf>) {
        // verschachtelte Ordner nur einmal (der äußere genügt)
        let mut roots: Vec<PathBuf> = roots;
        roots.sort();
        roots.dedup();
        let roots: Vec<PathBuf> = roots
            .iter()
            .filter(|r| !roots.iter().any(|o| o != *r && r.starts_with(o)))
            .cloned()
            .collect();
        *lock(&self.shared.roots) = roots.clone();
        // Überwachung neu
        let old = lock(&self.watcher).take();
        drop(old);
        if !roots.is_empty() {
            let weak = Arc::downgrade(&self.shared);
            match Watcher::start(roots, self.debounce, move |c| {
                let Some(sh) = weak.upgrade() else {
                    return;
                };
                // H2: Panik bei einer Änderung beendet die Überwachung nicht
                let r = jam_core::guard("Bibliothek aktualisieren", || match c {
                    Change::Paths(p) => sh.update_paths(&p),
                    Change::Rescan => sh.full_scan(),
                });
                if let Err(m) = r {
                    eprintln!("{m}");
                    lock(&sh.progress).running = false;
                }
            }) {
                Ok(w) => *lock(&self.watcher) = Some(w),
                Err(e) => eprintln!("Bibliothek: Überwachung nicht möglich: {e}"),
            }
        }
        self.rescan();
    }

    /// Musikordner.
    pub fn folders(&self) -> Vec<PathBuf> {
        lock(&self.shared.roots).clone()
    }

    /// Einlesen (neu) starten; ein laufendes wird abgebrochen.
    pub fn rescan(&self) {
        self.cancel();
        self.shared.cancel.store(false, Ordering::Relaxed);
        let sh = self.shared.clone();
        {
            let mut p = lock(&self.shared.progress);
            p.running = true;
            p.searching = true;
        }
        // H2: Panik beim Einlesen beendet nur den Lauf (Fortschritt zurückgesetzt), nicht
        // das Programm; Sperren werden über `lock` auch vergiftet weiter benutzt.
        let h = std::thread::Builder::new()
            .name("jam-library-scan".into())
            .spawn(move || {
                if let Err(m) = jam_core::guard("Bibliothek einlesen", || sh.full_scan()) {
                    eprintln!("{m}");
                    let mut p = lock(&sh.progress);
                    p.running = false;
                    p.searching = false;
                }
            });
        match h {
            Ok(h) => *lock(&self.scanner) = Some(h),
            Err(e) => {
                lock(&self.shared.progress).running = false;
                eprintln!("Bibliothek: Einlesen nicht möglich: {e}");
            }
        }
    }

    /// Laufendes Einlesen abbrechen und auf sein Ende warten.
    pub fn cancel(&self) {
        let h = lock(&self.scanner).take();
        if let Some(h) = h {
            self.shared.cancel.store(true, Ordering::Relaxed);
            let _ = h.join();
        }
    }

    /// Abbrechen ohne zu warten (Knopf im Dialog).
    pub fn request_cancel(&self) {
        if lock(&self.shared.progress).running {
            self.shared.cancel.store(true, Ordering::Relaxed);
        }
    }

    /// Stand des Einlesens.
    pub fn progress(&self) -> Progress {
        Progress {
            importing: self.importing(),
            ..lock(&self.shared.progress).clone()
        }
    }

    /// Bis das laufende Einlesen fertig ist (höchstens `timeout`); `true`, wenn fertig.
    pub fn wait_idle(&self, timeout: Duration) -> bool {
        let start = Instant::now();
        while self.progress().running {
            if start.elapsed() > timeout {
                return false;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let h = lock(&self.scanner).take();
        if let Some(h) = h {
            let _ = h.join();
        }
        true
    }

    /// Lesender Zugriff (Abfragen).
    pub fn read<R>(&self, f: impl FnOnce(&Library) -> R) -> R {
        f(&lock(&self.shared.lib))
    }

    /// Ändernder Zugriff (Tests, Werkzeuge).
    pub fn write<R>(&self, f: impl FnOnce(&mut Library) -> R) -> R {
        f(&mut lock(&self.shared.lib))
    }

    /// Titel aus der Bibliothek entfernen (nicht von der Platte, W2) und speichern; Zahl der
    /// entfernten.
    pub fn exclude(&self, paths: &[PathBuf]) -> usize {
        let n = lock(&self.shared.lib).exclude(paths, unix_now());
        self.save();
        n
    }

    /// Ordner wieder aufnehmen: dort entfernte Titel zulassen und neu einlesen.
    pub fn include_folder(&self, dir: &Path) {
        if lock(&self.shared.lib).include_under(dir) {
            self.rescan();
        }
    }

    /// Eine gezählte Wiedergabe.
    pub fn record_play(&self, path: &Path) -> bool {
        lock(&self.shared.lib).record_play(path, unix_now())
    }

    /// Bewertung der Datei (`None`, wenn nicht in der Bibliothek).
    pub fn rating(&self, path: &Path) -> Option<u8> {
        lock(&self.shared.lib).rating(path)
    }

    /// Bewertung setzen; mit `write_tags` auch in die Datei (Fehler als Text; die Bewertung
    /// in der Bibliothek gilt trotzdem). Eine Datei außerhalb der Bibliothek wird als „nicht
    /// indexiert“ aufgenommen (W3); ist sie nicht lesbar, kommt ein Fehler.
    pub fn set_rating(&self, path: &Path, stars: u8, write_tags: bool) -> Result<bool, String> {
        if !lock(&self.shared.lib).set_rating(path, stars) {
            // außerhalb der Musikordner: als „nicht indexiert“ aufnehmen (W3)
            let s = scan::read_file(path, &mut CoverCache::default()).map_err(|e| e.to_string())?;
            let mut lib = lock(&self.shared.lib);
            lib.add_unindexed(s, unix_now());
            if !lib.set_rating(path, stars) {
                return Ok(false);
            }
        }
        if write_tags {
            jam_tags::rating::write_rating(path, None, stars).map_err(|e| e.to_string())?;
            if let Some(f) = scan::stat(path) {
                lock(&self.shared.lib).set_stamp(path, f.size, f.mtime_ns);
            }
        }
        Ok(true)
    }

    /// Regelmäßig aufrufen: speichert Statistik-Änderungen höchstens alle [`SAVE_DELAY`].
    pub fn tick(&self) {
        let gen = lock(&self.shared.lib).generation();
        if gen != self.shared.saved_gen.load(Ordering::Relaxed)
            && lock(&self.shared.last_save).elapsed() >= SAVE_DELAY
            && !self.progress().running
        {
            self.save();
        }
    }

    /// Sofort speichern (wenn etwas geändert ist). H5e: während der Übernahme nicht – das
    /// würde den Aufrufer (Oberfläche) bis zu ihrem Ende aufhalten; die Änderungen schreibt
    /// danach [`LibraryService::tick`] bzw. das Beenden.
    pub fn save(&self) {
        if !self.importing() {
            self.shared.save();
        }
    }

    /// Einlesen und Überwachung beenden, speichern.
    pub fn shutdown(&self) {
        self.shared.cancel.store(true, Ordering::Relaxed);
        self.cancel();
        // H5e: eine laufende Übernahme zu Ende schreiben
        self.wait_import();
        let w = lock(&self.watcher).take();
        drop(w);
        self.shared.save();
    }
}

impl Drop for LibraryService {
    fn drop(&mut self) {
        self.shutdown();
    }
}
