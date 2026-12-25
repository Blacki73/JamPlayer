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
