//! H3: Messungen zu Speicher und Tempo (`make bench`, nicht in `make ci`).
//!
//! Läuft als Tests mit `#[ignore]` im Release-Bau, einer nach dem anderen (`--test-threads=1`),
//! damit die Spitze des Speichers (`VmHWM`, vor jedem Fall über `/proc/self/clear_refs`
//! zurückgesetzt) zum Fall gehört. Ausgabe je Messwert eine Zeile `BENCH <Fall> <Größe>
//! <Wert> <Einheit>` auf stdout und in `target/bench/results.txt` (angehängt).
//!
//! - **Fall A (4K-Skin):** der Test-Skin mit Formularen, hochskaliert mit k = 1, 2, 4
//!   (`testskin::skin_scaled`) und 8 zusätzlichen großen Texturen (480·k × 270·k) in
//!   verborgenen Containern. Gemessen: Start bis zum ersten Bild (Datei lesen, Skin lesen und
//!   umwandeln, Formular laden, Sitzung anhängen, erstes Bild), Speicher, Takt und volles Bild
//!   im Leerlauf, Bild bei Wiedergabe mit Spektrum, Skinwechsel (anderer Skin und zurück).
//! - **Fall B (50 000 Titel):** Bibliothek (JSON-Datei mit 50 000 Titeln, 500 Interpreten,
//!   5 000 Alben) öffnen und anzeigen, Suche, Gruppieren; Playlist mit 50 000 Einträgen (M3U8)
//!   laden, Bildlauf, Sortieren, Speichern, Takt im Leerlauf und bei Wiedergabe. Die Dateien
//!   der Einträge gibt es nicht (nur der erste Titel ist eine echte WAV): gemessen wird die
//!   Verwaltung, nicht das Lesen von 50 000 Dateiköpfen.
//! - **Fall C (H5b, großer ACS4-Skin):** `testskin::acs4_many` (2000 Bilder, 8 große, 40
//!   Skripte, 6 Sprachdateien, rund 2100 Einträge, entpackt etwa 48 MB): Zeiten je Stufe
//!   (Container lesen, Umwandeln, Formular samt Nebenformularen laden, erstes Bild). Ziel:
//!   Start unter 0,5 s.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use jam_audio::Player;
use jam_core::AudioSpec;
use jam_library::{Library, LibraryService, Scanned};
use jam_render::window::WindowContent;
use jam_session::Session;
use jam_skin_engine::ListKey;

use super::mlwin::ML_KEY;
use super::tests_support::wav_tone;
use super::{load_skin, FormWindow, MAIN_FORM};
use crate::testskin;

/// Wert einer Zeile aus `/proc/self/status` in KiB.
fn status_kb(key: &str) -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with(key))
                .and_then(|l| l.split_whitespace().nth(1))
                .and_then(|v| v.parse().ok())
        })
        .unwrap_or(0)
}

/// Spitze des Speichers zurücksetzen (Linux ≥ 4.0).
fn reset_peak() {
    let _ = std::fs::write("/proc/self/clear_refs", "5");
}

fn mib(kb: u64) -> f64 {
    kb as f64 / 1024.0
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn out_file() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/bench/results.txt")
}

/// Messwert ausgeben und anhängen.
fn report(case: &str, metric: &str, value: f64, unit: &str) {
    let line = format!("BENCH {case:<24} {metric:<30} {value:>12.2} {unit}");
    println!("{line}");
    let f = out_file();
    if let Some(d) = f.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    use std::io::Write;
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&f)
    {
        let _ = writeln!(file, "{line}");
    }
}

fn timed<R>(f: impl FnOnce() -> R) -> (R, Duration) {
    let t = Instant::now();
    let r = f();
    (r, t.elapsed())
}

fn tmp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("jam-bench-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Sitzung mit einem Ton (4 s) vorn und `extra` weiteren Einträgen.
fn session(dir: &Path, extra: Vec<jam_playlist::Entry>) -> (Session, jam_audio::OutputPipe) {
    let tone = dir.join("tone.wav");
    wav_tone(&tone, 44_100, 40, "Ton", 1000.0, 0.5);
    let (player, pipe) = Player::offline(AudioSpec::new(44_100, 2));
    player.set_volume(0.0);
    let mut s = Session::new(player, 1);
    let id = s.playlists.create("Default");
    let list = s.playlists.get_mut(id).unwrap();
    list.add([jam_playlist::Entry::file(&tone)]).unwrap();
    list.add(extra).unwrap();
    // H4: Aufbau ist kein Schritt
    list.clear_history();
    (s, pipe)
}

/// Mittlere Dauer von `n` Läufen.
fn mean(n: u32, mut f: impl FnMut()) -> Duration {
    let t = Instant::now();
    for _ in 0..n {
        f();
    }
    t.elapsed() / n
}

/// Wiedergabe: `n` Takte im Abstand des Bildtakts; liefert die mittlere Zeit je gezeichnetem
/// Bild (Takt + Bild) und die Zahl der Bilder.
fn playing_frames(
    win: &mut FormWindow,
    pipe: &mut jam_audio::OutputPipe,
    n: u32,
) -> (Duration, u32) {
    let size = win.initial_size();
    let mut buf = vec![0f32; 2 * 441];
    let mut busy = Duration::ZERO;
    let mut frames = 0;
    for _ in 0..n {
        // 10 ms Ausgabe
        pipe.pull(&mut buf);
        std::thread::sleep(Duration::from_millis(10));
        let t = Instant::now();
        if win.tick() {
            win.render(size);
            frames += 1;
            busy += t.elapsed();
        }
    }
    (busy / frames.max(1), frames)
}

fn skin_case(k: u32) {
    let case = format!("A {k}x (4K-Skin)");
    let dir = tmp(&format!("skin{k}"));
    let file = dir.join("big.acs5");
    std::fs::write(&file, testskin::acs5_scaled(k, 8)).unwrap();
    let other = dir.join("other.acs5");
    std::fs::write(&other, testskin::acs5_scaled(k, 0)).unwrap();
    let (session, mut pipe) = session(&dir, Vec::new());
    report(
        &case,
        "Skin-Datei",
        std::fs::metadata(&file).unwrap().len() as f64 / 1048576.0,
        "MiB",
    );
    let base = status_kb("VmRSS:");
    reset_peak();
    // Start bis zum ersten Bild
    let ((mut win, size), t) = timed(|| {
        let data = std::fs::read(&file).unwrap();
        let (skin, _) = load_skin(&data).unwrap();
        let mut win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        win.attach(session);
        let size = win.initial_size();
        win.render(size).unwrap();
        (win, size)
    });
    report(
        &case,
        "Fenstergröße",
        f64::from(size.0 * size.1) / 1e6,
        "Mpx",
    );
    report(&case, "Start bis erstes Bild", ms(t), "ms");
    report(
        &case,
        "Speicher nach Start (Zuwachs)",
        mib(status_kb("VmRSS:").saturating_sub(base)),
        "MiB",
    );
    // Leerlauf: Takt (ohne Änderung) und volles Bild
    let tick = mean(50, || {
        win.tick();
    });
    report(&case, "Leerlauf: Takt", ms(tick), "ms");
    let frame = mean(20, || {
        win.render(size);
    });
    report(&case, "Leerlauf: Bild", ms(frame), "ms");
    // Wiedergabe mit Spektrum
    assert!(win.live.as_mut().unwrap().session.play());
    let (per, n) = playing_frames(&mut win, &mut pipe, 150);
    report(&case, "Wiedergabe: Takt+Bild", ms(per), "ms");
    report(&case, "Wiedergabe: Bilder je 150 Takte", f64::from(n), "");
    // Skinwechsel hin und zurück, je mit erstem Bild
    let (_, t) = timed(|| {
        win.switch_skin(&other);
        let s = win.initial_size();
        win.render(s).unwrap();
    });
    report(&case, "Skinwechsel (ohne Texturen)", ms(t), "ms");
    let (_, t) = timed(|| {
        win.switch_skin(&file);
        let s = win.initial_size();
        win.render(s).unwrap();
    });
    report(&case, "Skinwechsel (zurück)", ms(t), "ms");
    report(
        &case,
        "Speicher Spitze (Zuwachs)",
        mib(status_kb("VmHWM:").saturating_sub(base)),
        "MiB",
    );
    drop(win);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
#[ignore = "Messung, nur mit make bench"]
fn bench_a_skin_1x() {
    skin_case(1);
}

#[test]
#[ignore = "Messung, nur mit make bench"]
fn bench_a_skin_2x() {
    skin_case(2);
}

#[test]
#[ignore = "Messung, nur mit make bench"]
fn bench_a_skin_4x() {
    skin_case(4);
}

/// Anzahl der Titel in Fall B.
const N: usize = 50_000;

/// Dateien der Speicherung (H5d: gemeinsame Datenbank; vorher `library.json`,
/// `session.json`).
const STORE_LIBRARY: &str = "jamplayer.db";
const STORE_SESSION: &str = "jamplayer.db";

/// Titel `i` von 50 000 unter `root`: 500 Interpreten, je 10 Alben zu 10 Titeln.
fn scanned(root: &Path, i: usize) -> Scanned {
    let (artist, album) = (i / 100, i / 10);
    Scanned {
        path: root.join(format!(
            "Interpret {artist}/Album {album}/{:02} Titel {i}.flac",
            i % 10 + 1
        )),
        size: 30_000_000 + i as u64,
        mtime_ns: 1,
        fingerprint: i as u64,
        format: Some("FLAC".into()),
        duration_ms: Some(180_000 + (i as u64 * 7919) % 120_000),
        tags: jam_library::model::Tags {
            title: format!("Titel {i}"),
            artist: format!("Interpret {artist}").into(),
            album: format!("Album {album}").into(),
            genre: format!("Genre {}", artist % 20).into(),
            year: format!("{}", 1960 + artist % 60).into(),
            track: Some((i % 10) as u32 + 1),
            ..Default::default()
        },
        cover: Default::default(),
        rating: (i % 6) as u8,
    }
}

#[test]
#[ignore = "Messung, nur mit make bench"]
fn bench_b_library_50k() {
    let case = "B Bibliothek 50000";
    let dir = tmp("lib");
    let file = dir.join("library.json");
    let root = dir.join("musik");
    {
        // echte (kleine) Dateien, damit die Prüfung beim Öffnen sie findet und behält
        let mut lib = Library::new();
        for i in 0..N {
            let mut s = scanned(&root, i);
            if let Some(d) = s.path.parent() {
                std::fs::create_dir_all(d).unwrap();
            }
            std::fs::write(&s.path, b"x").unwrap();
            let m = std::fs::metadata(&s.path).unwrap();
            s.size = m.len();
            s.mtime_ns = jam_library::scan::mtime_ns(&m);
            lib.apply_scanned(s, 1);
        }
        let (_, t) = timed(|| lib.save(&file).unwrap());
        report(case, "Speichern (JSON)", ms(t), "ms");
    }
    report(
        case,
        "Datei",
        std::fs::metadata(&file).unwrap().len() as f64 / 1048576.0,
        "MiB",
    );
    let (session, _pipe) = session(&dir, Vec::new());
    let (skin, _) = load_skin(&testskin::acs5_forms()).unwrap();
    let mut win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
    win.attach(session);
    win.settings.library_folders = vec![root.to_string_lossy().into_owned()];
    win.render(win.initial_size());
    let base = status_kb("VmRSS:");
    reset_peak();
    let (lib, t) = timed(|| {
        let (lib, warn) = LibraryService::open(Some(file.clone()));
        assert_eq!(warn, None);
        let lib = std::sync::Arc::new(lib);
        win.set_library(lib.clone());
        assert!(win.set_library_open(true));
        win.extra_moved(ML_KEY, (500, 100));
        win.render_extra(ML_KEY, testskin::ML_SIZE).unwrap();
        lib
    });
    report(case, "Öffnen bis erstes Bild", ms(t), "ms");
    let (_, t) = timed(|| assert!(lib.wait_idle(Duration::from_secs(120))));
    report(case, "Prüfung der Dateien (danach)", ms(t), "ms");
    assert_eq!(lib.read(|l| l.len()), N);
    report(
        case,
        "Speicher nach Öffnen (Zuwachs)",
        mib(status_kb("VmRSS:").saturating_sub(base)),
        "MiB",
    );
    for (q, label) in [
        ("titel 4242", "Suche (wenige Treffer)"),
        ("interpret", "Suche (alle)"),
    ] {
        let (_, t) = timed(|| {
            win.forms.ml.search = crate::textedit::TextEdit::new(q, false);
            win.ml_search_changed();
            win.tick();
            win.render_extra(ML_KEY, testskin::ML_SIZE).unwrap();
        });
        report(case, label, ms(t), "ms");
    }
    win.forms.ml.search = crate::textedit::TextEdit::new("", false);
    win.ml_search_changed();
    win.tick();
    win.render_extra(ML_KEY, testskin::ML_SIZE).unwrap();
    let groupings = super::mlwin::GROUPINGS.len();
    let mut worst = Duration::ZERO;
    let mut sum = Duration::ZERO;
    for g in (0..groupings).rev() {
        let (_, t) = timed(|| {
            win.forms.ml.set_grouping(g);
            win.tick();
            win.render_extra(ML_KEY, testskin::ML_SIZE).unwrap();
        });
        worst = worst.max(t);
        sum += t;
    }
    report(
        case,
        "Gruppieren (Mittel)",
        ms(sum / groupings as u32),
        "ms",
    );
    report(case, "Gruppieren (längste)", ms(worst), "ms");
    let tick = mean(20, || {
        win.tick();
    });
    report(case, "Leerlauf: Takt (offen)", ms(tick), "ms");
    report(
        case,
        "Speicher Spitze (Zuwachs)",
        mib(status_kb("VmHWM:").saturating_sub(base)),
        "MiB",
    );
    lib.shutdown();
    drop(win);
    let _ = std::fs::remove_dir_all(dir);
}

/// N5 (BUG-085): Bedienung der Bibliothek mit `n` Titeln, im eigenen Fenster bzw. eingebettet
/// im Hauptfenster (`testskin::acs5_forms_embedded_ml`). Gemessen je Eingabe die Zeit bis zum
/// fertigen Bild (Takt + Bild): Leerlauf, Überfahren (Hover), Rad, Klick auf eine Zeile,
/// Klick in den Baum, Wechsel der Gruppierung; außerdem der erste Aufbau.
/// Die Titel stehen nur in der Bibliothek (keine Dateien, keine Prüfung).
fn library_input_case(n: usize, embedded: bool) {
    use jam_render::window::{PointerButton, PointerEvent};
    use jam_skin_engine::LibraryHit;
    let case = format!(
        "E Bibl. {n} {}",
        if embedded { "eingeb." } else { "Fenster" }
    );
    let case = case.as_str();
    let dir = tmp("libin");
    let root = dir.join("musik");
    let (session, _pipe) = session(&dir, Vec::new());
    let skin_bytes = if embedded {
        testskin::acs5_forms_embedded_ml()
    } else {
        testskin::acs5_forms()
    };
    let (skin, _) = load_skin(&skin_bytes).unwrap();
    let mut win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
    win.attach(session);
    let (lib, _) = LibraryService::open(None);
    let lib = std::sync::Arc::new(lib);
    lib.write(|l| {
        for i in 0..n {
            l.apply_scanned(scanned(&root, i), 1);
        }
    });
    win.set_library(lib.clone());
    win.moved((100, 100));
    let main = win.initial_size();
    let ml_size = testskin::ML_SIZE;
    let (_, t) = timed(|| {
        if !embedded {
            assert!(win.set_library_open(true));
            win.extra_moved(ML_KEY, (500, 100));
        }
        win.tick();
        win.render(main);
        if !embedded {
            win.render_extra(ML_KEY, ml_size).unwrap();
        }
    });
    report(case, "Öffnen bis erstes Bild", ms(t), "ms");
    win.tick();
    win.render(main);
    assert_eq!(win.ml().view.rows.len(), n, "alle Titel sichtbar");
    let host = |w: &FormWindow| -> jam_skin_engine::Form {
        if embedded {
            w.form
                .docked_form_named(super::mlwin::ML_FORM)
                .unwrap()
                .clone()
        } else {
            w.pane_form(ML_KEY).unwrap().clone()
        }
    };
    let f = host(&win);
    let row_rect = f.library_rect(true).unwrap();
    let tree_rect = f.library_rect(false).unwrap();
    let find = |f: &jam_skin_engine::Form, r: jam_render::Rect, want: fn(LibraryHit) -> bool| {
        (r.y..r.bottom())
            .find_map(|y| {
                f.library_hit(r.x + 20, y)
                    .filter(|h| want(*h))
                    .map(|_| (r.x + 20, y))
            })
            .expect("Treffer")
    };
    let row = find(&f, row_rect, |h| matches!(h, LibraryHit::Row(_)));
    let row2 = (row.0, row.1 + 20);
    drop(f);
    let frame = |w: &mut FormWindow| {
        w.tick();
        // Abgleich wie nach jeder Eingabe im Player (Ereignisschleife)
        w.update();
        w.render(main);
        if !embedded {
            w.render_extra(ML_KEY, ml_size).unwrap();
        }
    };
    let send = |w: &mut FormWindow, e: PointerEvent| {
        if embedded {
            w.pointer(e);
        } else {
            w.extra_pointer(ML_KEY, e);
        }
    };
    let runs = 20;
    report(
        case,
        "Leerlauf: Takt + Bild",
        ms(mean(runs, || frame(&mut win))),
        "ms",
    );
    report(
        case,
        "Leerlauf: nur Takt",
        ms(mean(runs, || {
            win.tick();
        })),
        "ms",
    );
    let mut k = 0;
    let t = mean(runs, || {
        k += 1;
        let p = if k % 2 == 0 { row } else { row2 };
        send(&mut win, PointerEvent::Moved(p.0, p.1));
        frame(&mut win);
    });
    report(case, "Hover + Bild", ms(t), "ms");
    let t = mean(runs, || {
        k += 1;
        let d = if k % 2 == 0 { -1.0 } else { 1.0 };
        send(&mut win, PointerEvent::Wheel(row.0, row.1, d));
        frame(&mut win);
    });
    report(case, "Rad + Bild", ms(t), "ms");
    let t = mean(runs, || {
        k += 1;
        let p = if k % 2 == 0 { row } else { row2 };
        send(
            &mut win,
            PointerEvent::Pressed(p.0, p.1, PointerButton::Left),
        );
        send(
            &mut win,
            PointerEvent::Released(p.0, p.1, PointerButton::Left),
        );
        frame(&mut win);
    });
    report(case, "Klick Zeile + Bild", ms(t), "ms");
    // Gruppierung Interpret, dann Baumklicks (gefilterte Tabelle) und zurück auf „alle“
    let groupings = super::mlwin::GROUPINGS.len();
    let mut worst = Duration::ZERO;
    let mut sum = Duration::ZERO;
    for g in (0..groupings).rev().chain([1]) {
        let (_, t) = timed(|| {
            win.forms.ml.set_grouping(g);
            frame(&mut win);
        });
        worst = worst.max(t);
        sum += t;
    }
    report(
        case,
        "Gruppierung (Mittel)",
        ms(sum / (groupings as u32 + 1)),
        "ms",
    );
    report(case, "Gruppierung (längste)", ms(worst), "ms");
    assert_eq!(win.forms.ml.grouping, 1);
    assert_eq!(
        win.ml().view.grouping,
        crate::i18n::tr(super::mlwin::GROUPINGS[1].0),
        "Ansicht nach der Gruppierung neu aufgebaut"
    );
    let f = host(&win);
    let node = find(&f, tree_rect, |h| {
        matches!(h, LibraryHit::TreeNode(_) | LibraryHit::TreeAll)
    });
    drop(f);
    let t = mean(runs, || {
        k += 1;
        let p = if k % 2 == 0 {
            node
        } else {
            (node.0, node.1 + 18)
        };
        send(
            &mut win,
            PointerEvent::Pressed(p.0, p.1, PointerButton::Left),
        );
        send(
            &mut win,
            PointerEvent::Released(p.0, p.1, PointerButton::Left),
        );
        frame(&mut win);
    });
    report(case, "Klick Baum + Bild", ms(t), "ms");
    lib.shutdown();
    drop(win);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
#[ignore = "Messung, nur mit make bench-library"]
fn bench_e_library_input() {
    for n in [10_000, 50_000, 100_000] {
        for embedded in [false, true] {
            library_input_case(n, embedded);
        }
    }
}

#[test]
#[ignore = "Messung, nur mit make bench"]
fn bench_b_playlist_50k() {
    let case = "B Playlist 50000";
    let dir = tmp("pl");
    let m3u = dir.join("gross.m3u8");
    {
        let mut text = String::from("#EXTM3U\n");
        for i in 0..N {
            let s = scanned(Path::new("/bench/musik"), i);
            text.push_str(&format!(
                "#EXTINF:{},{} - {}\n{}\n",
                s.duration_ms.unwrap() / 1000,
                s.tags.artist,
                s.tags.title,
                s.path.display()
            ));
        }
        std::fs::write(&m3u, text).unwrap();
    }
    let (session, mut pipe) = session(&dir, Vec::new());
    let (skin, _) = load_skin(&testskin::acs5_forms()).unwrap();
    let mut win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
    win.attach(session);
    let size = win.initial_size();
    win.render(size);
    let base = status_kb("VmRSS:");
    reset_peak();
    // Laden: Datei lesen, an die Playlist hängen, anzeigen
    let (_, t) = timed(|| {
        let entries =
            jam_playlist::formats::read(&m3u, jam_playlist::text::DEFAULT_FALLBACK).unwrap();
        assert_eq!(
            super::append_entries(&mut win.live.as_mut().unwrap().session, entries),
            N
        );
        win.update();
        win.render(size).unwrap();
    });
    report(case, "Laden bis Bild", ms(t), "ms");
    report(
        case,
        "Speicher nach Laden (Zuwachs)",
        mib(status_kb("VmRSS:").saturating_sub(base)),
        "MiB",
    );
    let tick = mean(20, || {
        win.tick();
    });
    report(case, "Leerlauf: Takt", ms(tick), "ms");
    let scroll = mean(100, || {
        win.list_key(ListKey::PageDown);
        win.render(size);
    });
    report(case, "Bildlauf: Seite+Bild", ms(scroll), "ms");
    let (_, t) = timed(|| {
        win.list_key(ListKey::End);
        win.render(size);
    });
    report(case, "Bildlauf: ans Ende", ms(t), "ms");
    for (id, label) in [
        ("sort.title", "Sortieren Titel"),
        ("sort.folder", "Sortieren Pfad"),
    ] {
        let (_, t) = timed(|| {
            win.run_menu_command(id);
            win.render(size);
        });
        report(case, label, ms(t), "ms");
    }
    let out = dir.join("gespeichert.m3u8");
    let (_, t) = timed(|| {
        let s = &win.live.as_ref().unwrap().session;
        let id = s.playlists.active().unwrap();
        jam_playlist::formats::write(&out, s.playlists.get(id).unwrap().entries()).unwrap();
    });
    report(case, "Speichern M3U8", ms(t), "ms");
    let (_, t) = timed(|| {
        let st = crate::start::state_to_save(win.live.as_ref().map(|l| &l.session), None, &out);
        st.save(&dir.join("session.json")).unwrap();
    });
    report(case, "Sitzung speichern", ms(t), "ms");
    // Rückgängig (H4): Sortieren zurücknehmen und wiederholen
    let (_, t) = timed(|| {
        win.run_menu_command("misc.undo");
        win.render(size);
    });
    report(case, "Rückgängig (Sortieren)", ms(t), "ms");
    let (_, t) = timed(|| {
        win.run_menu_command("misc.redo");
        win.render(size);
    });
    report(case, "Wiederholen (Sortieren)", ms(t), "ms");
    // Wiedergabe des ersten Titels: Takt + Bild
    {
        let s = &mut win.live.as_mut().unwrap().session;
        let id = s.playlists.active().unwrap();
        let first = s
            .playlists
            .get(id)
            .unwrap()
            .entries()
            .iter()
            .find(|e| {
                e.location
                    .as_ref()
                    .and_then(|l| l.as_path())
                    .is_some_and(|p| p.ends_with("tone.wav"))
            })
            .map(|e| e.id)
            .unwrap();
        assert!(s.play_item(jam_playlist::ItemRef {
            playlist: id,
            entry: first,
        }));
    }
    let (per, n) = playing_frames(&mut win, &mut pipe, 100);
    report(case, "Wiedergabe: Takt+Bild", ms(per), "ms");
    report(case, "Wiedergabe: Bilder je 100 Takte", f64::from(n), "");
    report(
        case,
        "Speicher Spitze (Zuwachs)",
        mib(status_kb("VmHWM:").saturating_sub(base)),
        "MiB",
    );
    drop(win);
    let _ = std::fs::remove_dir_all(dir);
}

/// H3: Bilder verborgener Objekte bleiben gepackt, bis sie gebraucht werden (läuft in
/// `make ci`).
/// H5b: Profil des Ladens eines großen ACS4-Skins (`testskin::acs4_many`): Zeiten je Stufe.
/// Umgebung `ACS4_IMAGES`, `ACS4_BIG` (Vorgabe 2000 bzw. 8).
#[test]
#[ignore = "Messung, nur mit make bench"]
fn bench_c_acs4_start() {
    let env = |k: &str, d: u32| {
        std::env::var(k)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(d)
    };
    let case = "C ACS4 (viele Bilder)";
    let data = testskin::acs4_many(env("ACS4_IMAGES", 2000), env("ACS4_BIG", 8));
    report(case, "Skin-Datei", data.len() as f64 / 1048576.0, "MiB");
    let (loaded, t_read) = timed(|| jam_skin_format::read_skin(&data).unwrap());
    report(case, "Container lesen", ms(t_read), "ms");
    report(case, "Ressourcen", loaded.skin.resources.len() as f64, "");
    let (m, t_mig) = timed(|| jam_skin_format::migrate::migrate_skin(&loaded.skin).unwrap());
    report(case, "Umwandeln", ms(t_mig), "ms");
    let (mut win, t_load) = timed(|| FormWindow::load(&m.skin, MAIN_FORM, "t".into()).unwrap());
    report(case, "Formular laden", ms(t_load), "ms");
    let (size, t_draw) = timed(|| {
        let size = win.initial_size();
        win.render(size).unwrap();
        size
    });
    report(case, "Erstes Bild", ms(t_draw), "ms");
    report(
        case,
        "Start gesamt",
        ms(t_read + t_mig + t_load + t_draw),
        "ms",
    );
    report(
        case,
        "Fenstergröße",
        f64::from(size.0 * size.1) / 1e6,
        "Mpx",
    );
}

#[test]
fn hidden_textures_stay_packed() {
    let (skin, _) = load_skin(&testskin::acs5_scaled(1, 2)).unwrap();
    let mut win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
    let size = win.initial_size();
    win.render(size).unwrap();
    for t in 0..2 {
        assert!(
            !win.form().image_decoded(&format!("BigTex{t}")),
            "BigTex{t}"
        );
    }
}

/// H5c: ACS4 nach dem Muster WMP11/WMP12BetaX (Antwort 450): 2200 kleine Bilder, 3 Skripte,
/// große Layouts (`ACS4_GROUPS` Gruppen je Formular, Vorgabe 55). Zeiten je Stufe.
#[test]
#[ignore = "Messung, nur mit make bench"]
fn bench_c_acs4_layouts() {
    let env = |k: &str, d: u32| {
        std::env::var(k)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(d)
    };
    let case = "C ACS4 (große Layouts)";
    let data = testskin::acs4_wmp(env("ACS4_IMAGES", 2200), env("ACS4_GROUPS", 55));
    report(case, "Skin-Datei", data.len() as f64 / 1048576.0, "MiB");
    let (loaded, t_read) = timed(|| jam_skin_format::read_skin(&data).unwrap());
    report(case, "Container lesen", ms(t_read), "ms");
    let layout_bytes: usize = loaded
        .skin
        .resources
        .iter()
        .filter(|r| r.kind == jam_skin_format::ResourceKind::Layout)
        .map(|r| r.data.len())
        .sum();
    report(case, "Layout-Bytes", layout_bytes as f64 / 1e6, "MB");
    let (m, t_mig) = timed(|| jam_skin_format::migrate::migrate_skin(&loaded.skin).unwrap());
    report(case, "Umwandeln", ms(t_mig), "ms");
    let (mut win, t_load) = timed(|| FormWindow::load(&m.skin, MAIN_FORM, "t".into()).unwrap());
    report(case, "Formular laden", ms(t_load), "ms");
    let (_, t_draw) = timed(|| {
        let size = win.initial_size();
        win.render(size).unwrap();
    });
    report(case, "Erstes Bild", ms(t_draw), "ms");
    report(
        case,
        "Start gesamt",
        ms(t_read + t_mig + t_load + t_draw),
        "ms",
    );
}

/// H5b: der ACS4-Testskin mit vielen Bildern lädt (Verweise mit Endung `Img7.img` lösen sich
/// auf), verborgene Bilder bleiben gepackt, und `Umwandeln` entpackt kein Bild.
#[test]
fn acs4_many_images_load() {
    let data = testskin::acs4_many(60, 1);
    let loaded = jam_skin_format::read_skin(&data).unwrap();
    assert_eq!(loaded.skin.format, jam_skin_format::ContainerFormat::Acs4);
    let (skin, _) = load_skin(&data).unwrap();
    assert!(skin
        .get(jam_skin_format::ResourceKind::Image, "Img7")
        .is_some());
    let mut win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
    let size = win.initial_size();
    win.render(size).unwrap();
    assert!(
        !win.warnings()
            .iter()
            .any(|w| w.contains("nicht gefunden") || w.contains("nicht lesbar")),
        "{:?}",
        win.warnings()
    );
    assert_eq!(
        skin.resources
            .iter()
            .filter(|r| r.kind == jam_skin_format::ResourceKind::Script)
            .count(),
        40
    );
    for n in ["Img0", "Img59", "Big0"] {
        assert!(win.form().image_known(n), "{n}");
        assert!(!win.form().image_decoded(n), "{n}");
    }
}

/// H5c: ACS4 nach dem Muster WMP11/WMP12BetaX (große Layouts, Ketten von Sichtbarkeits-
/// Bindings, wenige Skripte) lädt ohne Warnungen zu Bildern oder Quellen.
#[test]
fn acs4_wmp_layouts_load() {
    let (skin, _) = load_skin(&testskin::acs4_wmp(80, 6)).unwrap();
    let mut win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
    let size = win.initial_size();
    win.render(size).unwrap();
    assert!(
        !win.warnings().iter().any(|w| w.contains("nicht gefunden")
            || w.contains("nicht lesbar")
            || w.contains("nicht angeboten")),
        "{:?}",
        win.warnings()
    );
    let f = win.form();
    let groups: Vec<_> = (0..6)
        .filter_map(|k| f.find(&format!("{}G{k}", f.name())))
        .collect();
    assert_eq!(groups.len(), 6);
    // die Kette G0 → G1 → … gibt die Sichtbarkeit weiter
    assert!(groups.iter().all(|g| g.visible == groups[0].visible));
}

/// Antwort 444: beschädigte Bilder (gültige Signatur, kaputter Inhalt) stehen nach dem ersten
/// Zugriff (Layout, Zeichnen) in der Warnliste.
#[test]
fn broken_images_reach_warning_list() {
    let (mut skin, _) = load_skin(&testskin::acs5_scaled(1, 0)).unwrap();
    for r in &mut skin.resources {
        if r.kind == jam_skin_format::ResourceKind::Image {
            r.data.truncate(12);
        }
    }
    let mut win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
    let size = win.initial_size();
    let _ = win.render(size);
    assert!(
        win.warnings().iter().any(|w| w.contains("nicht lesbar")),
        "{:?}",
        win.warnings()
    );
}

/// H5d: Speicherung von Bibliothek und Sitzung ohne Oberfläche, `LIB_N` Titel (Vorgabe 50 000;
/// `make bench` misst 50 000 und 200 000): Start (Laden), Speicher, Suche, Gruppieren,
/// Speichern einer Änderung; Sitzung mit einer Playlist von 50 000 Einträgen (ganz speichern,
/// laden, eine Änderung speichern).
#[test]
#[ignore = "Messung, nur mit make bench"]
fn bench_d_storage() {
    use jam_library::{Filter, GroupBy};
    let n: usize = std::env::var("LIB_N")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(N);
    let case = format!("D Speicherung {n}");
    let case = case.as_str();
    let dir = tmp("store");
    let file = dir.join(STORE_LIBRARY);
    let root = Path::new("/bench/musik");
    {
        let mut lib = Library::new();
        for i in 0..n {
            lib.apply_scanned(scanned(root, i), 1);
        }
        let (_, t) = timed(|| lib.save(&file).unwrap());
        report(case, "Bibliothek ganz speichern", ms(t), "ms");
        lib.save(&dir.join("alt/library.json")).unwrap();
    }
    report(case, "Datei Bibliothek", mib(dir_kb(&dir)), "MiB");
    let base = status_kb("VmRSS:");
    reset_peak();
    let (mut lib, t) = timed(|| Library::load(&file).unwrap());
    report(case, "Start: Bibliothek laden", ms(t), "ms");
    assert_eq!(lib.len(), n);
    report(
        case,
        "Speicher nach Laden (Zuwachs)",
        mib(status_kb("VmRSS:").saturating_sub(base)),
        "MiB",
    );
    for (q, label) in [
        ("titel 4242", "Suche (wenige Treffer)"),
        ("album 49", "Suche (1 %)"),
        ("interpret", "Suche (alle)"),
    ] {
        let f = Filter::text(q);
        let (hits, t) = timed(|| lib.query(&f, &[]).len());
        assert!(hits > 0, "{q}");
        report(case, label, ms(t), "ms");
    }
    let mut worst = Duration::ZERO;
    for by in [
        GroupBy::Artist,
        GroupBy::AlbumArtist,
        GroupBy::Album,
        GroupBy::Genre,
        GroupBy::Year,
        GroupBy::Folder,
    ] {
        let (_, t) = timed(|| lib.groups(by, &Filter::default()).len());
        worst = worst.max(t);
    }
    report(case, "Gruppieren (längste)", ms(worst), "ms");
    let one = scanned(root, n / 2).path;
    let (_, t) = timed(|| {
        assert!(lib.record_play(&one, 100));
        lib.save(&file).unwrap();
    });
    report(case, "Eine Änderung speichern", ms(t), "ms");
    report(
        case,
        "Speicher Spitze (Zuwachs)",
        mib(status_kb("VmHWM:").saturating_sub(base)),
        "MiB",
    );
    drop(lib);
    // Sitzung mit einer Playlist von 50 000 Einträgen
    let sfile = dir.join(STORE_SESSION);
    let mut st = jam_session::state::SessionState::default();
    let entries: Vec<jam_playlist::Entry> = (0..N)
        .map(|i| {
            let s = scanned(root, i);
            jam_playlist::Entry {
                title: Some(s.tags.title.clone()),
                artist: Some(s.tags.artist.to_string()),
                duration: s.duration_ms.map(Duration::from_millis),
                ..jam_playlist::Entry::file(s.path)
            }
        })
        .collect();
    st.set_playlists(vec![("Gross".into(), entries.clone())]);
    let (_, t) = timed(|| st.save(&sfile).unwrap());
    report(case, "Sitzung 50000 ganz speichern", ms(t), "ms");
    let (loaded, t) = timed(|| {
        jam_session::state::SessionState::load(&sfile)
            .unwrap()
            .unwrap()
    });
    report(case, "Sitzung 50000 laden", ms(t), "ms");
    assert_eq!(loaded.playlist_entries(0).len(), N);
    let mut changed = entries;
    changed[N / 2].title = Some("geändert".into());
    st.set_playlists(vec![("Gross".into(), changed)]);
    let (_, t) = timed(|| st.save(&sfile).unwrap());
    report(case, "Sitzung: Änderung speichern", ms(t), "ms");
    // H5e: Übernahme der library.json – bereit nach dem Lesen, geschrieben im Hintergrund
    // (zuletzt: verfälscht sonst die Speicherwerte)
    {
        let idir = dir.join("import");
        let (s, t) = timed(|| {
            jam_library::LibraryService::open_importing(
                Some(idir.join(STORE_LIBRARY)),
                Some(&dir.join("alt/library.json")),
            )
            .0
        });
        report(case, "Übernahme: Bibliothek bereit", ms(t), "ms");
        assert_eq!(s.read(Library::len), n);
        let (_, t2) = timed(|| s.wait_import());
        report(case, "Übernahme: im Hintergrund fertig", ms(t + t2), "ms");
        drop(s);
        let _ = std::fs::remove_dir_all(&idir);
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// Größe aller Dateien in `dir` (KiB, ohne Unterordner).
fn dir_kb(dir: &Path) -> u64 {
    std::fs::read_dir(dir)
        .map(|r| {
            r.flatten()
                .filter_map(|e| e.metadata().ok())
                .filter(|m| m.is_file())
                .map(|m| m.len() / 1024)
                .sum()
        })
        .unwrap_or(0)
}

/// N5 (BUG-085), nachgestellt wie beim Projektinhaber: rund 500 echte Dateien auf der Platte
/// (WAV mit ID3-Tags und eingebettetem Cover, je etwa 2 MB), eingelesen über den Musikordner,
/// Skin JAM Dark, Bibliothek im eigenen Fenster, ein Titel spielt. Zeiten je Phase und je
/// Eingabe, aufgeteilt in Takt (`tick`), Hauptfenster und Bibliotheksfenster.
#[test]
#[ignore = "Messung, nur mit make bench-library"]
fn bench_f_library_files() {
    use jam_render::window::{PointerButton, PointerEvent};
    use jam_skin_engine::LibraryHit;
    let n: usize = std::env::var("JAM_BENCH_FILES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(521);
    let case = format!("F {n} Dateien JAMDark");
    let case = case.as_str();
    let dir = tmp("libfiles");
    let root = dir.join("musik");
    // Cover 600×600 (Rauschen, kaum komprimierbar → etwa 1 MB PNG)
    let (_, t) = timed(|| {
        let mut seed = 12345u32;
        let rgba: Vec<u8> = (0..600 * 600 * 4)
            .map(|k| {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                if k % 4 == 3 {
                    255
                } else {
                    (seed >> 16) as u8
                }
            })
            .collect();
        let png = jam_render::encode_png(600, 600, &rgba).unwrap();
        for i in 0..n {
            let (artist, album) = (i / 40, i / 10);
            let d = root.join(format!("Interpret {artist}/Album {album}"));
            std::fs::create_dir_all(&d).unwrap();
            let p = d.join(format!("{:02} Titel {i}.wav", i % 10 + 1));
            // 44,1 kHz mono 16 Bit, 12 s ≈ 1 MB Audio
            wav_tone(&p, 44_100, 120, &format!("Titel {i}"), 0.0, 0.0);
            let fields = jam_tags::fileinfo::TagFields {
                title: format!("Titel {i}"),
                artist: format!("Interpret {artist}"),
                album: format!("Album {album}"),
                genre: format!("Genre {}", artist % 5),
                year: format!("{}", 1980 + artist),
                track: format!("{}", i % 10 + 1),
                ..Default::default()
            };
            let cover = jam_tags::fileinfo::Cover {
                mime: Some("image/png".into()),
                data: png.clone(),
            };
            jam_tags::fileinfo::write_new(&p, &fields, Some(&cover)).unwrap();
        }
    });
    report(case, "Dateien erzeugen", ms(t), "ms");
    let total: u64 = walk_size(&root);
    report(case, "Größe", total as f64 / 1048576.0, "MiB");
    let tone = first_file(&root);
    let (player, mut pipe) = Player::offline(AudioSpec::new(44_100, 1));
    player.set_volume(0.0);
    let mut session = Session::new(player, 1);
    let id = session.playlists.create("Default");
    session
        .playlists
        .get_mut(id)
        .unwrap()
        .add([jam_playlist::Entry::file(&tone)])
        .unwrap();
    let theme = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes/jamdark");
    let built = jam_tools::theme::build(&theme).unwrap();
    let data = jam_skin_format::write_jamps(&built.skin, &[3; 16])
        .unwrap()
        .data;
    let (skin, _) = load_skin(&data).unwrap();
    let mut win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
    win.set_skin(Path::new("/nirgends/JAMDark.jamps"), None);
    win.attach(session);
    let (lib, _) = LibraryService::open(Some(dir.join("library.json")));
    let lib = std::sync::Arc::new(lib);
    win.set_library(lib.clone());
    let (_, t) = timed(|| {
        lib.set_folders(vec![root.clone()]);
        assert!(lib.wait_idle(Duration::from_secs(600)));
    });
    report(case, "Einlesen (Hintergrund)", ms(t), "ms");
    assert_eq!(lib.read(|l| l.len()), n);
    win.moved((100, 100));
    let main = win.initial_size();
    win.render(main);
    let ml_size = win.forms.library.as_ref().unwrap().size();
    let (_, t) = timed(|| {
        assert!(win.set_library_open(true));
        win.extra_moved(ML_KEY, (100, 400));
        win.tick();
        win.render(main);
        win.render_extra(ML_KEY, ml_size).unwrap();
    });
    report(case, "Öffnen bis erstes Bild", ms(t), "ms");
    // Wiedergabe des ersten Titels (mit Cover)
    assert!(win.live.as_mut().unwrap().session.play());
    let mut buf = vec![0f32; 441];
    for _ in 0..5 {
        pipe.pull(&mut buf);
        win.tick();
    }
    win.render(main);
    win.render_extra(ML_KEY, ml_size).unwrap();
    assert_eq!(win.ml().view.rows.len(), n);
    let f = win.pane_form(ML_KEY).unwrap().clone();
    let rr = f.library_rect(true).unwrap();
    let tr = f.library_rect(false).unwrap();
    let find = |f: &jam_skin_engine::Form, r: jam_render::Rect, want: fn(LibraryHit) -> bool| {
        (r.y..r.bottom())
            .find_map(|y| {
                f.library_hit(r.x + 20, y)
                    .filter(|h| want(*h))
                    .map(|_| (r.x + 20, y))
            })
            .expect("Treffer")
    };
    let row = find(&f, rr, |h| matches!(h, LibraryHit::Row(_)));
    let row2 = (row.0, row.1 + 25);
    let node = find(&f, tr, |h| {
        matches!(h, LibraryHit::TreeNode(_)) || h == LibraryHit::TreeAll
    });
    drop(f);
    // Bild in Phasen: Takt, Hauptfenster, Bibliotheksfenster
    let phases = std::cell::Cell::new([Duration::ZERO; 4]);
    let count = std::cell::Cell::new(0u32);
    let mut step = |win: &mut FormWindow,
                    pipe: &mut jam_audio::OutputPipe,
                    ev: Option<PointerEvent>,
                    ev2: Option<PointerEvent>| {
        pipe.pull(&mut buf);
        let t0 = Instant::now();
        if let Some(e) = ev {
            win.extra_pointer(ML_KEY, e);
        }
        if let Some(e) = ev2 {
            win.extra_pointer(ML_KEY, e);
        }
        let t1 = Instant::now();
        win.tick();
        let t2 = Instant::now();
        win.render(main);
        let t3 = Instant::now();
        win.render_extra(ML_KEY, ml_size).unwrap();
        let t4 = Instant::now();
        let mut ph = phases.get();
        ph[0] += t1 - t0;
        ph[1] += t2 - t1;
        ph[2] += t3 - t2;
        ph[3] += t4 - t3;
        phases.set(ph);
        count.set(count.get() + 1);
    };
    // Aufschlüsselung des Bibliotheksbilds: Anordnen, Zeichnen, Trefferprüfung, Maße
    {
        let mut f = win.pane_form(ML_KEY).unwrap().clone();
        let t = mean(10, || f.layout(ml_size));
        report(case, "X: layout", ms(t), "ms");
        let t = mean(10, || {
            let mut s = jam_render::Surface::for_ui(ml_size.0, ml_size.1).unwrap();
            f.render(&mut s);
        });
        report(case, "X: render", ms(t), "ms");
        let t = mean(10, || {
            let _ = f.library_hit(row.0, row.1);
        });
        report(case, "X: library_hit", ms(t), "ms");
        let t = mean(10, || {
            let _ = f.library_metrics();
        });
        report(case, "X: library_metrics", ms(t), "ms");
    }
    let runs = 20u32;
    let out =
        |label: &str, phases: &std::cell::Cell<[Duration; 4]>, count: &std::cell::Cell<u32>| {
            let c = count.get().max(1);
            let ph = phases.get();
            let sum: Duration = ph.iter().sum();
            report(case, &format!("{label}: gesamt"), ms(sum / c), "ms");
            for (k, name) in ["Eingabe", "Takt", "Hauptfenster", "Bibliothek"]
                .iter()
                .enumerate()
            {
                report(case, &format!("{label}: {name}"), ms(ph[k] / c), "ms");
            }
            phases.set([Duration::ZERO; 4]);
            count.set(0);
        };
    for _ in 0..runs {
        step(&mut win, &mut pipe, None, None);
    }
    out("Leerlauf", &phases, &count);
    for k in 0..runs {
        let p = if k % 2 == 0 { row } else { row2 };
        step(
            &mut win,
            &mut pipe,
            Some(PointerEvent::Moved(p.0, p.1)),
            None,
        );
    }
    out("Hover", &phases, &count);
    for k in 0..runs {
        let d = if k % 2 == 0 { -1.0 } else { 1.0 };
        step(
            &mut win,
            &mut pipe,
            Some(PointerEvent::Wheel(row.0, row.1, d)),
            None,
        );
    }
    out("Rad", &phases, &count);
    for k in 0..runs {
        let p = if k % 2 == 0 { row } else { row2 };
        step(
            &mut win,
            &mut pipe,
            Some(PointerEvent::Pressed(p.0, p.1, PointerButton::Left)),
            Some(PointerEvent::Released(p.0, p.1, PointerButton::Left)),
        );
    }
    out("Klick Zeile", &phases, &count);
    for k in 0..runs {
        let p = if k % 2 == 0 {
            node
        } else {
            (node.0, node.1 + 20)
        };
        step(
            &mut win,
            &mut pipe,
            Some(PointerEvent::Pressed(p.0, p.1, PointerButton::Left)),
            Some(PointerEvent::Released(p.0, p.1, PointerButton::Left)),
        );
    }
    out("Klick Baum", &phases, &count);
    let groupings = super::mlwin::GROUPINGS.len();
    let mut worst = Duration::ZERO;
    for g in (0..groupings).rev() {
        let (_, t) = timed(|| {
            win.forms.ml.set_grouping(g);
            step(&mut win, &mut pipe, None, None);
        });
        worst = worst.max(t);
    }
    out("Gruppierung", &phases, &count);
    report(case, "Gruppierung (längste)", ms(worst), "ms");
    lib.shutdown();
    drop(win);
    let _ = std::fs::remove_dir_all(dir);
}

fn walk_size(d: &Path) -> u64 {
    let mut s = 0;
    for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            s += walk_size(&p);
        } else {
            s += e.metadata().map(|m| m.len()).unwrap_or(0);
        }
    }
    s
}

fn first_file(d: &Path) -> PathBuf {
    let mut v: Vec<PathBuf> = std::fs::read_dir(d)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .collect();
    v.sort();
    let p = v.remove(0);
    if p.is_dir() {
        first_file(&p)
    } else {
        p
    }
}
