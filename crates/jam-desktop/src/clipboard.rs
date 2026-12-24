//! Zwischenablage (V2, Rückfrage 196) über vorhandene Programme statt einer eigenen
//! Abhängigkeit: unter Wayland `wl-copy`/`wl-paste` (Paket `wl-clipboard`), unter X11 `xclip`
//! oder `xsel`. Fehlen sie, meldet [`copy`] `false` bzw. [`paste`] `None`; die Anwendung hält
//! dann eine eigene Ablage (Kopieren und Einfügen innerhalb von JamPlayer).

use std::io::Write;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Längste Wartezeit auf ein Programm.
const TIMEOUT: Duration = Duration::from_secs(2);

fn wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty())
}

fn x11() -> bool {
    std::env::var_os("DISPLAY").is_some_and(|v| !v.is_empty())
}

/// Programme zum Kopieren, in dieser Reihenfolge.
fn copy_tools() -> Vec<(&'static str, &'static [&'static str])> {
    let mut v: Vec<(&str, &[&str])> = Vec::new();
    if wayland() {
        v.push(("wl-copy", &[]));
    }
    if x11() {
        v.push(("xclip", &["-selection", "clipboard", "-in"]));
        v.push(("xsel", &["--clipboard", "--input"]));
    }
    v
}

/// Programme zum Einfügen, in dieser Reihenfolge.
fn paste_tools() -> Vec<(&'static str, &'static [&'static str])> {
    let mut v: Vec<(&str, &[&str])> = Vec::new();
    if wayland() {
        v.push(("wl-paste", &["--no-newline"]));
    }
    if x11() {
        v.push(("xclip", &["-selection", "clipboard", "-out"]));
        v.push(("xsel", &["--clipboard", "--output"]));
    }
    v
}

/// Wartet höchstens [`TIMEOUT`] auf das Ende; danach wird das Programm beendet.
fn wait(child: &mut std::process::Child) -> bool {
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(s)) => return s.success(),
            Ok(None) if start.elapsed() < TIMEOUT => std::thread::sleep(Duration::from_millis(10)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
}

/// Programme zum Kopieren mit Inhaltsart `mime` (V3): `wl-copy --type`, `xclip -t`; `xsel`
/// kennt keine Inhaltsart.
fn typed_copy_tools(mime: &str) -> Vec<(&'static str, Vec<String>)> {
    let mut v = Vec::new();
    if wayland() {
        v.push(("wl-copy", vec!["--type".to_owned(), mime.to_owned()]));
    }
    if x11() {
        v.push((
            "xclip",
            ["-selection", "clipboard", "-t", mime, "-in"]
                .map(str::to_owned)
                .to_vec(),
        ));
    }
    v
}

/// Inhalt einer `text/uri-list` mit einer Datei (RFC 2483: Zeile mit CRLF).
pub fn uri_list(path: &std::path::Path) -> String {
    format!("{}\r\n", crate::file_url(path))
}

/// Dateien als `text/uri-list` in die Zwischenablage (V3, „Datei kopieren“); ohne Programm
/// mit Inhaltsart (nur `xsel`) als Text. `false`, wenn gar nichts kopiert wurde.
pub fn copy_file(path: &std::path::Path) -> bool {
    let list = uri_list(path);
    for (tool, args) in typed_copy_tools("text/uri-list") {
        if run_copy(tool, &args, &list) {
            return true;
        }
    }
    copy(&list)
}

/// Text mit Inhaltsart `mime` in die Zwischenablage (F6a: Dateiliste der Playlist als
/// `text/uri-list`); ohne Programm mit Inhaltsart als Text. `false`, wenn nichts kopiert wurde.
pub fn copy_typed(text: &str, mime: &str) -> bool {
    for (tool, args) in typed_copy_tools(mime) {
        if run_copy(tool, &args, text) {
            return true;
        }
    }
    copy(text)
}

/// Startet `tool` mit `args` und schreibt `text` in seine Eingabe.
fn run_copy<S: AsRef<std::ffi::OsStr>>(tool: &str, args: &[S], text: &str) -> bool {
    let Ok(mut child) = Command::new(tool)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    if let Some(mut input) = child.stdin.take() {
        let _ = input.write_all(text.as_bytes());
    }
    wait(&mut child)
}

/// Text in die Zwischenablage des Desktops; `false`, wenn kein Programm dafür da ist.
pub fn copy(text: &str) -> bool {
    for (tool, args) in copy_tools() {
        if run_copy(tool, args, text) {
            return true;
        }
    }
    false
}

/// Text aus der Zwischenablage des Desktops; `None` ohne Programm oder ohne Text.
pub fn paste() -> Option<String> {
    for (tool, args) in paste_tools() {
        let Ok(mut child) = Command::new(tool)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        else {
            continue;
        };
        let out = child.stdout.take();
        let reader = std::thread::spawn(move || {
            let mut s = Vec::new();
            if let Some(mut o) = out {
                let _ = std::io::Read::read_to_end(&mut o, &mut s);
            }
            s
        });
        let ok = wait(&mut child);
        let bytes = reader.join().unwrap_or_default();
        if ok {
            return Some(String::from_utf8_lossy(&bytes).into_owned());
        }
    }
    None
}

/// Ablage mit Rückfall: kopiert immer auch in eine eigene Ablage, die beim Einfügen gilt,
/// wenn der Desktop keine liefert.
#[derive(Debug, Default)]
pub struct Clipboard {
    own: String,
    /// Desktop-Ablage nicht benutzen (Tests).
    pub local_only: bool,
}

impl Clipboard {
    /// Text kopieren.
    pub fn set(&mut self, text: &str) {
        self.own = text.to_owned();
        if !self.local_only {
            copy(text);
        }
    }

    /// Text holen: Desktop-Ablage, sonst die eigene.
    pub fn get(&self) -> String {
        if !self.local_only {
            if let Some(s) = paste() {
                return s;
            }
        }
        self.own.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_clipboard() {
        let mut c = Clipboard {
            local_only: true,
            ..Clipboard::default()
        };
        assert_eq!(c.get(), "");
        c.set("Hallo");
        assert_eq!(c.get(), "Hallo");
    }
}
