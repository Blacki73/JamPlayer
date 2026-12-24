//! Datenbank der Bibliothek (W1, Rückfrage 219): alle Titel im Speicher, gespeichert als eine
//! JSON-Datei mit Formatkennung und Schemaversion.
//!
//! - **Datei:** `{"format": "jamplayer-library", "version": 1, "next_id": …, "tracks": […],
//!   "orphans": […]}`; geschrieben über eine Zwischendatei und Umbenennen (nie halb).
//! - **Migration:** Schritt k hebt Version k + 1 auf k + 2 ([`MIGRATIONS`]). Ältere Dateien
//!   werden beim Laden angehoben, die alte Datei bleibt als `library.json.v<N>.bak`. Eine
//!   neuere Version als bekannt wird nicht überschrieben ([`LoadError::TooNew`]).
//! - **Verwaiste Statistik:** Verschwindet eine Datei, bleibt ihre Statistik (mit Kennung des
//!   Inhalts) [`ORPHAN_DAYS`] Tage lang aufbewahrt. Taucht eine Datei mit gleicher Kennung und
//!   Größe auf (umbenannt, verschoben, Ordner wieder aufgenommen), bekommt sie die Statistik
//!   zurück (Rückfrage 220).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::intern::{with_pool, Interner};
use crate::model::{path_serde, Scanned, Stats, Track, TrackId};

/// Kennung des Dateiformats.
pub const FORMAT_NAME: &str = "jamplayer-library";
/// Aktuelle Schemaversion.
pub const SCHEMA_VERSION: u32 = 1;
/// Aufbewahrung verwaister Statistik in Tagen.
pub const ORPHAN_DAYS: i64 = 90;

/// Ein Migrationsschritt (ändert das JSON-Dokument an Ort und Stelle).
pub type Step = fn(&mut Value) -> Result<(), String>;

/// Schritte: Eintrag k hebt Version k + 1 auf k + 2. Bisher gibt es nur Version 1.
pub const MIGRATIONS: &[Step] = &[];

const _: () = assert!(MIGRATIONS.len() as u32 + 1 == SCHEMA_VERSION);

/// Fehler beim Laden.
#[derive(Debug)]
pub enum LoadError {
    Io(std::io::Error),
    /// Kein gültiges Dokument (Text des Fehlers).
    Format(String),
    /// Datei einer neueren JamPlayer-Version (Version der Datei).
    TooNew(u32),
}

impl From<jam_store::Error> for LoadError {
    fn from(e: jam_store::Error) -> Self {
        match e {
            jam_store::Error::TooNew(v) => LoadError::TooNew(v),
            jam_store::Error::Io(e) => LoadError::Io(e),
            jam_store::Error::Sql(e) => LoadError::Format(e.to_string()),
        }
    }
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoadError::Io(e) => write!(f, "{e}"),
            LoadError::Format(e) => write!(f, "ungültige Bibliotheksdatei: {e}"),
            LoadError::TooNew(v) => write!(
                f,
                "Bibliotheksdatei Version {v} ist neuer als unterstützt ({SCHEMA_VERSION})"
            ),
        }
    }
}

impl std::error::Error for LoadError {}

/// Hebt `doc` mit `steps` auf Version `target`; liefert die Version vorher.
pub fn migrate(doc: &mut Value, steps: &[Step], target: u32) -> Result<u32, LoadError> {
    let obj = doc
        .as_object()
        .ok_or_else(|| LoadError::Format("kein Objekt".into()))?;
    if obj.get("format").and_then(Value::as_str) != Some(FORMAT_NAME) {
        return Err(LoadError::Format("Formatkennung fehlt".into()));
    }
    let from = obj
        .get("version")
        .and_then(Value::as_u64)
        .ok_or_else(|| LoadError::Format("Version fehlt".into()))? as u32;
    if from == 0 {
        return Err(LoadError::Format("Version 0".into()));
    }
    if from > target {
        return Err(LoadError::TooNew(from));
    }
    for v in from..target {
        let step = steps
            .get(v as usize - 1)
            .ok_or_else(|| LoadError::Format(format!("kein Schritt von Version {v}")))?;
        step(doc).map_err(LoadError::Format)?;
        doc["version"] = Value::from(v + 1);
    }
    Ok(from)
}

/// Aus der Bibliothek entfernte Datei, die beim Einlesen übergangen wird (W2: „Entfernen“
/// löscht nicht von der Platte).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Excluded {
    #[serde(with = "path_serde")]
    path: PathBuf,
}

/// Statistik einer verschwundenen Datei.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Orphan {
    pub fingerprint: u64,
    pub size: u64,
    pub stats: Stats,
    /// Entfernt am (Unix-Sekunden).
    pub removed: i64,
    /// Bisheriger Ort (nur zur Auskunft).
    #[serde(with = "path_serde")]
    pub path: PathBuf,
}

#[derive(Serialize, Deserialize)]
struct Document {
    format: String,
    version: u32,
    next_id: TrackId,
    tracks: Vec<Track>,
    #[serde(default)]
    orphans: Vec<Orphan>,
    #[serde(default)]
    excluded: Vec<Excluded>,
}

/// Die Bibliothek im Speicher.
#[derive(Debug, Clone, Default)]
pub struct Library {
    tracks: Vec<Track>,
    by_path: HashMap<PathBuf, usize>,
    /// H5d: Kennung → Stelle in `tracks`
    by_id: HashMap<TrackId, usize>,
    orphans: Vec<Orphan>,
    /// Aus der Bibliothek entfernte Dateien (W2).
    excluded: HashSet<PathBuf>,
    next_id: TrackId,
    dirty: bool,
    generation: u64,
    /// Geteilte Zeichenketten der Titel (X1).
    pool: Interner,
    /// H5d: Änderungen seit dem letzten Speichern in die Datenbank (Generation der Änderung)
    pub(crate) changes: crate::sqlstore::ChangeLog,
    /// H5d: Suchindex der Datenbank (FTS5), wenn die Bibliothek aus einer Datenbank stammt
    pub(crate) index: Option<crate::sqlstore::SearchIndex>,
}

impl Library {
    pub fn new() -> Library {
        Library {
            next_id: 1,
            ..Library::default()
        }
    }

    /// Zahl der Titel.
    pub fn len(&self) -> usize {
        self.tracks.iter().filter(|t| !t.unindexed).count()
    }

    /// Anzahl aller Einträge, auch der nicht indexierten (W3).
    pub fn len_all(&self) -> usize {
        self.tracks.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tracks.is_empty()
    }

    /// Alle Titel (ungeordnet).
    pub fn tracks(&self) -> &[Track] {
        &self.tracks
    }

    /// Verwaiste Statistik.
    pub fn orphans(&self) -> &[Orphan] {
        &self.orphans
    }

    /// Titel der Datei `path`.
    pub fn get(&self, path: &Path) -> Option<&Track> {
        self.by_path.get(path).map(|&k| &self.tracks[k])
    }

    /// Stelle des Titels `id` in [`Library::tracks`].
    pub(crate) fn position_of(&self, id: TrackId) -> Option<usize> {
        self.by_id.get(&id).copied()
    }

    /// Titel mit Kennung `id`.
    pub fn by_id(&self, id: TrackId) -> Option<&Track> {
        self.by_id.get(&id).map(|&k| &self.tracks[k])
    }

    /// Ungespeicherte Änderungen?
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Zähler, der sich bei jeder Änderung erhöht (für Anzeigen).
    pub fn generation(&self) -> u64 {
        self.generation
    }

    fn touch(&mut self) {
        self.dirty = true;
        self.generation += 1;
    }

    /// Titel `id` geändert (H5d: beim nächsten Speichern schreiben).
    fn touch_track(&mut self, id: TrackId) {
        self.touch();
        self.changes.track(id, self.generation);
    }

    fn touch_orphans(&mut self) {
        self.touch();
        self.changes.orphans_changed(self.generation);
    }

    fn touch_excluded(&mut self) {
        self.touch();
        self.changes.excluded_changed(self.generation);
    }

    /// Titel anhängen (Nachschlagetabellen mit).
    fn push_track(&mut self, t: Track) {
        let k = self.tracks.len();
        self.by_path.insert(t.path.clone(), k);
        self.by_id.insert(t.id, k);
        self.tracks.push(t);
    }

    /// Muss die Datei (neu) gelesen werden?
    pub fn needs_update(&self, path: &Path, size: u64, mtime_ns: i64) -> bool {
        !self.excluded.contains(path)
            && self
                .get(path)
                .is_none_or(|t| t.unindexed || t.size != size || t.mtime_ns != mtime_ns)
    }

    /// Titel aus der Bibliothek entfernen, ohne die Dateien anzurühren (W2); spätere
    /// Durchläufe übergehen sie, bis ihr Ordner wieder aufgenommen wird
    /// ([`Library::include_under`]). Liefert die Zahl der entfernten Titel.
    pub fn exclude(&mut self, paths: &[PathBuf], now: i64) -> usize {
        let mut n = 0;
        for p in paths {
            n += usize::from(self.remove(p, now));
            self.excluded.insert(p.clone());
        }
        self.touch_excluded();
        n
    }

    /// Ist die Datei aus der Bibliothek entfernt worden?
    pub fn is_excluded(&self, path: &Path) -> bool {
        self.excluded.contains(path)
    }

    /// Entfernte Dateien unter `dir` wieder zulassen (Ordner erneut aufgenommen); `true`, wenn
    /// es welche gab.
    pub fn include_under(&mut self, dir: &Path) -> bool {
        let before = self.excluded.len();
        self.excluded.retain(|p| !p.starts_with(dir));
        let changed = self.excluded.len() != before;
        if changed {
            self.touch_excluded();
        }
        changed
    }

    /// Eingelesene Datei übernehmen: neu anlegen (Statistik ggf. aus [`Orphan`]) oder
    /// aktualisieren (Statistik bleibt). `now` = Unix-Sekunden. Testschnittstelle: legt
    /// Einträge auch ohne Datei an.
    pub fn apply_scanned(&mut self, s: Scanned, now: i64) -> TrackId {
        if let Some(&k) = self.by_path.get(&s.path) {
            let t = &mut self.tracks[k];
            t.size = s.size;
            t.mtime_ns = s.mtime_ns;
            t.fingerprint = s.fingerprint;
            t.format = s.format;
            t.duration_ms = s.duration_ms;
            t.tags = s.tags;
            t.cover = s.cover;
            // in einem Musikordner gefunden: jetzt indexiert
            t.unindexed = false;
            // Bewertung aus dem Tag nur, solange die Bibliothek keine hat (Antwort 221)
            if t.stats.rating == 0 {
                t.stats.rating = s.rating.min(5);
            }
            t.rekey(&mut self.pool);
            let id = t.id;
            self.touch_track(id);
            return id;
        }
        let mut stats = match self
            .orphans
            .iter()
            .position(|o| o.fingerprint == s.fingerprint && o.size == s.size)
        {
            Some(k) => {
                let st = self.orphans.swap_remove(k).stats;
                self.touch_orphans();
                st
            }
            None => Stats {
                added: now,
                ..Stats::default()
            },
        };
        if stats.rating == 0 {
            stats.rating = s.rating.min(5);
        }
        let id = self.next_id;
        self.next_id += 1;
        let mut t = Track {
            id,
            path: s.path,
            size: s.size,
            mtime_ns: s.mtime_ns,
            fingerprint: s.fingerprint,
            format: s.format,
            duration_ms: s.duration_ms,
            tags: s.tags,
            cover: s.cover,
            stats,
            unindexed: false,
            keys: Default::default(),
        };
        t.rekey(&mut self.pool);
        self.push_track(t);
        self.touch();
        self.changes.added(id, self.generation);
        id
    }

    /// Datei außerhalb der Musikordner aufnehmen, nur für ihre Bewertung („nicht indexiert“,
    /// W3). Ist sie schon in der Bibliothek, bleibt alles, wie es ist.
    pub fn add_unindexed(&mut self, s: Scanned, now: i64) -> TrackId {
        if let Some(t) = self.get(&s.path) {
            return t.id;
        }
        let id = self.apply_scanned(s, now);
        if let Some(&k) = self.by_id.get(&id) {
            self.tracks[k].unindexed = true;
            self.touch_track(id);
        }
        id
    }

    /// Titel der Datei `path` entfernen; die Statistik bleibt als [`Orphan`].
    pub fn remove(&mut self, path: &Path, now: i64) -> bool {
        let Some(k) = self.by_path.remove(path) else {
            return false;
        };
        let t = self.tracks.swap_remove(k);
        self.by_id.remove(&t.id);
        if k < self.tracks.len() {
            let moved = self.tracks[k].path.clone();
            let moved_id = self.tracks[k].id;
            self.by_path.insert(moved, k);
            self.by_id.insert(moved_id, k);
        }
        let id = t.id;
        self.orphans.push(Orphan {
            fingerprint: t.fingerprint,
            size: t.size,
            stats: t.stats,
            removed: now,
            path: t.path,
        });
        self.touch_orphans();
        self.changes.removed(id, self.generation);
        true
    }

    /// Alle Titel entfernen, für die `gone` gilt; liefert ihre Zahl.
    pub fn remove_where(&mut self, now: i64, gone: impl Fn(&Track) -> bool) -> usize {
        let paths: Vec<PathBuf> = self
            .tracks
            .iter()
            .filter(|t| gone(t))
            .map(|t| t.path.clone())
            .collect();
        for p in &paths {
            self.remove(p, now);
        }
        if !paths.is_empty() {
            self.pool.prune();
        }
        paths.len()
    }

    /// Alle Titel unter dem Ordner `dir` entfernen.
    pub fn remove_under(&mut self, dir: &Path, now: i64) -> usize {
        self.remove_where(now, |t| t.path.starts_with(dir))
    }

    /// Verwaiste Statistik älter als [`ORPHAN_DAYS`] verwerfen.
    pub fn prune_orphans(&mut self, now: i64) {
        self.pool.prune();
        let before = self.orphans.len();
        self.orphans
            .retain(|o| now - o.removed <= ORPHAN_DAYS * 86_400);
        if self.orphans.len() != before {
            self.touch_orphans();
        }
    }

    fn stats_mut(&mut self, path: &Path) -> Option<&mut Stats> {
        let k = *self.by_path.get(path)?;
        let id = self.tracks[k].id;
        self.touch_track(id);
        Some(&mut self.tracks[k].stats)
    }

    /// Eine gezählte Wiedergabe von `path` zur Zeit `now`; `false`, wenn die Datei nicht in
    /// der Bibliothek ist (auch nicht indexierte Einträge zählen nicht, Antwort 221 (b)).
    pub fn record_play(&mut self, path: &Path, now: i64) -> bool {
        if self.get(path).is_none_or(|t| t.unindexed) {
            return false;
        }
        let Some(s) = self.stats_mut(path) else {
            return false;
        };
        s.play_count = s.play_count.saturating_add(1);
        s.last_played = Some(now);
        true
    }

    /// Bewertung 0–5 setzen; `false`, wenn die Datei nicht in der Bibliothek ist.
    pub fn set_rating(&mut self, path: &Path, stars: u8) -> bool {
        let Some(s) = self.stats_mut(path) else {
            return false;
        };
        s.rating = stars.min(5);
        true
    }

    /// Bewertung der Datei (`None`, wenn nicht in der Bibliothek; 0 = keine Bewertung).
    pub fn rating(&self, path: &Path) -> Option<u8> {
        self.get(path).map(|t| t.stats.rating)
    }

    /// Stand der Datei nach dem Schreiben eines Tags übernehmen (ohne neu zu lesen).
    pub fn set_stamp(&mut self, path: &Path, size: u64, mtime_ns: i64) {
        if let Some(&k) = self.by_path.get(path) {
            self.tracks[k].size = size;
            self.tracks[k].mtime_ns = mtime_ns;
            let id = self.tracks[k].id;
            self.touch_track(id);
        }
    }

    /// Als JSON-Dokument.
    pub fn to_json(&self) -> String {
        #[derive(Serialize)]
        struct DocRef<'a> {
            format: &'a str,
            version: u32,
            next_id: TrackId,
            tracks: &'a [&'a Track],
            orphans: &'a [Orphan],
            #[serde(skip_serializing_if = "Vec::is_empty")]
            excluded: Vec<Excluded>,
        }
        let mut tracks: Vec<&Track> = self.tracks.iter().collect();
        tracks.sort_by_key(|t| t.id);
        serde_json::to_string(&DocRef {
            format: FORMAT_NAME,
            version: SCHEMA_VERSION,
            next_id: self.next_id,
            tracks: &tracks,
            orphans: &self.orphans,
            excluded: {
                let mut v: Vec<Excluded> = self
                    .excluded
                    .iter()
                    .map(|p| Excluded { path: p.clone() })
                    .collect();
                v.sort_by(|a, b| a.path.cmp(&b.path));
                v
            },
        })
        .unwrap_or_default()
    }

    /// Aus einem JSON-Dokument (ältere Versionen werden angehoben). Liefert die Bibliothek und
    /// die Version der Datei.
    pub fn from_json(text: &str) -> Result<(Library, u32), LoadError> {
        Self::from_json_with(text, MIGRATIONS, SCHEMA_VERSION)
    }

    pub(crate) fn from_json_with(
        text: &str,
        steps: &[Step],
        target: u32,
    ) -> Result<(Library, u32), LoadError> {
        // aktuelle Version: direkt in die Datensätze (ohne JSON-Baum)
        if let Some(r) = Self::read_current(|| serde_json::from_str::<Document>(text), target) {
            return r;
        }
        let mut doc: Value =
            serde_json::from_str(text).map_err(|e| LoadError::Format(e.to_string()))?;
        let from = migrate(&mut doc, steps, target)?;
        let (d, pool) = with_pool(Interner::default(), || {
            serde_json::from_value::<Document>(doc)
        });
        let d = d.map_err(|e| LoadError::Format(e.to_string()))?;
        Ok((Self::from_document(d, pool, from != target), from))
    }

    /// Dokument der Version `target` direkt lesen (`read`, Werte beim Lesen geteilt).
    /// `None`, wenn es nicht passt (andere Version, Fehler): dann der Weg über den JSON-Baum
    /// mit Migration und genauer Fehlermeldung.
    fn read_current(
        read: impl FnOnce() -> serde_json::Result<Document>,
        target: u32,
    ) -> Option<Result<(Library, u32), LoadError>> {
        let (d, pool) = with_pool(Interner::default(), read);
        let d = d.ok()?;
        if d.format != FORMAT_NAME || d.version != target {
            return None;
        }
        Some(Ok((Self::from_document(d, pool, false), target)))
    }

    fn from_document(d: Document, pool: Interner, dirty: bool) -> Library {
        let mut lib = Library::new();
        lib.pool = pool;
        lib.orphans = d.orphans;
        lib.excluded = d.excluded.into_iter().map(|e| e.path).collect();
        lib.tracks.reserve_exact(d.tracks.len());
        lib.by_path.reserve(d.tracks.len());
        lib.by_id.reserve(d.tracks.len());
        for mut t in d.tracks {
            if lib.by_path.contains_key(&t.path) || lib.by_id.contains_key(&t.id) {
                continue;
            }
            t.rekey(&mut lib.pool);
            lib.next_id = lib.next_id.max(t.id + 1);
            lib.push_track(t);
        }
        lib.next_id = lib.next_id.max(d.next_id);
        lib.dirty = dirty;
        // H5d: aus JSON gelesen – in eine Datenbank ganz schreiben
        lib.changes.all_changed(lib.generation);
        lib
    }

    /// Aus Datenbankzeilen (H5d, [`crate::sqlstore`]): Titel, Waisen, Ausnahmen, nächste
    /// Kennung. Nichts ist geändert.
    pub(crate) fn from_rows(
        tracks: Vec<Track>,
        orphans: Vec<Orphan>,
        excluded: HashSet<PathBuf>,
        next_id: TrackId,
        pool: Interner,
    ) -> Library {
        let mut lib = Library::new();
        lib.pool = pool;
        lib.orphans = orphans;
        lib.excluded = excluded;
        lib.tracks.reserve_exact(tracks.len());
        lib.by_path.reserve(tracks.len());
        lib.by_id.reserve(tracks.len());
        for mut t in tracks {
            if lib.by_path.contains_key(&t.path) {
                continue;
            }
            t.rekey(&mut lib.pool);
            lib.next_id = lib.next_id.max(t.id + 1);
            lib.push_track(t);
        }
        lib.next_id = lib.next_id.max(next_id);
        lib
    }

    /// Ausnahmen (aus der Bibliothek entfernte Dateien), sortiert.
    pub(crate) fn excluded_sorted(&self) -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = self.excluded.iter().cloned().collect();
        v.sort();
        v
    }

    /// Nächste freie Kennung.
    pub(crate) fn next_id(&self) -> TrackId {
        self.next_id
    }

    /// Geteilte Zeichenketten aufräumen (vor dem Speichern).
    pub(crate) fn prune_pool(&mut self) {
        self.pool.prune();
    }

    /// Geteilte Zeichenketten (für Tests und Messungen).
    pub fn interned(&self) -> usize {
        self.pool.len()
    }

    /// Datei lesen; ohne Datei eine leere Bibliothek. Eine ältere Version wird angehoben und
    /// die alte Datei als `<name>.v<N>.bak` aufbewahrt. H5d: Endung `.db` → Datenbank
    /// ([`crate::sqlstore`]).
    pub fn load(path: &Path) -> Result<Library, LoadError> {
        if jam_store::is_db(path) {
            return crate::sqlstore::LibraryDb::open(path)
                .and_then(|db| db.load())
                .map_err(LoadError::from);
        }
        // aktuelle Version als Strom (X1: keine ganze Datei und kein JSON-Baum im Speicher)
        match std::fs::File::open(path) {
            Ok(f) => {
                let reader = std::io::BufReader::with_capacity(1 << 16, f);
                if let Some(r) = Self::read_current(
                    || serde_json::from_reader::<_, Document>(reader),
                    SCHEMA_VERSION,
                ) {
                    return r.map(|(lib, _)| lib);
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Library::new()),
            Err(e) => return Err(LoadError::Io(e)),
        }
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Library::new()),
            Err(e) => return Err(LoadError::Io(e)),
        };
        let (lib, from) = Self::from_json(&text)?;
        if from < SCHEMA_VERSION {
            let mut bak = path.as_os_str().to_owned();
            bak.push(format!(".v{from}.bak"));
            std::fs::copy(path, PathBuf::from(bak)).map_err(LoadError::Io)?;
        }
        Ok(lib)
    }

    /// Schreibt die Datei (Ordner anlegen, Zwischendatei, Umbenennen). H5d: Endung `.db` →
    /// nur die Änderungen in die Datenbank.
    pub fn save(&mut self, path: &Path) -> std::io::Result<()> {
        if jam_store::is_db(path) {
            let db = crate::sqlstore::LibraryDb::open(path).map_err(std::io::Error::other)?;
            return db.save(self).map_err(std::io::Error::other);
        }
        self.pool.prune();
        let text = self.to_json();
        write_atomic(path, &text)?;
        self.dirty = false;
        Ok(())
    }

    /// Als gespeichert markieren (nach [`write_atomic`] bzw. dem Schreiben der Änderungen
    /// außerhalb einer Sperre): Änderungen bis `generation` sind geschrieben.
    pub fn mark_saved(&mut self, generation: u64) {
        if self.generation == generation {
            self.dirty = false;
        }
        self.changes.saved(generation);
    }
}

/// `text` sicher nach `path` schreiben (Zwischendatei, `fsync`, Umbenennen).
pub fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Tags;

    fn scanned(path: &str, fp: u64) -> Scanned {
        Scanned {
            path: PathBuf::from(path),
            size: 1000 + fp,
            mtime_ns: 5,
            fingerprint: fp,
            format: Some("MP3".into()),
            duration_ms: Some(180_000),
            tags: Tags {
                title: format!("Titel {fp}"),
                artist: "Interpret".into(),
                ..Tags::default()
            },
            cover: Default::default(),
            rating: 0,
        }
    }

    /// X1: gleiche Werte teilen sich die Zeichenkette (auch nach dem Laden); ändert sich der
    /// Wert eines Titels, behält der andere seinen; ungenutzte Werte fallen weg.
    #[test]
    fn interned_values_shared_and_changed() {
        use crate::intern::Sym;
        let mut lib = Library::new();
        lib.apply_scanned(scanned("/m/x/a.mp3", 1), 1);
        lib.apply_scanned(scanned("/m/y/b.mp3", 2), 1);
        let get = |l: &Library, p: &str| l.get(Path::new(p)).unwrap().clone();
        let (a, b) = (get(&lib, "/m/x/a.mp3"), get(&lib, "/m/y/b.mp3"));
        assert!(
            Sym::ptr_eq(&a.tags.artist, &b.tags.artist),
            "Interpret geteilt"
        );
        assert!(Sym::ptr_eq(
            a.format.as_ref().unwrap(),
            b.format.as_ref().unwrap()
        ));
        assert!(Sym::ptr_eq(&a.keys.artist, &b.keys.artist));
        assert_eq!(a.keys.artist, "interpret");
        // Änderung eines Werts: nur dieser Titel
        let mut s = scanned("/m/y/b.mp3", 2);
        s.tags.artist = "Andere".into();
        lib.apply_scanned(s, 2);
        let (a, b) = (get(&lib, "/m/x/a.mp3"), get(&lib, "/m/y/b.mp3"));
        assert_eq!(
            (a.tags.artist.as_str(), b.tags.artist.as_str()),
            ("Interpret", "Andere")
        );
        assert_eq!(b.keys.artist, "andere");
        assert_eq!(
            lib.query(&crate::Filter::text("ander"), &[]).len(),
            1,
            "Suche über den neuen Wert"
        );
        drop((a, b));
        // Speichern/Laden: gleich viele geteilte Werte; neue Titel teilen mit den geladenen
        let json = lib.to_json();
        let (mut back, _) = Library::from_json(&json).unwrap();
        assert_eq!(back.to_json(), json);
        back.apply_scanned(scanned("/m/z/c.mp3", 3), 3);
        let (a, c) = (get(&back, "/m/x/a.mp3"), get(&back, "/m/z/c.mp3"));
        assert!(
            Sym::ptr_eq(&a.tags.artist, &c.tags.artist),
            "nach dem Laden geteilt"
        );
        drop((a, c));
        // ungenutzt: „Andere“ verschwindet mit seinem Titel
        let with_other = back.interned();
        back.remove_where(9, |t| t.path == Path::new("/m/y/b.mp3"));
        assert!(back.interned() < with_other, "ungenutzte Werte entfernt");
        assert!(back.tracks().iter().all(|t| t.tags.artist == "Interpret"));
    }

    /// X1: `load` liest die Datei als Strom und ergibt dasselbe wie `from_json`.
    #[test]
    fn stream_load_equals_text_load() {
        let dir = std::env::temp_dir().join(format!("jam-lib-stream-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("library.json");
        let mut lib = Library::new();
        for k in 0..50 {
            lib.apply_scanned(scanned(&format!("/m/{}/t{k}.mp3", k % 3), k), k as i64);
        }
        lib.set_rating(Path::new("/m/1/t4.mp3"), 4);
        lib.save(&file).unwrap();
        let a = Library::load(&file).unwrap();
        let (b, _) = Library::from_json(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(a.tracks(), b.tracks());
        assert_eq!(a.to_json(), lib.to_json());
        assert!(!a.is_dirty());
        // beschädigte Datei: Fehler wie bisher
        std::fs::write(&file, "{kaputt").unwrap();
        assert!(matches!(Library::load(&file), Err(LoadError::Format(_))));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn excluded_stay_out_until_folder_added() {
        let mut lib = Library::new();
        lib.apply_scanned(scanned("/m/x/a.mp3", 1), 1);
        lib.apply_scanned(scanned("/m/x/b.mp3", 2), 1);
        assert_eq!(lib.exclude(&[PathBuf::from("/m/x/a.mp3")], 5), 1);
        assert_eq!(lib.len(), 1);
        assert!(!lib.needs_update(Path::new("/m/x/a.mp3"), 1001, 5));
        // gespeichert und wieder geladen
        let (back, _) = Library::from_json(&lib.to_json()).unwrap();
        assert!(back.is_excluded(Path::new("/m/x/a.mp3")));
        let mut back = back;
        assert!(back.include_under(Path::new("/m/x")));
        assert!(back.needs_update(Path::new("/m/x/a.mp3"), 1001, 5));
    }

    #[test]
    fn unindexed_entries_keep_rating_but_stay_hidden() {
        let mut lib = Library::new();
        lib.apply_scanned(scanned("/m/a.flac", 1), 10);
        lib.add_unindexed(scanned("/anderswo/b.flac", 2), 10);
        assert_eq!(lib.len(), 1);
        assert_eq!(lib.len_all(), 2);
        assert!(lib.set_rating(Path::new("/anderswo/b.flac"), 3));
        assert_eq!(lib.rating(Path::new("/anderswo/b.flac")), Some(3));
        // Wiedergaben zählen nicht
        assert!(!lib.record_play(Path::new("/anderswo/b.flac"), 20));
        // nicht in Abfragen und Gruppen
        let all = lib.query(&crate::query::Filter::default(), &[]);
        assert_eq!(all.len(), 1);
        // gespeichert und wieder geladen
        let json = lib.to_json();
        assert!(json.contains("\"unindexed\":true"), "{json}");
        let (back, _) = Library::from_json(&json).unwrap();
        assert!(back.get(Path::new("/anderswo/b.flac")).unwrap().unindexed);
        assert_eq!(back.len(), 1);
        // in einem Musikordner gefunden: indexiert, Bewertung bleibt
        assert!(lib.needs_update(Path::new("/anderswo/b.flac"), 0, 0));
        let mut s = scanned("/anderswo/b.flac", 2);
        s.size = lib.get(Path::new("/anderswo/b.flac")).unwrap().size;
        lib.apply_scanned(s, 20);
        let t = lib.get(Path::new("/anderswo/b.flac")).unwrap();
        assert!(!t.unindexed);
        assert_eq!(t.stats.rating, 3);
        assert_eq!(lib.len(), 2);
    }

    #[test]
    fn rating_from_tags_only_without_own() {
        // Antwort 221: Bewertung aus dem Tag beim ersten Einlesen; eine eigene bleibt
        let mut lib = Library::new();
        let mut s = scanned("/m/r.mp3", 7);
        s.rating = 4;
        lib.apply_scanned(s.clone(), 1);
        assert_eq!(lib.rating(Path::new("/m/r.mp3")), Some(4));
        lib.set_rating(Path::new("/m/r.mp3"), 2);
        s.rating = 5;
        lib.apply_scanned(s.clone(), 2);
        assert_eq!(lib.rating(Path::new("/m/r.mp3")), Some(2));
        // ohne eigene (0) wird sie beim erneuten Einlesen übernommen
        lib.set_rating(Path::new("/m/r.mp3"), 0);
        lib.apply_scanned(s, 3);
        assert_eq!(lib.rating(Path::new("/m/r.mp3")), Some(5));
    }

    #[test]
    fn add_update_remove_and_orphans() {
        let mut lib = Library::new();
        let a = lib.apply_scanned(scanned("/m/a.mp3", 1), 100);
        let b = lib.apply_scanned(scanned("/m/b.mp3", 2), 100);
        assert_ne!(a, b);
        assert_eq!(lib.len(), 2);
        assert!(lib.record_play(Path::new("/m/a.mp3"), 200));
        assert!(lib.set_rating(Path::new("/m/a.mp3"), 9));
        assert_eq!(lib.rating(Path::new("/m/a.mp3")), Some(5));
        assert!(!lib.record_play(Path::new("/x.mp3"), 1));
        // Aktualisieren behält Kennung und Statistik
        let mut s = scanned("/m/a.mp3", 1);
        s.tags.title = "Neu".into();
        s.mtime_ns = 6;
        assert!(lib.needs_update(&s.path, s.size, s.mtime_ns));
        assert_eq!(lib.apply_scanned(s, 300), a);
        let t = lib.get(Path::new("/m/a.mp3")).unwrap();
        assert_eq!(t.tags.title, "Neu");
        assert_eq!(t.stats.play_count, 1);
        assert_eq!(t.stats.last_played, Some(200));
        assert_eq!(t.stats.added, 100);
        // Entfernen: verwaist; gleiche Kennung an anderem Ort holt die Statistik zurück
        assert!(lib.remove(Path::new("/m/a.mp3"), 400));
        assert_eq!(lib.len(), 1);
        assert_eq!(lib.get(Path::new("/m/b.mp3")).unwrap().id, b);
        assert_eq!(lib.orphans().len(), 1);
        lib.apply_scanned(scanned("/n/umbenannt.mp3", 1), 500);
        let t = lib.get(Path::new("/n/umbenannt.mp3")).unwrap();
        assert_eq!(
            (t.stats.rating, t.stats.play_count, t.stats.added),
            (5, 1, 100)
        );
        assert!(lib.orphans().is_empty());
        // Ordner entfernen, alte Verwaiste verfallen
        assert_eq!(lib.remove_under(Path::new("/m"), 1000), 1);
        lib.prune_orphans(1000 + ORPHAN_DAYS * 86_400);
        assert_eq!(lib.orphans().len(), 1);
        lib.prune_orphans(1001 + ORPHAN_DAYS * 86_400);
        assert!(lib.orphans().is_empty());
    }

    #[test]
    fn json_round_trip_with_odd_paths() {
        use std::os::unix::ffi::OsStringExt;
        let mut lib = Library::new();
        lib.apply_scanned(scanned("/m/ä ö.mp3", 1), 1);
        let odd = PathBuf::from(std::ffi::OsString::from_vec(b"/m/\xff.mp3".to_vec()));
        let mut s = scanned("/", 2);
        s.path = odd.clone();
        s.cover = crate::model::Cover::File(PathBuf::from("/m/cover.jpg"));
        lib.apply_scanned(s, 1);
        lib.set_rating(&odd, 3);
        lib.remove(Path::new("/m/ä ö.mp3"), 2);
        let json = lib.to_json();
        let (back, from) = Library::from_json(&json).unwrap();
        assert_eq!(from, SCHEMA_VERSION);
        assert!(!back.is_dirty());
        assert_eq!(back.len(), 1);
        assert_eq!(back.rating(&odd), Some(3));
        assert_eq!(back.orphans(), lib.orphans());
        assert_eq!(back.tracks(), lib.tracks());
        // neue Kennungen bleiben eindeutig
        let mut back = back;
        let id = back.apply_scanned(scanned("/m/c.mp3", 3), 3);
        assert!(id > lib.tracks()[0].id);
    }

    /// Migration: ein künstlicher Schritt 1 → 2 benennt ein Feld um; neuere Versionen und
    /// fremde Dateien werden abgelehnt.
    #[test]
    fn migration_steps() {
        fn v1_to_v2(doc: &mut Value) -> Result<(), String> {
            for t in doc["tracks"].as_array_mut().ok_or("tracks")? {
                if let Some(n) = t["stats"].as_object_mut().and_then(|s| s.remove("plays")) {
                    t["stats"]["play_count"] = n;
                }
            }
            Ok(())
        }
        let v1 = r#"{"format":"jamplayer-library","version":1,"next_id":8,"tracks":[
            {"id":7,"path":"/m/a.mp3","size":1,"mtime_ns":2,"fingerprint":3,
             "stats":{"added":4,"plays":6}}]}"#;
        let (lib, from) = Library::from_json_with(v1, &[v1_to_v2], 2).unwrap();
        assert_eq!(from, 1);
        assert!(lib.is_dirty());
        let t = lib.get(Path::new("/m/a.mp3")).unwrap();
        assert_eq!((t.id, t.stats.play_count, t.stats.added), (7, 6, 4));
        // Version 1 ist aktuell: ohne Schritte gelesen
        let (lib, from) = Library::from_json(v1).unwrap();
        assert_eq!((from, lib.len()), (1, 1));
        assert!(matches!(
            Library::from_json(&v1.replace("\"version\":1", "\"version\":2")),
            Err(LoadError::TooNew(2))
        ));
        assert!(matches!(
            Library::from_json_with(v1, &[], 2),
            Err(LoadError::Format(_))
        ));
        assert!(matches!(
            Library::from_json(&v1.replace("jamplayer-library", "x")),
            Err(LoadError::Format(_))
        ));
        assert!(matches!(
            Library::from_json("[1]"),
            Err(LoadError::Format(_))
        ));
    }

    #[test]
    fn file_save_and_load() {
        let dir = std::env::temp_dir().join(format!("jam-library-db-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("library/library.json");
        assert_eq!(Library::load(&file).unwrap().len(), 0);
        let mut lib = Library::new();
        lib.apply_scanned(scanned("/m/a.mp3", 1), 1);
        assert!(lib.is_dirty());
        lib.save(&file).unwrap();
        assert!(!lib.is_dirty());
        assert_eq!(Library::load(&file).unwrap().len(), 1);
        // neuere Version: Fehler, Datei bleibt
        let newer = lib.to_json().replace("\"version\":1", "\"version\":9");
        std::fs::write(&file, &newer).unwrap();
        assert!(matches!(Library::load(&file), Err(LoadError::TooNew(9))));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), newer);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
