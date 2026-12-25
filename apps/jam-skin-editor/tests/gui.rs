//! Xvfb-Test des Skin-Editors (Z1): Skin über die Befehlszeile öffnen, Vorschau im
//! Fensterbild = Ruhebild der Engine auf dem Schachbrett (pixelgleich), im Baum filtern (Tippen
//! per XTEST), Element wählen, Inspektor zeigt den Wert; Klick in die Vorschau wählt das
//! Element. Zustand über den Testzugang `JAM_SKIN_EDITOR_STATE`. Nur der eigene Testskin.
//!
//! Z2: Wert im Editor ändern (Abstand von `Play`), Vorschau zeigt die Änderung, Strg+Z stellt
//! wieder her, Strg+Y wiederholt, Strg+S speichert, Neustart auf der Datei zeigt die Änderung.
//!
//! Z3: Bild importieren (Strg+I, Dateiwahl über den Testzugang `JAMPLAYER_TEST_CHOOSE`), dem
//! Knopf `Play` zuweisen (Editor der Eigenschaft `Skin`, Ende wählt das neue Bild), Vorschau
//! zeigt es, Strg+S, Neustart zeigt es weiter.
//!
//! Z5: Skript öffnen, Fehler eintippen und korrigieren, speichern; die Engine führt es aus.
//!
//! Z6: Element kopieren, neuer Skin (Strg+N), Element in der Vorschau ziehen, Strg+Z,
//! einfügen, speichern (Dateiwahl über den Testzugang); der Player öffnet den neuen Skin und
//! sein Schließen-Knopf beendet ihn.
//!
//! Start: `make test-gui` (Xvfb 1280×1024).

use std::path::Path;
use std::process::{Child, Command};
use std::time::{Duration, Instant};

use jam_render::{Rect, Surface};
use jam_skin_engine::Form;
use jam_skin_format::migrate::migrate_skin;
use jam_skin_format::read_skin;
use x11rb::connection::Connection;
use x11rb::protocol::xproto;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt, ImageFormat, MapState, Window};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;

#[path = "../src/testskin.rs"]
mod testskin;
#[allow(dead_code, unused_imports)]
#[path = "../src/ui.rs"]
mod ui;

const TIMEOUT: Duration = Duration::from_secs(20);
/// Lage der Vorschau im Fenster (Kopf 30 + Werkzeugleiste 32 + 6; linke Spalte 300 + 6)
const PREVIEW: (i32, i32) = (306, 68);
/// erste Zeile der Liste (Werkzeugleiste + 58 + 1)
const LIST: (i32, i32) = (12, 30 + 32 + 58 + 1);

fn title(conn: &RustConnection, w: Window) -> String {
    let atom = |n: &[u8]| {
        conn.intern_atom(false, n)
            .ok()
            .and_then(|c| c.reply().ok())
            .map(|r| r.atom)
    };
    let mut out = String::new();
    for (prop, ty) in [
        (atom(b"_NET_WM_NAME"), atom(b"UTF8_STRING")),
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

/// Eigenschaft `name` vom Typ `ty` am Fenster `w`.
fn property(conn: &RustConnection, w: Window, name: &[u8], ty: AtomEnum) -> Option<Vec<u8>> {
    let atom = conn.intern_atom(false, name).ok()?.reply().ok()?.atom;
    let r = conn
        .get_property(false, w, atom, ty, 0, u32::MAX / 4)
        .ok()?
        .reply()
        .ok()?;
    (!r.value.is_empty()).then_some(r.value)
}

/// WM_CLASS des Editors und `_NET_WM_ICON` = eingebettetes Editor-Symbol (32/64/128 px).
fn check_identity(conn: &RustConnection, win: Window) {
    use jam_render::icon::{images_of, App};
    let want: Vec<u32> = images_of(App::SkinEditor)
        .iter()
        .flat_map(|i| {
            [i.size, i.size]
                .into_iter()
                .chain(i.rgba.as_chunks::<4>().0.iter().map(|p| {
                    u32::from(p[3]) << 24
                        | u32::from(p[0]) << 16
                        | u32::from(p[1]) << 8
                        | u32::from(p[2])
                }))
        })
        .collect();
    let start = Instant::now();
    let icon = loop {
        if let Some(v) = property(conn, win, b"_NET_WM_ICON", AtomEnum::CARDINAL) {
            break v;
        }
        assert!(start.elapsed() < TIMEOUT, "kein _NET_WM_ICON");
        std::thread::sleep(Duration::from_millis(50));
    };
    let words: Vec<u32> = icon
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| u32::from_ne_bytes(*c))
        .collect();
    assert!(words == want, "Fensterbild ist nicht das Editor-Symbol");
    let class = property(conn, win, b"WM_CLASS", AtomEnum::STRING).unwrap_or_default();
    assert_eq!(
        class,
        b"jam-skin-editor\0io.github.blacki73.JamPlayer.SkinEditor\0"
    );
}

fn find_window(conn: &RustConnection, w: Window) -> Option<Window> {
    let tree = conn.query_tree(w).ok()?.reply().ok()?;
    for &c in &tree.children {
        let viewable = conn
            .get_window_attributes(c)
            .ok()
            .and_then(|x| x.reply().ok())
            .is_some_and(|a| a.map_state == MapState::VIEWABLE);
        if viewable && title(conn, c).contains("Skin-Editor") {
            return Some(c);
        }
        if let Some(f) = find_window(conn, c) {
            return Some(f);
        }
    }
    None
}

fn origin(conn: &RustConnection, win: Window, root: Window) -> (i16, i16) {
    let t = conn
        .translate_coordinates(win, root, 0, 0)
        .unwrap()
        .reply()
        .unwrap();
    (t.dst_x, t.dst_y)
}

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

fn click(conn: &RustConnection, root: Window, x: i16, y: i16) {
    fake(conn, root, "move", x, y);
    fake(conn, root, "down", x, y);
    fake(conn, root, "up", x, y);
}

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

/// Kleinbuchstaben tippen (Keysym = ASCII).
fn type_text(conn: &RustConnection, root: Window, s: &str) {
    for c in s.chars() {
        let code = keycode(conn, c as u32);
        for ty in [xproto::KEY_PRESS_EVENT, xproto::KEY_RELEASE_EVENT] {
            conn.xtest_fake_input(ty, code, 0, root, 0, 0, 0).unwrap();
            conn.flush().unwrap();
            std::thread::sleep(Duration::from_millis(60));
        }
    }
}

struct Kill(Child);

impl Drop for Kill {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Wartet, bis der Zustand `want` (alle Zeilen) enthält.
fn wait_state(path: &Path, want: &[&str]) -> String {
    let start = Instant::now();
    loop {
        let s = std::fs::read_to_string(path).unwrap_or_default();
        if want.iter().all(|w| s.lines().any(|l| l == *w)) {
            return s;
        }
        assert!(start.elapsed() < TIMEOUT, "Zustand ohne {want:?}:\n{s}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Erwartete Vorschau: Ruhebild wie `skin-render` über dem Schachbrett.
fn expected_preview(file: &[u8]) -> Surface {
    let skin = migrate_skin(&read_skin(file).unwrap().skin).unwrap().skin;
    let mut f = Form::load(&skin, "AIMPMainForm").unwrap();
    let size = f.initial_size();
    f.layout(size);
    let mut rest = Surface::new(size.0, size.1).unwrap();
    f.render(&mut rest);
    let mut s = Surface::new(size.0, size.1).unwrap();
    let all = s.bounds();
    ui::fill_checker(&mut s, all, (0, 0));
    ui::blit(&mut s, &rest, (0, 0), all);
    s
}

#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn open_filter_select_inspect() {
    let dir = std::env::temp_dir().join(format!("jam-skin-editor-gui-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = testskin::acs5();
    let skin_path = dir.join("test.acs5");
    std::fs::write(&skin_path, &file).unwrap();
    let state = dir.join("state.txt");
    let child = Command::new(env!("CARGO_BIN_EXE_jam-skin-editor"))
        .arg(&skin_path)
        .env("JAM_SKIN_EDITOR_STATE", &state)
        .env("LANG", "C.UTF-8")
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES")
        .spawn()
        .unwrap();
    let _kill = Kill(child);
    let (conn, screen) = RustConnection::connect(None).expect("X-Server");
    let root = conn.setup().roots[screen].root;
    let start = Instant::now();
    let win = loop {
        if let Some(w) = find_window(&conn, root) {
            break w;
        }
        assert!(start.elapsed() < TIMEOUT, "kein Editorfenster");
        std::thread::sleep(Duration::from_millis(100));
    };
    // geöffnet, Formular gewählt
    wait_state(&state, &["selected=AIMPMainForm/AIMPMainForm/Form"]);
    // F5b: eigene Kennung und eigenes Fensterbild (Rückfrage 375)
    check_identity(&conn, win);

    // Vorschau im Fensterbild = Ruhebild auf dem Schachbrett (RGB)
    let want = expected_preview(&file);
    let (w, h) = (want.width() as u16, want.height() as u16);
    let start = Instant::now();
    let want_px: Vec<u32> = want.to_frame().iter().map(|p| p & 0x00FF_FFFF).collect();
    loop {
        let img = conn
            .get_image(
                ImageFormat::Z_PIXMAP,
                win,
                PREVIEW.0 as i16,
                PREVIEW.1 as i16,
                w,
                h,
                !0,
            )
            .unwrap()
            .reply()
            .unwrap();
        let shot: Vec<u32> = img
            .data
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| u32::from_le_bytes(*c) & 0x00FF_FFFF)
            .collect();
        let diff = shot.iter().zip(&want_px).filter(|(a, b)| a != b).count();
        if shot.len() == want_px.len() && diff == 0 {
            break;
        }
        assert!(
            start.elapsed() < TIMEOUT,
            "Vorschau: {diff} von {} Pixeln abweichend",
            want_px.len()
        );
        std::thread::sleep(Duration::from_millis(100));
    }

    // Klick in die Liste (Fokus), dann Filter tippen
    let (ox, oy) = origin(&conn, win, root);
    click(&conn, root, ox + LIST.0 as i16 + 40, oy + LIST.1 as i16 + 5);
    // Tastatur an das Fenster (ohne Fenstermanager)
    conn.set_input_focus(xproto::InputFocus::PARENT, win, x11rb::CURRENT_TIME)
        .unwrap();
    conn.flush().unwrap();
    std::thread::sleep(Duration::from_millis(200));
    type_text(&conn, root, "inner");
    let s = wait_state(
        &state,
        &[
            "filter=inner",
            "selected=AIMPMainForm/Inner/Button",
            "visible=4",
        ],
    );
    assert!(
        s.lines()
            .any(|l| l == "prop=FramesPerState|Zahl|3|4|abweichend"),
        "{s}"
    );

    // Klick in die Vorschau auf `Play` wählt es im Baum (Filter wird geleert)
    let (px, py, _, _) = testskin::PLAY;
    click(
        &conn,
        root,
        ox + (PREVIEW.0 + px + 4) as i16,
        oy + (PREVIEW.1 + py + 4) as i16,
    );
    let s = wait_state(&state, &["selected=AIMPMainForm/Play/Button", "filter="]);
    assert!(
        s.lines()
            .any(|l| l == "prop=Hint|Text|Spielen|(leer)|abweichend"),
        "{s}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Taste per Keysym, wahlweise mit Strg.
fn press(conn: &RustConnection, root: Window, keysym: u32, ctrl: bool) {
    let code = keycode(conn, keysym);
    let ctl = keycode(conn, 0xFFE3);
    let mut seq = Vec::new();
    if ctrl {
        seq.push((xproto::KEY_PRESS_EVENT, ctl));
    }
    seq.push((xproto::KEY_PRESS_EVENT, code));
    seq.push((xproto::KEY_RELEASE_EVENT, code));
    if ctrl {
        seq.push((xproto::KEY_RELEASE_EVENT, ctl));
    }
    for (ty, c) in seq {
        conn.xtest_fake_input(ty, c, 0, root, 0, 0, 0).unwrap();
        conn.flush().unwrap();
        std::thread::sleep(Duration::from_millis(60));
    }
}

const RETURN: u32 = 0xFF0D;
const BACKSPACE: u32 = 0xFF08;

/// Editor starten und Fenster suchen.
fn launch(skin: &Path, state: &Path) -> (Kill, RustConnection, Window, Window) {
    launch_with(skin, state, None)
}

/// Wie [`launch`], wahlweise mit fester Antwort der Dateiwahl.
fn launch_with(
    skin: &Path,
    state: &Path,
    choose: Option<&Path>,
) -> (Kill, RustConnection, Window, Window) {
    let _ = std::fs::remove_file(state);
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_jam-skin-editor"));
    cmd.arg(skin)
        .env("JAM_SKIN_EDITOR_STATE", state)
        .env("LANG", "C.UTF-8")
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES");
    match choose {
        Some(p) => cmd.env("JAMPLAYER_TEST_CHOOSE", p),
        None => cmd.env_remove("JAMPLAYER_TEST_CHOOSE"),
    };
    let child = cmd.spawn().unwrap();
    let kill = Kill(child);
    let (conn, screen) = RustConnection::connect(None).expect("X-Server");
    let root = conn.setup().roots[screen].root;
    let start = Instant::now();
    let win = loop {
        if let Some(w) = find_window(&conn, root) {
            break w;
        }
        assert!(start.elapsed() < TIMEOUT, "kein Editorfenster");
        std::thread::sleep(Duration::from_millis(100));
    };
    (kill, conn, root, win)
}

/// Wartet, bis die Vorschau im Fensterbild `want` zeigt (RGB).
fn wait_preview(conn: &RustConnection, win: Window, want: &Surface, what: &str) {
    wait_region(conn, win, PREVIEW, want, what);
}

/// Wartet, bis das Fensterbild bei `at` `want` zeigt (RGB).
fn wait_region(conn: &RustConnection, win: Window, at: (i32, i32), want: &Surface, what: &str) {
    let (w, h) = (want.width() as u16, want.height() as u16);
    let want_px: Vec<u32> = want.to_frame().iter().map(|p| p & 0x00FF_FFFF).collect();
    let start = Instant::now();
    loop {
        let img = conn
            .get_image(
                ImageFormat::Z_PIXMAP,
                win,
                at.0 as i16,
                at.1 as i16,
                w,
                h,
                !0,
            )
            .unwrap()
            .reply()
            .unwrap();
        let shot: Vec<u32> = img
            .data
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| u32::from_le_bytes(*c) & 0x00FF_FFFF)
            .collect();
        let diff = shot.iter().zip(&want_px).filter(|(a, b)| a != b).count();
        if shot.len() == want_px.len() && diff == 0 {
            return;
        }
        assert!(
            start.elapsed() < TIMEOUT,
            "{what}: {diff} von {} Pixeln abweichend",
            want_px.len()
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Auswahlrahmen wie im Fenster (rot innen, weiß außen) um `r` zeichnen.
fn with_frame(mut s: Surface, (x, y, w, h): (i32, i32, i32, i32)) -> Surface {
    let (_, pal) = ui::look();
    let clip = s.bounds();
    for (k, col) in [(1, pal.frame), (2, 0xFFFF_FFFF)] {
        ui::outline_clipped(
            &mut s,
            Rect::new(x - k, y - k, w + 2 * k, h + 2 * k),
            col,
            clip,
        );
    }
    s
}

/// Wert aus dem Zustand (`key=` …).
fn state_value(s: &str, prefix: &str) -> Option<String> {
    s.lines()
        .find_map(|l| l.strip_prefix(prefix).map(str::to_owned))
}

#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn edit_undo_save_reopen() {
    let dir = std::env::temp_dir().join(format!("jam-skin-editor-gui2-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = testskin::acs5();
    let skin_path = dir.join("edit.acs5");
    std::fs::write(&skin_path, &file).unwrap();
    let state = dir.join("state.txt");
    let original = expected_preview(&file);
    let (px, py, pw, ph) = testskin::PLAY;
    let changed_file = testskin::acs5_with((40, py, pw, ph), testskin::BOX_COLOR);
    let changed = expected_preview(&changed_file);
    // mit gewähltem `Play`: Rahmen um den Knopf
    let original_sel = with_frame(expected_preview(&file), (px, py, pw, ph));
    let changed_sel = with_frame(expected_preview(&changed_file), (40, py, pw, ph));
    {
        let (_kill, conn, root, win) = launch(&skin_path, &state);
        wait_state(
            &state,
            &["selected=AIMPMainForm/AIMPMainForm/Form", "dirty=false"],
        );
        wait_preview(&conn, win, &original, "Start");
        let (ox, oy) = origin(&conn, win, root);
        click(&conn, root, ox + LIST.0 as i16 + 40, oy + LIST.1 as i16 + 5);
        conn.set_input_focus(xproto::InputFocus::PARENT, win, x11rb::CURRENT_TIME)
            .unwrap();
        conn.flush().unwrap();
        std::thread::sleep(Duration::from_millis(200));
        type_text(&conn, root, "play");
        let s = wait_state(&state, &["selected=AIMPMainForm/Play/Button"]);
        // Zeile „PlaceInfo.margins“ im Inspektor anklicken (Lage aus dem Zustand)
        let y: i32 = state_value(&s, "rowy=PlaceInfo.margins|")
            .expect("Zeile sichtbar")
            .parse()
            .unwrap();
        // rechte Spalte (Fensterbreite 1100, Inspektor ab 1100 − 420)
        let x = ox + 720;
        click(&conn, root, x, oy + y as i16);
        wait_state(&state, &["row=PlaceInfo.margins", "focus=Inspector"]);
        press(&conn, root, RETURN, false);
        wait_state(
            &state,
            &[
                "focus=Edit",
                &format!("editor=PlaceInfo.margins|{px},{py},0,0|"),
            ],
        );
        for _ in 0..px.to_string().len() {
            press(&conn, root, BACKSPACE, false);
        }
        type_text(&conn, root, "40");
        wait_state(
            &state,
            &[
                &format!("editor=PlaceInfo.margins|40,{py},0,0|"),
                "dirty=true",
            ],
        );
        wait_preview(&conn, win, &changed_sel, "nach Änderung");
        press(&conn, root, RETURN, false);
        let s = wait_state(
            &state,
            &["focus=Inspector", "undo=PlaceInfo.margins ändern"],
        );
        assert!(s.contains("title=") && s.contains("edit.acs5*"), "{s}");
        // Strg+Z stellt wieder her, Strg+Y wiederholt
        press(&conn, root, 'z' as u32, true);
        wait_state(&state, &["dirty=false", "redo=PlaceInfo.margins ändern"]);
        wait_preview(&conn, win, &original_sel, "nach Strg+Z");
        press(&conn, root, 'y' as u32, true);
        wait_state(&state, &["dirty=true"]);
        wait_preview(&conn, win, &changed_sel, "nach Strg+Y");
        // Strg+S speichert an Ort und Stelle
        press(&conn, root, 's' as u32, true);
        let s = wait_state(&state, &["dirty=false"]);
        assert!(
            state_value(&s, "info=").is_some_and(|i| i.contains("edit.acs5")),
            "{s}"
        );
    }
    // Neustart auf der gespeicherten Datei: Änderung sichtbar
    let saved = std::fs::read(&skin_path).unwrap();
    assert_ne!(saved, file);
    let (_kill, conn, _root, win) = launch(&skin_path, &state);
    wait_state(
        &state,
        &["selected=AIMPMainForm/AIMPMainForm/Form", "dirty=false"],
    );
    wait_preview(&conn, win, &changed, "nach Neustart");
    let _ = std::fs::remove_dir_all(&dir);
}

const F4: u32 = 0xFFC1;
const END: u32 = 0xFF57;

/// Wartet, bis eine Zeile des Zustands mit `prefix` beginnt und `part` enthält.
fn wait_line(path: &Path, prefix: &str, part: &str) -> String {
    let start = Instant::now();
    loop {
        let s = std::fs::read_to_string(path).unwrap_or_default();
        if s.lines().any(|l| l.starts_with(prefix) && l.contains(part)) {
            return s;
        }
        assert!(
            start.elapsed() < TIMEOUT,
            "Zustand ohne {prefix}…{part}:\n{s}"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn import_assign_save_reopen() {
    let dir = std::env::temp_dir().join(format!("jam-skin-editor-gui3-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = testskin::acs5();
    let skin_path = dir.join("res.acs5");
    std::fs::write(&skin_path, &file).unwrap();
    let state = dir.join("state.txt");
    // eigenes Bild: 10×10 gelb
    let png_path = dir.join("neu.png");
    let rgba = [250u8, 250, 0, 255].repeat(100);
    std::fs::write(&png_path, jam_render::encode_png(10, 10, &rgba).unwrap()).unwrap();
    let (px, py, pw, ph) = testskin::PLAY;
    let saved;
    {
        let (_kill, conn, root, win) = launch_with(&skin_path, &state, Some(&png_path));
        wait_state(
            &state,
            &["selected=AIMPMainForm/AIMPMainForm/Form", "dirty=false"],
        );
        wait_preview(&conn, win, &expected_preview(&file), "Start");
        let (ox, oy) = origin(&conn, win, root);
        click(&conn, root, ox + LIST.0 as i16 + 40, oy + LIST.1 as i16 + 5);
        conn.set_input_focus(xproto::InputFocus::PARENT, win, x11rb::CURRENT_TIME)
            .unwrap();
        conn.flush().unwrap();
        std::thread::sleep(Duration::from_millis(200));
        // Strg+I importiert die vom Testzugang gewählte Datei
        press(&conn, root, 'i' as u32, true);
        let s = wait_state(
            &state,
            &[
                "tab=resources",
                "resource=neu",
                "res=neu|Bild|unused",
                "dirty=true",
            ],
        );
        assert!(
            state_value(&s, "undo=").is_some_and(|u| u.contains("importieren")),
            "{s}"
        );
        // zurück zur Struktur, Play wählen, Skin = neu
        press(&conn, root, F4, false);
        wait_state(&state, &["tab=tree"]);
        type_text(&conn, root, "play");
        let s = wait_state(&state, &["selected=AIMPMainForm/Play/Button"]);
        let y: i32 = state_value(&s, "rowy=Skin|")
            .expect("Zeile sichtbar")
            .parse()
            .unwrap();
        click(&conn, root, ox + 720, oy + y as i16);
        wait_state(&state, &["row=Skin", "focus=Inspector"]);
        press(&conn, root, RETURN, false);
        wait_state(&state, &["focus=Edit"]);
        press(&conn, root, END, false);
        press(&conn, root, RETURN, false);
        wait_line(&state, "prop=Skin|", "|neu|");
        wait_state(&state, &["focus=Inspector"]);
        // Strg+S; erwartet: Ruhebild der Engine aus der gespeicherten Datei, mit Rahmen
        press(&conn, root, 's' as u32, true);
        wait_state(&state, &["dirty=false"]);
        saved = std::fs::read(&skin_path).unwrap();
        let want = expected_preview(&saved);
        // das neue Bild ist im Knopf zu sehen (gelb)
        assert_eq!(
            want.pixel(px + 2, py + 2),
            Some(jam_render::Pargb::from_argb(0xFFFA_FA00).0)
        );
        wait_preview(
            &conn,
            win,
            &with_frame(want, (px, py, pw, ph)),
            "nach Zuweisung",
        );
    }
    // Neustart: neues Bild weiter sichtbar, Ressource benutzt
    let (_kill, conn, _root, win) = launch(&skin_path, &state);
    wait_state(
        &state,
        &[
            "selected=AIMPMainForm/AIMPMainForm/Form",
            "dirty=false",
            "res=neu|Bild|used",
        ],
    );
    wait_preview(&conn, win, &expected_preview(&saved), "nach Neustart");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Erwartete Vorschau einer Textur in Zielgröße: Bild `name` aus der gespeicherten Datei mit
/// der Zeichenroutine der Engine auf dem Schachbrett.
fn expected_texture(file: &[u8], name: &str, w: u32, h: u32) -> Surface {
    let skin = read_skin(file).unwrap().skin;
    let r = skin.resources.iter().find(|r| r.name == name).unwrap();
    let img = jam_skin_format::image::read_image(&r.data).unwrap();
    let mut s = Surface::new(w, h).unwrap();
    let all = s.bounds();
    ui::fill_checker(&mut s, all, (0, 0));
    jam_skin_engine::draw_skin_image(&mut s, &img, 0, Rect::new(0, 0, w as i32, h as i32), &all);
    s
}

/// Z4: Textur öffnen, Rand im Inspektor ändern, Vorschau in Zielgröße ändert sich
/// (pixelgleich zur Engine), Strg+Z stellt sie wieder her.
#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn texture_margin_preview_undo() {
    let dir = std::env::temp_dir().join(format!("jam-skin-editor-gui4-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let skin_path = dir.join("tex.acs5");
    std::fs::write(&skin_path, testskin::acs5()).unwrap();
    let state = dir.join("state.txt");
    // eigenes Muster 24×12 (deckend, jedes Pixel anders)
    let png_path = dir.join("muster.png");
    let mut rgba = Vec::new();
    for y in 0..12u8 {
        for x in 0..24u8 {
            rgba.extend_from_slice(&[x * 10, y * 20, (x ^ y) * 8, 255]);
        }
    }
    std::fs::write(&png_path, jam_render::encode_png(24, 12, &rgba).unwrap()).unwrap();
    let (_kill, conn, root, win) = launch_with(&skin_path, &state, Some(&png_path));
    wait_state(&state, &["selected=AIMPMainForm/AIMPMainForm/Form"]);
    let (ox, oy) = origin(&conn, win, root);
    click(&conn, root, ox + LIST.0 as i16 + 40, oy + LIST.1 as i16 + 5);
    conn.set_input_focus(xproto::InputFocus::PARENT, win, x11rb::CURRENT_TIME)
        .unwrap();
    conn.flush().unwrap();
    std::thread::sleep(Duration::from_millis(200));
    press(&conn, root, 'i' as u32, true);
    wait_state(&state, &["tab=resources", "resource=muster"]);
    // Strg+T öffnet den Textur-Editor; Strg+S speichert den Ausgangszustand
    press(&conn, root, 't' as u32, true);
    wait_state(&state, &["tex=muster|zoom=4|frame=0|dpi=96|playing=false"]);
    press(&conn, root, 's' as u32, true);
    let s = wait_state(
        &state,
        &[
            "dirty=false",
            "tex=muster|zoom=4|frame=0|dpi=96|playing=false",
        ],
    );
    let p: Vec<i32> = state_value(&s, "texpreview=")
        .expect("Vorschau in Zielgröße")
        .split('|')
        .map(|v| v.parse().unwrap())
        .collect();
    let (at, w, h) = ((p[0], p[1]), p[2] as u32, p[3] as u32);
    let before = expected_texture(&std::fs::read(&skin_path).unwrap(), "muster", w, h);
    wait_region(&conn, win, at, &before, "Textur vorher");
    // Rand links = 9 über den Inspektor
    let y: i32 = state_value(&s, "rowy=Margins|")
        .expect("Zeile sichtbar")
        .parse()
        .unwrap();
    click(&conn, root, ox + 900, oy + y as i16);
    wait_state(&state, &["row=Margins", "focus=Inspector"]);
    press(&conn, root, RETURN, false);
    wait_state(&state, &["focus=Edit"]);
    press(&conn, root, BACKSPACE, false);
    type_text(&conn, root, "9");
    press(&conn, root, RETURN, false);
    wait_line(&state, "prop=Margins|", "|9,0,0,0|");
    wait_state(&state, &["focus=Inspector", "dirty=true"]);
    press(&conn, root, 's' as u32, true);
    wait_state(&state, &["dirty=false"]);
    let after = expected_texture(&std::fs::read(&skin_path).unwrap(), "muster", w, h);
    assert!(after.data() != before.data(), "Rand ändert die Vorschau");
    wait_region(&conn, win, at, &after, "Textur mit Rand");
    // Strg+Z: Vorschau wie vorher
    press(&conn, root, 'z' as u32, true);
    wait_line(&state, "prop=Margins|", "|0,0,0,0|");
    wait_region(&conn, win, at, &before, "Textur nach Strg+Z");
}

/// Z5: Skript öffnen (F4, Filter, Enter), Fehler eintippen – Fehler mit Lage im Zustand –,
/// korrigieren, Strg+S; die Engine lädt das gespeicherte Skript und führt es beim Klick aus.
#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn script_error_fix_save_engine() {
    use jam_skin_format::script::source::{compile, compile_fsxml, strip_positions};
    const SRC: &str = "procedure Execute(Sender, Arguments: TComponent);
begin
  FindObject('Box').Set('Hint', 'alt');
end;";
    let dir = std::env::temp_dir().join(format!("jam-skin-editor-gui5-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut skin = testskin::skin();
    let i = skin
        .resources
        .iter()
        .position(|r| r.name == "Klick")
        .unwrap();
    skin.resources[i].data = compile_fsxml(SRC).unwrap();
    let skin_path = dir.join("skript.acs5");
    std::fs::write(
        &skin_path,
        jam_skin_format::write_acs5(&skin, &[7u8; 16]).unwrap().data,
    )
    .unwrap();
    let state = dir.join("state.txt");
    let (_kill, conn, root, win) = launch(&skin_path, &state);
    wait_state(&state, &["selected=AIMPMainForm/AIMPMainForm/Form"]);
    let (ox, oy) = origin(&conn, win, root);
    click(&conn, root, ox + LIST.0 as i16 + 40, oy + LIST.1 as i16 + 5);
    conn.set_input_focus(xproto::InputFocus::PARENT, win, x11rb::CURRENT_TIME)
        .unwrap();
    conn.flush().unwrap();
    std::thread::sleep(Duration::from_millis(200));
    press(&conn, root, F4, false);
    wait_state(&state, &["tab=resources"]);
    type_text(&conn, root, "klick");
    wait_state(&state, &["resource=Klick"]);
    press(&conn, root, RETURN, false);
    wait_state(&state, &["script=Klick|1|1|code", "script_error=-"]);
    // Zeile 3 ans Ende, „ x x“ tippen: Fehler an der zweiten Anweisung (Zeile 3, Spalte 43)
    press(&conn, root, DOWN, false);
    press(&conn, root, DOWN, false);
    press(&conn, root, END, false);
    type_text(&conn, root, " x x");
    let s = wait_line(&state, "script_error=", "3:43:");
    assert!(s.contains("dirty=true"), "{s}");
    // korrigieren: „x x“ durch „exit“ ersetzen
    for _ in 0..3 {
        press(&conn, root, BACKSPACE, false);
    }
    type_text(&conn, root, "exit");
    wait_state(&state, &["script=Klick|3|45|code", "script_error=-"]);
    press(&conn, root, 's' as u32, true);
    wait_state(&state, &["dirty=false"]);
    // gespeichertes Skript = übersetzter Text; die Engine führt es aus
    let saved = read_skin(&std::fs::read(&skin_path).unwrap()).unwrap().skin;
    let r = saved.resources.iter().find(|r| r.name == "Klick").unwrap();
    let tree = jam_skin_format::script::read_fsxml(&r.data).unwrap();
    let want = SRC.replace("'alt');", "'alt'); exit");
    assert_eq!(
        strip_positions(&tree),
        strip_positions(&compile(&want).unwrap())
    );
    let mut f = Form::load(&saved, "AIMPMainForm").unwrap();
    f.layout((200, 100));
    assert_eq!(f.fire_event("Play", "Click", vec![]), Ok(true));
    let hint = f
        .find("Box")
        .unwrap()
        .properties
        .iter()
        .find(|p| p.get_attr("name") == Some("Hint"))
        .and_then(|p| p.get_attr("value"))
        .map(str::to_owned);
    assert_eq!(hint.as_deref(), Some("alt"), "{:?}", f.script_log());
    let _ = std::fs::remove_dir_all(&dir);
}

const DOWN: u32 = 0xFF54;

/// Player-Fenster (Titel mit „JamPlayer“, nicht der Editor).
fn find_player(conn: &RustConnection, w: Window) -> Option<Window> {
    let tree = conn.query_tree(w).ok()?.reply().ok()?;
    for &c in &tree.children {
        let viewable = conn
            .get_window_attributes(c)
            .ok()
            .and_then(|x| x.reply().ok())
            .is_some_and(|a| a.map_state == MapState::VIEWABLE);
        let t = title(conn, c);
        if viewable && t.contains("JAM|Player") && !t.contains("Skin-Editor") {
            return Some(c);
        }
        if let Some(f) = find_player(conn, c) {
            return Some(f);
        }
    }
    None
}

/// Ziehen mit der Maus (Fensterkoordinaten der Vorschau).
fn drag_preview(
    conn: &RustConnection,
    root: Window,
    o: (i16, i16),
    from: (i32, i32),
    to: (i32, i32),
) {
    let at = |p: (i32, i32)| {
        (
            o.0 + (PREVIEW.0 + p.0) as i16,
            o.1 + (PREVIEW.1 + p.1) as i16,
        )
    };
    let (fx, fy) = at(from);
    let (tx, ty) = at(to);
    fake(conn, root, "move", fx, fy);
    fake(conn, root, "down", fx, fy);
    for k in 1..=4 {
        let x = fx + (tx - fx) * k / 4;
        let y = fy + (ty - fy) * k / 4;
        fake(conn, root, "move", x, y);
    }
    fake(conn, root, "up", tx, ty);
}

/// Z6: kopieren, neuer Skin, ziehen, Strg+Z, einfügen, speichern, im Player öffnen.
#[test]
#[ignore = "braucht einen X-Server (make test-gui startet Xvfb)"]
fn new_skin_drag_undo_paste_save_player() {
    let dir = std::env::temp_dir().join(format!("jam-skin-editor-gui6-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let skin_path = dir.join("quelle.acs5");
    std::fs::write(&skin_path, testskin::acs5()).unwrap();
    let state = dir.join("state.txt");
    let target = dir.join("neu.acs5");
    {
        let (_kill, conn, root, win) = launch_with(&skin_path, &state, Some(&target));
        wait_state(&state, &["selected=AIMPMainForm/AIMPMainForm/Form"]);
        let o = origin(&conn, win, root);
        // `Play` in der Vorschau wählen und kopieren
        let (px, py, _, _) = testskin::PLAY;
        click(
            &conn,
            root,
            o.0 + (PREVIEW.0 + px + 4) as i16,
            o.1 + (PREVIEW.1 + py + 4) as i16,
        );
        wait_state(
            &state,
            &["selected=AIMPMainForm/Play/Button", "focus=Preview"],
        );
        conn.set_input_focus(xproto::InputFocus::PARENT, win, x11rb::CURRENT_TIME)
            .unwrap();
        conn.flush().unwrap();
        std::thread::sleep(Duration::from_millis(200));
        press(&conn, root, 'c' as u32, true);
        wait_line(&state, "info=", "1 Element(e) kopiert");
        // neuer Skin
        press(&conn, root, 'n' as u32, true);
        let s = wait_state(&state, &["dirty=true"]);
        assert!(s.contains("Neuer Skin.acs5"), "{s}");
        // Knopf `Stopp` (Bedienfeld unter der Titelleiste: 64, 20 + 4) ziehen
        drag_preview(&conn, root, o, (76, 36), (76 + 30, 36 + 8));
        wait_state(&state, &["selected=AIMPMainForm/Stopp/Button"]);
        wait_line(&state, "undo=", "Verschieben");
        press(&conn, root, 'z' as u32, true);
        wait_line(&state, "redo=", "Verschieben");
        // einfügen hinter `Stopp`
        press(&conn, root, 'v' as u32, true);
        wait_state(&state, &["selected=AIMPMainForm/Play/Button"]);
        wait_line(&state, "info=", "1 Element(e) eingefügt");
        // speichern: neuer Skin fragt nach dem Ort (Testzugang)
        press(&conn, root, 's' as u32, true);
        wait_state(&state, &["dirty=false"]);
    }
    // gespeichert: Play samt Bild im Hauptformular, Stopp an alter Stelle
    let saved = read_skin(&std::fs::read(&target).unwrap()).unwrap().skin;
    assert!(saved.resources.iter().any(|r| r.name == "Btn"));
    let f = Form::load(&saved, "AIMPMainForm").unwrap();
    assert!(f.find("Play").is_some());
    let size = f.initial_size();
    // der Player öffnet den Skin: Fenster in der Anfangsgröße; „Schließen“ beendet ihn
    let player = Path::new(env!("CARGO_BIN_EXE_jam-skin-editor")).with_file_name("jamplayer");
    assert!(
        player.exists(),
        "{} fehlt (make test-gui baut ihn vorher)",
        player.display()
    );
    let child = Command::new(&player)
        .arg("--no-session")
        .arg("--skin")
        .arg(&target)
        .env("HOME", &dir)
        .env("XDG_CONFIG_HOME", dir.join("config"))
        .env("XDG_DATA_HOME", dir.join("data"))
        .env("XDG_CACHE_HOME", dir.join("cache"))
        .spawn()
        .unwrap();
    let mut child = Kill(child);
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let start = Instant::now();
    let win = loop {
        if let Some(w) = find_player(&conn, root) {
            break w;
        }
        assert!(
            child.0.try_wait().unwrap().is_none(),
            "jamplayer vorzeitig beendet"
        );
        assert!(start.elapsed() < TIMEOUT, "kein Player-Fenster");
        std::thread::sleep(Duration::from_millis(100));
    };
    let geo = conn.get_geometry(win).unwrap().reply().unwrap();
    assert_eq!((u32::from(geo.width), u32::from(geo.height)), size);
    std::thread::sleep(Duration::from_millis(500));
    let o = origin(&conn, win, root);
    click(&conn, root, o.0 + size.0 as i16 - 12, o.1 + 10);
    let status = loop {
        if let Some(s) = child.0.try_wait().unwrap() {
            break s;
        }
        assert!(
            start.elapsed() < TIMEOUT * 2,
            "Player nach „Schließen“ nicht beendet"
        );
        std::thread::sleep(Duration::from_millis(50));
    };
    assert!(status.success(), "{status:?}");
    let _ = std::fs::remove_dir_all(&dir);
}
