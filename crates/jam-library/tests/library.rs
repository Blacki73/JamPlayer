//! W1: Bibliothek mit selbst erzeugten Dateien (WAV mit Tags): Einlesen, Ändern, Löschen,
//! Umbenennen, Überwachung, Speichern; Leistung mit 10 000 erzeugten Einträgen ohne
//! Dateizugriff.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use jam_library::model::Tags;
use jam_library::{Cover, Filter, GroupBy, Library, LibraryService, Scanned, Sort, SortKey};
use jam_tags::fileinfo::{self, Stamp, TagFields};

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> TempDir {
        let d = std::env::temp_dir().join(format!("jam-library-{tag}-{}", std::process::id()));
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

/// WAV (Stille, `ms` Millisekunden; `seed` macht den Inhalt verschieden) mit Tags.
fn wav(path: &Path, ms: u32, seed: i16, title: &str, artist: &str, album: &str) {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).unwrap();
    }
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 8000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(path, spec).unwrap();
    for k in 0..(8 * ms) {
        w.write_sample(if k == 0 { seed } else { 0 }).unwrap();
    }
    w.finalize().unwrap();
    let fields = TagFields {
        title: title.into(),
        artist: artist.into(),
        album: album.into(),
        year: "2026".into(),
        track: "3/9".into(),
        ..TagFields::default()
    };
    fileinfo::write_tags(path, Stamp::of(path).unwrap(), &fields).unwrap();
}

fn open(file: &Path, roots: &[&Path]) -> LibraryService {
    let (mut s, warn) = LibraryService::open(Some(file.to_path_buf()));
    assert_eq!(warn, None);
    s.set_debounce(Duration::from_millis(200));
    s.set_folders(roots.iter().map(|r| r.to_path_buf()).collect());
    assert!(s.wait_idle(Duration::from_secs(30)));
    s
}

fn titles(s: &LibraryService) -> Vec<String> {
    s.read(|l| {
        l.query(&Filter::default(), &[Sort::asc(SortKey::Path)])
            .iter()
            .map(|t| t.tags.title.clone())
            .collect()
    })
}

/// Einlesen (Tags, Dauer, Format, Cover), Ändern, Löschen, Umbenennen, Ordner entfernen;
/// inkrementell: nur Geändertes wird gelesen. Speichern und wieder Öffnen.
#[test]
fn index_change_delete_rename() {
    let d = TempDir::new("index");
    let music = d.0.join("Musik");
    let file = d.0.join("data/library/library.json");
    wav(&music.join("a/eins.wav"), 500, 1, "Eins", "Ann", "Alpha");
    wav(&music.join("a/zwei.wav"), 1000, 2, "Zwei", "Ann", "Alpha");
    wav(&music.join("b/drei.wav"), 1500, 3, "Drei", "Bob", "Beta");
    std::fs::write(music.join("a/cover.jpg"), b"jpg").unwrap();
    std::fs::write(music.join("b/notiz.txt"), b"keine Musik").unwrap();
    let s = open(&file, &[&music]);
    assert_eq!(titles(&s), ["Eins", "Zwei", "Drei"]);
    let p = s.progress();
    assert_eq!((p.total, p.done, p.errors, p.cancelled), (3, 3, 0, false));
    let eins = music.join("a/eins.wav");
    s.read(|l| {
        let t = l.get(&eins).unwrap();
        assert_eq!(t.tags.artist, "Ann");
        assert_eq!(t.tags.track, Some(3));
        assert_eq!(t.duration_ms, Some(500));
        assert_eq!(t.format.as_deref(), Some("WAVE (PCM)"));
        assert_eq!(t.cover, Cover::File(music.join("a/cover.jpg")));
        assert_eq!(l.get(&music.join("b/drei.wav")).unwrap().cover, Cover::None);
        assert!(t.stats.added > 0);
    });
    // Statistik und Bewertung
    assert!(s.record_play(&eins));
    assert_eq!(s.set_rating(&eins, 4, false), Ok(true));
    // W3: Dateien außerhalb werden aufgenommen; eine fehlende Datei ist ein Fehler
    assert!(s.set_rating(Path::new("/nicht/da.wav"), 4, false).is_err());
    let zwei = music.join("a/zwei.wav");
    s.set_rating(&zwei, 2, false).unwrap();
    // Nichts geändert: nichts zu lesen
    s.rescan();
    assert!(s.wait_idle(Duration::from_secs(30)));
    assert_eq!(s.progress().total, 0);
    // Ändern (neuer Titel), Löschen, Umbenennen
    std::thread::sleep(Duration::from_millis(20));
    wav(&eins, 500, 1, "Eins neu", "Ann", "Alpha");
    std::fs::remove_file(music.join("b/drei.wav")).unwrap();
    let zwo = music.join("b/zwo.wav");
    std::fs::rename(&zwei, &zwo).unwrap();
    s.rescan();
    assert!(s.wait_idle(Duration::from_secs(30)));
    assert_eq!(s.progress().total, 2);
    assert_eq!(titles(&s), ["Eins neu", "Zwei"]);
    s.read(|l| {
        let t = l.get(&eins).unwrap();
        assert_eq!((t.stats.play_count, t.stats.rating), (1, 4));
        assert_eq!(l.rating(&zwo), Some(2), "Bewertung übersteht Umbenennen");
        assert_eq!(l.get(&zwei), None);
        assert_eq!(l.orphans().len(), 1);
    });
    // Speichern und wieder öffnen
    drop(s);
    assert!(file.exists());
    let (s, _) = LibraryService::open(Some(file.clone()));
    assert_eq!(s.rating(&eins), Some(4));
    assert_eq!(s.read(Library::len), 2);
    // Ordner entfernt: Titel weg, Statistik verwaist
    s.set_folders(vec![music.join("b")]);
    assert!(s.wait_idle(Duration::from_secs(30)));
    assert_eq!(titles(&s), ["Zwei"]);
    s.set_folders(vec![music.clone()]);
    assert!(s.wait_idle(Duration::from_secs(30)));
    assert_eq!(s.rating(&eins), Some(4), "Ordner wieder aufgenommen");
}

/// Abbrechen behält Gelesenes; das nächste Einlesen macht weiter.
#[test]
fn cancel_keeps_progress() {
    let d = TempDir::new("cancel");
    let music = d.0.join("m");
    for k in 0..40 {
        wav(
            &music.join(format!("{k:02}.wav")),
            100,
            k as i16 + 1,
            &format!("T{k}"),
            "",
            "",
        );
    }
    let (s, _) = LibraryService::open(None);
    s.set_folders(vec![music.clone()]);
    s.request_cancel();
    assert!(s.wait_idle(Duration::from_secs(30)));
    let first = s.read(Library::len);
    assert!(s.progress().cancelled || first == 40, "{:?}", s.progress());
    s.rescan();
    assert!(s.wait_idle(Duration::from_secs(30)));
    assert_eq!(s.read(Library::len), 40);
    assert_eq!(s.progress().total, 40 - first);
    assert!(!s.progress().cancelled);
}

fn wait_for(what: &str, f: impl Fn() -> bool) {
    let start = Instant::now();
    while !f() {
        assert!(
            start.elapsed() < Duration::from_secs(15),
            "Zeit abgelaufen: {what}"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Überwachung: neue Datei, neuer Unterordner, Umbenennen (Bewertung bleibt), Ändern,
/// Löschen, gelöschter Ordner.
#[test]
fn watcher_follows_changes() {
    let d = TempDir::new("watch");
    let music = d.0.join("m");
    std::fs::create_dir_all(&music).unwrap();
    let s = open(&d.0.join("lib.json"), &[&music]);
    assert_eq!(s.read(Library::len), 0);
    // neue Datei (erst woanders erzeugt, dann hineinverschoben: wie ein Kopiervorgang)
    let outside = d.0.join("neu.wav");
    wav(&outside, 200, 1, "Neu", "Ann", "");
    let a = music.join("neu.wav");
    std::fs::rename(&outside, &a).unwrap();
    wait_for("neue Datei", || s.read(|l| l.get(&a).is_some()));
    s.set_rating(&a, 5, false).unwrap();
    // neuer Unterordner mit Datei
    let sub = d.0.join("sub");
    wav(&sub.join("x.wav"), 200, 2, "X", "", "");
    std::fs::rename(&sub, music.join("sub")).unwrap();
    let x = music.join("sub/x.wav");
    wait_for("neuer Ordner", || s.read(|l| l.get(&x).is_some()));
    // danach im neuen Ordner angelegte Datei
    let y = music.join("sub/y.wav");
    wav(&y, 200, 3, "Y", "", "");
    wait_for("Datei im neuen Ordner", || s.read(|l| l.get(&y).is_some()));
    // Umbenennen
    let b = music.join("umbenannt.wav");
    std::fs::rename(&a, &b).unwrap();
    wait_for("umbenannt", || {
        s.read(|l| l.get(&b).is_some() && l.get(&a).is_none())
    });
    assert_eq!(s.rating(&b), Some(5));
    // Ändern
    std::thread::sleep(Duration::from_millis(20));
    wav(&b, 200, 1, "Geändert", "Ann", "");
    wait_for("geändert", || {
        s.read(|l| l.get(&b).is_some_and(|t| t.tags.title == "Geändert"))
    });
    assert_eq!(s.rating(&b), Some(5));
    // Löschen, Ordner löschen
    std::fs::remove_file(&b).unwrap();
    wait_for("gelöscht", || s.read(|l| l.get(&b).is_none()));
    std::fs::remove_dir_all(music.join("sub")).unwrap();
    wait_for("Ordner gelöscht", || s.read(Library::is_empty));
}

fn synthetic(k: usize) -> Scanned {
    const GENRES: [&str; 7] = ["Rock", "Pop", "Jazz", "Klassik", "Folk", "Metal", "Blues"];
    // 500 Interpreten mit je zwei Alben zu zehn Titeln
    let artist = format!("Interpret {:03}", k / 20);
    let album = format!("Album {:04}", k / 10);
    Scanned {
        path: PathBuf::from(format!(
            "/musik/{artist}/{album}/{:02} Lied {k}.flac",
            k % 10
        )),
        size: 1_000_000 + k as u64,
        mtime_ns: 1,
        fingerprint: k as u64,
        format: Some("FLAC".into()),
        duration_ms: Some(120_000 + (k as u64 * 7919) % 300_000),
        tags: Tags {
            title: format!("Lied Nummer {k}"),
            artist: artist.into(),
            album: album.into(),
            album_artist: Default::default(),
            genre: GENRES[k % GENRES.len()].into(),
            year: format!("{}", 1960 + k % 60).into(),
            track: Some((k % 10) as u32 + 1),
        },
        cover: Cover::Embedded,
        rating: 0,
    }
}

/// Leistung: 10 000 Einträge über die Testschnittstelle (ohne Dateien); jede Abfrage unter
/// 50 ms (auch im Testbau ohne Optimierung). Speichern und Laden bleiben im Rahmen.
#[test]
fn ten_thousand_entries() {
    let mut lib = Library::new();
    let start = Instant::now();
    for k in 0..10_000 {
        lib.apply_scanned(synthetic(k), k as i64);
    }
    let build = start.elapsed();
    for k in (0..10_000).step_by(7) {
        let p = synthetic(k).path;
        lib.set_rating(&p, (k % 6) as u8);
        lib.record_play(&p, 5000 + k as i64);
    }
    let time = |name: &str, f: &dyn Fn() -> usize| {
        let t = Instant::now();
        let n = f();
        let e = t.elapsed();
        eprintln!("{name}: {n} Treffer in {e:?}");
        assert!(e < Duration::from_millis(50), "{name}: {e:?}");
        n
    };
    assert_eq!(
        time("alle Interpreten", &|| lib
            .groups(GroupBy::Artist, &Filter::default())
            .len()),
        500
    );
    time("Jahre", &|| {
        lib.groups(GroupBy::Year, &Filter::default()).len()
    });
    time("Ordner", &|| {
        lib.groups(GroupBy::Folder, &Filter::default()).len()
    });
    let n = time("Suche", &|| {
        lib.query(&Filter::text("NUMMER 4711"), &[]).len()
    });
    assert_eq!(n, 1);
    time("Suche (viele Treffer)", &|| {
        lib.query(&Filter::text("lied rock"), &[]).len()
    });
    time("Suche ohne Treffer", &|| {
        lib.query(&Filter::text("zzz"), &[]).len()
    });
    let all = time("alles sortiert", &|| {
        lib.query(
            &Filter::default(),
            &[
                Sort::asc(SortKey::Artist),
                Sort::asc(SortKey::Album),
                Sort::asc(SortKey::TrackNumber),
            ],
        )
        .len()
    });
    assert_eq!(all, 10_000);
    time("5 Sterne, zuletzt hinzugefügt zuerst", &|| {
        lib.query(
            &Filter {
                min_rating: Some(5),
                ..Filter::default()
            },
            &[Sort::desc(SortKey::Added)],
        )
        .len()
    });
    time("Alben eines Interpreten", &|| {
        lib.groups(
            GroupBy::Album,
            &Filter {
                within: vec![(GroupBy::Artist, "interpret 007".into())],
                ..Filter::default()
            },
        )
        .len()
    });
    time("nie gespielt", &|| {
        lib.query(
            &Filter {
                max_plays: Some(0),
                ..Filter::default()
            },
            &[Sort::asc(SortKey::Title)],
        )
        .len()
    });
    // Speichern/Laden: vertretbar (Testbau)
    let t = Instant::now();
    let json = lib.to_json();
    let (back, _) = Library::from_json(&json).unwrap();
    eprintln!(
        "Aufbau {build:?}, Speichern+Laden {:?} ({} KB)",
        t.elapsed(),
        json.len() / 1024
    );
    assert_eq!(back.len(), 10_000);
    assert!(t.elapsed() < Duration::from_secs(10));
}

/// Antwort 221: Bewertung aus dem Tag (FLAC, `FMPS_RATING`) wird beim ersten Einlesen
/// übernommen. Ohne `flac` im System übersprungen.
#[test]
fn rating_from_tag_on_first_scan() {
    let d = TempDir::new("rating");
    let w = d.0.join("src.wav");
    wav(&w, 300, 1, "Bewertet", "X", "Y");
    let music = d.0.join("musik");
    std::fs::create_dir_all(&music).unwrap();
    let flac = music.join("r.flac");
    let ok = std::process::Command::new("flac")
        .args([
            "-s",
            "-f",
            "-o",
            flac.to_str().unwrap(),
            w.to_str().unwrap(),
        ])
        .status()
        .is_ok_and(|s| s.success());
    if !ok {
        eprintln!("flac fehlt, übersprungen");
        return;
    }
    jam_tags::rating::write_rating(&flac, Some(Stamp::of(&flac).unwrap()), 4).unwrap();
    let s = open(&d.0.join("lib.json"), &[&music]);
    assert_eq!(s.rating(&flac), Some(4));
    s.shutdown();
}

/// W3: Bewertung einer Datei außerhalb der Musikordner – als „nicht indexiert“ gespeichert,
/// nicht in Abfragen, übersteht neues Einlesen und Neustart.
#[test]
fn rating_outside_folders_is_kept_unindexed() {
    let d = TempDir::new("unindexed");
    let music = d.0.join("musik");
    wav(&music.join("a.wav"), 300, 1, "A", "X", "Y");
    let other = d.0.join("anderswo/b.wav");
    wav(&other, 300, 2, "B", "X", "Y");
    let file = d.0.join("lib.json");
    let s = open(&file, &[&music]);
    assert_eq!(s.rating(&other), None);
    assert_eq!(s.set_rating(&other, 5, false), Ok(true));
    assert_eq!(s.rating(&other), Some(5));
    s.read(|l| {
        assert_eq!(l.len(), 1);
        assert!(l.get(&other).unwrap().unindexed);
        assert_eq!(l.query(&Filter::default(), &[]).len(), 1);
    });
    s.rescan();
    assert!(s.wait_idle(Duration::from_secs(30)));
    assert_eq!(s.rating(&other), Some(5));
    s.shutdown();
    drop(s);
    let s = open(&file, &[&music]);
    assert_eq!(s.rating(&other), Some(5));
    s.shutdown();
}
