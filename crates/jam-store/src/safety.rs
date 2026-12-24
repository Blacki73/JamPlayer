//! Sicherung und Prüfung der Datenbank (H5e, Antwort 474).
//!
//! - [`backup`]: Kopie `jamplayer.db.bak` über `VACUUM INTO` in die Zwischendatei
//!   `jamplayer.db.bak.tmp`, `fsync`, Umbenennen – eine halbe Sicherung gibt es nie.
//! - [`backup_daily`]: beim Beenden, wenn die Sicherung fehlt oder älter als [`BACKUP_EVERY`]
//!   ist.
//! - [`check`]: beim Start `PRAGMA quick_check`. Ist die Datei beschädigt (oder gar keine
//!   Datenbank), wird sie samt WAL als `jamplayer.db.defekt-<Zeit>` beiseitegelegt und aus der
//!   Sicherung wiederhergestellt, falls diese in Ordnung ist; sonst beginnt die Datenbank leer.

use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{Connection, ErrorCode};

use crate::{path_bytes, Error, Result};

/// Höchstens so oft sichert [`backup_daily`].
pub const BACKUP_EVERY: Duration = Duration::from_secs(24 * 60 * 60);

/// Was [`check`] mit einer beschädigten Datei getan hat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recovery {
    /// Befund (`quick_check` bzw. Fehler beim Öffnen)
    pub problem: String,
    /// neuer Name der beschädigten Datei
    pub moved: PathBuf,
    /// aus der Sicherung wiederhergestellt (sonst leer)
    pub restored: bool,
}

fn suffixed(p: &Path, suffix: &str) -> PathBuf {
    let mut s = p.as_os_str().to_owned();
    s.push(suffix);
    PathBuf::from(s)
}

/// Ort der Sicherung zu `db` (`jamplayer.db.bak`).
pub fn backup_file(db: &Path) -> PathBuf {
    suffixed(db, ".bak")
}

fn sync_file(p: &Path) -> std::io::Result<()> {
    std::fs::OpenOptions::new().write(true).open(p)?.sync_all()
}

/// Sicherung von `db` über die offene Verbindung `c` schreiben (Zwischendatei, Umbenennen).
pub fn backup(c: &Connection, db: &Path) -> Result<()> {
    let tmp = suffixed(db, ".bak.tmp");
    let _ = std::fs::remove_file(&tmp);
    let r = c
        .execute("VACUUM INTO CAST(?1 AS TEXT)", [path_bytes(&tmp)])
        .map_err(Error::from)
        .and_then(|_| Ok(sync_file(&tmp)?))
        .and_then(|_| Ok(std::fs::rename(&tmp, backup_file(db))?));
    if r.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    r
}

/// Beim Beenden: sichern, wenn noch keine Sicherung da oder sie älter als [`BACKUP_EVERY`]
/// ist; liefert, ob gesichert wurde. Ohne Datenbank nichts.
pub fn backup_daily(db: &Path) -> Result<bool> {
    if !db.is_file() {
        return Ok(false);
    }
    let fresh = std::fs::metadata(backup_file(db))
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|age| age < BACKUP_EVERY);
    if fresh {
        return Ok(false);
    }
    let c = Connection::open(db)?;
    c.busy_timeout(Duration::from_secs(10))?;
    backup(&c, db)?;
    Ok(true)
}

/// Ist die Datei in Ordnung? `Ok(None)` ja, `Ok(Some(befund))` beschädigt; andere Fehler
/// (z. B. gesperrt) sind kein Befund.
fn quick_check(db: &Path) -> Result<Option<String>> {
    let run = || -> rusqlite::Result<Vec<String>> {
        let c = Connection::open(db)?;
        c.busy_timeout(Duration::from_secs(10))?;
        let rows = c
            .prepare("PRAGMA quick_check")?
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    };
    match run() {
        Ok(rows) if rows == ["ok"] => Ok(None),
        Ok(rows) => Ok(Some(rows.join("; "))),
        Err(rusqlite::Error::SqliteFailure(e, m))
            if matches!(e.code, ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt) =>
        {
            Ok(Some(m.unwrap_or_else(|| e.to_string())))
        }
        Err(e) => Err(e.into()),
    }
}

/// Zeitstempel für den Dateinamen (Ortszeit, `JJJJMMTT-hhmmss`).
fn stamp() -> String {
    Connection::open_in_memory()
        .and_then(|c| {
            c.query_row(
                "SELECT strftime('%Y%m%d-%H%M%S', 'now', 'localtime')",
                [],
                |r| r.get(0),
            )
        })
        .unwrap_or_else(|_| "unbekannt".into())
}

/// Beim Start prüfen (vor dem ersten [`crate::open`]); siehe Modulbeschreibung. `Ok(None)`:
/// in Ordnung oder noch nicht vorhanden.
pub fn check(db: &Path) -> Result<Option<Recovery>> {
    if !db.is_file() {
        return Ok(None);
    }
    let Some(problem) = quick_check(db)? else {
        return Ok(None);
    };
    let mut moved = suffixed(db, &format!(".defekt-{}", stamp()));
    for k in 2.. {
        if !moved.exists() {
            break;
        }
        moved = suffixed(db, &format!(".defekt-{}-{k}", stamp()));
    }
    std::fs::rename(db, &moved)?;
    // das WAL gehört zur beschädigten Datei (nie auf eine andere anwenden)
    let wal = suffixed(db, "-wal");
    if wal.exists() {
        std::fs::rename(&wal, suffixed(&moved, "-wal"))?;
    }
    let _ = std::fs::remove_file(suffixed(db, "-shm"));
    let restored = restore(db)?;
    Ok(Some(Recovery {
        problem,
        moved,
        restored,
    }))
}

/// Sicherung als `db` zurückholen, wenn sie in Ordnung ist (über eine geprüfte Kopie).
fn restore(db: &Path) -> Result<bool> {
    let bak = backup_file(db);
    if !bak.is_file() {
        return Ok(false);
    }
    let tmp = suffixed(db, ".restore.tmp");
    std::fs::copy(&bak, &tmp)?;
    let ok = matches!(quick_check(&tmp), Ok(None));
    for side in ["-wal", "-shm"] {
        let _ = std::fs::remove_file(suffixed(&tmp, side));
    }
    if !ok {
        let _ = std::fs::remove_file(&tmp);
        return Ok(false);
    }
    sync_file(&tmp)?;
    std::fs::rename(&tmp, db)?;
    Ok(true)
}
