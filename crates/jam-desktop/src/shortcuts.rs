//! Globale Tastenkürzel (V1, eigene Festlegung, Rückfragen 190 ff.) über das XDG Desktop
//! Portal `org.freedesktop.portal.GlobalShortcuts`: `CreateSession`, dann `BindShortcuts` mit
//! den Aktionen aus [`SHORTCUTS`] und ihren Vorschlägen (die Tasten legt der Desktop fest);
//! danach meldet das Signal `Activated` die ausgelösten Kürzel.
//!
//! Kein Zugriff auf die Tastatur am Desktop vorbei (kein X11-Grab): Der Desktop bestimmt,
//! welche Kürzel frei sind, und der Benutzer kann sie dort ändern.
//!
//! Die Anmeldung kann auf eine Bestätigung des Benutzers warten; sie läuft daher in einem
//! eigenen Thread, die Oberfläche holt die Ereignisse mit [`GlobalShortcuts::take_events`].

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};

use zbus::blocking::Connection;
use zvariant::{OwnedObjectPath, OwnedValue, Value};

/// Busname des Portals.
pub const PORTAL: &str = "org.freedesktop.portal.Desktop";
/// Objektpfad des Portals.
pub const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
/// Schnittstelle der globalen Kürzel.
pub const GLOBAL_SHORTCUTS: &str = "org.freedesktop.portal.GlobalShortcuts";
const REQUEST: &str = "org.freedesktop.portal.Request";

/// Ein globales Kürzel: Kennung, Beschreibung (für den Dialog des Desktops), Vorschlag im
/// Format der XDG-Spezifikation „shortcuts“.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shortcut {
    pub id: &'static str,
    pub description: &'static str,
    pub trigger: &'static str,
}

/// Kennung: Abspielen/Pause.
pub const PLAY_PAUSE: &str = "play-pause";
/// Kennung: Stopp.
pub const STOP: &str = "stop";
/// Kennung: nächster Titel.
pub const NEXT: &str = "next";
/// Kennung: vorheriger Titel.
pub const PREVIOUS: &str = "previous";
/// Kennung: lauter.
pub const VOLUME_UP: &str = "volume-up";
/// Kennung: leiser.
pub const VOLUME_DOWN: &str = "volume-down";
/// Kennung: Fenster zeigen.
pub const SHOW_WINDOW: &str = "show-window";

/// Aktionen und Vorschläge (Rückfrage 192).
pub const SHORTCUTS: [Shortcut; 7] = [
    Shortcut {
        id: PLAY_PAUSE,
        description: "Abspielen/Pause",
        trigger: "CTRL+ALT+Home",
    },
    Shortcut {
        id: STOP,
        description: "Stopp",
        trigger: "CTRL+ALT+End",
    },
    Shortcut {
        id: NEXT,
        description: "Nächster Titel",
        trigger: "CTRL+ALT+Page_Down",
    },
    Shortcut {
        id: PREVIOUS,
        description: "Vorheriger Titel",
        trigger: "CTRL+ALT+Page_Up",
    },
    Shortcut {
        id: VOLUME_UP,
        description: "Lauter",
        trigger: "CTRL+ALT+plus",
    },
    Shortcut {
        id: VOLUME_DOWN,
        description: "Leiser",
        trigger: "CTRL+ALT+minus",
    },
    Shortcut {
        id: SHOW_WINDOW,
        description: "JamPlayer-Fenster zeigen",
        trigger: "CTRL+ALT+J",
    },
];

/// Ereignis der globalen Kürzel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShortcutEvent {
    /// Angemeldet; Kennungen der vom Desktop übernommenen Kürzel.
    Ready(Vec<String>),
    /// Kein Portal oder Anmeldung abgelehnt (Grund).
    Unavailable(String),
    /// Kürzel ausgelöst (Kennung).
    Activated(String),
}

/// Laufende Anmeldung bzw. Verbindung zum Portal.
pub struct GlobalShortcuts {
    rx: Receiver<ShortcutEvent>,
}

impl GlobalShortcuts {
    /// Am Session-Bus anmelden (eigener Thread). Ohne Bus kommt sofort
    /// [`ShortcutEvent::Unavailable`].
    pub fn start() -> GlobalShortcuts {
        GlobalShortcuts::start_described(Vec::new())
    }

    /// Wie [`GlobalShortcuts::start`], mit Beschreibungen in der Sprache der Oberfläche (V5;
    /// Reihenfolge wie [`SHORTCUTS`], fehlende aus [`SHORTCUTS`]). Ein erneuter Aufruf legt
    /// eine neue Portal-Sitzung an, der Desktop fragt dann wieder nach den Tasten.
    pub fn start_described(descriptions: Vec<String>) -> GlobalShortcuts {
        match Connection::session() {
            Ok(c) => GlobalShortcuts::on_described(c, descriptions),
            Err(e) => {
                let (tx, rx) = channel();
                let _ = tx.send(ShortcutEvent::Unavailable(e.to_string()));
                GlobalShortcuts { rx }
            }
        }
    }

    /// Auf der Verbindung `conn` anmelden (Tests: privater Bus).
    pub fn on(conn: Connection) -> GlobalShortcuts {
        GlobalShortcuts::on_described(conn, Vec::new())
    }

    /// Wie [`GlobalShortcuts::on`], mit Beschreibungen (siehe
    /// [`GlobalShortcuts::start_described`]).
    pub fn on_described(conn: Connection, descriptions: Vec<String>) -> GlobalShortcuts {
        let (tx, rx) = channel();
        std::thread::Builder::new()
            .name("jam-shortcuts".into())
            .spawn(move || run(&conn, &tx, &descriptions))
            .ok();
        GlobalShortcuts { rx }
    }

    /// Wartende Ereignisse.
    pub fn take_events(&self) -> Vec<ShortcutEvent> {
        self.rx.try_iter().collect()
    }
}

fn run(conn: &Connection, tx: &Sender<ShortcutEvent>, descriptions: &[String]) {
    // Signal abonnieren, bevor die Kürzel gebunden sind
    let portal = zbus::blocking::proxy::Builder::<zbus::blocking::Proxy>::new(conn)
        .destination(PORTAL)
        .and_then(|b| b.path(PORTAL_PATH))
        .and_then(|b| b.interface(GLOBAL_SHORTCUTS))
        .map(|b| b.cache_properties(zbus::proxy::CacheProperties::No))
        .and_then(|b| b.build());
    let activated = portal.and_then(|p| p.receive_signal("Activated"));
    let mut activated = match activated {
        Ok(a) => a,
        Err(e) => {
            let _ = tx.send(ShortcutEvent::Unavailable(e.to_string()));
            return;
        }
    };
    let session = match bind(conn, descriptions) {
        Ok((session, ids)) => {
            let _ = tx.send(ShortcutEvent::Ready(ids));
            session
        }
        Err(e) => {
            let _ = tx.send(ShortcutEvent::Unavailable(e));
            return;
        }
    };
    for msg in &mut activated {
        let Ok((handle, id, _, _)) =
            msg.body()
                .deserialize::<(OwnedObjectPath, String, u64, HashMap<String, OwnedValue>)>()
        else {
            continue;
        };
        if handle.as_str() == session && tx.send(ShortcutEvent::Activated(id)).is_err() {
            return;
        }
    }
}

/// Eindeutiger Teil der Busverbindung für Anfrage- und Sitzungspfade.
fn sender_of(conn: &Connection) -> Result<String, String> {
    Ok(conn
        .unique_name()
        .ok_or("kein eindeutiger Busname")?
        .as_str()
        .trim_start_matches(':')
        .replace('.', "_"))
}

fn token() -> String {
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    format!(
        "jamplayer{}_{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    )
}

/// Portal-Anfrage: `call` mit dem Token aufrufen, auf `Response` warten; Ergebnis bei Code 0.
fn request(
    conn: &Connection,
    call: impl FnOnce(&str) -> zbus::Result<zbus::message::Message>,
) -> Result<HashMap<String, OwnedValue>, String> {
    let token = token();
    let expected = format!("{PORTAL_PATH}/request/{}/{token}", sender_of(conn)?);
    let proxy_at = |path: &str| {
        zbus::blocking::proxy::Builder::<zbus::blocking::Proxy>::new(conn)
            .destination(PORTAL)?
            .path(path.to_owned())?
            .interface(REQUEST)?
            .cache_properties(zbus::proxy::CacheProperties::No)
            .build()
    };
    let proxy = proxy_at(&expected).map_err(|e| e.to_string())?;
    let mut responses = proxy
        .receive_signal("Response")
        .map_err(|e| e.to_string())?;
    let reply = call(&token).map_err(|e| e.to_string())?;
    let handle: OwnedObjectPath = reply.body().deserialize().map_err(|e| e.to_string())?;
    let other;
    let msg = if handle.as_str() == expected {
        responses.next()
    } else {
        other = proxy_at(handle.as_str()).map_err(|e| e.to_string())?;
        other
            .receive_signal("Response")
            .map_err(|e| e.to_string())?
            .next()
    }
    .ok_or("keine Antwort des Portals")?;
    let (code, results): (u32, HashMap<String, OwnedValue>) =
        msg.body().deserialize().map_err(|e| e.to_string())?;
    if code != 0 {
        return Err(format!("vom Portal abgelehnt (Code {code})"));
    }
    Ok(results)
}

/// Sitzung anlegen und Kürzel binden; liefert den Sitzungspfad und die gebundenen Kennungen.
fn bind(conn: &Connection, descriptions: &[String]) -> Result<(String, Vec<String>), String> {
    let session_token = token();
    let created = request(conn, |t| {
        let mut opts: HashMap<&str, Value> = HashMap::new();
        opts.insert("handle_token", Value::from(t));
        opts.insert("session_handle_token", Value::from(session_token.as_str()));
        conn.call_method(
            Some(PORTAL),
            PORTAL_PATH,
            Some(GLOBAL_SHORTCUTS),
            "CreateSession",
            &(opts,),
        )
    })?;
    let session = created
        .get("session_handle")
        .and_then(|v| {
            let v = v.try_clone().ok()?;
            String::try_from(v.try_clone().ok()?)
                .ok()
                .or_else(|| OwnedObjectPath::try_from(v).ok().map(|p| p.to_string()))
        })
        .ok_or("keine Sitzung vom Portal")?;
    let session_path = OwnedObjectPath::try_from(session.as_str()).map_err(|e| e.to_string())?;
    let list: Vec<(&str, HashMap<&str, Value>)> = SHORTCUTS
        .iter()
        .enumerate()
        .map(|(k, s)| {
            let mut m: HashMap<&str, Value> = HashMap::new();
            let d = descriptions.get(k).map_or(s.description, String::as_str);
            m.insert("description", Value::from(d));
            m.insert("preferred_trigger", Value::from(s.trigger));
            (s.id, m)
        })
        .collect();
    let bound = request(conn, |t| {
        let mut opts: HashMap<&str, Value> = HashMap::new();
        opts.insert("handle_token", Value::from(t));
        conn.call_method(
            Some(PORTAL),
            PORTAL_PATH,
            Some(GLOBAL_SHORTCUTS),
            "BindShortcuts",
            &(&session_path, &list, "", opts),
        )
    })?;
    let ids = bound
        .get("shortcuts")
        .and_then(|v| {
            Vec::<(String, HashMap<String, OwnedValue>)>::try_from(v.try_clone().ok()?).ok()
        })
        .map(|v| v.into_iter().map(|(id, _)| id).collect())
        .unwrap_or_default();
    Ok((session, ids))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcut_ids_unique() {
        let mut ids: Vec<&str> = SHORTCUTS.iter().map(|s| s.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), SHORTCUTS.len());
        assert!(SHORTCUTS.iter().all(|s| s.trigger.starts_with("CTRL+ALT+")));
    }
}
