//! Desktop-Einbindung der Oberflächen (U1): MPRIS-Zustand aus der Sitzung, Aufträge der
//! Gegenstelle an die Sitzung, Übergabe an eine laufende Instanz. Eigene Festlegungen
//! (Rückfragen 149–153); das Protokoll liegt in `jam-desktop`.

use std::path::{Path, PathBuf};
use std::time::Duration;

use jam_core::PlayerState;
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
}

/// Verbindung zum Desktop (MPRIS).
pub struct Desktop {
    mpris: Mpris,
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
                Some(Desktop { mpris })
            }
            Err(e) => {
                if skinwin::debug_enabled() {
                    eprintln!("MPRIS nicht verfügbar ({e}); weiter ohne Desktop-Einbindung.");
                }
                None
            }
        }
    }

    /// Wartende Aufträge auf `session` anwenden und den Zustand melden.
    pub fn pump(&mut self, session: Option<&mut Session>) -> Outcome {
        let mut out = Outcome::default();
        let cmds = self.mpris.take_commands();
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
        if let Some(s) = session {
            if out.changed {
                s.poll();
            }
            self.mpris.update(snapshot(s));
        } else {
            self.mpris.update(Snapshot::default());
        }
        out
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
            let current = track_of(info).track_id();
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
    }
}

/// Coverbild im Ordner des Titels (Rückfrage 153): `cover`, `folder`, `front`, `album`
/// (`.jpg`, `.jpeg`, `.png`, Groß-/Kleinschreibung egal), erster Treffer in dieser
/// Reihenfolge.
pub fn cover_of(track: &Path) -> Option<PathBuf> {
    const NAMES: [&str; 4] = ["cover", "folder", "front", "album"];
    const EXTS: [&str; 3] = ["jpg", "jpeg", "png"];
    let dir = track.parent()?;
    let mut found: Vec<(usize, PathBuf)> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            let stem = p.file_stem()?.to_str()?.to_ascii_lowercase();
            let ext = p.extension()?.to_str()?.to_ascii_lowercase();
            let rank = NAMES.iter().position(|n| *n == stem)?;
            EXTS.contains(&ext.as_str()).then_some((rank, p))
        })
        .collect();
    found.sort();
    found.into_iter().next().map(|(_, p)| p)
}

/// Einzelinstanz (Rückfrage 150): Läuft schon eine Instanz, bekommt sie die Dateien (bzw. ohne
/// Dateien: Fenster nach vorn); dann `true` = dieser Aufruf endet.
pub fn handed_over(files: &[PathBuf]) -> bool {
    match jam_desktop::hand_over(files) {
        HandOver::Delivered => {
            if files.is_empty() {
                println!("JamPlayer läuft schon; Fenster nach vorn geholt.");
            } else {
                println!(
                    "JamPlayer läuft schon; {} Angabe(n) übergeben.",
                    files.len()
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
