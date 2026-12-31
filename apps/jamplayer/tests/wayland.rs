//! BUG-010: Start unter Wayland (Compositor ohne Bildschirm, `make test-wayland` startet
//! `weston --backend=headless-backend.so`). Geprüft: Das Fenster öffnet ohne Protokollfehler
//! und das Programm läuft weiter – mit dem eigenen Testskin und mit einer Variante, deren
//! Höchstgröße nur die Breite begrenzt (vorher: `u32::MAX` für die Höhe → „width and height
//! must be positive or zero“), auch mit fester Breite (`AllowResizeByWidth=False`, wie der
//! gemeldete Fall). Ohne `WAYLAND_DISPLAY` überspringt sich der Test.

#[path = "../src/testskin.rs"]
mod testskin;
// Byte-Builder für ACS3/ACS4, von `testskin::acs4_many` gebraucht (H5b)
#[path = "../../../crates/jam-skin-format/tests/common/mod.rs"]
mod skin_bytes;

use std::process::{Child, Command};
use std::time::{Duration, Instant};

struct Kill(Child);

impl Drop for Kill {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Kleine stille WAV-Datei (PCM 16 bit, Stereo).
fn silent_wav(path: &std::path::Path, secs: u32) {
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
    v.resize(v.len() + data_len as usize, 0);
    std::fs::write(path, v).unwrap();
}

/// `… set_max_size(400, 16384)`: beide Zahlen in 0 ..= i32::MAX.
fn valid_size_call(line: &str) -> bool {
    let Some(args) = line
        .rsplit_once('(')
        .and_then(|(_, a)| a.split_once(')'))
        .map(|(a, _)| a)
    else {
        return false;
    };
    args.split(',').all(|v| {
        v.trim()
            .parse::<i64>()
            .is_ok_and(|v| (0..=i64::from(i32::MAX)).contains(&v))
    })
}

/// Formate der `wl_shm_pool.create_buffer`-Aufrufe (letztes Argument; 0 = argb8888,
/// 1 = xrgb8888).
fn buffer_formats(log: &str) -> Vec<i64> {
    log.lines()
        .filter(|l| l.contains("wl_shm_pool") && l.contains("create_buffer("))
        .filter_map(|l| {
            let args = l.rsplit_once('(')?.1.split_once(')')?.0;
            args.rsplit(',').next()?.trim().parse().ok()
        })
        .collect()
}

/// BUG-013: Bildschirmfoto über `weston-screenshooter` (weston mit `--debug`, Pixman). Das
/// Fenster des eigenen Testskins wird über seine blaue Playlist-Zeile (120 × 8, unten) gefunden;
/// die durchsichtige Ecke oben links (10 × 10) muss den Hintergrund zeigen, nicht Schwarz.
/// `None`, wenn kein Bildschirmfoto möglich ist.
fn transparent_corner(dir: &std::path::Path) -> Option<Result<(), String>> {
    let shots = dir.join("shot");
    std::fs::create_dir_all(&shots).ok()?;
    let ok = Command::new("weston-screenshooter")
        .current_dir(&shots)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .ok()?
        .success();
    if !ok {
        return None;
    }
    let file = std::fs::read_dir(&shots)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .find(|p| p.extension().is_some_and(|e| e == "png"))?;
    let img = jam_render::decode_png(&std::fs::read(&file).ok()?).ok()?;
    let at = |x: u32, y: u32| {
        let i = ((y * img.width + x) * 4) as usize;
        [img.data[i], img.data[i + 1], img.data[i + 2]]
    };
    // blaue Zeile suchen (reines Blau)
    let mut blue: Option<(u32, u32)> = None;
    for y in 0..img.height {
        for x in 0..img.width {
            if at(x, y) == [0, 0, 255] {
                blue = Some(blue.map_or((x, y), |(bx, by)| (bx.min(x), by.min(y))));
            }
        }
    }
    let Some((bx, by)) = blue else {
        return Some(Err("Fenster im Bildschirmfoto nicht gefunden".into()));
    };
    // Fenster oben links: Playlist beginnt bei y 50
    let (ox, oy) = (bx, by.checked_sub(50)?);
    let corner = at(ox + 3, oy + 3);
    let body = at(ox + 5, oy + 40);
    eprintln!("test-wayland: Bildschirmfoto: Ecke {corner:?}, Fläche {body:?}");
    if body != [128, 128, 128] {
        return Some(Err(format!("Fensterfläche nicht grau: {body:?}")));
    }
    if corner == [0, 0, 0] || corner == body {
        return Some(Err(format!(
            "durchsichtige Ecke zeigt {corner:?} statt des Hintergrunds"
        )));
    }
    Some(Ok(()))
}

#[test]
fn buffer_format_parser() {
    let log = "[1.0]  -> wl_shm_pool@25.create_buffer(new id wl_buffer@26, 0, 120, 58, 480, 0)\n\
               [1.1]  -> wl_shm_pool@23.create_buffer(new id wl_buffer@24, 0, 120, 58, 480, 1)";
    assert_eq!(buffer_formats(log), [0, 1]);
}

#[test]
fn size_call_parser() {
    assert!(valid_size_call(
        "[1.0]  -> xdg_toplevel@15.set_max_size(400, 16384)"
    ));
    assert!(!valid_size_call(
        "[1.0]  -> xdg_toplevel@15.set_max_size(400, -1)"
    ));
    assert!(valid_size_call("-> xdg_toplevel@15.set_min_size(0, 0)"));
}

#[test]
#[ignore = "braucht einen Wayland-Compositor (make test-wayland startet weston headless)"]
fn wayland_window_opens_without_protocol_error() {
    if std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("test-wayland: kein WAYLAND_DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-wl-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let wav = dir.join("still.wav");
    silent_wav(&wav, 10);
    let skins = [
        ("eigen", testskin::acs5()),
        ("nur-breite", testskin::acs5_with_top_max("400,0")),
        // wie Fantasy: AllowResizeByWidth=False → Breite fest, Höhe frei
        ("breite-fest", testskin::acs5_fixed("Width")),
        ("hoehe-fest", testskin::acs5_fixed("Height")),
    ];
    let mut failed = Vec::new();
    for (name, data) in skins {
        let skin = dir.join(format!("{name}.acs5"));
        std::fs::write(&skin, data).unwrap();
        let log = dir.join(format!("{name}.txt"));
        let child = Command::new(env!("CARGO_BIN_EXE_jamplayer"))
            .arg("--no-session")
            .arg("--skin")
            .arg(&skin)
            .arg(&wav)
            .env_remove("DISPLAY")
            // Protokollmitschnitt: Weston 10 lehnt negative Größen nicht ab, daher werden die
            // gesendeten `set_min_size`/`set_max_size` selbst geprüft
            .env("WAYLAND_DEBUG", "1")
            .stderr(std::fs::File::create(&log).unwrap())
            .spawn()
            .unwrap();
        let mut child = Kill(child);
        // einige Sekunden laufen lassen: Fehler beim Öffnen beenden das Programm sofort
        let start = Instant::now();
        let mut exited = None;
        while start.elapsed() < Duration::from_secs(3) {
            if let Some(s) = child.0.try_wait().unwrap() {
                exited = Some(s);
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        // BUG-013: Bildschirmfoto (nur eigener Testskin, wenn möglich)
        if name == "eigen"
            && exited.is_none()
            && std::env::var_os("JAM_WL_SCREENSHOT").is_some_and(|v| !v.is_empty())
        {
            match transparent_corner(&dir) {
                Some(Ok(())) => {}
                Some(Err(e)) => failed.push(format!("{name}: {e}")),
                None => eprintln!("test-wayland: kein Bildschirmfoto möglich"),
            }
        }
        drop(child);
        let err = std::fs::read_to_string(&log).unwrap_or_default();
        eprintln!("test-wayland: {name}: {:?}", exited);
        let sizes: Vec<&str> = err
            .lines()
            .filter(|l| l.contains("xdg_toplevel") && l.contains("_size("))
            .collect();
        eprintln!("test-wayland: {name}: {sizes:?}");
        let bad = sizes.iter().any(|l| !valid_size_call(l));
        let opened = err.contains("xdg_toplevel") && err.contains("set_min_size(");
        // BUG-013: Puffer mit Alpha (argb8888 = 0)
        let formats = buffer_formats(&err);
        eprintln!("test-wayland: {name}: Pufferformate {formats:?}");
        if formats.is_empty() || formats.iter().any(|&f| f != 0) {
            failed.push(format!(
                "{name}: Pufferformate {formats:?} statt argb8888 (0)"
            ));
        }
        if exited.is_some()
            || bad
            || !opened
            || err.contains("Protocol error")
            || err.contains("Fehler: Fenster")
        {
            let tail: Vec<&str> = err.lines().filter(|l| !l.contains("] ")).collect();
            failed.push(format!(
                "{name}: beendet {exited:?}, Fenster {opened}, Größen {sizes:?}\n{}",
                tail.join("\n")
            ));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

/// Kleine WAV-Datei mit Sinuston (PCM 16 bit, Stereo).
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

/// U7: Bildschirmfoto über `weston-screenshooter` enthält ein Pixel in der Säulenfarbe des
/// Spektrums. `None`, wenn kein Bildschirmfoto möglich ist.
fn screenshot_has(dir: &std::path::Path, rgb: [u8; 3]) -> Option<bool> {
    let shots = dir.join("shot-smoke");
    let _ = std::fs::remove_dir_all(&shots);
    std::fs::create_dir_all(&shots).ok()?;
    let ok = Command::new("weston-screenshooter")
        .current_dir(&shots)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .ok()?
        .success();
    if !ok {
        return None;
    }
    let file = std::fs::read_dir(&shots)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .find(|p| p.extension().is_some_and(|e| e == "png"))?;
    let img = jam_render::decode_png(&std::fs::read(&file).ok()?).ok()?;
    Some(img.data.as_chunks::<4>().0.iter().any(|c| c[..3] == rgb))
}

/// U7 (Freigabe 0.3.0): Smoke-Test unter Wayland (weston headless). Ohne Eingabegerät lassen
/// sich dort keine Klicks erzeugen (Rückfrage 188): Das Equalizer-Fenster öffnet über den
/// gespeicherten Zustand, das Spektrum beim Testton wird per Bildschirmfoto geprüft (wenn
/// `weston-screenshooter` geht), Beenden über MPRIS `Quit` (mit Session-Bus, sonst Abbruch
/// ohne Prüfung des Exit-Codes). Erwartet: zwei Fenster (Haupt- und Equalizer-Fenster), keine
/// Protokollfehler, keine Skriptfehler, Exit-Code 0 und gespeicherte Sitzung.
#[test]
#[ignore = "braucht einen Wayland-Compositor (make smoke / make test-wayland starten weston)"]
fn wayland_smoke_equalizer_spectrum() {
    if std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("smoke-wayland: kein WAYLAND_DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-wl-smoke-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let skin = dir.join("eq.acs5");
    std::fs::write(&skin, testskin::acs5_equalizer()).unwrap();
    let tone = dir.join("ton.wav");
    tone_wav(&tone, 30, 1000.0, 0.5);
    let session = dir.join("sitzung.json");
    let mut st = jam_session::state::SessionState::default();
    st.equalizer_window = true;
    st.save(&session).unwrap();
    let log = dir.join("stderr.txt");
    let child = Command::new(env!("CARGO_BIN_EXE_jamplayer"))
        .arg("--new-instance")
        .arg("--session")
        .arg(&session)
        .arg("--skin")
        .arg(&skin)
        .arg(&tone)
        .env_remove("DISPLAY")
        .env("WAYLAND_DEBUG", "1")
        .stderr(std::fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    let mut child = Kill(child);
    let stderr = || std::fs::read_to_string(&log).unwrap_or_default();
    let toplevels = || {
        stderr()
            .lines()
            .filter(|l| l.contains("-> ") && l.contains(".get_toplevel("))
            .count()
    };
    let start = Instant::now();
    while toplevels() < 2 {
        assert!(
            child.0.try_wait().unwrap().is_none(),
            "jamplayer vorzeitig beendet:\n{}",
            stderr()
        );
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "kein Equalizer-Fenster ({} Fenster)",
            toplevels()
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    let shots = std::env::var_os("JAM_WL_SCREENSHOT").is_some_and(|v| !v.is_empty());
    if shots {
        let c = testskin::SPECTRUM_COLOR;
        let bar = [c[2], c[1], c[0]];
        let t = Instant::now();
        loop {
            match screenshot_has(&dir, bar) {
                Some(true) => break,
                None => {
                    eprintln!("smoke-wayland: kein Bildschirmfoto möglich");
                    break;
                }
                Some(false) => {}
            }
            assert!(
                t.elapsed() < Duration::from_secs(10),
                "Spektrum im Bildschirmfoto nicht gefunden"
            );
            std::thread::sleep(Duration::from_millis(200));
        }
    } else {
        std::thread::sleep(Duration::from_secs(1));
    }
    let bus = std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_some();
    let status = if bus {
        let ok = Command::new("dbus-send")
            .args(["--session", "--type=method_call", "--print-reply"])
            .arg("--dest=org.mpris.MediaPlayer2.jamplayer")
            .arg("/org/mpris/MediaPlayer2")
            .arg("org.mpris.MediaPlayer2.Quit")
            .stdout(std::process::Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        assert!(ok, "MPRIS Quit:\n{}", stderr());
        let t = Instant::now();
        loop {
            if let Some(s) = child.0.try_wait().unwrap() {
                break Some(s);
            }
            assert!(t.elapsed() < Duration::from_secs(10), "nicht beendet");
            std::thread::sleep(Duration::from_millis(100));
        }
    } else {
        eprintln!("smoke-wayland: kein Session-Bus, Beenden durch Abbruch");
        assert!(child.0.try_wait().unwrap().is_none(), "{}", stderr());
        None
    };
    drop(child);
    let err = stderr();
    let plain: Vec<&str> = err.lines().filter(|l| !l.contains("] ")).collect();
    assert!(!err.contains("Protocol error"), "{}", plain.join("\n"));
    assert!(!err.contains("Skriptfehler"), "{}", plain.join("\n"));
    assert!(!err.contains("panicked"), "{}", plain.join("\n"));
    if let Some(s) = status {
        assert!(s.success(), "Exit-Code {s:?}:\n{}", plain.join("\n"));
        let st = jam_session::state::SessionState::load(&session)
            .unwrap()
            .unwrap();
        assert!(st.equalizer_window, "Equalizer-Fenster gespeichert");
    }
    eprintln!("smoke-wayland: Equalizer-Fenster, Spektrum (Bildschirmfoto {shots}), Beenden ok");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Bildschirmfoto über `weston-screenshooter` (Pixel RGB, Breite, Höhe); `None`, wenn keins
/// möglich ist.
fn screenshot(dir: &std::path::Path, name: &str) -> Option<(Vec<[u8; 3]>, u32, u32)> {
    let shots = dir.join(name);
    let _ = std::fs::remove_dir_all(&shots);
    std::fs::create_dir_all(&shots).ok()?;
    let ok = Command::new("weston-screenshooter")
        .current_dir(&shots)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .ok()?
        .success();
    if !ok {
        return None;
    }
    let file = std::fs::read_dir(&shots)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .find(|p| p.extension().is_some_and(|e| e == "png"))?;
    let img = jam_render::decode_png(&std::fs::read(&file).ok()?).ok()?;
    let px = img
        .data
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| [c[0], c[1], c[2]])
        .collect();
    Some((px, img.width, img.height))
}

/// Umschließendes Rechteck (x0, y0, x1, y1) aller Pixel der Farbe `rgb`.
fn bounds(px: &[[u8; 3]], width: u32, rgb: [u8; 3]) -> Option<(u32, u32, u32, u32)> {
    let mut b: Option<(u32, u32, u32, u32)> = None;
    for (i, p) in px.iter().enumerate() {
        if *p == rgb {
            let (x, y) = (i as u32 % width, i as u32 / width);
            b = Some(b.map_or((x, y, x, y), |(a, c, d, e)| {
                (a.min(x), c.min(y), d.max(x), e.max(y))
            }));
        }
    }
    b
}

/// V6: Menüs unter Wayland als `xdg_popup` an der richtigen Stelle. Ohne Eingabegerät öffnet
/// der Testzugang `JAMPLAYER_TEST_MENU=x,y` das Kontextmenü an (x, y) des Hauptfensters,
/// sobald es gezeichnet ist. Geprüft: Das Menü ist ein Popup (ein `get_popup`, kein zweites
/// `get_toplevel`), keine Protokollfehler; im Bildschirmfoto liegt die linke obere Ecke des
/// Menürahmens (`ColorBorder1`) genau an Fensterursprung + (x, y). Das Fenster wird über die
/// blaue Playlist-Zeile gefunden (wie BUG-013). Umklappen und Verschieben am Bildschirmrand
/// übernimmt der Compositor; weston 10 setzt `constraint_adjustment` nicht um (beobachtet:
/// ein Menü über den unteren Rand wird abgeschnitten), geprüft wird daher nur, dass der
/// Positioner sie verlangt (`flip_x|flip_y|slide_x|slide_y` = 15) und am Punkt hängt.
#[test]
#[ignore = "braucht einen Wayland-Compositor (make test-wayland startet weston headless)"]
fn wayland_menu_is_popup_at_anchor() {
    if std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("test-wayland: kein WAYLAND_DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-wl-menu-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let wav = dir.join("still.wav");
    silent_wav(&wav, 10);
    let data = testskin::acs5();
    let skin = dir.join("eigen.acs5");
    std::fs::write(&skin, &data).unwrap();
    // Rahmenfarbe der Menüs (ARGB) aus dem Skin
    let parsed = jam_skin_format::read_skin(&data).unwrap().skin;
    let migrated = jam_skin_format::migrate::migrate_skin(&parsed)
        .unwrap()
        .skin;
    let border = jam_skin_engine::Form::load(&migrated, "AIMPMainForm")
        .unwrap()
        .menu_look()
        .border1;
    let rgb = [(border >> 16) as u8, (border >> 8) as u8, border as u8];
    let shots = std::env::var_os("JAM_WL_SCREENSHOT").is_some_and(|v| !v.is_empty());
    let mut failed = Vec::new();
    for (name, at) in [("innen", (20, 30))] {
        let log = dir.join(format!("{name}.txt"));
        let child = Command::new(env!("CARGO_BIN_EXE_jamplayer"))
            .arg("--no-session")
            .arg("--skin")
            .arg(&skin)
            .arg(&wav)
            .env_remove("DISPLAY")
            .env("WAYLAND_DEBUG", "1")
            .env("JAMPLAYER_TEST_MENU", format!("{},{}", at.0, at.1))
            .stderr(std::fs::File::create(&log).unwrap())
            .spawn()
            .unwrap();
        let mut child = Kill(child);
        let stderr = || std::fs::read_to_string(&log).unwrap_or_default();
        let start = Instant::now();
        while !stderr().contains(".get_popup(") {
            if child.0.try_wait().unwrap().is_some() || start.elapsed() > Duration::from_secs(10) {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        // Zeit für das erste Bild des Menüs
        std::thread::sleep(Duration::from_millis(700));
        let shot = if shots {
            screenshot(&dir, &format!("shot-{name}"))
        } else {
            None
        };
        let exited = child.0.try_wait().unwrap();
        drop(child);
        let err = stderr();
        let plain: Vec<&str> = err.lines().filter(|l| !l.contains("] ")).collect();
        let sent = |what: &str| {
            err.lines()
                .filter(|l| l.contains("-> ") && l.contains(what))
                .count()
        };
        let (toplevels, popups) = (sent(".get_toplevel("), sent(".get_popup("));
        let positioner: Vec<&str> = err
            .lines()
            .filter(|l| l.contains("-> ") && l.contains("xdg_positioner") && l.contains(".set_"))
            .collect();
        eprintln!(
            "test-wayland: Menü {name}: {toplevels} Fenster, {popups} Popups, {positioner:?}"
        );
        if exited.is_some() || err.contains("Protocol error") || err.contains("panicked") {
            failed.push(format!("{name}: beendet {exited:?}\n{}", plain.join("\n")));
            continue;
        }
        let wanted = [
            ".set_constraint_adjustment(15)".to_owned(),
            format!(".set_anchor_rect({}, {}, 1, 1)", at.0, at.1 - 1),
        ];
        if let Some(w) = wanted
            .iter()
            .find(|w| !positioner.iter().any(|l| l.contains(w.as_str())))
        {
            failed.push(format!("{name}: Positioner ohne {w}: {positioner:?}"));
        }
        if popups != 1 || toplevels != 1 {
            failed.push(format!(
                "{name}: {popups} Popups, {toplevels} Fenster (erwartet je 1)\n{}",
                plain.join("\n")
            ));
            continue;
        }
        let Some((px, w, h)) = shot else {
            if shots {
                eprintln!("test-wayland: kein Bildschirmfoto möglich");
            }
            continue;
        };
        let Some((bx, by, _, _)) = bounds(&px, w, [0, 0, 255]) else {
            failed.push(format!("{name}: Fenster im Bildschirmfoto nicht gefunden"));
            continue;
        };
        let origin = (bx as i32, by as i32 - 50);
        let Some((x0, y0, x1, y1)) = bounds(&px, w, rgb) else {
            failed.push(format!("{name}: Menü im Bildschirmfoto nicht gefunden"));
            continue;
        };
        eprintln!(
            "test-wayland: Menü {name}: Fenster bei {origin:?}, Menü ({x0}, {y0})–({x1}, {y1}), \
             Bildschirm {w}×{h}"
        );
        let want = (origin.0 + at.0, origin.1 + at.1);
        if (x0 as i32, y0 as i32) != want {
            failed.push(format!("{name}: Menü bei ({x0}, {y0}) statt {want:?}"));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

/// Größen (Breite, Höhe) der `wl_shm_pool.create_buffer`-Aufrufe.
fn buffer_sizes(log: &str) -> Vec<(i64, i64)> {
    log.lines()
        .filter(|l| l.contains("wl_shm_pool") && l.contains("create_buffer("))
        .filter_map(|l| {
            let args: Vec<i64> = l
                .rsplit_once('(')?
                .1
                .split_once(')')?
                .0
                .split(',')
                .skip(2)
                .filter_map(|v| v.trim().parse().ok())
                .collect();
            Some((*args.first()?, *args.get(1)?))
        })
        .collect()
}

#[test]
fn buffer_size_parser() {
    let log = "[1.0]  -> wl_shm_pool@25.create_buffer(new id wl_buffer@26, 0, 120, 58, 480, 0)";
    assert_eq!(buffer_sizes(log), [(120, 58)]);
}

/// D6 (`ui-scaling.md` §7 Testfall 6): mit erzwungenem Faktor 1,5 (`--scale 150`) ist der Puffer
/// des Hauptfensters die logische Größe · 1,5.
#[test]
#[ignore = "braucht einen Wayland-Compositor (make test-wayland startet weston headless)"]
fn wayland_scale_150_buffer() {
    if std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("test-wayland: kein WAYLAND_DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-wl-scale-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let skin = dir.join("eigen.acs5");
    std::fs::write(&skin, testskin::acs5()).unwrap();
    let first_buffer = |scale: Option<&str>| {
        let log = dir.join(format!("log-{}.txt", scale.unwrap_or("auto")));
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_jamplayer"));
        cmd.arg("--no-session").arg("--skin").arg(&skin);
        if let Some(s) = scale {
            cmd.arg("--scale").arg(s);
        }
        let child = cmd
            .env_remove("DISPLAY")
            .env("WAYLAND_DEBUG", "1")
            .stderr(std::fs::File::create(&log).unwrap())
            .spawn()
            .unwrap();
        let child = Kill(child);
        let start = Instant::now();
        let mut sizes = Vec::new();
        while start.elapsed() < Duration::from_secs(5) && sizes.is_empty() {
            std::thread::sleep(Duration::from_millis(200));
            sizes = buffer_sizes(&std::fs::read_to_string(&log).unwrap_or_default());
        }
        drop(child);
        eprintln!("test-wayland: Skalierung {scale:?}: Puffer {sizes:?}");
        sizes.first().copied()
    };
    let plain = first_buffer(None).expect("Puffer ohne --scale");
    let scaled = first_buffer(Some("150")).expect("Puffer mit --scale 150");
    let _ = std::fs::remove_dir_all(&dir);
    let want = |v: i64| (v as f64 * 1.5).round() as i64;
    assert_eq!(scaled, (want(plain.0), want(plain.1)), "{plain:?}");
}

/// BUG-091: „Über“ unter Wayland bei 130 % – Hauptmenü › „Über“ (Meldungsfenster) und
/// Einstellungen › Seite „Über“ (Logo): das Programm bleibt bedienbar und beendet sich auf
/// SIGTERM sauber (vorher: Player und Dialog eingefroren). N11: im Leerlauf mit offenem
/// Dialog höchstens 0,08 s Rechenzeit und 10 `commit` in 2 s (vorher 0,18 s mit dem Testskin,
/// mit JAM Dark mehr: die Größe des Meldungsfensters wurde bei jedem Takt dreimal aus dem
/// ganzen Text neu umbrochen; nachher 0–0,01 s).
#[test]
#[ignore = "braucht einen Wayland-Compositor (make test-wayland startet weston headless)"]
fn wayland_about_stays_responsive() {
    if std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("test-wayland: kein WAYLAND_DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-wl-about-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let skin = dir.join("eigen.acs5");
    std::fs::write(&skin, testskin::acs5()).unwrap();
    let mut failed = Vec::new();
    for cmd in ["about", "settings.about"] {
        let log = dir.join(format!("{cmd}.txt"));
        let child = Command::new(env!("CARGO_BIN_EXE_jamplayer"))
            .arg("--no-session")
            .arg("--skin")
            .arg(&skin)
            .args(["--scale", "130"])
            .env_remove("DISPLAY")
            .env("WAYLAND_DEBUG", "1")
            .env("JAMPLAYER_TEST_COMMAND", cmd)
            .stderr(std::fs::File::create(&log).unwrap())
            .spawn()
            .unwrap();
        let mut child = Kill(child);
        let text = || std::fs::read_to_string(&log).unwrap_or_default();
        // zweites Fenster (Dialog)
        let start = Instant::now();
        while text().matches(".get_toplevel(").count() < 2
            && start.elapsed() < Duration::from_secs(10)
        {
            std::thread::sleep(Duration::from_millis(100));
        }
        std::thread::sleep(Duration::from_secs(1));
        // N11 (BUG-091): Leerlauf mit offenem Dialog – kaum Rechenzeit, kaum neue Bilder
        let pid = child.0.id().to_string();
        let cpu = || {
            let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
            // nach dem Programmnamen in Klammern: Feld 14/15 (utime/stime) = Index 11/12
            let rest = stat.rsplit_once(')').map_or("", |r| r.1);
            let f: Vec<u64> = rest
                .split_whitespace()
                .map(|v| v.parse().unwrap_or(0))
                .collect();
            f.get(11).copied().unwrap_or(0) + f.get(12).copied().unwrap_or(0)
        };
        let (cpu0, commits0) = (cpu(), text().matches(".commit()").count());
        std::thread::sleep(Duration::from_secs(2));
        let (cpu1, commits1) = (cpu(), text().matches(".commit()").count());
        // Takte zu 1/100 s (Linux USER_HZ)
        let idle_cpu = cpu1.saturating_sub(cpu0);
        let idle_commits = commits1.saturating_sub(commits0);
        eprintln!(
            "test-wayland: {cmd}: Leerlauf 2 s: CPU {idle_cpu}/100 s, commits {idle_commits}"
        );
        if idle_cpu > 8 || idle_commits > 10 {
            failed.push(format!(
                "{cmd}: Leerlauf 2 s zu teuer: CPU {idle_cpu}/100 s, commits {idle_commits}"
            ));
        }
        let _ = Command::new("kill").args(["-TERM", &pid]).status();
        let start = Instant::now();
        let status = loop {
            if let Some(s) = child.0.try_wait().unwrap() {
                break Some(s);
            }
            if start.elapsed() > Duration::from_secs(5) {
                break None;
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        let t = text();
        eprintln!(
            "test-wayland: {cmd}: Ende {status:?}, Fenster {}, Zeilen {}, commits {}",
            t.matches(".get_toplevel(").count(),
            t.lines().count(),
            t.matches(".commit()").count()
        );
        if !status.is_some_and(|s| s.success()) || t.matches(".get_toplevel(").count() < 2 {
            let tail: Vec<&str> = t.lines().rev().take(40).collect();
            let tail: Vec<&str> = tail.into_iter().rev().collect();
            failed.push(format!("{cmd}: {status:?}\n{}", tail.join("\n")));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(failed.is_empty(), "{}", failed.join("\n\n"));
}

/// BUG-096: Oberfläche und lokale Lage des Zeigers nach dem letzten `wl_pointer.enter` bzw.
/// `motion` im Protokoll von `WAYLAND_DEBUG` (`surface`: zuletzt betretene Oberfläche,
/// wird fortgeschrieben).
fn pointer_at(log: &str, surface: &mut Option<u32>) -> Option<(u32, (f64, f64))> {
    let mut last = None;
    for line in log.lines() {
        if !line.contains("wl_pointer@") || line.contains(" -> ") {
            continue;
        }
        let enter = line.contains(".enter(");
        let Some((_, args)) = line
            .split_once(".enter(")
            .or_else(|| line.split_once(".motion("))
        else {
            continue;
        };
        let f: Vec<&str> = args.trim_end_matches(')').split(", ").collect();
        let (x, y) = if enter {
            if f.len() < 4 {
                continue;
            }
            *surface = f[1]
                .strip_prefix("wl_surface@")
                .and_then(|s| s.parse().ok());
            (f[2], f[3])
        } else {
            if f.len() < 3 {
                continue;
            }
            (f[1], f[2])
        };
        if let (Some(s), Ok(x), Ok(y)) = (*surface, x.parse(), y.parse()) {
            last = Some((s, (x, y)));
        }
    }
    last
}

/// BUG-096: `wl_surface`- und `xdg_toplevel`-Nummern der Fenster in der Reihenfolge ihres
/// Entstehens (aus `get_xdg_surface` und `get_toplevel`).
fn toplevels(log: &str) -> Vec<(u32, u32)> {
    let num = |s: &str, pre: &str| -> Option<u32> {
        let i = s.find(pre)? + pre.len();
        s[i..]
            .chars()
            .take_while(char::is_ascii_digit)
            .collect::<String>()
            .parse()
            .ok()
    };
    let mut xdg = std::collections::HashMap::new();
    let mut out = Vec::new();
    for line in log.lines().filter(|l| l.contains(" -> ")) {
        if line.contains(".get_xdg_surface(") {
            if let (Some(x), Some(s)) = (num(line, "xdg_surface@"), num(line, "wl_surface@")) {
                xdg.insert(x, s);
            }
        } else if line.contains(".get_toplevel(") {
            let (Some(x), Some(t)) = (num(line, "xdg_surface@"), num(line, "xdg_toplevel@")) else {
                continue;
            };
            if let Some(&s) = xdg.get(&x) {
                out.push((s, t));
            }
        }
    }
    out
}

#[test]
fn pointer_and_toplevel_parser() {
    let log = "[1.0]  -> xdg_wm_base@6.get_xdg_surface(new id xdg_surface@20, wl_surface@18)\n\
               [1.1]  -> xdg_surface@20.get_toplevel(new id xdg_toplevel@21)\n\
               [2.0] wl_pointer@17.enter(55, wl_surface@18, 40.00000000, 8.50000000)\n\
               [2.1] wl_pointer@17.motion(99, 42.00000000, 9.00000000)\n";
    assert_eq!(toplevels(log), vec![(18, 21)]);
    let mut s = None;
    assert_eq!(pointer_at(log, &mut s), Some((18, (42.0, 9.0))));
    let more = "[3.0] wl_pointer@17.motion(1, 1.0, 2.0)\n";
    assert_eq!(pointer_at(more, &mut s), Some((18, (1.0, 2.0))));
}

/// BUG-096: gestartete Prozesse (Xvfb, weston, Programm) und ihr Laufzeitordner.
struct Spawned(Vec<Kill>, std::path::PathBuf);

impl Drop for Spawned {
    fn drop(&mut self) {
        // in umgekehrter Reihenfolge beenden: erst das Programm, zuletzt Xvfb
        while let Some(k) = self.0.pop() {
            drop(k);
        }
        let _ = std::fs::remove_dir_all(&self.1);
    }
}

/// BUG-096: Keycode der Taste `keysym` in der Belegung des X-Servers.
fn x_keycode(conn: &x11rb::rust_connection::RustConnection, keysym: u32) -> u8 {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::ConnectionExt as _;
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

/// BUG-096: Strg+Ziehen an der Titelleiste der abgelösten Playlist auf das Hauptfenster dockt
/// sie unter Wayland an: internes Ziehen und Ablegen (`wl_data_device.start_drag`), Ablegen
/// über dem Hauptfenster, Kennmarke gelesen (`wl_data_offer.receive` mit `text/plain`), das
/// Playlist-Fenster geht zu. Ohne Strg verschiebt Ziehen das Fenster weiter
/// (`xdg_toplevel.move`, kein Ziehen und Ablegen). weston headless hat kein Eingabegerät –
/// der Test startet deshalb weston mit dem X11-Backend in einem eigenen Xvfb und gibt Maus
/// und Strg per XTEST ein. Ohne Xvfb oder weston übersprungen.
#[test]
#[ignore = "braucht weston und Xvfb (make test-wayland)"]
fn wayland_ctrl_drag_docks_playlist() {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{self, ConnectionExt as _};
    use x11rb::protocol::xtest::ConnectionExt as _;
    let have = |b: &str| {
        Command::new("sh")
            .args(["-c", &format!("command -v {b}")])
            .output()
            .is_ok_and(|o| o.status.success())
    };
    if !have("weston") || !have("Xvfb") {
        eprintln!("test-wayland: weston oder Xvfb fehlt, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-wl-dock-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    let mut procs = Spawned(Vec::new(), dir.clone());
    // freie Anzeige für Xvfb
    let n = (0..100)
        .map(|k| 300 + (k + std::process::id()) % 300)
        .find(|k| !std::path::Path::new(&format!("/tmp/.X11-unix/X{k}")).exists())
        .unwrap();
    let display = format!(":{n}");
    procs.0.push(Kill(
        Command::new("Xvfb")
            .args([
                display.as_str(),
                "-screen",
                "0",
                "1024x768x24",
                "-nolisten",
                "tcp",
            ])
            .stderr(std::fs::File::create(dir.join("xvfb.txt")).unwrap())
            .spawn()
            .unwrap(),
    ));
    let start = Instant::now();
    let (conn, screen) = loop {
        if let Ok(c) = x11rb::rust_connection::RustConnection::connect(Some(&display)) {
            break c;
        }
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "Xvfb startet nicht"
        );
        std::thread::sleep(Duration::from_millis(100));
    };
    let root = conn.setup().roots[screen].root;
    procs.0.push(Kill(
        Command::new("weston")
            .args([
                "--backend=x11-backend.so",
                "--socket=jam-dock",
                "--use-pixman",
                "--width=1000",
                "--height=740",
                "--idle-time=0",
            ])
            .env("DISPLAY", &display)
            .env("XDG_RUNTIME_DIR", &dir)
            .stderr(std::fs::File::create(dir.join("weston.txt")).unwrap())
            .spawn()
            .unwrap(),
    ));
    let start = Instant::now();
    while !dir.join("jam-dock").exists() {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "weston startet nicht"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    // Lage des weston-Fensters auf dem X-Bildschirm
    let start = Instant::now();
    let (wwin, (ox, oy)) = loop {
        let tree = conn.query_tree(root).unwrap().reply().unwrap();
        let found = tree.children.iter().find_map(|&w| {
            let g = conn.get_geometry(w).ok()?.reply().ok()?;
            let a = conn.get_window_attributes(w).ok()?.reply().ok()?;
            (g.width == 1000 && a.map_state == xproto::MapState::VIEWABLE)
                .then_some((w, (i32::from(g.x), i32::from(g.y))))
        });
        if let Some(f) = found {
            break f;
        }
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "weston-Fenster fehlt"
        );
        std::thread::sleep(Duration::from_millis(100));
    };
    conn.set_input_focus(xproto::InputFocus::PARENT, wwin, x11rb::CURRENT_TIME)
        .unwrap();
    conn.flush().unwrap();
    let skin = dir.join("JAMDark.jamps");
    let themes = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes/jamdark");
    jam_tools::theme::build_to(&themes, &skin).unwrap();
    let log = dir.join("player.txt");
    let cfg = dir.join("cfg");
    procs.0.push(Kill(
        Command::new(env!("CARGO_BIN_EXE_jamplayer"))
            .arg("--no-session")
            .arg("--skin")
            .arg(&skin)
            .env_remove("DISPLAY")
            .env("XDG_RUNTIME_DIR", &dir)
            .env("WAYLAND_DISPLAY", "jam-dock")
            .env("XDG_CONFIG_HOME", cfg.join("config"))
            .env("XDG_DATA_HOME", cfg.join("data"))
            .env("XDG_CACHE_HOME", cfg.join("cache"))
            .env("WAYLAND_DEBUG", "1")
            .env("JAMPLAYER_TEST_COMMAND", "pl.detach")
            .stderr(std::fs::File::create(&log).unwrap())
            .spawn()
            .unwrap(),
    ));
    let text = || std::fs::read_to_string(&log).unwrap_or_default();
    let start = Instant::now();
    while toplevels(&text()).len() < 2 && start.elapsed() < Duration::from_secs(15) {
        std::thread::sleep(Duration::from_millis(100));
    }
    std::thread::sleep(Duration::from_secs(1));
    let tops = toplevels(&text());
    assert!(tops.len() >= 2, "abgelöste Playlist fehlt: {tops:?}");
    let (main_s, pl) = (tops[0].0, tops[1]);
    let fake = |ty: u8, detail: u8, (x, y): (i32, i32)| {
        let (x, y) = ((ox + x) as i16, (oy + y) as i16);
        conn.xtest_fake_input(ty, detail, 0, root, x, y, 0).unwrap();
        conn.flush().unwrap();
        std::thread::sleep(Duration::from_millis(40));
    };
    // Lage beider Fenster: Zeiger über ein Raster führen, lokale Lage aus enter/motion
    let mut seen = 0;
    let mut surface = None;
    let mut main_at = None;
    let mut pl_origin = None;
    'scan: for y in (20..720).step_by(40) {
        for x in (20..980).step_by(40) {
            fake(xproto::MOTION_NOTIFY_EVENT, 0, (x, y));
            let t = text();
            let new = &t[seen.min(t.len())..];
            seen = t.len();
            if let Some((s, (lx, ly))) = pointer_at(new, &mut surface) {
                if s == main_s && main_at.is_none() {
                    main_at = Some((x, y));
                }
                if s == pl.0 && pl_origin.is_none() {
                    pl_origin = Some((x - lx as i32, y - ly as i32));
                }
            }
            if main_at.is_some() && pl_origin.is_some() {
                break 'scan;
            }
        }
    }
    let (Some(main_at), Some(po)) = (main_at, pl_origin) else {
        panic!("Fenster nicht gefunden: Hauptfenster {main_at:?}, Playlist {pl_origin:?}");
    };
    eprintln!("test-wayland: Hauptfenster bei {main_at:?}, Playlist ab {po:?}");
    // freie Stelle der Titelleiste (JAM Dark: Leiste 28 px hoch, Titel bis x = 212)
    let grip = (po.0 + 240, po.1 + 14);
    let ctrl = x_keycode(&conn, 0xffe3);
    let moves = |t: &str| t.matches(&format!("xdg_toplevel@{}.move(", pl.1)).count();
    let drags = |t: &str| t.matches(".start_drag(").count();
    // 1. ohne Strg: Fenster verschieben wie bisher
    fake(xproto::MOTION_NOTIFY_EVENT, 0, grip);
    fake(xproto::BUTTON_PRESS_EVENT, 1, grip);
    fake(xproto::MOTION_NOTIFY_EVENT, 0, (grip.0 + 5, grip.1 + 5));
    fake(xproto::BUTTON_RELEASE_EVENT, 1, (grip.0 + 5, grip.1 + 5));
    std::thread::sleep(Duration::from_millis(500));
    let t = text();
    assert!(moves(&t) >= 1, "ohne Strg kein xdg_toplevel.move");
    assert_eq!(drags(&t), 0, "ohne Strg kein Ziehen und Ablegen");
    // Lage nach dem Verschieben neu bestimmen
    let seen = t.len();
    let probe = (grip.0 + 6, grip.1 + 5);
    fake(xproto::MOTION_NOTIFY_EVENT, 0, probe);
    std::thread::sleep(Duration::from_millis(200));
    let t = text();
    let mut surface = None;
    let grip = match pointer_at(&t[..], &mut surface).filter(|_| t.len() > seen) {
        Some((s, (lx, ly))) if s == pl.0 => (probe.0 - lx as i32 + 240, probe.1 - ly as i32 + 14),
        other => panic!("Zeiger nicht über der Playlist: {other:?}"),
    };
    // 2. Strg+Ziehen auf das Hauptfenster
    let before = text().len();
    fake(xproto::MOTION_NOTIFY_EVENT, 0, grip);
    fake(xproto::KEY_PRESS_EVENT, ctrl, grip);
    std::thread::sleep(Duration::from_millis(200));
    fake(xproto::BUTTON_PRESS_EVENT, 1, grip);
    std::thread::sleep(Duration::from_millis(200));
    let steps = 12;
    for i in 1..=steps {
        let p = (
            grip.0 + (main_at.0 - grip.0) * i / steps,
            grip.1 + (main_at.1 - grip.1) * i / steps,
        );
        fake(xproto::MOTION_NOTIFY_EVENT, 0, p);
    }
    std::thread::sleep(Duration::from_millis(300));
    fake(xproto::BUTTON_RELEASE_EVENT, 1, main_at);
    fake(xproto::KEY_RELEASE_EVENT, ctrl, main_at);
    let closed = format!("xdg_toplevel@{}.destroy()", pl.1);
    let start = Instant::now();
    while !text()[before..].contains(&closed) && start.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(100));
    }
    let t = text();
    let after = &t[before..];
    let report = || {
        let lines: Vec<&str> = after
            .lines()
            .filter(|l| l.contains("data_") || l.contains("xdg_toplevel") || l.contains("Warnung"))
            .take(80)
            .collect();
        lines.join("\n")
    };
    assert_eq!(drags(after), 1, "kein start_drag:\n{}", report());
    assert!(
        after.contains(".receive(\"text/plain"),
        "Kennmarke nicht gelesen:\n{}",
        report()
    );
    assert!(
        after.contains(&closed),
        "Playlist nicht angedockt:\n{}",
        report()
    );
    assert_eq!(
        moves(after),
        0,
        "Strg+Ziehen verschiebt nicht:\n{}",
        report()
    );
    drop(procs);
}

/// BUG-099: „Testbefehl <befehl>: Größe (w, h)“ (`JAMPLAYER_DEBUG`) → (Befehl, logische
/// Größe des Hauptfensters).
fn command_sizes(log: &str) -> Vec<(String, (u32, u32))> {
    log.lines()
        .filter_map(|l| {
            let rest = l.strip_prefix("Testbefehl ")?;
            let (cmd, rest) = rest.split_once(": Größe (")?;
            let (w, rest) = rest.split_once(", ")?;
            let (h, _) = rest.split_once(')')?;
            Some((cmd.to_owned(), (w.parse().ok()?, h.parse().ok()?)))
        })
        .collect()
}

#[test]
fn command_size_parser() {
    let log = "x\nTestbefehl pl.detach: Größe (560, 230) → Some((560, 230))\n";
    assert_eq!(command_sizes(log), [("pl.detach".to_owned(), (560, 230))]);
}

/// BUG-099 (Wayland, Ausgabe mit Faktor 2, z. B. 4K mit 130 %): JAM Dark, Playlist
/// einblenden, über das Menü abdocken – das Hauptfenster hat danach die reine Player-Größe
/// 560 × 230 (logisch). Vorher verdoppelte sich die logische Größe, sobald das Fenster die
/// Ausgabe mit Faktor 2 betrat (winit behält die Größe des Compositors; erzwungene 130 %:
/// 1120 × 900 statt 560 × 450), und nach dem Abdocken blieb das Fenster 1120 breit. Auch nach
/// einem Neustart mit abgedockter Playlist. Eigener weston (headless, `--scale`), ohne
/// weston übersprungen.
#[test]
#[ignore = "braucht weston (make test-wayland)"]
fn wayland_scale2_detach_keeps_player_size() {
    let have = Command::new("sh")
        .args(["-c", "command -v weston"])
        .output()
        .is_ok_and(|o| o.status.success());
    if !have {
        eprintln!("test-wayland: weston fehlt, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-wl-s2-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let skin = dir.join("JAMDark.jamps");
    let themes = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes/jamdark");
    jam_tools::theme::build_to(&themes, &skin).unwrap();
    let mut failures = Vec::new();
    for (out_scale, ui) in [(2, Some("130")), (2, None), (1, Some("130"))] {
        let name = format!("s{out_scale}-{}", ui.unwrap_or("auto"));
        let rt = dir.join(format!("{name}-rt"));
        std::fs::create_dir_all(&rt).unwrap();
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&rt, std::fs::Permissions::from_mode(0o700)).unwrap();
        }
        let weston = Kill(
            Command::new("weston")
                .args([
                    "--backend=headless-backend.so",
                    "--socket=jam-s2",
                    "--idle-time=0",
                    "--use-pixman",
                    "--width=1920",
                    "--height=1080",
                    &format!("--scale={out_scale}"),
                ])
                .env("XDG_RUNTIME_DIR", &rt)
                .stderr(std::fs::File::create(dir.join(format!("{name}-weston.txt"))).unwrap())
                .spawn()
                .unwrap(),
        );
        let start = Instant::now();
        while !rt.join("jam-s2").exists() {
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "weston startet nicht"
            );
            std::thread::sleep(Duration::from_millis(100));
        }
        let cfg = dir.join(format!("{name}-cfg"));
        // Programm mit Testbefehlen (je Takt einer), danach beenden wie per Signal (die
        // Sitzung wird gespeichert); Rückgabe: Befehle mit logischer Größe
        let run = |round: u32, command: &str| -> Vec<(String, (u32, u32))> {
            let log = dir.join(format!("{name}-{round}.txt"));
            let mut cmd = Command::new(env!("CARGO_BIN_EXE_jamplayer"));
            cmd.arg("--skin").arg(&skin);
            if let Some(s) = ui {
                cmd.arg("--scale").arg(s);
            }
            let mut child = Kill(
                cmd.env_remove("DISPLAY")
                    .env("XDG_RUNTIME_DIR", &rt)
                    .env("WAYLAND_DISPLAY", "jam-s2")
                    .env("XDG_CONFIG_HOME", cfg.join("config"))
                    .env("XDG_DATA_HOME", cfg.join("data"))
                    .env("XDG_CACHE_HOME", cfg.join("cache"))
                    .env("JAMPLAYER_DEBUG", "1")
                    .env("JAMPLAYER_TEST_COMMAND", command)
                    .stderr(std::fs::File::create(&log).unwrap())
                    .spawn()
                    .unwrap(),
            );
            let n = command.split(';').count();
            let start = Instant::now();
            while command_sizes(&std::fs::read_to_string(&log).unwrap_or_default()).len() < n
                && start.elapsed() < Duration::from_secs(20)
            {
                std::thread::sleep(Duration::from_millis(100));
            }
            let _ = Command::new("kill").arg(child.0.id().to_string()).status();
            let start = Instant::now();
            while start.elapsed() < Duration::from_secs(10)
                && child.0.try_wait().ok().flatten().is_none()
            {
                std::thread::sleep(Duration::from_millis(100));
            }
            drop(child);
            command_sizes(&std::fs::read_to_string(&log).unwrap_or_default())
        };
        let near = |s: Option<(u32, u32)>, w: (u32, u32)| {
            s.is_some_and(|s| s.0.abs_diff(w.0) <= 1 && s.1.abs_diff(w.1) <= 1)
        };
        let waits = "wait;wait;wait;wait;wait;wait";
        // 1. Lauf: Playlist einblenden (Knopf rechts), abdocken
        let sizes = run(1, &format!("click:530,135;{waits};pl.detach;{waits}"));
        eprintln!("test-wayland: {name}: {sizes:?}");
        let k = sizes.iter().position(|(c, _)| c == "pl.detach");
        let shown = k
            .and_then(|k| sizes.get(k.checked_sub(1)?))
            .map(|(_, s)| *s);
        let detached = k.and(sizes.last()).map(|(_, s)| *s);
        if !near(shown, (560, 450)) {
            failures.push(format!("{name}: eingeblendet {shown:?} statt 560 × 450"));
        }
        if !near(detached, (560, 230)) {
            failures.push(format!("{name}: abgedockt {detached:?} statt 560 × 230"));
        }
        // 2. Lauf: Neustart mit abgedockter Playlist
        let sizes = run(2, waits);
        eprintln!("test-wayland: {name} Neustart: {sizes:?}");
        let last = sizes.last().map(|(_, s)| *s);
        if !near(last, (560, 230)) {
            failures.push(format!("{name}: nach Neustart {last:?} statt 560 × 230"));
        }
        drop(weston);
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(failures.is_empty(), "{failures:#?}");
}

/// BUG-109: Ablauf mit Eingaben per XTEST in weston (X11-Backend in eigenem Xvfb) mit
/// Ausgabefaktor `out_scale` und Skalierung `ui`: Einstellungen öffnen, Seite „Aufnahme“,
/// Klick auf das Feld „Zielordner“ (öffnet die Ordnerauswahl; ohne Portal und zenity eine
/// Meldung, die den Fokus nimmt), danach „Schließen“ des Dialogs. Rückgabe: Protokoll des
/// Programms und die Nummern der Oberfläche des Dialogs; `None` ohne weston/Xvfb.
fn settings_folder_session(
    dir: &std::path::Path,
    out_scale: u32,
    ui: Option<&str>,
) -> Option<(String, (u32, u32), bool)> {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{self, ConnectionExt as _};
    use x11rb::protocol::xtest::ConnectionExt as _;
    let have = |b: &str| {
        Command::new("sh")
            .args(["-c", &format!("command -v {b}")])
            .output()
            .is_ok_and(|o| o.status.success())
    };
    if !have("weston") || !have("Xvfb") {
        eprintln!("test-wayland: weston oder Xvfb fehlt, übersprungen");
        return None;
    }
    std::fs::create_dir_all(dir).unwrap();
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    let mut procs = Spawned(Vec::new(), dir.to_owned());
    let n = (0..100)
        .map(|k| 600 + (k + std::process::id()) % 300)
        .find(|k| !std::path::Path::new(&format!("/tmp/.X11-unix/X{k}")).exists())
        .unwrap();
    let display = format!(":{n}");
    procs.0.push(Kill(
        Command::new("Xvfb")
            .args([
                display.as_str(),
                "-screen",
                "0",
                "2400x1600x24",
                "-nolisten",
                "tcp",
            ])
            .stderr(std::fs::File::create(dir.join("xvfb.txt")).unwrap())
            .spawn()
            .unwrap(),
    ));
    let start = Instant::now();
    let (conn, screen) = loop {
        if let Ok(c) = x11rb::rust_connection::RustConnection::connect(Some(&display)) {
            break c;
        }
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "Xvfb startet nicht"
        );
        std::thread::sleep(Duration::from_millis(100));
    };
    let root = conn.setup().roots[screen].root;
    let (ww, wh) = (1100u32, 760u32);
    procs.0.push(Kill(
        Command::new("weston")
            .args([
                "--backend=x11-backend.so",
                "--socket=jam-bug109",
                "--use-pixman",
                &format!("--width={ww}"),
                &format!("--height={wh}"),
                &format!("--scale={out_scale}"),
                "--idle-time=0",
            ])
            .env("DISPLAY", &display)
            .env("XDG_RUNTIME_DIR", dir)
            .stderr(std::fs::File::create(dir.join("weston.txt")).unwrap())
            .spawn()
            .unwrap(),
    ));
    let start = Instant::now();
    while !dir.join("jam-bug109").exists() {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "weston startet nicht"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    // Lage des weston-Fensters auf dem X-Bildschirm (Gerätepixel: Größe · Faktor)
    let start = Instant::now();
    let (wwin, (ox, oy)) = loop {
        let tree = conn.query_tree(root).unwrap().reply().unwrap();
        let found = tree.children.iter().find_map(|&w| {
            let g = conn.get_geometry(w).ok()?.reply().ok()?;
            let a = conn.get_window_attributes(w).ok()?.reply().ok()?;
            (u32::from(g.width) == ww * out_scale && a.map_state == xproto::MapState::VIEWABLE)
                .then_some((w, (i32::from(g.x), i32::from(g.y))))
        });
        if let Some(f) = found {
            break f;
        }
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "weston-Fenster fehlt"
        );
        std::thread::sleep(Duration::from_millis(100));
    };
    conn.set_input_focus(xproto::InputFocus::PARENT, wwin, x11rb::CURRENT_TIME)
        .unwrap();
    conn.flush().unwrap();
    let skin = dir.join("eigen.acs5");
    std::fs::write(&skin, testskin::acs5()).unwrap();
    let log = dir.join("player.txt");
    let cfg = dir.join("cfg");
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_jamplayer"));
    cmd.arg("--no-session").arg("--skin").arg(&skin);
    if let Some(s) = ui {
        cmd.arg("--scale").arg(s);
    }
    procs.0.push(Kill(
        cmd.env_remove("DISPLAY")
            .env_remove("DBUS_SESSION_BUS_ADDRESS")
            .env("XDG_RUNTIME_DIR", dir)
            .env("WAYLAND_DISPLAY", "jam-bug109")
            .env("XDG_CONFIG_HOME", cfg.join("config"))
            .env("XDG_DATA_HOME", cfg.join("data"))
            .env("XDG_CACHE_HOME", cfg.join("cache"))
            .env("PATH", "/nirgends")
            .env("WAYLAND_DEBUG", "1")
            .env("JAMPLAYER_TEST_COMMAND", "settings")
            .stderr(std::fs::File::create(&log).unwrap())
            .spawn()
            .unwrap(),
    ));
    let text = || std::fs::read_to_string(&log).unwrap_or_default();
    let start = Instant::now();
    while toplevels(&text()).len() < 2 && start.elapsed() < Duration::from_secs(15) {
        std::thread::sleep(Duration::from_millis(100));
    }
    std::thread::sleep(Duration::from_millis(800));
    let tops = toplevels(&text());
    assert!(tops.len() >= 2, "Einstellungen fehlen: {tops:?}");
    let set = tops[1];
    let fake = |ty: u8, detail: u8, (x, y): (i32, i32)| {
        conn.xtest_fake_input(ty, detail, 0, root, (ox + x) as i16, (oy + y) as i16, 0)
            .unwrap();
        conn.flush().unwrap();
        std::thread::sleep(Duration::from_millis(40));
    };
    // Lage des Dialogs (Compositor-Pixel) über ein Zeigerraster
    let s = out_scale as i32;
    let mut seen = 0;
    let mut surface = None;
    let mut origin = None;
    'scan: for y in (10..(wh as i32 * s - 10)).step_by(30) {
        for x in (10..(ww as i32 * s - 10)).step_by(30) {
            fake(xproto::MOTION_NOTIFY_EVENT, 0, (x, y));
            let t = text();
            let new = &t[seen.min(t.len())..];
            seen = t.len();
            if let Some((sf, (lx, ly))) = pointer_at(new, &mut surface) {
                if sf == set.0 {
                    origin = Some((
                        f64::from(x) / f64::from(s) - lx,
                        f64::from(y) / f64::from(s) - ly,
                    ));
                    break 'scan;
                }
            }
        }
    }
    let origin = origin.expect("Dialog nicht gefunden");
    // logische Pixel des Programms → Gerätepixel des X-Bildschirms
    let pct = ui.map_or(f64::from(out_scale) * 100.0, |u| u.parse().unwrap());
    let at = |(lx, ly): (i32, i32)| {
        let k = pct / 100.0 / f64::from(s);
        (
            ((origin.0 + f64::from(lx) * k) * f64::from(s)).round() as i32,
            ((origin.1 + f64::from(ly) * k) * f64::from(s)).round() as i32,
        )
    };
    let click = |p: (i32, i32)| {
        fake(xproto::MOTION_NOTIFY_EVENT, 0, at(p));
        fake(xproto::BUTTON_PRESS_EVENT, 1, at(p));
        std::thread::sleep(Duration::from_millis(80));
        fake(xproto::BUTTON_RELEASE_EVENT, 1, at(p));
        std::thread::sleep(Duration::from_millis(400));
    };
    let before = text().len();
    // Seite „Aufnahme“ (5. Seite), Feld „Zielordner“ (1. Zeile)
    click((78, 50 + 4 * 30 + 13));
    click((459, 61));
    std::thread::sleep(Duration::from_millis(800));
    // Meldung (falls offen) liegt jetzt vorn; Dialog „Schließen“
    click((520, 431));
    std::thread::sleep(Duration::from_millis(800));
    let t = text();
    let closed = t[before..].contains(&format!("xdg_toplevel@{}.destroy()", set.1));
    drop(procs);
    Some((t[before..].to_owned(), set, closed))
}

/// Gerätegrößen der Puffer, die an Oberfläche `surface` gehängt werden.
fn surface_buffers(log: &str, surface: u32) -> Vec<(i64, i64)> {
    let mut sizes = std::collections::HashMap::new();
    let mut out = Vec::new();
    for line in log.lines() {
        if line.contains(".create_buffer(") {
            if let Some((id, rest)) = line
                .split_once("new id wl_buffer@")
                .and_then(|(_, r)| r.split_once(", "))
            {
                let v: Vec<i64> = rest
                    .trim_end_matches(')')
                    .split(", ")
                    .filter_map(|x| x.trim().parse().ok())
                    .collect();
                if v.len() >= 3 {
                    sizes.insert(id.to_owned(), (v[1], v[2]));
                }
            }
        } else if line.contains(&format!("wl_surface@{surface}.attach(wl_buffer@")) {
            if let Some(id) = line
                .split_once("attach(wl_buffer@")
                .and_then(|(_, r)| r.split(',').next())
            {
                if let Some(s) = sizes.get(id) {
                    out.push(*s);
                }
            }
        }
    }
    out
}

/// BUG-109: Klick auf ein Feld, das eine Ordnerauswahl öffnet (Einstellungen › Aufnahme ›
/// Zielordner), ändert die Größe des Dialogs nicht, und sein Knopf „Schließen“ wirkt danach
/// (weston mit Faktor 2, automatisch und 130 %, sowie Faktor 1).
#[test]
#[ignore = "braucht weston und Xvfb (make test-wayland)"]
fn wayland_settings_folder_field_keeps_dialog_usable() {
    let mut failures = Vec::new();
    for (out_scale, ui) in [(2, None), (2, Some("130")), (1, Some("130"))] {
        let name = format!("s{out_scale}-{}", ui.unwrap_or("auto"));
        let dir =
            std::env::temp_dir().join(format!("jamplayer-wl-109-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let Some((log, set, closed)) = settings_folder_session(&dir, out_scale, ui) else {
            return;
        };
        let bufs = surface_buffers(&log, set.0);
        eprintln!("test-wayland: {name}: Puffer des Dialogs {bufs:?}, geschlossen {closed}");
        // Klick traf das Feld: Ordnerauswahl angestoßen (ohne Portal/zenity die Meldung)
        if !log.contains("set_title(\"Keine Dateiauswahl") {
            failures.push(format!("{name}: Ordnerauswahl nicht angestoßen"));
        }
        let mut uniq = bufs.clone();
        uniq.dedup();
        if uniq.len() > 1 {
            failures.push(format!("{name}: Größe des Dialogs ändert sich: {uniq:?}"));
        }
        if !closed {
            failures.push(format!("{name}: „Schließen“ wirkt nicht"));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Programm mit dem Skin `skin` und der Sitzung `session` unter dem laufenden Compositor
/// starten, Testbefehle `command` abarbeiten lassen (bis `done` im Protokoll steht oder 20 s
/// vergangen sind), beenden; Rückgabe: Protokoll mit `WAYLAND_DEBUG` und ob das Programm
/// vorzeitig endete.
fn run_commands_logged(
    dir: &std::path::Path,
    name: &str,
    skin: &std::path::Path,
    session: &std::path::Path,
    command: &str,
    done: &dyn Fn(&str) -> bool,
) -> (String, bool) {
    let log = dir.join(format!("{name}.txt"));
    let cfg = dir.join(format!("{name}-cfg"));
    let child = Command::new(env!("CARGO_BIN_EXE_jamplayer"))
        .arg("--new-instance")
        .arg("--session")
        .arg(session)
        .arg("--skin")
        .arg(skin)
        .env_remove("DISPLAY")
        .env("XDG_CONFIG_HOME", cfg.join("config"))
        .env("XDG_DATA_HOME", cfg.join("data"))
        .env("XDG_CACHE_HOME", cfg.join("cache"))
        .env("WAYLAND_DEBUG", "1")
        .env("JAMPLAYER_TEST_COMMAND", command)
        .stderr(std::fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    let mut child = Kill(child);
    let read = || std::fs::read_to_string(&log).unwrap_or_default();
    let start = Instant::now();
    let mut exited = false;
    while !done(&read()) && start.elapsed() < Duration::from_secs(20) {
        if child.0.try_wait().unwrap().is_some() {
            exited = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    // Zeit für die letzten Anfragen
    std::thread::sleep(Duration::from_millis(500));
    exited |= child.0.try_wait().unwrap().is_some();
    drop(child);
    (read(), exited)
}

/// Anzahl der gesendeten Anfragen mit `what` im Protokoll von `WAYLAND_DEBUG`.
fn sent(log: &str, what: &str) -> usize {
    log.lines()
        .filter(|l| l.contains("-> ") && l.contains(what))
        .count()
}

/// BUG-113 (`skin-library.md` v0.4 §3c „Darstellung“) und BUG-115 (`skin-data-providers.md`
/// „Eigene Formulare des Skins als Fenster“) unter Wayland, ohne Eingabegerät über Testbefehle:
/// Der Textfilter der Bibliothek ist ein `xdg_popup` am Bibliotheksfenster (Anker unter dem
/// Spaltenkopf), ein Klick ins Hauptfenster schließt ihn
/// (`xdg_popup.destroy`). Das eigene Fenster `opt` des Skins öffnet als weiteres
/// `xdg_toplevel`, schließt und öffnet erneut. Jeweils ohne Protokollfehler.
#[test]
#[ignore = "braucht einen Wayland-Compositor (make test-wayland startet weston)"]
fn wayland_filter_dropdown_and_skin_window() {
    if std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("test-wayland: kein WAYLAND_DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-wl-n5-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let skin = dir.join("fenster.acs5");
    std::fs::write(&skin, testskin::acs5_skin_window()).unwrap();
    let mut failed = Vec::new();
    // 1. Filter als Aufklappfeld der offenen Bibliothek
    let session = dir.join("sitzung-filter.json");
    let mut st = jam_session::state::SessionState::default();
    st.windows.library_open = true;
    // breiter als die Anfangsgröße: Spalte „Title“ (Textfilter) sichtbar
    st.windows.library = Some(jam_session::state::WindowGeom {
        x: 0,
        y: 0,
        w: 700,
        h: testskin::ML_SIZE.1,
    });
    st.save(&session).unwrap();
    let forms = dir.join("formulare.acs5");
    std::fs::write(&forms, testskin::acs5_forms()).unwrap();
    let (log, exited) = run_commands_logged(
        &dir,
        "filter",
        &forms,
        &session,
        "wait;wait;wait;wait;ml.filter:any;sleep:1500;click:5,5;sleep:1000;wait",
        &|l| {
            l.lines()
                .any(|l| l.contains("-> ") && l.contains("xdg_popup") && l.contains(".destroy("))
        },
    );
    let plain: Vec<&str> = log.lines().filter(|l| !l.contains("] ")).collect();
    let popups = sent(&log, ".get_popup(");
    let anchor: Vec<&str> = log
        .lines()
        .filter(|l| l.contains("-> ") && l.contains("xdg_positioner") && l.contains("anchor_rect"))
        .collect();
    eprintln!(
        "test-wayland: Filter: {} Fenster, {popups} Popups, {anchor:?}",
        sent(&log, ".get_toplevel(")
    );
    if exited || log.contains("Protocol error") || log.contains("panicked") {
        failed.push(format!("Filter: beendet\n{}", plain.join("\n")));
    } else {
        if !log.contains("Filter der Spalte") {
            failed.push(format!("Filter: nicht geöffnet\n{}", plain.join("\n")));
        }
        if sent(&log, ".get_toplevel(") != 2 {
            failed.push("Filter: Haupt- und Bibliotheksfenster erwartet".to_owned());
        }
        // (ohne Eingabegerät gibt es keine Seriennummer für einen Grab)
        if popups != 1 {
            failed.push(format!("Filter: {popups} Popups (erwartet 1)"));
        }
        // Anker: links am Spaltenkopf, Unterkante der Kopfzeile (innerhalb des Fensters)
        let ok = anchor.iter().any(|l| {
            l.split("anchor_rect(").nth(1).is_some_and(|r| {
                let v: Vec<i64> = r
                    .trim_end_matches(')')
                    .split(',')
                    .filter_map(|x| x.trim().parse().ok())
                    .collect();
                v.len() == 4 && v[1] > 0 && v[1] < testskin::ML_SIZE.1 as i64
            })
        });
        if !ok {
            failed.push(format!("Filter: Anker nicht unter dem Kopf: {anchor:?}"));
        }
        if !log
            .lines()
            .any(|l| l.contains("-> ") && l.contains("xdg_popup") && l.contains(".destroy("))
        {
            failed.push("Filter: Klick ins Hauptfenster schließt nicht".to_owned());
        }
    }
    // 2. eigenes Fenster `opt`: öffnen, schließen, wieder öffnen (Menübefehl)
    let session = dir.join("sitzung-opt.json");
    jam_session::state::SessionState::default()
        .save(&session)
        .unwrap();
    let (log, exited) = run_commands_logged(
        &dir,
        "opt",
        &skin,
        &session,
        // ohne `InitialVisible` beim Start offen: schließen, wieder öffnen
        "wait;wait;sleep:1000;skinwin:opt;sleep:1000;skinwin:opt;sleep:1000;wait",
        &|l| sent(l, ".get_toplevel(") >= 3,
    );
    let plain: Vec<&str> = log.lines().filter(|l| !l.contains("] ")).collect();
    let toplevels = sent(&log, ".get_toplevel(");
    let titles = sent(&log, "Skin Settings");
    eprintln!("test-wayland: opt: {toplevels} Fenster, Titel {titles}×");
    if exited || log.contains("Protocol error") || log.contains("panicked") {
        failed.push(format!("opt: beendet\n{}", plain.join("\n")));
    } else {
        if toplevels != 3 || titles < 2 {
            failed.push(format!(
                "opt: {toplevels} Fenster (erwartet Haupt + 2 × opt), Titel {titles}×\n{}",
                plain.join("\n")
            ));
        }
        if sent(&log, "xdg_toplevel") > 0 && sent(&log, ".destroy(") == 0 {
            failed.push("opt: Fenster nicht geschlossen".to_owned());
        }
        // BUG-116 (Antwort 551): Hauptfenster als Elternfenster
        if sent(&log, ".set_parent(xdg_toplevel") < 2 {
            failed.push(format!(
                "opt: set_parent fehlt ({}×)",
                sent(&log, ".set_parent(xdg_toplevel")
            ));
        }
        if log.contains("wird noch nicht unterstützt") {
            failed.push(format!(
                "opt: Hinweis „nicht unterstützt“\n{}",
                plain.join("\n")
            ));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

/// BUG-122 (`skin-data-providers.md` v0.10) unter Wayland: Mit einem Muster-Skin, der neben
/// `opt` auch `DropWheel`, ein Formular ohne `master`, `LyricsTRY` (`master="TrayControl"`),
/// `VisualizationFrame` (`InitialVisible` False) und `EQ1` hat, öffnet der Start genau zwei
/// Fenster: Hauptfenster und „Skin Settings“.
#[test]
#[ignore = "braucht einen Wayland-Compositor (make test-wayland startet weston)"]
fn wayland_start_opens_only_proper_skin_windows() {
    if std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("test-wayland: kein WAYLAND_DISPLAY, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-wl-b122-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let skin = dir.join("formulare.acs5");
    std::fs::write(&skin, testskin::acs5_skin_forms_more()).unwrap();
    let session = dir.join("sitzung.json");
    jam_session::state::SessionState::default()
        .save(&session)
        .unwrap();
    let (log, exited) = run_commands_logged(
        &dir,
        "start",
        &skin,
        &session,
        "wait;wait;wait;sleep:1500;wait",
        // „Skin Settings“ offen (alle eigenen Fenster entstehen im selben Abgleich)
        &|l| l.contains("set_title(\"Skin Settings"),
    );
    let toplevels = sent(&log, ".get_toplevel(");
    let titles: Vec<&str> = log
        .lines()
        .filter(|l| l.contains("-> ") && l.contains(".set_title("))
        .collect();
    eprintln!("test-wayland: Start: {toplevels} Fenster, Titel {titles:?}");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(!exited && !log.contains("Protocol error"), "beendet");
    assert_eq!(toplevels, 2, "Hauptfenster und Skin Settings: {titles:?}");
    assert!(titles.iter().any(|t| t.contains("Skin Settings")));
    for name in [
        "DropWheel",
        "NoMaster",
        "LyricsTRY",
        "VisualizationFrame",
        "EQ1",
    ] {
        assert!(!titles.iter().any(|t| t.contains(name)), "{name} offen");
    }
}

/// BUG-146: Unter Wayland ist das Fenster der per Skript abgedockten Bibliothek (Classic, Muster
/// aus N18/N19 mit Kopf- und Fußleiste) bedienbar: Tippen ins Suchfeld zeichnet das Fenster neu
/// (neuer Puffer an seiner Oberfläche), Schließen im Kopf schließt das Fenster
/// (`xdg_toplevel.destroy`). weston mit X11-Backend in eigenem Xvfb, Maus und Tasten per XTEST
/// (wie BUG-096). Ohne Xvfb oder weston übersprungen.
#[test]
#[ignore = "braucht weston und Xvfb (make test-wayland)"]
fn wayland_undocked_library_close_and_search() {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{self, ConnectionExt as _};
    use x11rb::protocol::xtest::ConnectionExt as _;
    let have = |b: &str| {
        Command::new("sh")
            .args(["-c", &format!("command -v {b}")])
            .output()
            .is_ok_and(|o| o.status.success())
    };
    if !have("weston") || !have("Xvfb") {
        eprintln!("test-wayland: weston oder Xvfb fehlt, übersprungen");
        return;
    }
    let dir = std::env::temp_dir().join(format!("jamplayer-wl-b146-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    let mut procs = Spawned(Vec::new(), dir.clone());
    let n = (0..100)
        .map(|k| 600 + (k + std::process::id()) % 300)
        .find(|k| !std::path::Path::new(&format!("/tmp/.X11-unix/X{k}")).exists())
        .unwrap();
    let display = format!(":{n}");
    procs.0.push(Kill(
        Command::new("Xvfb")
            .args([
                display.as_str(),
                "-screen",
                "0",
                "1024x768x24",
                "-nolisten",
                "tcp",
            ])
            .stderr(std::fs::File::create(dir.join("xvfb.txt")).unwrap())
            .spawn()
            .unwrap(),
    ));
    let start = Instant::now();
    let (conn, screen) = loop {
        if let Ok(c) = x11rb::rust_connection::RustConnection::connect(Some(&display)) {
            break c;
        }
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "Xvfb startet nicht"
        );
        std::thread::sleep(Duration::from_millis(100));
    };
    let root = conn.setup().roots[screen].root;
    procs.0.push(Kill(
        Command::new("weston")
            .args([
                "--backend=x11-backend.so",
                "--socket=jam-b146",
                "--use-pixman",
                "--width=1000",
                "--height=740",
                "--idle-time=0",
            ])
            .env("DISPLAY", &display)
            .env("XDG_RUNTIME_DIR", &dir)
            .stderr(std::fs::File::create(dir.join("weston.txt")).unwrap())
            .spawn()
            .unwrap(),
    ));
    let start = Instant::now();
    while !dir.join("jam-b146").exists() {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "weston startet nicht"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    let start = Instant::now();
    let (wwin, (ox, oy)) = loop {
        let tree = conn.query_tree(root).unwrap().reply().unwrap();
        let found = tree.children.iter().find_map(|&w| {
            let g = conn.get_geometry(w).ok()?.reply().ok()?;
            let a = conn.get_window_attributes(w).ok()?.reply().ok()?;
            (g.width == 1000 && a.map_state == xproto::MapState::VIEWABLE)
                .then_some((w, (i32::from(g.x), i32::from(g.y))))
        });
        if let Some(f) = found {
            break f;
        }
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "weston-Fenster fehlt"
        );
        std::thread::sleep(Duration::from_millis(100));
    };
    conn.set_input_focus(xproto::InputFocus::PARENT, wwin, x11rb::CURRENT_TIME)
        .unwrap();
    conn.flush().unwrap();
    let skin = dir.join("wechsel.acs5");
    std::fs::write(&skin, testskin::acs5_layout_switch_lib_controls()).unwrap();
    let log = dir.join("player.txt");
    let cfg = dir.join("cfg");
    procs.0.push(Kill(
        Command::new(env!("CARGO_BIN_EXE_jamplayer"))
            .arg("--no-session")
            .arg("--skin")
            .arg(&skin)
            .env_remove("DISPLAY")
            .env("XDG_RUNTIME_DIR", &dir)
            .env("WAYLAND_DISPLAY", "jam-b146")
            .env("XDG_CONFIG_HOME", cfg.join("config"))
            .env("XDG_DATA_HOME", cfg.join("data"))
            .env("XDG_CACHE_HOME", cfg.join("cache"))
            .env("WAYLAND_DEBUG", "1")
            .stderr(std::fs::File::create(&log).unwrap())
            .spawn()
            .unwrap(),
    ));
    let text = || std::fs::read_to_string(&log).unwrap_or_default();
    let fake = |ty: u8, detail: u8, (x, y): (i32, i32)| {
        let (x, y) = ((ox + x) as i16, (oy + y) as i16);
        conn.xtest_fake_input(ty, detail, 0, root, x, y, 0).unwrap();
        conn.flush().unwrap();
        std::thread::sleep(Duration::from_millis(40));
    };
    let click = |p: (i32, i32)| {
        fake(xproto::MOTION_NOTIFY_EVENT, 0, p);
        fake(xproto::BUTTON_PRESS_EVENT, 1, p);
        fake(xproto::BUTTON_RELEASE_EVENT, 1, p);
        std::thread::sleep(Duration::from_millis(200));
    };
    // Ursprung der Oberfläche `surface` (Zeiger über ein Raster, lokale Lage aus dem Protokoll)
    let origin_of = |surface_id: u32| -> Option<(i32, i32)> {
        let mut seen = text().len();
        let mut surface = None;
        for y in (20..720).step_by(30) {
            for x in (20..980).step_by(30) {
                fake(xproto::MOTION_NOTIFY_EVENT, 0, (x, y));
                let t = text();
                let new = &t[seen.min(t.len())..];
                seen = t.len();
                if let Some((s, (lx, ly))) = pointer_at(new, &mut surface) {
                    if s == surface_id {
                        return Some((x - lx as i32, y - ly as i32));
                    }
                }
            }
        }
        None
    };
    let wait_tops = |n: usize| {
        let start = Instant::now();
        while toplevels(&text()).len() < n && start.elapsed() < Duration::from_secs(15) {
            std::thread::sleep(Duration::from_millis(100));
        }
        std::thread::sleep(Duration::from_secs(1));
        toplevels(&text())
    };
    // Hauptfenster und „Skin Settings“ (beim ersten Start offen)
    let tops = wait_tops(2);
    assert!(tops.len() >= 2, "„Skin Settings“ fehlt: {tops:?}");
    let opt = tops[1];
    let oo = origin_of(opt.0).expect("„Skin Settings“ nicht gefunden");
    // Classic (Tag 2)
    click((oo.0 + 100, oo.1 + 20));
    let tops = wait_tops(3);
    assert!(tops.len() >= 3, "kein Bibliotheksfenster: {tops:?}");
    let lib = tops[2];
    let lo = origin_of(lib.0).expect("Bibliotheksfenster nicht gefunden");
    let (lw, lh) = surface_buffers(&text(), lib.0)
        .last()
        .copied()
        .expect("Bild der Bibliothek");
    eprintln!("test-wayland B146: Bibliothek ab {lo:?}, {lw}×{lh}");
    // Suchfeld: Klick, Tippen – neues Bild der Oberfläche
    let (sx, sw, sh) = testskin::LIBC_SEARCH;
    let sy = lh as i32 - 9 - 20 + 2;
    click((lo.0 + sx + sw / 2, lo.1 + sy + sh / 2));
    std::thread::sleep(Duration::from_millis(300));
    let attached = |t: &str| surface_buffers(t, lib.0).len();
    let before = attached(&text());
    for k in [0x62u32, 0x65, 0x6e] {
        let code = x_keycode(&conn, k);
        let p = (lo.0 + sx + sw / 2, lo.1 + sy + sh / 2);
        fake(xproto::KEY_PRESS_EVENT, code, p);
        fake(xproto::KEY_RELEASE_EVENT, code, p);
    }
    let start = Instant::now();
    while attached(&text()) <= before && start.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(
        attached(&text()) > before,
        "Tippen zeichnet das Suchfeld nicht neu"
    );
    // Schließen rechts im Kopf: Fenster zu
    let cx = lo.0 + lw as i32 - testskin::LIBC_CLOSE_RIGHT + 8;
    click((cx, lo.1 + 9 + 10));
    let closed = format!("xdg_toplevel@{}.destroy()", lib.1);
    let start = Instant::now();
    while !text().contains(&closed) && start.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(
        text().contains(&closed),
        "Schließen schließt das Fenster nicht"
    );
    drop(procs);
}
