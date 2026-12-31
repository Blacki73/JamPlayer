//! Smoke-Test der Skin-Oberfläche (Testversion T1) unter X11, gedacht für Xvfb:
//! `make test-gui`. `jamplayer --skin <synthetischer Skin>` öffnet ein Fenster. Geprüft werden
//! die Fenstergröße (Anfangsgröße des Formulars), der Inhalt per Bildschirmfoto (gleich dem
//! Rahmen, den `skin-render` erzeugt) und das Beenden durch Schließen (`WM_DELETE_WINDOW`).
//! T3: synthetische Klicks per XTEST (Knopfbilder, Fenster ziehen, Aktion `acMainExit`).
//! Ohne `DISPLAY` überspringen sich die Tests mit Hinweis.

#[path = "../src/testskin.rs"]
mod testskin;
// Byte-Builder für ACS3/ACS4, von `testskin::acs4_many` gebraucht (H5b)
#[path = "../../../crates/jam-skin-format/tests/common/mod.rs"]
mod skin_bytes;

use std::process::{Child, Command};
use std::time::{Duration, Instant};

use jam_render::Surface;
use jam_skin_engine::{Form, MouseButton};
use jam_skin_format::migrate::migrate_skin;
use jam_skin_format::read_skin;
use x11rb::connection::Connection;
use x11rb::protocol::xproto;
use x11rb::protocol::xproto::{
    AtomEnum, ClientMessageEvent, ConfigureWindowAux, ConnectionExt, EventMask, ImageFormat,
    MapState, Window,
};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;

const TIMEOUT: Duration = Duration::from_secs(20);

/// Erwarteter Rahmen wie `skin-render` (vormultipliziert, `0xAARRGGBB`).
fn expected(file: &[u8]) -> ((u32, u32), Vec<u32>) {
    expected_at(file, None)
}

/// Wie [`expected`], in der Größe `size` (sonst Anfangsgröße).
fn expected_at(file: &[u8], size: Option<(u32, u32)>) -> ((u32, u32), Vec<u32>) {
    let skin = migrate_skin(&read_skin(file).unwrap().skin).unwrap().skin;
    let mut form = Form::load(&skin, "AIMPMainForm").unwrap();
    let size = size.unwrap_or_else(|| form.initial_size());
    form.layout(size);
    let mut s = Surface::new(size.0, size.1).unwrap();
    form.render(&mut s);
    (size, s.to_frame())
}

fn title(conn: &RustConnection, w: Window) -> String {
    let utf8 = conn
        .intern_atom(false, b"UTF8_STRING")
        .ok()
        .and_then(|c| c.reply().ok())
        .map(|r| r.atom);
    let net = conn
        .intern_atom(false, b"_NET_WM_NAME")
        .ok()
        .and_then(|c| c.reply().ok())
        .map(|r| r.atom);
    let mut out = String::new();
    for (prop, ty) in [
        (net, utf8),
        (
            Some(AtomEnum::WM_NAME.into()),
            Some(AtomEnum::STRING.into()),
        ),
    ] {
        let (Some(prop), Some(ty)) = (prop, ty) else {
            continue;
        };
        if let Some(r) = conn
            .get_property(false, w, prop, ty, 0, 1024)
            .ok()
            .and_then(|c| c.reply().ok())
        {
            out.push_str(&String::from_utf8_lossy(&r.value));
        }
    }
    out
}

/// Sichtbares Fenster mit „JamPlayer“ im Titel (rekursiv unter der Wurzel).
fn find_window(conn: &RustConnection, w: Window) -> Option<Window> {
    let tree = conn.query_tree(w).ok()?.reply().ok()?;
    for &c in &tree.children {
        let viewable = conn
            .get_window_attributes(c)
            .ok()
            .and_then(|x| x.reply().ok())
            .is_some_and(|a| a.map_state == MapState::VIEWABLE);
        if viewable && title(conn, c).contains("JAM|Player") {
            return Some(c);
        }
        if let Some(f) = find_window(conn, c) {
            return Some(f);
        }
    }
    None
}

/// Wartet, bis das Bildschirmfoto des Fensters gleich `frame` ist. Bei Tiefe 32 (ARGB-Visual)
/// mit Alpha, sonst nur RGB (durchsichtige Pixel erscheinen dann schwarz).
fn wait_for_frame(
    conn: &RustConnection,
    win: Window,
    size: (u32, u32),
    frame: &[u32],
    start: Instant,
) -> (bool, String) {
    loop {
        let img = conn
            .get_image(
                ImageFormat::Z_PIXMAP,
                win,
                0,
                0,
                size.0 as u16,
                size.1 as u16,
                !0,
            )
            .ok()
            .and_then(|c| c.reply().ok());
        let last = match img {
            Some(img) => {
                let mask = if img.depth == 32 { !0u32 } else { 0x00FF_FFFF };
                let shot: Vec<u32> = img
                    .data
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]) & mask)
                    .collect();
                let want: Vec<u32> = frame.iter().map(|p| p & mask).collect();
                let diff = shot.iter().zip(&want).filter(|(a, b)| a != b).count();
                if shot.len() == want.len() && diff == 0 {
                    return (true, format!("Tiefe {}, pixelgleich", img.depth));
                }
                format!(
                    "Tiefe {}, {diff} von {} Pixeln abweichend",
                    img.depth,
                    want.len()
                )
            }
            None => "kein Bild".to_owned(),
        };
        if start.elapsed() > TIMEOUT {
            return (false, last);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

struct Kill(Child);

impl Drop for Kill {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn window_shows_frame_and_closes() {
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("test-gui: kein DISPLAY, übersprungen");
        return;
    }
    let file = testskin::acs5();
    let (size, frame) = expected(&file);
    assert_eq!(size, testskin::SIZE);
    let path = std::env::temp_dir().join(format!("jamplayer-gui-{}.acs5", std::process::id()));
    std::fs::write(&path, &file).unwrap();
    let child = Command::new(env!("CARGO_BIN_EXE_jamplayer"))
        .arg("--no-session")
        .arg("--skin")
        .arg(&path)
        .spawn()
        .unwrap();
    let mut child = Kill(child);

    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let start = Instant::now();
    let win = loop {
        if let Some(w) = find_window(&conn, root) {
            break w;
        }
        assert!(
            child.0.try_wait().unwrap().is_none(),
            "jamplayer vorzeitig beendet"
        );
        assert!(start.elapsed() < TIMEOUT, "kein Fenster erschienen");
        std::thread::sleep(Duration::from_millis(100));
    };

    // Größe = Anfangsgröße des Formulars
    let geo = conn.get_geometry(win).unwrap().reply().unwrap();
    assert_eq!((u32::from(geo.width), u32::from(geo.height)), size);

    // Inhalt: Bildschirmfoto des Fensters = Rahmen.
    let (ok, last) = wait_for_frame(&conn, win, size, &frame, start);
    assert!(ok, "Fensterinhalt ≠ Rahmen: {last}");
    eprintln!("test-gui: {}×{}, {last}", size.0, size.1);

    // Größenänderung → neues Layout in der neuen Größe (ohne Fensterverwaltung unter Xvfb
    // setzt der Test die Größe direkt).
    let big = (200, 150);
    conn.configure_window(win, &ConfigureWindowAux::new().width(big.0).height(big.1))
        .unwrap();
    conn.flush().unwrap();
    let want = expected_at(&file, Some(big)).1;
    let (ok, last) = wait_for_frame(&conn, win, big, &want, Instant::now());
    assert!(ok, "nach Größenänderung: {last}");
    eprintln!("test-gui: {}×{}, {last}", big.0, big.1);

    // Schließen (WM_DELETE_WINDOW) beendet das Programm.
    let protocols = conn
        .intern_atom(false, b"WM_PROTOCOLS")
        .unwrap()
        .reply()
        .unwrap()
        .atom;
    let delete = conn
        .intern_atom(false, b"WM_DELETE_WINDOW")
        .unwrap()
        .reply()
        .unwrap()
        .atom;
    let ev = ClientMessageEvent::new(32, win, protocols, [delete, 0, 0, 0, 0]);
    conn.send_event(false, win, EventMask::NO_EVENT, ev)
        .unwrap();
    conn.flush().unwrap();
    let status = loop {
        if let Some(s) = child.0.try_wait().unwrap() {
            break s;
        }
        assert!(
            start.elapsed() < TIMEOUT * 2,
            "jamplayer nach dem Schließen nicht beendet"
        );
        std::thread::sleep(Duration::from_millis(50));
    };
    assert!(status.success(), "{status:?}");
    let _ = std::fs::remove_file(&path);
}

/// Erwarteter Rahmen in Anfangsgröße nach Mausereignissen am Formular (Engine direkt).
fn expected_after(file: &[u8], events: &[(&str, i32, i32)]) -> Vec<u32> {
    let skin = migrate_skin(&read_skin(file).unwrap().skin).unwrap().skin;
    let mut form = Form::load(&skin, "AIMPMainForm").unwrap();
    let size = form.initial_size();
    form.layout(size);
    for &(ev, x, y) in events {
        match ev {
            "move" => form.pointer_move(x, y),
            "down" => form.pointer_down(x, y, MouseButton::Left),
            "up" => form.pointer_up(x, y, MouseButton::Left),
            _ => unreachable!(),
        };
    }
    form.layout(size);
    let mut s = Surface::new(size.0, size.1).unwrap();
    form.render(&mut s);
    s.to_frame()
}

/// Lage des Fensters auf dem Bildschirm.
fn origin(conn: &RustConnection, win: Window, root: Window) -> (i16, i16) {
    let t = conn
        .translate_coordinates(win, root, 0, 0)
        .unwrap()
        .reply()
        .unwrap();
    (t.dst_x, t.dst_y)
}

/// Synthetische Maus (XTEST): bewegen (absolut), Taste 1 drücken/loslassen.
fn fake(conn: &RustConnection, root: Window, ev: &str, x: i16, y: i16) {
    let (ty, detail) = match ev {
        "move" => (xproto::MOTION_NOTIFY_EVENT, 0),
        "down" => (xproto::BUTTON_PRESS_EVENT, 1),
        "up" => (xproto::BUTTON_RELEASE_EVENT, 1),
        _ => unreachable!(),
    };
    conn.xtest_fake_input(ty, detail, 0, root, x, y, 0).unwrap();
    conn.flush().unwrap();
    std::thread::sleep(Duration::from_millis(60));
}

/// T3: synthetischer Klick per XTEST. Knopf `Play`: Bild „Maus darüber“, „gedrückt“, nach
/// Loslassen außerhalb wieder normal (Bildschirmfoto = Rahmen der Engine); Ziehen auf freier
/// Fläche verschiebt das Fenster; Klick auf `Exit` (`acMainExit`) beendet das Programm.
#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn click_changes_frame_and_runs_action() {
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("test-gui: kein DISPLAY, übersprungen");
        return;
    }
    let file = testskin::acs5();
    let (size, frame) = expected(&file);
    let path = std::env::temp_dir().join(format!("jamplayer-gui-t3-{}.acs5", std::process::id()));
    std::fs::write(&path, &file).unwrap();
    let child = Command::new(env!("CARGO_BIN_EXE_jamplayer"))
        .arg("--no-session")
        .arg("--skin")
        .arg(&path)
        .spawn()
        .unwrap();
    let mut child = Kill(child);
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let start = Instant::now();
    let win = loop {
        if let Some(w) = find_window(&conn, root) {
            break w;
        }
        assert!(
            child.0.try_wait().unwrap().is_none(),
            "jamplayer vorzeitig beendet"
        );
        assert!(start.elapsed() < TIMEOUT, "kein Fenster erschienen");
        std::thread::sleep(Duration::from_millis(100));
    };
    let (ok, last) = wait_for_frame(&conn, win, size, &frame, start);
    assert!(ok, "Anfangsbild: {last}");
    let (wx, wy) = origin(&conn, win, root);

    // Maus über `Play` (30, 10, 20×20)
    let mut done: Vec<(&str, i32, i32)> = Vec::new();
    for (ev, x, y, what) in [
        ("move", 40, 20, "Maus darüber"),
        ("down", 40, 20, "gedrückt"),
        ("move", 100, 45, "herausgezogen, bleibt gedrückt"),
        ("up", 100, 45, "außerhalb losgelassen"),
    ] {
        fake(&conn, root, ev, wx + x as i16, wy + y as i16);
        done.push((ev, x, y));
        let want = expected_after(&file, &done);
        let (ok, last) = wait_for_frame(&conn, win, size, &want, Instant::now());
        assert!(ok, "{what}: {last}");
        eprintln!("test-gui T3: {what}: {last}");
    }
    assert!(child.0.try_wait().unwrap().is_none());

    // Fenster ziehen: Druck auf freie Fläche (5, 40), Zug um (+30, +20)
    fake(&conn, root, "move", wx + 5, wy + 40);
    fake(&conn, root, "down", wx + 5, wy + 40);
    for k in 1..=5i16 {
        fake(&conn, root, "move", wx + 5 + 6 * k, wy + 40 + 4 * k);
    }
    fake(&conn, root, "up", wx + 35, wy + 60);
    let t = Instant::now();
    while origin(&conn, win, root) != (wx + 30, wy + 20) {
        assert!(
            t.elapsed() < TIMEOUT,
            "Fenster nicht verschoben: {:?}",
            origin(&conn, win, root)
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    let (wx, wy) = (wx + 30, wy + 20);
    eprintln!("test-gui T3: Fenster um (30, 20) verschoben");

    // Klick auf `Exit` (60, 10) beendet das Programm
    fake(&conn, root, "move", wx + 70, wy + 20);
    fake(&conn, root, "down", wx + 70, wy + 20);
    fake(&conn, root, "up", wx + 70, wy + 20);
    let status = loop {
        if let Some(s) = child.0.try_wait().unwrap() {
            break s;
        }
        assert!(
            start.elapsed() < TIMEOUT * 2,
            "jamplayer nach Klick auf Exit nicht beendet"
        );
        std::thread::sleep(Duration::from_millis(50));
    };
    assert!(status.success(), "{status:?}");
    let _ = std::fs::remove_file(&path);
}

/// Kleine stille WAV-Datei (PCM 16 bit, Stereo) für Wiedergabe/Pause im Smoke-Test.
fn silent_wav(path: &std::path::Path, secs: u32) {
    tone_wav(path, secs, 0.0, 0.0);
}

/// Stereo-WAV mit Sinus `freq` Hz der Amplitude `amp` (U4).
fn tone_wav(path: &std::path::Path, secs: u32, freq: f64, amp: f64) {
    let rate = 44_100u32;
    let data_len = rate * 4 * secs;
    let mut v = Vec::new();
    v.extend_from_slice(b"RIFF");
    v.extend_from_slice(&(36 + data_len).to_le_bytes());
    v.extend_from_slice(b"WAVEfmt ");
    v.extend_from_slice(&16u32.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&2u16.to_le_bytes());
    v.extend_from_slice(&rate.to_le_bytes());
    v.extend_from_slice(&(rate * 4).to_le_bytes());
    v.extend_from_slice(&4u16.to_le_bytes());
    v.extend_from_slice(&16u16.to_le_bytes());
    v.extend_from_slice(b"data");
    v.extend_from_slice(&data_len.to_le_bytes());
    for k in 0..rate * secs {
        let t = f64::from(k) / f64::from(rate);
        let s = (amp * (std::f64::consts::TAU * freq * t).sin() * 32767.0) as i16;
        v.extend_from_slice(&s.to_le_bytes());
        v.extend_from_slice(&s.to_le_bytes());
    }
    std::fs::write(path, v).unwrap();
}

/// U4: Spektrumanzeige des eigenen Test-Skins im Betrieb (stummer Ausgabeweg ohne
/// Audiogerät). Beim Abspielen eines 1-kHz-Tons steht Säule 1 in der Säulenfarbe, Säule 3
/// bleibt leer; „Stopp“ leert sofort (nur Hintergrund), erneutes Abspielen füllt wieder.
/// Ohne Soundkarte keine `ALSA lib`-Zeilen auf stderr (BUG-015).
#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn spectrum_shows_test_tone() {
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("spectrum: kein DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-vis-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let skin = dir.join("eigen.acs5");
    std::fs::write(&skin, testskin::acs5()).unwrap();
    let a = dir.join("ton.wav");
    tone_wav(&a, 30, 1000.0, 0.5);
    let log = dir.join("stderr.txt");
    let child = Command::new(env!("CARGO_BIN_EXE_jamplayer"))
        .arg("--session")
        .arg(dir.join("sitzung.json"))
        .arg("--skin")
        .arg(&skin)
        .arg(&a)
        .stderr(std::fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    let mut child = Kill(child);
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let start = Instant::now();
    let stderr = || std::fs::read_to_string(&log).unwrap_or_default();
    let win = loop {
        if let Some(w) = find_window(&conn, root) {
            break w;
        }
        assert!(
            child.0.try_wait().unwrap().is_none(),
            "jamplayer vorzeitig beendet:\n{}",
            stderr()
        );
        assert!(start.elapsed() < TIMEOUT, "kein Fenster erschienen");
        std::thread::sleep(Duration::from_millis(100));
    };
    std::thread::sleep(Duration::from_millis(500));
    let (wx, wy) = origin(&conn, win, root);
    let click = |x: i16, y: i16| {
        fake(&conn, root, "move", wx + x, wy + y);
        fake(&conn, root, "down", wx + x, wy + y);
        fake(&conn, root, "up", wx + x, wy + y);
    };
    // Säule 1 (x 7…10), unterste Zeile der Anzeige
    let (sx, sy, _, sh) = testskin::SPECTRUM;
    let (px, py) = ((sx + 6) as i16, (sy + sh - 1) as i16);
    let bgr = |c: [u8; 4]| [c[0], c[1], c[2]];
    let gray = bgr(testskin::px(128, 128, 128));
    let bar = bgr(testskin::SPECTRUM_COLOR);
    let wait_for = |want: [u8; 3], what: &str| {
        let t = Instant::now();
        while win_pixel(&conn, win, px, py) != want {
            assert!(
                t.elapsed() < Duration::from_secs(5),
                "{what}: {:?}\n{}",
                win_pixel(&conn, win, px, py),
                stderr()
            );
            std::thread::sleep(Duration::from_millis(40));
        }
    };
    // Eingaben auf der Befehlszeile spielen sofort
    wait_for(bar, "Säule beim Ton");
    // Säule 3 (3,3…7,4 kHz) ist beim Dauerton leer; der Einsatz des Tons (Knack, breites
    // Spektrum) kann dort kurz eine Spitzenmarke setzen, die dann fällt (U5b: Test war unter
    // Last unzuverlässig)
    let t = Instant::now();
    while win_pixel(&conn, win, (sx + 16) as i16, py) != gray {
        assert!(
            t.elapsed() < Duration::from_secs(3),
            "Säule 3 nicht leer: {:?}",
            win_pixel(&conn, win, (sx + 16) as i16, py)
        );
        std::thread::sleep(Duration::from_millis(40));
    }
    wait_for(bar, "Säule 1 beim Dauerton");
    click(40, 41);
    wait_for(gray, "Stopp leert");
    click(40, 20);
    wait_for(bar, "Abspielen nach Stopp");
    click(40, 41);
    wait_for(gray, "Stopp leert");
    click(70, 20);
    let status = loop {
        if let Some(s) = child.0.try_wait().unwrap() {
            break s;
        }
        assert!(
            start.elapsed() < TIMEOUT * 2,
            "nicht beendet:\n{}",
            stderr()
        );
        std::thread::sleep(Duration::from_millis(100));
    };
    let err = stderr();
    eprintln!("spectrum: stderr:\n{err}");
    assert!(status.success(), "Exit-Code {status:?}:\n{err}");
    assert!(!err.contains("ALSA lib"), "BUG-015: {err}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// T6: Skripte im Betrieb. Jeder Skin (Pfade in `JAM_SMOKE_SKINS`, durch `:` getrennt; ohne
/// die Variable der eigene Testskin) läuft einige Sekunden mit einer stillen Datei im Fenster,
/// dazu Mausbewegungen und Klicks über ein Raster der Fensterfläche (Wiedergabe/Pause,
/// Knöpfe). Erwartet: kein `Skriptfehler:` auf stderr. Fremde Skins liegen nicht im Repo und
/// werden nur lokal angegeben: `make test-skin-scripts SMOKE_SKINS=a.acs5:b.acs4`.
#[test]
#[ignore = "braucht einen X-Server und optional lokale Skins (make test-skin-scripts)"]
fn skins_run_scripts_without_errors() {
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("test-skin-scripts: kein DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-t6-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let skins: Vec<std::path::PathBuf> = match std::env::var_os("JAM_SMOKE_SKINS") {
        Some(list) if !list.is_empty() => std::env::split_paths(&list).collect(),
        _ => {
            let p = dir.join("eigen.acs5");
            std::fs::write(&p, testskin::acs5()).unwrap();
            vec![p]
        }
    };
    let wav = dir.join("still.wav");
    silent_wav(&wav, 20);
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let mut failed = Vec::new();
    for skin in &skins {
        if !skin.is_file() {
            eprintln!("test-skin-scripts: {} fehlt, übersprungen", skin.display());
            continue;
        }
        let log = dir.join("stderr.txt");
        // erst mit der stillen Datei (Wiedergabe); ohne Audiogerät (Container) endet das
        // Programm beim Start – dann ohne Datei
        let mut found = None;
        for with_file in [true, false] {
            let mut cmd = Command::new(env!("CARGO_BIN_EXE_jamplayer"));
            cmd.arg("--no-session").arg("--skin").arg(skin);
            if with_file {
                cmd.arg(&wav);
            }
            let child = cmd
                .stderr(std::fs::File::create(&log).unwrap())
                .spawn()
                .unwrap();
            let mut child = Kill(child);
            let start = Instant::now();
            let win = loop {
                if let Some(w) = find_window(&conn, root) {
                    break Some(w);
                }
                if child.0.try_wait().unwrap().is_some() || start.elapsed() > TIMEOUT {
                    break None;
                }
                std::thread::sleep(Duration::from_millis(100));
            };
            if let Some(w) = win {
                found = Some((child, w));
                break;
            }
            eprintln!(
                "test-skin-scripts: {} {} kein Fenster",
                skin.display(),
                if with_file {
                    "mit Datei:"
                } else {
                    "ohne Datei:"
                }
            );
        }
        let Some((mut child, win)) = found else {
            let err = std::fs::read_to_string(&log).unwrap_or_default();
            failed.push(format!("{}: kein Fenster\n{err}", skin.display()));
            continue;
        };
        std::thread::sleep(Duration::from_millis(1500));
        let geo = conn.get_geometry(win).unwrap().reply().unwrap();
        let (wx, wy) = origin(&conn, win, root);
        // Raster 5 × 4 über die Fläche (Ränder ausgespart), je bewegen, drücken, loslassen
        'grid: for j in 1..=4i32 {
            for i in 1..=5i32 {
                if child.0.try_wait().unwrap().is_some() {
                    break 'grid;
                }
                let x = wx + (i * i32::from(geo.width) / 6) as i16;
                let y = wy + (j * i32::from(geo.height) / 5) as i16;
                fake(&conn, root, "move", x, y);
                fake(&conn, root, "down", x, y);
                fake(&conn, root, "up", x, y);
                std::thread::sleep(Duration::from_millis(150));
            }
        }
        std::thread::sleep(Duration::from_millis(2000));
        drop(child);
        let err = std::fs::read_to_string(&log).unwrap_or_default();
        let errors: Vec<&str> = err.lines().filter(|l| l.contains("Skriptfehler")).collect();
        eprintln!(
            "test-skin-scripts: {}: {} Skriptfehler",
            skin.display(),
            errors.len()
        );
        if !errors.is_empty() {
            failed.push(format!("{}:\n  {}", skin.display(), errors.join("\n  ")));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

/// T7: Smoke-Test der Testversion (`make smoke`). `jamplayer` mit dem eigenen Testskin, zwei
/// erzeugten WAV-Dateien und einer eigenen Sitzungsdatei; per XTEST Abspielen, Pause,
/// Fortsetzen, Weiter, Stopp und Beenden (Knopf `Exit`). Ohne Audiogerät läuft die Wiedergabe
/// über den stummen Ausgabeweg. Erwartet: Exit-Code 0, keine Skriptfehler, Sitzung geschrieben
/// (zweiter Titel aktuell, Skin gespeichert).
#[test]
#[ignore = "braucht einen X-Server (make smoke / make test-gui starten Xvfb)"]
fn smoke_play_pause_stop_next() {
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("smoke: kein DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-smoke-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let skin = dir.join("eigen.acs5");
    std::fs::write(&skin, testskin::acs5()).unwrap();
    let a = dir.join("a.wav");
    let b = dir.join("b.wav");
    silent_wav(&a, 30);
    silent_wav(&b, 30);
    let session = dir.join("sitzung.json");
    let log = dir.join("stderr.txt");
    let child = Command::new(env!("CARGO_BIN_EXE_jamplayer"))
        .arg("--session")
        .arg(&session)
        .arg("--skin")
        .arg(&skin)
        .arg(&a)
        .arg(&b)
        .stderr(std::fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    let mut child = Kill(child);
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let start = Instant::now();
    let stderr = || std::fs::read_to_string(&log).unwrap_or_default();
    let win = loop {
        if let Some(w) = find_window(&conn, root) {
            break w;
        }
        assert!(
            child.0.try_wait().unwrap().is_none(),
            "jamplayer vorzeitig beendet:\n{}",
            stderr()
        );
        assert!(start.elapsed() < TIMEOUT, "kein Fenster erschienen");
        std::thread::sleep(Duration::from_millis(100));
    };
    // erstes Bild abwarten
    std::thread::sleep(Duration::from_millis(500));
    let (wx, wy) = origin(&conn, win, root);
    let click = |x: i16, y: i16, what: &str| {
        fake(&conn, root, "move", wx + x, wy + y);
        fake(&conn, root, "down", wx + x, wy + y);
        fake(&conn, root, "up", wx + x, wy + y);
        eprintln!("smoke: {what}");
        std::thread::sleep(Duration::from_millis(400));
    };
    click(40, 20, "Abspielen");
    click(40, 20, "Pause");
    click(40, 20, "Fortsetzen");
    click(100, 41, "Weiter");
    click(40, 41, "Stopp");
    assert!(
        child.0.try_wait().unwrap().is_none(),
        "jamplayer vorzeitig beendet:\n{}",
        stderr()
    );
    click(70, 20, "Beenden");
    let status = loop {
        if let Some(s) = child.0.try_wait().unwrap() {
            break s;
        }
        assert!(
            start.elapsed() < TIMEOUT * 2,
            "jamplayer nicht beendet:\n{}",
            stderr()
        );
        std::thread::sleep(Duration::from_millis(100));
    };
    let err = stderr();
    eprintln!("smoke: stderr:\n{err}");
    assert!(status.success(), "Exit-Code {status:?}:\n{err}");
    assert!(!err.contains("Skriptfehler"), "{err}");
    let state = jam_session::state::SessionState::load(&session)
        .expect("Sitzung lesbar")
        .expect("Sitzung geschrieben");
    assert_eq!(state.skin.as_deref(), Some(skin.as_path()));
    let json = state.to_json();
    let compact: String = json.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(
        compact.contains("\"current\":{\"playlist\":0,\"entry\":1}"),
        "zweiter Titel nicht aktuell: {json}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Pixel des Fensters bei (x, y) als [B, G, R] (Bildschirmfoto).
fn win_pixel(conn: &RustConnection, win: Window, x: i16, y: i16) -> [u8; 3] {
    let img = conn
        .get_image(ImageFormat::Z_PIXMAP, win, x, y, 1, 1, !0)
        .unwrap()
        .reply()
        .unwrap();
    [img.data[0], img.data[1], img.data[2]]
}

/// Tastencode zu einem Keysym (XTEST).
fn keycode(conn: &RustConnection, keysym: u32) -> u8 {
    let setup = conn.setup();
    let (min, max) = (setup.min_keycode, setup.max_keycode);
    let map = conn
        .get_keyboard_mapping(min, max - min + 1)
        .unwrap()
        .reply()
        .unwrap();
    let per = map.keysyms_per_keycode as usize;
    let k = map
        .keysyms
        .chunks(per)
        .position(|c| c.contains(&keysym))
        .expect("Taste in der Belegung");
    min + k as u8
}

/// Taste per XTEST drücken (`down` = true) bzw. loslassen.
fn fake_key(conn: &RustConnection, root: Window, keysym: u32, down: bool) {
    let ty = if down {
        xproto::KEY_PRESS_EVENT
    } else {
        xproto::KEY_RELEASE_EVENT
    };
    conn.xtest_fake_input(ty, keycode(conn, keysym), 0, root, 0, 0, 0)
        .unwrap();
    conn.flush().unwrap();
    std::thread::sleep(Duration::from_millis(60));
}

const XK_SHIFT_L: u32 = 0xffe1;
const XK_CONTROL_L: u32 = 0xffe3;
const XK_P: u32 = 0x0070;
const XK_DELETE: u32 = 0xffff;
const XK_DOWN: u32 = 0xff54;
const XK_UP: u32 = 0xff52;
const XK_A: u32 = 0x0061;

/// U2: Bedienung der Playlist im Fenster (eigener Testskin mit Playlist, Kopf 25, Eintrag 32,
/// ab y 50): Klick, Umschalt+Klick, Entf, Ziehen, ↓, Strg+A per XTEST; Farben per
/// Bildschirmfoto; die gespeicherte Sitzung enthält die neue Reihenfolge ohne die entfernten
/// Einträge.
#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn playlist_clicks_keys_and_session() {
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("test-gui: kein DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-u2-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("lieder")).unwrap();
    let skin = dir.join("liste.acs5");
    std::fs::write(&skin, testskin::acs5_playlist()).unwrap();
    let files: Vec<_> = (1..=5)
        .map(|n| {
            let p = dir.join(format!("lieder/{n}.wav"));
            silent_wav(&p, 30);
            p
        })
        .collect();
    let session = dir.join("sitzung.json");
    let log = dir.join("stderr.txt");
    let child = Command::new(env!("CARGO_BIN_EXE_jamplayer"))
        .arg("--new-instance")
        .arg("--session")
        .arg(&session)
        .arg("--skin")
        .arg(&skin)
        .args(&files)
        .stderr(std::fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    let mut child = Kill(child);
    let stderr = || std::fs::read_to_string(&log).unwrap_or_default();
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let start = Instant::now();
    let win = loop {
        if let Some(w) = find_window(&conn, root) {
            break w;
        }
        assert!(
            child.0.try_wait().unwrap().is_none(),
            "jamplayer vorzeitig beendet:\n{}",
            stderr()
        );
        assert!(start.elapsed() < TIMEOUT, "kein Fenster erschienen");
        std::thread::sleep(Duration::from_millis(100));
    };
    std::thread::sleep(Duration::from_millis(500));
    // Tastatur an das Fenster
    conn.set_input_focus(xproto::InputFocus::PARENT, win, x11rb::CURRENT_TIME)
        .unwrap();
    conn.flush().unwrap();
    let (wx, wy) = origin(&conn, win, root);
    let x = 50i16;
    // Zeilenmitten: Kopf 50…74, Eintrag k (0-basiert) ab 75 + 32 k
    let item = |k: i16| 75 + 32 * k + 16;
    let bgr = |c: [u8; 4]| [c[0], c[1], c[2]];
    let wait_px = |y: i16, want: [u8; 4], what: &str| {
        let t = Instant::now();
        loop {
            let got = win_pixel(&conn, win, x + 1, y);
            if got == bgr(want) {
                return;
            }
            assert!(
                t.elapsed() < TIMEOUT,
                "{what}: Pixel {got:?}, erwartet {:?}\n{}",
                bgr(want),
                stderr()
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    let click = |y: i16| {
        fake(&conn, root, "move", wx + x, wy + y);
        fake(&conn, root, "down", wx + x, wy + y);
        fake(&conn, root, "up", wx + x, wy + y);
        std::thread::sleep(Duration::from_millis(250));
    };
    // nach dem Start: Eintrag 1 läuft, ausgewählt
    wait_px(item(0), testskin::PL_PLAYING_SELECTED, "Start");
    // Klick auf Eintrag 3
    click(item(2));
    wait_px(item(2), testskin::PL_SELECTED, "Klick Eintrag 3");
    wait_px(
        item(0),
        testskin::PL_PLAYING,
        "Eintrag 1 nicht mehr ausgewählt",
    );
    // Umschalt+Klick auf Eintrag 5: 3…5
    fake_key(&conn, root, XK_SHIFT_L, true);
    click(item(4));
    fake_key(&conn, root, XK_SHIFT_L, false);
    wait_px(item(3), testskin::PL_SELECTED, "Umschalt+Klick");
    wait_px(item(4), testskin::PL_SELECTED, "Umschalt+Klick");
    // Entf: 3…5 entfernt; Fokus/Auswahl auf dem letzten verbliebenen (Eintrag 2)
    fake_key(&conn, root, XK_DELETE, true);
    fake_key(&conn, root, XK_DELETE, false);
    wait_px(item(2), testskin::PL_BACKGROUND, "Entf");
    wait_px(item(1), testskin::PL_SELECTED, "nach Entf");
    // Eintrag 1 auf die untere Hälfte von Eintrag 2 ziehen → 2, 1
    fake(&conn, root, "move", wx + x, wy + item(0));
    fake(&conn, root, "down", wx + x, wy + item(0));
    for dy in [10, 20, 30, 40] {
        fake(&conn, root, "move", wx + x, wy + item(0) + dy);
    }
    fake(&conn, root, "up", wx + x, wy + item(0) + 40);
    // der gezogene (laufende) Titel steht jetzt an Stelle 2, ausgewählt
    wait_px(item(1), testskin::PL_PLAYING_SELECTED, "Ziehen");
    wait_px(
        item(0),
        testskin::PL_BACKGROUND,
        "Ziehen: Stelle 1 nicht ausgewählt",
    );
    // ↑ und ↓: Fokus und Auswahl wandern
    fake_key(&conn, root, XK_UP, true);
    fake_key(&conn, root, XK_UP, false);
    wait_px(item(0), testskin::PL_SELECTED, "↑");
    fake_key(&conn, root, XK_DOWN, true);
    fake_key(&conn, root, XK_DOWN, false);
    wait_px(item(1), testskin::PL_PLAYING_SELECTED, "↓");
    // Strg+A: auch der Kopf
    fake_key(&conn, root, XK_CONTROL_L, true);
    fake_key(&conn, root, XK_A, true);
    fake_key(&conn, root, XK_A, false);
    fake_key(&conn, root, XK_CONTROL_L, false);
    wait_px(60, testskin::PL_HEADER_SELECTED, "Strg+A");
    wait_px(item(0), testskin::PL_SELECTED, "Strg+A");
    assert!(
        child.0.try_wait().unwrap().is_none(),
        "jamplayer vorzeitig beendet:\n{}",
        stderr()
    );
    // Beenden über den Knopf; Sitzung gespeichert
    fake(&conn, root, "move", wx + 70, wy + 20);
    fake(&conn, root, "down", wx + 70, wy + 20);
    fake(&conn, root, "up", wx + 70, wy + 20);
    let status = loop {
        if let Some(s) = child.0.try_wait().unwrap() {
            break s;
        }
        assert!(
            start.elapsed() < TIMEOUT * 2,
            "nicht beendet:\n{}",
            stderr()
        );
        std::thread::sleep(Duration::from_millis(100));
    };
    assert!(status.success(), "{status:?}\n{}", stderr());
    let json = jam_session::state::SessionState::load(&session)
        .unwrap()
        .unwrap()
        .to_json();
    let p1 = json.find("lieder/1.wav").expect("1.wav gespeichert");
    let p2 = json.find("lieder/2.wav").expect("2.wav gespeichert");
    assert!(p2 < p1, "Reihenfolge 2, 1 gespeichert");
    for n in 3..=5 {
        assert!(
            !json.contains(&format!("lieder/{n}.wav")),
            "{n}.wav entfernt"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// R3 (BUG-057): SIGTERM beendet wie das Schließen über das Fenster – Exit 0, Sitzung in
/// der Datenbank gespeichert (mit dem beim Start übergebenen Titel), Datenbank abgeschlossen
/// (keine `-wal`-/`-journal`-Reste). Alle Dateien im Testordner (`XDG_CONFIG_HOME` dort).
#[test]
fn sigterm_saves_and_exits() {
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("test-gui: kein DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-r3-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("lieder")).unwrap();
    let skin = dir.join("liste.acs5");
    std::fs::write(&skin, testskin::acs5_playlist()).unwrap();
    let song = dir.join("lieder/signal.wav");
    silent_wav(&song, 30);
    let db = dir.join("cfg/jamplayer/jamplayer.db");
    let log = dir.join("stderr.txt");
    let child = Command::new(env!("CARGO_BIN_EXE_jamplayer"))
        .env("XDG_CONFIG_HOME", dir.join("cfg"))
        .env("XDG_DATA_HOME", dir.join("data"))
        .env("XDG_CACHE_HOME", dir.join("cache"))
        .arg("--new-instance")
        .arg("--session")
        .arg(&db)
        .arg("--skin")
        .arg(&skin)
        .arg(&song)
        .stderr(std::fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    let mut child = Kill(child);
    let stderr = || std::fs::read_to_string(&log).unwrap_or_default();
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let start = Instant::now();
    loop {
        if find_window(&conn, root).is_some() {
            break;
        }
        assert!(
            child.0.try_wait().unwrap().is_none(),
            "jamplayer vorzeitig beendet:\n{}",
            stderr()
        );
        assert!(start.elapsed() < TIMEOUT, "kein Fenster erschienen");
        std::thread::sleep(Duration::from_millis(100));
    }
    std::thread::sleep(Duration::from_millis(500));
    let pid = child.0.id().to_string();
    let sent = Command::new("kill").args(["-TERM", &pid]).status().unwrap();
    assert!(sent.success());
    let status = loop {
        if let Some(s) = child.0.try_wait().unwrap() {
            break s;
        }
        assert!(
            start.elapsed() < TIMEOUT * 2,
            "nach SIGTERM nicht beendet:\n{}",
            stderr()
        );
        std::thread::sleep(Duration::from_millis(100));
    };
    assert!(status.success(), "{status:?}\n{}", stderr());
    let json = jam_session::state::SessionState::load(&db)
        .unwrap()
        .expect("Sitzung gespeichert")
        .to_json();
    assert!(json.contains("lieder/signal.wav"), "{json}");
    for ext in ["db-wal", "db-journal"] {
        let side = db.with_extension(ext);
        let len = std::fs::metadata(&side).map_or(0, |m| m.len());
        assert_eq!(len, 0, "{} bleibt liegen", side.display());
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// S5 (BUG-060): Nachbildung der AppImage-Laufzeit – ein Elternprozess (`sh`) startet den
/// Player mit `APPIMAGE` als Kind und reicht SIGTERM nicht weiter. `kill` an den
/// Elternprozess: der Player bemerkt den Wechsel des Elternprozesses, beendet sich geordnet
/// und speichert (Sitzung in der Datenbank, keine `-wal`-Reste). Alle Dateien im Testordner.
#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn appimage_parent_term_saves() {
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("test-gui: kein DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-s5-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("lieder")).unwrap();
    let skin = dir.join("liste.acs5");
    std::fs::write(&skin, testskin::acs5_playlist()).unwrap();
    let song = dir.join("lieder/eltern.wav");
    silent_wav(&song, 30);
    let db = dir.join("cfg/jamplayer/jamplayer.db");
    let log = dir.join("stderr.txt");
    let pidfile = dir.join("pid");
    let parent = Command::new("sh")
        .arg("-c")
        .arg("\"$@\" & echo $! > \"$PIDFILE\"; wait")
        .arg("sh")
        .arg(env!("CARGO_BIN_EXE_jamplayer"))
        .arg("--new-instance")
        .arg("--session")
        .arg(&db)
        .arg("--skin")
        .arg(&skin)
        .arg(&song)
        .env("PIDFILE", &pidfile)
        .env("APPIMAGE", dir.join("JAM|Player-test.AppImage"))
        .env("XDG_CONFIG_HOME", dir.join("cfg"))
        .env("XDG_DATA_HOME", dir.join("data"))
        .env("XDG_CACHE_HOME", dir.join("cache"))
        .stderr(std::fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    let mut parent = Kill(parent);
    let stderr = || std::fs::read_to_string(&log).unwrap_or_default();
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let start = Instant::now();
    loop {
        if find_window(&conn, root).is_some() {
            break;
        }
        assert!(
            parent.0.try_wait().unwrap().is_none(),
            "vorzeitig beendet:\n{}",
            stderr()
        );
        assert!(start.elapsed() < TIMEOUT, "kein Fenster erschienen");
        std::thread::sleep(Duration::from_millis(100));
    }
    std::thread::sleep(Duration::from_millis(500));
    let pid = std::fs::read_to_string(&pidfile).unwrap().trim().to_owned();
    // läuft der Player noch (Zombie zählt als beendet)?
    let alive = |pid: &str| {
        std::fs::read_to_string(format!("/proc/{pid}/stat"))
            .ok()
            .and_then(|s| {
                s.rsplit_once(") ")
                    .and_then(|(_, r)| r.chars().next())
                    .map(|c| c != 'Z')
            })
            .unwrap_or(false)
    };
    assert!(alive(&pid));
    let sent = Command::new("kill")
        .args(["-TERM", &parent.0.id().to_string()])
        .status()
        .unwrap();
    assert!(sent.success());
    let _ = parent.0.wait();
    while alive(&pid) {
        if start.elapsed() > TIMEOUT * 2 {
            let _ = Command::new("kill").args(["-KILL", &pid]).status();
            panic!(
                "Player nach Ende des Elternprozesses nicht beendet:\n{}",
                stderr()
            );
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(stderr().contains("Elternprozess beendet"), "{}", stderr());
    let json = jam_session::state::SessionState::load(&db)
        .unwrap()
        .expect("Sitzung gespeichert")
        .to_json();
    assert!(json.contains("lieder/eltern.wav"), "{json}");
    for ext in ["db-wal", "db-journal"] {
        let side = db.with_extension(ext);
        let len = std::fs::metadata(&side).map_or(0, |m| m.len());
        assert_eq!(len, 0, "{} bleibt liegen", side.display());
    }
    let _ = std::fs::remove_dir_all(&dir);
}

const XK_ESCAPE: u32 = 0xff1b;
const XK_MINUS: u32 = 0x002d;
const XK_RIGHT: u32 = 0xff53;

/// Rechte Maustaste per XTEST (`down` = drücken).
fn fake_right(conn: &RustConnection, root: Window, x: i16, y: i16, down: bool) {
    let ty = if down {
        xproto::BUTTON_PRESS_EVENT
    } else {
        xproto::BUTTON_RELEASE_EVENT
    };
    conn.xtest_fake_input(ty, 3, 0, root, x, y, 0).unwrap();
    conn.flush().unwrap();
    std::thread::sleep(Duration::from_millis(60));
}

/// Bildschirmausschnitt (Wurzelfenster) als `0x00RRGGBB`.
fn root_shot(conn: &RustConnection, root: Window, r: (i16, i16, u16, u16)) -> Vec<u32> {
    let img = conn
        .get_image(ImageFormat::Z_PIXMAP, root, r.0, r.1, r.2, r.3, !0)
        .unwrap()
        .reply()
        .unwrap();
    img.data
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| u32::from_le_bytes([c[0], c[1], c[2], 0]))
        .collect()
}

/// Erwartetes Kontextmenü der Playlist nach Rechtsklick auf einen Eintrag (Texte wie
/// `apps/jamplayer/src/menus.rs`), gezeichnet mit dem Aussehen des Testskins.
fn expected_context_menu() -> Surface {
    expected_context_menu_in(false)
}

/// Wie [`expected_context_menu`], auf Englisch (`en`, Texte wie `apps/jamplayer/lang/en.lang`).
fn expected_context_menu_in(en: bool) -> Surface {
    use jam_skin_engine::menu::render;
    let skin = migrate_skin(&read_skin(&testskin::acs5_playlist()).unwrap().skin)
        .unwrap()
        .skin;
    let form = Form::load(&skin, "AIMPMainForm").unwrap();
    assert!(form.has_menu_group());
    render(&context_menu_items(en), &form.menu_look(), None).unwrap()
}

/// Einträge des Kontextmenüs der Playlist (wie `menus.rs`).
fn context_menu_items(en: bool) -> Vec<jam_skin_engine::menu::MenuItem> {
    use jam_skin_engine::menu::MenuItem;
    let t = |de: &'static str, en_text: &'static str| if en { en_text } else { de };
    let add = vec![
        MenuItem::new("add.files", t("Dateien …", "Files …")).shortcut(t("Einfg", "Ins")),
        MenuItem::new("add.folder", t("Ordner …", "Folder …"))
            .shortcut(t("Strg+Einfg", "Ctrl+Ins")),
        // R5 (W4)
        MenuItem::separator(),
        MenuItem::new(
            "podcast.subscribe",
            t("Podcast hinzufügen …", "Add podcast …"),
        ),
        MenuItem::new(
            "radio.browser",
            t("Radiosender hinzufügen …", "Add radio station …"),
        ),
    ];
    let sort = [
        t("nach Titel", "by title"),
        t("nach Interpret", "by artist"),
        // F6a (BUG-028)
        t("nach Album", "by album"),
        t("nach Ordner", "by folder"),
        t("nach Dateiname", "by file name"),
        t("nach Dauer", "by duration"),
        // R5 (W3)
        t("nach Datum (neueste zuerst)", "by date (newest first)"),
        t("nach Datum (älteste zuerst)", "by date (oldest first)"),
    ]
    .into_iter()
    .chain([
        t("Reihenfolge umkehren", "Reverse order"),
        t("zufällig", "randomly"),
    ])
    .map(|t| MenuItem::new("s", t))
    .collect();
    let items = vec![
        MenuItem::new("play", t("Abspielen", "Play"))
            .shortcut(t("Eingabe", "Enter"))
            .bold()
            .glyph(4),
        MenuItem::separator(),
        MenuItem::submenu("add", t("Hinzufügen", "Add"), add).glyph(17),
        MenuItem::separator(),
        MenuItem::new("info", t("Dateiinfo", "File info"))
            .shortcut("F4")
            .glyph(3),
        MenuItem::new("locate", t("Dateiordner öffnen", "Open file location"))
            .shortcut("Alt+O")
            .glyph(5),
        // W3: Bewertung der Einträge
        MenuItem::submenu("rating", t("Bewertung", "Rating"), Vec::new()),
        // H5d (Antwort zu 470): Einträge deaktivieren
        MenuItem::new("entries.toggle_disabled", t("Deaktivieren", "Disable"))
            .shortcut(t("Strg+Leertaste", "Ctrl+Space")),
        // X4: Konverter
        MenuItem::new("convert", t("Konvertieren …", "Convert …")),
        // Y2: Senderliste (ohne Radio-Eintrag ausgegraut)
        MenuItem::new("radio.save", t("Sender speichern", "Save station")).enabled(false),
        // Y3: Aufnahme (ohne Radiostrom ausgegraut)
        MenuItem::new("radio.record", t("Aufnahme starten", "Start recording"))
            .shortcut(t("Strg+R", "Ctrl+R"))
            .enabled(false),
        MenuItem::separator(),
        // F6a (BUG-027): Untermenü „Entfernen“ vor „Ausgewählte entfernen“
        MenuItem::submenu("remove", t("Entfernen", "Remove"), Vec::new()).glyph(18),
        MenuItem::new(
            "remove.selected",
            t("Ausgewählte entfernen", "Remove selected"),
        )
        .shortcut(t("Entf", "Del"))
        .glyph(15),
        MenuItem::separator(),
        MenuItem::submenu("sort", t("Sortieren", "Sort"), sort),
        // W-6: Gruppen (alle offen: nur Einklappen verfügbar)
        MenuItem::separator(),
        MenuItem::new(
            "groups.collapse",
            t("Alle Gruppen einklappen", "Collapse all groups"),
        ),
        MenuItem::new(
            "groups.expand",
            t("Alle Gruppen ausklappen", "Expand all groups"),
        )
        .enabled(false),
    ];
    items
}

/// U3: Menüs unter Xvfb. Rechtsklick in die Playlist öffnet das Kontextmenü an der Maus
/// (Bildvergleich mit dem selbst gezeichneten Menü des Testskins), Verweilen öffnet das
/// Untermenü „Hinzufügen“, Escape schließt erst das Untermenü, dann das Menü; „Ausgewählte
/// entfernen“ wirkt; `MenuBtn` öffnet das Hauptmenü unter dem Knopf, Klick daneben schließt
/// es; Tastenkürzel (−, Strg+→) ändern Lautstärke und Titel (gespeicherte Sitzung).
#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn menus_open_choose_and_shortcuts() {
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("test-gui: kein DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-u3-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("lieder")).unwrap();
    let skin = dir.join("liste.acs5");
    std::fs::write(&skin, testskin::acs5_playlist()).unwrap();
    let files: Vec<_> = (1..=5)
        .map(|n| {
            let p = dir.join(format!("lieder/{n}.wav"));
            silent_wav(&p, 30);
            p
        })
        .collect();
    let session = dir.join("sitzung.json");
    let log = dir.join("stderr.txt");
    let child = Command::new(env!("CARGO_BIN_EXE_jamplayer"))
        .arg("--new-instance")
        .arg("--session")
        .arg(&session)
        .arg("--skin")
        .arg(&skin)
        .args(&files)
        .stderr(std::fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    let mut child = Kill(child);
    let stderr = || std::fs::read_to_string(&log).unwrap_or_default();
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let start = Instant::now();
    let win = loop {
        if let Some(w) = find_window(&conn, root) {
            break w;
        }
        assert!(
            child.0.try_wait().unwrap().is_none(),
            "jamplayer vorzeitig beendet:\n{}",
            stderr()
        );
        assert!(start.elapsed() < TIMEOUT, "kein Fenster erschienen");
        std::thread::sleep(Duration::from_millis(100));
    };
    std::thread::sleep(Duration::from_millis(500));
    conn.set_input_focus(xproto::InputFocus::PARENT, win, x11rb::CURRENT_TIME)
        .unwrap();
    conn.flush().unwrap();
    let (wx, wy) = origin(&conn, win, root);
    let bgr = |c: [u8; 4]| u32::from(c[2]) << 16 | u32::from(c[1]) << 8 | u32::from(c[0]);
    let wait_root = |x: i16, y: i16, want: Option<u32>, not: Option<u32>, what: &str| {
        let t = Instant::now();
        loop {
            let got = root_shot(&conn, root, (x, y, 1, 1))[0];
            if want.is_none_or(|w| w == got) && not.is_none_or(|n| n != got) {
                return;
            }
            assert!(
                t.elapsed() < TIMEOUT,
                "{what}: Pixel bei ({x},{y}) {got:06X}\n{}",
                stderr()
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    let border = bgr(testskin::MENU_BORDER1);
    // Rechtsklick auf Eintrag 3 (Mitte 155): Menü mit der linken oberen Ecke an der Maus
    let (mx, my) = (wx + 50, wy + 155);
    fake(&conn, root, "move", mx, my);
    fake_right(&conn, root, mx, my, true);
    fake_right(&conn, root, mx, my, false);
    wait_root(mx, my, Some(border), None, "Kontextmenü");
    let want = expected_context_menu();
    let (w, h) = (want.width() as u16, want.height() as u16);
    let frame: Vec<u32> = want.to_frame().iter().map(|p| p & 0xFF_FFFF).collect();
    let t = Instant::now();
    loop {
        let shot = root_shot(&conn, root, (mx, my, w, h));
        let diff = shot.iter().zip(&frame).filter(|(a, b)| a != b).count();
        if diff == 0 {
            break;
        }
        assert!(
            t.elapsed() < TIMEOUT,
            "Kontextmenü: {diff} von {} Pixeln abweichend\n{}",
            frame.len(),
            stderr()
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    // Verweilen über „Hinzufügen“ (Zeile 27…46): Untermenü bei (x + w − 2, y + 27 − 2)
    fake(&conn, root, "move", mx + 40, my + 36);
    let (sx, sy) = (mx + w as i16 - 2, my + 25);
    wait_root(
        sx + 30,
        sy + 1,
        Some(bgr(testskin::MENU_BORDER2)),
        None,
        "Untermenü",
    );
    wait_root(
        mx + 30,
        my + 36,
        Some(bgr(testskin::MENU_TEXTURE[1])),
        None,
        "Elterneintrag markiert",
    );
    // Escape: erst das Untermenü, dann das Menü
    fake_key(&conn, root, XK_ESCAPE, true);
    fake_key(&conn, root, XK_ESCAPE, false);
    wait_root(
        sx + 30,
        sy + 1,
        None,
        Some(bgr(testskin::MENU_BORDER2)),
        "Untermenü zu",
    );
    wait_root(mx, my, Some(border), None, "Menü noch offen");
    fake_key(&conn, root, XK_ESCAPE, true);
    fake_key(&conn, root, XK_ESCAPE, false);
    wait_root(mx, my, None, Some(border), "Menü zu");
    // erneut öffnen, „Ausgewählte entfernen“ (W3/X4/Y2/Y3: nach „Bewertung“, „Konvertieren …“,
    // „Sender speichern“ und „Aufnahme starten“, F6a: nach „Entfernen ▸“, H5d: nach
    // „Deaktivieren“, y 217…236); vorher die Maus
    // neu bewegen (die erste Bewegung nach dem Schließen meldet X ohne Lage im Hauptfenster)
    std::thread::sleep(Duration::from_millis(300));
    fake(&conn, root, "move", mx + 1, my);
    fake(&conn, root, "move", mx, my);
    fake_right(&conn, root, mx, my, true);
    fake_right(&conn, root, mx, my, false);
    wait_root(mx, my, Some(border), None, "Kontextmenü 2");
    fake(&conn, root, "move", mx + 40, my + 227);
    fake(&conn, root, "down", mx + 40, my + 227);
    fake(&conn, root, "up", mx + 40, my + 227);
    wait_root(mx, my, None, Some(border), "Menü nach Auswahl zu");
    // Hauptmenü am Knopf `MenuBtn` (60, 34, 20, 14): Menü bei (60, 48)
    fake(&conn, root, "move", wx + 70, wy + 41);
    fake(&conn, root, "down", wx + 70, wy + 41);
    fake(&conn, root, "up", wx + 70, wy + 41);
    wait_root(wx + 60, wy + 48, Some(border), None, "Hauptmenü");
    // Klick daneben (freie Fläche des Fensters) schließt es
    fake(&conn, root, "move", wx + 5, wy + 20);
    fake(&conn, root, "down", wx + 5, wy + 20);
    fake(&conn, root, "up", wx + 5, wy + 20);
    wait_root(wx + 60, wy + 48, None, Some(border), "Hauptmenü zu");
    // Tastenkürzel: zweimal − (Lautstärke 1,0 → 0,96), Strg+→ (nächster Titel)
    for _ in 0..2 {
        fake_key(&conn, root, XK_MINUS, true);
        fake_key(&conn, root, XK_MINUS, false);
    }
    fake_key(&conn, root, XK_CONTROL_L, true);
    fake_key(&conn, root, XK_RIGHT, true);
    fake_key(&conn, root, XK_RIGHT, false);
    fake_key(&conn, root, XK_CONTROL_L, false);
    std::thread::sleep(Duration::from_millis(300));
    assert!(
        child.0.try_wait().unwrap().is_none(),
        "jamplayer vorzeitig beendet:\n{}",
        stderr()
    );
    // Beenden über den Knopf; Sitzung prüfen
    fake(&conn, root, "move", wx + 70, wy + 20);
    fake(&conn, root, "down", wx + 70, wy + 20);
    fake(&conn, root, "up", wx + 70, wy + 20);
    let status = loop {
        if let Some(s) = child.0.try_wait().unwrap() {
            break s;
        }
        assert!(
            start.elapsed() < TIMEOUT * 2,
            "nicht beendet:\n{}",
            stderr()
        );
        std::thread::sleep(Duration::from_millis(100));
    };
    assert!(status.success(), "{status:?}\n{}", stderr());
    let st = jam_session::state::SessionState::load(&session)
        .unwrap()
        .unwrap();
    assert!((st.volume - 0.96).abs() < 1e-4, "Lautstärke {}", st.volume);
    let json = st.to_json();
    assert!(!json.contains("lieder/3.wav"), "3.wav entfernt: {json}");
    assert!(json.contains("lieder/4.wav"));
    let compact: String = json.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(
        compact.contains("\"current\":{\"playlist\":0,\"entry\":1}"),
        "zweiter Titel nicht aktuell: {json}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Sichtbares Fenster, dessen Titel mit `prefix` beginnt (rekursiv unter `w`).
fn find_titled(conn: &RustConnection, w: Window, prefix: &str) -> Option<Window> {
    let tree = conn.query_tree(w).ok()?.reply().ok()?;
    for &c in &tree.children {
        let viewable = conn
            .get_window_attributes(c)
            .ok()
            .and_then(|x| x.reply().ok())
            .is_some_and(|a| a.map_state == MapState::VIEWABLE);
        if viewable && title(conn, c).starts_with(prefix) {
            return Some(c);
        }
        if let Some(f) = find_titled(conn, c, prefix) {
            return Some(f);
        }
    }
    None
}

/// RGB-Bild eines Fensterausschnitts.
fn win_shot(conn: &RustConnection, win: Window, r: (i32, i32, i32, i32)) -> Vec<[u8; 3]> {
    let Some(img) = conn
        .get_image(
            ImageFormat::Z_PIXMAP,
            win,
            r.0 as i16,
            r.1 as i16,
            r.2 as u16,
            r.3 as u16,
            !0,
        )
        .ok()
        .and_then(|c| c.reply().ok())
    else {
        return Vec::new();
    };
    img.data
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| [c[0], c[1], c[2]])
        .collect()
}

/// Ein Lauf von jamplayer mit dem Equalizer-Skin und einer Sitzungsdatei.
fn start_eq(
    skin: &std::path::Path,
    session: &std::path::Path,
    files: &[std::path::PathBuf],
    log: &std::path::Path,
) -> Kill {
    let child = Command::new(env!("CARGO_BIN_EXE_jamplayer"))
        .arg("--new-instance")
        .arg("--session")
        .arg(session)
        .arg("--skin")
        .arg(skin)
        .args(files)
        .stderr(std::fs::File::create(log).unwrap())
        .spawn()
        .unwrap();
    Kill(child)
}

/// U5: Knopf öffnet `EqualizerFrame` als eigenes Fenster unter dem Hauptfenster; Ziehen am
/// Schieber Band 1 ändert die Kurve; beim Beenden werden Werte und offenes Fenster gespeichert,
/// der Neustart öffnet das Fenster wieder mit derselben Kurve.
#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn equalizer_window_drag_and_restore() {
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("test-gui: kein DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-u5-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let skin = dir.join("eq.acs5");
    std::fs::write(&skin, testskin::acs5_equalizer()).unwrap();
    let wav = dir.join("still.wav");
    silent_wav(&wav, 30);
    let session = dir.join("sitzung.json");
    let log = dir.join("stderr.txt");
    let stderr = || std::fs::read_to_string(&log).unwrap_or_default();
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let wait_win = |child: &mut Kill, prefix: &str| -> Window {
        let start = Instant::now();
        loop {
            if let Some(w) = find_titled(&conn, root, prefix) {
                return w;
            }
            assert!(
                child.0.try_wait().unwrap().is_none(),
                "jamplayer vorzeitig beendet:\n{}",
                stderr()
            );
            assert!(
                start.elapsed() < TIMEOUT,
                "kein Fenster „{prefix}“\n{}",
                stderr()
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    let curve = |win: Window| win_shot(&conn, win, testskin::EQ_CURVE);
    let red = {
        let c = testskin::EQ_CURVE_COLOR;
        [c[0], c[1], c[2]]
    };
    let wait_until = |what: &str, f: &dyn Fn() -> bool| {
        let t = Instant::now();
        while !f() {
            assert!(t.elapsed() < TIMEOUT, "{what}\n{}", stderr());
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    let exit = |child: &mut Kill, main: Window| {
        let (wx, wy) = origin(&conn, main, root);
        fake(&conn, root, "move", wx + 70, wy + 20);
        fake(&conn, root, "down", wx + 70, wy + 20);
        fake(&conn, root, "up", wx + 70, wy + 20);
        let t = Instant::now();
        let status = loop {
            if let Some(s) = child.0.try_wait().unwrap() {
                break s;
            }
            assert!(t.elapsed() < TIMEOUT, "nicht beendet:\n{}", stderr());
            std::thread::sleep(Duration::from_millis(100));
        };
        assert!(status.success(), "{status:?}\n{}", stderr());
    };

    // 1. Lauf: Fenster öffnen, Schieber ziehen
    let mut child = start_eq(&skin, &session, std::slice::from_ref(&wav), &log);
    let main = wait_win(&mut child, "JAM|Player");
    std::thread::sleep(Duration::from_millis(400));
    assert!(
        find_titled(&conn, root, "Equalizer").is_none(),
        "anfangs zu"
    );
    let (wx, wy) = origin(&conn, main, root);
    let (bx, by, bw, bh) = testskin::EQ_BUTTON;
    let (cx, cy) = (
        (wx as i32 + bx + bw / 2) as i16,
        (wy as i32 + by + bh / 2) as i16,
    );
    fake(&conn, root, "move", cx, cy);
    fake(&conn, root, "down", cx, cy);
    fake(&conn, root, "up", cx, cy);
    let eq = wait_win(&mut child, "Equalizer");
    let (ex, ey) = origin(&conn, eq, root);
    assert_eq!(
        (ex, ey),
        (wx, wy + testskin::SIZE.1 as i16),
        "unter dem Hauptfenster"
    );
    wait_until("Kurve in Ruhe", &|| curve(eq).contains(&red));
    let idle = curve(eq);
    // Schieber Band 1: von der Mitte nach oben ziehen
    let (sx, sy, sw, sh) = testskin::EQ_BAND1;
    let x = ex + (sx + sw / 2) as i16;
    let mid = ey + (sy + sh / 2) as i16;
    fake(&conn, root, "move", x, mid);
    fake(&conn, root, "down", x, mid);
    for dy in [5, 10, 15, 20, 25] {
        fake(&conn, root, "move", x, mid - dy);
    }
    fake(&conn, root, "up", x, mid - 25);
    wait_until("Kurve ändert sich", &|| curve(eq) != idle);
    std::thread::sleep(Duration::from_millis(300));
    let changed = curve(eq);
    exit(&mut child, main);
    let st = jam_session::state::SessionState::load(&session)
        .unwrap()
        .unwrap();
    assert!(st.equalizer_window, "offenes Fenster gespeichert");
    assert!(st.dsp.eq.enabled);
    assert!(st.dsp.eq.gains_db[1] > 10.0, "{:?}", st.dsp.eq.gains_db);

    // 2. Lauf: Fenster wieder offen, gleiche Kurve
    let mut child = start_eq(&skin, &session, &[], &log);
    let main = wait_win(&mut child, "JAM|Player");
    let eq = wait_win(&mut child, "Equalizer");
    wait_until("Kurve wiederhergestellt", &|| curve(eq) == changed);
    exit(&mut child, main);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Lage und Größe eines Fensters (Bildschirm).
fn geometry(conn: &RustConnection, win: Window, root: Window) -> (i32, i32, u32, u32) {
    let (x, y) = origin(conn, win, root);
    let g = conn.get_geometry(win).unwrap().reply().unwrap();
    (
        i32::from(x),
        i32::from(y),
        u32::from(g.width),
        u32::from(g.height),
    )
}

/// Ziehen mit der Maus von (x, y) um (dx, dy) in Schritten (Bildschirm).
fn drag_by(conn: &RustConnection, root: Window, (x, y): (i32, i32), (dx, dy): (i32, i32)) {
    let p = |x: i32, y: i32| (x as i16, y as i16);
    let (sx, sy) = p(x, y);
    fake(conn, root, "move", sx, sy);
    fake(conn, root, "down", sx, sy);
    for k in 1..=5 {
        let (mx, my) = p(x + dx * k / 5, y + dy * k / 5);
        fake(conn, root, "move", mx, my);
    }
    let (ex, ey) = p(x + dx, y + dy);
    fake(conn, root, "up", ex, ey);
    std::thread::sleep(Duration::from_millis(200));
}

/// U6 (`ui-window.md` v0.2): Größe per Ziehen am unteren Rand (Breite fest), Ablösen der
/// eingebetteten Playlist durch Ziehen, Einrasten rechts am Hauptfenster, gemeinsames
/// Verschieben, Wiederherstellen nach Neustart; BUG-083: Einrasten unten (Andockseite) dockt
/// wieder an.
#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn window_resize_detach_snap_restore() {
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("test-gui: kein DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-u6-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let skin = dir.join("fenster.acs5");
    std::fs::write(&skin, testskin::acs5_window()).unwrap();
    let wav = dir.join("still.wav");
    silent_wav(&wav, 30);
    let session = dir.join("sitzung.json");
    let log = dir.join("stderr.txt");
    let stderr = || std::fs::read_to_string(&log).unwrap_or_default();
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let wait_win = |child: &mut Kill, prefix: &str| -> Window {
        let start = Instant::now();
        loop {
            if let Some(w) = find_titled(&conn, root, prefix) {
                return w;
            }
            assert!(
                child.0.try_wait().unwrap().is_none(),
                "jamplayer vorzeitig beendet:\n{}",
                stderr()
            );
            assert!(
                start.elapsed() < TIMEOUT,
                "kein Fenster „{prefix}“\n{}",
                stderr()
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    let wait_geom = |win: Window, what: &str, f: &dyn Fn((i32, i32, u32, u32)) -> bool| {
        let t = Instant::now();
        loop {
            let g = geometry(&conn, win, root);
            if f(g) {
                return g;
            }
            assert!(t.elapsed() < TIMEOUT, "{what}: {g:?}\n{}", stderr());
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    let (w0, h0) = testskin::WINDOW_SIZE;
    let top = testskin::WINDOW_TOP;

    // 1. Lauf
    let mut child = start_eq(&skin, &session, std::slice::from_ref(&wav), &log);
    let main = wait_win(&mut child, "JAM|Player");
    std::thread::sleep(Duration::from_millis(400));
    let (mx, my, mw, mh) = wait_geom(main, "Anfangsgröße", &|g| (g.2, g.3) == (w0, h0));
    assert_eq!((mw, mh), (w0, h0));
    // Größe: 3 px über dem unteren Rand um +20 nach unten ziehen → Höhe +20, Breite gleich
    drag_by(&conn, root, (mx + 60, my + h0 as i32 - 3), (0, 20));
    let (mx, my, _, mh) = wait_geom(main, "Höhe +20", &|g| g.3 == h0 + 20 && g.2 == w0);
    // rechter Rand (Breite fest) verschiebt das Fenster
    drag_by(&conn, root, (mx + w0 as i32 - 2, my + 20), (10, 0));
    let (mx, my, _, _) = wait_geom(main, "rechter Rand verschiebt", &|g| g.0 == mx + 10);
    // Ablösen: Ziehen an der freien Fläche der Playlist um (+150, +30)
    drag_by(&conn, root, (mx + 30, my + top + 20), (150, 30));
    let pl = wait_win(&mut child, "Playlist");
    let (_, _, _, mh2) = wait_geom(main, "Hauptfenster ohne Playlist", &|g| g.3 == top as u32);
    assert_eq!(mh2, top as u32);
    let (px, py, pw, ph) = geometry(&conn, pl, root);
    assert_eq!(
        (px, py),
        (mx + 150, my + top + 30),
        "abgelöst und verschoben"
    );
    assert_eq!((pw, ph), (w0, mh - top as u32));
    // Einrasten: so ziehen, dass die Playlist 5 px rechts neben dem Hauptfenster steht, 20 px
    // tiefer (unten wäre die Andockseite, BUG-083; oben rastete sie am Bildschirmrand ein)
    let target = (mx + w0 as i32 + 5, my + 20);
    drag_by(
        &conn,
        root,
        (px + 30, py + 20),
        (target.0 - px, target.1 - py),
    );
    let (px, py, _, _) = wait_geom(pl, "eingerastet", &|g| {
        g.0 == mx + w0 as i32 && g.1 == my + 20
    });
    // gemeinsames Verschieben: Hauptfenster an freier Fläche um (+40, +25)
    drag_by(&conn, root, (mx + 5, my + 40), (40, 25));
    let (mx2, my2, _, _) = wait_geom(main, "Hauptfenster verschoben", &|g| g.0 == mx + 40);
    assert_eq!(my2, my + 25);
    wait_geom(pl, "Playlist geht mit", &|g| {
        (g.0, g.1) == (px + 40, py + 25)
    });
    // Beenden über den Knopf
    let exit = |child: &mut Kill, x: i32, y: i32| {
        fake(&conn, root, "move", (x + 70) as i16, (y + 20) as i16);
        fake(&conn, root, "down", (x + 70) as i16, (y + 20) as i16);
        fake(&conn, root, "up", (x + 70) as i16, (y + 20) as i16);
        let t = Instant::now();
        let status = loop {
            if let Some(s) = child.0.try_wait().unwrap() {
                break s;
            }
            assert!(t.elapsed() < TIMEOUT, "nicht beendet:\n{}", stderr());
            std::thread::sleep(Duration::from_millis(100));
        };
        assert!(status.success(), "{status:?}\n{}", stderr());
    };
    exit(&mut child, mx2, my2);
    let st = jam_session::state::SessionState::load(&session)
        .unwrap()
        .unwrap();
    assert!(st.windows.playlist_detached, "{:?}", st.windows);
    let pg = st.windows.playlist.unwrap();
    assert_eq!((pg.x, pg.y), (px + 40, py + 25));
    let m = st.windows.main.unwrap();
    assert_eq!((m.x, m.y, m.h), (mx2, my2, top as u32));

    // 2. Lauf: gleiche Lagen, Playlist abgelöst
    let mut child = start_eq(&skin, &session, &[], &log);
    let main = wait_win(&mut child, "JAM|Player");
    let pl = wait_win(&mut child, "Playlist");
    wait_geom(main, "Hauptfenster wiederhergestellt", &|g| {
        (g.0, g.1, g.3) == (mx2, my2, top as u32)
    });
    wait_geom(pl, "Playlist wiederhergestellt", &|g| {
        (g.0, g.1, g.2, g.3) == (pg.x, pg.y, pg.w, pg.h)
    });
    // BUG-083: unter das Hauptfenster ziehen (5 px Abstand) → wieder angedockt
    drag_by(
        &conn,
        root,
        (pg.x + 30, pg.y + 20),
        (mx2 + 2 - pg.x, my2 + top + 5 - pg.y),
    );
    // Hauptfenster in der Anfangsgröße mit Playlist (wie Andocken über das Menü, Rückfrage 183)
    wait_geom(main, "wieder angedockt", &|g| g.3 == h0);
    let t = Instant::now();
    while find_titled(&conn, root, "Playlist").is_some() {
        assert!(
            t.elapsed() < TIMEOUT,
            "Fenster „Playlist“ bleibt\n{}",
            stderr()
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    exit(&mut child, mx2, my2);
    let _ = std::fs::remove_dir_all(&dir);
}

/// U7 (Freigabe 0.3.0): Smoke-Test über die Neuerungen der Testversion 0.3 in einem Lauf mit
/// dem eigenen Equalizer-Testskin: Spektrum beim Testton, Hauptmenü am Menüknopf öffnen und
/// per Klick daneben schließen, Equalizer-Fenster über den Knopf öffnen (Kurve sichtbar),
/// Beenden über den Knopf mit Exit-Code 0, ohne Skriptfehler und Panik; die Sitzung merkt sich
/// das offene Equalizer-Fenster.
#[test]
#[ignore = "braucht einen X-Server (make smoke / make test-gui starten Xvfb)"]
fn smoke_menu_equalizer_spectrum() {
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("smoke: kein DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-smoke3-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let skin = dir.join("eq.acs5");
    std::fs::write(&skin, testskin::acs5_equalizer()).unwrap();
    let tone = dir.join("ton.wav");
    tone_wav(&tone, 30, 1000.0, 0.5);
    let session = dir.join("sitzung.json");
    let log = dir.join("stderr.txt");
    let stderr = || std::fs::read_to_string(&log).unwrap_or_default();
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let mut child = start_eq(&skin, &session, std::slice::from_ref(&tone), &log);
    let start = Instant::now();
    let wait_win = |child: &mut Kill, prefix: &str| -> Window {
        loop {
            if let Some(w) = find_titled(&conn, root, prefix) {
                return w;
            }
            assert!(
                child.0.try_wait().unwrap().is_none(),
                "jamplayer vorzeitig beendet:\n{}",
                stderr()
            );
            assert!(
                start.elapsed() < TIMEOUT,
                "kein Fenster „{prefix}“\n{}",
                stderr()
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    let wait_until = |what: &str, f: &dyn Fn() -> bool| {
        let t = Instant::now();
        while !f() {
            assert!(t.elapsed() < TIMEOUT, "{what}\n{}", stderr());
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    let main = wait_win(&mut child, "JAM|Player");
    std::thread::sleep(Duration::from_millis(400));
    let (wx, wy) = origin(&conn, main, root);
    let click = |x: i16, y: i16| {
        fake(&conn, root, "move", wx + x, wy + y);
        fake(&conn, root, "down", wx + x, wy + y);
        fake(&conn, root, "up", wx + x, wy + y);
    };
    // Spektrum: Säule 1 beim 1-kHz-Ton
    let (sx, sy, _, sh) = testskin::SPECTRUM;
    let bar = {
        let c = testskin::SPECTRUM_COLOR;
        [c[0], c[1], c[2]]
    };
    let spectrum_bar = || win_pixel(&conn, main, (sx + 6) as i16, (sy + sh - 1) as i16) == bar;
    wait_until("Spektrum beim Testton", &spectrum_bar);
    // Hauptmenü am Knopf `MenuBtn` (60, 34, 20, 14): Menü bei (60, 48)
    let bgr = |c: [u8; 4]| u32::from(c[2]) << 16 | u32::from(c[1]) << 8 | u32::from(c[0]);
    let border = bgr(testskin::MENU_BORDER1);
    let menu_at = || root_shot(&conn, root, (wx + 60, wy + 48, 1, 1))[0];
    click(70, 41);
    wait_until("Hauptmenü offen", &|| menu_at() == border);
    click(5, 20);
    wait_until("Hauptmenü zu", &|| menu_at() != border);
    // Equalizer-Fenster über den Knopf (vorher die Maus neu bewegen, wie im Menütest)
    std::thread::sleep(Duration::from_millis(300));
    fake(&conn, root, "move", wx + 1, wy + 20);
    let (bx, by, bw, bh) = testskin::EQ_BUTTON;
    click((bx + bw / 2) as i16, (by + bh / 2) as i16);
    let eq = wait_win(&mut child, "Equalizer");
    let red = {
        let c = testskin::EQ_CURVE_COLOR;
        [c[0], c[1], c[2]]
    };
    wait_until("Equalizer-Kurve", &|| {
        win_shot(&conn, eq, testskin::EQ_CURVE).contains(&red)
    });
    wait_until("Spektrum nach dem Equalizer", &spectrum_bar);
    // Beenden
    click(70, 20);
    let status = loop {
        if let Some(s) = child.0.try_wait().unwrap() {
            break s;
        }
        assert!(
            start.elapsed() < TIMEOUT * 2,
            "nicht beendet:\n{}",
            stderr()
        );
        std::thread::sleep(Duration::from_millis(100));
    };
    let err = stderr();
    assert!(status.success(), "Exit-Code {status:?}:\n{err}");
    assert!(!err.contains("Skriptfehler"), "{err}");
    assert!(!err.contains("panicked"), "{err}");
    let st = jam_session::state::SessionState::load(&session)
        .unwrap()
        .unwrap();
    assert!(st.equalizer_window, "offenes Equalizer-Fenster gespeichert");
    eprintln!("smoke: Menü, Equalizer, Spektrum, Beenden ok");
    let _ = std::fs::remove_dir_all(&dir);
}

const XK_F4: u32 = 0xffc1;

/// Taste drücken und loslassen.
fn tap(conn: &RustConnection, root: Window, keysym: u32) {
    fake_key(conn, root, keysym, true);
    fake_key(conn, root, keysym, false);
    std::thread::sleep(Duration::from_millis(60));
}

/// V2 (`ui-fileinfo.md` v0.1): F4 öffnet das Dateiinfo-Fenster zum laufenden Eintrag; Titel
/// eintippen, Strg+S speichert in die Datei; Escape schließt; die Playlist (gespeicherte
/// Sitzung) zeigt den neuen Titel.
#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn fileinfo_f4_edit_save() {
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("test-gui: kein DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-v2-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let skin = dir.join("liste.acs5");
    std::fs::write(&skin, testskin::acs5_playlist()).unwrap();
    let files: Vec<_> = (1..=2)
        .map(|n| {
            let p = dir.join(format!("{n}.wav"));
            silent_wav(&p, 30);
            p
        })
        .collect();
    let session = dir.join("sitzung.json");
    let log = dir.join("stderr.txt");
    let child = Command::new(env!("CARGO_BIN_EXE_jamplayer"))
        .arg("--new-instance")
        .arg("--session")
        .arg(&session)
        .arg("--skin")
        .arg(&skin)
        .args(&files)
        .stderr(std::fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    let mut child = Kill(child);
    let stderr = || std::fs::read_to_string(&log).unwrap_or_default();
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let start = Instant::now();
    let win = loop {
        if let Some(w) = find_window(&conn, root) {
            break w;
        }
        assert!(
            child.0.try_wait().unwrap().is_none(),
            "jamplayer vorzeitig beendet:\n{}",
            stderr()
        );
        assert!(start.elapsed() < TIMEOUT, "kein Fenster erschienen");
        std::thread::sleep(Duration::from_millis(100));
    };
    std::thread::sleep(Duration::from_millis(800));
    conn.set_input_focus(xproto::InputFocus::PARENT, win, x11rb::CURRENT_TIME)
        .unwrap();
    conn.flush().unwrap();
    tap(&conn, root, XK_F4);
    let t = Instant::now();
    let info = loop {
        if let Some(w) = find_titled(&conn, root, "Dateiinfo") {
            break w;
        }
        assert!(
            t.elapsed() < TIMEOUT,
            "kein Dateiinfo-Fenster\n{}",
            stderr()
        );
        std::thread::sleep(Duration::from_millis(100));
    };
    let (_, _, w, h) = geometry(&conn, info, root);
    assert_eq!((w, h), (600, 450));
    std::thread::sleep(Duration::from_millis(300));
    conn.set_input_focus(xproto::InputFocus::PARENT, info, x11rb::CURRENT_TIME)
        .unwrap();
    conn.flush().unwrap();
    std::thread::sleep(Duration::from_millis(200));
    // Fokus im Feld „Titel“ (leer): „neu“ tippen, Strg+S
    for k in [0x6e, 0x65, 0x75] {
        tap(&conn, root, k);
    }
    fake_key(&conn, root, XK_CONTROL_L, true);
    tap(&conn, root, 0x73);
    fake_key(&conn, root, XK_CONTROL_L, false);
    let t = Instant::now();
    loop {
        let title = jam_tags::fileinfo::read(&files[0])
            .map(|i| i.tags.title)
            .unwrap_or_default();
        if title == "neu" {
            break;
        }
        assert!(
            t.elapsed() < TIMEOUT,
            "Titel nicht gespeichert: {title:?}\n{}",
            stderr()
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    // V2b (Rückfrage 198): neue Änderung, Escape fragt nach („Änderungen speichern?“), das
    // Fenster bleibt; „n“ = Nein verwirft und schließt
    tap(&conn, root, 0x78);
    std::thread::sleep(Duration::from_millis(200));
    tap(&conn, root, XK_ESCAPE);
    std::thread::sleep(Duration::from_millis(600));
    assert!(
        find_titled(&conn, root, "Dateiinfo").is_some(),
        "Rückfrage statt Schließen"
    );
    tap(&conn, root, 0x6e);
    let t = Instant::now();
    while find_titled(&conn, root, "Dateiinfo").is_some() {
        assert!(t.elapsed() < TIMEOUT, "Dateiinfo nicht geschlossen");
        std::thread::sleep(Duration::from_millis(100));
    }
    // Beenden über den Knopf; die Sitzung trägt den neuen Titel
    let (wx, wy) = origin(&conn, win, root);
    fake(&conn, root, "move", wx + 70, wy + 20);
    fake(&conn, root, "down", wx + 70, wy + 20);
    fake(&conn, root, "up", wx + 70, wy + 20);
    let status = loop {
        if let Some(s) = child.0.try_wait().unwrap() {
            break s;
        }
        assert!(
            start.elapsed() < TIMEOUT * 2,
            "nicht beendet:\n{}",
            stderr()
        );
        std::thread::sleep(Duration::from_millis(100));
    };
    assert!(status.success(), "{status:?}\n{}", stderr());
    let json = jam_session::state::SessionState::load(&session)
        .unwrap()
        .unwrap()
        .to_json();
    assert!(json.contains("\"neu\""), "{json}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// V3 (`skin-forms.md` §2, §3): Die Infobox (gespeichert offen) öffnet mittig auf dem
/// Bildschirm und zeigt den Titel des laufenden Eintrags; die Schnellinfo erscheint nach dem
/// Verweilen über einem Playlist-Eintrag neben der Maus und verschwindet beim Wegbewegen.
#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn infobox_and_quick_info() {
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("test-gui: kein DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-v3-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("lieder")).unwrap();
    let skin = dir.join("formulare.acs5");
    std::fs::write(&skin, testskin::acs5_forms()).unwrap();
    let files: Vec<_> = (1..=5)
        .map(|n| {
            let p = dir.join(format!("lieder/{n}.wav"));
            silent_wav(&p, 30);
            let info = jam_tags::fileinfo::read(&p).unwrap();
            let fields = jam_tags::fileinfo::TagFields {
                title: format!("Titel {n}"),
                ..info.tags
            };
            jam_tags::fileinfo::write_tags(&p, info.stamp, &fields).unwrap();
            p
        })
        .collect();
    let session = dir.join("sitzung.json");
    let mut st = jam_session::state::SessionState::default();
    st.windows.infobox_open = true;
    st.save(&session).unwrap();
    let log = dir.join("stderr.txt");
    let child = Command::new(env!("CARGO_BIN_EXE_jamplayer"))
        .arg("--new-instance")
        .arg("--session")
        .arg(&session)
        .arg("--skin")
        .arg(&skin)
        .args(&files)
        .stderr(std::fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    let mut child = Kill(child);
    let stderr = || std::fs::read_to_string(&log).unwrap_or_default();
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let scr = &conn.setup().roots[screen];
    let (root, sw, sh) = (scr.root, scr.width_in_pixels, scr.height_in_pixels);
    let mut wait_titled = |prefix: &str| {
        let t = Instant::now();
        loop {
            if let Some(w) = find_titled(&conn, root, prefix) {
                return w;
            }
            assert!(
                child.0.try_wait().unwrap().is_none(),
                "jamplayer vorzeitig beendet:\n{}",
                stderr()
            );
            assert!(
                t.elapsed() < TIMEOUT,
                "kein Fenster „{prefix}“\n{}",
                stderr()
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    let win = wait_titled("JAM|Player");
    let ib = wait_titled("Infobox");
    // mittig auf dem Bildschirm, in Formulargröße
    let (iw, ih) = testskin::INFOBOX_SIZE;
    let (x, y, w, h) = geometry(&conn, ib, root);
    assert_eq!((w, h), (iw, ih));
    assert_eq!(
        (x, y),
        (
            (i32::from(sw) - iw as i32) / 2,
            (i32::from(sh) - ih as i32) / 2
        )
    );
    // Titel des laufenden Eintrags (weiße Schrift auf dem Hintergrund der Infobox)
    let t = Instant::now();
    loop {
        let shot = win_shot(&conn, ib, testskin::INFOBOX_TITLE);
        if shot.iter().any(|p| p.iter().all(|&c| c > 200)) {
            break;
        }
        assert!(
            t.elapsed() < TIMEOUT,
            "kein Titel in der Infobox\n{}",
            stderr()
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    // Schnellinfo: Verweilen über Eintrag 3 (Kopf 50…74, Eintrag k ab 75 + 32 k)
    let (wx, wy) = origin(&conn, win, root);
    let (mx, my) = (wx + 50, wy + 75 + 32 * 2 + 16);
    fake(&conn, root, "move", mx - 1, my);
    fake(&conn, root, "move", mx, my);
    let qfi = wait_titled("Schnellinfo");
    let (qx, qy, qw, qh) = geometry(&conn, qfi, root);
    assert_eq!((qw, qh), testskin::QFI_SIZE);
    assert!(
        (i32::from(mx)..i32::from(mx) + 40).contains(&qx)
            && (i32::from(my)..i32::from(my) + 40).contains(&qy),
        "neben der Maus: ({qx}, {qy}) zu ({mx}, {my})"
    );
    let bg = testskin::QFI_BG;
    let t = Instant::now();
    while !win_shot(&conn, qfi, (100, 30, 4, 4))
        .iter()
        .all(|p| *p == [bg[0], bg[1], bg[2]])
    {
        assert!(t.elapsed() < TIMEOUT, "Schnellinfo nicht gezeichnet");
        std::thread::sleep(Duration::from_millis(100));
    }
    // Wegbewegen (obere Fläche ohne Playlist): verschwindet
    fake(&conn, root, "move", wx + 5, wy + 5);
    let t = Instant::now();
    while find_titled(&conn, root, "Schnellinfo").is_some() {
        assert!(t.elapsed() < TIMEOUT, "Schnellinfo bleibt\n{}", stderr());
        std::thread::sleep(Duration::from_millis(100));
    }
    // Schließen; die Infobox bleibt als offen gespeichert
    let (wx, wy) = origin(&conn, win, root);
    fake(&conn, root, "move", wx + 70, wy + 20);
    fake(&conn, root, "down", wx + 70, wy + 20);
    fake(&conn, root, "up", wx + 70, wy + 20);
    let t = Instant::now();
    let status = loop {
        if let Some(s) = child.0.try_wait().unwrap() {
            break s;
        }
        assert!(t.elapsed() < TIMEOUT, "nicht beendet:\n{}", stderr());
        std::thread::sleep(Duration::from_millis(100));
    };
    assert!(status.success(), "{status:?}\n{}", stderr());
    let st = jam_session::state::SessionState::load(&session)
        .unwrap()
        .unwrap();
    assert!(st.windows.infobox_open);
    assert_eq!(st.windows.infobox.map(|g| (g.x, g.y)), Some((x, y)));
    let _ = std::fs::remove_dir_all(&dir);
}

/// V4 (`skin-list-controls.md` §3.8, `skin-visual.md` §9): Klick ins Suchfeld und Tippen
/// („riv“) filtert die Playlist auf „Quiet River“ und „Night Drive“ (Zeilen darunter leer),
/// Escape zeigt wieder alle; die Wellenform zeigt beim Testton einen Ausschlag.
#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn quick_search_and_waveform() {
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("test-gui: kein DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-v4-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("lieder")).unwrap();
    let skin = dir.join("suche.acs5");
    std::fs::write(&skin, testskin::acs5_search()).unwrap();
    let titles = [
        "Morning Light",
        "Quiet River",
        "Night Drive",
        "Open Road",
        "Last Call",
    ];
    let files: Vec<_> = titles
        .iter()
        .enumerate()
        .map(|(n, title)| {
            let p = dir.join(format!("lieder/{}.wav", n + 1));
            tone_wav(&p, 30, 1000.0, 0.8);
            let info = jam_tags::fileinfo::read(&p).unwrap();
            let fields = jam_tags::fileinfo::TagFields {
                title: (*title).to_owned(),
                ..info.tags
            };
            jam_tags::fileinfo::write_tags(&p, info.stamp, &fields).unwrap();
            p
        })
        .collect();
    let log = dir.join("stderr.txt");
    let child = Command::new(env!("CARGO_BIN_EXE_jamplayer"))
        .arg("--new-instance")
        .arg("--session")
        .arg(dir.join("sitzung.json"))
        .arg("--skin")
        .arg(&skin)
        .args(&files)
        .stderr(std::fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    let mut child = Kill(child);
    let stderr = || std::fs::read_to_string(&log).unwrap_or_default();
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let t = Instant::now();
    let win = loop {
        if let Some(w) = find_titled(&conn, root, "JAM|Player") {
            break w;
        }
        assert!(
            child.0.try_wait().unwrap().is_none(),
            "jamplayer vorzeitig beendet:\n{}",
            stderr()
        );
        assert!(t.elapsed() < TIMEOUT, "kein Fenster\n{}", stderr());
        std::thread::sleep(Duration::from_millis(100));
    };
    // Wellenform (Fenster: Playlist-Formular ab y 50): grüne Linie über viele Zeilen
    let (x, y, w, h) = testskin::WAVE;
    let green = {
        let c = testskin::WAVE_COLOR;
        [c[0], c[1], c[2]]
    };
    let t = Instant::now();
    loop {
        let shot = win_shot(&conn, win, (x, 50 + y, w, h));
        let rows = (0..h as usize)
            .filter(|&r| (0..w as usize).any(|c| shot.get(r * w as usize + c) == Some(&green)))
            .count();
        if rows >= 10 {
            break;
        }
        assert!(
            t.elapsed() < TIMEOUT,
            "keine Wellenform ({rows} Zeilen)\n{}",
            stderr()
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    // weiße Schrift in den Zeilen der Einträge 3…5 (y 139…200) bzw. 1…2 (y 75…139)
    let white = |r: (i32, i32, i32, i32)| {
        win_shot(&conn, win, r)
            .iter()
            .any(|p| p.iter().all(|&c| c > 200))
    };
    let lower = (0, 139, 105, 61);
    let upper = (0, 75, 105, 64);
    let wait = |want: bool, what: &str| {
        let t = Instant::now();
        while white(lower) != want {
            assert!(t.elapsed() < TIMEOUT, "{what}\n{}", stderr());
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    wait(true, "Einträge 3–5 nicht gezeichnet");
    // Tastatur an das Fenster
    conn.set_input_focus(xproto::InputFocus::PARENT, win, x11rb::CURRENT_TIME)
        .unwrap();
    conn.flush().unwrap();
    let (wx, wy) = origin(&conn, win, root);
    let (sx, sy, _, sh) = testskin::SEARCH_EDIT;
    let (cx, cy) = (wx + (sx + 20) as i16, wy + (50 + sy + sh / 2) as i16);
    fake(&conn, root, "move", cx, cy);
    fake(&conn, root, "down", cx, cy);
    fake(&conn, root, "up", cx, cy);
    std::thread::sleep(Duration::from_millis(200));
    for k in [0x72, 0x69, 0x76] {
        tap(&conn, root, k);
    }
    wait(false, "Tippen filtert nicht");
    assert!(white(upper), "Treffer fehlen");
    // Escape: wieder alle
    tap(&conn, root, 0xff1b);
    wait(true, "Escape stellt nicht wieder her");
    // Beenden über `Exit`
    fake(&conn, root, "move", wx + 70, wy + 20);
    fake(&conn, root, "down", wx + 70, wy + 20);
    fake(&conn, root, "up", wx + 70, wy + 20);
    let t = Instant::now();
    let status = loop {
        if let Some(s) = child.0.try_wait().unwrap() {
            break s;
        }
        assert!(t.elapsed() < TIMEOUT, "nicht beendet:\n{}", stderr());
        std::thread::sleep(Duration::from_millis(100));
    };
    let err = stderr();
    assert!(status.success(), "{status:?}\n{err}");
    assert!(!err.contains("Skriptfehler"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Warten, bis sich ein Pixel des Bildschirms ändert.
fn wait_pixel_change(
    conn: &RustConnection,
    root: Window,
    (x, y): (i16, i16),
    before: u32,
    what: &str,
    log: &dyn Fn() -> String,
) {
    let t = Instant::now();
    while root_shot(conn, root, (x, y, 1, 1))[0] == before {
        assert!(t.elapsed() < TIMEOUT, "{what}\n{}", log());
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// V5: Dialog „Einstellungen“ unter Xvfb. Strg+P öffnet ihn; Seite „Oberfläche“, Sprache
/// in der Aufklappliste wählen (R6: Klick öffnet, Klick auf „English“), „Schließen“; das Kontextmenü der Playlist ist danach englisch
/// (Bildvergleich wie in U3). Erneut öffnen und den Skin wechseln: das Hauptfenster bekommt die
/// Größe des anderen Skins. Sprache und Skin stehen danach in `settings.json` bzw. der Sitzung.
#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn settings_language_and_skin() {
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("test-gui: kein DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-v5-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let skins = dir.join("data/jamplayer/skins");
    std::fs::create_dir_all(&skins).unwrap();
    std::fs::create_dir_all(dir.join("lieder")).unwrap();
    // A = Playlist-Skin (startet), B = kleiner Testskin
    let skin = skins.join("A.acs5");
    std::fs::write(&skin, testskin::acs5_playlist()).unwrap();
    std::fs::write(skins.join("B.acs5"), testskin::acs5()).unwrap();
    let files: Vec<_> = (1..=5)
        .map(|n| {
            let p = dir.join(format!("lieder/{n}.wav"));
            silent_wav(&p, 30);
            p
        })
        .collect();
    let session = dir.join("conf/sitzung.json");
    let log = dir.join("stderr.txt");
    let child = Command::new(env!("CARGO_BIN_EXE_jamplayer"))
        .env("XDG_DATA_HOME", dir.join("data"))
        // H5d: Skins auch aus $XDG_CONFIG_HOME/jamplayer/skins – leer halten
        .env("XDG_CONFIG_HOME", dir.join("config"))
        .env("LANG", "de_DE.UTF-8")
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES")
        .arg("--new-instance")
        .arg("--session")
        .arg(&session)
        .arg("--skin")
        .arg(&skin)
        .args(&files)
        .stderr(std::fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    let mut child = Kill(child);
    let stderr = || std::fs::read_to_string(&log).unwrap_or_default();
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let t = Instant::now();
    let win = loop {
        if let Some(w) = find_window(&conn, root) {
            break w;
        }
        assert!(
            child.0.try_wait().unwrap().is_none(),
            "jamplayer vorzeitig beendet:\n{}",
            stderr()
        );
        assert!(t.elapsed() < TIMEOUT, "kein Fenster erschienen");
        std::thread::sleep(Duration::from_millis(100));
    };
    std::thread::sleep(Duration::from_millis(500));
    let (wx, wy) = origin(&conn, win, root);
    let (_, _, w0, h0) = geometry(&conn, win, root);
    // Strg+P im Hauptfenster
    let open_dialog = |prefix: &str| {
        conn.set_input_focus(xproto::InputFocus::PARENT, win, x11rb::CURRENT_TIME)
            .unwrap();
        conn.flush().unwrap();
        std::thread::sleep(Duration::from_millis(100));
        fake_key(&conn, root, XK_CONTROL_L, true);
        tap(&conn, root, 0x70);
        fake_key(&conn, root, XK_CONTROL_L, false);
        let t = Instant::now();
        loop {
            if let Some(d) = find_titled(&conn, root, prefix) {
                std::thread::sleep(Duration::from_millis(300));
                return d;
            }
            assert!(
                t.elapsed() < TIMEOUT,
                "kein Dialog „{prefix}“\n{}",
                stderr()
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    let click = |x: i16, y: i16| {
        fake(&conn, root, "move", x, y);
        fake(&conn, root, "down", x, y);
        fake(&conn, root, "up", x, y);
        std::thread::sleep(Duration::from_millis(150));
    };
    // Maße wie apps/jamplayer/src/settingswin.rs (Fenster 580 × 450)
    let page_interface = (78, 93);
    // R6: Aufklapplisten – Feld (öffnet), darunter je Wert 20 px ab Feldunterkante + 1
    let lang_field = (450, 91);
    let lang_en = (450, 133);
    let skin_field = (450, 61);
    let skin_b = (450, 103);
    let close = (520, 431);
    let dlg = open_dialog("Einstellungen");
    let (dx, dy) = origin(&conn, dlg, root);
    let at = |(x, y): (i16, i16)| (dx + x, dy + y);
    let (px, py) = at(page_interface);
    let before = root_shot(&conn, root, (px, py, 1, 1))[0];
    click(px, py);
    wait_pixel_change(&conn, root, (px, py), before, "Seite „Oberfläche“", &stderr);
    let (lx, ly) = at(lang_field);
    click(lx, ly);
    let (ex, ey) = at(lang_en);
    click(ex, ey);
    let (cx, cy) = at(close);
    click(cx, cy);
    let t = Instant::now();
    while find_titled(&conn, root, "Einstellungen").is_some()
        || find_titled(&conn, root, "Settings").is_some()
    {
        assert!(
            t.elapsed() < TIMEOUT,
            "Dialog nicht geschlossen\n{}",
            stderr()
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    // Kontextmenü englisch (Rechtsklick auf Eintrag 3)
    std::thread::sleep(Duration::from_millis(300));
    let (mx, my) = (wx + 50, wy + 155);
    fake(&conn, root, "move", mx + 1, my);
    fake(&conn, root, "move", mx, my);
    fake_right(&conn, root, mx, my, true);
    fake_right(&conn, root, mx, my, false);
    let want = expected_context_menu_in(true);
    let (w, h) = (want.width() as u16, want.height() as u16);
    let frame: Vec<u32> = want.to_frame().iter().map(|p| p & 0xFF_FFFF).collect();
    let t = Instant::now();
    loop {
        let shot = root_shot(&conn, root, (mx, my, w, h));
        let diff = shot.iter().zip(&frame).filter(|(a, b)| a != b).count();
        if diff == 0 {
            break;
        }
        assert!(
            t.elapsed() < TIMEOUT,
            "englisches Kontextmenü: {diff} von {} Pixeln abweichend\n{}",
            frame.len(),
            stderr()
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    fake_key(&conn, root, XK_ESCAPE, true);
    fake_key(&conn, root, XK_ESCAPE, false);
    std::thread::sleep(Duration::from_millis(300));
    // Skin wechseln: Dialog (jetzt „Settings“), Seite „Interface“, Skin weiter
    let dlg = open_dialog("Settings");
    let (dx, dy) = origin(&conn, dlg, root);
    let at = |(x, y): (i16, i16)| (dx + x, dy + y);
    let (px, py) = at(page_interface);
    let before = root_shot(&conn, root, (px, py, 1, 1))[0];
    click(px, py);
    wait_pixel_change(&conn, root, (px, py), before, "page Interface", &stderr);
    let (sx, sy) = at(skin_field);
    click(sx, sy);
    let (bx, by) = at(skin_b);
    click(bx, by);
    let t = Instant::now();
    loop {
        let (_, _, w1, h1) = geometry(&conn, win, root);
        if (w1, h1) == testskin::SIZE {
            break;
        }
        assert!(
            t.elapsed() < TIMEOUT,
            "Skin nicht gewechselt: {w1}×{h1} (vorher {w0}×{h0})\n{}",
            stderr()
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    let settings = std::fs::read_to_string(dir.join("conf/settings.json")).unwrap();
    assert!(settings.contains("\"language\": \"en\""), "{settings}");
    // Dialog schließen, Ende (Einstellungen sind schon geschrieben)
    let (cx, cy) = at(close);
    click(cx, cy);
    drop(child);
    let _ = std::fs::remove_dir_all(&dir);
}

/// V7 (Freigabe 0.4.0): Smoke-Test der neuen Fenster unter Xvfb mit dem Formular-Testskin:
/// Infobox (gespeichert offen) erscheint; F4 öffnet die Dateiinfo, Escape schließt sie;
/// Strg+P öffnet die Einstellungen, Sprache auf Englisch, Schließen (settings.json); danach
/// heißt die Dateiinfo „File info“. Beenden über den Knopf: Exit-Code 0, keine Skriptfehler,
/// Infobox als offen gespeichert.
#[test]
#[ignore = "braucht einen X-Server (make smoke / make test-gui starten Xvfb)"]
fn smoke_settings_fileinfo_infobox() {
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("smoke: kein DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-smoke4-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("lieder")).unwrap();
    let skin = dir.join("formulare.acs5");
    std::fs::write(&skin, testskin::acs5_forms()).unwrap();
    let files: Vec<_> = (1..=3)
        .map(|n| {
            let p = dir.join(format!("lieder/{n}.wav"));
            silent_wav(&p, 30);
            p
        })
        .collect();
    let session = dir.join("conf/sitzung.json");
    std::fs::create_dir_all(dir.join("conf")).unwrap();
    let mut st = jam_session::state::SessionState::default();
    st.windows.infobox_open = true;
    st.save(&session).unwrap();
    let log = dir.join("stderr.txt");
    let child = Command::new(env!("CARGO_BIN_EXE_jamplayer"))
        .env("LANG", "de_DE.UTF-8")
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES")
        .arg("--new-instance")
        .arg("--session")
        .arg(&session)
        .arg("--skin")
        .arg(&skin)
        .args(&files)
        .stderr(std::fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    let mut child = Kill(child);
    let stderr = || std::fs::read_to_string(&log).unwrap_or_default();
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let mut wait_titled = |prefix: &str| {
        let t = Instant::now();
        loop {
            if let Some(w) = find_titled(&conn, root, prefix) {
                std::thread::sleep(Duration::from_millis(300));
                return w;
            }
            assert!(
                child.0.try_wait().unwrap().is_none(),
                "jamplayer vorzeitig beendet:\n{}",
                stderr()
            );
            assert!(
                t.elapsed() < TIMEOUT,
                "kein Fenster „{prefix}“\n{}",
                stderr()
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    let win = wait_titled("JAM|Player");
    wait_titled("Infobox");
    let wait_gone = |prefix: &str| {
        let t = Instant::now();
        while find_titled(&conn, root, prefix).is_some() {
            assert!(
                t.elapsed() < TIMEOUT,
                "„{prefix}“ nicht geschlossen\n{}",
                stderr()
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    let focus = |w: Window| {
        conn.set_input_focus(xproto::InputFocus::PARENT, w, x11rb::CURRENT_TIME)
            .unwrap();
        conn.flush().unwrap();
        std::thread::sleep(Duration::from_millis(150));
    };
    // Dateiinfo: F4, Escape (keine Änderung) schließt
    focus(win);
    tap(&conn, root, XK_F4);
    let info = wait_titled("Dateiinfo");
    focus(info);
    tap(&conn, root, XK_ESCAPE);
    wait_gone("Dateiinfo");
    // Einstellungen: Strg+P, Seite „Oberfläche“, Sprache „English“ aus der Aufklappliste
    // (R6), Schließen
    focus(win);
    fake_key(&conn, root, XK_CONTROL_L, true);
    tap(&conn, root, 0x70);
    fake_key(&conn, root, XK_CONTROL_L, false);
    let dlg = wait_titled("Einstellungen");
    let (dx, dy) = origin(&conn, dlg, root);
    let click = |x: i16, y: i16| {
        fake(&conn, root, "move", dx + x, dy + y);
        fake(&conn, root, "down", dx + x, dy + y);
        fake(&conn, root, "up", dx + x, dy + y);
        std::thread::sleep(Duration::from_millis(200));
    };
    // Maße wie apps/jamplayer/src/settingswin.rs (wie settings_language_and_skin)
    click(78, 93);
    std::thread::sleep(Duration::from_millis(300));
    click(450, 91);
    click(450, 133);
    click(520, 431);
    wait_gone("Einstellungen");
    wait_gone("Settings");
    let settings = std::fs::read_to_string(dir.join("conf/settings.json")).unwrap();
    assert!(settings.contains("\"language\": \"en\""), "{settings}");
    // Dateiinfo jetzt englisch
    focus(win);
    tap(&conn, root, XK_F4);
    let info = wait_titled("File info");
    focus(info);
    tap(&conn, root, XK_ESCAPE);
    wait_gone("File info");
    // Beenden über den Knopf
    let (wx, wy) = origin(&conn, win, root);
    fake(&conn, root, "move", wx + 70, wy + 20);
    fake(&conn, root, "down", wx + 70, wy + 20);
    fake(&conn, root, "up", wx + 70, wy + 20);
    let t = Instant::now();
    let status = loop {
        if let Some(s) = child.0.try_wait().unwrap() {
            break s;
        }
        assert!(t.elapsed() < TIMEOUT, "nicht beendet:\n{}", stderr());
        std::thread::sleep(Duration::from_millis(100));
    };
    let err = stderr();
    assert!(status.success(), "{status:?}\n{err}");
    assert!(!err.contains("Skriptfehler"), "{err}");
    assert!(!err.contains("panicked"), "{err}");
    let st = jam_session::state::SessionState::load(&session)
        .unwrap()
        .unwrap();
    assert!(st.windows.infobox_open, "Infobox gespeichert");
    eprintln!("smoke: Infobox, Dateiinfo, Einstellungen (Sprache), Beenden ok");
    let _ = std::fs::remove_dir_all(&dir);
}

/// W2 (`skin-library.md` v0.1): Das Bibliotheksfenster (gespeichert offen) zeigt die
/// eingelesenen Titel; Gruppierungsknopf → Menü „Interpret“ (Tasten ↓ ↓ ↵), Klick auf den
/// zweiten Interpreten filtert die Tabelle auf seine zwei Titel; Doppelklick auf die erste
/// Zeile fügt den Titel zur Playlist hinzu und spielt ihn. Gruppierung und Fenster stehen
/// danach in der Sitzung.
#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn music_library_window() {
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("test-gui: kein DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-w2-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let music = dir.join("lieder");
    std::fs::create_dir_all(&music).unwrap();
    let skin = dir.join("formulare.acs5");
    std::fs::write(&skin, testskin::acs5_forms()).unwrap();
    let files: Vec<_> = [
        ("Alpha", "Eins"),
        ("Alpha", "Zwei"),
        ("Beta", "Drei"),
        ("Beta", "Vier"),
    ]
    .iter()
    .enumerate()
    .map(|(n, (artist, title))| {
        let p = music.join(format!("{n}.wav"));
        silent_wav(&p, 2);
        let info = jam_tags::fileinfo::read(&p).unwrap();
        let fields = jam_tags::fileinfo::TagFields {
            title: (*title).into(),
            artist: (*artist).into(),
            ..info.tags
        };
        jam_tags::fileinfo::write_tags(&p, info.stamp, &fields).unwrap();
        p
    })
    .collect();
    let session = dir.join("sitzung.json");
    let mut st = jam_session::state::SessionState::default();
    st.windows.library_open = true;
    st.windows.library = Some(jam_session::state::WindowGeom {
        x: 300,
        y: 40,
        w: testskin::ML_SIZE.0,
        h: testskin::ML_SIZE.1,
    });
    st.save(&session).unwrap();
    let settings = jam_session::settings::Settings {
        library_folders: vec![music.to_str().unwrap().into()],
        ..Default::default()
    };
    settings
        .save(&jam_session::settings::path_for(&session))
        .unwrap();
    let log = dir.join("stderr.txt");
    let child = Command::new(env!("CARGO_BIN_EXE_jamplayer"))
        .arg("--new-instance")
        .arg("--session")
        .arg(&session)
        .arg("--skin")
        .arg(&skin)
        .stderr(std::fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    let mut child = Kill(child);
    let stderr = || std::fs::read_to_string(&log).unwrap_or_default();
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let wait_titled = |child: &mut Kill, prefix: &str| {
        let t = Instant::now();
        loop {
            if let Some(w) = find_titled(&conn, root, prefix) {
                return w;
            }
            assert!(
                child.0.try_wait().unwrap().is_none(),
                "jamplayer vorzeitig beendet:\n{}",
                stderr()
            );
            assert!(
                t.elapsed() < TIMEOUT,
                "kein Fenster „{prefix}“\n{}",
                stderr()
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    let win = wait_titled(&mut child, "JAM|Player");
    let ml = wait_titled(&mut child, "Musikbibliothek");
    let (_, _, w, h) = geometry(&conn, ml, root);
    assert_eq!((w, h), testskin::ML_SIZE);
    let row1 = testskin::ML_ROW1;
    let row2 = testskin::ML_ROW2;
    let rgb = |c: [u8; 4]| [c[0], c[1], c[2]];
    let white = |p: &[u8; 3]| p.iter().all(|&c| c > 200);
    // Zeilenbänder einer Liste: senkrechte Probe bei `x` (Fläche ohne Text), Zeilen beginnen
    // mit dem Farbwechsel nach `ML_ROW1` bzw. `ML_ROW2`
    let bands = |x: i32| -> Vec<(i32, i32)> {
        let col = win_shot(&conn, ml, (x, 20, 1, 160));
        let mut out = Vec::new();
        let mut start: Option<(i32, [u8; 3])> = None;
        for (k, p) in col.iter().enumerate() {
            let y = 20 + k as i32;
            let is_row = *p == rgb(row1) || *p == rgb(row2);
            match start {
                Some((s, c)) if *p != c => {
                    out.push((s, y));
                    start = is_row.then_some((y, *p));
                }
                None if is_row => start = Some((y, *p)),
                _ => {}
            }
        }
        if let Some((s, _)) = start {
            out.push((s, 180));
        }
        out
    };
    let has_text = |x0: i32, w: i32, (y0, y1): (i32, i32)| {
        win_shot(&conn, ml, (x0, y0, w, y1 - y0)).iter().any(white)
    };
    let table_x = testskin::ML_TREE_W + testskin::ML_SPLITTER;
    // Einlesen abwarten: Text in der ersten Tabellenzeile
    let t = Instant::now();
    let table_rows = loop {
        let b = bands(table_x + 60);
        if b.len() > 2 && has_text(table_x + 102, 80, b[0]) {
            break b;
        }
        assert!(t.elapsed() < TIMEOUT, "Tabelle leer: {b:?}\n{}", stderr());
        std::thread::sleep(Duration::from_millis(100));
    };
    // vier Titel (Spalte „File Name“): Zeile 4 mit Text, Zeile 5 leer
    assert!(has_text(table_x + 102, 80, table_rows[3]));
    assert!(table_rows.len() < 5 || !has_text(table_x + 102, 80, table_rows[4]));
    // Gruppierung wählen: Knopf, dann ↓ ↓ ↵ („Interpret“)
    let (ox, oy) = origin(&conn, ml, root);
    let (bx, by, bw, bh) = testskin::ML_GROUP_BTN;
    let (gx, gy) = (ox + (bx + bw / 2) as i16, oy + (by + bh / 2) as i16);
    fake(&conn, root, "move", gx, gy);
    fake(&conn, root, "down", gx, gy);
    fake(&conn, root, "up", gx, gy);
    std::thread::sleep(Duration::from_millis(300));
    // Maus aus dem Menü (kein Eintrag unter der Maus), Tastatur an das Bibliotheksfenster
    fake(&conn, root, "move", ox - 50, oy + 150);
    conn.set_input_focus(xproto::InputFocus::PARENT, ml, x11rb::CURRENT_TIME)
        .unwrap();
    conn.flush().unwrap();
    std::thread::sleep(Duration::from_millis(200));
    tap(&conn, root, XK_DOWN);
    tap(&conn, root, XK_DOWN);
    tap(&conn, root, 0xff0d);
    // Baum: zwei Interpreten
    let t = Instant::now();
    let tree_rows = loop {
        let b = bands(95);
        if b.len() > 2 && has_text(2, 80, b[0]) && has_text(2, 80, b[1]) {
            break b;
        }
        assert!(t.elapsed() < TIMEOUT, "kein Baum\n{}", stderr());
        std::thread::sleep(Duration::from_millis(100));
    };
    assert!(!has_text(2, 80, tree_rows[2]), "nur zwei Interpreten");
    // „Beta“ wählen: Tabelle zeigt zwei Titel
    let (cx, cy) = (ox + 30, oy + ((tree_rows[1].0 + tree_rows[1].1) / 2) as i16);
    fake(&conn, root, "move", cx, cy);
    fake(&conn, root, "down", cx, cy);
    fake(&conn, root, "up", cx, cy);
    let t = Instant::now();
    while has_text(table_x + 102, 80, table_rows[2]) {
        assert!(
            t.elapsed() < TIMEOUT,
            "Tabelle nicht gefiltert\n{}",
            stderr()
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(has_text(table_x + 102, 80, table_rows[1]));
    // Doppelklick auf die erste Zeile: zur Playlist und abspielen
    let (dx, dy) = (
        ox + table_x as i16 + 30,
        oy + ((table_rows[0].0 + table_rows[0].1) / 2) as i16,
    );
    fake(&conn, root, "move", dx, dy);
    for ev in ["down", "up", "down", "up"] {
        fake(&conn, root, ev, dx, dy);
    }
    std::thread::sleep(Duration::from_millis(500));
    // Beenden (Knopf `Exit` im Hauptfenster); Sitzung prüfen
    let (wx, wy) = origin(&conn, win, root);
    fake(&conn, root, "move", wx + 70, wy + 20);
    fake(&conn, root, "down", wx + 70, wy + 20);
    fake(&conn, root, "up", wx + 70, wy + 20);
    let t = Instant::now();
    let status = loop {
        if let Some(s) = child.0.try_wait().unwrap() {
            break s;
        }
        assert!(t.elapsed() < TIMEOUT, "nicht beendet:\n{}", stderr());
        std::thread::sleep(Duration::from_millis(100));
    };
    assert!(status.success(), "{status:?}\n{}", stderr());
    let st = jam_session::state::SessionState::load(&session)
        .unwrap()
        .unwrap();
    assert!(st.windows.library_open);
    assert_eq!(st.windows.library_grouping, Some(1));
    let json = std::fs::read_to_string(&session).unwrap();
    // „Drei“ (2.wav) ist der erste Titel von „Beta“
    let name = files[2].file_name().unwrap().to_str().unwrap();
    assert!(json.contains(name), "{json}");
    assert!(!json.contains(files[0].file_name().unwrap().to_str().unwrap()));
    let _ = std::fs::remove_dir_all(&dir);
}

/// W3: stille WAV-Datei mit eingebettetem Cover (`png`) in einem `id3 `-Chunk (ID3v2.3,
/// Rahmen `APIC`, Vorderseite) – selbst zusammengesetzt.
fn wav_with_cover(path: &std::path::Path, secs: u32, png: &[u8]) {
    silent_wav(path, secs);
    let mut apic = vec![0u8];
    apic.extend_from_slice(b"image/png\0");
    apic.push(3);
    apic.push(0);
    apic.extend_from_slice(png);
    let mut frame = b"APIC".to_vec();
    frame.extend_from_slice(&(apic.len() as u32).to_be_bytes());
    frame.extend_from_slice(&[0, 0]);
    frame.extend_from_slice(&apic);
    let n = frame.len() as u32;
    let syncsafe = [
        (n >> 21) & 0x7f,
        (n >> 14) & 0x7f,
        (n >> 7) & 0x7f,
        n & 0x7f,
    ]
    .map(|b| b as u8);
    let mut id3 = b"ID3\x03\x00\x00".to_vec();
    id3.extend_from_slice(&syncsafe);
    id3.extend_from_slice(&frame);
    let mut data = std::fs::read(path).unwrap();
    data.extend_from_slice(b"id3 ");
    data.extend_from_slice(&(id3.len() as u32).to_le_bytes());
    data.extend_from_slice(&id3);
    if id3.len() % 2 == 1 {
        data.push(0);
    }
    let riff = (data.len() - 8) as u32;
    data[4..8].copy_from_slice(&riff.to_le_bytes());
    std::fs::write(path, data).unwrap();
}

/// W3 (`skin-layout.md` v0.23 §7.20, §7.17): Infobox (gespeichert offen) und Hauptfenster
/// zeigen das eingebettete Cover der laufenden Datei (Musikordner der Bibliothek); Klick auf
/// den vierten Stern der Infobox setzt die Bewertung 4 – die Infobox zeigt vier gesetzte
/// Sterne, die Playlist vier Bewertungsbilder, die Bibliothek speichert 4.
#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn rating_click_and_embedded_cover() {
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("test-gui: kein DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-w3-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let music = dir.join("lieder");
    std::fs::create_dir_all(&music).unwrap();
    let skin = dir.join("formulare.acs5");
    std::fs::write(&skin, testskin::acs5_forms()).unwrap();
    // Cover 32×32 rot (eigene Testdatei)
    let red = testskin::px(220, 0, 0);
    let px: Vec<u8> = (0..32 * 32).flat_map(|_| [220, 0, 0, 255]).collect();
    let png = jam_render::encode_png(32, 32, &px).unwrap();
    let file = music.join("mit-cover.wav");
    wav_with_cover(&file, 60, &png);
    let info = jam_tags::fileinfo::read(&file).unwrap();
    assert_eq!(
        info.cover.map(|c| c.data),
        Some(png.clone()),
        "Cover im Tag"
    );
    let session = dir.join("sitzung.json");
    let mut st = jam_session::state::SessionState::default();
    st.windows.infobox_open = true;
    st.save(&session).unwrap();
    jam_session::settings::Settings {
        library_folders: vec![music.to_str().unwrap().into()],
        ..Default::default()
    }
    .save(&jam_session::settings::path_for(&session))
    .unwrap();
    let log = dir.join("stderr.txt");
    let child = Command::new(env!("CARGO_BIN_EXE_jamplayer"))
        .arg("--new-instance")
        .arg("--session")
        .arg(&session)
        .arg("--skin")
        .arg(&skin)
        .arg(&file)
        .stderr(std::fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    let mut child = Kill(child);
    let stderr = || std::fs::read_to_string(&log).unwrap_or_default();
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let wait_titled = |child: &mut Kill, prefix: &str| {
        let t = Instant::now();
        loop {
            if let Some(w) = find_titled(&conn, root, prefix) {
                return w;
            }
            assert!(
                child.0.try_wait().unwrap().is_none(),
                "jamplayer vorzeitig beendet:\n{}",
                stderr()
            );
            assert!(
                t.elapsed() < TIMEOUT,
                "kein Fenster „{prefix}“\n{}",
                stderr()
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    let win = wait_titled(&mut child, "JAM|Player");
    let ib = wait_titled(&mut child, "Infobox");
    let rgb = |c: [u8; 4]| [c[0], c[1], c[2]];
    let at = |w: Window, x: i32, y: i32| win_shot(&conn, w, (x, y, 1, 1)).first().copied();
    let wait = |what: &str, f: &dyn Fn() -> bool| {
        let t = Instant::now();
        while !f() {
            assert!(t.elapsed() < TIMEOUT, "{what}\n{}", stderr());
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    // Cover in Infobox und Hauptfenster
    let (cx, cy, cw, ch) = testskin::INFOBOX_COVER;
    wait("kein Cover in der Infobox", &|| {
        at(ib, cx + cw / 2, cy + ch / 2) == Some(rgb(red))
    });
    let (mx, my, mw, mh) = testskin::MAIN_COVER;
    wait("kein Cover im Hauptfenster", &|| {
        at(win, mx + mw / 2, my + mh / 2) == Some(rgb(red))
    });
    // fünf graue Sterne
    let (rx, ry, sw, _) = testskin::INFOBOX_RATING;
    let star = |k: i32| at(ib, rx + k * sw + 5, ry + 5);
    let frames = testskin::RATE_FRAMES;
    wait("keine grauen Sterne", &|| {
        (0..5).all(|k| star(k) == Some(rgb(frames[2])))
    });
    // Klick auf Stern 4, dann Maus weg (keine Vorschau mehr)
    let (ox, oy) = origin(&conn, ib, root);
    let (sx, sy) = (ox + (rx + 3 * sw + 5) as i16, oy + (ry + 5) as i16);
    fake(&conn, root, "move", sx, sy);
    fake(&conn, root, "down", sx, sy);
    fake(&conn, root, "up", sx, sy);
    fake(&conn, root, "move", ox + 150, oy + 95);
    wait("Bewertung 4 nicht gezeigt", &|| {
        (0..4).all(|k| star(k) == Some(rgb(frames[1]))) && star(4) == Some(rgb(frames[2]))
    });
    // Playlist: vier gesetzte Bewertungsbilder (je 9×14)
    let mark = rgb(testskin::PL_MARK_SET);
    let (_, _, ww, wh) = geometry(&conn, win, root);
    wait("Playlist zeigt die Bewertung nicht", &|| {
        win_shot(&conn, win, (0, 0, ww as i32, wh as i32))
            .iter()
            .filter(|p| **p == mark)
            .count()
            == 4 * 9 * 14
    });
    // Beenden; die Bibliothek hat die Bewertung
    let (wx, wy) = origin(&conn, win, root);
    fake(&conn, root, "move", wx + 70, wy + 20);
    fake(&conn, root, "down", wx + 70, wy + 20);
    fake(&conn, root, "up", wx + 70, wy + 20);
    let t = Instant::now();
    let status = loop {
        if let Some(s) = child.0.try_wait().unwrap() {
            break s;
        }
        assert!(t.elapsed() < TIMEOUT, "nicht beendet:\n{}", stderr());
        std::thread::sleep(Duration::from_millis(100));
    };
    assert!(status.success(), "{status:?}\n{}", stderr());
    let json = std::fs::read_to_string(dir.join("library/library.json")).unwrap();
    assert!(json.contains("\"rating\":4"), "{json}");
    // Plattenspeicher der Cover neben der Sitzung
    assert!(std::fs::read_dir(dir.join("covers")).unwrap().count() >= 1);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Mausrad per XTEST an (`x`, `y`): Taste 5 (runter) bzw. 4 (hoch) drücken und loslassen.
fn fake_wheel(conn: &RustConnection, root: Window, x: i16, y: i16, down: bool) {
    let button = if down { 5 } else { 4 };
    conn.xtest_fake_input(xproto::MOTION_NOTIFY_EVENT, 0, 0, root, x, y, 0)
        .unwrap();
    conn.xtest_fake_input(xproto::BUTTON_PRESS_EVENT, button, 0, root, x, y, 0)
        .unwrap();
    conn.xtest_fake_input(xproto::BUTTON_RELEASE_EVENT, button, 0, root, x, y, 0)
        .unwrap();
    conn.flush().unwrap();
    std::thread::sleep(Duration::from_millis(60));
}

/// W4: Infobox mit langem Liedtext (fünf Zeilen in einer Zeile Platz): die Leiste erscheint
/// mit dem Schieber oben; das Mausrad über dem Text blättert drei Zeilen (der Text ändert
/// sich), der Schieber folgt; weiteres Blättern bringt ihn ans Ende der Bahn.
#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn infobox_lyrics_wheel_scrolls() {
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("test-gui: kein DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-w4-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let skin = dir.join("formulare.acs5");
    std::fs::write(&skin, testskin::acs5_forms()).unwrap();
    let file = dir.join("lied.wav");
    silent_wav(&file, 60);
    let info = jam_tags::fileinfo::read(&file).unwrap();
    let fields = jam_tags::fileinfo::TagFields {
        lyrics: "Erste Zeile\nZweite Zeile\nDritte Zeile\nVierte Zeile\nFünfte Zeile".into(),
        ..info.tags.clone()
    };
    jam_tags::fileinfo::write_tags(&file, info.stamp, &fields).unwrap();
    let session = dir.join("sitzung.json");
    let mut st = jam_session::state::SessionState::default();
    st.windows.infobox_open = true;
    st.save(&session).unwrap();
    let log = dir.join("stderr.txt");
    let child = Command::new(env!("CARGO_BIN_EXE_jamplayer"))
        .arg("--new-instance")
        .arg("--session")
        .arg(&session)
        .arg("--skin")
        .arg(&skin)
        .arg(&file)
        .stderr(std::fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    let mut child = Kill(child);
    let stderr = || std::fs::read_to_string(&log).unwrap_or_default();
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let t = Instant::now();
    let ib = loop {
        if let Some(w) = find_titled(&conn, root, "Infobox") {
            break w;
        }
        assert!(
            child.0.try_wait().unwrap().is_none(),
            "jamplayer vorzeitig beendet:\n{}",
            stderr()
        );
        assert!(t.elapsed() < TIMEOUT, "keine Infobox\n{}", stderr());
        std::thread::sleep(Duration::from_millis(100));
    };
    let thumb = {
        let c = testskin::px(0, 0, 220);
        [c[0], c[1], c[2]]
    };
    let (bx, by, bw, bh) = testskin::INFOBOX_LYRICS_BAR;
    // Oberkante des Schiebers in der Leiste
    let thumb_top = || {
        win_shot(&conn, ib, (bx + bw / 2, by, 1, bh))
            .iter()
            .position(|p| *p == thumb)
            .map(|k| k as i32)
    };
    let wait = |what: &str, f: &dyn Fn() -> bool| {
        let t = Instant::now();
        while !f() {
            assert!(t.elapsed() < TIMEOUT, "{what}\n{}", stderr());
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    wait("Leiste mit Schieber oben fehlt", &|| thumb_top() == Some(0));
    let text_area = (4, by, bx - 4, bh);
    let before = win_shot(&conn, ib, text_area);
    // Rad über dem Text: der Text blättert, der Schieber rückt nach unten
    let (ox, oy) = origin(&conn, ib, root);
    let (wx, wy) = (ox + 40, oy + (by + bh / 2) as i16);
    fake_wheel(&conn, root, wx, wy, true);
    wait("Schieber folgt dem Rad nicht", &|| {
        thumb_top().is_some_and(|y| y > 0)
    });
    let after = win_shot(&conn, ib, text_area);
    assert_ne!(before, after, "Text unverändert");
    // weiter bis zum Ende: Schieber unten in der Bahn (8 hoch)
    for _ in 0..5 {
        fake_wheel(&conn, root, wx, wy, true);
    }
    wait("Schieber nicht am Ende", &|| thumb_top() == Some(bh - 8));
    // zurück nach oben
    for _ in 0..5 {
        fake_wheel(&conn, root, wx, wy, false);
    }
    wait("Schieber nicht wieder oben", &|| thumb_top() == Some(0));
    assert_eq!(
        win_shot(&conn, ib, text_area),
        before,
        "Text wieder am Anfang"
    );
    drop(child);
    let _ = std::fs::remove_dir_all(&dir);
}

/// X5: Infobox mit eigener `.lrc` neben der Datei. Die aktuelle Zeile erscheint in der
/// Schriftfarbe des laufenden Playlist-Eintrags; nach dem Vorspulen (→ im Hauptfenster,
/// sechsmal 5 s) wechselt die hervorgehobene Zeile, die Ansicht scrollt mit.
#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn infobox_synced_lyrics_follow_seek() {
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("test-gui: kein DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-x5-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let skin = dir.join("formulare.acs5");
    std::fs::write(&skin, testskin::acs5_forms()).unwrap();
    let file = dir.join("lied.wav");
    silent_wav(&file, 120);
    std::fs::write(
        dir.join("lied.lrc"),
        "[ti:Lied]\n[00:00.00]Anfang hier\n[00:20.00]Mitte mmm\n[01:30.00]Ende\n",
    )
    .unwrap();
    let session = dir.join("sitzung.json");
    let mut st = jam_session::state::SessionState::default();
    st.windows.infobox_open = true;
    st.save(&session).unwrap();
    let log = dir.join("stderr.txt");
    let child = Command::new(env!("CARGO_BIN_EXE_jamplayer"))
        .arg("--new-instance")
        .arg("--session")
        .arg(&session)
        .arg("--skin")
        .arg(&skin)
        .arg(&file)
        .stderr(std::fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    let mut child = Kill(child);
    let stderr = || std::fs::read_to_string(&log).unwrap_or_default();
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let t = Instant::now();
    let (main, ib) = loop {
        if let (Some(m), Some(w)) = (
            find_window(&conn, root),
            find_titled(&conn, root, "Infobox"),
        ) {
            break (m, w);
        }
        assert!(
            child.0.try_wait().unwrap().is_none(),
            "jamplayer vorzeitig beendet:\n{}",
            stderr()
        );
        assert!(t.elapsed() < TIMEOUT, "keine Fenster\n{}", stderr());
        std::thread::sleep(Duration::from_millis(100));
    };
    let mark = {
        let c = testskin::PL_PLAYING_FONT;
        [c[0], c[1], c[2]]
    };
    let (bx, by, _, bh) = testskin::INFOBOX_LYRICS_BAR;
    let text_area = (4, by, bx - 4, bh);
    let wait = |what: &str, f: &dyn Fn() -> bool| {
        let t = Instant::now();
        while !f() {
            assert!(t.elapsed() < TIMEOUT, "{what}\n{}", stderr());
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    let marked = || win_shot(&conn, ib, text_area).contains(&mark);
    wait("erste Zeile nicht hervorgehoben", &marked);
    let first = win_shot(&conn, ib, text_area);
    // Vorspulen im Hauptfenster: sechsmal → (je 5 s)
    conn.set_input_focus(xproto::InputFocus::PARENT, main, x11rb::CURRENT_TIME)
        .unwrap();
    conn.flush().unwrap();
    std::thread::sleep(Duration::from_millis(200));
    for _ in 0..6 {
        fake_key(&conn, root, XK_RIGHT, true);
        fake_key(&conn, root, XK_RIGHT, false);
        std::thread::sleep(Duration::from_millis(250));
    }
    wait("hervorgehobene Zeile wechselt nicht", &|| {
        let s = win_shot(&conn, ib, text_area);
        s.contains(&mark) && s != first
    });
    drop(child);
    let _ = std::fs::remove_dir_all(&dir);
}

/// W5: Intelligente Playlist unter Xvfb. Rechtsklick auf die Registerkarte „Default“ öffnet
/// ihr Menü; „Neue intelligente Playlist …“ öffnet den Dialog; Vorlage › („5 Sterne“) und
/// „Speichern“ legen die Playlist an, ihre Karte wird aktiv, die Liste ist leer. Klick auf den
/// fünften Stern der Infobox bewertet den laufenden Titel mit 5 – er erscheint in der Liste
/// (fünf Bewertungsbilder). Nach dem Beenden stehen die Definition neben `library.json` und
/// die Kennung in der Sitzung.
#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn smart_playlist_five_stars() {
    use jam_skin_engine::menu::MenuStack;
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("test-gui: kein DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-w5-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let music = dir.join("lieder");
    std::fs::create_dir_all(&music).unwrap();
    let skin = dir.join("formulare.acs5");
    std::fs::write(&skin, testskin::acs5_forms()).unwrap();
    let file = music.join("lied.wav");
    silent_wav(&file, 60);
    let session = dir.join("sitzung.json");
    let mut st = jam_session::state::SessionState::default();
    st.windows.infobox_open = true;
    st.save(&session).unwrap();
    jam_session::settings::Settings {
        library_folders: vec![music.to_str().unwrap().into()],
        ..Default::default()
    }
    .save(&jam_session::settings::path_for(&session))
    .unwrap();
    let log = dir.join("stderr.txt");
    let child = Command::new(env!("CARGO_BIN_EXE_jamplayer"))
        .arg("--new-instance")
        .arg("--session")
        .arg(&session)
        .arg("--skin")
        .arg(&skin)
        .arg(&file)
        .stderr(std::fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    let mut child = Kill(child);
    let stderr = || std::fs::read_to_string(&log).unwrap_or_default();
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let wait_titled = |child: &mut Kill, prefix: &str| {
        let t = Instant::now();
        loop {
            if let Some(w) = find_titled(&conn, root, prefix) {
                return w;
            }
            assert!(
                child.0.try_wait().unwrap().is_none(),
                "jamplayer vorzeitig beendet:\n{}",
                stderr()
            );
            assert!(
                t.elapsed() < TIMEOUT,
                "kein Fenster „{prefix}“\n{}",
                stderr()
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    let win = wait_titled(&mut child, "JAM|Player");
    let ib = wait_titled(&mut child, "Infobox");
    let rgb = |c: [u8; 4]| [c[0], c[1], c[2]];
    let at = |w: Window, x: i32, y: i32| win_shot(&conn, w, (x, y, 1, 1)).first().copied();
    let wait = |what: &str, f: &dyn Fn() -> bool| {
        let t = Instant::now();
        while !f() {
            assert!(t.elapsed() < TIMEOUT, "{what}\n{}", stderr());
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    let click = |x: i16, y: i16| {
        fake(&conn, root, "move", x, y);
        fake(&conn, root, "down", x, y);
        fake(&conn, root, "up", x, y);
    };
    // Registerkarten: „Default“ aktiv
    let (tx, ty, _, th) = testskin::PL_TABS;
    let tab_w = testskin::PL_TAB_W;
    let [inactive, active] = testskin::PL_TAB_FRAMES;
    let tab = |k: i32| at(win, tx + k * tab_w + 3, ty + th / 2);
    wait("Karte „Default“ nicht aktiv", &|| {
        tab(0) == Some(rgb(active))
    });
    // Rechtsklick auf die Karte: Menü an der Maus, dritte Zeile „Neue intelligente Playlist …“
    let (wx, wy) = origin(&conn, win, root);
    let (mx, my) = (wx + (tx + 10) as i16, wy + (ty + th / 2) as i16);
    fake(&conn, root, "move", mx, my);
    fake_right(&conn, root, mx, my, true);
    fake_right(&conn, root, mx, my, false);
    let form = Form::load(
        &migrate_skin(&read_skin(&testskin::acs5_forms()).unwrap().skin)
            .unwrap()
            .skin,
        "AIMPMainForm",
    )
    .unwrap();
    // X2: vorn die Verwaltung, dann die intelligenten Playlists (Zeilen hängen nur von der
    // Folge der Einträge und Trennlinien ab)
    let items = tab_menu_items();
    let stack = MenuStack::open(
        form.menu_look(),
        items,
        (i32::from(mx), i32::from(my)),
        jam_render::Rect::new(0, 0, 4000, 4000),
    );
    let level = &stack.levels()[0];
    let (ry, rh) = level.layout.rows[9];
    let (ix, iy) = (
        (level.rect.x + 30) as i16,
        (level.rect.y + ry + rh / 2) as i16,
    );
    let border = {
        let c = testskin::MENU_BORDER1;
        u32::from(c[2]) << 16 | u32::from(c[1]) << 8 | u32::from(c[0])
    };
    wait("kein Kartenmenü", &|| {
        root_shot(&conn, root, (mx, my, 1, 1))[0] == border
    });
    fake(&conn, root, "move", ix, iy);
    std::thread::sleep(Duration::from_millis(200));
    click(ix, iy);
    // Dialog: Vorlage › (5 Sterne), Speichern (Lagen wie `smartwin.rs`: Fenster 540×430,
    // Vorlage-Zeile y 78…100 mit › am rechten Rand bis x 528, Speichern 328…424 × 399…423)
    let dlg = wait_titled(&mut child, "Neue intelligente Playlist");
    std::thread::sleep(Duration::from_millis(300));
    let (dx, dy) = origin(&conn, dlg, root);
    click(dx + 517, dy + 89);
    std::thread::sleep(Duration::from_millis(200));
    click(dx + 376, dy + 411);
    // neue Karte aktiv, „Default“ nicht mehr
    wait("Karte der intelligenten Playlist nicht aktiv", &|| {
        tab(1) == Some(rgb(active)) && tab(0) == Some(rgb(inactive))
    });
    assert!(
        find_titled(&conn, root, "Neue intelligente Playlist").is_none(),
        "Dialog noch offen"
    );
    let mark = rgb(testskin::PL_MARK_SET);
    let (_, _, ww, wh) = geometry(&conn, win, root);
    let marks = || {
        win_shot(&conn, win, (0, 0, ww as i32, wh as i32))
            .iter()
            .filter(|p| **p == mark)
            .count()
    };
    assert_eq!(marks(), 0, "Liste nicht leer");
    // fünfter Stern der Infobox: Titel erscheint mit fünf Bewertungsbildern (je 9×14)
    let (rx, ry, sw, _) = testskin::INFOBOX_RATING;
    let (ox, oy) = origin(&conn, ib, root);
    click(ox + (rx + 4 * sw + 5) as i16, oy + (ry + 5) as i16);
    fake(&conn, root, "move", ox + 150, oy + 95);
    wait("Titel erscheint nicht in „5 Sterne“", &|| {
        marks() == 5 * 9 * 14
    });
    // Beenden
    click(wx + 70, wy + 20);
    let t = Instant::now();
    let status = loop {
        if let Some(s) = child.0.try_wait().unwrap() {
            break s;
        }
        assert!(t.elapsed() < TIMEOUT, "nicht beendet:\n{}", stderr());
        std::thread::sleep(Duration::from_millis(100));
    };
    assert!(status.success(), "{status:?}\n{}", stderr());
    let defs = std::fs::read_to_string(dir.join("library/smart-playlists.json")).unwrap();
    assert!(
        defs.contains("\"rating\"") && defs.contains("5 Sterne"),
        "{defs}"
    );
    let json = std::fs::read_to_string(&session).unwrap();
    assert!(json.contains("\"smart\""), "{json}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Rechtsklick an (`mx`, `my`) (Bildschirm) auf eine Playlist-Registerkarte und Klick auf
/// „Neue intelligente Playlist …“ (dritte Zeile des Kartenmenüs; Zeilenlage wie das Menü des
/// Formular-Testskins).
fn tab_menu_new_smart(conn: &RustConnection, root: Window, mx: i16, my: i16, log: &str) {
    use jam_skin_engine::menu::MenuStack;
    fake(conn, root, "move", mx, my);
    fake_right(conn, root, mx, my, true);
    fake_right(conn, root, mx, my, false);
    let form = Form::load(
        &migrate_skin(&read_skin(&testskin::acs5_forms()).unwrap().skin)
            .unwrap()
            .skin,
        "AIMPMainForm",
    )
    .unwrap();
    // X2: vorn die Verwaltung, dann die intelligenten Playlists (Zeilen hängen nur von der
    // Folge der Einträge und Trennlinien ab)
    let items = tab_menu_items();
    let stack = MenuStack::open(
        form.menu_look(),
        items,
        (i32::from(mx), i32::from(my)),
        jam_render::Rect::new(0, 0, 4000, 4000),
    );
    let level = &stack.levels()[0];
    let (ry, rh) = level.layout.rows[9];
    let (ix, iy) = (
        (level.rect.x + 30) as i16,
        (level.rect.y + ry + rh / 2) as i16,
    );
    let border = {
        let c = testskin::MENU_BORDER1;
        u32::from(c[2]) << 16 | u32::from(c[1]) << 8 | u32::from(c[0])
    };
    let t = Instant::now();
    while root_shot(conn, root, (mx, my, 1, 1))[0] != border {
        assert!(t.elapsed() < TIMEOUT, "kein Kartenmenü\n{log}");
        std::thread::sleep(Duration::from_millis(50));
    }
    fake(conn, root, "move", ix, iy);
    std::thread::sleep(Duration::from_millis(200));
    fake(conn, root, "down", ix, iy);
    fake(conn, root, "up", ix, iy);
}

/// Einträge des Kartenmenüs (X2: Verwaltung, dann intelligente Playlists), wie
/// `plmanage.rs`/`smartctl.rs` sie bilden; für die Lage der Zeilen.
fn tab_menu_items() -> Vec<jam_skin_engine::menu::MenuItem> {
    use jam_skin_engine::menu::MenuItem;
    vec![
        MenuItem::new("plm.new", "Neue Playlist").shortcut("Strg+N"),
        MenuItem::new("plm.rename:0", "Umbenennen …").shortcut("F2"),
        MenuItem::new("plm.delete:0", "Löschen").shortcut("Strg+W"),
        MenuItem::separator(),
        MenuItem::new("plm.export:0", "Exportieren …"),
        MenuItem::new("plm.import", "Importieren …"),
        MenuItem::separator(),
        MenuItem::new("smart.edit:0", "Bearbeiten …").enabled(false),
        MenuItem::separator(),
        MenuItem::new("smart.new", "Neue intelligente Playlist …"),
    ]
}

/// Bildschirmlage der Mitte von Zeile `row` eines Menüs mit `items`, geöffnet bei
/// (`mx`, `my`), im Aussehen des Formular-Testskins.
fn menu_row(
    items: Vec<jam_skin_engine::menu::MenuItem>,
    mx: i16,
    my: i16,
    row: usize,
) -> (i16, i16) {
    let form = Form::load(
        &migrate_skin(&read_skin(&testskin::acs5_forms()).unwrap().skin)
            .unwrap()
            .skin,
        "AIMPMainForm",
    )
    .unwrap();
    let stack = jam_skin_engine::menu::MenuStack::open(
        form.menu_look(),
        items,
        (i32::from(mx), i32::from(my)),
        jam_render::Rect::new(0, 0, 4000, 4000),
    );
    let level = &stack.levels()[0];
    let (ry, rh) = level.layout.rows[row];
    (
        (level.rect.x + 30) as i16,
        (level.rect.y + ry + rh / 2) as i16,
    )
}

/// W7 (Freigabe 0.5.0): Smoke-Test der Bibliothek unter Xvfb mit dem Formular-Testskin. Ein
/// Musikordner mit drei Titeln (Einstellung) wird eingelesen; Strg+M öffnet die
/// Musikbibliothek; über die Registerkarte (leere Sitzung: „Default“ des Ruhezustands)
/// entsteht die intelligente Playlist „Nie gespielt“ (Vorlage im Dialog), die Sitzung öffnet
/// sich dabei, die Liste füllt sich mit den Titeln der Bibliothek. Beenden: Exit-Code 0, keine Skriptfehler; `library.json` kennt die drei Titel,
/// `smart-playlists.json` die Definition, die Sitzung die Playlist mit drei Einträgen.
#[test]
#[ignore = "braucht einen X-Server (make smoke / make test-gui starten Xvfb)"]
fn smoke_library_smart_playlist() {
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("smoke: kein DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-smoke5-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let music = dir.join("musik");
    std::fs::create_dir_all(&music).unwrap();
    let skin = dir.join("formulare.acs5");
    std::fs::write(&skin, testskin::acs5_forms()).unwrap();
    for n in 1..=3 {
        silent_wav(&music.join(format!("titel-{n}.wav")), 20);
    }
    let session = dir.join("sitzung.json");
    jam_session::state::SessionState::default()
        .save(&session)
        .unwrap();
    jam_session::settings::Settings {
        library_folders: vec![music.to_str().unwrap().into()],
        ..Default::default()
    }
    .save(&jam_session::settings::path_for(&session))
    .unwrap();
    let log = dir.join("stderr.txt");
    let child = Command::new(env!("CARGO_BIN_EXE_jamplayer"))
        .env("LANG", "de_DE.UTF-8")
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES")
        .arg("--new-instance")
        .arg("--session")
        .arg(&session)
        .arg("--skin")
        .arg(&skin)
        .stderr(std::fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    let mut child = Kill(child);
    let stderr = || std::fs::read_to_string(&log).unwrap_or_default();
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let mut wait_titled = |prefix: &str| {
        let t = Instant::now();
        loop {
            if let Some(w) = find_titled(&conn, root, prefix) {
                std::thread::sleep(Duration::from_millis(300));
                return w;
            }
            assert!(
                child.0.try_wait().unwrap().is_none(),
                "jamplayer vorzeitig beendet:\n{}",
                stderr()
            );
            assert!(
                t.elapsed() < TIMEOUT,
                "kein Fenster „{prefix}“\n{}",
                stderr()
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    let win = wait_titled("JAM|Player");
    let rgb = |c: [u8; 4]| [c[0], c[1], c[2]];
    let (tx, ty, _, th) = testskin::PL_TABS;
    let tab_w = testskin::PL_TAB_W;
    let [_, active] = testskin::PL_TAB_FRAMES;
    let tab = |k: i32| {
        win_shot(&conn, win, (tx + k * tab_w + 3, ty + th / 2, 1, 1))
            .first()
            .copied()
    };
    let wait = |what: &str, f: &dyn Fn() -> bool| {
        let t = Instant::now();
        while !f() {
            assert!(t.elapsed() < TIMEOUT, "{what}\n{}", stderr());
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    wait("Karte „Default“ nicht aktiv", &|| {
        tab(0) == Some(rgb(active))
    });
    // leere Playlist „Default“ als Vergleich (eingebettete Playlist unter `Top`, 105×200)
    let list_area = (0, 50, testskin::PL_WIDTH, testskin::PL_HEIGHT);
    let empty = win_shot(&conn, win, list_area);
    // Kartenmenü → „Neue intelligente Playlist …“; Vorlage dreimal › („Nie gespielt“),
    // Speichern (Lagen wie `smartwin.rs`, siehe smart_playlist_five_stars)
    let (wx, wy) = origin(&conn, win, root);
    let (mx, my) = (wx + (tx + 10) as i16, wy + (ty + th / 2) as i16);
    tab_menu_new_smart(&conn, root, mx, my, &stderr());
    let dlg = wait_titled("Neue intelligente Playlist");
    let (dx, dy) = origin(&conn, dlg, root);
    for (x, y) in [(517, 89), (517, 89), (517, 89), (376, 411)] {
        fake(&conn, root, "move", dx + x, dy + y);
        fake(&conn, root, "down", dx + x, dy + y);
        fake(&conn, root, "up", dx + x, dy + y);
        std::thread::sleep(Duration::from_millis(200));
    }
    // leere Sitzung: die Sitzung öffnet sich beim Speichern, die neue Playlist ist die
    // einzige (erste) Karte
    wait("Karte der intelligenten Playlist nicht aktiv", &|| {
        tab(0) == Some(rgb(active))
    });
    wait("intelligente Playlist bleibt leer", &|| {
        win_shot(&conn, win, list_area) != empty
    });
    // Strg+M: Musikbibliothek (danach das Hauptfenster wieder nach oben)
    conn.set_input_focus(xproto::InputFocus::PARENT, win, x11rb::CURRENT_TIME)
        .unwrap();
    conn.flush().unwrap();
    std::thread::sleep(Duration::from_millis(150));
    fake_key(&conn, root, XK_CONTROL_L, true);
    tap(&conn, root, 0x6d);
    fake_key(&conn, root, XK_CONTROL_L, false);
    wait_titled("Musikbibliothek");
    conn.configure_window(
        win,
        &xproto::ConfigureWindowAux::new().stack_mode(xproto::StackMode::ABOVE),
    )
    .unwrap();
    conn.flush().unwrap();
    std::thread::sleep(Duration::from_millis(300));
    // Beenden über den Knopf
    fake(&conn, root, "move", wx + 70, wy + 20);
    fake(&conn, root, "down", wx + 70, wy + 20);
    fake(&conn, root, "up", wx + 70, wy + 20);
    let t = Instant::now();
    let status = loop {
        if let Some(s) = child.0.try_wait().unwrap() {
            break s;
        }
        assert!(t.elapsed() < TIMEOUT, "nicht beendet:\n{}", stderr());
        std::thread::sleep(Duration::from_millis(100));
    };
    let err = stderr();
    assert!(status.success(), "{status:?}\n{err}");
    assert!(!err.contains("Skriptfehler"), "{err}");
    assert!(!err.contains("panicked"), "{err}");
    let lib = std::fs::read_to_string(dir.join("library/library.json")).unwrap();
    assert_eq!(lib.matches("titel-").count(), 3, "{lib}");
    let defs = std::fs::read_to_string(dir.join("library/smart-playlists.json")).unwrap();
    assert!(defs.contains("Nie gespielt"), "{defs}");
    let json = std::fs::read_to_string(&session).unwrap();
    assert!(json.contains("\"smart\""), "{json}");
    assert_eq!(json.matches("titel-").count(), 3, "{json}");
    let _ = std::fs::remove_dir_all(&dir);
}

const XK_RETURN: u32 = 0xff0d;
const XK_INSERT: u32 = 0xff63;
const XK_F2: u32 = 0xffbf;

/// X2: Playlists verwalten unter Xvfb (Formular-Testskin mit Registerkarten). Strg+N legt
/// „Neue Playlist“ an, F2 öffnet „Playlist umbenennen“ (Eingabe „rock“, Eingabe-Taste);
/// über das Kartenmenü wird „Default“ exportiert (`JAMPLAYER_TEST_CHOOSE` statt
/// Dateiauswahl), Strg+W löscht sie nach Nachfrage, „Importieren …“ holt sie als neue
/// Playlist zurück. Sitzung und M3U8-Datei werden geprüft.
#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn playlist_manage_export_import() {
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("test-gui: kein DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-x2-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let music = dir.join("lieder mit Leerzeichen");
    std::fs::create_dir_all(&music).unwrap();
    let skin = dir.join("formulare.acs5");
    std::fs::write(&skin, testskin::acs5_forms()).unwrap();
    let files: Vec<_> = (1..=3)
        .map(|n| {
            let p = music.join(format!("Ä {n}.wav"));
            silent_wav(&p, 20);
            p
        })
        .collect();
    let export = dir.join("Liste Ä.m3u8");
    let session = dir.join("sitzung.json");
    let log = dir.join("stderr.txt");
    let child = Command::new(env!("CARGO_BIN_EXE_jamplayer"))
        .env("LANG", "de_DE.UTF-8")
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES")
        .env("JAMPLAYER_TEST_CHOOSE", &export)
        .arg("--new-instance")
        .arg("--session")
        .arg(&session)
        .arg("--skin")
        .arg(&skin)
        .args(&files)
        .stderr(std::fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    let mut child = Kill(child);
    let stderr = || std::fs::read_to_string(&log).unwrap_or_default();
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let wait = |what: &str, f: &dyn Fn() -> bool| {
        let t = Instant::now();
        while !f() {
            assert!(t.elapsed() < TIMEOUT, "{what}\n{}", stderr());
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    let mut win = None;
    wait("kein Hauptfenster", &|| {
        find_titled(&conn, root, "JAM|Player").is_some()
    });
    std::thread::sleep(Duration::from_millis(500));
    if let Some(w) = find_titled(&conn, root, "JAM|Player") {
        win = Some(w);
    }
    let win = win.unwrap();
    let focus = |w: Window| {
        conn.set_input_focus(xproto::InputFocus::PARENT, w, x11rb::CURRENT_TIME)
            .unwrap();
        conn.flush().unwrap();
        std::thread::sleep(Duration::from_millis(150));
    };
    let rgb = |c: [u8; 4]| [c[0], c[1], c[2]];
    let (tx, ty, _, th) = testskin::PL_TABS;
    let tab_w = testskin::PL_TAB_W;
    let [_, active] = testskin::PL_TAB_FRAMES;
    let tab = |k: i32| {
        win_shot(&conn, win, (tx + k * tab_w + 3, ty + th / 2, 1, 1))
            .first()
            .copied()
    };
    let border = {
        let c = testskin::MENU_BORDER1;
        u32::from(c[2]) << 16 | u32::from(c[1]) << 8 | u32::from(c[0])
    };
    let (wx, wy) = origin(&conn, win, root);
    let (mx, my) = (wx + (tx + 10) as i16, wy + (ty + th / 2) as i16);
    let click = |x: i16, y: i16| {
        fake(&conn, root, "move", x, y);
        std::thread::sleep(Duration::from_millis(150));
        fake(&conn, root, "down", x, y);
        fake(&conn, root, "up", x, y);
        std::thread::sleep(Duration::from_millis(200));
    };
    // Kartenmenü der ersten Karte öffnen und Zeile `row` wählen
    let tab_menu = |row: usize| {
        std::thread::sleep(Duration::from_millis(300));
        fake(&conn, root, "move", mx + 1, my);
        fake(&conn, root, "move", mx, my);
        fake_right(&conn, root, mx, my, true);
        fake_right(&conn, root, mx, my, false);
        wait("kein Kartenmenü", &|| {
            root_shot(&conn, root, (mx, my, 1, 1))[0] == border
        });
        let (ix, iy) = menu_row(tab_menu_items(), mx, my, row);
        click(ix, iy);
    };
    wait("Karte „Default“ nicht aktiv", &|| {
        tab(0) == Some(rgb(active))
    });
    // Strg+N: neue Playlist, gezeigt
    focus(win);
    fake_key(&conn, root, XK_CONTROL_L, true);
    tap(&conn, root, 0x6e);
    fake_key(&conn, root, XK_CONTROL_L, false);
    wait("neue Karte nicht aktiv", &|| tab(1) == Some(rgb(active)));
    // F2: umbenennen
    tap(&conn, root, XK_F2);
    wait("kein Dialog „Playlist umbenennen“", &|| {
        find_titled(&conn, root, "Playlist umbenennen").is_some()
    });
    std::thread::sleep(Duration::from_millis(300));
    let dlg = find_titled(&conn, root, "Playlist umbenennen").unwrap();
    focus(dlg);
    for k in [0x72, 0x6f, 0x63, 0x6b] {
        tap(&conn, root, k);
    }
    tap(&conn, root, XK_RETURN);
    wait("Dialog bleibt offen", &|| {
        find_titled(&conn, root, "Playlist umbenennen").is_none()
    });
    // „Default“ exportieren (Kartenmenü, Zeile „Exportieren …“)
    focus(win);
    tab_menu(4);
    wait("keine Exportdatei", &|| export.exists());
    wait("Karte „Default“ nicht gewählt", &|| {
        tab(0) == Some(rgb(active))
    });
    // Strg+W: Nachfrage im Meldungsfenster „Playlist löschen“ (X3, Antwort 240), Knopf
    // „Löschen“ (420×170, Knöpfe 110×24 rechts unten: der erste bei 180…290, 139…163)
    focus(win);
    fake_key(&conn, root, XK_CONTROL_L, true);
    tap(&conn, root, 0x77);
    fake_key(&conn, root, XK_CONTROL_L, false);
    wait("keine Nachfrage", &|| {
        find_titled(&conn, root, "Playlist löschen").is_some()
    });
    std::thread::sleep(Duration::from_millis(300));
    let ask = find_titled(&conn, root, "Playlist löschen").unwrap();
    let (ax, ay) = origin(&conn, ask, root);
    click(ax + 235, ay + 151);
    wait("Nachfrage bleibt offen", &|| {
        find_titled(&conn, root, "Playlist löschen").is_none()
    });
    // nur noch „rock“; „Importieren …“ legt die exportierte Liste als zweite an
    focus(win);
    tab_menu(5);
    wait("importierte Karte nicht aktiv", &|| {
        tab(1) == Some(rgb(active))
    });
    // Beenden über den Knopf; Sitzung und Datei prüfen
    click(wx + 70, wy + 20);
    let t = Instant::now();
    let status = loop {
        if let Some(s) = child.0.try_wait().unwrap() {
            break s;
        }
        assert!(t.elapsed() < TIMEOUT, "nicht beendet:\n{}", stderr());
        std::thread::sleep(Duration::from_millis(100));
    };
    let err = stderr();
    assert!(status.success(), "{status:?}\n{err}");
    assert!(!err.contains("panicked"), "{err}");
    let text = std::fs::read_to_string(&export).unwrap();
    assert!(text.starts_with("#EXTM3U\n"), "{text}");
    assert!(
        text.contains("\nlieder mit Leerzeichen/Ä 1.wav\n"),
        "relativ: {text}"
    );
    assert_eq!(text.matches("#EXTINF:20,").count(), 3, "{text}");
    let st = jam_session::state::SessionState::load(&session)
        .unwrap()
        .unwrap();
    let json: String = st
        .to_json()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    let rock = json.find("\"name\":\"rock\"").expect(&json);
    let list = json.find("\"name\":\"ListeÄ\"").expect(&json);
    assert!(rock < list, "{json}");
    assert!(!json.contains("\"name\":\"Default\""), "{json}");
    assert_eq!(json.matches("Ä1.wav").count(), 1, "{json}");
    assert_eq!(json.matches(".wav").count(), 3, "{json}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// X7 (Smoke-Test 0.6.0): eine `.aimppl4` (UTF-16 LE mit BOM, CRLF; synthetisch) über
/// „Importieren …“ im Kartenmenü öffnen (`JAMPLAYER_TEST_CHOOSE`). Die neue Karte ist aktiv;
/// die Sitzung enthält die Playlist mit dem Namen aus `Name=`, den umgesetzten Pfaden (`Z:\` →
/// `/`) und dem nicht verfügbaren Eintrag (anderes Laufwerk) mit seinem Titel.
#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn smoke_import_aimppl4() {
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("test-gui: kein DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-x7-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let music = dir.join("lieder");
    std::fs::create_dir_all(&music).unwrap();
    let skin = dir.join("formulare.acs5");
    std::fs::write(&skin, testskin::acs5_forms()).unwrap();
    let files: Vec<_> = (1..=2)
        .map(|n| {
            let p = music.join(format!("Ä {n}.wav"));
            silent_wav(&p, 20);
            p
        })
        .collect();
    let z = |p: &std::path::Path| format!("Z:{}", p.display()).replace('/', "\\");
    let text = [
        "#-----SUMMARY-----#".to_string(),
        "Name=Aus der Referenz".into(),
        "PlaybackCursor=1".into(),
        String::new(),
        "#-----CONTENT-----#".into(),
        format!("-{}", z(&music)),
        format!("{}|Eins|Ich||||2026|1|||||||20000|", z(&files[0])),
        format!("{}|Zwei|Ich||||2026|2|||||||20000|", z(&files[1])),
        "D:\\Weg\\fehlt.wav|Fehlt|Jemand|Platte|||1999|4||||0|0|0|0|".into(),
    ]
    .join("\r\n")
        + "\r\n";
    let mut bytes = vec![0xFF, 0xFE];
    for u in text.encode_utf16() {
        bytes.extend_from_slice(&u.to_le_bytes());
    }
    let list = dir.join("Referenz.aimppl4");
    std::fs::write(&list, bytes).unwrap();
    // Startdatei: offene Sitzung mit „Default“
    let start = dir.join("Start.wav");
    silent_wav(&start, 20);
    let session = dir.join("sitzung.json");
    let log = dir.join("stderr.txt");
    let child = Command::new(env!("CARGO_BIN_EXE_jamplayer"))
        .env("LANG", "de_DE.UTF-8")
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES")
        .env("JAMPLAYER_TEST_CHOOSE", &list)
        .arg("--new-instance")
        .arg("--session")
        .arg(&session)
        .arg("--skin")
        .arg(&skin)
        .arg(&start)
        .stderr(std::fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    let mut child = Kill(child);
    let stderr = || std::fs::read_to_string(&log).unwrap_or_default();
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let wait = |what: &str, f: &dyn Fn() -> bool| {
        let t = Instant::now();
        while !f() {
            assert!(t.elapsed() < TIMEOUT, "{what}\n{}", stderr());
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    wait("kein Hauptfenster", &|| {
        find_titled(&conn, root, "JAM|Player").is_some()
    });
    std::thread::sleep(Duration::from_millis(500));
    let win = find_titled(&conn, root, "JAM|Player").unwrap();
    conn.set_input_focus(xproto::InputFocus::PARENT, win, x11rb::CURRENT_TIME)
        .unwrap();
    conn.flush().unwrap();
    let rgb = |c: [u8; 4]| [c[0], c[1], c[2]];
    let (tx, ty, _, th) = testskin::PL_TABS;
    let tab_w = testskin::PL_TAB_W;
    let [_, active] = testskin::PL_TAB_FRAMES;
    let tab = |k: i32| {
        win_shot(&conn, win, (tx + k * tab_w + 3, ty + th / 2, 1, 1))
            .first()
            .copied()
    };
    let border = {
        let c = testskin::MENU_BORDER1;
        u32::from(c[2]) << 16 | u32::from(c[1]) << 8 | u32::from(c[0])
    };
    let (wx, wy) = origin(&conn, win, root);
    let (mx, my) = (wx + (tx + 10) as i16, wy + (ty + th / 2) as i16);
    let click = |x: i16, y: i16| {
        fake(&conn, root, "move", x, y);
        std::thread::sleep(Duration::from_millis(150));
        fake(&conn, root, "down", x, y);
        fake(&conn, root, "up", x, y);
        std::thread::sleep(Duration::from_millis(200));
    };
    wait("Karte „Default“ nicht aktiv", &|| {
        tab(0) == Some(rgb(active))
    });
    // Kartenmenü der ersten Karte, Zeile 5 „Importieren …“
    std::thread::sleep(Duration::from_millis(300));
    fake(&conn, root, "move", mx + 1, my);
    fake(&conn, root, "move", mx, my);
    fake_right(&conn, root, mx, my, true);
    fake_right(&conn, root, mx, my, false);
    wait("kein Kartenmenü", &|| {
        root_shot(&conn, root, (mx, my, 1, 1))[0] == border
    });
    let (ix, iy) = menu_row(tab_menu_items(), mx, my, 5);
    click(ix, iy);
    wait("importierte Karte nicht aktiv", &|| {
        tab(1) == Some(rgb(active))
    });
    // Beenden über den Knopf; Sitzung prüfen
    click(wx + 70, wy + 20);
    let t = Instant::now();
    let status = loop {
        if let Some(s) = child.0.try_wait().unwrap() {
            break s;
        }
        assert!(t.elapsed() < TIMEOUT, "nicht beendet:\n{}", stderr());
        std::thread::sleep(Duration::from_millis(100));
    };
    let err = stderr();
    assert!(status.success(), "{status:?}\n{err}");
    assert!(!err.contains("panicked"), "{err}");
    let st = jam_session::state::SessionState::load(&session)
        .unwrap()
        .unwrap();
    let json = st.to_json();
    assert!(json.contains("\"Aus der Referenz\""), "{json}");
    for f in &files {
        assert!(json.contains(&*f.to_string_lossy()), "{json}");
    }
    assert!(json.contains("/Weg/fehlt.wav"), "{json}");
    assert!(json.contains("\"Fehlt\""), "{json}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// X3: Schlaftimer unter Xvfb mit simulierter Uhr (`JAMPLAYER_TEST_CLOCK_SPEED=60`: eine
/// Minute in einer Sekunde). Gespeicherte Einstellung „nach 1 Minute“; Hauptmenü
/// „Schlaftimer …“, im Dialog „Schlaftimer“ › (an), OK. Der Timer hält die laufende Wiedergabe
/// an (Protokoll mit `JAMPLAYER_DEBUG`); die gespeicherte Position bleibt danach stehen.
#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn sleep_timer_stops_playback() {
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("test-gui: kein DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-x3-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("lieder")).unwrap();
    let skin = dir.join("liste.acs5");
    std::fs::write(&skin, testskin::acs5_playlist()).unwrap();
    let files: Vec<_> = (1..=2)
        .map(|n| {
            let p = dir.join(format!("lieder/{n}.wav"));
            silent_wav(&p, 30);
            p
        })
        .collect();
    let session = dir.join("sitzung.json");
    let settings = jam_session::settings::Settings {
        sleep: jam_session::settings::SleepSettings {
            minutes: 1,
            ..Default::default()
        },
        ..Default::default()
    };
    settings
        .save(&jam_session::settings::path_for(&session))
        .unwrap();
    let log = dir.join("stderr.txt");
    let launched = Instant::now();
    let child = Command::new(env!("CARGO_BIN_EXE_jamplayer"))
        .env("LANG", "de_DE.UTF-8")
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES")
        .env("JAMPLAYER_TEST_CLOCK_SPEED", "60")
        .env("JAMPLAYER_DEBUG", "1")
        .arg("--new-instance")
        .arg("--session")
        .arg(&session)
        .arg("--skin")
        .arg(&skin)
        .args(&files)
        .stderr(std::fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    let mut child = Kill(child);
    let stderr = || std::fs::read_to_string(&log).unwrap_or_default();
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let wait = |what: &str, f: &dyn Fn() -> bool| {
        let t = Instant::now();
        while !f() {
            assert!(t.elapsed() < TIMEOUT, "{what}\n{}", stderr());
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    wait("kein Hauptfenster", &|| {
        find_titled(&conn, root, "JAM|Player").is_some()
    });
    std::thread::sleep(Duration::from_millis(500));
    let win = find_titled(&conn, root, "JAM|Player").unwrap();
    let (wx, wy) = origin(&conn, win, root);
    let click = |x: i16, y: i16| {
        fake(&conn, root, "move", x, y);
        std::thread::sleep(Duration::from_millis(150));
        fake(&conn, root, "down", x, y);
        fake(&conn, root, "up", x, y);
        std::thread::sleep(Duration::from_millis(200));
    };
    let border = {
        let c = testskin::MENU_BORDER1;
        u32::from(c[2]) << 16 | u32::from(c[1]) << 8 | u32::from(c[0])
    };
    // Hauptmenü am Knopf `MenuBtn` (60, 34, 20, 14): Menü bei (60, 48)
    click(wx + 70, wy + 41);
    let (mx, my) = (wx + 60, wy + 48);
    wait("kein Hauptmenü", &|| {
        root_shot(&conn, root, (mx, my, 1, 1))[0] == border
    });
    // Zeilen bis „Schlaftimer …“ wie `menus.rs` (Über, Einstellungen, —, Dateien, Ordner,
    // Adresse, Radio-Browser (Y3b), Podcasts und Podcast abonnieren (Y5), Aufnahme (Y3), —)
    use jam_skin_engine::menu::MenuItem;
    let items = vec![
        MenuItem::new("about", "Über JAM|Player"),
        MenuItem::new("settings", "Einstellungen …").shortcut("Strg+P"),
        MenuItem::separator(),
        MenuItem::new("open.files", "Dateien öffnen …"),
        MenuItem::new("open.folder", "Ordner öffnen …"),
        MenuItem::new("open.url", "Adresse öffnen …").shortcut("Strg+U"),
        MenuItem::new("radio.browser", "Radio-Browser …").shortcut("Strg+Umschalt+R"),
        MenuItem::new("podcasts", "Podcasts …").shortcut("Strg+Umschalt+P"),
        MenuItem::new("podcast.subscribe", "Podcast abonnieren …").shortcut("Strg+Umschalt+A"),
        MenuItem::new("radio.record", "Aufnahme starten")
            .shortcut("Strg+R")
            .enabled(false),
        MenuItem::separator(),
        MenuItem::new("sched.sleep", "Schlaftimer …").glyph(2),
        MenuItem::new("sched.alarm", "Wecker …"),
        MenuItem::separator(),
        MenuItem::new("quit", "Beenden"),
    ];
    let (ix, iy) = menu_row(items, mx, my, 11);
    click(ix, iy);
    wait("kein Dialog „Schlaftimer und Wecker“", &|| {
        find_titled(&conn, root, "Schlaftimer und Wecker").is_some()
    });
    std::thread::sleep(Duration::from_millis(300));
    let dlg = find_titled(&conn, root, "Schlaftimer und Wecker").unwrap();
    let (dx, dy) = origin(&conn, dlg, root);
    // Zeile „Schlaftimer“ (y 70, Feld 190…484): › bei 473; „OK“ bei (336, 437)
    click(dx + 473, dy + 81);
    click(dx + 336, dy + 437);
    wait("Dialog bleibt offen", &|| {
        find_titled(&conn, root, "Schlaftimer und Wecker").is_none()
    });
    wait("Schlaftimer löst nicht aus", &|| {
        stderr().contains("Schlaftimer ausgelöst: Wiedergabe anhalten")
    });
    let fired = launched.elapsed();
    // danach läuft nichts mehr: die Position bleibt stehen
    std::thread::sleep(Duration::from_secs(3));
    // Beenden über den Knopf `Exit` (60, 10, 20, 20)
    click(wx + 70, wy + 20);
    let t = Instant::now();
    let status = loop {
        if let Some(s) = child.0.try_wait().unwrap() {
            break s;
        }
        assert!(t.elapsed() < TIMEOUT, "nicht beendet:\n{}", stderr());
        std::thread::sleep(Duration::from_millis(100));
    };
    let err = stderr();
    assert!(status.success(), "{status:?}\n{err}");
    assert!(!err.contains("panicked"), "{err}");
    let st = jam_session::state::SessionState::load(&session)
        .unwrap()
        .unwrap();
    let pos = st.position();
    assert!(
        pos < fired + Duration::from_millis(500),
        "Position {pos:?} lief nach dem Anhalten ({fired:?}) weiter"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// X4: Konverter unter Xvfb. Zwei Titel (Sinus) gewählt (Strg+A), Rechtsklick →
/// „Konvertieren …“; im Dialog den Zielordner wählen (`JAMPLAYER_TEST_CHOOSE`), FLAC
/// (gespeicherte Einstellung mit Vorlage `%FileName%`), „Konvertieren“. Beide FLAC-Dateien
/// entstehen, dekodieren bitgleich zur Quelle; „In Playlist aufnehmen“ hängt sie an (Sitzung).
#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn convert_two_titles_to_flac() {
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("test-gui: kein DISPLAY, übersprungen");
        return;
    }
    let flac = jam_convert::Format::Flac { level: 5 };
    if !jam_convert::Encoders::detect().available(flac) {
        eprintln!("flac nicht gefunden (Paket flac) – übersprungen");
        return;
    }
    convert_two_titles("flac", "flac");
}

/// X7 (Smoke-Test 0.6.0): wie [`convert_two_titles_to_flac`], Ziel WAV (ohne externen
/// Encoder).
#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn smoke_convert_wav() {
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("test-gui: kein DISPLAY, übersprungen");
        return;
    }
    convert_two_titles("wav", "wav");
}

/// Ablauf von [`convert_two_titles_to_flac`] mit Zielformat `format` (Einstellung) und
/// Endung `ext`.
fn convert_two_titles(format: &str, ext: &str) {
    let dir = std::env::temp_dir().join(format!("jamplayer-x4-{ext}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("lieder")).unwrap();
    let skin = dir.join("liste.acs5");
    std::fs::write(&skin, testskin::acs5_playlist()).unwrap();
    let files: Vec<_> = (1..=2)
        .map(|n| {
            let p = dir.join(format!("lieder/{n}.wav"));
            tone_wav(&p, 3, 330.0 * f64::from(n), 0.4);
            p
        })
        .collect();
    let session = dir.join("sitzung.json");
    let target = dir.join("aus");
    let settings = jam_session::settings::Settings {
        convert: jam_session::settings::ConvertSettings {
            format: format.into(),
            template: "%FileName%".into(),
            ..Default::default()
        },
        ..Default::default()
    };
    settings
        .save(&jam_session::settings::path_for(&session))
        .unwrap();
    let log = dir.join("stderr.txt");
    let child = Command::new(env!("CARGO_BIN_EXE_jamplayer"))
        .env("LANG", "de_DE.UTF-8")
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES")
        .env("JAMPLAYER_TEST_CHOOSE", &target)
        .env("JAMPLAYER_DEBUG", "1")
        .arg("--new-instance")
        .arg("--session")
        .arg(&session)
        .arg("--skin")
        .arg(&skin)
        .args(&files)
        .stderr(std::fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    let mut child = Kill(child);
    let stderr = || std::fs::read_to_string(&log).unwrap_or_default();
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let wait = |what: &str, f: &dyn Fn() -> bool| {
        let t = Instant::now();
        while !f() {
            assert!(t.elapsed() < TIMEOUT, "{what}\n{}", stderr());
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    wait("kein Hauptfenster", &|| {
        find_titled(&conn, root, "JAM|Player").is_some()
    });
    std::thread::sleep(Duration::from_millis(500));
    let win = find_titled(&conn, root, "JAM|Player").unwrap();
    let (wx, wy) = origin(&conn, win, root);
    conn.set_input_focus(xproto::InputFocus::PARENT, win, x11rb::CURRENT_TIME)
        .unwrap();
    conn.flush().unwrap();
    let click = |x: i16, y: i16| {
        fake(&conn, root, "move", x, y);
        std::thread::sleep(Duration::from_millis(150));
        fake(&conn, root, "down", x, y);
        fake(&conn, root, "up", x, y);
        std::thread::sleep(Duration::from_millis(200));
    };
    let border = {
        let c = testskin::MENU_BORDER1;
        u32::from(c[2]) << 16 | u32::from(c[1]) << 8 | u32::from(c[0])
    };
    // Eintrag 1 (Mitte y 66) anklicken, Strg+A: beide gewählt
    let (mx, my) = (wx + 50, wy + 66);
    click(mx, my);
    fake_key(&conn, root, XK_CONTROL_L, true);
    fake_key(&conn, root, XK_A, true);
    fake_key(&conn, root, XK_A, false);
    fake_key(&conn, root, XK_CONTROL_L, false);
    std::thread::sleep(Duration::from_millis(300));
    // Kontextmenü an der Maus, Zeile 8 „Konvertieren …“ (H5d: nach „Deaktivieren“)
    fake_right(&conn, root, mx, my, true);
    fake_right(&conn, root, mx, my, false);
    wait("kein Kontextmenü", &|| {
        root_shot(&conn, root, (mx, my, 1, 1))[0] == border
    });
    let (ix, iy) = menu_row(context_menu_items(false), mx, my, 8);
    click(ix, iy);
    wait("kein Dialog „Konverter“", &|| {
        find_titled(&conn, root, "Konverter").is_some()
    });
    std::thread::sleep(Duration::from_millis(300));
    let dlg = find_titled(&conn, root, "Konverter").unwrap();
    let (dx, dy) = origin(&conn, dlg, root);
    // Zielordner (Zeile 6 seit F5: y 216…238, Feld ab x 170) → Testauswahl; „Konvertieren“
    // (220…370, 369…393)
    click(dx + 347, dy + 227);
    std::thread::sleep(Duration::from_millis(400));
    click(dx + 295, dy + 381);
    let outs: Vec<_> = (1..=2).map(|n| target.join(format!("{n}.{ext}"))).collect();
    wait("Zieldateien fehlen", &|| {
        outs.iter().all(|p| p.exists())
            && std::fs::read_dir(&target).is_ok_and(|d| {
                d.flatten()
                    .all(|e| e.path().extension().is_none_or(|x| x != "part"))
            })
    });
    // Ende abwarten (Fortschritt im Dialog), dann „In Playlist aufnehmen“ (erster Knopf)
    std::thread::sleep(Duration::from_millis(800));
    click(dx + 295, dy + 381);
    wait("Dialog bleibt offen", &|| {
        find_titled(&conn, root, "Konverter").is_none()
    });
    for (src, out) in files.iter().zip(&outs) {
        let decode = |p: &std::path::Path| {
            let (mut d, _) = jam_audio::FileDecoder::open(p, jam_core::TrackId(0)).unwrap();
            let mut v = Vec::new();
            while d.decode_next(&mut v).unwrap() {}
            v
        };
        assert!(
            decode(src) == decode(out),
            "{} nicht bitgleich",
            out.display()
        );
    }
    // Beenden über den Knopf `Exit` (60, 10, 20, 20)
    click(wx + 70, wy + 20);
    let t = Instant::now();
    let status = loop {
        if let Some(s) = child.0.try_wait().unwrap() {
            break s;
        }
        assert!(t.elapsed() < TIMEOUT, "nicht beendet:\n{}", stderr());
        std::thread::sleep(Duration::from_millis(100));
    };
    let err = stderr();
    assert!(status.success(), "{status:?}\n{err}");
    assert!(!err.contains("panicked"), "{err}");
    assert!(err.contains("Konverter: 2 Titel"), "{err}");
    let text = std::fs::read_to_string(&session).unwrap();
    for n in 1..=2 {
        assert!(text.contains(&format!("aus/{n}.{ext}")), "{text}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Text per XTEST tippen (ASCII; Zeichen der zweiten Ebene mit Umschalt).
fn type_text(conn: &RustConnection, root: Window, text: &str) {
    let setup = conn.setup();
    let (min, max) = (setup.min_keycode, setup.max_keycode);
    let map = conn
        .get_keyboard_mapping(min, max - min + 1)
        .unwrap()
        .reply()
        .unwrap();
    let per = map.keysyms_per_keycode as usize;
    for ch in text.chars() {
        let sym = u32::from(ch);
        let (k, col) = map
            .keysyms
            .chunks(per)
            .enumerate()
            .find_map(|(k, c)| c.iter().take(2).position(|&s| s == sym).map(|p| (k, p)))
            .expect("Zeichen in der Belegung");
        let code = min + k as u8;
        if col == 1 {
            fake_key(conn, root, XK_SHIFT_L, true);
        }
        for ty in [xproto::KEY_PRESS_EVENT, xproto::KEY_RELEASE_EVENT] {
            conn.xtest_fake_input(ty, code, 0, root, 0, 0, 0).unwrap();
            conn.flush().unwrap();
            std::thread::sleep(Duration::from_millis(40));
        }
        if col == 1 {
            fake_key(conn, root, XK_SHIFT_L, false);
        }
    }
}

/// Y1: Internetradio unter Xvfb gegen einen lokalen Testserver (127.0.0.1, eigene stille
/// WAV-Daten als `ICY 200 OK`-Strom mit `icy-metaint`). Strg+U öffnet „Adresse öffnen“,
/// Adresse tippen, Eingabe: der Eintrag spielt, die Anzeige zeigt den ICY-Titel (Interpret und
/// Titel getrennt, Bitrate aus `icy-br`) und danach dessen Wechsel (Protokoll mit
/// `JAMPLAYER_DEBUG`); die gespeicherte Sitzung enthält die Adresse.
#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn radio_open_address_shows_icy_titles() {
    use std::io::{Read, Write};
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("test-gui: kein DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-y1-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let skin = dir.join("liste.acs5");
    std::fs::write(&skin, testskin::acs5_playlist()).unwrap();
    let start = dir.join("Start.wav");
    silent_wav(&start, 30);
    let wav = dir.join("strom.wav");
    silent_wav(&wav, 40);
    // Strom: 176 400 Byte/s; Titel 1 für die ersten 2,5 s, danach Titel 2
    let audio = std::fs::read(&wav).unwrap();
    const METAINT: usize = 16_000;
    let mut body = Vec::new();
    for (k, c) in audio.chunks(METAINT).enumerate() {
        body.extend_from_slice(c);
        if c.len() == METAINT {
            let t = if k < 27 {
                "Testband - Erstes Lied"
            } else {
                "Testband - Zweites Lied"
            };
            let text = format!("StreamTitle='{t}';");
            let n = text.len().div_ceil(16);
            body.push(n as u8);
            let mut b = text.into_bytes();
            b.resize(n * 16, 0);
            body.extend(b);
        }
    }
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let body = std::sync::Arc::new(body);
    std::thread::spawn(move || {
        for s in listener.incoming() {
            let Ok(mut s) = s else { continue };
            let body = body.clone();
            std::thread::spawn(move || {
                let mut head = Vec::new();
                let mut b = [0u8; 1];
                while !head.ends_with(b"\r\n\r\n") {
                    if s.read(&mut b).unwrap_or(0) == 0 {
                        return;
                    }
                    head.push(b[0]);
                }
                let _ = write!(
                    s,
                    "ICY 200 OK\r\nicy-name: Eigener Testsender\r\nicy-br: 1411\r\n\
                     icy-metaint: {METAINT}\r\ncontent-type: audio/wav\r\n\r\n"
                );
                for c in body.chunks(4096) {
                    if s.write_all(c).is_err() {
                        return;
                    }
                }
            });
        }
    });
    let session = dir.join("sitzung.json");
    let log = dir.join("stderr.txt");
    let child = Command::new(env!("CARGO_BIN_EXE_jamplayer"))
        .env("LANG", "de_DE.UTF-8")
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES")
        .env("JAMPLAYER_DEBUG", "1")
        .arg("--new-instance")
        .arg("--session")
        .arg(&session)
        .arg("--skin")
        .arg(&skin)
        .arg(&start)
        .stderr(std::fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    let mut child = Kill(child);
    let stderr = || std::fs::read_to_string(&log).unwrap_or_default();
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let wait = |what: &str, f: &dyn Fn() -> bool| {
        let t = Instant::now();
        while !f() {
            assert!(t.elapsed() < TIMEOUT, "{what}\n{}", stderr());
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    wait("kein Hauptfenster", &|| find_window(&conn, root).is_some());
    std::thread::sleep(Duration::from_millis(800));
    let win = find_window(&conn, root).unwrap();
    conn.set_input_focus(xproto::InputFocus::PARENT, win, x11rb::CURRENT_TIME)
        .unwrap();
    conn.flush().unwrap();
    // Strg+U: Dialog „Adresse öffnen“; Escape schließt ihn (F6b, Bedienprobe 414: ohne
    // Fenstermanager bekommt der Dialog die Tastatur selbst)
    fake_key(&conn, root, XK_CONTROL_L, true);
    tap(&conn, root, 0x75);
    fake_key(&conn, root, XK_CONTROL_L, false);
    wait("kein Dialog „Adresse öffnen“", &|| {
        find_titled(&conn, root, "Adresse öffnen").is_some()
    });
    std::thread::sleep(Duration::from_millis(500));
    tap(&conn, root, XK_ESCAPE);
    wait("Escape schließt den Dialog nicht", &|| {
        find_titled(&conn, root, "Adresse öffnen").is_none()
    });
    conn.set_input_focus(xproto::InputFocus::PARENT, win, x11rb::CURRENT_TIME)
        .unwrap();
    conn.flush().unwrap();
    std::thread::sleep(Duration::from_millis(200));
    fake_key(&conn, root, XK_CONTROL_L, true);
    tap(&conn, root, 0x75);
    fake_key(&conn, root, XK_CONTROL_L, false);
    wait("kein Dialog „Adresse öffnen“", &|| {
        find_titled(&conn, root, "Adresse öffnen").is_some()
    });
    // F6b: der Dialog nimmt die Tastatur selbst (auch ohne Fenstermanager)
    std::thread::sleep(Duration::from_millis(500));
    // ohne Schema: http:// wird ergänzt
    type_text(&conn, root, &format!("127.0.0.1:{port}/live"));
    tap(&conn, root, XK_RETURN);
    wait("Dialog bleibt offen", &|| {
        find_titled(&conn, root, "Adresse öffnen").is_none()
    });
    wait("ICY-Titel 1 nicht angezeigt", &|| {
        stderr().contains("Anzeige Radio: „Testband“ – „Erstes Lied“, 1411 kbit/s")
    });
    wait("Wechsel des ICY-Titels nicht angezeigt", &|| {
        stderr().contains("Anzeige Radio: „Testband“ – „Zweites Lied“, 1411 kbit/s")
    });
    // Beenden über den Knopf `Exit` (60, 10, 20, 20); Sitzung enthält die Adresse
    let (wx, wy) = origin(&conn, win, root);
    fake(&conn, root, "move", wx + 70, wy + 20);
    std::thread::sleep(Duration::from_millis(150));
    fake(&conn, root, "down", wx + 70, wy + 20);
    fake(&conn, root, "up", wx + 70, wy + 20);
    let t = Instant::now();
    while child.0.try_wait().unwrap().is_none() {
        assert!(t.elapsed() < TIMEOUT, "nicht beendet\n{}", stderr());
        std::thread::sleep(Duration::from_millis(100));
    }
    let json = std::fs::read_to_string(&session).unwrap();
    let want = format!("{}127.0.0.1:{port}/live", "http://");
    assert!(json.contains(&want), "{json}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// MPEG-TS mit stillen MP3-Rahmen (MPEG-1, 44,1 kHz mono, 128 kbit/s, leere Hauptdaten): PAT,
/// PMT (Audio-PID 0x101), PES-Pakete. Eigene Testdaten für HLS (Y2).
fn silent_mp3_ts(frames: usize) -> Vec<u8> {
    let mut audio = Vec::new();
    for _ in 0..frames {
        audio.extend_from_slice(&[0xFF, 0xFB, 0x90, 0xC0]);
        audio.resize(audio.len() + 417 - 4, 0);
    }
    let mut out = Vec::new();
    let mut cc = [0u8; 3];
    let mut packet = |out: &mut Vec<u8>, pid: u16, pusi: bool, data: &[u8], k: usize| {
        let mut p = vec![
            0x47,
            (if pusi { 0x40 } else { 0 }) | (pid >> 8) as u8,
            pid as u8,
        ];
        if data.len() >= 184 {
            p.push(0x10 | (cc[k] & 0x0F));
            p.extend_from_slice(&data[..184]);
        } else {
            p.push(0x30 | (cc[k] & 0x0F));
            let fill = 184 - data.len() - 1;
            p.push(fill as u8);
            if fill > 0 {
                p.push(0);
                p.extend(std::iter::repeat_n(0xFF, fill - 1));
            }
            p.extend_from_slice(data);
        }
        cc[k] = cc[k].wrapping_add(1);
        out.extend_from_slice(&p);
        data.len().min(184)
    };
    packet(
        &mut out,
        0,
        true,
        &[
            0, 0x00, 0xB0, 13, 0, 1, 0xC1, 0, 0, 0, 1, 0xE1, 0x00, 0, 0, 0, 0,
        ],
        0,
    );
    packet(
        &mut out,
        0x100,
        true,
        &[
            0, 0x02, 0xB0, 18, 0, 1, 0xC1, 0, 0, 0xE1, 0x01, 0xF0, 0, 0x03, 0xE1, 0x01, 0xF0, 0, 0,
            0, 0, 0,
        ],
        1,
    );
    for chunk in audio.chunks(3000) {
        let mut d = vec![0, 0, 1, 0xC0, 0, 0, 0x80, 0x80, 5, 0x21, 0, 1, 0, 1];
        d.extend_from_slice(chunk);
        let mut pos = 0;
        let mut first = true;
        while pos < d.len() {
            pos += packet(&mut out, 0x101, first, &d[pos..], 2);
            first = false;
        }
    }
    out
}

/// Y2: HLS unter Xvfb gegen einen lokalen Testserver (127.0.0.1, eigene TS-Segmente mit
/// stillen MP3-Rahmen, live fortgeschrieben). Strg+U, Adresse der Master-Playlist tippen,
/// Eingabe: während der verzögerten Antwort zeigt die Anzeige „Verbinde …“ (Fenster bleibt
/// bedienbar), danach spielt der Sender mit dem Titel aus `#EXTINF` und dessen Wechsel
/// (Protokoll mit `JAMPLAYER_DEBUG`).
#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn hls_open_address_plays_with_title() {
    use std::io::{Read, Write};
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("test-gui: kein DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-y2-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let skin = dir.join("liste.acs5");
    std::fs::write(&skin, testskin::acs5_playlist()).unwrap();
    let start = dir.join("Start.wav");
    silent_wav(&start, 30);
    let segment = std::sync::Arc::new(silent_mp3_ts(76));
    let t0 = std::sync::Arc::new(std::sync::Mutex::new(None::<Instant>));
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for s in listener.incoming() {
            let Ok(mut s) = s else { continue };
            let segment = segment.clone();
            let t0 = t0.clone();
            std::thread::spawn(move || {
                let mut head = Vec::new();
                let mut b = [0u8; 1];
                while !head.ends_with(b"\r\n\r\n") {
                    if s.read(&mut b).unwrap_or(0) == 0 {
                        return;
                    }
                    head.push(b[0]);
                }
                let head = String::from_utf8_lossy(&head).into_owned();
                let path = head.split_whitespace().nth(1).unwrap_or("/").to_owned();
                let (ct, body): (&str, Vec<u8>) = match path.as_str() {
                    "/hls/master.m3u8" => {
                        // verzögert: „Verbinde …“ muss sichtbar sein
                        std::thread::sleep(Duration::from_millis(1500));
                        (
                            "application/vnd.apple.mpegurl",
                            b"#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=128000\nlive.m3u8\n".to_vec(),
                        )
                    }
                    "/hls/live.m3u8" => {
                        let t = *t0.lock().unwrap().get_or_insert_with(Instant::now);
                        let avail = 3 + t.elapsed().as_secs() / 2;
                        let first = avail.saturating_sub(4);
                        let mut p = format!(
                            "#EXTM3U\n#EXT-X-TARGETDURATION:2\n#EXT-X-MEDIA-SEQUENCE:{first}\n"
                        );
                        for k in first..avail {
                            let title = if k < 2 { "Erstes" } else { "Zweites" };
                            p.push_str(&format!("#EXTINF:2.0,HLS Band - {title}\ns{k}.ts\n"));
                        }
                        ("application/vnd.apple.mpegurl", p.into_bytes())
                    }
                    p if p.starts_with("/hls/s") => ("video/mp2t", segment.to_vec()),
                    _ => {
                        let _ = s.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
                        return;
                    }
                };
                let _ = write!(
                    s,
                    "HTTP/1.1 200 OK\r\nContent-Type: {ct}\r\nContent-Length: {}\r\n\r\n",
                    body.len()
                );
                let _ = s.write_all(&body);
            });
        }
    });
    let session = dir.join("sitzung.json");
    let log = dir.join("stderr.txt");
    let child = Command::new(env!("CARGO_BIN_EXE_jamplayer"))
        .env("LANG", "de_DE.UTF-8")
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES")
        .env("JAMPLAYER_DEBUG", "1")
        .arg("--new-instance")
        .arg("--session")
        .arg(&session)
        .arg("--skin")
        .arg(&skin)
        .arg(&start)
        .stderr(std::fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    let mut child = Kill(child);
    let stderr = || std::fs::read_to_string(&log).unwrap_or_default();
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let wait = |what: &str, f: &dyn Fn() -> bool| {
        let t = Instant::now();
        while !f() {
            assert!(t.elapsed() < TIMEOUT, "{what}\n{}", stderr());
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    wait("kein Hauptfenster", &|| find_window(&conn, root).is_some());
    std::thread::sleep(Duration::from_millis(800));
    let win = find_window(&conn, root).unwrap();
    conn.set_input_focus(xproto::InputFocus::PARENT, win, x11rb::CURRENT_TIME)
        .unwrap();
    conn.flush().unwrap();
    fake_key(&conn, root, XK_CONTROL_L, true);
    tap(&conn, root, 0x75);
    fake_key(&conn, root, XK_CONTROL_L, false);
    wait("kein Dialog „Adresse öffnen“", &|| {
        find_titled(&conn, root, "Adresse öffnen").is_some()
    });
    std::thread::sleep(Duration::from_millis(300));
    let dlg = find_titled(&conn, root, "Adresse öffnen").unwrap();
    conn.set_input_focus(xproto::InputFocus::PARENT, dlg, x11rb::CURRENT_TIME)
        .unwrap();
    conn.flush().unwrap();
    std::thread::sleep(Duration::from_millis(200));
    type_text(&conn, root, &format!("127.0.0.1:{port}/hls/master.m3u8"));
    tap(&conn, root, XK_RETURN);
    wait("„Verbinde …“ nicht angezeigt", &|| {
        stderr().contains("Anzeige Radio: „“ – „Verbinde …“")
    });
    wait("HLS-Titel nicht angezeigt", &|| {
        stderr().contains("Anzeige Radio: „HLS Band“ – „Erstes“, 128 kbit/s")
    });
    wait("Wechsel des HLS-Titels nicht angezeigt", &|| {
        stderr().contains("Anzeige Radio: „HLS Band“ – „Zweites“, 128 kbit/s")
    });
    // die Adresse steht in den letzten Adressen (settings.json)
    let settings = std::fs::read_to_string(jam_session::settings::path_for(&session)).unwrap();
    assert!(settings.contains("/hls/master.m3u8"), "{settings}");
    let (wx, wy) = origin(&conn, win, root);
    fake(&conn, root, "move", wx + 70, wy + 20);
    std::thread::sleep(Duration::from_millis(150));
    fake(&conn, root, "down", wx + 70, wy + 20);
    fake(&conn, root, "up", wx + 70, wy + 20);
    let t = Instant::now();
    while child.0.try_wait().unwrap().is_none() {
        assert!(t.elapsed() < TIMEOUT, "nicht beendet\n{}", stderr());
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Y3: Stream-Aufnahme unter Xvfb. Lokaler ICY-Sender (stille MP3-Rahmen, 16 kB/s) mit zwei
/// Titeln; Strg+U öffnet ihn, Strg+R startet die Aufnahme mitten im ersten Titel, nach dem
/// Wechsel zum zweiten stoppt Strg+R sie wieder. Im Zielordner aus `settings.json` liegen
/// genau zwei Dateien (Vorgabe-Vorlage `%Station%/%Artist% - %Title%`), keine `.part`.
#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn radio_record_two_titles() {
    use std::io::{Read, Write};
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("test-gui: kein DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-y3-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let skin = dir.join("liste.acs5");
    std::fs::write(&skin, testskin::acs5_playlist()).unwrap();
    let start = dir.join("Start.wav");
    silent_wav(&start, 30);
    let target = dir.join("aufnahmen");
    std::fs::write(
        dir.join("settings.json"),
        format!("{{\"record\": {{\"folder\": \"{}\"}}}}", target.display()),
    )
    .unwrap();
    // 128 kbit/s: 417 Byte je Rahmen, etwa 38 Rahmen je Sekunde; Metadaten alle 4000 Byte
    const METAINT: usize = 4000;
    let mut audio = Vec::new();
    for _ in 0..38 * 40 {
        audio.extend_from_slice(&[0xFF, 0xFB, 0x90, 0xC0]);
        audio.resize(audio.len() + 417 - 4, 0);
    }
    let mut body = Vec::new();
    for (k, c) in audio.chunks(METAINT).enumerate() {
        body.extend_from_slice(c);
        if c.len() == METAINT {
            // erster Titel etwa 4 s, dann der zweite
            let t = if k < 16 {
                "Testband - Erstes Lied"
            } else {
                "Testband - Zweites Lied"
            };
            let text = format!("StreamTitle='{t}';");
            let n = text.len().div_ceil(16);
            body.push(n as u8);
            let mut b = text.into_bytes();
            b.resize(n * 16, 0);
            body.extend(b);
        }
    }
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let body = std::sync::Arc::new(body);
    std::thread::spawn(move || {
        for s in listener.incoming() {
            let Ok(mut s) = s else { continue };
            let body = body.clone();
            std::thread::spawn(move || {
                let mut head = Vec::new();
                let mut b = [0u8; 1];
                while !head.ends_with(b"\r\n\r\n") {
                    if s.read(&mut b).unwrap_or(0) == 0 {
                        return;
                    }
                    head.push(b[0]);
                }
                let _ = write!(
                    s,
                    "ICY 200 OK\r\nicy-name: Eigener Testsender\r\nicy-br: 128\r\n\
                     icy-metaint: {METAINT}\r\ncontent-type: audio/mpeg\r\n\r\n"
                );
                // etwa in Echtzeit (16 kB/s)
                for c in body.chunks(1600) {
                    if s.write_all(c).is_err() {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
            });
        }
    });
    let session = dir.join("sitzung.json");
    let log = dir.join("stderr.txt");
    let child = Command::new(env!("CARGO_BIN_EXE_jamplayer"))
        .env("LANG", "de_DE.UTF-8")
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES")
        .env("JAMPLAYER_DEBUG", "1")
        .arg("--new-instance")
        .arg("--session")
        .arg(&session)
        .arg("--skin")
        .arg(&skin)
        .arg(&start)
        .stderr(std::fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    let mut child = Kill(child);
    let stderr = || std::fs::read_to_string(&log).unwrap_or_default();
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let wait = |what: &str, f: &dyn Fn() -> bool| {
        let t = Instant::now();
        while !f() {
            assert!(t.elapsed() < TIMEOUT, "{what}\n{}", stderr());
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    wait("kein Hauptfenster", &|| find_window(&conn, root).is_some());
    std::thread::sleep(Duration::from_millis(800));
    let win = find_window(&conn, root).unwrap();
    let focus_main = || {
        conn.set_input_focus(xproto::InputFocus::PARENT, win, x11rb::CURRENT_TIME)
            .unwrap();
        conn.flush().unwrap();
        std::thread::sleep(Duration::from_millis(150));
    };
    let ctrl = |key: u32| {
        fake_key(&conn, root, XK_CONTROL_L, true);
        tap(&conn, root, key);
        fake_key(&conn, root, XK_CONTROL_L, false);
    };
    focus_main();
    // Strg+U: Dialog „Adresse öffnen“
    ctrl(0x75);
    wait("kein Dialog „Adresse öffnen“", &|| {
        find_titled(&conn, root, "Adresse öffnen").is_some()
    });
    std::thread::sleep(Duration::from_millis(300));
    let dlg = find_titled(&conn, root, "Adresse öffnen").unwrap();
    conn.set_input_focus(xproto::InputFocus::PARENT, dlg, x11rb::CURRENT_TIME)
        .unwrap();
    conn.flush().unwrap();
    std::thread::sleep(Duration::from_millis(200));
    type_text(&conn, root, &format!("127.0.0.1:{port}/live"));
    tap(&conn, root, XK_RETURN);
    wait("Dialog bleibt offen", &|| {
        find_titled(&conn, root, "Adresse öffnen").is_none()
    });
    wait("ICY-Titel 1 nicht angezeigt", &|| {
        stderr().contains("Anzeige Radio: „Testband“ – „Erstes Lied“")
    });
    // Strg+R: Aufnahme starten (mitten im ersten Titel)
    focus_main();
    ctrl(0x72);
    wait("Aufnahme nicht gestartet", &|| {
        stderr().contains("Aufnahme gestartet")
    });
    wait("zweiter Titel wird nicht aufgenommen", &|| {
        stderr().contains("Testband - Zweites Lied.mp3")
    });
    std::thread::sleep(Duration::from_millis(500));
    // Strg+R: Aufnahme beenden
    focus_main();
    ctrl(0x72);
    wait("Aufnahme nicht beendet", &|| {
        stderr().contains("Aufnahme beendet")
    });
    let station = target.join("Eigener Testsender");
    let mut names: Vec<String> = std::fs::read_dir(&station)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(
        names,
        ["Testband - Erstes Lied.mp3", "Testband - Zweites Lied.mp3"],
        "{}",
        stderr()
    );
    for n in &names {
        let len = std::fs::metadata(station.join(n)).unwrap().len();
        assert!(len > 4000, "{n}: {len} Byte");
    }
    // Beenden über den Knopf `Exit` (60, 10, 20, 20)
    let (wx, wy) = origin(&conn, win, root);
    fake(&conn, root, "move", wx + 70, wy + 20);
    std::thread::sleep(Duration::from_millis(150));
    fake(&conn, root, "down", wx + 70, wy + 20);
    fake(&conn, root, "up", wx + 70, wy + 20);
    let t = Instant::now();
    while child.0.try_wait().unwrap().is_none() {
        assert!(t.elapsed() < TIMEOUT, "nicht beendet\n{}", stderr());
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Y3b: Radio-Browser gegen eine eigene Attrappe (127.0.0.1, `JAMPLAYER_RADIOBROWSER`):
/// Strg+Umschalt+R öffnet das Fenster, Suche, Doppelklick spielt den Attrappen-Sender, sein
/// ICY-Titel erscheint, der Abruf wird gemeldet und das Logo landet im Plattenspeicher.
#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn radio_browser_search_and_play() {
    use std::io::{Read, Write};
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("test-gui: kein DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-y3b-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let skin = dir.join("liste.acs5");
    std::fs::write(&skin, testskin::acs5_playlist()).unwrap();
    let start = dir.join("Start.wav");
    silent_wav(&start, 30);
    // Sender: MP3-Rahmen mit ICY-Titel
    const METAINT: usize = 4000;
    let mut body = Vec::new();
    for _ in 0..200 {
        let mut c = Vec::new();
        while c.len() < METAINT {
            c.extend_from_slice(&[0xFF, 0xFB, 0x90, 0xC0]);
            c.resize(c.len() + 417 - 4, 0);
        }
        c.truncate(METAINT);
        body.extend(c);
        let text = "StreamTitle='Attrappenband - Radiolied';";
        let n = text.len().div_ceil(16);
        body.push(n as u8);
        let mut b = text.as_bytes().to_vec();
        b.resize(n * 16, 0);
        body.extend(b);
    }
    let body = std::sync::Arc::new(body);
    type Handler = std::sync::Arc<dyn Fn(&str, &mut std::net::TcpStream) + Send + Sync>;
    let serve = |handler: Handler| {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for s in l.incoming() {
                let Ok(mut s) = s else { continue };
                let h = handler.clone();
                std::thread::spawn(move || {
                    let mut head = Vec::new();
                    let mut b = [0u8; 1];
                    while !head.ends_with(b"\r\n\r\n") {
                        if s.read(&mut b).unwrap_or(0) == 0 {
                            return;
                        }
                        head.push(b[0]);
                    }
                    let head = String::from_utf8_lossy(&head).into_owned();
                    let path = head.split_whitespace().nth(1).unwrap_or("").to_owned();
                    h(&path, &mut s);
                });
            }
        });
        port
    };
    let stream_port = serve(std::sync::Arc::new(move |_p, s| {
        let _ = write!(
            s,
            "ICY 200 OK\r\nicy-name: Attrappe ICY\r\nicy-br: 128\r\n\
             icy-metaint: {METAINT}\r\ncontent-type: audio/mpeg\r\n\r\n"
        );
        for c in body.chunks(1600) {
            if s.write_all(c).is_err() {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }));
    let log = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let lg = log.clone();
    let api_port = std::sync::Arc::new(std::sync::Mutex::new(0u16));
    let ap = api_port.clone();
    let logo: Vec<u8> = {
        let px: Vec<u8> = (0..16 * 16).flat_map(|_| [200u8, 30, 30, 255]).collect();
        jam_render::encode_png(16, 16, &px).unwrap()
    };
    let port = serve(std::sync::Arc::new(move |p, s| {
        lg.lock().unwrap().push(p.to_owned());
        let api = *ap.lock().unwrap();
        let (ctype, data): (&str, Vec<u8>) = if p.starts_with("/json/stations/search") {
            let j = format!(
                r#"[{{"stationuuid":"u-gui","name":"Attrappen-Sender",
                "url":"http://127.0.0.1:{stream_port}/live","url_resolved":"http://127.0.0.1:{stream_port}/live",
                "codec":"MP3","bitrate":128,"hls":0,"favicon":"http://127.0.0.1:{api}/logo.png",
                "tags":"eigen","countrycode":"DE","language":"deutsch","votes":1,"clickcount":2,
                "lastcheckok":1}}]"#
            );
            ("application/json", j.into_bytes())
        } else if p.starts_with("/json/url/") {
            ("application/json", br#"{"ok":"true"}"#.to_vec())
        } else if p == "/logo.png" {
            ("image/png", logo.clone())
        } else {
            ("application/json", b"[]".to_vec())
        };
        let _ = write!(
            s,
            "HTTP/1.0 200 OK\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\n\r\n",
            data.len()
        );
        let _ = s.write_all(&data);
    }));
    *api_port.lock().unwrap() = port;
    let session = dir.join("sitzung.json");
    let stderr_file = dir.join("stderr.txt");
    let cache = dir.join("cache");
    let child = Command::new(env!("CARGO_BIN_EXE_jamplayer"))
        .env("LANG", "de_DE.UTF-8")
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES")
        .env("JAMPLAYER_DEBUG", "1")
        .env("JAMPLAYER_RADIOBROWSER", format!("http://127.0.0.1:{port}"))
        .env("XDG_CACHE_HOME", &cache)
        .arg("--new-instance")
        .arg("--session")
        .arg(&session)
        .arg("--skin")
        .arg(&skin)
        .arg(&start)
        .stderr(std::fs::File::create(&stderr_file).unwrap())
        .spawn()
        .unwrap();
    let mut child = Kill(child);
    let stderr = || std::fs::read_to_string(&stderr_file).unwrap_or_default();
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let wait = |what: &str, f: &dyn Fn() -> bool| {
        let t = Instant::now();
        while !f() {
            assert!(t.elapsed() < TIMEOUT, "{what}\n{}", stderr());
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    wait("kein Hauptfenster", &|| find_window(&conn, root).is_some());
    std::thread::sleep(Duration::from_millis(800));
    let win = find_window(&conn, root).unwrap();
    conn.set_input_focus(xproto::InputFocus::PARENT, win, x11rb::CURRENT_TIME)
        .unwrap();
    conn.flush().unwrap();
    std::thread::sleep(Duration::from_millis(150));
    // Strg+Umschalt+R
    fake_key(&conn, root, XK_CONTROL_L, true);
    fake_key(&conn, root, XK_SHIFT_L, true);
    tap(&conn, root, 0x72);
    fake_key(&conn, root, XK_SHIFT_L, false);
    fake_key(&conn, root, XK_CONTROL_L, false);
    wait("kein Fenster „Radio-Browser“", &|| {
        find_titled(&conn, root, "Radio-Browser").is_some()
    });
    std::thread::sleep(Duration::from_millis(400));
    let dlg = find_titled(&conn, root, "Radio-Browser").unwrap();
    conn.set_input_focus(xproto::InputFocus::PARENT, dlg, x11rb::CURRENT_TIME)
        .unwrap();
    conn.flush().unwrap();
    std::thread::sleep(Duration::from_millis(200));
    // Suchfeld hat den Fokus: tippen, Eingabe
    type_text(&conn, root, "Attrappe");
    tap(&conn, root, XK_RETURN);
    wait("keine Suchergebnisse", &|| {
        stderr().contains("Radio-Browser: 1 Sender (Search)")
    });
    assert!(
        log.lock()
            .unwrap()
            .iter()
            .any(|p| p.starts_with("/json/stations/search?name=Attrappe")),
        "{:?}",
        log.lock().unwrap()
    );
    // Doppelklick auf die erste Zeile (Liste ab y = 146, Zeilen 44 px)
    let (dx, dy) = origin(&conn, dlg, root);
    let (x, y) = (dx + 320, dy + 146 + 22);
    fake(&conn, root, "move", x, y);
    fake(&conn, root, "down", x, y);
    fake(&conn, root, "up", x, y);
    fake(&conn, root, "down", x, y);
    fake(&conn, root, "up", x, y);
    wait("Sender nicht gestartet", &|| {
        stderr().contains("Radio-Browser: spiele „Attrappen-Sender“")
    });
    wait("ICY-Titel nicht angezeigt", &|| {
        stderr().contains("Anzeige Radio: „Attrappenband“ – „Radiolied“")
    });
    wait("Abruf nicht gemeldet", &|| {
        log.lock().unwrap().iter().any(|p| p == "/json/url/u-gui")
    });
    let logos = cache.join("jamplayer").join("radio-logos");
    wait("Logo nicht im Plattenspeicher", &|| {
        std::fs::read_dir(&logos).is_ok_and(|d| {
            d.flatten()
                .any(|e| e.path().extension().is_some_and(|x| x == "logo"))
        })
    });
    // Escape schließt das Fenster
    tap(&conn, root, XK_ESCAPE);
    wait("Fenster bleibt offen", &|| {
        find_titled(&conn, root, "Radio-Browser").is_none()
    });
    // Beenden über den Knopf `Exit` (60, 10, 20, 20)
    let (wx, wy) = origin(&conn, win, root);
    fake(&conn, root, "move", wx + 70, wy + 20);
    std::thread::sleep(Duration::from_millis(150));
    fake(&conn, root, "down", wx + 70, wy + 20);
    fake(&conn, root, "up", wx + 70, wy + 20);
    let t = Instant::now();
    while child.0.try_wait().unwrap().is_none() {
        assert!(t.elapsed() < TIMEOUT, "nicht beendet\n{}", stderr());
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Y4: Scrobbling gegen eine ListenBrainz-Attrappe (127.0.0.1). Token liegt in
/// `scrobble-credentials.json`; der Dienst wird auf der Einstellungsseite „Scrobbling“
/// eingeschaltet. Mit beschleunigter Uhr (`JAMPLAYER_SCROBBLE_SPEED`) kommen „spielt gerade“
/// und danach der gehörte Titel (`single`) an.
#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn scrobble_listenbrainz_mock() {
    use std::io::{BufRead, BufReader, Read, Write};
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("test-gui: kein DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-y4-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("lieder")).unwrap();
    let skin = dir.join("liste.acs5");
    std::fs::write(&skin, testskin::acs5_playlist()).unwrap();
    // 120 s still, mit Interpret und Titel (LIST/INFO)
    let song = dir.join("lieder/lied.wav");
    silent_wav(&song, 120);
    {
        let mut v = std::fs::read(&song).unwrap();
        let sub = |id: &[u8; 4], s: &str| {
            let mut d = s.as_bytes().to_vec();
            d.push(0);
            if d.len() % 2 == 1 {
                d.push(0);
            }
            let mut c = id.to_vec();
            c.extend_from_slice(&(d.len() as u32).to_le_bytes());
            c.extend(d);
            c
        };
        let mut list = b"INFO".to_vec();
        list.extend(sub(b"IART", "Attrappenband"));
        list.extend(sub(b"INAM", "Hörprobe"));
        v.extend_from_slice(b"LIST");
        v.extend_from_slice(&(list.len() as u32).to_le_bytes());
        v.extend(list);
        let riff = (v.len() - 8) as u32;
        v[4..8].copy_from_slice(&riff.to_le_bytes());
        std::fs::write(&song, v).unwrap();
    }
    // Attrappe: merkt sich die Rümpfe von submit-listens
    let log = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let lg = log.clone();
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let Ok(mut s) = s else { continue };
            let mut rd = BufReader::new(s.try_clone().unwrap());
            let mut head = Vec::new();
            loop {
                let mut line = String::new();
                if rd.read_line(&mut line).unwrap_or(0) == 0 || line.trim().is_empty() {
                    break;
                }
                head.push(line);
            }
            let len: usize = head
                .iter()
                .find_map(|l| {
                    l.to_ascii_lowercase()
                        .strip_prefix("content-length:")
                        .map(|v| v.trim().parse().unwrap_or(0))
                })
                .unwrap_or(0);
            let mut body = vec![0; len];
            let _ = rd.read_exact(&mut body);
            let ok = head.iter().any(|l| l.trim() == "Authorization: Token gut");
            if head.first().is_some_and(|l| l.contains("submit-listens")) && ok {
                lg.lock()
                    .unwrap()
                    .push(String::from_utf8_lossy(&body).into_owned());
            }
            let (status, reply) = if ok {
                (200, r#"{"status":"ok","valid":true,"user_name":"nutzer"}"#)
            } else {
                (401, r#"{"error":"Invalid authorization token."}"#)
            };
            let _ = write!(
                s,
                "HTTP/1.0 {status} X\r\nContent-Length: {}\r\n\r\n{reply}",
                reply.len()
            );
        }
    });
    let session = dir.join("conf/sitzung.json");
    let settings_file = jam_session::settings::path_for(&session);
    let creds = jam_session::credentials::ScrobbleCredentials {
        listenbrainz_token: "gut".into(),
        ..Default::default()
    };
    creds
        .save(
            &settings_file
                .parent()
                .unwrap()
                .join(jam_session::credentials::CREDENTIALS_FILE),
        )
        .unwrap();
    let stderr_file = dir.join("stderr.txt");
    let child = Command::new(env!("CARGO_BIN_EXE_jamplayer"))
        .env("LANG", "de_DE.UTF-8")
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES")
        .env("JAMPLAYER_DEBUG", "1")
        .env(
            "JAMPLAYER_LISTENBRAINZ_URL",
            format!("http://127.0.0.1:{port}"),
        )
        .env("JAMPLAYER_SCROBBLE_SPEED", "20")
        .env("XDG_DATA_HOME", dir.join("data"))
        .arg("--new-instance")
        .arg("--session")
        .arg(&session)
        .arg("--skin")
        .arg(&skin)
        .arg(&song)
        .stderr(std::fs::File::create(&stderr_file).unwrap())
        .spawn()
        .unwrap();
    let mut child = Kill(child);
    let stderr = || std::fs::read_to_string(&stderr_file).unwrap_or_default();
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let wait = |what: &str, f: &dyn Fn() -> bool| {
        let t = Instant::now();
        while !f() {
            assert!(t.elapsed() < TIMEOUT, "{what}\n{}", stderr());
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    wait("kein Hauptfenster", &|| find_window(&conn, root).is_some());
    std::thread::sleep(Duration::from_millis(1300));
    let win = find_window(&conn, root).unwrap();
    // Vorgabe aus: nichts gesendet
    assert!(log.lock().unwrap().is_empty());
    // Strg+P: Einstellungen, Seite „Scrobbling“ (Nr. 5), Zeile 0 „ListenBrainz“ ein
    conn.set_input_focus(xproto::InputFocus::PARENT, win, x11rb::CURRENT_TIME)
        .unwrap();
    conn.flush().unwrap();
    std::thread::sleep(Duration::from_millis(100));
    fake_key(&conn, root, XK_CONTROL_L, true);
    tap(&conn, root, 0x70);
    fake_key(&conn, root, XK_CONTROL_L, false);
    wait("kein Dialog „Einstellungen“", &|| {
        find_titled(&conn, root, "Einstellungen").is_some()
    });
    std::thread::sleep(Duration::from_millis(300));
    let dlg = find_titled(&conn, root, "Einstellungen").unwrap();
    let (dx, dy) = origin(&conn, dlg, root);
    let click = |x: i16, y: i16| {
        fake(&conn, root, "move", dx + x, dy + y);
        std::thread::sleep(Duration::from_millis(100));
        fake(&conn, root, "down", dx + x, dy + y);
        fake(&conn, root, "up", dx + x, dy + y);
        std::thread::sleep(Duration::from_millis(200));
    };
    // Maße wie settingswin.rs: Seite k bei y = 50 + k·30 + 13; Zeile 0 bei y = 61
    click(78, 50 + 5 * 30 + 13);
    click(500, 61);
    wait("kein „spielt gerade“", &|| {
        log.lock()
            .unwrap()
            .iter()
            .any(|b| b.contains("playing_now"))
    });
    wait("Titel nicht gemeldet", &|| {
        log.lock().unwrap().iter().any(|b| b.contains("\"single\""))
    });
    let all = log.lock().unwrap().clone();
    let single = all.iter().find(|b| b.contains("\"single\"")).unwrap();
    assert!(
        single.contains("Attrappenband") && single.contains("Hörprobe"),
        "{single}"
    );
    assert!(single.contains("listened_at"), "{single}");
    assert!(
        stderr().contains("ListenBrainz: 1 gesendet"),
        "{}",
        stderr()
    );
    drop(conn);
    let _ = child.0.kill();
    let _ = child.0.wait();
    let _ = std::fs::remove_dir_all(&dir);
}

/// Y5: Podcasts unter Xvfb gegen einen lokalen Testserver (127.0.0.1; eigener RSS-Feed mit
/// iTunes-Angaben und eine selbst mit `lame` erzeugte MP3-Folge, Bereichsanfragen).
/// Strg+Umschalt+P öffnet „Podcasts“, Einfg den Dialog „Podcast abonnieren“, Adresse tippen,
/// Eingabe: das Fenster zeigt das Abo.
/// ↓ und Eingabe streamen die Folge; nach einigen Sekunden beenden: die Position steht in
/// der Datenbank neben der Sitzungsdatei (H5d; vorher `$XDG_DATA_HOME/jamplayer/podcasts.json`). Neustart, Strg+Umschalt+P, ↓, Eingabe: die Folge
/// setzt an der Position fort (Range-Anfrage; neue Position ≥ alte).
#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn podcast_subscribe_stream_resume() {
    use std::io::{Read, Write};
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("test-gui: kein DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-y5-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let skin = dir.join("liste.acs5");
    std::fs::write(&skin, testskin::acs5_playlist()).unwrap();
    // Folge: 60 s Stille als MP3 (lame, 320 kbit/s CBR: 10 s ≈ 400 KB, mehr als das Vorlesen
    // beim Spulen; so braucht der Ansprung eine Bereichsanfrage)
    let wav = dir.join("folge.wav");
    silent_wav(&wav, 60);
    let mp3 = dir.join("folge.mp3");
    let ok = Command::new("lame")
        .args(["--quiet", "--cbr", "-b", "320"])
        .arg(&wav)
        .arg(&mp3)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    assert!(ok, "lame fehlt (Containerfile)");
    let audio = std::sync::Arc::new(std::fs::read(&mp3).unwrap());
    let ranges = std::sync::Arc::new(std::sync::Mutex::new(Vec::<usize>::new()));
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let rg = ranges.clone();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let Ok(mut s) = s else { continue };
            let audio = audio.clone();
            let rg = rg.clone();
            std::thread::spawn(move || {
                let mut head = Vec::new();
                let mut b = [0u8; 1];
                while !head.ends_with(b"\r\n\r\n") {
                    if s.read(&mut b).unwrap_or(0) == 0 {
                        return;
                    }
                    head.push(b[0]);
                }
                let head = String::from_utf8_lossy(&head).into_owned();
                let path = head.split_whitespace().nth(1).unwrap_or("").to_owned();
                if path == "/feed.xml" {
                    let body = format!(
                        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
                         <rss version=\"2.0\" xmlns:itunes=\"http://www.itunes.com/dtds/podcast-1.0.dtd\">\
                         <channel><title>Attrappenfunk</title><item>\
                         <title>Folge über Stille</title><guid>stille-1</guid>\
                         <pubDate>Tue, 01 Dec 2026 10:00:00 +0000</pubDate>\
                         <itunes:duration>1:00</itunes:duration><itunes:episode>1</itunes:episode>\
                         <enclosure url=\"/folge.mp3\" type=\"audio/mpeg\" length=\"{}\"/>\
                         <description>&lt;p&gt;Eine &lt;b&gt;stille&lt;/b&gt; Folge.&lt;/p&gt;</description>\
                         </item></channel></rss>",
                        audio.len()
                    );
                    let _ = write!(
                        s,
                        "HTTP/1.0 200 OK\r\nContent-Type: application/rss+xml\r\n\
                         Content-Length: {}\r\n\r\n{body}",
                        body.len()
                    );
                    return;
                }
                let range = head.lines().find_map(|l| {
                    l.strip_prefix("Range: bytes=")?
                        .split('-')
                        .next()?
                        .parse::<usize>()
                        .ok()
                });
                let a = range.unwrap_or(0).min(audio.len());
                let reply = match range {
                    Some(_) => {
                        rg.lock().unwrap().push(a);
                        format!(
                            "HTTP/1.0 206 Partial Content\r\nContent-Type: audio/mpeg\r\n\
                             Content-Range: bytes {a}-{}/{}\r\nContent-Length: {}\r\n\r\n",
                            audio.len() - 1,
                            audio.len(),
                            audio.len() - a
                        )
                    }
                    None => format!(
                        "HTTP/1.0 200 OK\r\nContent-Type: audio/mpeg\r\nAccept-Ranges: bytes\r\n\
                         Content-Length: {}\r\n\r\n",
                        audio.len()
                    ),
                };
                let _ = s.write_all(reply.as_bytes());
                // gedrosselt wie ein Netz (etwa 130 KB/s), damit nicht alles sofort da ist
                for c in audio[a..].chunks(16_384) {
                    if s.write_all(c).is_err() {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(120));
                }
            });
        }
    });
    let session = dir.join("conf/sitzung.json");
    let data = dir.join("data");
    let store_dir = data.join("jamplayer");
    let stderr_file = dir.join("stderr.txt");
    let launch = || {
        Command::new(env!("CARGO_BIN_EXE_jamplayer"))
            .env("LANG", "de_DE.UTF-8")
            .env_remove("LC_ALL")
            .env_remove("LC_MESSAGES")
            .env("JAMPLAYER_DEBUG", "1")
            .env("XDG_DATA_HOME", &data)
            .arg("--new-instance")
            .arg("--session")
            .arg(&session)
            .arg("--skin")
            .arg(&skin)
            .stderr(std::fs::File::create(&stderr_file).unwrap())
            .spawn()
            .unwrap()
    };
    let stderr = || std::fs::read_to_string(&stderr_file).unwrap_or_default();
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let wait = |what: &str, f: &dyn Fn() -> bool| {
        let t = Instant::now();
        while !f() {
            assert!(t.elapsed() < TIMEOUT, "{what}\n{}", stderr());
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    // H5d: Abos in der Datenbank neben der Sitzungsdatei
    let episode = || {
        jam_net::podcast::Library::open(
            Some(session.with_file_name(jam_store::DB_FILE)),
            None,
            store_dir.join("podcasts"),
        )
        .subs
        .first()
        .and_then(|s| s.episodes.first().cloned())
    };
    let position = || episode().map_or(0, |e| e.position_ms);
    let focus = |w: Window| {
        conn.set_input_focus(xproto::InputFocus::PARENT, w, x11rb::CURRENT_TIME)
            .unwrap();
        conn.flush().unwrap();
        std::thread::sleep(Duration::from_millis(200));
    };
    let chord = |keysym: u32| {
        fake_key(&conn, root, XK_CONTROL_L, true);
        fake_key(&conn, root, XK_SHIFT_L, true);
        tap(&conn, root, keysym);
        fake_key(&conn, root, XK_SHIFT_L, false);
        fake_key(&conn, root, XK_CONTROL_L, false);
    };
    let quit = |child: &mut Kill, win: Window| {
        let (wx, wy) = origin(&conn, win, root);
        fake(&conn, root, "move", wx + 70, wy + 20);
        std::thread::sleep(Duration::from_millis(150));
        fake(&conn, root, "down", wx + 70, wy + 20);
        fake(&conn, root, "up", wx + 70, wy + 20);
        let t = Instant::now();
        while child.0.try_wait().unwrap().is_none() {
            assert!(t.elapsed() < TIMEOUT, "nicht beendet\n{}", stderr());
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    // 1. Lauf: abonnieren, streamen, beenden
    let mut child = Kill(launch());
    wait("kein Hauptfenster", &|| find_window(&conn, root).is_some());
    std::thread::sleep(Duration::from_millis(800));
    let win = find_window(&conn, root).unwrap();
    focus(win);
    chord(0x70);
    wait("kein Fenster „Podcasts“", &|| {
        find_titled(&conn, root, "Podcasts").is_some()
    });
    std::thread::sleep(Duration::from_millis(300));
    focus(find_titled(&conn, root, "Podcasts").unwrap());
    tap(&conn, root, XK_INSERT);
    // F6c: Suchdialog; eine Feed-Adresse im Suchfeld abonniert direkt
    wait("kein Dialog „Podcast suchen und abonnieren“", &|| {
        find_titled(&conn, root, "Podcast suchen und abonnieren").is_some()
    });
    std::thread::sleep(Duration::from_millis(300));
    focus(find_titled(&conn, root, "Podcast suchen und abonnieren").unwrap());
    type_text(&conn, root, &format!("127.0.0.1:{port}/feed.xml"));
    tap(&conn, root, XK_RETURN);
    wait("Feed nicht abgerufen", &|| {
        stderr().contains("Podcasts: Attrappenfunk: 1 Folgen, 1 neu")
    });
    std::thread::sleep(Duration::from_millis(300));
    focus(find_titled(&conn, root, "Podcasts").unwrap());
    tap(&conn, root, XK_DOWN);
    tap(&conn, root, XK_RETURN);
    wait("Folge spielt nicht", &|| {
        stderr().contains("Podcasts: spiele „Folge über Stille“ (Stream)")
    });
    wait("Position nicht gemerkt", &|| position() >= 8000);
    quit(&mut child, win);
    let saved = position();
    assert!(saved >= 8000, "{saved}\n{}", stderr());
    assert_eq!(episode().unwrap().status, jam_net::podcast::Status::Started);
    // 2. Lauf: Neustart, Fenster öffnen, Folge fortsetzen
    let mut child = Kill(launch());
    wait("kein Hauptfenster (2)", &|| {
        find_window(&conn, root).is_some()
    });
    std::thread::sleep(Duration::from_millis(800));
    let win = find_window(&conn, root).unwrap();
    focus(win);
    chord(0x70);
    wait("kein Fenster „Podcasts“ (2)", &|| {
        find_titled(&conn, root, "Podcasts").is_some()
    });
    std::thread::sleep(Duration::from_millis(300));
    focus(find_titled(&conn, root, "Podcasts").unwrap());
    tap(&conn, root, XK_DOWN);
    tap(&conn, root, XK_RETURN);
    wait("nicht fortgesetzt", &|| {
        stderr().contains(&format!(
            "Podcasts: spiele „Folge über Stille“ (Stream) ab {saved} ms"
        ))
    });
    wait("keine Bereichsanfrage", &|| {
        !ranges.lock().unwrap().is_empty()
    });
    // kurz weiterspielen, beenden: die gemerkte Position liegt hinter der alten (von vorn
    // wäre es nur etwa eine Sekunde, die alte liegt bei mindestens 8 s; F5b: 1 s statt 4 s)
    std::thread::sleep(Duration::from_secs(1));
    quit(&mut child, win);
    let after = position();
    assert!(
        after >= saved && after < saved + 15_000,
        "{saved} → {after}\n{}",
        stderr()
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);
}

/// J4 (`theme-jamdark.md` §7): JAM Dark, aus den Quellen unter `themes/jamdark` gebaut, unter
/// Xvfb. Erster Start kompakt 560×230; Hover und Klick ändern die Knöpfe; angedockte Playlist
/// ein- und ausblenden (560×450 bzw. 560×230); Schnellinfo über einem Eintrag; Equalizer und Bibliothek
/// öffnen (nach dem Abdocken der Playlist durch Ziehen des Kopfs); Beenden über den Schließen-Knopf.
#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn jamdark_default_skin() {
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("test-gui: kein DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-j4-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let themes = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes/jamdark");
    let skin = dir.join("JAMDark.jamps");
    jam_tools::theme::build_to(&themes, &skin).unwrap();
    let files: Vec<_> = (1..=3)
        .map(|k| {
            let p = dir.join(format!("{k:02} Stille.wav"));
            silent_wav(&p, 30);
            p
        })
        .collect();
    let session = dir.join("sitzung.json");
    let log = dir.join("stderr.txt");
    let stderr = || std::fs::read_to_string(&log).unwrap_or_default();
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let mut child = start_eq(&skin, &session, &files, &log);
    let wait_win = |child: &mut Kill, prefix: &str| -> Window {
        let start = Instant::now();
        loop {
            if let Some(w) = find_titled(&conn, root, prefix) {
                return w;
            }
            assert!(
                child.0.try_wait().unwrap().is_none(),
                "jamplayer vorzeitig beendet:\n{}",
                stderr()
            );
            assert!(
                start.elapsed() < TIMEOUT,
                "kein Fenster „{prefix}“\n{}",
                stderr()
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    let wait_until = |what: &str, f: &dyn Fn() -> bool| {
        let t = Instant::now();
        while !f() {
            assert!(t.elapsed() < TIMEOUT, "{what}\n{}", stderr());
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    let click = |win: Window, (x, y): (i16, i16)| {
        let (wx, wy) = origin(&conn, win, root);
        fake(&conn, root, "move", wx + x, wy + y);
        fake(&conn, root, "down", wx + x, wy + y);
        fake(&conn, root, "up", wx + x, wy + y);
        std::thread::sleep(Duration::from_millis(150));
    };
    let main = wait_win(&mut child, "JAM|Player");
    wait_until("Anfangsgröße kompakt 560×230", &|| {
        let g = geometry(&conn, main, root);
        (g.2, g.3) == (560, 230)
    });
    std::thread::sleep(Duration::from_millis(400));
    // Hover: Knopf „Zufall“ (rechte Leiste) bekommt die Hover-Fläche
    let shuffle = (530, 57, 24, 24);
    let idle = win_shot(&conn, main, shuffle);
    let (wx, wy) = origin(&conn, main, root);
    fake(&conn, root, "move", wx + 542, wy + 69);
    wait_until("Hover-Zustand", &|| win_shot(&conn, main, shuffle) != idle);
    // Klick: Zufall an (Einzelbilder „an“ in Akzent 2)
    let hover = win_shot(&conn, main, shuffle);
    click(main, (542, 69));
    wait_until("Zufall an", &|| win_shot(&conn, main, shuffle) != hover);
    // Wiedergabe: Knopf wechselt auf Pause, Titelzeile zeigt den Dateinamen
    let play = (284, 190, 32, 32);
    let stopped = win_shot(&conn, main, play);
    click(main, (300, 206));
    fake(&conn, root, "move", wx + 5, wy + 100);
    wait_until("Pause-Symbol", &|| win_shot(&conn, main, play) != stopped);
    wait_until("Titel", &|| {
        win_shot(&conn, main, (152, 36, 200, 22))
            .iter()
            .any(|p| p.iter().all(|&c| c > 180))
    });
    // Playlist ein-, aus- und wieder einblenden (Knopf unten in der rechten Leiste)
    click(main, (542, 147));
    wait_until("Playlist eingeblendet", &|| {
        geometry(&conn, main, root).3 == 450
    });
    click(main, (542, 147));
    wait_until("Playlist ausgeblendet", &|| {
        geometry(&conn, main, root).3 == 230
    });
    click(main, (542, 147));
    wait_until("wieder eingeblendet", &|| {
        geometry(&conn, main, root).3 == 450
    });
    std::thread::sleep(Duration::from_millis(300));
    // Schnellinfo: Verweilen über Eintrag 2 der angedockten Playlist
    let (wx, wy) = origin(&conn, main, root);
    fake(&conn, root, "move", wx + 99, wy + 340);
    fake(&conn, root, "move", wx + 100, wy + 340);
    let qfi = wait_win(&mut child, "Schnellinfo");
    assert_eq!(geometry(&conn, qfi, root).2, 360, "Breite der Schnellinfo");
    fake(&conn, root, "move", wx + 5, wy + 100);
    // Abdocken: Kopf der Playlist (Reiterleiste) greifen und aus dem Hauptfenster ziehen
    let (wx, wy) = origin(&conn, main, root);
    drag_by(
        &conn,
        root,
        (i32::from(wx) + 450, i32::from(wy) + 246),
        (140, 10),
    );
    let pl = wait_win(&mut child, "Playlist");
    wait_until("Hauptfenster ohne Playlist", &|| {
        geometry(&conn, main, root).3 == 230
    });
    let (_, _, pw, _) = geometry(&conn, pl, root);
    assert_eq!(pw, 560, "abgedockte Playlist in Hauptfensterbreite");
    // Equalizer und Bibliothek als eigene Fenster
    click(main, (542, 43));
    wait_win(&mut child, "Equalizer");
    click(main, (542, 121));
    let ml = wait_win(&mut child, "Musikbibliothek");
    // Bibliothek schließen (Fenstermanager-Nachricht; sie deckt das Hauptfenster zu)
    let atom = |n: &[u8]| conn.intern_atom(false, n).unwrap().reply().unwrap().atom;
    let ev = ClientMessageEvent::new(
        32,
        ml,
        atom(b"WM_PROTOCOLS"),
        [atom(b"WM_DELETE_WINDOW"), 0, 0, 0, 0],
    );
    conn.send_event(false, ml, EventMask::NO_EVENT, ev).unwrap();
    conn.flush().unwrap();
    wait_until("Bibliothek zu", &|| {
        find_titled(&conn, root, "Musikbibliothek").is_none()
    });
    std::thread::sleep(Duration::from_millis(300));
    // Beenden über den Schließen-Knopf oben rechts
    click(main, (542, 14));
    let t = Instant::now();
    let status = loop {
        if let Some(s) = child.0.try_wait().unwrap() {
            break s;
        }
        assert!(t.elapsed() < TIMEOUT, "nicht beendet:\n{}", stderr());
        std::thread::sleep(Duration::from_millis(100));
    };
    assert!(status.success(), "{status:?}\n{}", stderr());
    let err = stderr();
    assert!(!err.contains("Skriptfehler"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// BUG-091: JAM Dark bei 130 %: Hauptmenü › „Über JAM|Player“ öffnet das Meldungsfenster,
/// „OK“ schließt es; Einstellungen › Seite „Über“ zeigt das Logo, der Dialog wechselt danach
/// die Seite – Player und Dialoge bleiben bedienbar.
#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn about_dialog_stays_responsive() {
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("test-gui: kein DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-about-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let themes = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes/jamdark");
    let skin = dir.join("JAMDark.jamps");
    jam_tools::theme::build_to(&themes, &skin).unwrap();
    let session = dir.join("sitzung.json");
    let log = dir.join("stderr.txt");
    let child = Command::new(env!("CARGO_BIN_EXE_jamplayer"))
        .arg("--new-instance")
        .arg("--session")
        .arg(&session)
        .arg("--skin")
        .arg(&skin)
        .args(["--scale", "130"])
        .stderr(std::fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    let mut child = Kill(child);
    let stderr = || std::fs::read_to_string(&log).unwrap_or_default();
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let shot_png = |name: &str| {
        let shot = root_shot(&conn, root, (0, 0, 640, 480));
        let rgba: Vec<u8> = shot
            .iter()
            .flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8, 255])
            .collect();
        let p = dir.join(format!("{name}.png"));
        let _ = std::fs::write(&p, jam_render::encode_png(640, 480, &rgba).unwrap());
        p
    };
    let start = Instant::now();
    let win = loop {
        if let Some(w) = find_titled(&conn, root, "JAM|Player") {
            break w;
        }
        assert!(
            child.0.try_wait().unwrap().is_none(),
            "jamplayer vorzeitig beendet:\n{}",
            stderr()
        );
        assert!(start.elapsed() < TIMEOUT, "kein Fenster erschienen");
        std::thread::sleep(Duration::from_millis(100));
    };
    std::thread::sleep(Duration::from_millis(800));
    conn.set_input_focus(xproto::InputFocus::PARENT, win, x11rb::CURRENT_TIME)
        .unwrap();
    conn.flush().unwrap();
    let (wx, wy) = origin(&conn, win, root);
    // 130 %: logische Lagen × 1,3
    let sc = |v: i32| (v * 13 / 10) as i16;
    let click = |x: i16, y: i16| {
        fake(&conn, root, "move", x - 1, y);
        std::thread::sleep(Duration::from_millis(50));
        fake(&conn, root, "move", x, y);
        fake(&conn, root, "down", x, y);
        fake(&conn, root, "up", x, y);
    };
    let wait = |what: &str, cond: &dyn Fn() -> bool| {
        let t = Instant::now();
        while !cond() {
            if t.elapsed() > TIMEOUT {
                let p = shot_png(what);
                panic!("{what} (Bild {})\n{}", p.display(), stderr());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    let about =
        || find_titled(&conn, root, "Über JAM").or_else(|| find_titled(&conn, root, "About JAM"));
    let settings = || {
        find_titled(&conn, root, "Einstellungen – JAM")
            .or_else(|| find_titled(&conn, root, "Settings – JAM"))
    };
    // Hauptmenü am Knopf `mfMenu` (8, 4, 20, 20), erster Eintrag „Über …“ (Menü unter dem Knopf)
    let row0 = {
        let built = jam_tools::theme::build(&themes).unwrap();
        let form = Form::load(&built.skin, "AIMPMainForm").unwrap();
        let items = vec![
            jam_skin_engine::menu::MenuItem::new("about", "Über JAM|Player"),
            jam_skin_engine::menu::MenuItem::new("settings", "Einstellungen"),
        ];
        jam_skin_engine::menu::layout(&items, &form.menu_look()).rows[0]
    };
    // neues sichtbares Fenster oberhalb des Hauptfensters = Menü
    let viewable = || -> Vec<Window> {
        conn.query_tree(root)
            .unwrap()
            .reply()
            .unwrap()
            .children
            .into_iter()
            .filter(|&c| {
                conn.get_window_attributes(c)
                    .ok()
                    .and_then(|x| x.reply().ok())
                    .is_some_and(|a| a.map_state == MapState::VIEWABLE)
            })
            .collect()
    };
    let before = viewable();
    click(wx + sc(18), wy + sc(14));
    let t = Instant::now();
    let menu = loop {
        if let Some(&m) = viewable().iter().find(|w| !before.contains(w)) {
            break m;
        }
        assert!(t.elapsed() < TIMEOUT, "kein Hauptmenü\n{}", stderr());
        std::thread::sleep(Duration::from_millis(50));
    };
    std::thread::sleep(Duration::from_millis(400));
    let (mx, my) = origin(&conn, menu, root);
    click(mx + sc(40), my + sc(row0.0 + row0.1 / 2));
    wait("kein Über-Fenster", &|| about().is_some());
    std::thread::sleep(Duration::from_millis(500));
    let msg = about().unwrap();
    let g = conn.get_geometry(msg).unwrap().reply().unwrap();
    let (gx, gy) = origin(&conn, msg, root);
    click(gx + g.width as i16 - sc(67), gy + g.height as i16 - sc(19));
    wait("Über-Fenster reagiert nicht auf OK", &|| about().is_none());
    // Einstellungen › „Über“: Logo, dann zurück zur ersten Seite
    conn.set_input_focus(xproto::InputFocus::PARENT, win, x11rb::CURRENT_TIME)
        .unwrap();
    conn.flush().unwrap();
    fake_key(&conn, root, XK_CONTROL_L, true);
    fake_key(&conn, root, XK_P, true);
    fake_key(&conn, root, XK_P, false);
    fake_key(&conn, root, XK_CONTROL_L, false);
    wait("keine Einstellungen", &|| settings().is_some());
    std::thread::sleep(Duration::from_millis(500));
    let dlg = settings().unwrap();
    let (dx, dy) = origin(&conn, dlg, root);
    click(dx + sc(78), dy + sc(50 + 7 * 30 + 13));
    let orange = |p: [u8; 3]| p[2] > 200 && p[1] > 70 && p[1] < 140 && p[0] < 80;
    let logo = || {
        win_shot(&conn, dlg, (210, 65, 234, 52))
            .iter()
            .filter(|&&p| orange(p))
            .count()
    };
    wait("Seite „Über“ ohne Logo", &|| logo() > 200);
    std::thread::sleep(Duration::from_millis(500));
    click(dx + sc(78), dy + sc(63));
    wait("Einstellungen reagieren nicht", &|| logo() < 50);
    // Player bedienbar: Hauptmenü öffnet sich erneut
    conn.set_input_focus(xproto::InputFocus::PARENT, dlg, x11rb::CURRENT_TIME)
        .unwrap();
    conn.flush().unwrap();
    fake_key(&conn, root, XK_ESCAPE, true);
    fake_key(&conn, root, XK_ESCAPE, false);
    wait("Einstellungen bleiben offen", &|| settings().is_none());
    assert!(child.0.try_wait().unwrap().is_none(), "{}", stderr());
    let _ = std::fs::remove_dir_all(&dir);
}

/// BUG-095 (N3, echtes M5, Xvfb): Natives ACS5 mit Playlist und Bibliothek im SplitView
/// ([`testskin::M5Variant::Float`]). Über das Menü abgedockt (Testzugang
/// `JAMPLAYER_TEST_COMMAND=pl.detach`) behält das Hauptfenster seine Größe, und das
/// Playlist-Fenster liegt außen daneben statt über der Fläche, die `ml` übernommen hat
/// (vorher an der alten Stelle: in M5 schwarz ohne Compositor, `ml` scheinbar abgeschnitten).
/// Nach dem Neustart mit abgedockter Playlist ebenso.
#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn m5_detached_playlist_beside_main_window() {
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("test-gui: kein DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-m5n3-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let skin = dir.join("m5.acs5");
    std::fs::write(&skin, testskin::acs5_m5_variant(testskin::M5Variant::Float)).unwrap();
    let session = dir.join("sitzung.json");
    let log = dir.join("stderr.txt");
    let stderr = || std::fs::read_to_string(&log).unwrap_or_default();
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let start = |cmd: Option<&str>| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_jamplayer"));
        c.arg("--new-instance")
            .arg("--session")
            .arg(&session)
            .arg("--skin")
            .arg(&skin)
            .stderr(std::fs::File::create(&log).unwrap());
        if let Some(cmd) = cmd {
            c.env("JAMPLAYER_TEST_COMMAND", cmd);
        }
        Kill(c.spawn().unwrap())
    };
    let wait_win = |child: &mut Kill, prefix: &str| -> Window {
        let t = Instant::now();
        loop {
            if let Some(w) = find_titled(&conn, root, prefix) {
                return w;
            }
            assert!(
                child.0.try_wait().unwrap().is_none(),
                "jamplayer vorzeitig beendet:\n{}",
                stderr()
            );
            assert!(
                t.elapsed() < TIMEOUT,
                "kein Fenster „{prefix}“\n{}",
                stderr()
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    let stop = |child: &mut Kill| {
        let pid = child.0.id().to_string();
        let _ = Command::new("kill").args(["-TERM", &pid]).status();
        let t = Instant::now();
        let status = loop {
            if let Some(s) = child.0.try_wait().unwrap() {
                break s;
            }
            assert!(t.elapsed() < TIMEOUT, "nicht beendet:\n{}", stderr());
            std::thread::sleep(Duration::from_millis(100));
        };
        assert!(status.success(), "{status:?}\n{}", stderr());
    };
    let apart = |main: Window, pl: Window, what: &str| {
        let m = geometry(&conn, main, root);
        let p = geometry(&conn, pl, root);
        let overlap_x = (m.0 + m.2 as i32).min(p.0 + p.2 as i32) - m.0.max(p.0);
        let overlap_y = (m.1 + m.3 as i32).min(p.1 + p.3 as i32) - m.1.max(p.1);
        assert!(
            overlap_x <= 0 || overlap_y <= 0,
            "{what}: Playlist {p:?} über dem Hauptfenster {m:?}\n{}",
            stderr()
        );
        m
    };
    // 1. Lauf: Größe ohne Abdocken merken
    let mut child = start(None);
    let main = wait_win(&mut child, "JAM|Player");
    std::thread::sleep(Duration::from_millis(600));
    let (_, _, w0, h0) = geometry(&conn, main, root);
    stop(&mut child);
    let _ = std::fs::remove_file(&session);
    // 2. Lauf: über das Menü abdocken
    let mut child = start(Some("pl.detach"));
    let main = wait_win(&mut child, "JAM|Player");
    let pl = wait_win(&mut child, "Playlist");
    std::thread::sleep(Duration::from_millis(600));
    let m = apart(main, pl, "abgedockt");
    assert_eq!((m.2, m.3), (w0, h0), "Hauptfenster behält seine Größe");
    stop(&mut child);
    // 3. Lauf: Neustart mit abgedockter Playlist
    let mut child = start(None);
    let main = wait_win(&mut child, "JAM|Player");
    let pl = wait_win(&mut child, "Playlist");
    std::thread::sleep(Duration::from_millis(600));
    let m = apart(main, pl, "nach Neustart");
    assert_eq!((m.2, m.3), (w0, h0), "nach Neustart gleiche Größe");
    stop(&mut child);
    let _ = std::fs::remove_dir_all(&dir);
}

/// BUG-096 (X11): Strg+Ziehen der abgelösten Playlist an ihrem oberen Rand (Griffzone) in die
/// Mitte des Hauptfensters dockt sie an; dasselbe Ziehen ohne Strg verschiebt sie nur (dort
/// ist keine Andockstelle).
#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn ctrl_drag_onto_main_window_docks_x11() {
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("test-gui: kein DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-ctrldock-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let skin = dir.join("fenster.acs5");
    std::fs::write(&skin, testskin::acs5_window()).unwrap();
    let session = dir.join("sitzung.json");
    let log = dir.join("stderr.txt");
    let stderr = || std::fs::read_to_string(&log).unwrap_or_default();
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let wait_win = |child: &mut Kill, prefix: &str| -> Window {
        let start = Instant::now();
        loop {
            if let Some(w) = find_titled(&conn, root, prefix) {
                return w;
            }
            assert!(
                child.0.try_wait().unwrap().is_none(),
                "jamplayer vorzeitig beendet:\n{}",
                stderr()
            );
            assert!(
                start.elapsed() < TIMEOUT,
                "kein Fenster „{prefix}“\n{}",
                stderr()
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    let wait_geom = |win: Window, what: &str, f: &dyn Fn((i32, i32, u32, u32)) -> bool| {
        let t = Instant::now();
        loop {
            let g = geometry(&conn, win, root);
            if f(g) {
                return g;
            }
            assert!(t.elapsed() < TIMEOUT, "{what}: {g:?}\n{}", stderr());
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    let (w0, h0) = testskin::WINDOW_SIZE;
    let top = testskin::WINDOW_TOP;
    let mut child = start_eq(&skin, &session, &[], &log);
    let main = wait_win(&mut child, "JAM|Player");
    std::thread::sleep(Duration::from_millis(400));
    let (mx, my, _, _) = wait_geom(main, "Anfangsgröße", &|g| (g.2, g.3) == (w0, h0));
    // Playlist durch Ziehen ablösen und etwas abseits ablegen
    drag_by(&conn, root, (mx + 30, my + top + 20), (150, 60));
    let pl = wait_win(&mut child, "Playlist");
    wait_geom(main, "Hauptfenster ohne Playlist", &|g| g.3 == top as u32);
    std::thread::sleep(Duration::from_millis(400));
    // Ziel: Mitte des Hauptfensters (keine Andockstelle). Der Weg dorthin führt von rechts
    // neben dem Hauptfenster heran, nicht über die Andockstelle unten (dort dockt schon das
    // Einrasten an, BUG-083).
    let target = (mx + w0 as i32 / 2, my + top / 2);
    let aside = (mx + w0 as i32 + 40, my);
    let grab = |what: &str| {
        let g = geometry(&conn, pl, root);
        eprintln!("test-gui: Playlist {what}: {g:?}");
        (g.0 + 30, g.1 + 1)
    };
    let to = |from: (i32, i32), p: (i32, i32)| (p.0 + 30 - from.0, p.1 + 1 - from.1);
    // 1. ohne Strg: zur Seite, dann in die Mitte – nur verschoben
    let from = grab("abgelöst");
    drag_by(&conn, root, from, to(from, aside));
    let from = grab("daneben");
    drag_by(&conn, root, from, to(from, target));
    std::thread::sleep(Duration::from_millis(600));
    assert!(
        find_titled(&conn, root, "Playlist").is_some(),
        "ohne Strg angedockt: Hauptfenster {:?}, Ziel {target:?}\n{}",
        geometry(&conn, main, root),
        stderr()
    );
    assert_eq!(geometry(&conn, main, root).3, top as u32, "{}", stderr());
    // 2. wieder zur Seite, dann mit Strg in die Mitte: angedockt
    let from = grab("über dem Hauptfenster");
    drag_by(&conn, root, from, to(from, aside));
    let from = grab("daneben");
    conn.set_input_focus(xproto::InputFocus::PARENT, pl, x11rb::CURRENT_TIME)
        .unwrap();
    conn.flush().unwrap();
    fake_key(&conn, root, XK_CONTROL_L, true);
    std::thread::sleep(Duration::from_millis(200));
    drag_by(&conn, root, from, to(from, target));
    fake_key(&conn, root, XK_CONTROL_L, false);
    wait_geom(main, "angedockt", &|g| g.3 == h0);
    let t = Instant::now();
    while find_titled(&conn, root, "Playlist").is_some() {
        assert!(
            t.elapsed() < TIMEOUT,
            "Fenster „Playlist“ bleibt\n{}",
            stderr()
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// BUG-089: Wiederandocken durch Ziehen auch, wenn das abgelöste Fenster an seinem Rand
/// (Griffzone „verschieben“ der Fensterschicht) gezogen wird und vorher kein Druck in seinen
/// Inhalt ging – hier nach dem Neustart mit wiederhergestellter abgelöster Playlist.
#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn redock_by_edge_drag_after_restore() {
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("test-gui: kein DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-redock-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let skin = dir.join("fenster.acs5");
    std::fs::write(&skin, testskin::acs5_window()).unwrap();
    let session = dir.join("sitzung.json");
    let log = dir.join("stderr.txt");
    let stderr = || std::fs::read_to_string(&log).unwrap_or_default();
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let wait_win = |child: &mut Kill, prefix: &str| -> Window {
        let start = Instant::now();
        loop {
            if let Some(w) = find_titled(&conn, root, prefix) {
                return w;
            }
            assert!(
                child.0.try_wait().unwrap().is_none(),
                "jamplayer vorzeitig beendet:\n{}",
                stderr()
            );
            assert!(
                start.elapsed() < TIMEOUT,
                "kein Fenster „{prefix}“\n{}",
                stderr()
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    let wait_geom = |win: Window, what: &str, f: &dyn Fn((i32, i32, u32, u32)) -> bool| {
        let t = Instant::now();
        loop {
            let g = geometry(&conn, win, root);
            if f(g) {
                return g;
            }
            assert!(t.elapsed() < TIMEOUT, "{what}: {g:?}\n{}", stderr());
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    let exit = |child: &mut Kill, x: i32, y: i32| {
        fake(&conn, root, "move", (x + 70) as i16, (y + 20) as i16);
        fake(&conn, root, "down", (x + 70) as i16, (y + 20) as i16);
        fake(&conn, root, "up", (x + 70) as i16, (y + 20) as i16);
        let t = Instant::now();
        let status = loop {
            if let Some(s) = child.0.try_wait().unwrap() {
                break s;
            }
            assert!(t.elapsed() < TIMEOUT, "nicht beendet:\n{}", stderr());
            std::thread::sleep(Duration::from_millis(100));
        };
        assert!(status.success(), "{status:?}\n{}", stderr());
    };
    let (w0, h0) = testskin::WINDOW_SIZE;
    let top = testskin::WINDOW_TOP;
    // 1. Lauf: Playlist durch Ziehen ablösen, beenden
    let mut child = start_eq(&skin, &session, &[], &log);
    let main = wait_win(&mut child, "JAM|Player");
    std::thread::sleep(Duration::from_millis(400));
    let (mx, my, _, _) = wait_geom(main, "Anfangsgröße", &|g| (g.2, g.3) == (w0, h0));
    drag_by(&conn, root, (mx + 30, my + top + 20), (150, 30));
    wait_win(&mut child, "Playlist");
    wait_geom(main, "Hauptfenster ohne Playlist", &|g| g.3 == top as u32);
    exit(&mut child, mx, my);
    // 2. Lauf: abgelöst wiederhergestellt; am oberen Rand (Griffzone) unter das Hauptfenster
    let mut child = start_eq(&skin, &session, &[], &log);
    let main = wait_win(&mut child, "JAM|Player");
    let pl = wait_win(&mut child, "Playlist");
    let (mx, my, _, _) = wait_geom(main, "wiederhergestellt", &|g| g.3 == top as u32);
    std::thread::sleep(Duration::from_millis(400));
    let (px, py, _, _) = geometry(&conn, pl, root);
    drag_by(
        &conn,
        root,
        (px + 30, py + 1),
        (mx + 2 - px, my + top + 5 - py),
    );
    wait_geom(main, "wieder angedockt", &|g| g.3 == h0);
    let t = Instant::now();
    while find_titled(&conn, root, "Playlist").is_some() {
        assert!(
            t.elapsed() < TIMEOUT,
            "Fenster „Playlist“ bleibt\n{}",
            stderr()
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    exit(&mut child, mx, my);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Sichtbare Fenster ohne Fensterverwaltung (`override_redirect`: Menüs, Aufklappfelder) als
/// (Fenster, x, y, Breite, Höhe).
fn override_windows(conn: &RustConnection, root: Window) -> Vec<(Window, i32, i32, u32, u32)> {
    let Some(tree) = conn.query_tree(root).ok().and_then(|c| c.reply().ok()) else {
        return Vec::new();
    };
    tree.children
        .iter()
        .filter(|&&c| {
            conn.get_window_attributes(c)
                .ok()
                .and_then(|x| x.reply().ok())
                .is_some_and(|a| a.map_state == MapState::VIEWABLE && a.override_redirect)
        })
        .map(|&c| {
            let (x, y, w, h) = geometry(conn, c, root);
            (c, x, y, w, h)
        })
        .collect()
}

/// Startet jamplayer mit Skin, Sitzung und Testbefehlen; Rückgabe: Prozess und Protokolldatei.
fn spawn_with_commands(
    dir: &std::path::Path,
    skin: &std::path::Path,
    session: &std::path::Path,
    command: &str,
) -> (Kill, std::path::PathBuf) {
    let log = dir.join("stderr.txt");
    let child = Command::new(env!("CARGO_BIN_EXE_jamplayer"))
        .arg("--new-instance")
        .arg("--session")
        .arg(session)
        .arg("--skin")
        .arg(skin)
        .env("XDG_CONFIG_HOME", dir.join("config"))
        .env("XDG_DATA_HOME", dir.join("data"))
        .env("XDG_CACHE_HOME", dir.join("cache"))
        .env("JAMPLAYER_TEST_COMMAND", command)
        .stderr(std::fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    (Kill(child), log)
}

/// Wartet, bis `ok` zutrifft (höchstens [`TIMEOUT`]); sonst Abbruch mit `what` und Protokoll.
fn wait_for<T>(
    child: &mut Kill,
    log: &std::path::Path,
    what: &str,
    mut ok: impl FnMut() -> Option<T>,
) -> T {
    let t = Instant::now();
    loop {
        if let Some(v) = ok() {
            return v;
        }
        let err = std::fs::read_to_string(log).unwrap_or_default();
        assert!(
            child.0.try_wait().unwrap().is_none(),
            "jamplayer vorzeitig beendet:\n{err}"
        );
        assert!(t.elapsed() < TIMEOUT, "{what}\n{err}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// BUG-113 (`skin-library.md` v0.4 §3c „Darstellung“): Der Textfilter der Bibliothek öffnet
/// als Aufklappfeld (eigenes Fenster ohne Rahmen, `override_redirect`) direkt unter dem
/// Spaltenkopf, links an ihm; Esc an das Bibliotheksfenster schließt es (die Tasten gehen in
/// das Feld). Erneut geöffnet schließt es ein Klick in dieselbe Tabelle.
#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn library_filter_is_dropdown_x11() {
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("test-gui: kein DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-b113-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let skin = dir.join("formulare.acs5");
    std::fs::write(&skin, testskin::acs5_forms()).unwrap();
    let session = dir.join("sitzung.json");
    let mut st = jam_session::state::SessionState::default();
    st.windows.library_open = true;
    st.windows.library = Some(jam_session::state::WindowGeom {
        x: 300,
        y: 40,
        // breiter als die Anfangsgröße: Spalte „Title“ (Textfilter) sichtbar
        w: 700,
        h: testskin::ML_SIZE.1,
    });
    st.save(&session).unwrap();
    let (mut child, log) = spawn_with_commands(
        &dir,
        &skin,
        &session,
        "wait;wait;wait;wait;ml.filter:any;sleep:6000;ml.filter:any",
    );
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let ml = wait_for(&mut child, &log, "kein Bibliotheksfenster", || {
        find_titled(&conn, root, "Musikbibliothek")
    });
    let popup = wait_for(&mut child, &log, "kein Aufklappfeld", || {
        override_windows(&conn, root).into_iter().next()
    });
    let (ox, oy, mw, _) = geometry(&conn, ml, root);
    let (_, px, py, pw, ph) = popup;
    eprintln!("test-gui: Bibliothek bei ({ox}, {oy}), Aufklappfeld ({px}, {py}) {pw}×{ph}");
    assert!(px >= ox && px < ox + mw as i32, "links am Spaltenkopf");
    assert!(
        py > oy && py < oy + 60,
        "direkt unter dem Kopf: {py} (Fenster {oy})"
    );
    assert!(pw >= 200 && ph >= 100, "Größe des Textfilters");
    // Esc an das Bibliotheksfenster: schließt
    conn.set_input_focus(xproto::InputFocus::PARENT, ml, x11rb::CURRENT_TIME)
        .unwrap();
    conn.flush().unwrap();
    std::thread::sleep(Duration::from_millis(200));
    tap(&conn, root, XK_ESCAPE);
    wait_for(&mut child, &log, "Esc schließt nicht", || {
        override_windows(&conn, root).is_empty().then_some(())
    });
    // erneut geöffnet (Testbefehl); Klick in die Tabelle schließt
    let err = || std::fs::read_to_string(&log).unwrap_or_default();
    wait_for(&mut child, &log, "nicht wieder geöffnet", || {
        (err().matches("Filter der Spalte").count() >= 2
            && !override_windows(&conn, root).is_empty())
        .then_some(())
    });
    let (cx, cy) = (
        (ox + testskin::ML_TREE_W + testskin::ML_SPLITTER + 30) as i16,
        (oy + testskin::ML_SIZE.1 as i32 - 30) as i16,
    );
    fake(&conn, root, "move", cx, cy);
    fake(&conn, root, "down", cx, cy);
    fake(&conn, root, "up", cx, cy);
    wait_for(
        &mut child,
        &log,
        "Klick in die Tabelle schließt nicht",
        || override_windows(&conn, root).is_empty().then_some(()),
    );
    drop(child);
    let _ = std::fs::remove_dir_all(&dir);
}

/// BUG-115/116 (`skin-data-providers.md` „Eigene Formulare des Skins als Fenster“ v0.8): Das
/// eigene Formular `opt` (ohne `InitialVisible`) erscheint beim ersten Start als Fenster
/// „Skin Settings“ in seiner Größe und Farbe mittig über dem Hauptfenster, ganz im
/// Bildschirm; sein Schließen-Knopf (`opt.Visible`, per XTEST) verbirgt es, erneut geöffnet
/// (Menübefehl) liegt es an derselben Stelle.
#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn skin_owned_window_x11() {
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("test-gui: kein DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-b115-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let skin = dir.join("fenster.acs5");
    std::fs::write(&skin, testskin::acs5_skin_window()).unwrap();
    let session = dir.join("sitzung.json");
    jam_session::state::SessionState::default()
        .save(&session)
        .unwrap();
    let (mut child, log) = spawn_with_commands(
        &dir,
        &skin,
        &session,
        "wait;wait;wait;sleep:6000;skinwin:opt",
    );
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let main = wait_for(&mut child, &log, "kein Hauptfenster", || {
        find_titled(&conn, root, "JAM|Player")
    });
    let opt = wait_for(&mut child, &log, "kein Fenster „Skin Settings“", || {
        find_titled(&conn, root, "Skin Settings")
    });
    std::thread::sleep(Duration::from_millis(300));
    let (mx, my, mw, mh) = geometry(&conn, main, root);
    let (x, y, w, h) = geometry(&conn, opt, root);
    eprintln!("test-gui: Hauptfenster ({mx}, {my}) {mw}×{mh}, opt ({x}, {y}) {w}×{h}");
    assert_eq!((w, h), testskin::SKINWIN_SIZE);
    let centre = |a: i32, l: u32| a + l as i32 / 2;
    // mittig über dem Hauptfenster, aber ganz im Bildschirm (Hauptfenster oben links)
    let g = conn.get_geometry(root).unwrap().reply().unwrap();
    let want = |m: i32, ml: u32, l: u32, span: u16| {
        (centre(m, ml) - l as i32 / 2).clamp(0, i32::from(span) - l as i32)
    };
    assert!(
        (x - want(mx, mw, w, g.width)).abs() <= 2 && (y - want(my, mh, h, g.height)).abs() <= 2,
        "mittig über dem Hauptfenster, im Bildschirm"
    );
    let bg = testskin::SKINWIN_BG;
    let shot = win_shot(&conn, opt, (10, 40, 1, 1));
    assert_eq!(shot[0], [bg[0], bg[1], bg[2]], "Farbe des Formulars");
    // Schließen-Knopf
    let (bx, by, bw, bh) = testskin::SKINWIN_CLOSE;
    let (cx, cy) = ((x + bx + bw / 2) as i16, (y + by + bh / 2) as i16);
    fake(&conn, root, "move", cx, cy);
    fake(&conn, root, "down", cx, cy);
    fake(&conn, root, "up", cx, cy);
    wait_for(&mut child, &log, "Schließen-Knopf schließt nicht", || {
        find_titled(&conn, root, "Skin Settings")
            .is_none()
            .then_some(())
    });
    // wieder geöffnet (Testbefehl): gleiche Lage
    let opt = wait_for(&mut child, &log, "nicht wieder geöffnet", || {
        find_titled(&conn, root, "Skin Settings")
    });
    std::thread::sleep(Duration::from_millis(300));
    let (x2, y2, _, _) = geometry(&conn, opt, root);
    assert_eq!((x2, y2), (x, y), "gleiche Lage");
    let err = std::fs::read_to_string(&log).unwrap_or_default();
    assert!(!err.contains("wird noch nicht unterstützt"), "{err}");
    drop(child);
    let _ = std::fs::remove_dir_all(&dir);
}

/// BUG-118 (M5 „Skin Settings“) unter X11 per XTEST: Im eigenen Fenster `opt` liegen
/// Radioknöpfe in einem `LayoutScrollView` (`LayoutContainer31` › Ansicht › Block › `Panel` ›
/// `Button`, `Action`/`State`/`Accessibility` an `ThemeController.Position`), darüber je ein
/// gleich großes Rahmen-Panel „…line“ mit `HitTestMode` 2. Ein Klick auf den deckenden Rahmen
/// wirkt nicht, ein Klick ins durchsichtige Innere auf den ersten Knopf setzt 1 (Marke 1); nach dem Rollen mit dem Mausrad trifft ein
/// Klick den dritten Knopf an der verschobenen Stelle (2, Marke 2). Danach wählt das
/// Farbschema-Menü des Skins (Rechtsklick auf den Knopf im Fenster, Klick auf „Light“ im
/// Popup ohne Fensterverwaltung) wieder 1; die Position steht nach dem Beenden in
/// `skin_counters`.
#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn skin_window_radio_buttons_x11() {
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("test-gui: kein DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-b118-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let skin = dir.join("fenster.acs5");
    std::fs::write(&skin, testskin::acs5_skin_window()).unwrap();
    let session = dir.join("sitzung.json");
    jam_session::state::SessionState::default()
        .save(&session)
        .unwrap();
    let (mut child, log) = spawn_with_commands(&dir, &skin, &session, "wait");
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let opt = wait_for(&mut child, &log, "kein Fenster „Skin Settings“", || {
        find_titled(&conn, root, "Skin Settings")
    });
    std::thread::sleep(Duration::from_millis(400));
    let (ox, oy, _, _) = geometry(&conn, opt, root);
    let click = |x: i32, y: i32| {
        let (x, y) = ((ox + x) as i16, (oy + y) as i16);
        fake(&conn, root, "move", x, y);
        fake(&conn, root, "down", x, y);
        fake(&conn, root, "up", x, y);
    };
    let mark = |k: usize| {
        let (x, y, w, h) = testskin::SKINWIN_MARKS[k];
        let c = testskin::SKINWIN_MARK_COLORS[k];
        win_shot(&conn, opt, (x + w / 2, y + h / 2, 1, 1))[0] == [c[0], c[1], c[2]]
    };
    let (rx, ry, rw, rh) = testskin::SKINWIN_RADIO;
    let bh = testskin::SKINWIN_BLOCK_H;
    // N8: Klick auf den deckenden Rahmen „…line“ (`HitTestMode` 2) über dem Knopf wirkt nicht
    click(rx + rw / 2, testskin::SKINWIN_LINE - 1);
    std::thread::sleep(Duration::from_millis(400));
    assert!(!mark(0) && !mark(1), "Rahmen fängt den Klick");
    // erster Knopf (Wert 1), durch das durchsichtige Innere des Rahmens
    click(rx + rw / 2, ry + rh / 2);
    wait_for(
        &mut child,
        &log,
        "Klick auf den ersten Knopf wirkt nicht",
        || (mark(0) && !mark(1)).then_some(()),
    );
    // Mausrad über der Ansicht bis ans Ende, dann der dritte Knopf an der neuen Stelle
    for _ in 0..20 {
        fake_wheel(&conn, root, (ox + 25) as i16, (oy + 40) as i16, true);
    }
    std::thread::sleep(Duration::from_millis(300));
    let off = 3 * bh - testskin::SKINWIN_SIZE.1 as i32;
    click(rx + rw / 2, 2 * bh + ry + rh / 2 - off);
    wait_for(
        &mut child,
        &log,
        "Klick nach dem Rollen wirkt nicht",
        || (mark(1) && !mark(0)).then_some(()),
    );
    // Farbschema-Menü des Skins: Rechtsklick auf den Knopf, „Light“ im Popup
    let (tx, ty, tw, th) = testskin::SKINWIN_THEME;
    let (bx, by) = ((ox + tx + tw / 2) as i16, (oy + ty + th / 2) as i16);
    fake(&conn, root, "move", bx, by);
    fake_right(&conn, root, bx, by, true);
    fake_right(&conn, root, bx, by, false);
    let (_, mx, my, _, _) = wait_for(&mut child, &log, "kein Menü", || {
        override_windows(&conn, root).into_iter().next()
    });
    std::thread::sleep(Duration::from_millis(300));
    let items = vec![
        jam_skin_engine::menu::MenuItem::new("custom:0", "Light"),
        jam_skin_engine::menu::MenuItem::new("custom:1", "Dark"),
    ];
    let (lx, ly) = menu_row(items, mx as i16, my as i16, 0);
    fake(&conn, root, "move", lx, ly);
    std::thread::sleep(Duration::from_millis(150));
    fake(&conn, root, "down", lx, ly);
    fake(&conn, root, "up", lx, ly);
    wait_for(&mut child, &log, "„Light“ im Menü wirkt nicht", || {
        (mark(0) && !mark(1) && override_windows(&conn, root).is_empty()).then_some(())
    });
    // beenden wie per Signal (Sitzung wird gespeichert)
    let _ = Command::new("kill").arg(child.0.id().to_string()).status();
    let t = Instant::now();
    while child.0.try_wait().unwrap().is_none() {
        assert!(t.elapsed() < TIMEOUT, "nicht beendet");
        std::thread::sleep(Duration::from_millis(100));
    }
    let st = jam_session::state::SessionState::load(&session)
        .unwrap()
        .unwrap();
    assert_eq!(
        st.windows
            .skin_counters
            .get("fenster.acs5")
            .and_then(|m| m.get("ThemeController")),
        Some(&1),
        "{:?}",
        st.windows.skin_counters
    );
    let err = std::fs::read_to_string(&log).unwrap_or_default();
    assert!(!err.contains("Skriptfehler"), "{err}");
    drop(child);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Sichtbare Fenster mit „JAM|Player“ im Titel (rekursiv unter der Wurzel): (Fenster, Titel).
fn player_windows(conn: &RustConnection, w: Window, out: &mut Vec<(Window, String)>) {
    let Some(tree) = conn.query_tree(w).ok().and_then(|c| c.reply().ok()) else {
        return;
    };
    for &c in &tree.children {
        let viewable = conn
            .get_window_attributes(c)
            .ok()
            .and_then(|x| x.reply().ok())
            .is_some_and(|a| a.map_state == MapState::VIEWABLE);
        let t = title(conn, c);
        if viewable && t.contains("JAM|Player") {
            out.push((c, t));
        }
        player_windows(conn, c, out);
    }
}

/// BUG-142 (Antwort 578): Die Layout-Wahl per Klick im zweiten Fenster („Skin Settings“)
/// vergrößert das **echte** Hauptfenster auf die Mindestgröße des neuen Layouts – abgefragt
/// beim X-Server, nicht aus dem internen Wert. Muster: Hauptfenster 320 breit, Modern
/// braucht 450×278; der Handler setzt keine Größe (nur die Untergrenze wirkt).
#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn layout_switch_resizes_real_main_window() {
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("test-gui: kein DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-b142-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let skin = dir.join("wechsel.acs5");
    std::fs::write(&skin, testskin::acs5_layout_switch_no_resize()).unwrap();
    let log = dir.join("stderr.txt");
    let child = Command::new(env!("CARGO_BIN_EXE_jamplayer"))
        .env("XDG_CONFIG_HOME", dir.join("config"))
        .env("XDG_DATA_HOME", dir.join("data"))
        .env("XDG_CACHE_HOME", dir.join("cache"))
        .env("JAMPLAYER_DEBUG", "1")
        .arg("--new-instance")
        .arg("--no-session")
        .arg("--skin")
        .arg(&skin)
        .stderr(std::fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    let mut child = Kill(child);
    let stderr = || std::fs::read_to_string(&log).unwrap_or_default();
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let start = Instant::now();
    // Hauptfenster und „Skin Settings“ (beim ersten Start offen)
    let (main, opt) = loop {
        let mut all = Vec::new();
        player_windows(&conn, root, &mut all);
        let opt = all.iter().find(|(_, t)| t.starts_with("Skin Settings"));
        let main = all.iter().find(|(_, t)| !t.starts_with("Skin Settings"));
        if let (Some(m), Some(o)) = (main, opt) {
            break (m.0, o.0);
        }
        assert!(
            child.0.try_wait().unwrap().is_none(),
            "jamplayer vorzeitig beendet:\n{}",
            stderr()
        );
        assert!(start.elapsed() < TIMEOUT, "Fenster fehlen: {all:?}");
        std::thread::sleep(Duration::from_millis(100));
    };
    std::thread::sleep(Duration::from_millis(500));
    let (_, _, w0, h0) = geometry(&conn, main, root);
    assert_eq!(w0, 320, "Anfangsbreite ({w0}×{h0})");
    // Klick auf „Modern“ (Tag 1, 40…80) im zweiten Fenster
    let (ox, oy) = origin(&conn, opt, root);
    for ev in ["move", "down", "up"] {
        fake(&conn, root, ev, ox + 60, oy + 20);
    }
    let t = Instant::now();
    loop {
        let (_, _, w, h) = geometry(&conn, main, root);
        if (w, h) == (450, 278) {
            break;
        }
        assert!(
            t.elapsed() < TIMEOUT,
            "echtes Hauptfenster {w}×{h} statt 450×278:\n{}",
            stderr()
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    // bleibt so (keine weitere Anforderung, kein Zurückspringen)
    std::thread::sleep(Duration::from_millis(1500));
    let (_, _, w, h) = geometry(&conn, main, root);
    assert_eq!((w, h), (450, 278), "nach 1,5 s");
    assert!(child.0.try_wait().unwrap().is_none());
    drop(child);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Anzahl sichtbarer Fenster direkt unter der Wurzel (Menüs sind eigene Fenster).
fn viewable_top_windows(conn: &RustConnection, root: Window) -> usize {
    let Some(tree) = conn.query_tree(root).ok().and_then(|c| c.reply().ok()) else {
        return 0;
    };
    tree.children
        .iter()
        .filter(|&&c| {
            conn.get_window_attributes(c)
                .ok()
                .and_then(|x| x.reply().ok())
                .is_some_and(|a| a.map_state == MapState::VIEWABLE)
        })
        .count()
}

/// BUG-146 (Muster aus N18/N19 mit Kopf- und Fußleiste der Bibliothek): Nach dem Wechsel auf
/// Classic per Klick in „Skin Settings“ ist das Fenster der per Skript abgedockten Bibliothek
/// ganz bedienbar – Ziehen am Kopf verschiebt es, Ziehen am Rand ändert die Größe, der
/// Menüknopf öffnet sein Menü, Tippen ins Suchfeld zeigt den Text, Schließen blendet es aus.
#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn undocked_library_window_controls() {
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("test-gui: kein DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-b146-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let skin = dir.join("wechsel.acs5");
    std::fs::write(&skin, testskin::acs5_layout_switch_lib_controls()).unwrap();
    let log = dir.join("stderr.txt");
    let child = Command::new(env!("CARGO_BIN_EXE_jamplayer"))
        .env("XDG_CONFIG_HOME", dir.join("config"))
        .env("XDG_DATA_HOME", dir.join("data"))
        .env("XDG_CACHE_HOME", dir.join("cache"))
        .arg("--new-instance")
        .arg("--no-session")
        .arg("--skin")
        .arg(&skin)
        .stderr(std::fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    let mut child = Kill(child);
    let stderr = || std::fs::read_to_string(&log).unwrap_or_default();
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let wait_for = |what: &str, f: &dyn Fn() -> bool| {
        let t = Instant::now();
        while !f() {
            assert!(t.elapsed() < TIMEOUT, "{what}\n{}", stderr());
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    let opt = {
        let t = Instant::now();
        loop {
            if let Some(w) = find_titled(&conn, root, "Skin Settings") {
                break w;
            }
            assert!(
                child.0.try_wait().unwrap().is_none(),
                "jamplayer vorzeitig beendet:\n{}",
                stderr()
            );
            assert!(t.elapsed() < TIMEOUT, "kein „Skin Settings“\n{}", stderr());
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    std::thread::sleep(Duration::from_millis(500));
    // Classic (Tag 2, 80…120)
    let (ox, oy) = origin(&conn, opt, root);
    for ev in ["move", "down", "up"] {
        fake(&conn, root, ev, ox + 100, oy + 20);
    }
    let lib = {
        let t = Instant::now();
        loop {
            if let Some(w) = find_titled(&conn, root, "Library") {
                break w;
            }
            assert!(
                t.elapsed() < TIMEOUT,
                "kein Bibliotheksfenster\n{}",
                stderr()
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    std::thread::sleep(Duration::from_millis(500));
    // Ziehen am Kopf (freie Fläche) verschiebt
    let (x0, y0, w0, h0) = geometry(&conn, lib, root);
    let (hx, hy) = testskin::LIBC_HEAD_FREE;
    drag_by(&conn, root, (x0 + hx, y0 + hy), (40, 30));
    wait_for("Kopf ziehen verschiebt nicht", &|| {
        let (x, y, _, _) = geometry(&conn, lib, root);
        (x, y) == (x0 + 40, y0 + 30)
    });
    let (x1, y1, _, _) = geometry(&conn, lib, root);
    // Ziehen am rechten Rand (gleich innerhalb des durchsichtigen Rahmens von 9 px)
    drag_by(
        &conn,
        root,
        (x1 + w0 as i32 - 10, y1 + h0 as i32 / 2),
        (50, 0),
    );
    wait_for("Rand ändert die Größe nicht", &|| {
        let (_, _, w, _) = geometry(&conn, lib, root);
        w >= w0 + 40
    });
    let (_, _, w1, h1) = geometry(&conn, lib, root);
    eprintln!("test-gui B146: verschoben, Größe {w0}×{h0} → {w1}×{h1}");
    // Suchfeld: Klick, dann Tippen – der Text erscheint im Feld
    let (sx, sw, sh) = testskin::LIBC_SEARCH;
    let sy = h1 as i32 - 9 - 20 + 2;
    let field = (sx, sy, sw, sh);
    let shot = || win_shot(&conn, lib, field);
    for ev in ["move", "down", "up"] {
        fake(
            &conn,
            root,
            ev,
            (x1 + sx + sw / 2) as i16,
            (y1 + sy + sh / 2) as i16,
        );
    }
    // ohne Fensterverwaltung (Xvfb) den Tastaturfokus selbst setzen
    conn.set_input_focus(xproto::InputFocus::PARENT, lib, x11rb::CURRENT_TIME)
        .unwrap();
    conn.flush().unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let empty = shot();
    for k in [0x62u32, 0x65, 0x6e] {
        fake_key(&conn, root, k, true);
        fake_key(&conn, root, k, false);
    }
    wait_for("Tippen ins Suchfeld zeigt keinen Text", &|| shot() != empty);
    // Menüknopf öffnet ein Menü (eigenes Fenster), Escape schließt es
    let before = viewable_top_windows(&conn, root);
    let (mx, my, mw, mh) = testskin::LIBC_MENU;
    for ev in ["move", "down", "up"] {
        fake(
            &conn,
            root,
            ev,
            (x1 + mx + mw / 2) as i16,
            (y1 + my + mh / 2) as i16,
        );
    }
    wait_for("Menüknopf öffnet kein Menü", &|| {
        viewable_top_windows(&conn, root) > before
    });
    fake_key(&conn, root, 0xff1b, true);
    fake_key(&conn, root, 0xff1b, false);
    wait_for("Menü bleibt offen", &|| {
        viewable_top_windows(&conn, root) == before
    });
    // Schließen (rechts im Kopf) blendet das Fenster aus
    let cx = x1 + w1 as i32 - testskin::LIBC_CLOSE_RIGHT + 8;
    for ev in ["move", "down", "up"] {
        fake(&conn, root, ev, cx as i16, (y1 + 9 + 10) as i16);
    }
    wait_for("Schließen blendet nicht aus", &|| {
        find_titled(&conn, root, "Library").is_none()
    });
    assert!(child.0.try_wait().unwrap().is_none(), "läuft weiter");
    drop(child);
    let _ = std::fs::remove_dir_all(&dir);
}
