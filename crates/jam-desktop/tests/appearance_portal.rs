//! BUG-112: Farbschema des Desktops über ein Test-Portal `org.freedesktop.portal.Settings`
//! auf einem privaten Bus (eigener `dbus-daemon` je Test): Startwert per `ReadOne`, Wechsel
//! per `SettingChanged`, ältere Portale nur mit `Read`. Ohne `dbus-daemon` übersprungen.

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use jam_desktop::appearance::{Appearance, APPEARANCE, COLOR_SCHEME};
use jam_desktop::shortcuts::{PORTAL, PORTAL_PATH};
use zbus::blocking::connection::Builder;
use zbus::blocking::Connection;
use zbus::interface;
use zbus::object_server::SignalEmitter;
use zvariant::{OwnedValue, Value};

struct Bus {
    child: Child,
    addr: String,
}

impl Drop for Bus {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Bus {
    fn start() -> Option<Bus> {
        let child = Command::new("dbus-daemon")
            .args(["--session", "--nofork", "--print-address"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let mut bus = Bus {
            child,
            addr: String::new(),
        };
        let mut line = String::new();
        BufReader::new(bus.child.stdout.take()?)
            .read_line(&mut line)
            .ok()?;
        bus.addr = line.trim().to_owned();
        (!bus.addr.is_empty()).then_some(bus)
    }

    fn connect(&self) -> Connection {
        Builder::address(self.addr.as_str())
            .unwrap()
            .build()
            .unwrap()
    }
}

fn bus_or_skip() -> Option<Bus> {
    let b = Bus::start();
    if b.is_none() {
        eprintln!("dbus-daemon nicht verfügbar – übersprungen");
    }
    b
}

/// Test-Portal mit `ReadOne` (neu) und `Read` (alt, Wert doppelt verpackt).
struct Settings {
    scheme: Arc<Mutex<u32>>,
}

#[interface(name = "org.freedesktop.portal.Settings")]
impl Settings {
    fn read_one(&self, namespace: String, key: String) -> zbus::fdo::Result<OwnedValue> {
        if namespace == APPEARANCE && key == COLOR_SCHEME {
            Ok(OwnedValue::from(*self.scheme.lock().unwrap()))
        } else {
            Err(zbus::fdo::Error::Failed("unbekannt".into()))
        }
    }

    #[zbus(signal)]
    async fn setting_changed(
        emitter: &SignalEmitter<'_>,
        namespace: &str,
        key: &str,
        value: Value<'_>,
    ) -> zbus::Result<()>;
}

/// Älteres Portal: nur `Read` mit Variante in Variante.
struct OldSettings;

#[interface(name = "org.freedesktop.portal.Settings")]
impl OldSettings {
    fn read(&self, _namespace: String, _key: String) -> OwnedValue {
        Value::Value(Box::new(Value::U32(1))).try_into().unwrap()
    }
}

fn wait_dark(a: &mut Appearance, want: bool) {
    let t = Instant::now();
    while a.dark() != want {
        a.poll();
        assert!(
            t.elapsed() < Duration::from_secs(5),
            "dunkel = {want} nicht erreicht"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn color_scheme_from_portal_and_changes() {
    let Some(bus) = bus_or_skip() else {
        return;
    };
    let portal = bus.connect();
    let scheme = Arc::new(Mutex::new(1));
    portal
        .object_server()
        .at(
            PORTAL_PATH,
            Settings {
                scheme: scheme.clone(),
            },
        )
        .unwrap();
    portal.request_name(PORTAL).unwrap();
    let mut a = Appearance::on(bus.connect());
    wait_dark(&mut a, true);
    let iface = portal
        .object_server()
        .interface::<_, Settings>(PORTAL_PATH)
        .unwrap();
    let emit = |v: u32| {
        zbus::block_on(Settings::setting_changed(
            iface.signal_emitter(),
            APPEARANCE,
            COLOR_SCHEME,
            Value::U32(v),
        ))
        .unwrap();
    };
    // anderer Schlüssel: keine Wirkung
    zbus::block_on(Settings::setting_changed(
        iface.signal_emitter(),
        APPEARANCE,
        "accent-color",
        Value::U32(0),
    ))
    .unwrap();
    emit(2);
    wait_dark(&mut a, false);
    emit(1);
    wait_dark(&mut a, true);
    emit(0);
    wait_dark(&mut a, false);
}

#[test]
fn old_portal_read_and_no_portal() {
    let Some(bus) = bus_or_skip() else {
        return;
    };
    // ohne Portal auf dem Bus: bleibt hell
    let mut none = Appearance::on(bus.connect());
    std::thread::sleep(Duration::from_millis(200));
    assert!(!none.poll());
    assert!(!none.dark());
    let portal = bus.connect();
    portal.object_server().at(PORTAL_PATH, OldSettings).unwrap();
    portal.request_name(PORTAL).unwrap();
    let mut a = Appearance::on(bus.connect());
    wait_dark(&mut a, true);
}
