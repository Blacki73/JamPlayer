use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use jam_audio::{OutputPipe, Player};
use jam_core::{AudioSpec, PlaybackSettings, PlayerEvent};
use jam_playlist::{Entry, ItemRef, PlayMode, PlaylistId, Repeat};
use jam_session::collect::collect;
use jam_session::Session;

const CD: AudioSpec = AudioSpec::new(44_100, 2);

struct TempDir(PathBuf);
impl TempDir {
    fn new(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("jam-session-{}-{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Self(p)
    }
    fn path(&self, f: &str) -> PathBuf {
        self.0.join(f)
    }
}
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Konstanter Wert je Datei, damit die Reihenfolge im Ausgangssignal ablesbar ist.
fn wav(path: &Path, frames: usize, value: i16) {
    let ws = hound::WavSpec {
        channels: 2,
        sample_rate: 44_100,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(path, ws).unwrap();
    for _ in 0..frames * 2 {
        w.write_sample(value).unwrap();
    }
    w.finalize().unwrap();
}

fn session() -> (Session, OutputPipe) {
    let (player, pipe) = Player::offline(CD);
    player.set_playback(PlaybackSettings::EXACT);
    player.sync();
    (Session::new(player, 42), pipe)
}

fn render(s: &mut Session, pipe: &mut OutputPipe) -> (Vec<i16>, Vec<PlayerEvent>) {
    let mut out = Vec::new();
    let mut events = Vec::new();
    let mut buf = vec![0.0f32; 8192];
    let mut idle = Instant::now();
    loop {
        let n = pipe.pull(&mut buf);
        out.extend(
            buf[..n]
                .iter()
                .step_by(2)
                .map(|v| (v * 32768.0).round() as i16),
        );
        for ev in s.poll() {
            let done = ev == PlayerEvent::QueueFinished;
            events.push(ev);
            if done {
                return (out, events);
            }
        }
        if n > 0 {
            idle = Instant::now();
        } else {
            assert!(idle.elapsed() < Duration::from_secs(10), "hängt");
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

/// Folge der Werte als (Wert, Länge)-Blöcke.
fn runs(x: &[i16]) -> Vec<(i16, usize)> {
    let mut r: Vec<(i16, usize)> = Vec::new();
    for v in x {
        match r.last_mut() {
            Some((w, n)) if w == v => *n += 1,
            _ => r.push((*v, 1)),
        }
    }
    r
}

fn playlist(s: &mut Session, files: &[PathBuf]) -> (PlaylistId, Vec<ItemRef>) {
    let p = s.playlists.create("Test");
    let ids = s
        .playlists
        .get_mut(p)
        .unwrap()
        .add(files.iter().map(Entry::file))
        .unwrap();
    (
        p,
        ids.into_iter()
            .map(|entry| ItemRef { playlist: p, entry })
            .collect(),
    )
}

#[test]
fn plays_playlist_gapless_and_fills_metadata() {
    let d = TempDir::new("seq");
    let files: Vec<PathBuf> = (1..=4).map(|i| d.path(&format!("{i}.wav"))).collect();
    // kurze Titel (< Puffer) prüfen das rechtzeitige Nachreichen
    for (i, f) in files.iter().enumerate() {
        wav(f, 3000 + i * 5000, 1000 * (i as i16 + 1));
    }
    let (mut s, mut pipe) = session();
    let (p, items) = playlist(&mut s, &files);
    assert!(s.play_item(items[1]));
    let (out, events) = render(&mut s, &mut pipe);
    assert_eq!(
        runs(&out),
        vec![(2000, 8000), (3000, 13_000), (4000, 18_000)]
    );
    let started = events
        .iter()
        .filter(|e| matches!(e, PlayerEvent::TrackStarted(_)))
        .count();
    assert_eq!(started, 3);
    let e = s.playlists.get(p).unwrap().get(items[3].entry).unwrap();
    assert_eq!(e.duration, Some(CD.duration_of_frames(18_000)));
    assert!(s.now_playing().is_none());
}

#[test]
fn repeat_track_and_queue_and_stop_after_current() {
    let d = TempDir::new("modes");
    let files: Vec<PathBuf> = (1..=3).map(|i| d.path(&format!("{i}.wav"))).collect();
    for (i, f) in files.iter().enumerate() {
        wav(f, 4000, 1000 * (i as i16 + 1));
    }
    let (mut s, mut pipe) = session();
    let (_, items) = playlist(&mut s, &files);
    // Warteschlange: 3 vor 2
    s.nav.enqueue(items[2]);
    s.nav.stop_after_queue = true;
    s.play_item(items[0]);
    let (out, _) = render(&mut s, &mut pipe);
    assert_eq!(runs(&out), vec![(1000, 4000), (3000, 4000)]);

    // Titel wiederholen: lückenlos dreimal, dann „nach diesem Titel anhalten“
    s.nav.set_mode(PlayMode {
        repeat: Repeat::Track,
        shuffle: false,
    });
    s.play_item(items[1]);
    let mut out = Vec::new();
    let mut buf = vec![0.0f32; 2000];
    while out.len() < 10_000 {
        let n = pipe.pull(&mut buf);
        out.extend(
            buf[..n]
                .iter()
                .step_by(2)
                .map(|v| (v * 32768.0).round() as i16),
        );
        s.poll();
        std::thread::sleep(Duration::from_millis(1));
    }
    s.nav.stop_after_current = true;
    s.refresh();
    let (rest, _) = render(&mut s, &mut pipe);
    out.extend(rest);
    let r = runs(&out);
    assert_eq!(r.len(), 1, "nur Titel 2, ohne Lücke: {r:?}");
    assert_eq!(r[0].0, 2000);
    assert_eq!(r[0].1 % 4000, 0, "endet an einer Titelgrenze: {r:?}");
    assert!(r[0].1 >= 12_000, "{r:?}");
}

#[test]
fn broken_entry_is_skipped() {
    let d = TempDir::new("broken");
    let files = vec![d.path("1.wav"), d.path("fehlt.wav"), d.path("3.wav")];
    wav(&files[0], 3000, 1000);
    wav(&files[2], 3000, 3000);
    let (mut s, mut pipe) = session();
    let (_, items) = playlist(&mut s, &files);
    s.play_item(items[0]);
    let (out, events) = render(&mut s, &mut pipe);
    assert_eq!(runs(&out), vec![(1000, 3000), (3000, 3000)]);
    assert!(events
        .iter()
        .any(|e| matches!(e, PlayerEvent::TrackError { .. })));
}

/// X3: Ein fehlender Eintrag wird beim direkten Abspielen übersprungen (ohne Fehler der
/// Engine); auch einer, der als nächster eingereiht war. Die Sitzung meldet die Dateien.
#[test]
fn missing_entries_skipped_and_reported() {
    let d = TempDir::new("missing");
    let files = vec![
        d.path("fehlt-a.wav"),
        d.path("2.wav"),
        d.path("fehlt-b.wav"),
        d.path("4.wav"),
    ];
    wav(&files[1], 3000, 2000);
    wav(&files[3], 3000, 4000);
    let (mut s, mut pipe) = session();
    let (_, items) = playlist(&mut s, &files);
    assert!(
        s.play_item(items[0]),
        "springt auf den nächsten vorhandenen"
    );
    assert_eq!(s.nav.current(), Some(items[1]));
    let (out, _) = render(&mut s, &mut pipe);
    assert_eq!(runs(&out), vec![(2000, 3000), (4000, 3000)]);
    let mut missing = s.take_missing();
    missing.sort();
    assert_eq!(missing, vec![files[0].clone(), files[2].clone()]);
    assert!(s.take_missing().is_empty());
    assert!(s.play_item(items[2]));
    assert_eq!(s.nav.current(), Some(items[3]));
    assert_eq!(s.take_missing(), vec![files[2].clone()]);
    s.stop();
    // nur fehlende Einträge: nichts zu spielen
    std::fs::remove_file(&files[1]).unwrap();
    std::fs::remove_file(&files[3]).unwrap();
    assert!(!s.play_item(items[0]));
    assert_eq!(s.take_missing().len(), 4);
}

#[test]
fn next_previous_and_bookmark() {
    let d = TempDir::new("nav");
    let files: Vec<PathBuf> = (1..=3).map(|i| d.path(&format!("{i}.wav"))).collect();
    for (i, f) in files.iter().enumerate() {
        wav(f, 44_100 * 3, 1000 * (i as i16 + 1));
    }
    let (mut s, mut pipe) = session();
    let (_, items) = playlist(&mut s, &files);
    assert!(s.play());
    assert_eq!(s.nav.current(), Some(items[0]));
    assert!(s.next_track());
    assert!(s.next_track());
    assert_eq!(s.nav.current(), Some(items[2]));
    assert!(s.previous_track());
    assert_eq!(s.nav.current(), Some(items[1]));
    // kleine Blöcke, damit der 3-s-Titel nicht in einem Durchlauf vorbei ist
    let mut buf = vec![0.0f32; 512];
    let t = Instant::now();
    while s.now_playing().map(|n| n.0) != Some(items[1]) {
        pipe.pull(&mut buf);
        s.poll();
        // der Engine Zeit geben (sie wacht alle 5 ms auf), sonst liegen beide Titelstarts in
        // einer Runde
        std::thread::sleep(Duration::from_millis(1));
        assert!(t.elapsed() < Duration::from_secs(5));
    }
    assert!(s.add_bookmark(None));
    assert_eq!(
        s.bookmarks.all()[0].location,
        jam_playlist::Location::File(files[1].clone())
    );
    s.stop();
    assert!(!s.next_track() || s.nav.current() == Some(items[2]));
}

#[test]
fn collect_prefers_cue_tracks() {
    let d = TempDir::new("collect");
    std::fs::create_dir_all(d.path("Album/CD2")).unwrap();
    wav(&d.path("Album/image.wav"), 44_100 * 2, 500);
    wav(&d.path("Album/bonus 10.wav"), 100, 1);
    wav(&d.path("Album/bonus 9.wav"), 100, 1);
    wav(&d.path("Album/CD2/x.wav"), 100, 1);
    std::fs::write(d.path("Album/cover.jpg"), b"").unwrap();
    std::fs::write(
        d.path("Album/image.cue"),
        "FILE \"image.wav\" WAVE\n TRACK 01 AUDIO\n  TITLE \"A\"\n  INDEX 01 00:00:00\n TRACK 02 AUDIO\n  TITLE \"B\"\n  INDEX 01 00:01:00\n",
    )
    .unwrap();
    let c = collect(
        &[
            d.path("Album").into_os_string(),
            "http://radio.invalid/s".into(),
            d.path("nix.mp3").into_os_string(),
        ],
        jam_playlist::text::DEFAULT_FALLBACK,
    );
    let names: Vec<String> = c.entries.iter().map(|e| e.display_name()).collect();
    assert_eq!(
        names,
        [
            "A",
            "B",
            "bonus 9.wav",
            "bonus 10.wav",
            "x.wav",
            "http://radio.invalid/s"
        ]
    );
    assert_eq!(c.errors.len(), 1);

    // CUE-Titel spielen exakt ihre Abschnitte
    let (mut s, mut pipe) = session();
    let p = s.playlists.create("Album");
    let ids = s
        .playlists
        .get_mut(p)
        .unwrap()
        .add(c.entries[..2].to_vec())
        .unwrap();
    s.play_item(ItemRef {
        playlist: p,
        entry: ids[0],
    });
    let (out, events) = render(&mut s, &mut pipe);
    assert_eq!(out.len(), 44_100 * 2);
    let durations: Vec<Option<Duration>> = events
        .iter()
        .filter_map(|e| match e {
            PlayerEvent::TrackStarted(i) => Some(i.duration),
            _ => None,
        })
        .collect();
    assert_eq!(
        durations,
        vec![Some(Duration::from_secs(1)), Some(Duration::from_secs(1))]
    );
}

/// BUG-023: Wird die laufende Playlist gelöscht, während noch Ereignisse der Engine zu
/// vorab geöffneten Titeln anstehen (`TrackOpened`, `TrackStarted`), darf die Navigation
/// danach nicht auf einen Eintrag der gelöschten Playlist zeigen.
#[test]
fn stale_events_after_forgetting_playlist_are_ignored() {
    let d = TempDir::new("forget");
    let files: Vec<PathBuf> = (1..=8).map(|i| d.path(&format!("{i}.wav"))).collect();
    for (i, f) in files.iter().enumerate() {
        wav(f, 1500, 1000 * (i as i16 + 1));
    }
    let (mut s, mut pipe) = session();
    let (p, items) = playlist(&mut s, &files);
    // eine zweite Playlist, damit die erste wirklich entfernt wird
    s.playlists.create("Andere");
    assert!(s.play_item(items[0]));
    // bis zum ersten Titel verarbeiten; der zweite ist dann eingereiht
    let mut buf = vec![0.0f32; 1024];
    let t = Instant::now();
    while s.now_playing().is_none() {
        pipe.pull(&mut buf);
        s.poll();
        assert!(t.elapsed() < Duration::from_secs(10), "startet nicht");
        std::thread::sleep(Duration::from_millis(1));
    }
    // Ausgabe weiter abnehmen, ohne Ereignisse zu verarbeiten: die Engine öffnet den
    // eingereihten Titel, die Meldungen bleiben liegen
    for _ in 0..40 {
        pipe.pull(&mut buf);
        std::thread::sleep(Duration::from_millis(5));
    }
    s.stop();
    s.forget_playlist(p);
    s.playlists.remove(p).unwrap();
    let t = Instant::now();
    while t.elapsed() < Duration::from_millis(300) {
        pipe.pull(&mut buf);
        s.poll();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(s.nav.current(), None);
    assert!(
        s.now_playing().is_none_or(|(i, _)| i.playlist != p),
        "{:?}",
        s.now_playing().map(|(i, _)| i)
    );
}
