//! H5d: Sitzung in der SQLite-Datenbank – Hin und zurück nach Änderungen, nur geänderte
//! Zeilen, Übernahme von `session.json`, neuere Version. Alle Daten synthetisch.

use std::path::PathBuf;
use std::time::Duration;

use jam_playlist::Entry;
use jam_session::state::{sessdb, SessionState};

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> TempDir {
        let d = std::env::temp_dir().join(format!("jam-sessdb-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        TempDir(d)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn entries(n: usize, tag: &str) -> Vec<Entry> {
    (0..n)
        .map(|i| Entry {
            title: Some(format!("{tag} {i}")),
            duration: Some(Duration::from_millis(1000 + i as u64)),
            disabled: i % 7 == 0,
            ..Entry::file(format!("/m/{tag}/{i}.flac"))
        })
        .collect()
}

/// Änderungen schreiben nur ihre Zeilen; nach jedem Schritt liefert das Lesen (auch in einer
/// frischen Verbindung) genau den gespeicherten Zustand.
#[test]
fn roundtrip_and_only_changed_rows() {
    let d = TempDir::new("rt");
    let db = d.0.join("jamplayer.db");
    let written = || sessdb::last_written(&db);
    let mut st = SessionState::default();
    st.volume = 0.25;
    st.skin = Some(PathBuf::from("/s/x.acs5"));
    let mut a = entries(500, "a");
    let b = entries(20, "b");
    st.set_playlists(vec![("A".into(), a.clone()), ("B".into(), b.clone())]);
    st.save(&db).unwrap();
    assert_eq!(written(), 1 + 2 + 520);
    let back = SessionState::load(&db).unwrap().unwrap();
    assert_eq!(back, st);
    // ein Eintrag geändert
    a[250].title = Some("neu".into());
    st.set_playlists(vec![("A".into(), a.clone()), ("B".into(), b.clone())]);
    st.save(&db).unwrap();
    assert_eq!(written(), 1);
    // nichts geändert
    st.save(&db).unwrap();
    assert_eq!(written(), 0);
    // nur die Lautstärke
    st.volume = 0.5;
    st.save(&db).unwrap();
    assert_eq!(written(), 1);
    // angehängt und gekürzt, zweite Playlist entfernt
    a.push(Entry::file("/m/x.flac"));
    st.set_playlists(vec![("A".into(), a.clone())]);
    st.save(&db).unwrap();
    assert_eq!(written(), 2, "Kopf (Anzahl) und ein Eintrag");
    assert_eq!(SessionState::load(&db).unwrap().unwrap(), st);
    a.truncate(10);
    st.set_playlists(vec![("A".into(), a.clone()), ("C".into(), Vec::new())]);
    st.save(&db).unwrap();
    assert_eq!(SessionState::load(&db).unwrap().unwrap(), st);
    // umbenannt
    st.set_playlists(vec![("Ä".into(), a), ("C".into(), Vec::new())]);
    st.save(&db).unwrap();
    assert_eq!(written(), 1);
    let back = SessionState::load(&db).unwrap().unwrap();
    assert_eq!(back, st);
    assert_eq!(back.playlist_entries(0)[0].title.as_deref(), Some("a 0"));
    assert!(back.playlist_entries(0)[0].disabled);
}

/// Erster Start: `session.json` daneben wird übernommen (Datei bleibt); danach gilt die
/// Datenbank. Neuere Version: Fehler.
#[test]
fn import_legacy_and_version() {
    let d = TempDir::new("import");
    let db = d.0.join("jamplayer.db");
    assert_eq!(SessionState::load(&db).unwrap(), None);
    let mut st = SessionState::default();
    st.set_playlists(vec![("Alt".into(), entries(3, "alt"))]);
    st.save(&d.0.join("session.json")).unwrap();
    let got = SessionState::load(&db).unwrap().unwrap();
    assert_eq!(got, st);
    assert!(d.0.join("session.json").exists());
    // JSON ändern: nicht noch einmal übernommen
    let mut other = SessionState::default();
    other.set_playlists(vec![("Anders".into(), Vec::new())]);
    other.save(&d.0.join("session.json")).unwrap();
    assert_eq!(SessionState::load(&db).unwrap().unwrap(), st);
    // neuere Schemaversion der Datenbank
    {
        let c = jam_store::rusqlite::Connection::open(&db).unwrap();
        c.pragma_update(None, "user_version", 42).unwrap();
    }
    assert!(matches!(
        SessionState::load(&db),
        Err(jam_session::state::Error::Version(42))
    ));
    jam_session::state::keep_backup(&db).unwrap();
    assert!(!d.0.join("jamplayer.db.bak").exists());
}
