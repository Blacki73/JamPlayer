//! H5e (Antwort 480): Übernahme der `library.json` im Hintergrund – die Bibliothek steht
//! sofort bereit, die Marke kommt erst mit dem Abschluss, ein Abbruch wiederholt die
//! Übernahme beim nächsten Start, Änderungen in der Zwischenzeit bleiben erhalten. Dazu der
//! Neuaufbau des Suchindex nach der Migration. Eigene Testdatei: die Prüfhilfen
//! (`test_hooks`) gelten für den ganzen Prozess, die Tests laufen deshalb nacheinander.

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Mutex;

use jam_library::model::Tags;
use jam_library::sqlstore::{test_hooks, LibraryDb, META_CREATED};
use jam_library::{Filter, Library, LibraryService, Scanned};

static SERIAL: Mutex<()> = Mutex::new(());

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> TempDir {
        let d = std::env::temp_dir().join(format!("jam-libbg-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        TempDir(d)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
        test_hooks::FAIL_AFTER.store(0, Ordering::Relaxed);
        test_hooks::DELAY_MS.store(0, Ordering::Relaxed);
    }
}

fn scanned(i: usize) -> Scanned {
    Scanned {
        path: PathBuf::from(format!("/m/Interpret {}/{i:04} Lied {i}.flac", i % 7)),
        size: 1000 + i as u64,
        mtime_ns: 5,
        fingerprint: 77 + i as u64,
        duration_ms: Some(1000 * i as u64),
        tags: Tags {
            title: format!("Lied {i}"),
            artist: format!("Interpret {}", i % 7).into(),
            ..Tags::default()
        },
        ..Scanned::default()
    }
}

/// `library.json` mit `n` Titeln am bisherigen Ort.
fn legacy(d: &TempDir, n: usize) -> PathBuf {
    let json = d.0.join("alt/library/library.json");
    let mut lib = Library::new();
    for i in 0..n {
        lib.apply_scanned(scanned(i), 10);
    }
    lib.save(&json).unwrap();
    json
}

fn created(db: &Path) -> Option<String> {
    let c = jam_store::open(db).unwrap();
    jam_store::meta_get(&c, META_CREATED).unwrap()
}

/// Abbruch mitten im Schreiben (die Transaktion wird nie abgeschlossen, wie beim Abbruch des
/// Programms): keine Marke, keine Titel in der Datenbank; der nächste Start übernimmt erneut
/// und vollständig.
#[test]
fn aborted_import_is_repeated() {
    let _one = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let d = TempDir::new("abort");
    let json = legacy(&d, 3000);
    let db = d.0.join("config/jamplayer.db");
    test_hooks::FAIL_AFTER.store(1500, Ordering::Relaxed);
    {
        let (s, warn) = LibraryService::open_importing(Some(db.clone()), Some(&json));
        assert_eq!(warn, None);
        // sofort da (aus JSON gelesen)
        assert_eq!(s.read(Library::len), 3000);
        s.wait_import();
        assert!(!s.importing());
        // auch das Speichern beim Beenden bricht ab
        s.shutdown();
    }
    assert_eq!(created(&db), None);
    let n: i64 = jam_store::open(&db)
        .unwrap()
        .query_row("SELECT count(*) FROM lib_track", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 0);
    // nächster Start: erneut übernommen
    test_hooks::FAIL_AFTER.store(0, Ordering::Relaxed);
    {
        let (s, _) = LibraryService::open_importing(Some(db.clone()), Some(&json));
        s.wait_import();
        assert!(s.read(|l| l.change_log().is_empty()));
    }
    assert!(created(&db).unwrap().starts_with("übernommen aus"));
    let back = Library::load(&db).unwrap();
    assert_eq!(back.len(), 3000);
    assert_eq!(back.query(&Filter::text("lied 2999"), &[]).len(), 1);
}

/// Während der Übernahme: Statuszeile meldet sie, die Suche geht (ohne Index), Änderungen
/// (Wiedergabe, Entfernen, neuer Titel) gehen nicht verloren; die Marke steht erst danach.
#[test]
fn changes_during_import_survive() {
    let _one = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let d = TempDir::new("during");
    let json = legacy(&d, 2500);
    let db = d.0.join("config/jamplayer.db");
    test_hooks::DELAY_MS.store(400, Ordering::Relaxed);
    {
        let (s, _) = LibraryService::open_importing(Some(db.clone()), Some(&json));
        assert!(s.importing());
        assert!(s.progress().importing);
        assert_eq!(created(&db), None);
        assert_eq!(
            s.read(|l| l.query(&Filter::text("lied 1234"), &[]).len()),
            1
        );
        assert!(s.record_play(&scanned(7).path));
        // Entfernen speichert sonst sofort – hier wartet es nicht auf die Übernahme
        let t = std::time::Instant::now();
        assert_eq!(s.exclude(&[scanned(8).path]), 1);
        assert!(s.importing(), "{:?}", t.elapsed());
        s.write(|l| l.apply_scanned(scanned(9000), 20));
        s.wait_import();
        assert!(!s.progress().importing);
        assert!(created(&db).is_some());
        // die Änderungen stehen noch aus und kommen mit dem nächsten Speichern
        s.save();
        assert!(s.read(|l| l.change_log().is_empty()));
    }
    let back = Library::load(&db).unwrap();
    assert_eq!(back.len(), 2500);
    assert_eq!(back.get(&scanned(7).path).unwrap().stats.play_count, 1);
    assert!(back.get(&scanned(8).path).is_none());
    assert!(back.is_excluded(&scanned(8).path));
    assert!(back.get(&scanned(9000).path).is_some());
    // Suche mit Index (alles gespeichert) findet den neuen Titel
    assert_eq!(back.query(&Filter::text("lied 9000"), &[]).len(), 1);
}

/// Beenden während der Übernahme: wird zu Ende geschrieben, nichts geht verloren.
#[test]
fn shutdown_waits_for_import() {
    let _one = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let d = TempDir::new("shutdown");
    let json = legacy(&d, 2200);
    let db = d.0.join("config/jamplayer.db");
    test_hooks::DELAY_MS.store(300, Ordering::Relaxed);
    {
        let (s, _) = LibraryService::open_importing(Some(db.clone()), Some(&json));
        assert!(s.record_play(&scanned(1).path));
    }
    test_hooks::DELAY_MS.store(0, Ordering::Relaxed);
    let back = Library::load(&db).unwrap();
    assert_eq!(back.len(), 2200);
    assert_eq!(back.get(&scanned(1).path).unwrap().stats.play_count, 1);
}

/// Migration auf Version 2 (Suchindex leer): nach dem Laden gilt alles als geändert, der
/// Dienst schreibt im Hintergrund neu; danach findet die Suche über den Index.
#[test]
fn index_rebuilt_after_migration() {
    let _one = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let d = TempDir::new("rebuild");
    let db = d.0.join("jamplayer.db");
    let mut lib = Library::new();
    for i in 0..50 {
        lib.apply_scanned(scanned(i), 10);
    }
    lib.save(&db).unwrap();
    {
        // Stand wie nach der Migration: Index leer, Marke gesetzt
        let c = jam_store::open(&db).unwrap();
        c.execute("INSERT INTO lib_fts(lib_fts) VALUES ('delete-all')", [])
            .unwrap();
        jam_store::meta_set(&c, "lib.fts", "neu aufbauen").unwrap();
    }
    let loaded = LibraryDb::open(&db).unwrap().load().unwrap();
    assert!(loaded.change_log().is_all());
    // ohne Index-Treffer gälte „nichts gefunden“ – die Suche prüft deshalb alles
    assert_eq!(loaded.query(&Filter::text("lied 42"), &[]).len(), 1);
    drop(loaded);
    {
        let (s, _) = LibraryService::open_importing(Some(db.clone()), None);
        s.wait_import();
        assert!(s.read(|l| l.change_log().is_empty()));
    }
    let c = jam_store::open(&db).unwrap();
    assert_eq!(jam_store::meta_get(&c, "lib.fts").unwrap(), None);
    let hits: i64 = c
        .query_row(
            "SELECT count(*) FROM lib_fts WHERE lib_fts MATCH '\"d 4\" AND \" 42\"'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(hits >= 1);
    let back = Library::load(&db).unwrap();
    assert!(!back.change_log().is_all());
    assert_eq!(back.query(&Filter::text("lied 42"), &[]).len(), 1);
}
