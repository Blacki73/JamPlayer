//! Laden und Start der Skin-Oberfläche (Testversion T5, eigene Festlegungen): Skinwahl,
//! Sitzung aus Eingaben oder aus der gespeicherten Sitzung, Speichern beim Beenden.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use jam_audio::Player;
use jam_playlist::Entry;
use jam_session::state::SessionState;
use jam_session::Session;

/// Endungen von Skin-Dateien.
pub const SKIN_EXTENSIONS: &[&str] = &["acs5", "acs4", "acs3"];

/// Skin-Ordner: `$XDG_DATA_HOME/jamplayer/skins` (nur absolut), sonst
/// `$HOME/.local/share/jamplayer/skins`.
pub fn skins_dir() -> Option<PathBuf> {
    skins_dir_from(std::env::var_os("XDG_DATA_HOME"), std::env::var_os("HOME"))
}

/// [`skins_dir`] mit vorgegebenen Umgebungswerten.
pub fn skins_dir_from(xdg_data_home: Option<OsString>, home: Option<OsString>) -> Option<PathBuf> {
    let base = xdg_data_home
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| home.map(|h| PathBuf::from(h).join(".local").join("share")))?;
    Some(base.join("jamplayer").join("skins"))
}

fn is_skin(p: &Path) -> bool {
    p.is_file()
        && p.extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| SKIN_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

/// Erste Skin-Datei im Ordner (nicht rekursiv, nach Namen sortiert).
pub fn first_skin(dir: &Path) -> Option<PathBuf> {
    skins_in(dir).into_iter().next()
}

/// Skin-Dateien im Ordner (nicht rekursiv, natürlich nach Namen sortiert).
pub fn skins_in(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|r| {
            r.filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| is_skin(p))
                .collect()
        })
        .unwrap_or_default();
    v.sort_by(|a, b| {
        jam_playlist::playlist::natural_cmp(&a.to_string_lossy(), &b.to_string_lossy())
    });
    v
}

/// `--skin` auflösen (Rückfrage 144): ein vorhandener Pfad gilt direkt. Sonst, wenn das
/// Argument keinen Pfadtrenner enthält, im Skin-Ordner suchen, ohne Groß-/Kleinschreibung:
/// erst der genaue Dateiname, dann der Name ohne Endung (`Fantasy` → `Fantasy.acs5`, dann
/// `.acs4`, `.acs3`). Nichts gefunden: Meldung mit dem Ordner und den vorhandenen Skins.
pub fn resolve_skin_arg(arg: &Path, dir: Option<&Path>) -> Result<PathBuf, String> {
    if arg.is_file() {
        return Ok(arg.to_path_buf());
    }
    let text = arg.to_string_lossy();
    let bare = arg.components().count() == 1 && !text.contains('/');
    let list = dir.map(skins_in).unwrap_or_default();
    if bare {
        let want = text.to_lowercase();
        let name = |p: &Path, stem: bool| {
            let n = if stem { p.file_stem() } else { p.file_name() };
            n.map(|n| n.to_string_lossy().to_lowercase())
        };
        if let Some(p) = list
            .iter()
            .find(|p| name(p, false).as_deref() == Some(want.as_str()))
        {
            return Ok(p.clone());
        }
        let ext_rank = |p: &Path| {
            let e = p
                .extension()
                .map(|e| e.to_string_lossy().to_ascii_lowercase());
            SKIN_EXTENSIONS
                .iter()
                .position(|x| Some(*x) == e.as_deref())
                .unwrap_or(SKIN_EXTENSIONS.len())
        };
        if let Some(p) = list
            .iter()
            .filter(|p| name(p, true).as_deref() == Some(want.as_str()))
            .min_by_key(|p| ext_rank(p))
        {
            return Ok(p.clone());
        }
    }
    let place = dir.map_or_else(
        || "~/.local/share/jamplayer/skins".to_owned(),
        |d| d.display().to_string(),
    );
    let names: Vec<String> = list
        .iter()
        .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .collect();
    let have = if names.is_empty() {
        "keine".to_owned()
    } else {
        names.join(", ")
    };
    Err(if bare {
        format!(
            "Skin „{text}“ nicht gefunden (weder als Datei noch im Skin-Ordner {place}).
               Vorhandene Skins: {have}"
        )
    } else {
        format!(
            "Skin „{text}“: Datei nicht gefunden.
  Skin-Ordner {place}: {have}"
        )
    })
}

/// Skinwahl: `--skin` (Pfad oder Name im Skin-Ordner, [`resolve_skin_arg`]) > zuletzt benutzter
/// Skin (falls vorhanden) > erster Skin im Skin-Ordner.
pub fn choose_skin(
    arg: Option<&Path>,
    last: Option<&Path>,
    dir: Option<&Path>,
) -> Result<PathBuf, String> {
    if let Some(a) = arg {
        return resolve_skin_arg(a, dir);
    }
    if let Some(l) = last.filter(|l| l.is_file()) {
        return Ok(l.to_path_buf());
    }
    if let Some(f) = dir.and_then(first_skin) {
        return Ok(f);
    }
    Err(no_skin_message(dir))
}

/// Meldung, wenn kein Skin gefunden wurde.
pub fn no_skin_message(dir: Option<&Path>) -> String {
    let place = dir.map_or_else(
        || "~/.local/share/jamplayer/skins".to_owned(),
        |d| d.display().to_string(),
    );
    format!(
        "kein Skin gefunden.\n  Skin angeben:          jamplayer --skin DATEI.acs5 [DATEIEN…]\n  \
         oder Skins ablegen in: {place} (.acs5/.acs4/.acs3)\n  \
         ohne Skin:             jamplayer --tui [DATEIEN…]"
    )
}

/// Einstellungen für eine neue Sitzung.
#[derive(Debug, Clone, Copy, Default)]
pub struct Overrides {
    /// Lautstärke aus `--volume`.
    pub volume: Option<f32>,
}

/// Sitzung beim Start:
/// - mit Eingaben: neue Playlist `Default` aus `entries` (ersetzt die gespeicherte
///   [Festlegung, Rückfrage 135]), Lautstärke und Klang aus der gespeicherten Sitzung, Wiedergabe
///   ab dem ersten Titel;
/// - ohne Eingaben: gespeicherte Sitzung, gestoppt an der gespeicherten Position;
/// - sonst `None` (kein Audiogerät nötig).
///
/// `player` wird nur aufgerufen, wenn eine Sitzung entsteht.
pub fn start_session(
    entries: Vec<Entry>,
    state: Option<&SessionState>,
    overrides: Overrides,
    player: impl FnOnce() -> Result<Player, String>,
    seed: u64,
) -> Result<Option<Session>, String> {
    let saved = state.filter(|s| !s.is_empty());
    if entries.is_empty() && saved.is_none() {
        return Ok(None);
    }
    let mut session = Session::new(player()?, seed);
    if entries.is_empty() {
        if let Some(st) = saved {
            session.restore(st);
        }
    } else {
        if let Some(st) = state {
            let p = session.player();
            p.set_volume(st.volume);
            p.set_dsp(st.dsp);
            p.set_playback(st.playback);
        }
        let id = session.playlists.create("Default");
        let _ = session.playlists.set_active(id);
        session
            .playlists
            .get_mut(id)
            .map_err(|e| e.to_string())?
            .add(entries)
            .map_err(|e| e.to_string())?;
        if !session.play() {
            return Err("nichts abspielbar".into());
        }
    }
    if let Some(v) = overrides.volume {
        session.player().set_volume(v);
    }
    Ok(Some(session))
}

/// Zustand zum Speichern: die Sitzung (oder, ohne Sitzung, der bisherige Zustand) mit dem Skin.
pub fn state_to_save(
    session: Option<&Session>,
    previous: Option<SessionState>,
    skin: &Path,
) -> SessionState {
    let mut st = match session {
        Some(s) => s.snapshot(),
        None => previous.unwrap_or_default(),
    };
    st.skin = Some(std::path::absolute(skin).unwrap_or_else(|_| skin.to_path_buf()));
    st
}

#[cfg(test)]
mod tests {
    use super::*;
    use jam_core::{AudioSpec, PlayerState};
    use std::time::{Duration, Instant};

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("jam-t5-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn skins_dir_follows_xdg() {
        assert_eq!(
            skins_dir_from(Some("/x/data".into()), Some("/home/u".into())),
            Some(PathBuf::from("/x/data/jamplayer/skins"))
        );
        // relativ: ignoriert
        assert_eq!(
            skins_dir_from(Some("rel".into()), Some("/home/u".into())),
            Some(PathBuf::from("/home/u/.local/share/jamplayer/skins"))
        );
        assert_eq!(skins_dir_from(None, None), None);
    }

    /// Rückfrage 144: `--skin NAME` sucht im Skin-Ordner (Dateiname, dann ohne Endung, ohne
    /// Groß-/Kleinschreibung, .acs5 vor .acs4 vor .acs3); vorhandene Pfade gelten direkt;
    /// sonst Meldung mit Ordner und Liste.
    #[test]
    fn skin_arg_searches_skin_dir() {
        let d = tmp("skinarg");
        std::fs::write(d.join("Fantasy.acs4"), b"x").unwrap();
        std::fs::write(d.join("Fantasy.acs5"), b"x").unwrap();
        std::fs::write(d.join("Other.ACS3"), b"x").unwrap();
        std::fs::write(d.join("notes.txt"), b"x").unwrap();
        let r = |a: &str| resolve_skin_arg(Path::new(a), Some(&d));
        assert_eq!(r("Fantasy.acs4").unwrap(), d.join("Fantasy.acs4"));
        assert_eq!(r("fantasy.ACS4").unwrap(), d.join("Fantasy.acs4"));
        assert_eq!(r("Fantasy").unwrap(), d.join("Fantasy.acs5"));
        assert_eq!(r("FANTASY").unwrap(), d.join("Fantasy.acs5"));
        assert_eq!(r("other").unwrap(), d.join("Other.ACS3"));
        // vorhandener Pfad direkt
        let own = d.join("notes.txt");
        assert_eq!(
            resolve_skin_arg(&own, Some(&d)).unwrap(),
            own,
            "vorhandene Datei gilt"
        );
        // nicht gefunden: Ordner und Liste
        let e = r("Fehlt").unwrap_err();
        assert!(e.contains(&d.display().to_string()), "{e}");
        assert!(e.contains("Fantasy.acs4, Fantasy.acs5, Other.ACS3"), "{e}");
        // mit Pfadtrenner: keine Suche im Ordner
        let e = r("sub/Fantasy").unwrap_err();
        assert!(e.contains("Datei nicht gefunden"), "{e}");
        assert!(r("notes").is_err(), "nur Skin-Dateien");
        // über choose_skin
        assert_eq!(
            choose_skin(Some(Path::new("fantasy")), None, Some(&d)).unwrap(),
            d.join("Fantasy.acs5")
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn skin_choice_order() {
        let d = tmp("skins");
        std::fs::write(d.join("b.acs5"), b"x").unwrap();
        std::fs::write(d.join("a.ACS3"), b"x").unwrap();
        std::fs::write(d.join("0.txt"), b"x").unwrap();
        std::fs::create_dir_all(d.join("0dir.acs5")).unwrap();
        let last = d.join("b.acs5");
        assert_eq!(first_skin(&d), Some(d.join("a.ACS3")));
        // --skin vor allem (vorhandene Datei; fehlende: Meldung, BUG-011)
        let arg = d.join("a.ACS3");
        assert_eq!(choose_skin(Some(&arg), Some(&last), Some(&d)).unwrap(), arg);
        let missing = PathBuf::from("/arg.acs5");
        assert!(choose_skin(Some(&missing), Some(&last), Some(&d)).is_err());
        // zuletzt benutzter Skin vor dem Ordner
        assert_eq!(choose_skin(None, Some(&last), Some(&d)).unwrap(), last);
        // fehlender letzter Skin → Ordner
        let gone = d.join("weg.acs5");
        assert_eq!(
            choose_skin(None, Some(&gone), Some(&d)).unwrap(),
            d.join("a.ACS3")
        );
        // nichts → Meldung mit Hinweis auf --tui und den Ordner
        let empty = tmp("noskins");
        let e = choose_skin(None, None, Some(&empty)).unwrap_err();
        assert!(e.contains("--tui"), "{e}");
        assert!(e.contains(&empty.display().to_string()), "{e}");
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&empty);
    }

    /// Start mit Dateien, Beenden (Speichern), Neustart ohne Dateien: Playlist, aktueller
    /// Titel, Position, Lautstärke und Skin kommen wieder; gestoppt an der Position. Ein Start
    /// mit Dateien ersetzt die Playlist.
    #[test]
    fn restart_restores_session() {
        let d = tmp("restart");
        let music = d.join("musik");
        std::fs::create_dir_all(music.join("b")).unwrap();
        crate::skinwin::tests_support::wav(&music.join("b/02.wav"), 8000, 30, "Zwei");
        crate::skinwin::tests_support::wav(&music.join("01.wav"), 8000, 30, "Eins");
        crate::skinwin::tests_support::wav(&music.join("b/10.wav"), 8000, 30, "Zehn");
        let session_file = d.join("session.json");
        let skin = d.join("skin.acs5");

        // 1. Start mit einem Ordner
        let c = jam_session::collect::collect(&[&music], jam_playlist::text::DEFAULT_FALLBACK);
        let spec = AudioSpec::new(8000, 1);
        let pipes = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let pp = pipes.clone();
        let mut open = move || {
            let (p, pipe) = Player::offline(spec);
            pp.borrow_mut().push(pipe);
            Ok(p)
        };
        let ov = Overrides { volume: Some(0.5) };
        let mut s = start_session(c.entries, None, ov, &mut open, 1)
            .unwrap()
            .unwrap();
        let names: Vec<String> = s
            .playlists
            .get(s.playlists.active().unwrap())
            .unwrap()
            .entries()
            .iter()
            .map(|e| e.display_name())
            .collect();
        assert_eq!(names.len(), 3);
        assert!(names[0].contains("01"), "{names:?}");
        assert!(names[1].contains("02"), "{names:?}");
        assert!(names[2].contains("10"), "{names:?}");
        // bis Titel 1 etwas gespielt hat, dann zu Titel 2 und 0,5 s hinein
        let mut buf = vec![0f32; 400];
        s.next_track();
        let start = Instant::now();
        while s.position() < Duration::from_millis(500) || s.now_playing().is_none() {
            assert!(start.elapsed().as_secs() < 30);
            for p in pipes.borrow_mut().iter_mut() {
                p.pull(&mut buf);
            }
            s.poll();
            std::thread::sleep(Duration::from_millis(2));
        }
        let pos = s.position();

        // 2. Beenden: speichern
        state_to_save(Some(&s), None, &skin)
            .save(&session_file)
            .unwrap();
        drop(s);

        // 3. Neustart ohne Dateien
        let st = SessionState::load(&session_file).unwrap().unwrap();
        assert_eq!(st.skin.as_deref(), Some(skin.as_path()));
        assert_eq!(
            choose_skin(None, st.skin.as_deref(), None).unwrap_err(),
            no_skin_message(None),
            "Skin-Datei fehlt noch"
        );
        std::fs::write(&skin, b"x").unwrap();
        assert_eq!(choose_skin(None, st.skin.as_deref(), None).unwrap(), skin);
        let mut s2 = start_session(Vec::new(), Some(&st), Overrides::default(), &mut open, 2)
            .unwrap()
            .unwrap();
        assert_eq!(s2.state(), PlayerState::Stopped);
        assert!((s2.player().volume() - 0.5).abs() < 1e-6);
        let list = s2.playlists.get(s2.playlists.active().unwrap()).unwrap();
        assert_eq!(list.len(), 3);
        let cur = s2.nav.current().unwrap();
        assert_eq!(list.index_of(cur.entry), Some(1));
        let rp = s2.resume_position();
        assert!(rp > Duration::ZERO && rp.abs_diff(pos) < Duration::from_millis(200));
        // Anzeige: Playlist mit aktuellem Titel 2, gestoppt
        let pb = crate::skinwin::playback_state(&s2, &mut Default::default());
        assert_eq!(pb.playlist_current, Some(1));
        assert_eq!(pb.playlist.len(), 3);
        // erneut speichern ohne zu spielen: Position bleibt
        let again = state_to_save(Some(&s2), None, &skin);
        assert_eq!(again.position(), st.position());
        // Abspielen setzt an der Position fort
        assert!(s2.resume());
        assert_eq!(s2.resume_position(), Duration::ZERO);

        // 4. Start mit Dateien ersetzt die Playlist, Lautstärke bleibt
        let one = jam_session::collect::collect(
            &[music.join("01.wav")],
            jam_playlist::text::DEFAULT_FALLBACK,
        );
        let s3 = start_session(one.entries, Some(&st), Overrides::default(), &mut open, 3)
            .unwrap()
            .unwrap();
        assert_eq!(s3.playlists.all().len(), 1);
        assert_eq!(
            s3.playlists
                .get(s3.playlists.active().unwrap())
                .unwrap()
                .len(),
            1
        );
        assert!((s3.player().volume() - 0.5).abs() < 1e-6);

        // ohne Dateien und ohne Sitzung: keine Sitzung, kein Gerät
        let none = start_session(
            Vec::new(),
            None,
            Overrides::default(),
            || Err("kein Gerät".to_owned()),
            4,
        );
        assert!(none.unwrap().is_none());
        // nur Skin gespeichert: ebenso
        let only_skin = state_to_save(None, None, &skin);
        assert!(only_skin.is_empty());
        let none = start_session(
            Vec::new(),
            Some(&only_skin),
            Overrides::default(),
            || Err("kein Gerät".to_owned()),
            5,
        );
        assert!(none.unwrap().is_none());
        let _ = std::fs::remove_dir_all(&d);
    }
}
