//! V1: Symbol im Infobereich und globale Kürzel auf einem privaten Bus (eigener
//! `dbus-daemon` je Test). Ein Test-Watcher nimmt die Anmeldung entgegen; der Test spielt den
//! Infobereich (Menü abfragen, Klicks) bzw. ein Test-Portal `GlobalShortcuts`. Ohne
//! `dbus-daemon` überspringen sich die Tests mit einem Hinweis.

use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use jam_desktop::shortcuts::{self, GlobalShortcuts, ShortcutEvent};
use jam_desktop::tray::{self, ids, MenuLayout, Tray, TrayCommand, TrayState};
use zbus::blocking::connection::Builder;
use zbus::blocking::Connection;
use zbus::interface;
use zbus::message::Header;
use zbus::object_server::SignalEmitter;
use zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value};

/// `ToolTip` des Symbols: (Symbolname, Bilder, Überschrift, Text).
type ToolTip = (String, Vec<tray::IconPixmap>, String, String);

/// Privater Bus; endet mit dem Test.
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
        // ab hier beendet und erntet `Drop` den Prozess auch bei frühem Abbruch (BUG-018)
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

/// Test-Watcher: merkt sich die angemeldeten Dienste.
struct Watcher {
    items: Arc<Mutex<Vec<String>>>,
}

#[interface(name = "org.kde.StatusNotifierWatcher")]
impl Watcher {
    fn register_status_notifier_item(&self, service: String) {
        self.items.lock().unwrap().push(service);
    }
}

fn start_watcher(bus: &Bus) -> (Connection, Arc<Mutex<Vec<String>>>) {
    let items = Arc::new(Mutex::new(Vec::new()));
    let conn = bus.connect();
    conn.object_server()
        .at(
            tray::WATCHER_PATH,
            Watcher {
                items: items.clone(),
            },
        )
        .unwrap();
    conn.request_name(tray::WATCHER).unwrap();
    (conn, items)
}

fn wait_cmd(tray: &Tray, want: TrayCommand) {
    let t = Instant::now();
    let mut seen = Vec::new();
    loop {
        seen.extend(tray.take_commands());
        if seen.contains(&want) {
            return;
        }
        assert!(
            t.elapsed() < Duration::from_secs(5),
            "{want:?} nicht angekommen: {seen:?}"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn labels(host: &Connection, name: &str) -> (u32, Vec<Option<String>>) {
    let reply = host
        .call_method(
            Some(name),
            tray::MENU_PATH,
            Some("com.canonical.dbusmenu"),
            "GetLayout",
            &(0i32, -1i32, Vec::<String>::new()),
        )
        .unwrap();
    let (rev, root): (u32, MenuLayout) = reply.body().deserialize().unwrap();
    let v = root
        .children
        .iter()
        .map(|c| {
            let l = MenuLayout::try_from(c.try_clone().unwrap()).unwrap();
            l.props
                .get("label")
                .and_then(|v| String::try_from(v.try_clone().ok()?).ok())
        })
        .collect();
    (rev, v)
}

#[test]
fn tray_registers_builds_menu_and_reports_clicks() {
    let Some(bus) = bus_or_skip() else {
        return;
    };
    let (_watcher, items) = start_watcher(&bus);
    let icon = vec![tray::pixmap_from_rgba(1, 1, &[255, 0, 0, 255])];
    let mut tray = Tray::on(bus.connect(), icon).unwrap();
    assert!(tray.registered(), "beim Watcher angemeldet");
    assert_eq!(*items.lock().unwrap(), vec![tray.bus_name().to_owned()]);
    let host = bus.connect();
    let name = tray.bus_name().to_owned();
    // Menüaufbau
    tray.update(TrayState {
        title: "Künstler – Titel".into(),
        playing: false,
        visible: true,
        control: true,
        ..TrayState::default()
    });
    let (rev1, l) = labels(&host, &name);
    let want = [
        Some("Abspielen"),
        Some("Stopp"),
        Some("Weiter"),
        Some("Zurück"),
        None,
        Some("Fenster verstecken"),
        Some("Steuerung zeigen"),
        None,
        Some("Beenden"),
    ];
    assert_eq!(l, want.map(|s| s.map(String::from)).to_vec());
    // Tooltip
    let tip = host
        .call_method(
            Some(name.as_str()),
            tray::ITEM_PATH,
            Some("org.freedesktop.DBus.Properties"),
            "Get",
            &("org.kde.StatusNotifierItem", "ToolTip"),
        )
        .unwrap();
    let v: OwnedValue = tip.body().deserialize().unwrap();
    let (_, _, head, text): ToolTip = v.try_into().unwrap();
    assert_eq!(
        (head.as_str(), text.as_str()),
        ("JAM|Player", "Künstler – Titel")
    );
    // X3: Schlaftimer als zweite Zeile
    tray.update(TrayState {
        title: "Künstler – Titel".into(),
        playing: false,
        visible: true,
        control: true,
        extra: "Schlaftimer: noch 9:59".into(),
        ..TrayState::default()
    });
    let tip = host
        .call_method(
            Some(name.as_str()),
            tray::ITEM_PATH,
            Some("org.freedesktop.DBus.Properties"),
            "Get",
            &("org.kde.StatusNotifierItem", "ToolTip"),
        )
        .unwrap();
    let v: OwnedValue = tip.body().deserialize().unwrap();
    let (_, _, _, text): ToolTip = v.try_into().unwrap();
    assert_eq!(text, "Künstler – Titel\nSchlaftimer: noch 9:59");
    // Zustand ändert die Texte (neue Revision)
    tray.update(TrayState {
        title: "Künstler – Titel".into(),
        playing: true,
        visible: false,
        control: true,
        ..TrayState::default()
    });
    let (rev2, l) = labels(&host, &name);
    assert!(rev2 > rev1);
    assert_eq!(l[0].as_deref(), Some("Pause"));
    assert_eq!(l[5].as_deref(), Some("Fenster zeigen"));
    // Linksklick, Mausrad, Menüeinträge
    item_call(&host, &name, "Activate", &(10i32, 10i32));
    wait_cmd(&tray, TrayCommand::Activate);
    item_call(&host, &name, "Scroll", &(240i32, "vertical"));
    wait_cmd(&tray, TrayCommand::Volume(2));
    item_call(&host, &name, "Scroll", &(-120i32, "vertical"));
    wait_cmd(&tray, TrayCommand::Volume(-1));
    for (id, cmd) in [
        (ids::PLAY_PAUSE, TrayCommand::PlayPause),
        (ids::NEXT, TrayCommand::Next),
        (ids::WINDOW, TrayCommand::ToggleWindow),
        (ids::CONTROL, TrayCommand::ShowControl),
        (ids::QUIT, TrayCommand::Quit),
    ] {
        host.call_method(
            Some(name.as_str()),
            tray::MENU_PATH,
            Some("com.canonical.dbusmenu"),
            "Event",
            &(id, "clicked", Value::from(0i32), 0u32),
        )
        .unwrap();
        wait_cmd(&tray, cmd);
    }
}

/// Aufruf am Symbol.
fn item_call<B: serde::Serialize + zvariant::DynamicType>(
    c: &Connection,
    name: &str,
    method: &str,
    body: &B,
) {
    c.call_method(
        Some(name),
        tray::ITEM_PATH,
        Some("org.kde.StatusNotifierItem"),
        method,
        body,
    )
    .unwrap();
}

#[test]
fn tray_without_watcher_registers_later() {
    let Some(bus) = bus_or_skip() else {
        return;
    };
    let mut tray = Tray::on(bus.connect(), Vec::new()).unwrap();
    assert!(!tray.registered(), "ohne Watcher nicht angemeldet");
    let (_watcher, items) = start_watcher(&bus);
    let t = Instant::now();
    while !tray.registered() {
        assert!(t.elapsed() < Duration::from_secs(5), "nicht nachgemeldet");
        tray.update(TrayState::default());
        std::thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(items.lock().unwrap().len(), 1);
}

/// Test-Portal `GlobalShortcuts`: beantwortet `CreateSession` und `BindShortcuts` sofort.
struct FakePortal {
    bound: Arc<Mutex<Vec<(String, String)>>>,
    sessions: Arc<Mutex<Vec<String>>>,
}

fn sender_part(h: &Header<'_>) -> (String, String) {
    let s = h.sender().map(|s| s.to_string()).unwrap_or_default();
    let part = s.trim_start_matches(':').replace('.', "_");
    (s, part)
}

fn opt_str(o: &HashMap<String, OwnedValue>, k: &str) -> String {
    o.get(k)
        .and_then(|v| String::try_from(v.try_clone().ok()?).ok())
        .unwrap_or_default()
}

#[interface(name = "org.freedesktop.portal.GlobalShortcuts")]
impl FakePortal {
    async fn create_session(
        &self,
        #[zbus(header)] h: Header<'_>,
        #[zbus(connection)] conn: &zbus::Connection,
        options: HashMap<String, OwnedValue>,
    ) -> OwnedObjectPath {
        let (dest, part) = sender_part(&h);
        let req = format!(
            "{}/request/{part}/{}",
            shortcuts::PORTAL_PATH,
            opt_str(&options, "handle_token")
        );
        let session = format!(
            "{}/session/{part}/{}",
            shortcuts::PORTAL_PATH,
            opt_str(&options, "session_handle_token")
        );
        self.sessions.lock().unwrap().push(session.clone());
        let mut results: HashMap<&str, Value> = HashMap::new();
        results.insert("session_handle", Value::from(session.as_str()));
        conn.emit_signal(
            Some(dest.as_str()),
            req.as_str(),
            "org.freedesktop.portal.Request",
            "Response",
            &(0u32, results),
        )
        .await
        .unwrap();
        OwnedObjectPath::try_from(req).unwrap()
    }

    async fn bind_shortcuts(
        &self,
        #[zbus(header)] h: Header<'_>,
        #[zbus(connection)] conn: &zbus::Connection,
        session: OwnedObjectPath,
        shortcuts: Vec<(String, HashMap<String, OwnedValue>)>,
        _parent: String,
        options: HashMap<String, OwnedValue>,
    ) -> OwnedObjectPath {
        let (dest, part) = sender_part(&h);
        for (id, o) in &shortcuts {
            self.bound
                .lock()
                .unwrap()
                .push((id.clone(), opt_str(o, "preferred_trigger")));
        }
        let req = format!(
            "{}/request/{part}/{}",
            shortcuts::PORTAL_PATH,
            opt_str(&options, "handle_token")
        );
        let _ = session;
        let mut results: HashMap<&str, Value> = HashMap::new();
        results.insert("shortcuts", Value::from(shortcuts));
        conn.emit_signal(
            Some(dest.as_str()),
            req.as_str(),
            "org.freedesktop.portal.Request",
            "Response",
            &(0u32, results),
        )
        .await
        .unwrap();
        OwnedObjectPath::try_from(req).unwrap()
    }

    #[zbus(signal)]
    async fn activated(
        emitter: &SignalEmitter<'_>,
        session: ObjectPath<'_>,
        shortcut_id: &str,
        timestamp: u64,
        options: HashMap<&str, Value<'_>>,
    ) -> zbus::Result<()>;
}

fn wait_event(g: &GlobalShortcuts, f: impl Fn(&ShortcutEvent) -> bool) -> ShortcutEvent {
    let t = Instant::now();
    loop {
        for e in g.take_events() {
            if f(&e) {
                return e;
            }
        }
        assert!(t.elapsed() < Duration::from_secs(5), "kein Ereignis");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn portal_binds_shortcuts_and_reports_activation() {
    let Some(bus) = bus_or_skip() else {
        return;
    };
    let bound = Arc::new(Mutex::new(Vec::new()));
    let sessions = Arc::new(Mutex::new(Vec::new()));
    let portal = bus.connect();
    portal
        .object_server()
        .at(
            shortcuts::PORTAL_PATH,
            FakePortal {
                bound: bound.clone(),
                sessions: sessions.clone(),
            },
        )
        .unwrap();
    portal.request_name(shortcuts::PORTAL).unwrap();
    let g = GlobalShortcuts::on(bus.connect());
    let ready = wait_event(&g, |e| !matches!(e, ShortcutEvent::Activated(_)));
    let ShortcutEvent::Ready(ids) = ready else {
        panic!("nicht angemeldet: {ready:?}");
    };
    assert_eq!(ids.len(), shortcuts::SHORTCUTS.len());
    assert!(bound
        .lock()
        .unwrap()
        .contains(&("play-pause".into(), "CTRL+ALT+Home".into())));
    let iface = portal
        .object_server()
        .interface::<_, FakePortal>(shortcuts::PORTAL_PATH)
        .unwrap();
    // fremde Sitzung: wird übergangen
    zbus::block_on(FakePortal::activated(
        iface.signal_emitter(),
        ObjectPath::try_from("/org/freedesktop/portal/desktop/session/x/y").unwrap(),
        "stop",
        0,
        HashMap::new(),
    ))
    .unwrap();
    // eigene Sitzung (aus CreateSession)
    let session = sessions.lock().unwrap()[0].clone();
    zbus::block_on(FakePortal::activated(
        iface.signal_emitter(),
        ObjectPath::try_from(session.as_str()).unwrap(),
        "next",
        0,
        HashMap::new(),
    ))
    .unwrap();
    let e = wait_event(&g, |e| matches!(e, ShortcutEvent::Activated(_)));
    assert_eq!(e, ShortcutEvent::Activated("next".into()));
}

#[test]
fn portal_missing_reports_unavailable() {
    let Some(bus) = bus_or_skip() else {
        return;
    };
    let g = GlobalShortcuts::on(bus.connect());
    let e = wait_event(&g, |_| true);
    assert!(matches!(e, ShortcutEvent::Unavailable(_)), "{e:?}");
}

/// Attrappe von logind: merkt sich die Aufrufe (Methode, `interactive`).
struct FakeLogind {
    calls: Arc<Mutex<Vec<(String, bool)>>>,
}

#[interface(name = "org.freedesktop.login1.Manager")]
impl FakeLogind {
    fn suspend(&self, interactive: bool) {
        self.calls
            .lock()
            .unwrap()
            .push(("Suspend".into(), interactive));
    }
    fn power_off(&self, interactive: bool) {
        self.calls
            .lock()
            .unwrap()
            .push(("PowerOff".into(), interactive));
    }
}

/// X3: Schlaftimer „Ruhezustand“/„Herunterfahren“ rufen `Suspend(true)` bzw. `PowerOff(true)`
/// am Manager von logind; ohne Dienst kommt ein Fehler zurück.
#[test]
fn logind_suspend_and_power_off() {
    use jam_desktop::power::{self, PowerAction};
    let Some(bus) = bus_or_skip() else {
        return;
    };
    let client = bus.connect();
    assert!(power::request_on(&client, PowerAction::Suspend).is_err());
    let calls = Arc::new(Mutex::new(Vec::new()));
    let service = bus.connect();
    service
        .object_server()
        .at(
            power::LOGIND_PATH,
            FakeLogind {
                calls: calls.clone(),
            },
        )
        .unwrap();
    service.request_name(power::LOGIND_SERVICE).unwrap();
    power::request_on(&client, PowerAction::Suspend).unwrap();
    power::request_on(&client, PowerAction::PowerOff).unwrap();
    assert_eq!(
        *calls.lock().unwrap(),
        vec![("Suspend".to_owned(), true), ("PowerOff".to_owned(), true)]
    );
}
