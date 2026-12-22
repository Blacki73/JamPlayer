//! Ruhezustand und Herunterfahren über logind (X3, Schlaftimer; JamPlayer-Festlegung):
//! D-Bus-Dienst `org.freedesktop.login1` auf dem Systembus, Objekt `/org/freedesktop/login1`,
//! Schnittstelle `org.freedesktop.login1.Manager`, Methoden `Suspend(b)` bzw. `PowerOff(b)`.
//! Das Argument `interactive` ist `true`: Polkit darf nachfragen.

use zbus::blocking::Connection;

/// Dienst von logind.
pub const LOGIND_SERVICE: &str = "org.freedesktop.login1";
/// Objektpfad des Managers.
pub const LOGIND_PATH: &str = "/org/freedesktop/login1";
/// Schnittstelle des Managers.
pub const LOGIND_INTERFACE: &str = "org.freedesktop.login1.Manager";

/// Was der Rechner tun soll.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerAction {
    /// Ruhezustand (`Suspend`)
    Suspend,
    /// Herunterfahren (`PowerOff`)
    PowerOff,
}

impl PowerAction {
    /// Name der logind-Methode.
    pub fn method(self) -> &'static str {
        match self {
            PowerAction::Suspend => "Suspend",
            PowerAction::PowerOff => "PowerOff",
        }
    }
}

/// `action` über die Verbindung `conn` an logind (bzw. einen Dienst unter dessen Namen)
/// schicken; wartet auf die Antwort.
pub fn request_on(conn: &Connection, action: PowerAction) -> Result<(), String> {
    conn.call_method(
        Some(LOGIND_SERVICE),
        LOGIND_PATH,
        Some(LOGIND_INTERFACE),
        action.method(),
        &(true,),
    )
    .map(|_| ())
    .map_err(|e| e.to_string())
}

/// `action` an logind auf dem Systembus.
pub fn request(action: PowerAction) -> Result<(), String> {
    let conn = Connection::system().map_err(|e| e.to_string())?;
    request_on(&conn, action)
}
