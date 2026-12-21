//! BUG-010: Start unter Wayland (Compositor ohne Bildschirm, `make test-wayland` startet
//! `weston --backend=headless-backend.so`). Geprüft: Das Fenster öffnet ohne Protokollfehler
//! und das Programm läuft weiter – mit dem eigenen Testskin und mit einer Variante, deren
//! Höchstgröße nur die Breite begrenzt (vorher: `u32::MAX` für die Höhe → „width and height
//! must be positive or zero“), auch mit fester Breite (`AllowResizeByWidth=False`, wie der
//! gemeldete Fall). Ohne `WAYLAND_DISPLAY` überspringt sich der Test.

#[path = "../src/testskin.rs"]
mod testskin;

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
