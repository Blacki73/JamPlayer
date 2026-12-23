//! Desktop-Einbindung der Oberflächen (U1): MPRIS-Zustand aus der Sitzung, Aufträge der
//! Gegenstelle an die Sitzung, Übergabe an eine laufende Instanz. Eigene Festlegungen
//! (Rückfragen 149–153); das Protokoll liegt in `jam-desktop`.
//!
//! V1 (Rückfragen 190 ff.): Symbol im Infobereich (StatusNotifierItem) und globale
//! Tastenkürzel (Portal `GlobalShortcuts`) für die Skin-Oberfläche
//! ([`Desktop::enable_shell`]); ihre Aufträge laufen über denselben Weg wie MPRIS.

use std::path::{Path, PathBuf};
use std::time::Duration;

use jam_core::PlayerState;
use jam_desktop::shortcuts::{self, GlobalShortcuts, ShortcutEvent};
use jam_desktop::tray::{self, Tray, TrayCommand, TrayState};
use jam_desktop::{Command, HandOver, Mpris, Snapshot, Status, Track};
use jam_session::Session;

use crate::skinwin;

/// Was die Oberfläche selbst erledigen muss.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    /// Fenster nach vorn.
    pub raise: bool,
    /// Programm beenden.
    pub quit: bool,
    /// Zustand der Sitzung geändert (neu zeichnen).
    pub changed: bool,
    /// Zu öffnende Dateien/Ordner (zweite Instanz, `OpenUri`): anhängen und den ersten neuen
    /// Eintrag abspielen. Die Skin-Oberfläche öffnet dafür ggf. erst eine Sitzung.
    pub open: Vec<PathBuf>,
    /// Alle Fenster zeigen bzw. verstecken (Infobereich, V1).
    pub toggle_window: bool,
    /// Fenster zeigen und nach vorn (globales Kürzel, V1).
    pub show_window: bool,
    /// Tray-Steuerung zeigen (Menü des Infobereichs, V3).
    pub show_control: bool,
}

/// Vorgabe des Lautstärkeschritts für Mausrad am Symbol und globale Kürzel (wie +/−,
/// Rückfrage 191; einstellbar seit V5).
pub const VOLUME_STEP: f64 = 0.02;

/// Verbindung zum Desktop (MPRIS; Infobereich und globale Kürzel, V1).
pub struct Desktop {
    mpris: Mpris,
    /// Der Skin hat eine Tray-Steuerung (V3)
    pub tray_control: bool,
    tray: Option<Tray>,
    shortcuts: Option<GlobalShortcuts>,
    /// Lautstärkeschritt (Einstellung, V5)
    pub volume_step: f64,
    /// Bibliothek für die Bewertung des laufenden Titels (W1)
    pub library: Option<std::sync::Arc<jam_library::LibraryService>>,
    /// Cover-Speicher (W3): `mpris:artUrl` aus dem Plattenspeicher
    pub covers: Option<std::sync::Arc<std::sync::Mutex<crate::covers::CoverStore>>>,
    /// Zeile für den Tooltip im Infobereich (X3: Schlaftimer, Wecker)
    pub sched_tip: String,
}

/// Menütexte des Infobereichs in der Sprache der Oberfläche (V5).
pub fn tray_labels() -> tray::TrayLabels {
    use crate::i18n::tr;
    let s = |k: &'static str| tr(k).to_owned();
    tray::TrayLabels {
        pause: s("tray.pause"),
        play: s("tray.play"),
        stop: s("tray.stop"),
        next: s("tray.next"),
        previous: s("tray.previous"),
        hide_window: s("tray.hide_window"),
        show_window: s("tray.show_window"),
        show_control: s("tray.show_control"),
        quit: s("tray.quit"),
        no_title: s("tray.no_title"),
    }
}

/// Beschreibungen der globalen Kürzel für den Dialog des Desktops (V5).
pub fn shortcut_descriptions() -> Vec<String> {
    use crate::i18n::tr;
    shortcuts::SHORTCUTS
        .iter()
        .map(|s| match s.id {
            shortcuts::PLAY_PAUSE => tr("global.play_pause"),
            shortcuts::STOP => tr("global.stop"),
            shortcuts::NEXT => tr("global.next"),
            shortcuts::PREVIOUS => tr("global.previous"),
            shortcuts::VOLUME_UP => tr("global.volume_up"),
            shortcuts::VOLUME_DOWN => tr("global.volume_down"),
            shortcuts::SHOW_WINDOW => tr("global.show_window"),
            _ => s.description,
        })
        .map(str::to_owned)
        .collect()
}

impl Desktop {
    /// Am Session-Bus anmelden. Ohne Bus (oder bei Fehlern) `None`; eine Meldung nur mit
    /// `JAMPLAYER_DEBUG` (Rückfrage 149). `extra` = `--new-instance`.
    pub fn start(extra: bool) -> Option<Desktop> {
        match Mpris::start(extra) {
            Ok(mpris) => {
                if skinwin::debug_enabled() {
                    eprintln!("MPRIS: angemeldet als {}", mpris.bus_name());
                }
                Some(Desktop {
                    mpris,
                    tray_control: false,
                    tray: None,
                    shortcuts: None,
                    volume_step: VOLUME_STEP,
                    library: None,
                    covers: None,
                    sched_tip: String::new(),
                })
            }
            Err(e) => {
                if skinwin::debug_enabled() {
                    eprintln!("MPRIS nicht verfügbar ({e}); weiter ohne Desktop-Einbindung.");
                }
                None
            }
        }
    }

    /// Symbol im Infobereich und globale Kürzel einrichten (Skin-Oberfläche, V1). Ohne
    /// Watcher bzw. Portal geht alles still weiter; Hinweise nur mit `JAMPLAYER_DEBUG`.
    pub fn enable_shell(&mut self) {
        let icon = jam_render::icon::images()
            .iter()
            .map(|i| tray::pixmap_from_rgba(i.size, i.size, &i.rgba))
            .collect();
        match Tray::start(icon) {
            Ok(t) => {
                if skinwin::debug_enabled() {
                    if t.registered() {
                        eprintln!("Infobereich: angemeldet als {}", t.bus_name());
                    } else {
                        eprintln!(
                            "Infobereich: kein StatusNotifierWatcher; das Symbol erscheint, \
                             sobald einer da ist."
                        );
                    }
                }
                self.tray = Some(t);
            }
            Err(e) => {
                if skinwin::debug_enabled() {
                    eprintln!("Infobereich nicht verfügbar ({e}).");
                }
            }
        }
        self.shortcuts = Some(GlobalShortcuts::start_described(shortcut_descriptions()));
    }

    /// Globale Kürzel erneut beim Portal anmelden (Dialog „Einstellungen“, V5): eine neue
    /// Portal-Sitzung, der Desktop zeigt seine Zuordnung erneut. `false` ohne Desktop-Shell.
    pub fn rebind_shortcuts(&mut self) -> bool {
        if self.shortcuts.is_none() {
            return false;
        }
        self.shortcuts = Some(GlobalShortcuts::start_described(shortcut_descriptions()));
        true
    }

    /// Ein Infobereich nimmt das Symbol an (Schließen in den Infobereich möglich, V1).
    pub fn tray_available(&self) -> bool {
        self.tray.as_ref().is_some_and(Tray::registered)
    }

    /// Aufträge aus Infobereich und globalen Kürzeln als MPRIS-Aufträge bzw. in `out`.
    fn shell_commands(&mut self, out: &mut Outcome, volume: Option<f64>) -> Vec<Command> {
        let mut cmds = Vec::new();
        let unit = self.volume_step;
        let step = |n: i32| volume.map(|v| Command::SetVolume(v + f64::from(n) * unit));
        for c in self.tray.iter().flat_map(Tray::take_commands) {
            match c {
                TrayCommand::Activate | TrayCommand::ToggleWindow => out.toggle_window = true,
                TrayCommand::ShowControl => out.show_control = true,
                TrayCommand::PlayPause => cmds.push(Command::PlayPause),
                TrayCommand::Stop => cmds.push(Command::Stop),
                TrayCommand::Next => cmds.push(Command::Next),
                TrayCommand::Previous => cmds.push(Command::Previous),
                TrayCommand::Quit => out.quit = true,
                TrayCommand::Volume(n) => cmds.extend(step(n)),
            }
        }
        for e in self.shortcuts.iter().flat_map(GlobalShortcuts::take_events) {
            match e {
                ShortcutEvent::Activated(id) => match id.as_str() {
                    shortcuts::PLAY_PAUSE => cmds.push(Command::PlayPause),
                    shortcuts::STOP => cmds.push(Command::Stop),
                    shortcuts::NEXT => cmds.push(Command::Next),
                    shortcuts::PREVIOUS => cmds.push(Command::Previous),
                    shortcuts::VOLUME_UP => cmds.extend(step(1)),
                    shortcuts::VOLUME_DOWN => cmds.extend(step(-1)),
                    shortcuts::SHOW_WINDOW => out.show_window = true,
                    _ => {}
                },
                ShortcutEvent::Ready(ids) => {
                    if skinwin::debug_enabled() {
                        eprintln!("Globale Tastenkürzel: {} angemeldet.", ids.len());
                    }
                }
                ShortcutEvent::Unavailable(e) => {
                    if skinwin::debug_enabled() {
                        eprintln!("Globale Tastenkürzel nicht verfügbar ({e}).");
                    }
                }
            }
        }
        cmds
    }

    /// Wartende Aufträge auf `session` anwenden und den Zustand melden; `visible`: Fenster
    /// sichtbar (Menütext im Infobereich).
    pub fn pump(&mut self, session: Option<&mut Session>, visible: bool) -> Outcome {
        let mut out = Outcome::default();
        let mut cmds = self.mpris.take_commands();
        let volume = session.as_deref().map(|s| f64::from(s.player().volume()));
        cmds.extend(self.shell_commands(&mut out, volume));
        let mut session = session;
        for c in cmds {
            match c {
                Command::Raise => out.raise = true,
                Command::Quit => out.quit = true,
                Command::Open(paths) => out.open.extend(paths),
                Command::OpenUri(uri) => out.open.extend(jam_desktop::path_of_uri(&uri)),
                c => {
                    if let Some(s) = session.as_deref_mut() {
                        apply(s, &c);
                        out.changed = true;
                    }
                }
            }
        }
        let mut radio_st = None;
        let mut rec_line = None;
        let snap = match session {
            Some(s) => {
                if out.changed {
                    s.poll();
                }
                radio_st = s
                    .now_playing()
                    .and_then(|(_, i)| crate::radio::status_of(i));
                // Stream-Aufnahme (Y3): Dauer und Größe
                rec_line = s
                    .now_playing()
                    .and_then(|(_, i)| crate::radio::recording_of(i))
                    .and_then(|r| crate::radio::record_tooltip_line(&r));
                let mut snap = snapshot(s);
                // Bewertung aus der Bibliothek (W1)
                if let (Some(t), Some(lib), Some((_, info))) =
                    (snap.track.as_mut(), &self.library, s.now_playing())
                {
                    t.rating = lib.rating(&info.path).map(|r| f64::from(r) / 5.0);
                }
                // Cover (W3): Datei im Plattenspeicher; ohne ihn bleibt das Ordnerbild
                if let (Some(t), Some(c), Some((_, info))) =
                    (snap.track.as_mut(), &self.covers, s.now_playing())
                {
                    let mut c = c.lock().unwrap_or_else(|e| e.into_inner());
                    if c.disk_dir().is_some() {
                        t.art_url = c
                            .disk_file(&info.path, self.library.as_deref())
                            .map(|p| jam_desktop::file_url(&p));
                    }
                }
                // Sender aus dem Radio-Browser (Y3b): Logo als Cover-Ersatz
                if let (Some(t), Some((_, info))) = (snap.track.as_mut(), s.now_playing()) {
                    if t.art_url.is_none() && jam_audio::is_stream_url(&info.path) {
                        t.art_url = crate::rbrowser::stream_logo_file(&info.path)
                            .map(|p| jam_desktop::file_url(&p));
                    }
                }
                snap
            }
            None => Snapshot::default(),
        };
        if let Some(t) = self.tray.as_mut() {
            let mut st = tray_state(&snap, visible);
            st.control = self.tray_control;
            st.labels = tray_labels();
            st.extra = self.sched_tip.clone();
            // Internetradio (Y1): Sender und Füllstand des Puffers
            let lines = radio_st
                .as_ref()
                .map(crate::radio::tooltip_line)
                .into_iter()
                .chain(rec_line);
            for line in lines {
                st.extra = if st.extra.is_empty() {
                    line
                } else {
                    format!("{}\n{line}", st.extra)
                };
            }
            t.update(st);
        }
        self.mpris.update(snap);
        out
    }
}

/// Tooltip und Menüzustand des Symbols: „Künstler – Titel“ bzw. nur der Titel.
pub fn tray_state(snap: &Snapshot, visible: bool) -> TrayState {
    let title = snap
        .track
        .as_ref()
        .map(|t| match (&t.artist, &t.title) {
            (Some(a), Some(b)) => format!("{a} – {b}"),
            (None, Some(b)) => b.clone(),
            (Some(a), None) => a.clone(),
            (None, None) => String::new(),
        })
        .unwrap_or_default();
    TrayState {
        title,
        playing: snap.status == Status::Playing,
        visible,
        control: false,
        labels: tray::TrayLabels::default(),
        extra: String::new(),
    }
}

/// Auftrag an die Sitzung (ohne Fenster- und Öffnen-Aufträge).
pub fn apply(s: &mut Session, c: &Command) {
    match c {
        Command::Play => {
            if s.state() == PlayerState::Stopped && !s.resume_position().is_zero() {
                s.resume();
            } else {
                s.play();
            }
        }
        Command::Pause => {
            if s.state() == PlayerState::Playing {
                s.pause();
            }
        }
        Command::PlayPause => {
            if s.state() == PlayerState::Stopped && !s.resume_position().is_zero() {
                s.resume();
            } else {
                s.toggle_pause();
            }
        }
        Command::Stop => s.stop(),
        Command::Next => {
            s.next_track();
        }
        Command::Previous => {
            s.previous_track();
        }
        Command::Seek(off) => {
            if s.state() == PlayerState::Stopped {
                return;
            }
            let pos = s.position().as_micros() as i64 + off;
            let len = s.now_playing().and_then(|(_, i)| i.duration);
            // MPRIS: hinter das Ende = nächster Titel; vor den Anfang = Anfang
            if len.is_some_and(|l| pos > l.as_micros() as i64) {
                s.next_track();
            } else {
                s.seek(Duration::from_micros(pos.max(0) as u64));
            }
        }
        Command::SetPosition {
            track_id,
            position_us,
        } => {
            let Some((_, info)) = s.now_playing() else {
                return;
            };
            let current = Track {
                id: crate::radio::title_id(info),
                ..Track::default()
            }
            .track_id();
            let len = info.duration.map(|d| d.as_micros() as i64);
            // MPRIS: falsche Kennung oder Position außerhalb des Titels wird ignoriert
            if *track_id != current || *position_us < 0 || len.is_some_and(|l| *position_us > l) {
                return;
            }
            s.seek(Duration::from_micros(*position_us as u64));
        }
        Command::SetVolume(v) => s.player().set_volume(v.clamp(0.0, 1.0) as f32),
        Command::OpenUri(_) | Command::Open(_) | Command::Raise | Command::Quit => {}
    }
}

/// MPRIS-Zustand der Sitzung.
pub fn snapshot(s: &Session) -> Snapshot {
    let status = match s.state() {
        PlayerState::Playing => Status::Playing,
        PlayerState::Paused => Status::Paused,
        PlayerState::Stopped => Status::Stopped,
    };
    let track = s.now_playing().map(|(_, info)| {
        let mut t = track_of(info);
        // Titel aus der Playlist, falls die Datei keinen hat
        if t.title.is_none() {
            t.title = s.now_playing_entry().and_then(|e| e.title.clone());
        }
        // Internetradio (Y1): Angaben des Stroms; je ICY- bzw. HLS-Titel eine neue
        // `mpris:trackid` (Y6, Antworten 278/311)
        // Kennung und Titel aus derselben Ablesung des Stromzustands (BUG-025)
        let stream = crate::radio::status_of(info);
        t.id = crate::radio::title_id_with(info, stream.as_ref());
        if let Some(st) = stream {
            t.length_us = None;
            t.url = Some(st.url.clone());
            if st.stream_title.is_some() {
                t.title = st.title.clone();
                t.artist = st.artist.clone();
            } else if t.title.is_none() {
                t.title = st.station.clone();
            }
            if st.station.is_some() {
                t.album = st.station.clone();
            }
        }
        t
    });
    let has_entries = s
        .playlists
        .active()
        .and_then(|id| s.playlists.get(id))
        .is_some_and(|l| !l.entries().is_empty())
        || track.is_some();
    Snapshot {
        status,
        position_us: if status == Status::Stopped {
            0
        } else {
            s.position().as_micros() as i64
        },
        volume: f64::from(s.player().volume()),
        can_play: has_entries,
        can_go_next: has_entries,
        can_go_previous: has_entries,
        track,
    }
}

fn track_of(info: &jam_core::TrackInfo) -> Track {
    Track {
        id: info.tag,
        title: info.title.clone().or_else(|| {
            info.path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
        }),
        artist: info.artist.clone(),
        album: info.album.clone(),
        url: Some(jam_desktop::file_url(&info.path)),
        length_us: info.duration.map(|d| d.as_micros() as i64),
        art_url: cover_of(&info.path).map(|p| jam_desktop::file_url(&p)),
        rating: None,
    }
}

/// Coverbild im Ordner des Titels (Rückfrage 153): `cover`, `folder`, `front`, `album`
/// (`.jpg`, `.jpeg`, `.png`, Groß-/Kleinschreibung egal), erster Treffer in dieser
/// Reihenfolge. Seit W1 gemeinsam mit der Bibliothek.
pub fn cover_of(track: &Path) -> Option<PathBuf> {
    jam_library::scan::folder_cover(track)
}

/// Einzelinstanz (Rückfrage 150): Läuft schon eine Instanz, bekommt sie die Dateien (bzw. ohne
/// Dateien: Fenster nach vorn); dann `true` = dieser Aufruf endet.
pub fn handed_over(files: &[PathBuf]) -> bool {
    match jam_desktop::hand_over(files) {
        HandOver::Delivered => {
            if files.is_empty() {
                println!("{}", crate::i18n::tr("msg.handed_over.raise"));
            } else {
                println!(
                    "{}",
                    crate::i18n::trf("msg.handed_over.files", &[("n", &files.len().to_string())])
                );
            }
            true
        }
        HandOver::NoInstance => false,
        HandOver::Failed(e) => {
            if skinwin::debug_enabled() {
                eprintln!("Übergabe an laufende Instanz nicht möglich ({e}).");
            }
            false
        }
    }
}

/// Dateien anhängen und den ersten neuen Eintrag abspielen (zweite Instanz, `OpenUri`;
/// Rückfrage 151). Liefert `true`, wenn etwas hinzugekommen ist.
pub fn open_in_session(s: &mut Session, paths: &[PathBuf]) -> bool {
    let c = jam_session::collect::collect(paths, jam_playlist::text::DEFAULT_FALLBACK);
    for (p, e) in &c.errors {
        eprintln!("✗ {}: {e}", p.display());
    }
    let n = skinwin::append_entries(s, c.entries);
    if n == 0 {
        return false;
    }
    play_last_added(s, n);
    true
}

/// Den ersten der `n` zuletzt an die angezeigte Playlist angehängten Einträge abspielen.
pub fn play_last_added(s: &mut Session, n: usize) {
    let item = skinwin::shown_playlist(s).and_then(|p| {
        let entries = s.playlists.get(p)?.entries();
        let e = entries.get(entries.len().checked_sub(n)?)?.id;
        Some(jam_playlist::ItemRef {
            playlist: p,
            entry: e,
        })
    });
    if let Some(item) = item {
        s.play_item(item);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jam_audio::Player;
    use jam_core::AudioSpec;

    /// Y6 (Antworten 278/311): Bei Radio bekommt jeder ICY-Titel eine neue `mpris:trackid`;
    /// ohne Titelwechsel bleibt sie gleich. Eigener ICY-Server auf 127.0.0.1 (stille
    /// WAV-Daten, Titel wechselt nach 5 s).
    #[test]
    fn radio_track_id_per_icy_title() {
        use std::io::{Read, Write};
        // WAV 8 kHz mono, 20 s Stille, Kopf mit „unbegrenzter“ Länge
        let mut audio = b"RIFF\xff\xff\xff\xffWAVEfmt ".to_vec();
        audio.extend_from_slice(&16u32.to_le_bytes());
        audio.extend_from_slice(&[1, 0, 1, 0]);
        audio.extend_from_slice(&8000u32.to_le_bytes());
        audio.extend_from_slice(&16000u32.to_le_bytes());
        audio.extend_from_slice(&[2, 0, 16, 0]);
        audio.extend_from_slice(b"data\xff\xff\xff\xff");
        audio.resize(audio.len() + 16000 * 20, 0);
        const METAINT: usize = 8000;
        let mut body = Vec::new();
        for (k, c) in audio.chunks(METAINT).enumerate() {
            body.extend_from_slice(c);
            if c.len() == METAINT {
                let t = if k < 10 { "Band - Eins" } else { "Band - Zwei" };
                let text = format!("StreamTitle='{t}';");
                let n = text.len().div_ceil(16);
                body.push(n as u8);
                let mut b = text.into_bytes();
                b.resize(n * 16, 0);
                body.extend(b);
            }
        }
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/live", l.local_addr().unwrap());
        std::thread::spawn(move || {
            for s in l.incoming() {
                let Ok(mut s) = s else { continue };
                let mut head = Vec::new();
                let mut b = [0u8; 1];
                while !head.ends_with(b"\r\n\r\n") {
                    if s.read(&mut b).unwrap_or(0) == 0 {
                        break;
                    }
                    head.push(b[0]);
                }
                let _ = write!(
                    s,
                    "ICY 200 OK\r\nicy-name: Testsender\r\nicy-metaint: {METAINT}\r\n\
                     content-type: audio/wav\r\n\r\n"
                );
                // in Echtzeit (16 000 Byte/s)
                for c in body.chunks(4000) {
                    if s.write_all(c).is_err() {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(250));
                }
            }
        });
        let (p, mut pipe) = Player::offline(AudioSpec::new(8000, 1));
        p.set_volume(0.0);
        crate::radio::attach(&p, 1, 0);
        std::thread::spawn(move || {
            let mut buf = vec![0f32; 80];
            for _ in 0..3000 {
                pipe.pull(&mut buf);
                std::thread::sleep(Duration::from_millis(10));
            }
        });
        let mut s = Session::new(p, 1);
        let list = s.playlists.create("Radio");
        let ids = s
            .playlists
            .get_mut(list)
            .unwrap()
            .add([jam_playlist::Entry::url(&url)])
            .unwrap();
        assert!(s.play_item(jam_playlist::ItemRef {
            playlist: list,
            entry: ids[0],
        }));
        let mut seen: Vec<(String, String)> = Vec::new();
        let t = std::time::Instant::now();
        while seen.len() < 2 {
            assert!(t.elapsed() < Duration::from_secs(25), "{seen:?}");
            s.poll();
            if let Some(tr) = snapshot(&s).track {
                let title = tr.title.clone().unwrap_or_default();
                let id = tr.track_id();
                match seen.iter().find(|(t, _)| *t == title) {
                    // gleicher Titel: gleiche Kennung
                    Some((_, i)) => assert_eq!(*i, id, "{title}"),
                    None if title == "Eins" || title == "Zwei" => seen.push((title, id)),
                    None => {}
                }
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(seen[0].0, "Eins");
        assert_eq!(seen[1].0, "Zwei");
        assert_ne!(seen[0].1, seen[1].1);
        s.stop();
    }

    #[test]
    fn cover_lookup_order() {
        let d = std::env::temp_dir().join(format!("jam-cover-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let t = d.join("a.wav");
        assert_eq!(cover_of(&t), None);
        std::fs::write(d.join("Front.PNG"), b"x").unwrap();
        std::fs::write(d.join("notes.jpg"), b"x").unwrap();
        assert_eq!(cover_of(&t), Some(d.join("Front.PNG")));
        std::fs::write(d.join("folder.jpg"), b"x").unwrap();
        assert_eq!(cover_of(&t), Some(d.join("folder.jpg")));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn snapshot_and_commands_without_tracks() {
        let (player, _pipe) = Player::offline(AudioSpec::new(44_100, 2));
        let mut s = Session::new(player, 1);
        let snap = snapshot(&s);
        assert_eq!(snap.status, Status::Stopped);
        assert!(!snap.can_play && snap.track.is_none());
        apply(&mut s, &Command::SetVolume(1.7));
        assert_eq!(s.player().volume(), 1.0);
        apply(&mut s, &Command::SetVolume(0.25));
        assert_eq!(snapshot(&s).volume, 0.25);
        // ohne Titel: nichts passiert
        apply(&mut s, &Command::Seek(5_000_000));
        apply(&mut s, &Command::Next);
        apply(&mut s, &Command::PlayPause);
        assert_eq!(snapshot(&s).status, Status::Stopped);
    }
}
