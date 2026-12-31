use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use jam_audio::{OutputPipe, Player};
use jam_core::{AudioSpec, PlaybackSettings, PlayerEvent, ReplayGainMode};
use jam_playlist::{Entry, ItemRef, PlayMode, Range, Repeat};
use jam_session::state::SessionState;
use jam_session::Session;

const CD: AudioSpec = AudioSpec::new(44_100, 2);

fn session() -> (Session, OutputPipe) {
    let (player, pipe) = Player::offline(CD);
    player.set_playback(PlaybackSettings::EXACT);
    player.sync();
    (Session::new(player, 1), pipe)
}

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("jam-state-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Linker Kanal = Frame-Index (mod 30 000), damit die Position ablesbar ist.
fn ramp_wav(path: &Path, frames: usize) {
    let ws = hound::WavSpec {
        channels: 2,
        sample_rate: 44_100,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(path, ws).unwrap();
    for i in 0..frames {
        w.write_sample((i % 30_000) as i16).unwrap();
        w.write_sample(0i16).unwrap();
    }
    w.finalize().unwrap();
}

#[test]
fn snapshot_roundtrip_is_lossless() {
    let (mut s, _pipe) = session();
    let a = s.playlists.create("Alben");
    let b = s.playlists.create("Gesperrt");
    let odd = PathBuf::from(OsStr::from_bytes(b"/m/kaputt\xFF.flac"));
    let ids = s
        .playlists
        .get_mut(a)
        .unwrap()
        .add([
            Entry {
                title: Some("Eins".into()),
                artist: Some("Band".into()),
                range: Some(Range {
                    start: Duration::from_nanos(240_493_333_333),
                    end: None,
                }),
                cue_sheet: Some("/m/disc.cue".into()),
                duration: Some(Duration::from_millis(1234)),
                track_number: Some(2),
                ..Entry::file("/m/disc.flac")
            },
            Entry::file(odd.clone()),
            Entry::url("http://radio.invalid/s"),
        ])
        .unwrap();
    s.playlists
        .get_mut(b)
        .unwrap()
        .add([Entry::file("/x.ogg")])
        .unwrap();
    s.playlists.get_mut(b).unwrap().set_locked(true);
    // intelligente Playlist (W5): Kennung der Definition
    s.playlists.get_mut(b).unwrap().smart = Some(7);
    // BUG-106: Gruppen nach Album
    s.playlists.get_mut(b).unwrap().group_by_album = true;
    s.playlists.set_active(b).unwrap();
    s.nav.set_mode(PlayMode {
        repeat: Repeat::Playlist,
        shuffle: true,
    });
    s.nav.enqueue(ItemRef {
        playlist: a,
        entry: ids[2],
    });
    s.bookmarks.add(jam_playlist::Bookmark {
        name: "Stelle".into(),
        location: jam_playlist::Location::File(odd.clone()),
        range: None,
        position: Duration::from_secs(42),
        kind: jam_playlist::BookmarkKind::Podcast,
    });
    s.player().set_volume(0.25);
    let mut pb = PlaybackSettings::default();
    pb.replay_gain.mode = ReplayGainMode::Album;
    pb.tempo = 1.25;
    s.player().set_playback(pb);
    let mut dsp = s.player().dsp();
    dsp.eq.enabled = true;
    dsp.eq.gains_db[3] = 4.5;
    s.player().set_dsp(dsp);

    let snap = s.snapshot();
    let json = snap.to_json();
    assert!(json.contains("\"Eins\""));
    let back = SessionState::from_json(&json).unwrap();
    assert_eq!(back, snap);

    let (mut t, _pipe2) = session();
    t.restore(&back);
    assert_eq!(t.snapshot(), snap, "wiederhergestellt = Original");
    let lists = t.playlists.all();
    assert!(lists[1].is_locked());
    assert_eq!((lists[0].smart, lists[1].smart), (None, Some(7)));
    assert!(!lists[0].group_by_album && lists[1].group_by_album);
    assert!(json.contains("\"smart\": 7") || json.contains("\"smart\":7"));
    assert_eq!(t.playlists.active(), Some(lists[1].id));
    assert_eq!(
        lists[0].entries()[1].location,
        Some(jam_playlist::Location::File(odd))
    );
    assert_eq!(t.nav.queue().count(), 1);
    assert_eq!(t.player().playback().tempo, 1.25);
    // W-3: Art des Lesezeichens bleibt
    assert!(json.contains("\"kind\": \"podcast\"") || json.contains("\"kind\":\"podcast\""));
    assert_eq!(
        t.bookmarks.all()[0].kind,
        jam_playlist::BookmarkKind::Podcast
    );
}

#[test]
fn file_io_and_versions() {
    let d = tmp("io");
    let path = d.join("sub/session.json");
    assert!(SessionState::load(&path).unwrap().is_none());
    let (s, _pipe) = session();
    s.snapshot().save(&path).unwrap();
    assert!(SessionState::load(&path).unwrap().is_some());
    assert!(!d.join("sub/session.json.tmp").exists());
    // ältere Dateien ohne neue Felder sind lesbar, neuere Versionen werden abgelehnt
    assert!(SessionState::from_json("{\"version\":1,\"playlists\":[{\"name\":\"x\"}]}").is_ok());
    assert!(SessionState::from_json("{\"version\":99}").is_err());
    assert!(SessionState::from_json("kein json").is_err());
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn resume_continues_at_saved_position() {
    let d = tmp("resume");
    let f = d.join("a.wav");
    ramp_wav(&f, 44_100 * 3);
    let (mut s, mut pipe) = session();
    let p = s.playlists.create("P");
    s.playlists
        .get_mut(p)
        .unwrap()
        .add([Entry::file(&f)])
        .unwrap();
    assert!(s.play());
    // bis etwa 1 s abspielen (Positionsereignisse kommen alle 100 ms)
    let mut buf = vec![0.0f32; 512];
    let t = Instant::now();
    while s.position() < Duration::from_millis(1000) {
        pipe.pull(&mut buf);
        s.poll();
        std::thread::sleep(Duration::from_millis(1));
        assert!(t.elapsed() < Duration::from_secs(10));
    }
    let snap = s.snapshot();
    let saved = snap.position();
    assert!(saved >= Duration::from_millis(1000));
    drop(s);

    let (mut r, mut pipe) = session();
    r.restore(&snap);
    assert!(r.resume());
    let mut out = Vec::new();
    let mut buf = vec![0.0f32; 4096];
    loop {
        let n = pipe.pull(&mut buf);
        out.extend_from_slice(&buf[..n]);
        if r.poll().contains(&PlayerEvent::QueueFinished) {
            break;
        }
        if n == 0 {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    let first = (out[0] * 32768.0).round() as usize;
    let want = (CD.nearest_frame(saved) % 30_000) as usize;
    assert_eq!(first, want, "Fortsetzung an der gespeicherten Position");
    assert_eq!(out.len() / 2, 44_100 * 3 - CD.nearest_frame(saved) as usize);
    std::fs::remove_dir_all(d).unwrap();
}

/// U5: Equalizer, Ein/Aus, Vorverstärkung, Balance und das offene Equalizer-Fenster bleiben
/// über Speichern und Laden erhalten; ältere Dateien ohne die Felder laden mit Vorgaben.
#[test]
fn equalizer_state_roundtrip() {
    let (s, _pipe) = session();
    let mut d = s.player().dsp();
    d.eq.enabled = true;
    d.eq.preamp_db = -4.5;
    d.eq.gains_db[3] = 7.2;
    d.balance = -0.35;
    s.player().set_dsp(d);
    let mut st = s.snapshot();
    st.equalizer_window = true;
    let back = SessionState::from_json(&st.to_json()).unwrap();
    assert_eq!(back, st);
    let (mut s2, _pipe2) = session();
    s2.restore(&back);
    let d2 = s2.player().dsp();
    assert!(d2.eq.enabled);
    assert_eq!(d2.eq.preamp_db, -4.5);
    assert_eq!(d2.eq.gains_db[3], 7.2);
    assert_eq!(d2.balance, -0.35);
    // ohne Fenster: Feld fehlt in der Datei; ohne Balance: 0
    st.equalizer_window = false;
    let text = st.to_json();
    assert!(!text.contains("equalizer_window"));
    let old = text.replace("\"balance\"", "\"balance_unbekannt\"");
    let back = SessionState::from_json(&old).unwrap();
    assert!(!back.equalizer_window);
    assert_eq!(back.dsp.balance, 0.0);
}

/// U6: Fensterlagen und Andockzustand bleiben erhalten; leer fehlen sie in der Datei.
#[test]
fn window_layout_roundtrip() {
    use jam_session::state::{WindowGeom, WindowLayout};
    let mut st = SessionState::default();
    assert!(!st.to_json().contains("windows"));
    st.windows = WindowLayout {
        main: Some(WindowGeom {
            x: 10,
            y: 20,
            w: 369,
            h: 198,
        }),
        playlist_detached: true,
        // D2: Faktor und Gerätelage beim Speichern
        scale: 130,
        main_screen: Some((13, 26)),
        playlist: Some(WindowGeom {
            x: 10,
            y: 218,
            w: 369,
            h: 442,
        }),
        equalizer: None,
        // V3: Infobox, Schnellinfo, Tray-Steuerung
        infobox: Some(WindowGeom {
            x: 636,
            y: 415,
            w: 328,
            h: 170,
        }),
        infobox_open: true,
        quick_info_off: true,
        tray_pinned: true,
        tray_on_top: false,
        // V4: eingebaute Visualisierung
        visualization: Some("scope".into()),
        // W2: Musikbibliothek
        library: Some(WindowGeom {
            x: 10,
            y: 20,
            w: 640,
            h: 476,
        }),
        library_open: true,
        library_split: Some(180),
        library_grouping: Some(2),
        // N6: Sortierung und Spaltenfilter je Ansicht
        library_columns: [(
            "0:2".to_owned(),
            jam_session::state::LibraryColumns {
                sort: Some((4, true)),
                hidden: [(5, vec!["Jazz".to_owned(), String::new()])]
                    .into_iter()
                    .collect(),
                // BUG-090: Spaltenbreiten
                widths: [(2, 180), (4, 60)].into_iter().collect(),
                // W-7: Text- und Bereichsfilter
                text: [(
                    3,
                    jam_session::state::LibraryTextFilter {
                        values: vec!["Rock".to_owned()],
                        contains: vec!["ai".to_owned()],
                        empty: true,
                    },
                )]
                .into_iter()
                .collect(),
                ranges: [(
                    11,
                    jam_session::state::LibraryRangeFilter {
                        from: Some(20260101),
                        to: None,
                        empty: false,
                    },
                )]
                .into_iter()
                .collect(),
            },
        )]
        .into_iter()
        .collect(),
        // R2c (BUG-058): Zustand je ACS4-Skin
        skin_frames: [(
            "klappen.acs4".to_owned(),
            jam_session::state::SkinFrames {
                playlist: true,
                library: false,
                w: 550,
                h: 235,
            },
        )]
        .into_iter()
        .collect(),
        // BUG-112: Zähler je Skin (Farbschema)
        skin_counters: [(
            "messa.acs5".to_owned(),
            [("ThemeController".to_owned(), 2)].into_iter().collect(),
        )]
        .into_iter()
        .collect(),
        // BUG-115: eigene Fenster je Skin
        skin_windows: [(
            "m5.acs5".to_owned(),
            [(
                "opt".to_owned(),
                jam_session::state::SkinWindow {
                    size: None,
                    open: true,
                    pos: Some((120, 80)),
                },
            )]
            .into_iter()
            .collect(),
        )]
        .into_iter()
        .collect(),
    };
    let json = st.to_json();
    assert!(json.contains("visualization") && json.contains("scope"));
    assert!(json.contains("klappen.acs4"));
    let back = SessionState::from_json(&json).unwrap();
    assert_eq!(back.windows, st.windows);
}
