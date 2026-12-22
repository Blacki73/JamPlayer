//! Dateiauswahl (U3, Rückfrage 166): XDG Desktop Portal `org.freedesktop.portal.FileChooser`
//! über den Session-Bus; ohne Portal `zenity`, sonst `kdialog`; ohne beides eine Meldung.
//!
//! Die Aufrufe blockieren, bis der Benutzer gewählt hat; die Anwendung ruft sie in einem
//! eigenen Thread auf.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

use zbus::blocking::Connection;
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

use crate::path_of_uri;

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
const FILE_CHOOSER: &str = "org.freedesktop.portal.FileChooser";
const REQUEST: &str = "org.freedesktop.portal.Request";

/// Was gewählt werden soll.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChooseKind {
    /// eine oder mehrere Dateien
    Files,
    /// ein Ordner
    Folder,
}

/// Ergebnis einer Auswahl.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    /// gewählte Pfade
    Chosen(Vec<PathBuf>),
    /// abgebrochen
    Cancelled,
    /// kein Auswahldialog verfügbar (Meldung)
    Unavailable(String),
}

/// Meldung ohne Portal, `zenity` und `kdialog`.
pub const NO_CHOOSER: &str = "Keine Dateiauswahl verfügbar: weder das XDG Desktop Portal \
(org.freedesktop.portal.FileChooser) noch zenity oder kdialog gefunden. Dateien lassen sich \
per Drag & Drop oder als Argument hinzufügen.";

/// Auswahl mit dem ersten verfügbaren Weg: Portal, `zenity`, `kdialog`.
pub fn choose(kind: ChooseKind, title: &str) -> Choice {
    if let Some(c) = test_choice() {
        return c;
    }
    match portal(kind, title) {
        Ok(c) => return c,
        Err(e) => {
            if std::env::var_os("JAMPLAYER_DEBUG").is_some() {
                eprintln!("Hinweis: Portal-Dateiauswahl nicht verfügbar ({e})");
            }
        }
    }
    for tool in ["zenity", "kdialog"] {
        if let Some(c) = external(tool, kind, title, home().as_deref()) {
            return c;
        }
    }
    Choice::Unavailable(NO_CHOOSER.into())
}

/// Testzugang (X2): Ist `JAMPLAYER_TEST_CHOOSE` gesetzt, liefert jede Auswahl (Öffnen wie
/// Speichern) sofort diesen Pfad, ohne Dialog.
pub fn test_choice() -> Option<Choice> {
    std::env::var_os("JAMPLAYER_TEST_CHOOSE")
        .filter(|v| !v.is_empty())
        .map(|v| Choice::Chosen(vec![PathBuf::from(v)]))
}

/// Ziel zum Speichern wählen (X2: Playlist exportieren), Vorschlag `suggested` (Ordner und
/// Name): Portal (`SaveFile`), sonst `zenity`, sonst `kdialog`. Liefert höchstens einen Pfad.
pub fn choose_save(title: &str, suggested: &Path) -> Choice {
    if let Some(c) = test_choice() {
        return c;
    }
    match portal_save(title, suggested) {
        Ok(c) => return c,
        Err(e) => {
            if std::env::var_os("JAMPLAYER_DEBUG").is_some() {
                eprintln!("Hinweis: Portal-Dateiauswahl nicht verfügbar ({e})");
            }
        }
    }
    for tool in ["zenity", "kdialog"] {
        if let Some(c) = external_save(tool, title, suggested) {
            return c;
        }
    }
    Choice::Unavailable(NO_CHOOSER.into())
}

/// Speichern über ein Programm (`zenity` oder `kdialog`); `None`, wenn es fehlt.
fn external_save(tool: &str, title: &str, suggested: &Path) -> Option<Choice> {
    let mut cmd = Command::new(tool);
    if tool == "kdialog" {
        cmd.args(["--title", title, "--getsavefilename"])
            .arg(suggested);
    } else {
        cmd.args(["--file-selection", "--save", "--confirm-overwrite"])
            .arg(format!("--title={title}"))
            .arg(format!("--filename={}", suggested.display()));
    }
    let out = match cmd.output() {
        Ok(o) => o,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Err(e) => return Some(Choice::Unavailable(format!("{tool}: {e}"))),
    };
    if !out.status.success() {
        return Some(Choice::Cancelled);
    }
    let mut v = parse_lines(&out.stdout);
    v.truncate(1);
    Some(if v.is_empty() {
        Choice::Cancelled
    } else {
        Choice::Chosen(v)
    })
}

fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

/// Auswahl über das Portal; `Err`, wenn es nicht erreichbar ist (dann gilt der nächste Weg).
pub fn portal(kind: ChooseKind, title: &str) -> Result<Choice, String> {
    let mut options: HashMap<&'static str, Value<'static>> = HashMap::new();
    match kind {
        ChooseKind::Files => {
            options.insert("multiple", Value::from(true));
        }
        ChooseKind::Folder => {
            options.insert("directory", Value::from(true));
        }
    }
    portal_request("OpenFile", title, options)
}

/// Speichern über das Portal (`SaveFile`); `Err`, wenn es nicht erreichbar ist.
fn portal_save(title: &str, suggested: &Path) -> Result<Choice, String> {
    let mut options: HashMap<&'static str, Value<'static>> = HashMap::new();
    if let Some(name) = suggested.file_name() {
        options.insert(
            "current_name",
            Value::from(name.to_string_lossy().into_owned()),
        );
    }
    if let Some(dir) = suggested.parent().filter(|d| !d.as_os_str().is_empty()) {
        // Pfad als Bytefolge mit abschließender Null (Portal-Schnittstelle)
        let mut bytes = dir.as_os_str().as_encoded_bytes().to_vec();
        bytes.push(0);
        options.insert("current_folder", Value::from(bytes));
    }
    let c = portal_request("SaveFile", title, options)?;
    Ok(match c {
        Choice::Chosen(mut v) => {
            v.truncate(1);
            Choice::Chosen(v)
        }
        other => other,
    })
}

/// Anfrage an `org.freedesktop.portal.FileChooser` (`OpenFile`/`SaveFile`) mit Zusatzoptionen.
fn portal_request(
    method: &str,
    title: &str,
    mut options: HashMap<&'static str, Value<'static>>,
) -> Result<Choice, String> {
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    let conn = Connection::session().map_err(|e| e.to_string())?;
    let sender = conn
        .unique_name()
        .ok_or("kein eindeutiger Busname")?
        .as_str()
        .trim_start_matches(':')
        .replace('.', "_");
    let token = format!(
        "jamplayer{}_{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    );
    let expected = format!("{PORTAL_PATH}/request/{sender}/{token}");
    // Antwort abonnieren, bevor der Aufruf läuft (sonst kann sie verloren gehen)
    let request = |path: &str| {
        zbus::blocking::proxy::Builder::<zbus::blocking::Proxy>::new(&conn)
            .destination(PORTAL)?
            .path(path.to_owned())?
            .interface(REQUEST)?
            .cache_properties(zbus::proxy::CacheProperties::No)
            .build()
    };
    let proxy = request(&expected).map_err(|e| e.to_string())?;
    let mut responses = proxy
        .receive_signal("Response")
        .map_err(|e| e.to_string())?;
    options.insert("handle_token", Value::from(token.clone()));
    options.insert("modal", Value::from(true));
    let reply = conn
        .call_method(
            Some(PORTAL),
            PORTAL_PATH,
            Some(FILE_CHOOSER),
            method,
            &("", title, options),
        )
        .map_err(|e| e.to_string())?;
    let handle: OwnedObjectPath = reply.body().deserialize().map_err(|e| e.to_string())?;
    // ältere Portale vergeben den Pfad selbst
    let other;
    let msg = if handle.as_str() == expected {
        responses.next()
    } else {
        other = request(handle.as_str()).map_err(|e| e.to_string())?;
        other
            .receive_signal("Response")
            .map_err(|e| e.to_string())?
            .next()
    }
    .ok_or("keine Antwort des Portals")?;
    let (code, results): (u32, HashMap<String, OwnedValue>) =
        msg.body().deserialize().map_err(|e| e.to_string())?;
    Ok(match code {
        0 => {
            let uris = results
                .get("uris")
                .and_then(|v| Vec::<String>::try_from(v.try_clone().ok()?).ok())
                .unwrap_or_default();
            Choice::Chosen(uris.iter().filter_map(|u| path_of_uri(u)).collect())
        }
        _ => Choice::Cancelled,
    })
}

/// Auswahl über ein Programm (`zenity` oder `kdialog`); `None`, wenn es fehlt.
pub fn external(tool: &str, kind: ChooseKind, title: &str, start: Option<&Path>) -> Option<Choice> {
    let mut cmd = Command::new(tool);
    match (tool, kind) {
        ("kdialog", ChooseKind::Files) => {
            cmd.args(["--title", title, "--getopenfilename"])
                .arg(start.unwrap_or(Path::new(".")))
                .args(["--multiple", "--separate-output"]);
        }
        ("kdialog", ChooseKind::Folder) => {
            cmd.args(["--title", title, "--getexistingdirectory"])
                .arg(start.unwrap_or(Path::new(".")));
        }
        (_, ChooseKind::Files) => {
            cmd.args(["--file-selection", "--multiple", "--separator=\n"])
                .arg(format!("--title={title}"));
        }
        (_, ChooseKind::Folder) => {
            cmd.args(["--file-selection", "--directory"])
                .arg(format!("--title={title}"));
        }
    }
    let out = match cmd.output() {
        Ok(o) => o,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Err(e) => return Some(Choice::Unavailable(format!("{tool}: {e}"))),
    };
    if !out.status.success() {
        // zenity/kdialog: 1 = abgebrochen
        return Some(Choice::Cancelled);
    }
    Some(Choice::Chosen(parse_lines(&out.stdout)))
}

/// Eine Pfadangabe je Zeile (leere Zeilen übergangen).
pub fn parse_lines(out: &[u8]) -> Vec<PathBuf> {
    String::from_utf8_lossy(out)
        .lines()
        .map(str::trim_end)
        .filter(|l| !l.is_empty())
        .map(PathBuf::from)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines() {
        assert_eq!(
            parse_lines(b"/a/b c.mp3\n\n/d/e.flac\n"),
            vec![PathBuf::from("/a/b c.mp3"), PathBuf::from("/d/e.flac")]
        );
    }

    #[test]
    fn missing_tool() {
        assert_eq!(
            external("jamplayer-gibt-es-nicht", ChooseKind::Files, "x", None),
            None
        );
        assert_eq!(
            external_save("jamplayer-gibt-es-nicht", "x", Path::new("/tmp/a.m3u8")),
            None
        );
    }
}
