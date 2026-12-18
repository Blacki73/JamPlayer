//! Smoke-Test der Skin-Oberfläche (Testversion T1) unter X11, gedacht für Xvfb:
//! `make test-gui`. `jamplayer --skin <synthetischer Skin>` öffnet ein Fenster. Geprüft werden
//! die Fenstergröße (Anfangsgröße des Formulars), der Inhalt per Bildschirmfoto (gleich dem
//! Rahmen, den `skin-render` erzeugt) und das Beenden durch Schließen (`WM_DELETE_WINDOW`).
//! Ohne `DISPLAY` überspringt sich der Test mit Hinweis.

#[path = "../src/testskin.rs"]
mod testskin;

use std::process::{Child, Command};
use std::time::{Duration, Instant};

use jam_render::Surface;
use jam_skin_engine::Form;
use jam_skin_format::migrate::migrate_skin;
use jam_skin_format::read_skin;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    AtomEnum, ClientMessageEvent, ConfigureWindowAux, ConnectionExt, EventMask, ImageFormat,
    MapState, Window,
};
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
        if viewable && title(conn, c).contains("JamPlayer") {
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
                    .chunks_exact(4)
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
