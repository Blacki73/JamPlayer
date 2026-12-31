//! BUG-112 (`skin-library.md` §3d): bevorzugtes Farbschema des Desktops für
//! `AIMPMainForm.NightMode` – XDG Desktop Portal `org.freedesktop.portal.Settings`, Schlüssel
//! `color-scheme` im Namensraum `org.freedesktop.appearance` (0 = keine Vorliebe, 1 = dunkel,
//! 2 = hell). Erst `ReadOne`, bei älteren Portalen `Read`; danach das Signal `SettingChanged`
//! für Änderungen zur Laufzeit. Ohne Bus oder Portal bleibt es bei „nicht dunkel“.
//!
//! Der Bus läuft in einem eigenen Thread; die Oberfläche fragt im Takt mit
//! [`Appearance::poll`] ab.

use std::sync::mpsc::{channel, Receiver, Sender};

use zbus::blocking::Connection;
use zvariant::{OwnedValue, Value};

use crate::shortcuts::{PORTAL, PORTAL_PATH};

/// Schnittstelle der Einstellungen.
pub const SETTINGS: &str = "org.freedesktop.portal.Settings";
/// Namensraum des Aussehens.
pub const APPEARANCE: &str = "org.freedesktop.appearance";
/// Schlüssel des Farbschemas.
pub const COLOR_SCHEME: &str = "color-scheme";
/// Wert „dunkel bevorzugt“.
pub const PREFER_DARK: u32 = 1;

/// Verbindung zum Portal (oder keine).
pub struct Appearance {
    rx: Option<Receiver<u32>>,
    dark: bool,
}

impl Appearance {
    /// Am Session-Bus anfragen (eigener Thread). Ohne Bus: nie dunkel.
    pub fn start() -> Appearance {
        match Connection::session() {
            Ok(c) => Appearance::on(c),
            Err(_) => Appearance::none(),
        }
    }

    /// Auf der Verbindung `conn` (Tests: privater Bus).
    pub fn on(conn: Connection) -> Appearance {
        let (tx, rx) = channel();
        std::thread::Builder::new()
            .name("jam-appearance".into())
            .spawn(move || run(&conn, &tx))
            .ok();
        Appearance {
            rx: Some(rx),
            dark: false,
        }
    }

    /// Ohne Portal (`NightMode` bleibt 0).
    pub fn none() -> Appearance {
        Appearance {
            rx: None,
            dark: false,
        }
    }

    /// Neue Werte übernehmen; `true`, wenn sich „dunkel“ geändert hat.
    pub fn poll(&mut self) -> bool {
        let before = self.dark;
        if let Some(rx) = &self.rx {
            for v in rx.try_iter() {
                self.dark = v == PREFER_DARK;
            }
        }
        self.dark != before
    }

    /// Bevorzugt der Desktop dunkles Aussehen?
    pub fn dark(&self) -> bool {
        self.dark
    }
}

/// Zahl aus einer (auch verschachtelten) Variante.
fn scheme_of(v: &Value) -> Option<u32> {
    match v {
        Value::U32(n) => Some(*n),
        Value::I32(n) => u32::try_from(*n).ok(),
        Value::U8(n) => Some(u32::from(*n)),
        Value::Value(inner) => scheme_of(inner),
        _ => None,
    }
}

fn run(conn: &Connection, tx: &Sender<u32>) {
    let proxy = zbus::blocking::proxy::Builder::<zbus::blocking::Proxy>::new(conn)
        .destination(PORTAL)
        .and_then(|b| b.path(PORTAL_PATH))
        .and_then(|b| b.interface(SETTINGS))
        .map(|b| b.cache_properties(zbus::proxy::CacheProperties::No))
        .and_then(|b| b.build());
    let Ok(proxy) = proxy else {
        return;
    };
    // Signal abonnieren, bevor der Wert gelesen wird (keine Änderung geht verloren)
    let Ok(changes) = proxy.receive_signal("SettingChanged") else {
        return;
    };
    let read = |method: &str| -> Option<u32> {
        let reply = proxy
            .call_method(method, &(APPEARANCE, COLOR_SCHEME))
            .ok()?;
        let v: OwnedValue = reply.body().deserialize().ok()?;
        scheme_of(&v)
    };
    if let Some(v) = read("ReadOne").or_else(|| read("Read")) {
        if tx.send(v).is_err() {
            return;
        }
    }
    for msg in changes {
        let Ok((ns, key, value)) = msg.body().deserialize::<(String, String, OwnedValue)>() else {
            continue;
        };
        if ns != APPEARANCE || key != COLOR_SCHEME {
            continue;
        }
        if let Some(v) = scheme_of(&value) {
            if tx.send(v).is_err() {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_variants() {
        assert_eq!(scheme_of(&Value::U32(1)), Some(1));
        assert_eq!(
            scheme_of(&Value::Value(Box::new(Value::Value(Box::new(Value::U32(
                2
            )))))),
            Some(2)
        );
        assert_eq!(scheme_of(&Value::from("x")), None);
    }

    #[test]
    fn without_portal_never_dark() {
        let mut a = Appearance::none();
        assert!(!a.poll());
        assert!(!a.dark());
    }
}
