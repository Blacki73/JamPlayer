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
//!   jeder in einer Transaktion. Eine neuere Datenbank als bekannt wird nicht angefasst
//!   ([`Error::TooNew`]).
#![forbid(unsafe_code)]

pub mod paths;

use std::path::Path;

pub use rusqlite;
use rusqlite::Connection;

/// Name der Datenbankdatei im Konfigurationsordner.
pub const DB_FILE: &str = "jamplayer.db";

/// Schritte: Eintrag k hebt Version k auf k + 1 (Version 0 = leere Datei).
pub const MIGRATIONS: &[&str] = &[SCHEMA_V1];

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
    // WAL: Leser blockieren Schreiber nicht; FULL: jede Transaktion ist nach dem Ende auf der
    // Platte (auch beim Sichern nach einer Panik)
    c.pragma_update(None, "journal_mode", "WAL")?;
    c.pragma_update(None, "synchronous", "FULL")?;
    c.pragma_update(None, "foreign_keys", "ON")?;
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
    for v in from..target {
        let tx = c.transaction()?;
        tx.execute_batch(steps[v as usize])?;
        tx.pragma_update(None, "user_version", v + 1)?;
        tx.commit()?;
    }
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
        let steps = [SCHEMA_V1, "CREATE TABLE neu(x);"];
        assert_eq!(migrate(&mut c, &steps).unwrap(), 1);
        assert_eq!(migrate(&mut c, &steps).unwrap(), 2);
        drop(c);
        assert!(matches!(open(&f), Err(Error::TooNew(2))));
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
}
