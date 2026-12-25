//! Symbol im Infobereich (V1, eigene Festlegung ohne AIMP-Spec, Rückfragen 190 ff.):
//! StatusNotifierItem (`org.kde.StatusNotifierItem`) mit Menü über dbusmenu
//! (`com.canonical.dbusmenu`).
//!
//! - Busname `org.kde.StatusNotifierItem-<PID>-1`, Objekte `/StatusNotifierItem` und
//!   `/MenuBar`; Anmeldung mit `RegisterStatusNotifierItem(<Busname>)` bei
//!   `org.kde.StatusNotifierWatcher` (`/StatusNotifierWatcher`). Ohne Watcher bleibt das
//!   Symbol unangemeldet ([`Tray::registered`] = `false`); [`Tray::update`] prüft alle 2 s,
//!   ob ein (neuer) Watcher da ist, und meldet sich dann an (z. B. nach dem Neustart der
//!   Leiste).
//! - Symbol: Name der Anwendung (Symbolthema) und die Bilder des Programms (`IconPixmap`,
//!   ARGB in Netzwerk-Byte-Reihenfolge); Tooltip: Titel „JamPlayer“, Text = aktueller Titel.
//! - Menü: Abspielen/Pause, Stopp, Weiter, Zurück, —, Fenster zeigen/verstecken, Steuerung
//!   zeigen (V3, ausgegraut ohne Formular `TrayControl`), —, Beenden.
//! - `Activate` (Linksklick): [`TrayCommand::Activate`]; `SecondaryActivate` (Mittelklick):
//!   Abspielen/Pause; `Scroll` senkrecht: [`TrayCommand::Volume`] in Rasten (120 = 1 Raste,
//!   positiv = lauter).

use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use zbus::blocking::Connection;
use zbus::interface;
use zbus::object_server::SignalEmitter;
use zvariant::{OwnedObjectPath, OwnedValue, Type, Value};

use crate::Error;

/// Busname des Watchers.
pub const WATCHER: &str = "org.kde.StatusNotifierWatcher";
/// Objektpfad des Watchers.
pub const WATCHER_PATH: &str = "/StatusNotifierWatcher";
/// Objektpfad des Symbols.
pub const ITEM_PATH: &str = "/StatusNotifierItem";
/// Objektpfad des Menüs.
pub const MENU_PATH: &str = "/MenuBar";
/// Name des Symbols im Symbolthema (wie die Desktop-Datei).
pub const ICON_NAME: &str = crate::DESKTOP_ENTRY;

/// Menüeinträge (Kennungen im dbusmenu).
pub mod ids {
    /// Abspielen bzw. Pause
    pub const PLAY_PAUSE: i32 = 1;
    /// Stopp
    pub const STOP: i32 = 2;
    /// Weiter (nächster Titel)
    pub const NEXT: i32 = 3;
    /// Zurück (vorheriger Titel)
    pub const PREVIOUS: i32 = 4;
    /// Trennlinie
    pub const SEP1: i32 = 5;
    /// Fenster zeigen bzw. verstecken
    pub const WINDOW: i32 = 6;
    /// Trennlinie
    pub const SEP2: i32 = 7;
    /// Beenden
    pub const QUIT: i32 = 8;
    /// Tray-Steuerung des Skins zeigen (V3)
    pub const CONTROL: i32 = 9;
    /// alle Einträge in der Reihenfolge des Menüs
    pub const ALL: [i32; 9] = [
        PLAY_PAUSE, STOP, NEXT, PREVIOUS, SEP1, WINDOW, CONTROL, SEP2, QUIT,
    ];
}

/// Auftrag aus dem Infobereich.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayCommand {
    /// Linksklick: alle Fenster zeigen bzw. verstecken
    Activate,
    PlayPause,
    Stop,
    Next,
    Previous,
    /// Menü „Fenster zeigen/verstecken“
    ToggleWindow,
    /// Menü „Steuerung zeigen“ (V3)
    ShowControl,
    Quit,
    /// Lautstärke um so viele Rasten ändern (positiv = lauter)
    Volume(i32),
}

/// Zustand für Tooltip und Menü.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TrayState {
    /// aktueller Titel (leer = keiner)
    pub title: String,
    /// spielt gerade (Menü zeigt dann „Pause“)
    pub playing: bool,
    /// Fenster sichtbar (Menü zeigt dann „Fenster verstecken“)
    pub visible: bool,
    /// Der Skin hat eine Tray-Steuerung („Steuerung zeigen“ bedienbar, V3)
    pub control: bool,
    /// Menütexte in der Sprache der Oberfläche (V5); Vorgabe Deutsch
    pub labels: TrayLabels,
    /// Weitere Zeile des Tooltips (X3: Schlaftimer mit Restzeit, nächster Wecker); leer =
    /// keine
    pub extra: String,
}

/// Texte des Menüs und Tooltips (V5: von der Anwendung übersetzt).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayLabels {
    pub pause: String,
    pub play: String,
    pub stop: String,
    pub next: String,
    pub previous: String,
    pub hide_window: String,
    pub show_window: String,
    pub show_control: String,
    pub quit: String,
    /// Tooltip ohne Titel
    pub no_title: String,
}

impl Default for TrayLabels {
    fn default() -> Self {
        let s = |t: &str| t.to_owned();
        Self {
            pause: s("Pause"),
            play: s("Abspielen"),
            stop: s("Stopp"),
            next: s("Weiter"),
            previous: s("Zurück"),
            hide_window: s("Fenster verstecken"),
            show_window: s("Fenster zeigen"),
            show_control: s("Steuerung zeigen"),
            quit: s("Beenden"),
            no_title: s("Kein Titel"),
        }
    }
}

/// Bild für `IconPixmap`: Breite, Höhe, ARGB32 in Netzwerk-Byte-Reihenfolge.
pub type IconPixmap = (i32, i32, Vec<u8>);

/// Bild aus RGBA-Pixeln (nicht vormultipliziert) für `IconPixmap`.
pub fn pixmap_from_rgba(width: u32, height: u32, rgba: &[u8]) -> IconPixmap {
    let argb = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| [p[3], p[0], p[1], p[2]])
        .collect();
    (width as i32, height as i32, argb)
}

/// Ein Knoten des dbusmenu-Layouts (`(ia{sv}av)`); Kinder als Variant mit demselben Aufbau.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type, Value, zvariant::OwnedValue)]
pub struct MenuLayout {
    pub id: i32,
    pub props: HashMap<String, OwnedValue>,
    pub children: Vec<OwnedValue>,
}

struct Inner {
    state: TrayState,
    revision: u32,
}

type Shared = Arc<Mutex<Inner>>;

fn lock(s: &Shared) -> std::sync::MutexGuard<'_, Inner> {
    s.lock().unwrap_or_else(|e| e.into_inner())
}

fn ov(v: Value<'_>) -> OwnedValue {
    OwnedValue::try_from(v).unwrap_or_else(|_| OwnedValue::from(0u8))
}

/// Eigenschaften eines Menüeintrags.
pub fn item_props(id: i32, st: &TrayState) -> HashMap<String, OwnedValue> {
    let mut m = HashMap::new();
    let l = &st.labels;
    let label = match id {
        ids::PLAY_PAUSE if st.playing => &l.pause,
        ids::PLAY_PAUSE => &l.play,
        ids::STOP => &l.stop,
        ids::NEXT => &l.next,
        ids::PREVIOUS => &l.previous,
        ids::WINDOW if st.visible => &l.hide_window,
        ids::WINDOW => &l.show_window,
        ids::CONTROL => &l.show_control,
        ids::QUIT => &l.quit,
        ids::SEP1 | ids::SEP2 => {
            m.insert("type".into(), ov(Value::from("separator")));
            return m;
        }
        0 => {
            m.insert("children-display".into(), ov(Value::from("submenu")));
            return m;
        }
        _ => return m,
    };
    m.insert("label".into(), ov(Value::from(label.as_str())));
    let enabled = id != ids::CONTROL || st.control;
    m.insert("enabled".into(), ov(Value::from(enabled)));
    m.insert("visible".into(), ov(Value::from(true)));
    m
}

fn filtered(
    mut props: HashMap<String, OwnedValue>,
    names: &[String],
) -> HashMap<String, OwnedValue> {
    if !names.is_empty() {
        props.retain(|k, _| names.contains(k));
    }
    props
}

/// Layout ab `parent` (0 = Wurzel) bis zur Tiefe `depth` (−1 = alles).
pub fn layout(parent: i32, depth: i32, names: &[String], st: &TrayState) -> Option<MenuLayout> {
    if parent != 0 && !ids::ALL.contains(&parent) {
        return None;
    }
    let children = if parent == 0 && depth != 0 {
        ids::ALL
            .iter()
            .map(|&id| {
                let l = MenuLayout {
                    id,
                    props: filtered(item_props(id, st), names),
                    children: Vec::new(),
                };
                ov(Value::from(l))
            })
            .collect()
    } else {
        Vec::new()
    };
    Some(MenuLayout {
        id: parent,
        props: filtered(item_props(parent, st), names),
        children,
    })
}

fn command_of(id: i32) -> Option<TrayCommand> {
    Some(match id {
        ids::PLAY_PAUSE => TrayCommand::PlayPause,
        ids::STOP => TrayCommand::Stop,
        ids::NEXT => TrayCommand::Next,
        ids::PREVIOUS => TrayCommand::Previous,
        ids::WINDOW => TrayCommand::ToggleWindow,
        ids::CONTROL => TrayCommand::ShowControl,
        ids::QUIT => TrayCommand::Quit,
        _ => return None,
    })
}

/// Rasten aus einem `Scroll`-Wert (120 = eine Raste; kleinere Werte zählen als eine).
pub fn scroll_steps(delta: i32, orientation: &str) -> i32 {
    if !orientation.eq_ignore_ascii_case("vertical") || delta == 0 {
        return 0;
    }
    let steps = delta / 120;
    if steps == 0 {
        delta.signum()
    } else {
        steps
    }
}

/// `org.kde.StatusNotifierItem`
struct Item {
    tx: Sender<TrayCommand>,
    shared: Shared,
    icon: Vec<IconPixmap>,
}

#[interface(name = "org.kde.StatusNotifierItem")]
impl Item {
    fn activate(&self, _x: i32, _y: i32) {
        let _ = self.tx.send(TrayCommand::Activate);
    }
    fn secondary_activate(&self, _x: i32, _y: i32) {
        let _ = self.tx.send(TrayCommand::PlayPause);
    }
    fn context_menu(&self, _x: i32, _y: i32) {}
    fn scroll(&self, delta: i32, orientation: String) {
        let n = scroll_steps(delta, &orientation);
        if n != 0 {
            let _ = self.tx.send(TrayCommand::Volume(n));
        }
    }

    #[zbus(signal)]
    async fn new_tool_tip(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;
    #[zbus(signal)]
    async fn new_title(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;

    #[zbus(property(emits_changed_signal = "const"))]
    fn category(&self) -> String {
        "ApplicationStatus".into()
    }
    #[zbus(property(emits_changed_signal = "const"))]
    fn id(&self) -> String {
        "jamplayer".into()
    }
    #[zbus(property(emits_changed_signal = "false"))]
    fn title(&self) -> String {
        "JAM|Player".into()
    }
    #[zbus(property(emits_changed_signal = "false"))]
    fn status(&self) -> String {
        "Active".into()
    }
    #[zbus(property(emits_changed_signal = "const"))]
    fn window_id(&self) -> i32 {
        0
    }
    #[zbus(property(emits_changed_signal = "const"))]
    fn icon_name(&self) -> String {
        ICON_NAME.into()
    }
    #[zbus(property(emits_changed_signal = "const"))]
    fn icon_pixmap(&self) -> Vec<IconPixmap> {
        self.icon.clone()
    }
    #[zbus(property(emits_changed_signal = "const"))]
    fn icon_theme_path(&self) -> String {
        String::new()
    }
    #[zbus(property(emits_changed_signal = "const"))]
    fn overlay_icon_name(&self) -> String {
        String::new()
    }
    #[zbus(property(emits_changed_signal = "const"))]
    fn overlay_icon_pixmap(&self) -> Vec<IconPixmap> {
        Vec::new()
    }
    #[zbus(property(emits_changed_signal = "const"))]
    fn attention_icon_name(&self) -> String {
        String::new()
    }
    #[zbus(property(emits_changed_signal = "const"))]
    fn attention_icon_pixmap(&self) -> Vec<IconPixmap> {
        Vec::new()
    }
    #[zbus(property(emits_changed_signal = "const"))]
    fn attention_movie_name(&self) -> String {
        String::new()
    }
    /// Tooltip: (Symbolname, Bilder, Überschrift, Text).
    #[zbus(property(emits_changed_signal = "false"))]
    fn tool_tip(&self) -> (String, Vec<IconPixmap>, String, String) {
        let (title, none, extra) = {
            let g = lock(&self.shared);
            (
                g.state.title.clone(),
                g.state.labels.no_title.clone(),
                g.state.extra.clone(),
            )
        };
        let mut text = if title.is_empty() { none } else { title };
        if !extra.is_empty() {
            text.push('\n');
            text.push_str(&extra);
        }
        (ICON_NAME.into(), Vec::new(), "JAM|Player".into(), text)
    }
    #[zbus(property(emits_changed_signal = "const"))]
    fn item_is_menu(&self) -> bool {
        false
    }
    #[zbus(property(emits_changed_signal = "const"))]
    fn menu(&self) -> OwnedObjectPath {
        OwnedObjectPath::try_from(MENU_PATH).expect("gültiger Pfad")
    }
}

/// `com.canonical.dbusmenu`
struct Menu {
    tx: Sender<TrayCommand>,
    shared: Shared,
}

type GroupProps = Vec<(i32, HashMap<String, OwnedValue>)>;

#[interface(name = "com.canonical.dbusmenu")]
impl Menu {
    fn get_layout(
        &self,
        parent_id: i32,
        recursion_depth: i32,
        property_names: Vec<String>,
    ) -> zbus::fdo::Result<(u32, MenuLayout)> {
        let g = lock(&self.shared);
        let l = layout(parent_id, recursion_depth, &property_names, &g.state)
            .ok_or_else(|| zbus::fdo::Error::InvalidArgs(format!("Eintrag {parent_id}")))?;
        Ok((g.revision, l))
    }
    fn get_group_properties(&self, ids: Vec<i32>, property_names: Vec<String>) -> GroupProps {
        let g = lock(&self.shared);
        let wanted: Vec<i32> = if ids.is_empty() {
            ids::ALL.to_vec()
        } else {
            ids
        };
        wanted
            .into_iter()
            .filter(|id| *id == 0 || ids::ALL.contains(id))
            .map(|id| (id, filtered(item_props(id, &g.state), &property_names)))
            .collect()
    }
    fn get_property(&self, id: i32, name: String) -> zbus::fdo::Result<OwnedValue> {
        let g = lock(&self.shared);
        item_props(id, &g.state)
            .remove(&name)
            .ok_or_else(|| zbus::fdo::Error::InvalidArgs(format!("{id}/{name}")))
    }
    fn event(&self, id: i32, event_id: String, _data: OwnedValue, _timestamp: u32) {
        if event_id == "clicked" {
            if let Some(c) = command_of(id) {
                let _ = self.tx.send(c);
            }
        }
    }
    fn event_group(&self, events: Vec<(i32, String, OwnedValue, u32)>) -> Vec<i32> {
        let mut missing = Vec::new();
        for (id, ev, _, _) in events {
            if id != 0 && !ids::ALL.contains(&id) {
                missing.push(id);
            } else if ev == "clicked" {
                if let Some(c) = command_of(id) {
                    let _ = self.tx.send(c);
                }
            }
        }
        missing
    }
    fn about_to_show(&self, _id: i32) -> bool {
        false
    }
    fn about_to_show_group(&self, _ids: Vec<i32>) -> (Vec<i32>, Vec<i32>) {
        (Vec::new(), Vec::new())
    }

    #[zbus(signal)]
    async fn layout_updated(
        emitter: &SignalEmitter<'_>,
        revision: u32,
        parent: i32,
    ) -> zbus::Result<()>;

    #[zbus(property(emits_changed_signal = "const"))]
    fn version(&self) -> u32 {
        3
    }
    #[zbus(property(emits_changed_signal = "const"))]
    fn text_direction(&self) -> String {
        "ltr".into()
    }
    #[zbus(property(emits_changed_signal = "false"))]
    fn status(&self) -> String {
        "normal".into()
    }
    #[zbus(property(emits_changed_signal = "const"))]
    fn icon_theme_path(&self) -> Vec<String> {
        Vec::new()
    }
}

/// Symbol im Infobereich.
pub struct Tray {
    conn: Connection,
    name: String,
    rx: Receiver<TrayCommand>,
    shared: Shared,
    /// Besitzer des Watcher-Namens bei der letzten Anmeldung
    watcher: Option<String>,
    registered: bool,
    checked: Instant,
}

impl Tray {
    /// Am Session-Bus anlegen und beim Watcher anmelden (falls vorhanden).
    pub fn start(icon: Vec<IconPixmap>) -> Result<Tray, Error> {
        let conn = Connection::session().map_err(|e| Error::NoBus(e.to_string()))?;
        Tray::on(conn, icon)
    }

    /// Auf der Verbindung `conn` anlegen (Tests: privater Bus).
    pub fn on(conn: Connection, icon: Vec<IconPixmap>) -> Result<Tray, Error> {
        let (tx, rx) = channel();
        let shared: Shared = Arc::new(Mutex::new(Inner {
            state: TrayState {
                visible: true,
                ..TrayState::default()
            },
            revision: 1,
        }));
        let bus = |e: zbus::Error| Error::Bus(e.to_string());
        {
            let server = conn.object_server();
            server
                .at(
                    ITEM_PATH,
                    Item {
                        tx: tx.clone(),
                        shared: shared.clone(),
                        icon,
                    },
                )
                .map_err(bus)?;
            server
                .at(
                    MENU_PATH,
                    Menu {
                        tx,
                        shared: shared.clone(),
                    },
                )
                .map_err(bus)?;
        }
        let name = format!("org.kde.StatusNotifierItem-{}-1", std::process::id());
        conn.request_name(name.as_str()).map_err(bus)?;
        let mut t = Tray {
            conn,
            name,
            rx,
            shared,
            watcher: None,
            registered: false,
            checked: Instant::now(),
        };
        t.check_watcher();
        Ok(t)
    }

    /// Busname des Symbols.
    pub fn bus_name(&self) -> &str {
        &self.name
    }

    /// Beim Watcher angemeldet (ein Infobereich ist da).
    pub fn registered(&self) -> bool {
        self.registered
    }

    /// Wartende Aufträge.
    pub fn take_commands(&self) -> Vec<TrayCommand> {
        self.rx.try_iter().collect()
    }

    /// Zustand übernehmen (Tooltip, Menütexte; Signale bei Änderung) und alle 2 s den
    /// Watcher prüfen.
    pub fn update(&mut self, st: TrayState) {
        if self.checked.elapsed() >= Duration::from_secs(2) {
            self.check_watcher();
        }
        let (old, revision) = {
            let mut g = lock(&self.shared);
            if g.state == st {
                return;
            }
            let old = std::mem::replace(&mut g.state, st.clone());
            if old.playing != st.playing || old.visible != st.visible || old.labels != st.labels {
                g.revision += 1;
            }
            (old, g.revision)
        };
        let server = self.conn.object_server();
        if old.title != st.title
            || old.labels.no_title != st.labels.no_title
            || old.extra != st.extra
        {
            if let Ok(i) = server.interface::<_, Item>(ITEM_PATH) {
                let _ = zbus::block_on(Item::new_tool_tip(i.signal_emitter()));
            }
        }
        if old.playing != st.playing || old.visible != st.visible || old.labels != st.labels {
            if let Ok(i) = server.interface::<_, Menu>(MENU_PATH) {
                let _ = zbus::block_on(Menu::layout_updated(i.signal_emitter(), revision, 0));
            }
        }
    }

    /// Ist ein (neuer) Watcher da, anmelden; ohne Watcher gilt das Symbol als unangemeldet.
    fn check_watcher(&mut self) {
        self.checked = Instant::now();
        let owner = zbus::blocking::fdo::DBusProxy::new(&self.conn)
            .ok()
            .and_then(|p| {
                let n = zbus::names::BusName::try_from(WATCHER).ok()?;
                p.get_name_owner(n).ok()
            })
            .map(|o| o.to_string());
        match owner {
            None => {
                self.registered = false;
                self.watcher = None;
            }
            Some(o) if self.watcher.as_deref() == Some(o.as_str()) && self.registered => {}
            Some(o) => {
                self.registered = self
                    .conn
                    .call_method(
                        Some(WATCHER),
                        WATCHER_PATH,
                        Some(WATCHER),
                        "RegisterStatusNotifierItem",
                        &(self.name.as_str(),),
                    )
                    .is_ok();
                self.watcher = Some(o);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_layout_and_labels() {
        let st = TrayState {
            title: "A – B".into(),
            playing: true,
            visible: false,
            control: false,
            labels: TrayLabels::default(),
            extra: String::new(),
        };
        let l = layout(0, -1, &[], &st).unwrap();
        assert_eq!(l.children.len(), 9);
        let label = |id: i32| {
            item_props(id, &st)
                .get("label")
                .and_then(|v| String::try_from(v.try_clone().ok()?).ok())
        };
        assert_eq!(label(ids::PLAY_PAUSE).as_deref(), Some("Pause"));
        assert_eq!(label(ids::WINDOW).as_deref(), Some("Fenster zeigen"));
        assert_eq!(label(ids::SEP1), None);
        // V3: „Steuerung zeigen“ ausgegraut ohne Tray-Steuerung im Skin
        assert_eq!(label(ids::CONTROL).as_deref(), Some("Steuerung zeigen"));
        let enabled = |st: &TrayState| {
            item_props(ids::CONTROL, st)
                .get("enabled")
                .and_then(|v| bool::try_from(v.try_clone().ok()?).ok())
        };
        assert_eq!(enabled(&st), Some(false));
        let on = TrayState {
            control: true,
            ..st.clone()
        };
        assert_eq!(enabled(&on), Some(true));
        assert_eq!(command_of(ids::CONTROL), Some(TrayCommand::ShowControl));
        // V5: Texte von der Anwendung (übersetzt)
        let en = TrayState {
            labels: TrayLabels {
                show_window: "Show window".into(),
                ..TrayLabels::default()
            },
            ..st.clone()
        };
        let label_en = item_props(ids::WINDOW, &en)
            .get("label")
            .and_then(|v| String::try_from(v.try_clone().ok()?).ok());
        assert_eq!(label_en.as_deref(), Some("Show window"));
        let first = MenuLayout::try_from(l.children[0].try_clone().unwrap()).unwrap();
        assert_eq!(first.id, ids::PLAY_PAUSE);
        // Filter nach Eigenschaften, Tiefe 0 ohne Kinder
        let l = layout(0, 0, &["label".into()], &st).unwrap();
        assert!(l.children.is_empty());
        assert!(layout(99, -1, &[], &st).is_none());
    }

    #[test]
    fn scroll_and_pixmap() {
        assert_eq!(scroll_steps(120, "vertical"), 1);
        assert_eq!(scroll_steps(-240, "Vertical"), -2);
        assert_eq!(scroll_steps(15, "vertical"), 1);
        assert_eq!(scroll_steps(120, "horizontal"), 0);
        let (w, h, d) = pixmap_from_rgba(1, 1, &[1, 2, 3, 4]);
        assert_eq!((w, h, d), (1, 1, vec![4, 1, 2, 3]));
    }
}
