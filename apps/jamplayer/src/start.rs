//! Laden und Start der Skin-Oberfläche (Testversion T5, eigene Festlegungen): Skinwahl,
//! Sitzung aus Eingaben oder aus der gespeicherten Sitzung, Speichern beim Beenden.

use std::path::{Path, PathBuf};

use jam_audio::Player;
use jam_playlist::Entry;
use jam_session::state::SessionState;
use jam_session::Session;

/// Endungen von Skin-Dateien (J1: `.jamps` zuerst).
pub const SKIN_EXTENSIONS: &[&str] = &["jamps", "acs5", "acs4", "acs3"];

/// J3: Dateiname des Standard-Skins (`theme-jamdark.md` §6).
pub const DEFAULT_SKIN_FILE: &str = "JAMDark.jamps";

/// J3: Ordner der mitgelieferten Skins (nach den eigenen Skin-Ordnern gelistet).
pub fn bundled_skin_dirs() -> Vec<PathBuf> {
    jam_store::paths::bundled_skin_dirs()
}

/// J3: Liegt `p` in einem Ordner der mitgelieferten Skins?
pub fn is_bundled(p: &Path) -> bool {
    is_bundled_in(p, &bundled_skin_dirs())
}

/// Wie [`is_bundled`] mit gegebenen Ordnern.
pub fn is_bundled_in(p: &Path, bundled: &[PathBuf]) -> bool {
    p.parent().is_some_and(|d| bundled.iter().any(|b| b == d))
}

/// J3: Skin-Liste für Menü und Einstellungen: mitgelieferte zuerst (`theme-jamdark.md` §6),
/// sonst wie [`skins_in_all`].
pub fn bundled_first(list: Vec<PathBuf>, bundled: &[PathBuf]) -> Vec<PathBuf> {
    let (mut a, b): (Vec<PathBuf>, Vec<PathBuf>) =
        list.into_iter().partition(|p| is_bundled_in(p, bundled));
    a.extend(b);
    a
}

/// Anzeigename eines Skins: Dateiname ohne Endung, mitgelieferte mit Merkmal.
pub fn skin_display_name(p: &Path) -> String {
    let name = p
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    if is_bundled(p) {
        crate::i18n::trf("skin.bundled", &[("name", &name)])
    } else {
        name
    }
}

/// Skin-Ordner für Installationen (H5d): `$XDG_CONFIG_HOME/jamplayer/skins` (nur absolut),
/// sonst `$HOME/.config/jamplayer/skins`.
pub fn skins_dir() -> Option<PathBuf> {
    jam_store::paths::install_skin_dir()
}

/// Alle Skin-Ordner in der Reihenfolge des Vorrangs (H5d): `~/.config/jamplayer/skins`,
/// dann der bisherige `~/.local/share/jamplayer/skins` (bzw. `$XDG_…`); J3: danach die Ordner
/// der mitgelieferten Skins.
pub fn skin_dirs() -> Vec<PathBuf> {
    let mut v = jam_store::paths::skin_dirs();
    v.extend(bundled_skin_dirs());
    v
}

/// Skin-Dateien aller Ordner `dirs` (H5d): bei gleichem Dateinamen gilt der erste Ordner;
/// natürlich nach Dateinamen sortiert.
pub fn skins_in_all(dirs: &[PathBuf]) -> Vec<PathBuf> {
    let mut seen = std::collections::HashSet::new();
    let mut v: Vec<PathBuf> = Vec::new();
    for d in dirs {
        for p in skins_in(d) {
            if let Some(n) = p.file_name() {
                if seen.insert(n.to_ascii_lowercase()) {
                    v.push(p);
                }
            }
        }
    }
    let key = |p: &Path| {
        p.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    v.sort_by(|a, b| jam_playlist::playlist::natural_cmp(&key(a), &key(b)));
    v
}

/// Ordner für Meldungen (`~/.config/jamplayer/skins, ~/.local/share/jamplayer/skins`).
fn places(dirs: &[PathBuf]) -> String {
    if dirs.is_empty() {
        return "~/.config/jamplayer/skins".to_owned();
    }
    dirs.iter()
        .map(|d| d.display().to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

fn is_skin(p: &Path) -> bool {
    p.is_file()
        && p.extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| SKIN_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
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
/// Argument keinen Pfadtrenner enthält, in den Skin-Ordnern suchen (H5d: erster Ordner
/// gewinnt), ohne Groß-/Kleinschreibung: erst der genaue Dateiname, dann der Name ohne
/// Endung (`Fantasy` → `Fantasy.acs5`, dann `.acs4`, `.acs3`). Nichts gefunden: Meldung mit
/// den Ordnern und den vorhandenen Skins.
pub fn resolve_skin_arg(arg: &Path, dirs: &[PathBuf]) -> Result<PathBuf, String> {
    if arg.is_file() {
        return Ok(arg.to_path_buf());
    }
    let text = arg.to_string_lossy();
    let bare = arg.components().count() == 1 && !text.contains('/');
    let list = skins_in_all(dirs);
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
    let place = places(dirs);
    let names: Vec<String> = list
        .iter()
        .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .collect();
    let have = if names.is_empty() {
        crate::i18n::tr("start.skins.none").to_owned()
    } else {
        names.join(", ")
    };
    let args = [
        ("skin", &*text),
        ("dir", place.as_str()),
        ("have", have.as_str()),
    ];
    Err(if bare {
        crate::i18n::trf("start.skin_not_found", &args)
    } else {
        crate::i18n::trf("start.skin_file_missing", &args)
    })
}

/// BUG-135: Skin für `ApplySkin(Name)` aus `list` (alle Skin-Ordner, Vorrang wie dort): `''` =
/// Standard-Skin [`DEFAULT_SKIN_FILE`]; sonst ohne Rücksicht auf Groß-/Kleinschreibung der
/// genaue Dateiname, dann der Name ohne Endung (Endungen nach [`SKIN_EXTENSIONS`]), zuletzt
/// ohne Leerzeichen, `_` und `-` („Bliss 4K“ = `Bliss_4K.acs5`) [Vorschlag, UNBESTÄTIGT].
pub fn find_skin_by_name(list: &[PathBuf], name: &str) -> Option<PathBuf> {
    let want = name.trim();
    if want.is_empty() {
        return list
            .iter()
            .find(|p| {
                p.file_name()
                    .is_some_and(|n| n.eq_ignore_ascii_case(DEFAULT_SKIN_FILE))
            })
            .cloned();
    }
    let want = want.to_lowercase();
    let file = |p: &Path| p.file_name().map(|n| n.to_string_lossy().to_lowercase());
    let stem = |p: &Path| p.file_stem().map(|n| n.to_string_lossy().to_lowercase());
    if let Some(p) = list
        .iter()
        .find(|p| file(p).as_deref() == Some(want.as_str()))
    {
        return Some(p.clone());
    }
    // Endung im Namen weglassen, wenn es eine Skin-Endung ist
    let want_stem = SKIN_EXTENSIONS
        .iter()
        .find_map(|e| want.strip_suffix(&format!(".{e}")))
        .unwrap_or(&want)
        .to_owned();
    let ext_rank = |p: &Path| {
        let e = p
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase());
        SKIN_EXTENSIONS
            .iter()
            .position(|x| Some(*x) == e.as_deref())
            .unwrap_or(SKIN_EXTENSIONS.len())
    };
    let pick = |eq: &dyn Fn(&str) -> bool| {
        list.iter()
            .filter(|p| stem(p).is_some_and(|s| eq(&s)))
            .min_by_key(|p| ext_rank(p))
            .cloned()
    };
    let squash = |s: &str| -> String {
        s.chars()
            .filter(|c| !c.is_whitespace() && *c != '_' && *c != '-')
            .collect()
    };
    pick(&|s: &str| s == want_stem).or_else(|| {
        let w = squash(&want_stem);
        pick(&|s: &str| squash(s) == w)
    })
}

/// Skinwahl: `--skin` (Pfad oder Name in den Skin-Ordnern, [`resolve_skin_arg`]) > zuletzt
/// benutzter Skin (falls vorhanden) > J3: Standard-Skin [`DEFAULT_SKIN_FILE`] > erster Skin der
/// Skin-Ordner.
pub fn choose_skin(
    arg: Option<&Path>,
    last: Option<&Path>,
    dirs: &[PathBuf],
) -> Result<PathBuf, String> {
    if let Some(a) = arg {
        return resolve_skin_arg(a, dirs);
    }
    if let Some(l) = last.filter(|l| l.is_file()) {
        return Ok(l.to_path_buf());
    }
    let all = skins_in_all(dirs);
    if let Some(d) = all.iter().find(|p| {
        p.file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case(DEFAULT_SKIN_FILE))
    }) {
        return Ok(d.clone());
    }
    if let Some(f) = all.into_iter().next() {
        return Ok(f);
    }
    Err(no_skin_message(dirs))
}

/// Meldung, wenn kein Skin gefunden wurde.
pub fn no_skin_message(dirs: &[PathBuf]) -> String {
    crate::i18n::trf("start.no_skin", &[("dir", &places(dirs))])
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
        let list = session.playlists.get_mut(id).map_err(|e| e.to_string())?;
        list.add(entries).map_err(|e| e.to_string())?;
        // H4: Dateien vom Start sind kein Schritt
        list.clear_history();
        if !session.play() {
            return Err(crate::i18n::tr("msg.nothing_playable").into());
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

    /// H5d: Skins aus beiden Ordnern; bei gleichem Namen gewinnt der erste
    /// (`~/.config/jamplayer/skins`), auch bei der Suche nach dem Namen.
    #[test]
    fn skin_dirs_merge_first_wins() {
        let d = tmp("dirs");
        let (neu, alt) = (d.join("config"), d.join("share"));
        std::fs::create_dir_all(&neu).unwrap();
        std::fs::create_dir_all(&alt).unwrap();
        std::fs::write(neu.join("Gleich.acs5"), b"n").unwrap();
        std::fs::write(alt.join("gleich.ACS5"), b"a").unwrap();
        std::fs::write(alt.join("Alt.acs4"), b"a").unwrap();
        std::fs::write(neu.join("Zett.acs5"), b"n").unwrap();
        let dirs = [neu.clone(), alt.clone()];
        assert_eq!(
            skins_in_all(&dirs),
            vec![
                alt.join("Alt.acs4"),
                neu.join("Gleich.acs5"),
                neu.join("Zett.acs5")
            ]
        );
        assert_eq!(
            resolve_skin_arg(Path::new("gleich"), &dirs).unwrap(),
            neu.join("Gleich.acs5")
        );
        assert_eq!(
            resolve_skin_arg(Path::new("alt"), &dirs).unwrap(),
            alt.join("Alt.acs4")
        );
        let e = resolve_skin_arg(Path::new("fehlt"), &dirs).unwrap_err();
        assert!(e.contains(&alt.display().to_string()), "{e}");
        let _ = std::fs::remove_dir_all(&d);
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
        let r = |a: &str| resolve_skin_arg(Path::new(a), std::slice::from_ref(&d));
        assert_eq!(r("Fantasy.acs4").unwrap(), d.join("Fantasy.acs4"));
        assert_eq!(r("fantasy.ACS4").unwrap(), d.join("Fantasy.acs4"));
        assert_eq!(r("Fantasy").unwrap(), d.join("Fantasy.acs5"));
        assert_eq!(r("FANTASY").unwrap(), d.join("Fantasy.acs5"));
        assert_eq!(r("other").unwrap(), d.join("Other.ACS3"));
        // vorhandener Pfad direkt
        let own = d.join("notes.txt");
        assert_eq!(
            resolve_skin_arg(&own, std::slice::from_ref(&d)).unwrap(),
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
            choose_skin(Some(Path::new("fantasy")), None, std::slice::from_ref(&d)).unwrap(),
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
        assert_eq!(
            skins_in_all(std::slice::from_ref(&d)).first(),
            Some(&d.join("a.ACS3"))
        );
        // --skin vor allem (vorhandene Datei; fehlende: Meldung, BUG-011)
        let arg = d.join("a.ACS3");
        assert_eq!(
            choose_skin(Some(&arg), Some(&last), std::slice::from_ref(&d)).unwrap(),
            arg
        );
        let missing = PathBuf::from("/arg.acs5");
        assert!(choose_skin(Some(&missing), Some(&last), std::slice::from_ref(&d)).is_err());
        // zuletzt benutzter Skin vor dem Ordner
        assert_eq!(
            choose_skin(None, Some(&last), std::slice::from_ref(&d)).unwrap(),
            last
        );
        // fehlender letzter Skin → Ordner
        let gone = d.join("weg.acs5");
        assert_eq!(
            choose_skin(None, Some(&gone), std::slice::from_ref(&d)).unwrap(),
            d.join("a.ACS3")
        );
        // nichts → Meldung mit Hinweis auf --tui und den Ordner
        let empty = tmp("noskins");
        let e = choose_skin(None, None, std::slice::from_ref(&empty)).unwrap_err();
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
            choose_skin(None, st.skin.as_deref(), &[]).unwrap_err(),
            no_skin_message(&[]),
            "Skin-Datei fehlt noch"
        );
        std::fs::write(&skin, b"x").unwrap();
        assert_eq!(choose_skin(None, st.skin.as_deref(), &[]).unwrap(), skin);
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

    /// J3: ohne gespeicherten Skin gilt `JAMDark.jamps` (auch aus dem Ordner der
    /// mitgelieferten Skins), mitgelieferte stehen in der Liste vorn; Ordner aus APPDIR und
    /// XDG_DATA_DIRS.
    #[test]
    fn default_skin_and_bundled_dirs() {
        let d = std::env::temp_dir().join(format!("jam-start-j3-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (user, bundled) = (d.join("user"), d.join("share/jamplayer/skins"));
        std::fs::create_dir_all(&user).unwrap();
        std::fs::create_dir_all(&bundled).unwrap();
        std::fs::write(user.join("Alpha.acs5"), b"x").unwrap();
        std::fs::write(bundled.join("JAMDark.jamps"), b"x").unwrap();
        let dirs = vec![user.clone(), bundled.clone()];
        assert_eq!(
            choose_skin(None, None, &dirs).unwrap(),
            bundled.join("JAMDark.jamps")
        );
        // gespeicherter Skin hat Vorrang
        let last = user.join("Alpha.acs5");
        assert_eq!(choose_skin(None, Some(&last), &dirs).unwrap(), last);
        let list = bundled_first(skins_in_all(&dirs), std::slice::from_ref(&bundled));
        assert_eq!(list, vec![bundled.join("JAMDark.jamps"), last.clone()]);
        assert!(is_bundled_in(&list[0], std::slice::from_ref(&bundled)));
        assert!(!is_bundled_in(&list[1], std::slice::from_ref(&bundled)));
        let v = jam_store::paths::bundled_skin_dirs_from(
            Some("/app".into()),
            Some("/a:/b:relativ".into()),
        );
        assert_eq!(
            v,
            vec![
                PathBuf::from("/app/usr/share/jamplayer/skins"),
                PathBuf::from("/a/jamplayer/skins"),
                PathBuf::from("/b/jamplayer/skins"),
            ]
        );
        let v = jam_store::paths::bundled_skin_dirs_from(None, None);
        assert_eq!(v.last(), Some(&PathBuf::from("/usr/share/jamplayer/skins")));
        // `.jamps` zählt als Skin
        std::fs::write(user.join("Beta.jamps"), b"x").unwrap();
        assert!(skins_in(&user).contains(&user.join("Beta.jamps")));
        let _ = std::fs::remove_dir_all(&d);
    }
}
