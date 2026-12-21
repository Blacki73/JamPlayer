//! Desktop-Einbindung (U1) mit privatem Session-Bus und Xvfb: `make test-desktop`
//! (`xvfb-run … dbus-run-session -- cargo test … --test desktop`).
//!
//! - MPRIS: `playerctl` steuert die Skin-Oberfläche (Wiedergabe/Pause, Position, Lautstärke,
//!   Weiter, Stopp), `Metadata` enthält den Titel der erzeugten WAV-Datei, `Seeked` und
//!   `PropertiesChanged` kommen an (dbus-monitor), `Quit` beendet.
//! - Eine Instanz: ein zweiter Aufruf mit Datei übergibt sie (angehängt, spielt) und endet;
//!   ohne Datei holt er das Fenster nach vorn; `--new-instance` startet eine weitere Instanz.
//! - Fensterbild: `_NET_WM_ICON` (32/64/128 px) und WM_CLASS am X11-Fenster.
//! - Terminal-Oberfläche (`--tui` in einem Pseudoterminal über `script`) ist ebenso steuerbar.
//!
//! Wiedergabe über den stummen Ausgabeweg (kein Audiogerät im Container). Ohne Session-Bus,
//! `DISPLAY` oder `playerctl` überspringen sich die Tests mit Hinweis.

#[path = "../src/testskin.rs"]
mod testskin;

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt, MapState, Window};
use x11rb::rust_connection::RustConnection;

const TIMEOUT: Duration = Duration::from_secs(20);
const BUS: &str = "org.mpris.MediaPlayer2.jamplayer";

struct Kill(Child);

impl Drop for Kill {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Voraussetzungen; `false` = Test überspringen.
fn ready(name: &str, need_display: bool) -> bool {
    let tool = |t: &str| {
        Command::new(t)
            .arg("--version")
            .output()
            .is_ok_and(|o| o.status.success())
    };
    let missing = if std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_none() {
        "Session-Bus (dbus-run-session)"
    } else if need_display && std::env::var_os("DISPLAY").is_none() {
        "DISPLAY"
    } else if !tool("playerctl") {
        "playerctl"
    } else {
        ""
    };
    if missing.is_empty() {
        return true;
    }
    eprintln!("{name}: {missing} fehlt, übersprungen (make test-desktop)");
    false
}

fn tmpdir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("jamplayer-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Stille WAV-Datei (PCM 16 bit, Stereo) mit Titel und Interpret im LIST/INFO-Block.
fn wav(path: &Path, secs: u32, title: &str, artist: &str) {
    let rate = 44_100u32;
    let data_len = rate * 4 * secs;
    let mut info = b"INFO".to_vec();
    for (id, text) in [(b"INAM", title), (b"IART", artist)] {
        let mut t = text.as_bytes().to_vec();
        t.push(0);
        info.extend_from_slice(id);
        info.extend_from_slice(&(t.len() as u32).to_le_bytes());
        if t.len() % 2 == 1 {
            t.push(0);
        }
        info.extend_from_slice(&t);
    }
    let mut v = Vec::new();
    v.extend_from_slice(b"RIFF");
    v.extend_from_slice(&(4 + 24 + 8 + data_len + 8 + info.len() as u32).to_le_bytes());
    v.extend_from_slice(b"WAVEfmt ");
    v.extend_from_slice(&16u32.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&2u16.to_le_bytes());
    v.extend_from_slice(&rate.to_le_bytes());
    v.extend_from_slice(&(rate * 4).to_le_bytes());
    v.extend_from_slice(&4u16.to_le_bytes());
    v.extend_from_slice(&16u16.to_le_bytes());
    v.extend_from_slice(b"LIST");
    v.extend_from_slice(&(info.len() as u32).to_le_bytes());
    v.extend_from_slice(&info);
    v.extend_from_slice(b"data");
    v.extend_from_slice(&data_len.to_le_bytes());
    v.resize(v.len() + data_len as usize, 0);
    std::fs::write(path, v).unwrap();
}

/// `playerctl -p PLAYER ARGS…`; stdout ohne Zeilenende.
fn pc_on(player: &str, args: &[&str]) -> String {
    let o = Command::new("playerctl")
        .arg("-p")
        .arg(player)
        .args(args)
        .output()
        .unwrap();
    String::from_utf8_lossy(&o.stdout).trim().to_owned()
}

fn pc(args: &[&str]) -> String {
    pc_on("jamplayer", args)
}

/// Wartet, bis `f` wahr ist; sonst Fehler mit `what` und stderr des Programms.
fn wait(what: &str, log: &Path, mut f: impl FnMut() -> bool) {
    let start = Instant::now();
    while !f() {
        assert!(
            start.elapsed() < TIMEOUT,
            "{what}: Zeitüberschreitung\nstderr:\n{}",
            std::fs::read_to_string(log).unwrap_or_default()
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn jamplayer(args: &[&OsArg]) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_jamplayer"));
    c.arg("--no-session").env("JAMPLAYER_DEBUG", "1");
    for a in args {
        c.arg(a.as_ref());
    }
    c
}

type OsArg = dyn AsRef<std::ffi::OsStr>;

/// Läuft ein zweiter Aufruf durch (Übergabe) und endet erfolgreich?
fn second_call(args: &[&OsArg]) -> Output {
    let mut c = jamplayer(args);
    let start = Instant::now();
    let mut child = c
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    while child.try_wait().unwrap().is_none() {
        if start.elapsed() > TIMEOUT {
            let _ = child.kill();
            panic!("zweiter Aufruf endet nicht");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    child.wait_with_output().unwrap()
}

fn dbus_send(member: &str) {
    let ok = Command::new("dbus-send")
        .args(["--session", "--type=method_call", "--print-reply"])
        .arg(format!("--dest={BUS}"))
        .arg("/org/mpris/MediaPlayer2")
        .arg(member)
        .status()
        .unwrap()
        .success();
    assert!(ok, "dbus-send {member}");
}

fn wait_exit(child: &mut Kill, log: &Path) -> std::process::ExitStatus {
    let start = Instant::now();
    loop {
        if let Some(s) = child.0.try_wait().unwrap() {
            return s;
        }
        assert!(
            start.elapsed() < TIMEOUT,
            "jamplayer nicht beendet:\n{}",
            std::fs::read_to_string(log).unwrap_or_default()
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn property(conn: &RustConnection, w: Window, name: &[u8], ty: AtomEnum) -> Option<Vec<u8>> {
    let atom = conn.intern_atom(false, name).ok()?.reply().ok()?.atom;
    let r = conn
        .get_property(false, w, atom, ty, 0, u32::MAX / 4)
        .ok()?
        .reply()
        .ok()?;
    (r.format != 0).then_some(r.value)
}

/// Sichtbares Fenster mit der WM_CLASS von JamPlayer (rekursiv).
fn find_window(conn: &RustConnection, w: Window) -> Option<Window> {
    let tree = conn.query_tree(w).ok()?.reply().ok()?;
    for &c in &tree.children {
        let viewable = conn
            .get_window_attributes(c)
            .ok()
            .and_then(|x| x.reply().ok())
            .is_some_and(|a| a.map_state == MapState::VIEWABLE);
        let class = property(conn, c, b"WM_CLASS", AtomEnum::STRING).unwrap_or_default();
        if viewable && String::from_utf8_lossy(&class).contains("JamPlayer") {
            return Some(c);
        }
        if let Some(f) = find_window(conn, c) {
            return Some(f);
        }
    }
    None
}

#[test]
#[ignore = "braucht Session-Bus, X-Server und playerctl (make test-desktop)"]
fn mpris_single_instance_and_icon() {
    if !ready("mpris", true) {
        return;
    }
    let dir = tmpdir("mpris");
    let skin = dir.join("eigen.acs5");
    std::fs::write(&skin, testskin::acs5()).unwrap();
    let a = dir.join("a.wav");
    let b = dir.join("b.wav");
    let c = dir.join("c.wav");
    wav(&a, 30, "MPRIS-Testtitel", "U1-Band");
    wav(&b, 30, "Zweiter Titel", "U1-Band");
    wav(&c, 30, "Dritter Titel", "Übergabe");
    let log = dir.join("stderr.txt");
    let mon_log = dir.join("monitor.txt");
    let monitor = Command::new("dbus-monitor")
        .arg("--session")
        .arg("type='signal',interface='org.mpris.MediaPlayer2.Player',member='Seeked'")
        .arg("type='signal',member='PropertiesChanged',path='/org/mpris/MediaPlayer2'")
        .stdout(std::fs::File::create(&mon_log).unwrap())
        .spawn()
        .unwrap();
    let _monitor = Kill(monitor);
    let child = jamplayer(&[&"--skin", &skin, &a, &b])
        .stderr(std::fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    let mut child = Kill(child);
    wait("MPRIS angemeldet", &log, || !pc(&["status"]).is_empty());

    // Fensterbild und Anwendungskennung
    let (conn, screen) = RustConnection::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let mut win = None;
    wait("Fenster", &log, || {
        win = find_window(&conn, root);
        win.is_some()
    });
    let win = win.unwrap();
    let class = property(&conn, win, b"WM_CLASS", AtomEnum::STRING).unwrap();
    assert_eq!(class, b"jamplayer\0io.github.blacki73.JamPlayer\0");
    let icon = property(&conn, win, b"_NET_WM_ICON", AtomEnum::CARDINAL).expect("_NET_WM_ICON");
    let words: Vec<u32> = icon
        .chunks_exact(4)
        .map(|c| u32::from_ne_bytes([c[0], c[1], c[2], c[3]]))
        .collect();
    assert_eq!(words.len(), 6 + 32 * 32 + 64 * 64 + 128 * 128);
    assert_eq!(&words[..2], &[32, 32]);
    assert_eq!(&words[2 + 32 * 32..][..2], &[64, 64]);
    assert!(words.iter().any(|p| p >> 24 == 0xff), "deckende Pixel");

    // Identität
    assert_eq!(pc(&["metadata", "--format", "{{playerName}}"]), "jamplayer");

    // Wiedergabe/Pause
    pc(&["play"]);
    wait("Playing", &log, || pc(&["status"]) == "Playing");
    assert_eq!(pc(&["metadata", "xesam:title"]), "MPRIS-Testtitel");
    assert_eq!(pc(&["metadata", "xesam:artist"]), "U1-Band");
    assert!(pc(&["metadata", "xesam:url"]).ends_with("/a.wav"));
    assert_eq!(pc(&["metadata", "mpris:length"]), "30000000");
    pc(&["pause"]);
    wait("Paused", &log, || pc(&["status"]) == "Paused");
    pc(&["play-pause"]);
    wait("Playing nach PlayPause", &log, || {
        pc(&["status"]) == "Playing"
    });

    // Position (SetPosition) und Seeked
    pc(&["position", "12"]);
    wait("Position 12 s", &log, || {
        pc(&["position"])
            .parse::<f64>()
            .is_ok_and(|p| (12.0..16.0).contains(&p))
    });
    // relativ (Seek)
    pc(&["position", "5-"]);
    wait("Position −5 s", &log, || {
        pc(&["position"])
            .parse::<f64>()
            .is_ok_and(|p| (7.0..11.0).contains(&p))
    });
    wait("Seeked-Signal", &log, || {
        std::fs::read_to_string(&mon_log).is_ok_and(|s| s.contains("member=Seeked"))
    });

    // Lautstärke
    pc(&["volume", "0.4"]);
    wait("Lautstärke 0.4", &log, || {
        pc(&["volume"])
            .parse::<f64>()
            .is_ok_and(|v| (v - 0.4).abs() < 0.01)
    });

    // Weiter, Stopp
    pc(&["next"]);
    wait("nächster Titel", &log, || {
        pc(&["metadata", "xesam:title"]) == "Zweiter Titel"
    });
    pc(&["previous"]);
    wait("voriger Titel", &log, || {
        pc(&["metadata", "xesam:title"]) == "MPRIS-Testtitel"
    });
    pc(&["stop"]);
    wait("Stopped", &log, || pc(&["status"]) == "Stopped");
    let mon = std::fs::read_to_string(&mon_log).unwrap();
    assert!(mon.contains("member=PropertiesChanged"), "{mon}");
    assert!(mon.contains("PlaybackStatus"), "{mon}");
    assert!(mon.contains("Metadata"), "{mon}");

    // Zweiter Aufruf mit Datei: übergeben, angehängt, spielt; Aufruf endet erfolgreich
    let out = second_call(&[&"--skin", &skin, &c]);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{out:?}");
    assert!(stdout.contains("übergeben"), "{stdout}");
    wait("übergebener Titel spielt", &log, || {
        pc(&["metadata", "xesam:title"]) == "Dritter Titel" && pc(&["status"]) == "Playing"
    });
    // angehängt: „zurück“ führt zum vorigen Titel der Playlist (b)
    pc(&["previous"]);
    wait("übergebener Titel angehängt", &log, || {
        pc(&["metadata", "xesam:title"]) == "Zweiter Titel"
    });
    // ohne Datei: nur nach vorn holen
    let out = second_call(&[]);
    assert!(out.status.success(), "{out:?}");
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("nach vorn"),
        "{out:?}"
    );
    assert!(child.0.try_wait().unwrap().is_none(), "erste Instanz lebt");

    // --new-instance: weitere Instanz unter eigenem Namen
    let log2 = dir.join("stderr2.txt");
    let other = jamplayer(&[&"--new-instance", &"--skin", &skin])
        .stderr(std::fs::File::create(&log2).unwrap())
        .spawn()
        .unwrap();
    let other = Kill(other);
    let name = format!("jamplayer.instance{}", other.0.id());
    wait("zweite Instanz angemeldet", &log2, || {
        let o = Command::new("playerctl").arg("-l").output().unwrap();
        String::from_utf8_lossy(&o.stdout)
            .lines()
            .any(|l| l == name)
    });
    assert_eq!(pc_on(&name, &["status"]), "Stopped");
    drop(other);

    // Quit über MPRIS
    dbus_send("org.mpris.MediaPlayer2.Quit");
    let status = wait_exit(&mut child, &log);
    let err = std::fs::read_to_string(&log).unwrap_or_default();
    assert!(status.success(), "{status:?}\n{err}");
    assert!(
        err.contains("MPRIS: angemeldet als org.mpris.MediaPlayer2.jamplayer"),
        "{err}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Terminal-Oberfläche im Pseudoterminal (`script`): per MPRIS steuerbar, `Quit` beendet.
#[test]
#[ignore = "braucht Session-Bus, playerctl und script (make test-desktop)"]
fn mpris_controls_tui() {
    if !ready("mpris-tui", false) {
        return;
    }
    let dir = tmpdir("mpris-tui");
    let a = dir.join("a.wav");
    let b = dir.join("b.wav");
    wav(&a, 30, "TUI-Titel", "U1-Band");
    wav(&b, 30, "TUI-Zwei", "U1-Band");
    let log = dir.join("script.txt");
    let cmd = format!(
        "{} --no-session --tui {} {}",
        env!("CARGO_BIN_EXE_jamplayer"),
        a.display(),
        b.display()
    );
    let child = Command::new("script")
        .args(["-q", "-e", "-c", &cmd])
        .arg(&log)
        .env("TERM", "xterm")
        .env("COLUMNS", "100")
        .env("LINES", "30")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut child = Kill(child);
    wait("MPRIS (TUI) angemeldet", &log, || {
        !pc(&["status"]).is_empty()
    });
    wait("TUI spielt", &log, || pc(&["status"]) == "Playing");
    assert_eq!(pc(&["metadata", "xesam:title"]), "TUI-Titel");
    pc(&["pause"]);
    wait("TUI Paused", &log, || pc(&["status"]) == "Paused");
    pc(&["next"]);
    wait("TUI nächster Titel", &log, || {
        pc(&["metadata", "xesam:title"]) == "TUI-Zwei"
    });
    pc(&["volume", "0.5"]);
    wait("TUI Lautstärke", &log, || {
        pc(&["volume"])
            .parse::<f64>()
            .is_ok_and(|v| (v - 0.5).abs() < 0.01)
    });
    dbus_send("org.mpris.MediaPlayer2.Quit");
    let status = wait_exit(&mut child, &log);
    assert!(status.success(), "{status:?}");
    let _ = std::fs::remove_dir_all(&dir);
}
