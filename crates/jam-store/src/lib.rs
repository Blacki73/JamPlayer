//! Gemeinsame SQLite-Datenbank und Ablageorte (H5d, Entscheidungen des Projektinhabers
//! 2026-12-24, PLAN H5d).
//!
//! - **Ablageorte** ([`paths`]): Datenbank und Einstellungs-/Zustandsdateien unter
//!   `$XDG_CONFIG_HOME/jamplayer` (Standard `~/.config/jamplayer`); Dateien aus dem bisherigen
//!   Ort `$XDG_DATA_HOME/jamplayer` werden beim ersten Start übernommen (kopiert bzw. in die
//!   Datenbank eingelesen), die Originale bleiben als Sicherung liegen.
//! - **Datenbank** ([`open`]): eine Datei `jamplayer.db` für Bibliothek (`lib_*`), Podcasts
//!   (`pc_*`) und Sitzung (`sess_*`). Jeder Teil öffnet eine eigene Verbindung (WAL: Leser
//!   warten nicht auf Schreiber, `busy_timeout` für gleichzeitige Schreiber). Schreiben nur in
//!   Transaktionen (nie halb), `synchronous=FULL`.
//! - **Schema** mit Versionsnummer (`PRAGMA user_version`): [`MIGRATIONS`] Schritt für Schritt,
//!   alle in einer Transaktion, vorher eine Sicherung ([`backup`]). Eine neuere Datenbank als
//!   bekannt wird nicht angefasst ([`Error::TooNew`]).
//! - **Sicherung** (H5e, Antwort 474): `jamplayer.db.bak` über `VACUUM INTO` in eine
//!   Zwischendatei und Umbenennen – vor jeder Schema-Migration und beim Beenden höchstens einmal
//!   je 24 h ([`backup_daily`]). Beim Start prüft [`check`] die Datei (`PRAGMA quick_check`);
//!   eine beschädigte wird als `jamplayer.db.defekt-<Zeit>` beiseitegelegt und aus der
//!   Sicherung wiederhergestellt (sonst beginnt die Datenbank leer).
#![forbid(unsafe_code)]

pub mod paths;
mod safety;

pub use safety::{backup, backup_daily, backup_file, check, Recovery, BACKUP_EVERY};

use std::path::Path;

pub use rusqlite;
use rusqlite::Connection;

/// Name der Datenbankdatei im Konfigurationsordner.
pub const DB_FILE: &str = "jamplayer.db";

/// Schritte: Eintrag k hebt Version k auf k + 1 (Version 0 = leere Datei).
pub const MIGRATIONS: &[&str] = &[SCHEMA_V1, SCHEMA_V2];

/// Aktuelle Schemaversion.
pub const SCHEMA_VERSION: u32 = MIGRATIONS.len() as u32;

/// Version 1 (H5d): Bibliothek, Podcasts, Sitzung.
const SCHEMA_V1: &str = r#"
CREATE TABLE meta(key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;

-- Bibliothek (jam-library): ein Titel je Zeile, Schlüsselspalten für Gruppen und Sortierung
CREATE TABLE lib_track(
    id INTEGER PRIMARY KEY,
    path BLOB NOT NULL UNIQUE,
    size INTEGER NOT NULL,
    mtime_ns INTEGER NOT NULL,
    fingerprint INTEGER NOT NULL,
    format TEXT,
    duration_ms INTEGER,
    title TEXT NOT NULL DEFAULT '',
    artist TEXT NOT NULL DEFAULT '',
    album TEXT NOT NULL DEFAULT '',
    album_artist TEXT NOT NULL DEFAULT '',
    genre TEXT NOT NULL DEFAULT '',
    year TEXT NOT NULL DEFAULT '',
    track INTEGER,
    cover_kind INTEGER NOT NULL DEFAULT 0,
    cover_path BLOB,
    added INTEGER NOT NULL DEFAULT 0,
    play_count INTEGER NOT NULL DEFAULT 0,
    last_played INTEGER,
    rating INTEGER NOT NULL DEFAULT 0,
    unindexed INTEGER NOT NULL DEFAULT 0,
    key_artist TEXT NOT NULL DEFAULT '',
    key_album_artist TEXT NOT NULL DEFAULT '',
    key_album TEXT NOT NULL DEFAULT '',
    key_genre TEXT NOT NULL DEFAULT '',
    key_year TEXT NOT NULL DEFAULT '',
    folder TEXT NOT NULL DEFAULT ''
);
CREATE INDEX lib_track_artist ON lib_track(key_artist, duration_ms);
CREATE INDEX lib_track_album_artist ON lib_track(key_album_artist, duration_ms);
CREATE INDEX lib_track_album ON lib_track(key_album, duration_ms);
CREATE INDEX lib_track_genre ON lib_track(key_genre, duration_ms);
CREATE INDEX lib_track_year ON lib_track(key_year, duration_ms);
CREATE INDEX lib_track_folder ON lib_track(folder, duration_ms);
CREATE INDEX lib_track_added ON lib_track(added);
CREATE INDEX lib_track_last_played ON lib_track(last_played);
-- Teilwortsuche: die kleingeschriebenen Suchfelder eines Titels, durch Zeilenumbrüche getrennt
-- (Suchwörter enthalten keine Leerzeichen, treffen also nie über zwei Felder), Trigramme, ohne
-- eigene Kopie der Texte
CREATE VIRTUAL TABLE lib_fts USING fts5(
    text, content='', contentless_delete=1, tokenize='trigram'
);
CREATE TABLE lib_orphan(
    fingerprint INTEGER NOT NULL,
    size INTEGER NOT NULL,
    added INTEGER NOT NULL,
    play_count INTEGER NOT NULL,
    last_played INTEGER,
    rating INTEGER NOT NULL,
    removed INTEGER NOT NULL,
    path BLOB NOT NULL
);
CREATE TABLE lib_excluded(path BLOB PRIMARY KEY) WITHOUT ROWID;

-- Podcasts (jam-net): Abo bzw. Folge als JSON je Zeile
CREATE TABLE pc_sub(url TEXT PRIMARY KEY, pos INTEGER NOT NULL, data TEXT NOT NULL) WITHOUT ROWID;
CREATE TABLE pc_episode(
    url TEXT NOT NULL,
    guid TEXT NOT NULL,
    pos INTEGER NOT NULL,
    data TEXT NOT NULL,
    PRIMARY KEY(url, guid)
) WITHOUT ROWID;

-- Sitzung (jam-session): übriger Zustand, Playlists, Einträge (JSON je Eintrag)
CREATE TABLE sess_state(id INTEGER PRIMARY KEY CHECK (id = 1), data TEXT NOT NULL);
CREATE TABLE sess_playlist(pos INTEGER PRIMARY KEY, data TEXT NOT NULL, entries INTEGER NOT NULL);
CREATE TABLE sess_entry(
    playlist INTEGER NOT NULL,
    pos INTEGER NOT NULL,
    data TEXT NOT NULL,
    PRIMARY KEY(playlist, pos)
) WITHOUT ROWID;
"#;

/// Version 2 (H5e): ganzes Speichern schneller. Die Nebenindizes der Bibliothek fallen weg
/// (keine Abfrage nutzt sie, die Titel stehen im Speicher; ein späterer Schritt mit „nur
/// sichtbare Zeilen im Speicher“ legt sie wieder an). Der Suchindex speichert nur noch, welche
/// Trigramme ein Titel enthält (`detail='none'`): die Suche fragt die Trigramme einzeln ab und
/// prüft die Kandidaten wie bisher im Speicher. Der neue Index ist leer; `lib.fts` in `meta`
/// sagt der Bibliothek (wenn sie Titel hat), dass sie nach dem Laden alles neu schreiben muss.
const SCHEMA_V2: &str = r#"
DROP INDEX lib_track_artist;
DROP INDEX lib_track_album_artist;
DROP INDEX lib_track_album;
DROP INDEX lib_track_genre;
DROP INDEX lib_track_year;
DROP INDEX lib_track_folder;
DROP INDEX lib_track_added;
DROP INDEX lib_track_last_played;
DROP TABLE lib_fts;
CREATE VIRTUAL TABLE lib_fts USING fts5(
    text, content='', contentless_delete=1, tokenize='trigram', detail='none'
);
INSERT OR REPLACE INTO meta(key, value)
    SELECT 'lib.fts', 'neu aufbauen' WHERE EXISTS (SELECT 1 FROM lib_track);
"#;

/// Fehler der Datenbank.
#[derive(Debug)]
pub enum Error {
    Sql(rusqlite::Error),
    Io(std::io::Error),
    /// Datenbank einer neueren JamPlayer-Version (ihre Version).
    TooNew(u32),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Sql(e) => write!(f, "Datenbank: {e}"),
            Error::Io(e) => write!(f, "{e}"),
            Error::TooNew(v) => write!(
                f,
                "Datenbank Version {v} ist neuer als unterstützt ({SCHEMA_VERSION})"
            ),
        }
    }
}

impl std::error::Error for Error {}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Error::Sql(e)
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// Ist `path` eine Datenbankdatei (Endung `.db`)? Sonst gilt das bisherige JSON-Format
/// (Tests, `--session datei.json`).
pub fn is_db(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("db"))
}

/// Datenbank öffnen (Ordner und Datei anlegen), Einstellungen setzen und das Schema auf den
/// aktuellen Stand bringen.
pub fn open(path: &Path) -> Result<Connection> {
    if let Some(d) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(d)?;
    }
    let mut c = Connection::open(path)?;
    c.busy_timeout(std::time::Duration::from_secs(10))?;
    // H5e: größere Seiten (nur bei einer neuen Datei wirksam): ganzes Speichern der
    // Bibliothek 50 000 Titel gemessen 556 → 511 ms (8 KiB: 556, 4 KiB: 588)
    c.pragma_update(None, "page_size", 16384)?;
    // WAL: Leser blockieren Schreiber nicht; FULL: jede Transaktion ist nach dem Ende auf der
    // Platte (auch beim Sichern nach einer Panik)
    c.pragma_update(None, "journal_mode", "WAL")?;
    c.pragma_update(None, "synchronous", "FULL")?;
    c.pragma_update(None, "foreign_keys", "ON")?;
    // H5e: vor einer Migration sichern (eine leere Datei nicht)
    let from: u32 = c.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if from > 0 && from < SCHEMA_VERSION {
        backup(&c, path)?;
    }
    migrate(&mut c, MIGRATIONS)?;
    Ok(c)
}

/// Schema mit `steps` auf den neuesten Stand bringen; liefert die Version vorher.
pub fn migrate(c: &mut Connection, steps: &[&str]) -> Result<u32> {
    let from: u32 = c.pragma_query_value(None, "user_version", |r| r.get(0))?;
    let target = steps.len() as u32;
    if from > target {
        return Err(Error::TooNew(from));
    }
    if from == target {
        return Ok(from);
    }
    // H5e: alle Schritte in einer Transaktion (ganz oder gar nicht; neue Datei gemessen 50 → 35 ms)
    let tx = c.transaction()?;
    for step in &steps[from as usize..] {
        tx.execute_batch(step)?;
    }
    tx.pragma_update(None, "user_version", target)?;
    tx.commit()?;
    Ok(from)
}

/// Wert aus `meta`.
pub fn meta_get(c: &Connection, key: &str) -> Result<Option<String>> {
    use rusqlite::OptionalExtension;
    Ok(
        c.query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| r.get(0))
            .optional()?,
    )
}

/// Wert in `meta` setzen.
pub fn meta_set(c: &Connection, key: &str, value: &str) -> Result<()> {
    c.execute(
        "INSERT INTO meta(key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [key, value],
    )?;
    Ok(())
}

/// WAL in die Hauptdatei übertragen und kürzen (nach dem Sichern bei einer Panik, beim
/// Beenden). Fehler (z. B. ein Leser hält noch Seiten) sind harmlos.
pub fn checkpoint(c: &Connection) {
    let _ = c.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()));
}

/// Pfad als Bytes (Linux: Dateinamen sind Bytes, nicht unbedingt UTF-8).
pub fn path_bytes(p: &Path) -> &[u8] {
    use std::os::unix::ffi::OsStrExt;
    p.as_os_str().as_bytes()
}

/// Pfad aus Bytes.
pub fn path_from(b: &[u8]) -> std::path::PathBuf {
    use std::os::unix::ffi::OsStrExt;
    std::path::PathBuf::from(std::ffi::OsStr::from_bytes(b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn tmp(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("jam-store-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Schema Schritt für Schritt; zweites Öffnen ändert nichts; neuere Version: Fehler,
    /// Datei unverändert; WAL ist an; FTS5 mit Trigrammen findet Teilwörter.
    #[test]
    fn open_migrate_and_too_new() {
        let d = tmp("open");
        let f = d.join("sub/x.db");
        let c = open(&f).unwrap();
        let v: u32 = c
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        assert_eq!(v, SCHEMA_VERSION);
        let mode: String = c
            .pragma_query_value(None, "journal_mode", |r| r.get(0))
            .unwrap();
        assert_eq!(mode, "wal");
        meta_set(&c, "a", "1").unwrap();
        meta_set(&c, "a", "2").unwrap();
        assert_eq!(meta_get(&c, "a").unwrap().as_deref(), Some("2"));
        c.execute(
            "INSERT INTO lib_fts(rowid, text) VALUES (7, 'größe über alles\nx.flac')",
            [],
        )
        .unwrap();
        let id: i64 = c
            .query_row(
                "SELECT rowid FROM lib_fts WHERE lib_fts MATCH '\"öße\" \"fla\"'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(id, 7);
        drop(c);
        // weiterer Schritt in einem Test-Schema
        let mut c = Connection::open(&f).unwrap();
        let steps = [SCHEMA_V1, SCHEMA_V2, "CREATE TABLE neu(x);"];
        assert_eq!(migrate(&mut c, &steps).unwrap(), 2);
        assert_eq!(migrate(&mut c, &steps).unwrap(), 3);
        drop(c);
        assert!(matches!(open(&f), Err(Error::TooNew(3))));
        // fehlerhafter Schritt: nichts halb
        let g = d.join("y.db");
        let mut c = Connection::open(&g).unwrap();
        assert!(migrate(&mut c, &["CREATE TABLE a(x); KAPUTT;"]).is_err());
        let n: i64 = c
            .query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 0);
        assert!(is_db(&f) && !is_db(Path::new("a.json")));
        let p = path_from(&[b'/', b'a', 0xff]);
        assert_eq!(path_bytes(&p), &[b'/', b'a', 0xff]);
        let _ = std::fs::remove_dir_all(d);
    }

    fn user_version(c: &Connection) -> u32 {
        c.pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap()
    }

    /// H5e: vor der Migration (Version 1 → 2) entsteht `jamplayer.db.bak` mit dem alten
    /// Stand; der Suchindex ist danach als neu aufzubauen markiert. Eine neue Datei wird nicht
    /// gesichert.
    #[test]
    fn backup_before_migration() {
        let d = tmp("migbak");
        let f = d.join(DB_FILE);
        drop(open(&f).unwrap());
        assert!(!backup_file(&f).exists());
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let mut c = Connection::open(&f).unwrap();
        c.pragma_update(None, "journal_mode", "WAL").unwrap();
        migrate(&mut c, &[SCHEMA_V1]).unwrap();
        meta_set(&c, "lib.created", "alt").unwrap();
        c.execute(
            "INSERT INTO lib_track(id, path, size, mtime_ns, fingerprint) VALUES (1, x'2f61', 1, 1, 1)",
            [],
        )
        .unwrap();
        drop(c);
        let c = open(&f).unwrap();
        assert_eq!(user_version(&c), SCHEMA_VERSION);
        assert_eq!(
            meta_get(&c, "lib.fts").unwrap().as_deref(),
            Some("neu aufbauen")
        );
        let n: i64 = c
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type = 'index' AND sql IS NOT NULL",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 0);
        let b = Connection::open(backup_file(&f)).unwrap();
        assert_eq!(user_version(&b), 1);
        assert_eq!(meta_get(&b, "lib.created").unwrap().as_deref(), Some("alt"));
        assert!(!d.join("jamplayer.db.bak.tmp").exists());
        let _ = std::fs::remove_dir_all(d);
    }

    /// H5e: beim Beenden höchstens einmal je 24 h sichern.
    #[test]
    fn backup_daily_once_a_day() {
        let d = tmp("daily");
        let f = d.join(DB_FILE);
        assert!(!backup_daily(&f).unwrap());
        let c = open(&f).unwrap();
        meta_set(&c, "x", "1").unwrap();
        assert!(backup_daily(&f).unwrap());
        meta_set(&c, "x", "2").unwrap();
        assert!(!backup_daily(&f).unwrap());
        let old = std::time::SystemTime::now() - BACKUP_EVERY - Duration::from_secs(60);
        std::fs::File::options()
            .write(true)
            .open(backup_file(&f))
            .unwrap()
            .set_modified(old)
            .unwrap();
        assert!(backup_daily(&f).unwrap());
        let b = Connection::open(backup_file(&f)).unwrap();
        assert_eq!(meta_get(&b, "x").unwrap().as_deref(), Some("2"));
        let _ = std::fs::remove_dir_all(d);
    }

    /// Datenbank mit vielen Seiten, WAL übertragen.
    fn filled(f: &Path, value: &str) {
        let c = open(f).unwrap();
        let tx = c.unchecked_transaction().unwrap();
        for i in 0..3000 {
            meta_set(
                &tx,
                &format!("k{i:05}"),
                &format!("{value} {}", "x".repeat(80)),
            )
            .unwrap();
        }
        tx.commit().unwrap();
        checkpoint(&c);
    }

    fn overwrite(f: &Path, at: u64, len: usize) {
        use std::io::{Seek, Write};
        let mut h = std::fs::File::options().write(true).open(f).unwrap();
        h.seek(std::io::SeekFrom::Start(at)).unwrap();
        h.write_all(&vec![0xA5; len]).unwrap();
    }

    fn moved_files(d: &Path) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(d)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.contains(".defekt-"))
            .collect();
        v.sort();
        v
    }

    /// H5e: beschädigte Seiten – Datei (mit WAL) beiseite, aus der Sicherung zurück; danach
    /// öffnet die Datenbank mit dem Stand der Sicherung. Eine gesunde Datei bleibt unberührt.
    #[test]
    fn check_restores_from_backup() {
        let d = tmp("check-bak");
        let f = d.join(DB_FILE);
        assert_eq!(check(&f).unwrap(), None);
        filled(&f, "gesichert");
        assert_eq!(check(&f).unwrap(), None);
        assert!(backup_daily(&f).unwrap());
        // später: neuer Stand, dann Seiten in der Mitte zerstört (und ein fremdes WAL daneben)
        {
            let c = open(&f).unwrap();
            meta_set(&c, "neu", "1").unwrap();
            checkpoint(&c);
        }
        let size = std::fs::metadata(&f).unwrap().len();
        overwrite(&f, size / 2, 3 * 16384);
        std::fs::write(d.join("jamplayer.db-wal"), b"kein wal").unwrap();
        let r = check(&f).unwrap().expect("beschädigt");
        assert!(r.restored, "{r:?}");
        assert!(!r.problem.is_empty());
        assert!(r.moved.exists());
        let m = moved_files(&d);
        assert!(m[0].starts_with("jamplayer.db.defekt-"), "{m:?}");
        // das WAL der beschädigten Datei liegt nicht mehr neben der wiederhergestellten
        assert!(std::fs::read(d.join("jamplayer.db-wal")).map_or(true, |w| w != b"kein wal"));
        let c = open(&f).unwrap();
        assert_eq!(meta_get(&c, "neu").unwrap(), None);
        assert!(meta_get(&c, "k02999")
            .unwrap()
            .unwrap()
            .starts_with("gesichert"));
        drop(c);
        assert_eq!(check(&f).unwrap(), None);
        let _ = std::fs::remove_dir_all(d);
    }

    /// H5e: keine Datenbank mehr (Kopf zerstört), keine Sicherung – beiseite, leer weiter.
    #[test]
    fn check_without_backup_starts_empty() {
        let d = tmp("check-empty");
        let f = d.join(DB_FILE);
        filled(&f, "verloren");
        overwrite(&f, 0, 100);
        let r = check(&f).unwrap().expect("beschädigt");
        assert!(!r.restored);
        assert!(!f.exists());
        assert_eq!(moved_files(&d).len(), 1);
        let c = open(&f).unwrap();
        assert_eq!(meta_get(&c, "k00001").unwrap(), None);
        // eine beschädigte Sicherung wird nicht zurückgeholt
        drop(c);
        filled(&f, "x");
        assert!(backup_daily(&f).unwrap());
        overwrite(&backup_file(&f), 0, 100);
        overwrite(&f, 0, 100);
        let r = check(&f).unwrap().expect("beschädigt");
        assert!(!r.restored);
        assert!(!f.exists());
        let _ = std::fs::remove_dir_all(d);
    }
}
