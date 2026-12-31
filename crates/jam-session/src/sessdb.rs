//! Sitzung in der gemeinsamen SQLite-Datenbank (H5d): übriger Zustand als eine Zeile
//! (`sess_state`), je Playlist eine Zeile (`sess_playlist`: Name, Sperre, intelligente
//! Playlist), je Eintrag eine Zeile (`sess_entry`), jeweils JSON wie in `session.json`.
//!
//! **Nur Änderungen schreiben:** Nach dem Lesen bzw. Speichern merkt sich das Programm je
//! Datenbank die Prüfwerte aller Zeilen. Beim nächsten Speichern werden nur Zeilen mit
//! anderem Prüfwert geschrieben (eine Transaktion; die Playlist an Stelle k, ihre Einträge an
//! Stelle i). Ohne bekannten Stand (erstes Speichern ohne vorheriges Lesen) wird alles neu
//! geschrieben.
//!
//! **Übernahme:** hat die Datenbank noch keine Sitzung, liest [`load`] eine `session.json`
//! im selben Ordner (bisheriger Standardort) und schreibt sie in die Datenbank; die Datei
//! bleibt liegen.

use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use jam_store::rusqlite::{params, Connection, OptionalExtension};

use super::{EntryState, Error, PlaylistState, SessionState, VERSION};

/// Bisheriger Name der Sitzungsdatei (wird beim ersten Lesen übernommen).
pub const LEGACY_FILE: &str = "session.json";

/// Prüfwerte des zuletzt gelesenen bzw. geschriebenen Stands.
#[derive(Debug, Clone, Default)]
struct Known {
    state: u64,
    /// je Playlist: Prüfwert der Kopfzeile, Prüfwerte der Einträge
    playlists: Vec<(u64, Vec<u64>)>,
    /// beim letzten Speichern geschriebene Zeilen
    written: usize,
}

static KNOWN: Mutex<Option<HashMap<PathBuf, Known>>> = Mutex::new(None);

/// Zahl der beim letzten [`save`] nach `path` geschriebenen Zeilen (Tests, Messungen).
pub fn last_written(path: &Path) -> usize {
    let g = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    g.as_ref()
        .and_then(|m| m.get(path))
        .map_or(0, |k| k.written)
}

fn known_take(path: &Path) -> Option<Known> {
    let mut g = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    g.get_or_insert_with(HashMap::new).remove(path)
}

fn known_put(path: &Path, k: Known) {
    let mut g = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    g.get_or_insert_with(HashMap::new)
        .insert(path.to_path_buf(), k);
}

fn digest(s: &str) -> u64 {
    let mut h = DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

fn err(e: jam_store::Error) -> Error {
    match e {
        jam_store::Error::Io(e) => Error::Io(e),
        jam_store::Error::TooNew(v) => Error::Version(v),
        jam_store::Error::Sql(e) => Error::Format(e.to_string()),
    }
}

fn sql(e: jam_store::rusqlite::Error) -> Error {
    Error::Format(e.to_string())
}

/// Zustand ohne Playlists (Zeile `sess_state`).
fn head(s: &SessionState) -> SessionState {
    SessionState {
        version: s.version,
        playlists: Vec::new(),
        active: s.active,
        current: s.current,
        position_ns: s.position_ns,
        repeat: s.repeat,
        shuffle: s.shuffle,
        queue: s.queue.clone(),
        bookmarks: s.bookmarks.clone(),
        volume: s.volume,
        dsp: s.dsp,
        playback: s.playback,
        skin: s.skin.clone(),
        equalizer_window: s.equalizer_window,
        windows: s.windows.clone(),
        close_to_tray: s.close_to_tray,
    }
}

fn playlist_head(p: &PlaylistState) -> String {
    serde_json::to_string(&PlaylistState {
        name: p.name.clone(),
        locked: p.locked,
        smart: p.smart,
        group_by_album: p.group_by_album,
        entries: Vec::new(),
    })
    .unwrap_or_default()
}

/// Sitzung schreiben (nur geänderte Zeilen, siehe Modul).
pub fn save(path: &Path, s: &SessionState) -> Result<(), Error> {
    let c = jam_store::open(path).map_err(err)?;
    let old = known_take(path);
    let mut next = Known::default();
    let mut written = 0usize;
    let tx = c.unchecked_transaction().map_err(sql)?;
    let state = serde_json::to_string(&head(s)).map_err(|e| Error::Format(e.to_string()))?;
    next.state = digest(&state);
    if old.is_none() {
        tx.execute_batch("DELETE FROM sess_entry; DELETE FROM sess_playlist;")
            .map_err(sql)?;
    }
    if old.as_ref().map(|k| k.state) != Some(next.state) {
        tx.execute(
            "INSERT OR REPLACE INTO sess_state(id, data) VALUES (1, ?1)",
            [&state],
        )
        .map_err(sql)?;
        written += 1;
    }
    {
        let mut put_pl = tx
            .prepare_cached(
                "INSERT OR REPLACE INTO sess_playlist(pos, data, entries) VALUES (?1, ?2, ?3)",
            )
            .map_err(sql)?;
        let mut put_e = tx
            .prepare_cached(
                "INSERT OR REPLACE INTO sess_entry(playlist, pos, data) VALUES (?1, ?2, ?3)",
            )
            .map_err(sql)?;
        let mut cut = tx
            .prepare_cached("DELETE FROM sess_entry WHERE playlist = ?1 AND pos >= ?2")
            .map_err(sql)?;
        for (k, p) in s.playlists.iter().enumerate() {
            let before = old.as_ref().and_then(|o| o.playlists.get(k));
            let h = playlist_head(p);
            let hd = digest(&h);
            let n = p.entries.len();
            if before.is_none_or(|(bh, be)| *bh != hd || be.len() != n) {
                put_pl
                    .execute(params![k as i64, h, n as i64])
                    .map_err(sql)?;
                written += 1;
            }
            let mut hashes = Vec::with_capacity(n);
            // ein Puffer für alle Einträge (50 000 Einträge: keine 50 000 Zuteilungen)
            let mut buf: Vec<u8> = Vec::with_capacity(512);
            for (i, e) in p.entries.iter().enumerate() {
                buf.clear();
                serde_json::to_writer(&mut buf, e).map_err(|e| Error::Format(e.to_string()))?;
                let data = std::str::from_utf8(&buf).map_err(|e| Error::Format(e.to_string()))?;
                let d = digest(data);
                if before.and_then(|(_, be)| be.get(i)) != Some(&d) {
                    put_e
                        .execute(params![k as i64, i as i64, data])
                        .map_err(sql)?;
                    written += 1;
                }
                hashes.push(d);
            }
            if before.is_some_and(|(_, be)| be.len() > n) {
                cut.execute(params![k as i64, n as i64]).map_err(sql)?;
            }
            next.playlists.push((hd, hashes));
        }
        let count = s.playlists.len() as i64;
        tx.execute("DELETE FROM sess_playlist WHERE pos >= ?1", [count])
            .map_err(sql)?;
        tx.execute("DELETE FROM sess_entry WHERE playlist >= ?1", [count])
            .map_err(sql)?;
    }
    tx.commit().map_err(sql)?;
    next.written = written;
    known_put(path, next);
    Ok(())
}

/// Sitzung lesen; `Ok(None)` ohne gespeicherte Sitzung (und ohne `session.json` daneben).
pub fn load(path: &Path) -> Result<Option<SessionState>, Error> {
    let c = jam_store::open(path).map_err(err)?;
    match read(&c, path)? {
        Some(s) => Ok(Some(s)),
        None => import_legacy(path),
    }
}

/// Erster Start: `session.json` im selben Ordner übernehmen (Datei bleibt liegen).
fn import_legacy(path: &Path) -> Result<Option<SessionState>, Error> {
    let Some(old) = path.parent().map(|d| d.join(LEGACY_FILE)) else {
        return Ok(None);
    };
    let text = match std::fs::read_to_string(&old) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(Error::Io(e)),
    };
    let s = SessionState::from_json(&text)?;
    save(path, &s)?;
    eprintln!("Sitzung übernommen aus {}", old.display());
    Ok(Some(s))
}

fn read(c: &Connection, path: &Path) -> Result<Option<SessionState>, Error> {
    let Some(state): Option<String> = c
        .query_row("SELECT data FROM sess_state WHERE id = 1", [], |r| r.get(0))
        .optional()
        .map_err(sql)?
    else {
        return Ok(None);
    };
    let mut s: SessionState =
        serde_json::from_str(&state).map_err(|e| Error::Format(e.to_string()))?;
    if s.version > VERSION {
        return Err(Error::Version(s.version));
    }
    let mut known = Known {
        state: digest(&state),
        ..Known::default()
    };
    let mut st = c
        .prepare("SELECT data FROM sess_playlist ORDER BY pos")
        .map_err(sql)?;
    let heads = st
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(sql)?
        .collect::<Result<Vec<String>, _>>()
        .map_err(sql)?;
    for h in &heads {
        let p: PlaylistState = serde_json::from_str(h).map_err(|e| Error::Format(e.to_string()))?;
        known.playlists.push((digest(h), Vec::new()));
        s.playlists.push(p);
    }
    let mut st = c
        .prepare("SELECT playlist, data FROM sess_entry ORDER BY playlist, pos")
        .map_err(sql)?;
    let rows = st
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))
        .map_err(sql)?;
    for row in rows {
        let (k, data) = row.map_err(sql)?;
        let Some(p) = usize::try_from(k).ok().and_then(|k| s.playlists.get_mut(k)) else {
            continue;
        };
        let e: EntryState =
            serde_json::from_str(&data).map_err(|e| Error::Format(e.to_string()))?;
        p.entries.push(e);
        known.playlists[k as usize].1.push(digest(&data));
    }
    known_put(path, known);
    Ok(Some(s))
}

/// WAL in die Hauptdatei übertragen (beim Beenden und nach dem Sichern bei einer Panik).
pub fn checkpoint(path: &Path) {
    if let Ok(c) = Connection::open(path) {
        jam_store::checkpoint(&c);
    }
}
