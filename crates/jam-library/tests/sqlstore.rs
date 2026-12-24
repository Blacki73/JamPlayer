//! H5d: Bibliothek in der SQLite-Datenbank – Hin und zurück, nur Änderungen schreiben, Suche
//! mit Index gleich der Suche im Speicher, Übernahme der JSON-Datei, neuere Datenbank. Alle
//! Daten synthetisch.

use std::path::{Path, PathBuf};

use jam_library::model::Tags;
use jam_library::{Cover, Filter, GroupBy, Library, LibraryService, Scanned, Sort, SortKey};

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> TempDir {
        let d = std::env::temp_dir().join(format!("jam-libdb-{tag}-{}", std::process::id()));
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

const ARTISTS: &[&str] = &["ABBA", "Ärzte", "The Beatles", "Ömer", "größenwahn", "  "];

fn scanned(i: usize) -> Scanned {
    let a = ARTISTS[i % ARTISTS.len()];
    Scanned {
        path: PathBuf::from(format!("/m/{a}/Album {}/{i:03} Lied Nr. {i}.flac", i / 7)),
        size: 1000 + i as u64,
        mtime_ns: 5,
        fingerprint: u64::MAX - i as u64,
        format: Some("FLAC".into()),
        duration_ms: (!i.is_multiple_of(5)).then_some(1000 * i as u64),
        tags: Tags {
            title: if i.is_multiple_of(9) {
                String::new()
            } else {
                format!("Titel {i} Straße")
            },
            artist: a.into(),
            album: format!("Album {}", i / 7).into(),
            album_artist: if i.is_multiple_of(4) {
                "Viele".into()
            } else {
                "".into()
            },
            genre: ["Rock", "Pop", "Jazz"][i % 3].into(),
            year: format!("{}-05-01", 1970 + i % 30).into(),
            track: Some((i % 12) as u32),
        },
        cover: match i % 3 {
            0 => Cover::None,
            1 => Cover::Embedded,
            _ => Cover::File(PathBuf::from(format!("/m/c{i}.jpg"))),
        },
        rating: (i % 6) as u8,
    }
}

fn library(n: usize) -> Library {
    let mut lib = Library::new();
    for i in 0..n {
        lib.apply_scanned(scanned(i), 100 + i as i64);
    }
    lib.record_play(&scanned(3).path, 500);
    lib.remove(&scanned(5).path, 600);
    lib.exclude(&[scanned(6).path], 700);
    let mut s = scanned(10_000);
    s.path = PathBuf::from("/anderswo/x.flac");
    lib.add_unindexed(s, 800);
    lib
}

fn sorted(lib: &Library) -> Vec<jam_library::Track> {
    let mut v = lib.tracks().to_vec();
    v.sort_by_key(|t| t.id);
    v
}

#[test]
fn roundtrip_and_only_changes() {
    let d = TempDir::new("rt");
    let db = d.0.join("jamplayer.db");
    let mut lib = library(60);
    lib.save(&db).unwrap();
    assert!(lib.change_log().is_empty());
    let mut back = Library::load(&db).unwrap();
    assert!(back.has_index());
    assert_eq!(sorted(&back), sorted(&lib));
    assert_eq!(back.orphans(), lib.orphans());
    assert!(back.is_excluded(&scanned(6).path));
    assert_eq!(back.len_all(), lib.len_all());
    // eine Änderung: genau ein Titel zu schreiben
    assert!(back.record_play(&scanned(7).path, 900));
    assert_eq!(back.change_log().len(), 1);
    assert_eq!(back.pending().upsert_len(), 1);
    back.save(&db).unwrap();
    assert!(back.change_log().is_empty());
    // neuer Titel, entfernter Titel, Bewertung
    back.apply_scanned(scanned(100), 1000);
    back.remove(&scanned(8).path, 1000);
    back.set_rating(&scanned(9).path, 4);
    back.include_under(Path::new("/m"));
    assert_eq!(back.pending().upsert_len(), 2);
    back.save(&db).unwrap();
    let again = Library::load(&db).unwrap();
    assert_eq!(sorted(&again), sorted(&back));
    assert_eq!(again.orphans(), back.orphans());
    assert!(!again.is_excluded(&scanned(6).path));
    let t = again.get(&scanned(7).path).unwrap();
    assert_eq!((t.stats.play_count, t.stats.last_played), (1, Some(900)));
    assert_eq!(again.rating(&scanned(9).path), Some(4));
    // neue Kennungen bleiben eindeutig
    let mut again = again;
    let id = again.apply_scanned(scanned(101), 1);
    assert!(sorted(&back).iter().all(|t| t.id != id));
}

/// Suche und Gruppen mit Index liefern genau das, was die Suche im Speicher liefert – auch
/// mit ungespeicherten Änderungen, kurzen Wörtern, Umlauten, Großschreibung, Ziffern.
#[test]
fn search_with_index_equals_memory() {
    let d = TempDir::new("search");
    let db = d.0.join("jamplayer.db");
    let mut mem = library(300);
    mem.save(&db).unwrap();
    let mut idx = Library::load(&db).unwrap();
    // ungespeichert: neuer Titel und geänderter Titel (alter Text darf nicht mehr treffen)
    for lib in [&mut mem, &mut idx] {
        let mut s = scanned(20);
        s.tags.title = "Ganz Neuer Name".into();
        lib.apply_scanned(s, 1);
        let mut s = scanned(1000);
        s.tags.title = "Zusatz Quark".into();
        lib.apply_scanned(s, 1);
    }
    let mem_json = Library::from_json(&mem.to_json()).unwrap().0;
    let queries = [
        "titel 1",
        "TITEL 12",
        "straße",
        "STRASSE",
        "ärz",
        "ÄRZTE",
        "öme",
        "größe",
        "lied nr. 2",
        "neuer",
        "titel 20",
        "quark",
        "ab",
        "1985",
        "viele",
        "flac",
        "rock pop",
        "\"",
        "a\"b",
        "nichts dergleichen",
    ];
    for q in queries {
        let f = Filter::text(q);
        let sort = [Sort::asc(SortKey::Title)];
        let a: Vec<_> = mem_json
            .query(&f, &sort)
            .iter()
            .map(|t| t.path.clone())
            .collect();
        let b: Vec<_> = idx
            .query(&f, &sort)
            .iter()
            .map(|t| t.path.clone())
            .collect();
        assert_eq!(a, b, "Suche {q:?}");
        for by in [GroupBy::Artist, GroupBy::Album, GroupBy::Year] {
            assert_eq!(mem_json.groups(by, &f), idx.groups(by, &f), "Gruppen {q:?}");
        }
    }
    assert!(!idx.query(&Filter::text("neuer name"), &[]).is_empty());
}

/// Erster Start: `library.json` wird übernommen (Datei bleibt), danach nicht noch einmal;
/// eine neuere Datenbank wird nicht überschrieben.
#[test]
fn import_json_once_and_too_new() {
    let d = TempDir::new("import");
    let json = d.0.join("alt/library/library.json");
    let db = d.0.join("config/jamplayer.db");
    let mut lib = library(40);
    lib.save(&json).unwrap();
    {
        let (s, warn) = LibraryService::open_importing(Some(db.clone()), Some(&json));
        assert_eq!(warn, None);
        assert_eq!(s.read(sorted), sorted(&lib));
        s.record_play(&scanned(11).path);
        s.shutdown();
    }
    assert!(json.exists(), "alte Datei bleibt");
    // JSON ändern: wird nicht noch einmal übernommen
    let mut other = Library::new();
    other.apply_scanned(scanned(1), 1);
    other.save(&json).unwrap();
    {
        let (s, _) = LibraryService::open_importing(Some(db.clone()), Some(&json));
        assert_eq!(s.read(|l| l.len_all()), lib.len_all());
        assert_eq!(
            s.read(|l| l.get(&scanned(11).path).unwrap().stats.play_count),
            1
        );
    }
    // neuere Version: nur im Speicher, Datei unverändert
    {
        let c = jam_store::rusqlite::Connection::open(&db).unwrap();
        c.pragma_update(None, "user_version", 99).unwrap();
    }
    let files = |db: &Path| {
        let mut wal = db.as_os_str().to_owned();
        wal.push("-wal");
        (
            std::fs::read(db).unwrap(),
            std::fs::read(PathBuf::from(wal)).ok(),
        )
    };
    let before = files(&db);
    let (s, warn) = LibraryService::open_importing(Some(db.clone()), Some(&json));
    assert!(warn.unwrap().contains("99"));
    s.write(|l| l.apply_scanned(scanned(3), 1));
    s.shutdown();
    assert_eq!(files(&db), before);
}
