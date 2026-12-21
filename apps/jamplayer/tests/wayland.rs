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
