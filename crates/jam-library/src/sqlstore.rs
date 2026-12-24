//! Bibliothek in der gemeinsamen SQLite-Datenbank (H5d, `jam_store`).
//!
//! - **Zeilen:** ein Titel je Zeile in `lib_track` (mit Schlüsselspalten für Gruppen und
//!   Sortierung, seit H5e ohne Indizes), verwaiste Statistik in `lib_orphan`, entfernte
//!   Dateien in `lib_excluded`, nächste Kennung in `meta`.
//! - **Nur Änderungen schreiben:** [`ChangeLog`] merkt sich je Titel die Generation der
//!   letzten Änderung; [`LibraryDb::save`] schreibt nur diese Zeilen (eine Transaktion) und
//!   markiert danach bis zu dieser Generation als gespeichert. Aus JSON eingelesen: alles.
//! - **Suche:** `lib_fts` (FTS5, Trigramme) enthält die Suchfelder kleingeschrieben, genau so
//!   wie sie die Suche im Speicher prüft; seit H5e nur, welche Trigramme vorkommen
//!   (`detail='none'`). Wörter ab drei Zeichen liefern Kandidaten (alle Trigramme jedes
//!   Worts), dazu
//!   kommen die noch nicht gespeicherten Titel; geprüft wird wie bisher im Speicher. Das
//!   Ergebnis ist also gleich, nur schneller. Liefert der Index zu viele Treffer (mehr als die
//!   Hälfte), wird wie bisher alles durchsucht.
//! - **Speicher:** die Titel bleiben im Speicher (geteilte Zeichenketten, X1); siehe
//!   Rückfrage 473.
//! - **Übernahme:** [`LibraryDb::pending_import`] liest beim ersten Start eine vorhandene
//!   `library.json` ein (die Datei bleibt liegen); geschrieben wird sie wie ein ganzes
//!   Speichern, im Programm im Hintergrund (H5e, `LibraryService`). Die Marke `lib.created`
//!   in `meta` kommt in derselben Transaktion – erst mit dem Abschluss.
//! - **Neu aufbauen:** steht `lib.fts` in `meta` (Migration auf Version 2), gilt beim Laden
//!   alles als geändert; das nächste Speichern schreibt alles neu und löscht die Marke.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use jam_store::rusqlite::{self, params, Connection};
use jam_store::{path_bytes, path_from};

use crate::db::{Library, LoadError, Orphan};
use crate::intern::Interner;
use crate::model::{Cover, Stats, Tags, Track, TrackId};

/// Schlüssel in `meta`: Bibliothek angelegt bzw. übernommen (Wert: Herkunft).
pub const META_CREATED: &str = "lib.created";
const META_NEXT_ID: &str = "lib.next_id";
/// Schlüssel in `meta`: Suchindex muss neu aufgebaut werden (Migration, H5e).
const META_FTS: &str = "lib.fts";

/// Änderungen seit dem letzten Speichern (Generation der jeweils letzten Änderung).
#[derive(Debug, Clone, Default)]
pub struct ChangeLog {
    tracks: HashMap<TrackId, u64>,
    /// seit dem letzten Speichern neu (noch nicht in der Datenbank)
    fresh: HashSet<TrackId>,
    removed: HashMap<TrackId, u64>,
    orphans: Option<u64>,
    excluded: Option<u64>,
    /// alles schreiben (aus JSON gelesen)
    all: Option<u64>,
}

impl ChangeLog {
    pub(crate) fn track(&mut self, id: TrackId, gen: u64) {
        self.removed.remove(&id);
        self.tracks.insert(id, gen);
    }

    /// Neuer Titel (noch nicht in der Datenbank).
    pub(crate) fn added(&mut self, id: TrackId, gen: u64) {
        self.track(id, gen);
        self.fresh.insert(id);
    }

    pub(crate) fn removed(&mut self, id: TrackId, gen: u64) {
        self.tracks.remove(&id);
        // nie gespeichert: nichts zu löschen
        if !self.fresh.remove(&id) {
            self.removed.insert(id, gen);
        }
    }

    pub(crate) fn orphans_changed(&mut self, gen: u64) {
        self.orphans = Some(gen);
    }

    pub(crate) fn excluded_changed(&mut self, gen: u64) {
        self.excluded = Some(gen);
    }

    pub(crate) fn all_changed(&mut self, gen: u64) {
        self.all = Some(gen);
    }

    /// Bis `gen` geschrieben.
    pub(crate) fn saved(&mut self, gen: u64) {
        let tracks = &self.tracks;
        self.fresh
            .retain(|id| tracks.get(id).is_some_and(|g| *g > gen));
        self.tracks.retain(|_, g| *g > gen);
        self.removed.retain(|_, g| *g > gen);
        for o in [&mut self.orphans, &mut self.excluded, &mut self.all] {
            if o.is_some_and(|g| g <= gen) {
                *o = None;
            }
        }
    }

    /// Muss alles geschrieben werden?
    pub fn is_all(&self) -> bool {
        self.all.is_some()
    }

    /// Zahl der geänderten bzw. entfernten Titel (Tests, Messungen).
    pub fn len(&self) -> usize {
        self.tracks.len() + self.removed.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0 && self.orphans.is_none() && self.excluded.is_none() && self.all.is_none()
    }
}

/// Zu schreibende Änderungen (unter der Sperre erfasst, außerhalb geschrieben; mit
/// [`Library::pending_ref`] ohne Kopie der Titel).
#[derive(Debug, Clone, Default)]
pub struct Pending<'a> {
    pub generation: u64,
    all: bool,
    upsert: std::borrow::Cow<'a, [Track]>,
    /// je Titel in `upsert`: neu (kein alter Suchtext zu löschen)
    fresh: Vec<bool>,
    delete: Vec<TrackId>,
    orphans: Option<Vec<Orphan>>,
    excluded: Option<Vec<PathBuf>>,
    next_id: TrackId,
}

impl Pending<'_> {
    /// Zahl der zu schreibenden Titel.
    pub fn upsert_len(&self) -> usize {
        self.upsert.len()
    }

    pub fn is_empty(&self) -> bool {
        !self.all
            && self.upsert.is_empty()
            && self.delete.is_empty()
            && self.orphans.is_none()
            && self.excluded.is_none()
    }
}

impl Library {
    /// Änderungen seit dem letzten Speichern erfassen (H5d), als Kopie (zum Schreiben
    /// außerhalb der Sperre).
    pub fn pending(&self) -> Pending<'static> {
        let p = self.pending_ref();
        Pending {
            upsert: std::borrow::Cow::Owned(p.upsert.into_owned()),
            ..p
        }
    }

    /// Wie [`Library::pending`], aber beim ganzen Speichern ohne Kopie der Titel.
    pub fn pending_ref(&self) -> Pending<'_> {
        let c = &self.changes;
        let all = c.all.is_some();
        let upsert = if all {
            std::borrow::Cow::Borrowed(self.tracks())
        } else {
            let mut ids: Vec<TrackId> = c.tracks.keys().copied().collect();
            ids.sort_unstable();
            std::borrow::Cow::Owned(
                ids.iter()
                    .filter_map(|&id| self.by_id(id).cloned())
                    .collect(),
            )
        };
        let fresh = upsert
            .iter()
            .map(|t| all || c.fresh.contains(&t.id))
            .collect();
        let mut delete: Vec<TrackId> = c.removed.keys().copied().collect();
        delete.sort_unstable();
        Pending {
            generation: self.generation(),
            all,
            upsert,
            fresh,
            delete,
            orphans: (all || c.orphans.is_some()).then(|| self.orphans().to_vec()),
            excluded: (all || c.excluded.is_some()).then(|| self.excluded_sorted()),
            next_id: self.next_id(),
        }
    }

    /// Kennungen, die die Suche zusätzlich zum Index prüfen muss (ungespeichert).
    pub(crate) fn unsaved_ids(&self) -> impl Iterator<Item = TrackId> + '_ {
        self.changes.tracks.keys().copied()
    }

    /// Suchindex der Datenbank (nach dem Öffnen bzw. dem ersten Speichern).
    pub fn attach_index(&mut self, index: SearchIndex) {
        self.index = Some(index);
    }

    /// Hat die Bibliothek einen Suchindex (Tests)?
    pub fn has_index(&self) -> bool {
        self.index.is_some()
    }

    /// Änderungen seit dem letzten Speichern (Tests).
    pub fn change_log(&self) -> &ChangeLog {
        &self.changes
    }
}

/// Suchindex: eigene Verbindung zur Datenbank (WAL: liest den zuletzt geschriebenen Stand).
#[derive(Clone)]
pub struct SearchIndex(Arc<Mutex<Connection>>);

impl std::fmt::Debug for SearchIndex {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SearchIndex")
    }
}

impl SearchIndex {
    pub fn open(path: &Path) -> jam_store::Result<SearchIndex> {
        Ok(SearchIndex(Arc::new(Mutex::new(jam_store::open(path)?))))
    }

    /// Titel, deren Suchfelder alle `terms` (kleingeschrieben) enthalten könnten; `None`, wenn
    /// der Index nicht hilft (kein Wort mit drei Zeichen, mehr als `limit` Treffer, Fehler).
    pub(crate) fn candidates(&self, terms: &[&str], limit: usize) -> Option<Vec<TrackId>> {
        let query = trigram_query(terms)?;
        let c = self.0.lock().ok()?;
        let mut st = c
            .prepare_cached("SELECT rowid FROM lib_fts WHERE lib_fts MATCH ?1 LIMIT ?2")
            .ok()?;
        let ids: Vec<TrackId> = st
            .query_map(params![query, limit as i64 + 1], |r| r.get::<_, i64>(0))
            .ok()?
            .filter_map(|r| r.ok())
            .map(|i| i as TrackId)
            .collect();
        (ids.len() <= limit).then_some(ids)
    }
}

/// Abfrage für den Index: jedes Trigramm jedes Worts ab drei Zeichen (der Index kennt seit
/// H5e keine Reihenfolge); `None` ohne solches Wort.
fn trigram_query(terms: &[&str]) -> Option<String> {
    let mut grams: Vec<String> = Vec::new();
    for t in terms {
        let c: Vec<char> = t.chars().collect();
        for w in c.windows(3) {
            let g: String = w.iter().collect();
            let q = format!("\"{}\"", g.replace('"', "\"\""));
            if !grams.contains(&q) {
                grams.push(q);
            }
        }
    }
    (!grams.is_empty()).then(|| grams.join(" AND "))
}

/// Ab so vielen geänderten Titeln schreibt [`LibraryDb::write`] ohne die Nebenindizes und
/// legt sie danach neu an (schneller als jede Zeile einzeln einzutragen).
pub const BULK: usize = 2000;
/// Größe des Index im Speicher beim Schreiben vieler Titel bzw. sonst (Vorgabe von FTS5).
const BULK_HASH: i64 = 16 << 20;
const DEFAULT_HASH: i64 = 1 << 20;

/// Suchtext eines Titels: die Suchfelder kleingeschrieben, je Zeile eines – dieselben Texte,
/// die die Suche im Speicher prüft (`query::search_hit`).
fn search_text(t: &Track) -> String {
    search_fields(t).join("\n")
}

fn search_fields(t: &Track) -> [String; 7] {
    let title = if t.tags.title.trim().is_empty() {
        String::new()
    } else {
        t.tags.title.to_lowercase()
    };
    let all = t.path.as_os_str().as_encoded_bytes();
    let name = all.rsplit(|&c| c == b'/').next().unwrap_or(all);
    let k = &t.keys;
    [
        title,
        k.artist.to_string(),
        k.album.to_string(),
        k.genre.to_string(),
        k.year.to_string(),
        t.tags.album_artist.trim().to_lowercase(),
        String::from_utf8_lossy(name).to_lowercase(),
    ]
}

/// Prüfhilfen für Tests (H5e): Schreiben nach so vielen Titeln abbrechen (0 = nie; wie ein
/// Abbruch des Programms – die Transaktion wird nicht abgeschlossen) bzw. vor dem Abschluss
/// so viele Millisekunden warten.
#[doc(hidden)]
pub mod test_hooks {
    use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

    pub static FAIL_AFTER: AtomicUsize = AtomicUsize::new(0);
    pub static DELAY_MS: AtomicU64 = AtomicU64::new(0);

    pub(crate) fn fail(rows: usize) -> bool {
        let n = FAIL_AFTER.load(Ordering::Relaxed);
        n > 0 && rows >= n
    }

    pub(crate) fn delay() {
        let ms = DELAY_MS.load(Ordering::Relaxed);
        if ms > 0 {
            std::thread::sleep(std::time::Duration::from_millis(ms));
        }
    }
}

/// Verbindung der Bibliothek zur Datenbank.
pub struct LibraryDb {
    conn: Connection,
    path: PathBuf,
    /// Wert der Marke `lib.created` beim ersten Schreiben (Herkunft)
    origin: Option<String>,
}

impl LibraryDb {
    pub fn open(path: &Path) -> jam_store::Result<LibraryDb> {
        Ok(LibraryDb {
            conn: jam_store::open(path)?,
            path: path.to_path_buf(),
            origin: None,
        })
    }

    /// Ort der Datenbank.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Gibt es schon eine Bibliothek in der Datenbank (angelegt oder übernommen)?
    pub fn exists(&self) -> jam_store::Result<bool> {
        Ok(jam_store::meta_get(&self.conn, META_CREATED)?.is_some())
    }

    /// Alles lesen (mit Suchindex).
    pub fn load(self) -> jam_store::Result<Library> {
        let c = &self.conn;
        let next_id = jam_store::meta_get(c, META_NEXT_ID)?
            .and_then(|v| v.parse().ok())
            .unwrap_or(1);
        // H5e: schon beim Lesen geteilt (keine Zwischenkopie je Zeile und Feld; die geteilten
        // Werte liegen dichter beisammen)
        let mut pool = Interner::default();
        let tracks = read_tracks(c, &mut pool)?;
        let orphans = c
            .prepare(
                "SELECT fingerprint, size, added, play_count, last_played, rating, removed, path
                 FROM lib_orphan ORDER BY rowid",
            )?
            .query_map([], |r| {
                Ok(Orphan {
                    fingerprint: r.get::<_, i64>(0)? as u64,
                    size: r.get::<_, i64>(1)? as u64,
                    stats: Stats {
                        added: r.get(2)?,
                        play_count: r.get::<_, i64>(3)? as u32,
                        last_played: r.get(4)?,
                        rating: r.get::<_, i64>(5)? as u8,
                    },
                    removed: r.get(6)?,
                    path: path_from(&r.get::<_, Vec<u8>>(7)?),
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let excluded: HashSet<PathBuf> = c
            .prepare("SELECT path FROM lib_excluded")?
            .query_map([], |r| Ok(path_from(&r.get::<_, Vec<u8>>(0)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let rebuild = jam_store::meta_get(c, META_FTS)?.is_some();
        if rebuild && tracks.is_empty() {
            c.execute("DELETE FROM meta WHERE key = ?1", [META_FTS])?;
        }
        let mut lib = Library::from_rows(tracks, orphans, excluded, next_id, pool);
        if rebuild && !lib.is_empty() {
            // Suchindex leer (Migration): beim nächsten Speichern alles neu schreiben
            lib.changes.all_changed(lib.generation());
        }
        lib.attach_index(SearchIndex(Arc::new(Mutex::new(self.conn))));
        Ok(lib)
    }

    /// Änderungen von `lib` schreiben und als gespeichert markieren.
    pub fn save(&self, lib: &mut Library) -> jam_store::Result<()> {
        lib.prune_pool();
        let p = lib.pending_ref();
        let gen = p.generation;
        self.write(&p)?;
        lib.mark_saved(gen);
        Ok(())
    }

    /// Erfasste Änderungen in einer Transaktion schreiben.
    pub fn write(&self, p: &Pending) -> jam_store::Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        test_hooks::delay();
        if p.all {
            tx.execute("DELETE FROM lib_track", [])?;
            tx.execute("INSERT INTO lib_fts(lib_fts) VALUES ('delete-all')", [])?;
            tx.execute("DELETE FROM meta WHERE key = ?1", [META_FTS])?;
        }
        // viele Zeilen (erste Übernahme, ganz neu speichern): größerer Zwischenspeicher und
        // seltener zusammenführen (gemessen: 200 000 Titel 5,0 s → 3,8 s); danach zurück
        let bulk = p.upsert.len() >= BULK;
        if bulk {
            tx.pragma_update(None, "cache_size", -65536)?;
            tx.execute(
                "INSERT INTO lib_fts(lib_fts, rank) VALUES ('automerge', 16)",
                [],
            )?;
            // H5e: Index im Speicher sammeln und in wenigen großen Stücken schreiben (50 000
            // Titel: Index 6,2 → 3,5 MiB, kein Zusammenführen danach)
            tx.execute(
                "INSERT INTO lib_fts(lib_fts, rank) VALUES ('hashsize', ?1)",
                [BULK_HASH],
            )?;
        }
        // viele Zeilen: Nebenindizes weg, danach neu (in derselben Transaktion)
        let indexes: Vec<String> = if p.upsert.len() >= BULK {
            let defs: Vec<(String, String)> = tx
                .prepare(
                    "SELECT name, sql FROM sqlite_master
                     WHERE type = 'index' AND tbl_name = 'lib_track' AND sql IS NOT NULL",
                )?
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<_>>()?;
            for (name, _) in &defs {
                tx.execute_batch(&format!("DROP INDEX \"{name}\""))?;
            }
            defs.into_iter().map(|(_, sql)| sql).collect()
        } else {
            Vec::new()
        };
        {
            let mut del = tx.prepare_cached("DELETE FROM lib_track WHERE id = ?1")?;
            let mut del_fts = tx.prepare_cached("DELETE FROM lib_fts WHERE rowid = ?1")?;
            for &id in &p.delete {
                del.execute([id as i64])?;
                del_fts.execute([id as i64])?;
            }
            // UPSERT statt INSERT OR REPLACE (das bei vielen Indizes ein Vielfaches kostet)
            let mut put = tx.prepare_cached(
                "INSERT INTO lib_track(
                    id, path, size, mtime_ns, fingerprint, format, duration_ms,
                    title, artist, album, album_artist, genre, year, track,
                    cover_kind, cover_path, added, play_count, last_played, rating, unindexed,
                    key_artist, key_album_artist, key_album, key_genre, key_year, folder)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16,
                         ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27)
                 ON CONFLICT(id) DO UPDATE SET
                    path = excluded.path,
                    size = excluded.size,
                    mtime_ns = excluded.mtime_ns,
                    fingerprint = excluded.fingerprint,
                    format = excluded.format,
                    duration_ms = excluded.duration_ms,
                    title = excluded.title,
                    artist = excluded.artist,
                    album = excluded.album,
                    album_artist = excluded.album_artist,
                    genre = excluded.genre,
                    year = excluded.year,
                    track = excluded.track,
                    cover_kind = excluded.cover_kind,
                    cover_path = excluded.cover_path,
                    added = excluded.added,
                    play_count = excluded.play_count,
                    last_played = excluded.last_played,
                    rating = excluded.rating,
                    unindexed = excluded.unindexed,
                    key_artist = excluded.key_artist,
                    key_album_artist = excluded.key_album_artist,
                    key_album = excluded.key_album,
                    key_genre = excluded.key_genre,
                    key_year = excluded.key_year,
                    folder = excluded.folder",
            )?;
            let mut put_fts =
                tx.prepare_cached("INSERT INTO lib_fts(rowid, text) VALUES (?1, ?2)")?;
            for (k, (t, &fresh)) in p.upsert.iter().zip(&p.fresh).enumerate() {
                if test_hooks::fail(k) {
                    return Err(jam_store::Error::Io(std::io::Error::other("Testabbruch")));
                }
                let (kind, cover) = match &t.cover {
                    Cover::None => (0, None),
                    Cover::Embedded => (1, None),
                    Cover::File(f) => (2, Some(path_bytes(f))),
                };
                let k = &t.keys;
                put.execute(params![
                    t.id as i64,
                    path_bytes(&t.path),
                    t.size as i64,
                    t.mtime_ns,
                    t.fingerprint as i64,
                    t.format.as_deref(),
                    t.duration_ms.map(|d| d as i64),
                    t.tags.title,
                    t.tags.artist.as_str(),
                    t.tags.album.as_str(),
                    t.tags.album_artist.as_str(),
                    t.tags.genre.as_str(),
                    t.tags.year.as_str(),
                    t.tags.track,
                    kind,
                    cover,
                    t.stats.added,
                    t.stats.play_count,
                    t.stats.last_played,
                    t.stats.rating,
                    t.unindexed,
                    k.artist.as_str(),
                    k.album_artist.as_str(),
                    k.album.as_str(),
                    k.genre.as_str(),
                    k.year.as_str(),
                    k.folder.as_str(),
                ])?;
                if !fresh {
                    del_fts.execute([t.id as i64])?;
                }
                if !t.unindexed {
                    put_fts.execute(params![t.id as i64, search_text(t)])?;
                }
            }
        }
        for sql in &indexes {
            tx.execute_batch(sql)?;
        }
        if let Some(orphans) = &p.orphans {
            tx.execute("DELETE FROM lib_orphan", [])?;
            let mut put = tx.prepare_cached(
                "INSERT INTO lib_orphan(fingerprint, size, added, play_count, last_played, rating,
                                        removed, path)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            )?;
            for o in orphans {
                put.execute(params![
                    o.fingerprint as i64,
                    o.size as i64,
                    o.stats.added,
                    o.stats.play_count,
                    o.stats.last_played,
                    o.stats.rating,
                    o.removed,
                    path_bytes(&o.path),
                ])?;
            }
        }
        if let Some(excluded) = &p.excluded {
            tx.execute("DELETE FROM lib_excluded", [])?;
            let mut put =
                tx.prepare_cached("INSERT OR IGNORE INTO lib_excluded(path) VALUES (?1)")?;
            for e in excluded {
                put.execute([path_bytes(e)])?;
            }
        }
        jam_store::meta_set(&tx, META_NEXT_ID, &p.next_id.to_string())?;
        if jam_store::meta_get(&tx, META_CREATED)?.is_none() {
            jam_store::meta_set(&tx, META_CREATED, self.origin.as_deref().unwrap_or("neu"))?;
        }
        if bulk {
            tx.execute(
                "INSERT INTO lib_fts(lib_fts, rank) VALUES ('automerge', 4)",
                [],
            )?;
            tx.execute(
                "INSERT INTO lib_fts(lib_fts, rank) VALUES ('hashsize', ?1)",
                [DEFAULT_HASH],
            )?;
        }
        tx.commit()?;
        if bulk {
            self.conn.pragma_update(None, "cache_size", -2000)?;
        }
        Ok(())
    }

    /// Erster Start: hat die Datenbank noch keine Bibliothek und gibt es `json`, die daraus
    /// gelesene Bibliothek, ganz als geändert markiert (H5e: geschrieben wird sie danach, im
    /// Programm im Hintergrund). Die Herkunft kommt mit dem ersten Schreiben als Marke
    /// `lib.created` in die Datenbank – bricht das Programm vorher ab, übernimmt der nächste
    /// Start erneut. Die Datei bleibt liegen.
    pub fn pending_import(&mut self, json: &Path) -> Result<Option<Library>, LoadError> {
        if self.exists()? || !json.is_file() {
            return Ok(None);
        }
        let mut lib = Library::load(json)?;
        lib.changes.all_changed(lib.generation());
        self.origin = Some(format!("übernommen aus {}", json.display()));
        Ok(Some(lib))
    }

    /// `library.json` sofort übernehmen ([`LibraryDb::pending_import`] und schreiben); liefert,
    /// ob übernommen wurde.
    pub fn import_json(&mut self, json: &Path) -> Result<bool, LoadError> {
        let Some(mut lib) = self.pending_import(json)? else {
            return Ok(false);
        };
        self.save(&mut lib)?;
        Ok(true)
    }
}

fn read_tracks(c: &Connection, pool: &mut Interner) -> jam_store::Result<Vec<Track>> {
    let mut st = c.prepare(
        "SELECT id, path, size, mtime_ns, fingerprint, format, duration_ms,
                title, artist, album, album_artist, genre, year, track,
                cover_kind, cover_path, added, play_count, last_played, rating, unindexed
         FROM lib_track ORDER BY id",
    )?;
    let rows = st.query_map([], |r| {
        let format = r.get_ref(5)?.as_str_or_null()?.map(|f| pool.intern(f));
        let mut s = |k: usize| -> rusqlite::Result<crate::intern::Sym> {
            Ok(pool.intern(r.get_ref(k)?.as_str()?))
        };
        let cover = match r.get::<_, i64>(14)? {
            1 => Cover::Embedded,
            2 => match r.get::<_, Option<Vec<u8>>>(15)? {
                Some(p) => Cover::File(path_from(&p)),
                None => Cover::None,
            },
            _ => Cover::None,
        };
        Ok(Track {
            id: r.get::<_, i64>(0)? as TrackId,
            path: path_from(&r.get::<_, Vec<u8>>(1)?),
            size: r.get::<_, i64>(2)? as u64,
            mtime_ns: r.get(3)?,
            fingerprint: r.get::<_, i64>(4)? as u64,
            format,
            duration_ms: r.get::<_, Option<i64>>(6)?.map(|d| d as u64),
            tags: Tags {
                title: r.get(7)?,
                artist: s(8)?,
                album: s(9)?,
                album_artist: s(10)?,
                genre: s(11)?,
                year: s(12)?,
                track: r.get(13)?,
            },
            cover,
            stats: Stats {
                added: r.get(16)?,
                play_count: r.get::<_, i64>(17)? as u32,
                last_played: r.get(18)?,
                rating: r.get::<_, i64>(19)? as u8,
            },
            unindexed: r.get(20)?,
            keys: Default::default(),
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Scanned;

    /// Der Index liefert Kandidaten (Wörter ab drei Zeichen); zu viele Treffer oder nur kurze
    /// Wörter: `None` (alles prüfen).
    #[test]
    fn index_candidates() {
        let d = std::env::temp_dir().join(format!("jam-libdb-unit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let db = d.join("x.db");
        let mut lib = Library::new();
        for i in 0..10u64 {
            lib.apply_scanned(
                Scanned {
                    path: PathBuf::from(format!("/m/{i}.flac")),
                    fingerprint: i,
                    tags: Tags {
                        title: format!("Titel {i} {}", if i < 2 { "Größe" } else { "x" }),
                        ..Tags::default()
                    },
                    ..Scanned::default()
                },
                1,
            );
        }
        lib.save(&db).unwrap();
        let lib = Library::load(&db).unwrap();
        let idx = lib.index.clone().unwrap();
        let mut got = idx.candidates(&["öße"], 5).unwrap();
        got.sort_unstable();
        assert_eq!(got, vec![1, 2]);
        assert_eq!(idx.candidates(&["ti"], 5), None);
        assert_eq!(idx.candidates(&["titel"], 5), None, "zu viele");
        assert_eq!(
            idx.candidates(&["titel", "größe"], 5).map(|v| v.len()),
            Some(2)
        );
        let _ = std::fs::remove_dir_all(d);
    }
}
