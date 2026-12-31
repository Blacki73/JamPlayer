//! Fensterschicht mit `winit` und `softbuffer` (Testversion T1, `docs/PLAN.md` §3).
//!
//! Ein randloses Fenster zeigt den Inhalt eines [`WindowContent`]. Festlegungen von JamPlayer
//! (kein AIMP-Verhalten, Rückfrage 128):
//! - Position wählt die Fensterverwaltung; der Titel kommt vom Inhalt.
//! - DPI ist fest 100 %: alle Größen sind physische Pixel, der Skalierungsfaktor wird nicht
//!   beachtet.
//! - Neu gezeichnet wird nur bei `RedrawRequested` (Expose), nach einer Größenänderung und wenn
//!   [`WindowContent::tick`] eine Änderung meldet (Takt [`WindowContent::tick_interval`]). Ein
//!   neues Layout gibt es nur bei geänderter Größe oder geändertem Inhalt; sonst wird der letzte
//!   Rahmen erneut übergeben.
//! - Durchsichtigkeit: Das Fenster wird mit `with_transparent(true)` erzeugt. Unter X11 wählt
//!   winit dann ein ARGB-Visual (Tiefe 32). softbuffer übergibt das obere Byte als Alpha, ein
//!   Compositor erwartet vormultiplizierte Werte, wie [`Surface::to_frame`] sie liefert. Ohne
//!   Compositor erscheinen durchsichtige Pixel schwarz.
//! - Wayland: softbuffer 0.4.8 benutzt `Xrgb8888`; JamPlayer bindet eine angepasste Kopie ein
//!   (`vendor/softbuffer`, `[patch.crates-io]`), die `Argb8888` (vormultipliziert) nutzt. Damit
//!   sind durchsichtige Pixel auch unter Wayland durchsichtig (BUG-013, Rückfrage 147).
//! - Maus (Testversion T3): Ereignisse gehen als [`PointerEvent`] an den Inhalt, Koordinaten in
//!   Pixeln relativ zum Fenster. Verschieben des Fensters (`ui-behaviour.md` §1): Unter X11
//!   verschiebt das Fenster sich selbst (geht auch ohne Fensterverwaltung): neue Lage = Lage
//!   beim Druck + Strecke der Maus seit dem Druck in Bildschirmkoordinaten (`QueryPointer` über
//!   eine eigene X-Verbindung mit `x11rb`). Fensterbezogene Mauskoordinaten taugen dafür nicht,
//!   weil sie während des Verschiebens teils noch relativ zur alten Lage gemeldet werden.
//!   Ohne diese Verbindung gilt die vom Inhalt gemeldete Strecke ([`Reaction::move_by`]); wo
//!   die Fensterlage nicht abfragbar ist (Wayland), übernimmt die Fensterverwaltung das Ziehen
//!   (`Window::drag_window` beim Druck).
//! - Menüs (U3, `ui-menus.md`): Der Inhalt meldet über [`WindowContent::popups`] die offenen
//!   Menüs als eigene randlose Fenster (Lage in Bildschirmkoordinaten). Unter X11 sind sie
//!   `override_redirect` mit Fenstertyp `_NET_WM_WINDOW_TYPE_POPUP_MENU` (die Fensterverwaltung
//!   setzt sie nicht um und gibt ihnen keinen Fokus). Unter Wayland (V6, Rückfrage 217) sind
//!   es `xdg_popup` (winit 0.31, `WindowType::Popup`) am Elternfenster ([`Anchor`]): das erste
//!   Menü am Haupt- bzw. weiteren Fenster, Untermenüs am Menü davor; der Positioner hängt es
//!   an Knopf, Mauspunkt bzw. Eintrag, der Compositor klappt es am Bildschirmrand um oder
//!   schiebt es hinein (`flip`/`slide`) und gibt ihm Tastatur und Klicks außerhalb (Grab).
//!   Schließt der Compositor die Popups (Klick außerhalb), gehen die Menüs zu
//!   ([`WindowContent::popups_dismissed`]). Tasten gehen immer an den Inhalt, egal welches
//!   Fenster sie meldet. Verliert das Programm den Fokus ganz (keins seiner Fenster hat ihn 200 ms lang),
//!   gehen die Menüs zu ([`WindowContent::popups_dismissed`]).
//! - Weitere Fenster (U5, z. B. Equalizer des Skins): Der Inhalt meldet sie über
//!   [`WindowContent::extra_windows`] mit festem Schlüssel; es sind gewöhnliche randlose,
//!   durchsichtige Fenster. Mit [`ExtraSpec::anchor`] (Schnellinfo, V6) ist ein weiteres
//!   Fenster unter Wayland ein `xdg_popup` ohne Grab am Elternfenster. Die Wunschlage gilt nur beim Öffnen (unter Wayland bestimmt sie die
//!   Fensterverwaltung); danach verschiebt der Benutzer sie wie das Hauptfenster. Ihr Bild
//!   wird neu gezeichnet, wenn sich der Bildzähler ändert.
//! - Fenster (U6, `ui-window.md` v0.2): Ein Druck mit der linken Taste fragt zuerst
//!   [`WindowContent::edge_hit`]: Griffzone → Größe ändern, Rand ohne erlaubte Richtung →
//!   verschieben. Größe ändern unter X11 selbst (Zeiger über die eigene X-Verbindung, Grenzen
//!   des Inhalts), wenn die Fensterverwaltung `_NET_WM_MOVERESIZE` nicht anbietet, sonst und
//!   unter Wayland mit `drag_resize_window`. Mauszeiger mit Größenpfeilen über der Griffzone.
//!   Beim Verschieben (X11) rastet das Fenster an den sichtbaren Rändern der anderen eigenen
//!   Fenster und am Bildschirmrand ein ([`crate::dock`]); das Hauptfenster nimmt die an ihm
//!   eingerasteten Fenster mit. Unter Wayland sind Fensterlagen nicht steuerbar
//!   ([`PopupEnv::positions`] = false): kein Einrasten, kein Mitnehmen.

use std::collections::HashSet;
use std::num::NonZeroU32;
use std::rc::Rc;
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::cursor::CursorIcon;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::monitor::MonitorHandle;
use winit::window::{
    PlatformWindowAttributes, ResizeDirection, Window, WindowAnchor, WindowAttributes,
    WindowConstraintAdjustment, WindowGravity, WindowId, WindowLevel, WindowPositioner, WindowType,
};

use crate::dock::{self, Edge, EdgeHit, Insets};
use crate::{Rect, Surface};

/// Maustaste.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerButton {
    /// links
    Left,
    /// rechts
    Right,
    /// Mitte
    Middle,
}

/// Mausereignis, Koordinaten in Pixeln relativ zum Fenster.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PointerEvent {
    /// Maus bewegt
    Moved(i32, i32),
    /// Taste gedrückt
    Pressed(i32, i32, PointerButton),
    /// Taste losgelassen
    Released(i32, i32, PointerButton),
    /// Maus hat das Fenster verlassen
    Left,
    /// Escape: Ziehen abbrechen (`ui-behaviour.md` v0.2 §2.3)
    Cancel,
    /// Zweiter Druck der linken Taste kurz nach dem ersten an fast derselben Stelle (nach
    /// `Pressed` gemeldet; 500 ms, 4 px [Festlegung JamPlayer])
    DoubleClicked(i32, i32),
    /// Mausrad: Rasten (positiv = hoch)
    Wheel(i32, i32, f64),
}

/// Taste (U2: Bedienung der Playlist); andere Tasten werden nicht gemeldet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// ↑
    Up,
    /// ↓
    Down,
    /// Bild ↑
    PageUp,
    /// Bild ↓
    PageDown,
    /// Pos1
    Home,
    /// Ende
    End,
    /// Eingabe
    Enter,
    /// Entf
    Delete,
    /// ← (U3)
    Left,
    /// → (U3)
    Right,
    /// Leertaste (U3)
    Space,
    /// Einfg (U3)
    Insert,
    /// F2 (X2: Playlist umbenennen)
    F2,
    /// F4 (U3)
    F4,
    /// Rücktaste (V2)
    Backspace,
    /// Tabulator (V2)
    Tab,
    /// Escape (V2; nur an weitere Fenster mit eigener Tastatur, sonst Abbrechen)
    Escape,
    /// Zeichen (z. B. `a` für Strg+A), klein geschrieben
    Char(char),
}

/// Zustand der Umschalt- und Strg-Taste.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct KeyModifiers {
    /// Umschalt
    pub shift: bool,
    /// Strg
    pub ctrl: bool,
    /// Alt (U3)
    pub alt: bool,
}

/// Antwort des Inhalts auf ein Mausereignis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Reaction {
    /// Neu zeichnen (mit neuem Layout).
    pub redraw: bool,
    /// Druck auf eine freie Fläche: Fenster folgt der Maus.
    pub start_drag: bool,
    /// Fenster um (dx, dy) verschieben.
    pub move_by: Option<(i32, i32)>,
    /// Fenster schließen (Programm beenden).
    pub close: bool,
    /// Fenster minimieren.
    pub minimize: bool,
    /// Fenster maximieren bzw. zurück auf die vorige Größe (H5c, `<Formular>.Maximize`).
    pub maximize: bool,
    /// Fenster nach vorn holen (z. B. zweiter Programmaufruf, MPRIS `Raise`).
    pub raise: bool,
    /// Immer im Vordergrund ein/aus (U3).
    pub on_top: Option<bool>,
    /// Neue Fenstergröße; Titel, Mindest- und Höchstgröße werden neu vom Inhalt übernommen
    /// (Skinwechsel, U3).
    pub resize: Option<(u32, u32)>,
    /// Das weitere Fenster mit diesem Schlüssel (nach dem Öffnen) mit der Maus verschieben,
    /// solange die Taste gedrückt bleibt (Ablösen, U6).
    pub drag_extra: Option<u64>,
    /// Alle eigenen Fenster zeigen (`true`) bzw. verstecken (`false`; Infobereich, V1).
    pub visible: Option<bool>,
}

/// Seite, auf der ein angebundenes Fenster an seinem Rechteck hängt (V6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AnchorSide {
    /// darunter, linksbündig (Menü am Knopf oder Mauspunkt); weicht nach oben bzw. links aus
    #[default]
    Below,
    /// rechts daneben, oben bündig (Untermenü am Eintrag); weicht nach links aus
    Right,
    /// rechts unterhalb der rechten unteren Ecke (Schnellinfo an der Maus); weicht nach links
    /// bzw. oben aus
    BelowRight,
}

/// Anbindung eines Fensters an ein eigenes Elternfenster (V6). Unter Wayland wird daraus ein
/// `xdg_popup` mit Positioner (Umklappen und Verschieben am Bildschirmrand übernimmt der
/// Compositor); unter X11 gilt weiter die Lage des Fensters.
///
/// Koordinaten wie die Lage des Fensters. Unter Wayland sind Fensterlagen unbekannt
/// ([`PopupEnv::positions`] = false, [`PopupEnv::origin`] = (0, 0)): Lagen sind dort relativ
/// zum Inhalt des Elternfensters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Anchor {
    /// Elternfenster: `None` = Hauptfenster, `Some(k)` = weiteres Fenster `k`. Bei Menüs gilt
    /// es nur für das erste; Untermenüs hängen am Menü davor.
    pub parent: Option<u64>,
    /// Rechteck (x, y, Breite, Höhe), an dem das Fenster hängt; Breite und Höhe 0 = Punkt
    pub rect: (i32, i32, u32, u32),
    /// Seite
    pub side: AnchorSide,
}

impl Anchor {
    /// Am Punkt `p` des Hauptfensters, darunter.
    pub fn point(p: (i32, i32)) -> Anchor {
        Anchor {
            parent: None,
            rect: (p.0, p.1, 0, 0),
            side: AnchorSide::Below,
        }
    }
}

/// Ein Menüfenster (U3): Lage (Bildschirm), Größe und ein Zähler, der sich bei jeder Änderung
/// des Bildes erhöht.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PopupSpec {
    /// linke obere Ecke (Bildschirm)
    pub pos: (i32, i32),
    /// Größe
    pub size: (u32, u32),
    /// Bildzähler
    pub generation: u64,
    /// Anbindung (Wayland, V6)
    pub anchor: Anchor,
}

/// Umgebung für Menüfenster: Lage des Hauptfensters (Inhalt oben links, Bildschirm) und der
/// Bildschirm (x, y, b, h), auf dem es liegt. Unter Wayland ist die Lage (0, 0) und der
/// Bildschirm unbegrenzt (0, 0, [`MAX_WINDOW_SIDE`], [`MAX_WINDOW_SIDE`]): Fenster mit
/// [`Anchor`] hält dort der Compositor auf dem Bildschirm (V6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PopupEnv {
    /// Ursprung des Hauptfensters
    pub origin: (i32, i32),
    /// Bildschirm
    pub screen: (i32, i32, u32, u32),
    /// Fensterlagen abfragbar und setzbar (X11; unter Wayland nicht, U6)
    pub positions: bool,
    /// Mauszeiger (Bildschirm), nur wenn der Inhalt ihn erbittet
    /// ([`WindowContent::wants_screen_pointer`]) und er abfragbar ist (X11, V3)
    pub pointer: Option<(i32, i32)>,
}

/// Ein weiteres eigenes Fenster (U5).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ExtraSpec {
    /// fester Schlüssel (bleibt, solange das Fenster offen ist)
    pub key: u64,
    /// Titel
    pub title: String,
    /// Größe
    pub size: (u32, u32),
    /// Wunschlage (Bildschirm) beim Öffnen
    pub pos: Option<(i32, i32)>,
    /// Bildzähler
    pub generation: u64,
    /// Mindestgröße (U6)
    pub min_size: (u32, u32),
    /// Höchstgröße je Seite (U6); gleich der Mindestgröße = fest
    pub max_size: (Option<u32>, Option<u32>),
    /// Immer im Vordergrund (V3: Schnellinfo, Tray-Steuerung)
    pub on_top: bool,
    /// Beim Öffnen nicht aktivieren (V3: Schnellinfo nimmt den Fokus nicht)
    pub passive: bool,
    /// Bleibt sichtbar, wenn die übrigen Fenster versteckt sind (V3: Tray-Steuerung)
    pub standalone: bool,
    /// Angebunden an ein Elternfenster (V6: Schnellinfo); unter Wayland ein `xdg_popup` ohne
    /// Grab, sonst wie ohne
    pub anchor: Option<Anchor>,
    /// BUG-116 (Antwort 551): unter Wayland das Hauptfenster als Elternfenster
    /// (`xdg_toplevel.set_parent`, bleibt darüber); unter X11 ohne Wirkung
    pub transient: bool,
}

/// Inhalt eines Fensters (z. B. ein Formular der Skin-Engine).
pub trait WindowContent {
    /// Fenstertitel (für Fensterverwaltung und Taskleiste; das Fenster ist randlos).
    fn title(&self) -> String;
    /// Anfangsgröße in Pixeln.
    fn initial_size(&self) -> (u32, u32);
    /// Mindestgröße in Pixeln.
    fn min_size(&self) -> (u32, u32);
    /// Höchstgröße je Richtung (`None` = unbegrenzt).
    fn max_size(&self) -> (Option<u32>, Option<u32>);
    /// Layout für `size` und Zeichnen; `None`, wenn kein Bildpuffer dieser Größe möglich ist.
    fn render(&mut self, size: (u32, u32)) -> Option<Surface>;
    /// Takt für [`WindowContent::tick`] (z. B. 100 ms für Zeitanzeigen); `None` = kein Takt,
    /// das Fenster wartet nur auf Ereignisse.
    fn tick_interval(&self) -> Option<Duration> {
        None
    }
    /// Wird im Takt aufgerufen. `true` = der Inhalt hat sich geändert, neu zeichnen (mit neuem
    /// Layout); `false` = nichts tun.
    fn tick(&mut self) -> bool {
        false
    }
    /// Mausereignis (Testversion T3); Vorgabe: keine Reaktion.
    fn pointer(&mut self, _event: PointerEvent) -> Reaction {
        Reaction::default()
    }
    /// Dateien oder Ordner wurden auf das Fenster gezogen (Testversion T5); Vorgabe: keine
    /// Reaktion.
    fn dropped(&mut self, _paths: Vec<std::path::PathBuf>) -> Reaction {
        Reaction::default()
    }
    /// Wie [`WindowContent::dropped`], mit der Lage im Fenster, an der abgelegt wurde (X2;
    /// soweit die Fensterverwaltung sie meldet). Vorgabe: [`WindowContent::dropped`].
    fn dropped_at(&mut self, paths: Vec<std::path::PathBuf>, _at: (i32, i32)) -> Reaction {
        self.dropped(paths)
    }
    /// BUG-142 (Antwort 578): Größe des Hauptfensters (logisch), wie das Fenstersystem sie
    /// bestätigt – beim Öffnen, bei jedem Größenereignis (X11 `ConfigureNotify`, Wayland
    /// `configure`) und wenn eine Anforderung sofort gilt. Die Größe beim Zeichnen
    /// ([`WindowContent::render`]) ist mindestens die Mindestgröße und kann größer sein als
    /// das Fenster; sie taugt daher nicht als Bestätigung.
    fn surface_resized(&mut self, _size: (u32, u32)) {}
    /// Im Takt aufgerufen: Aufträge von außen (Desktop, zweite Instanz; U1). Ausgewertet
    /// werden `redraw`, `raise`, `minimize` und `close`.
    fn external(&mut self) -> Reaction {
        Reaction::default()
    }
    /// Taste gedrückt (U2); ausgewertet wie bei [`WindowContent::external`].
    fn key(&mut self, _key: Key) -> Reaction {
        Reaction::default()
    }
    /// Das Hauptfenster nimmt gerade Text an (Eingabefeld mit Fokus, V4): Tasten des Haupt-
    /// und der übrigen Fenster ohne eigene Tastatur gehen dann mit dem eingegebenen Text an
    /// [`WindowContent::text_key`], auch Escape.
    fn wants_text(&self) -> bool {
        false
    }
    /// Taste mit eingegebenem Text (ohne Steuerzeichen), solange
    /// [`WindowContent::wants_text`] gilt; Vorgabe: wie [`WindowContent::key`].
    fn text_key(&mut self, k: Option<Key>, _text: Option<&str>) -> Reaction {
        k.map_or_else(Reaction::default, |k| self.key(k))
    }
    /// Umschalt/Strg geändert (U2).
    fn modifiers(&mut self, _m: KeyModifiers) {}
    /// Fenster hat den Tastaturfokus bekommen bzw. verloren (U2); ausgewertet wie bei
    /// [`WindowContent::external`].
    fn focus_changed(&mut self, _focused: bool) -> Reaction {
        Reaction::default()
    }
    /// Offene Menüfenster (U3), das unterste zuerst; nach jedem Ereignis abgefragt.
    fn popups(&mut self, _env: &PopupEnv) -> Vec<PopupSpec> {
        Vec::new()
    }
    /// Bild von Menüfenster `i` (Größe wie in [`PopupSpec::size`]).
    fn render_popup(&mut self, _i: usize) -> Option<Surface> {
        None
    }
    /// Mausereignis in Menüfenster `i` (Koordinaten relativ zu ihm); ausgewertet wie bei
    /// [`WindowContent::external`].
    fn popup_pointer(&mut self, _i: usize, _event: PointerEvent) -> Reaction {
        Reaction::default()
    }
    /// Das Programm hat den Fokus verloren, während Menüs offen sind: alle schließen.
    fn popups_dismissed(&mut self) -> Reaction {
        Reaction::default()
    }
    /// Antwort 437: Panik im Oberflächen-Thread – vor dem Beenden sichern, was zu sichern ist
    /// (Playlists, Einstellungen; atomar). Der Zustand kann unvollständig sein; eine Panik
    /// hierin wird abgefangen. Vorgabe: nichts.
    fn emergency_save(&mut self) {}
    /// Weitere offene Fenster (U5); nach jedem Ereignis abgefragt.
    fn extra_windows(&mut self, _env: &PopupEnv) -> Vec<ExtraSpec> {
        Vec::new()
    }
    /// Bild des weiteren Fensters `key` in der Größe `size`.
    fn render_extra(&mut self, _key: u64, _size: (u32, u32)) -> Option<Surface> {
        None
    }
    /// BUG-096: Lässt sich das weitere Fenster `key` per Strg+Ziehen an das Hauptfenster
    /// andocken (abgelöste Playlist)? Dann startet Strg+Ziehen an seiner Griffzone bzw. einer
    /// Fläche, die das Fenster verschiebt, unter Wayland ein internes Ziehen und Ablegen; unter
    /// X11 wird das Fenster verschoben und beim Loslassen über dem Hauptfenster angedockt.
    fn dock_drag_source(&self, _key: u64) -> bool {
        false
    }
    /// BUG-096: Das weitere Fenster `key` wurde per Strg+Ziehen über dem Hauptfenster
    /// losgelassen.
    fn dock_dropped(&mut self, _key: u64) -> Reaction {
        Reaction::default()
    }
    /// Mausereignis im weiteren Fenster `key` (Koordinaten relativ zu ihm). `start_drag` und
    /// `move_by` verschieben dieses Fenster, `redraw` das Hauptfenster, `close` beendet.
    fn extra_pointer(&mut self, _key: u64, _event: PointerEvent) -> Reaction {
        Reaction::default()
    }
    /// Das weitere Fenster `key` bearbeitet Tasten selbst (Texteingabe, V2): alle Tasten
    /// gehen dann an [`WindowContent::extra_key`].
    fn extra_wants_keys(&self, _key: u64) -> bool {
        false
    }
    /// Taste im weiteren Fenster `key` (V2) mit dem eingegebenen Text (ohne Steuerzeichen);
    /// Vorgabe: wie [`WindowContent::key`].
    fn extra_key(&mut self, _key: u64, k: Option<Key>, _text: Option<&str>) -> Reaction {
        k.map_or_else(Reaction::default, |k| self.key(k))
    }
    /// Die Fensterverwaltung will das weitere Fenster `key` schließen.
    fn extra_closed(&mut self, _key: u64) -> Reaction {
        Reaction::default()
    }
    /// Lage (Inhalt oben links, Bildschirm) des weiteren Fensters `key` (nach dem Öffnen und
    /// Verschieben, soweit abfragbar).
    fn extra_moved(&mut self, _key: u64, _pos: (i32, i32)) {}
    /// Ein weiteres Fenster hat den Fokus bekommen bzw. verloren (V3).
    fn extra_focus(&mut self, _key: u64, _focused: bool) -> Reaction {
        Reaction::default()
    }
    /// Braucht der Inhalt die Lage des Mauszeigers in [`PopupEnv::pointer`] (V3)?
    fn wants_screen_pointer(&self) -> bool {
        false
    }
    /// Griffzone bei (`x`, `y`) des Hauptfensters (`None`) bzw. des weiteren Fensters `key`
    /// (U6); `None` = Ereignis an den Inhalt.
    fn edge_hit(&self, _key: Option<u64>, _x: i32, _y: i32) -> Option<EdgeHit> {
        None
    }
    /// BUG-090: Mauszeiger, den der Inhalt bei (`x`, `y`) des Haupt- bzw. weiteren Fensters
    /// wünscht (außerhalb der Griffzonen), z. B. an einer Spaltengrenze.
    fn cursor_hint(&self, _key: Option<u64>, _x: i32, _y: i32) -> Option<CursorHint> {
        None
    }
    /// Durchsichtiger Rand des Haupt- bzw. weiteren Fensters (Einrasten, U6).
    fn visible_insets(&self, _key: Option<u64>) -> Insets {
        Insets::default()
    }
    /// Lage des Hauptfensters (nach dem Öffnen und Verschieben, soweit abfragbar; U6).
    fn moved(&mut self, _pos: (i32, i32)) {}
    /// BUG-137: Hauptfenster maximiert bzw. normal (nach jeder Größenänderung gemeldet).
    fn window_state(&mut self, _maximized: bool) {}
    /// Wunschlage des Hauptfensters beim Öffnen (U6; unter Wayland ohne Wirkung).
    fn initial_position(&self) -> Option<(i32, i32)> {
        None
    }
    /// Die Fensterverwaltung will das Hauptfenster schließen (V1); Vorgabe: beenden.
    /// Ausgewertet wie bei [`WindowContent::external`] (z. B. `visible: Some(false)` =
    /// verstecken statt beenden).
    fn close_requested(&mut self) -> Reaction {
        Reaction {
            close: true,
            ..Reaction::default()
        }
    }
}

/// BUG-090: Mauszeiger, den der Inhalt wünschen kann ([`WindowContent::cursor_hint`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorHint {
    /// Breite ziehen (↔), z. B. an einer Spaltengrenze
    ColResize,
    /// Höhe ziehen (↕)
    RowResize,
}

/// Mauszeiger über einer Griffzone.
fn cursor_for(hit: Option<EdgeHit>) -> CursorIcon {
    match hit {
        Some(EdgeHit::Resize(Edge::South)) => CursorIcon::SResize,
        Some(EdgeHit::Resize(Edge::East)) => CursorIcon::EResize,
        Some(EdgeHit::Resize(Edge::West)) => CursorIcon::WResize,
        Some(EdgeHit::Resize(Edge::SouthEast)) => CursorIcon::SeResize,
        Some(EdgeHit::Resize(Edge::SouthWest)) => CursorIcon::SwResize,
        _ => CursorIcon::Default,
    }
}

fn resize_direction(e: Edge) -> ResizeDirection {
    match e {
        Edge::South => ResizeDirection::South,
        Edge::East => ResizeDirection::East,
        Edge::West => ResizeDirection::West,
        Edge::SouthEast => ResizeDirection::SouthEast,
        Edge::SouthWest => ResizeDirection::SouthWest,
    }
}

/// D1 (`ui-scaling.md` §4): Der Inhalt sieht nur logische Pixel (Gerätepixel / s), auch für
/// Bildschirmlagen.
pub use crate::{pointer_to_logical, to_logical};

fn pct() -> u16 {
    crate::ui_scale_pct()
}

/// Lage und Größe eines Fensters in logischen Pixeln.
trait Logical {
    fn lpos(&self) -> Result<PhysicalPosition<i32>, winit::error::RequestError>;
    fn lsize(&self) -> PhysicalSize<u32>;
}

impl<T: Window + ?Sized> Logical for T {
    fn lpos(&self) -> Result<PhysicalPosition<i32>, winit::error::RequestError> {
        let p = self.outer_position()?;
        let k = pct();
        Ok(PhysicalPosition::new(
            to_logical(p.x, k),
            to_logical(p.y, k),
        ))
    }
    fn lsize(&self) -> PhysicalSize<u32> {
        let s = self.surface_size();
        let k = pct();
        let f = |v: u32| (to_logical(v.min(i32::MAX as u32) as i32, k).max(1)) as u32;
        PhysicalSize::new(f(s.width), f(s.height))
    }
}

/// Lage und Größe eines Bildschirms (logisch).
fn monitor_rect(m: &MonitorHandle) -> Option<(i32, i32, u32, u32)> {
    let p = m.position()?;
    let s = m.current_video_mode()?.size();
    let k = pct();
    let f = |v: u32| (to_logical(v.min(i32::MAX as u32) as i32, k).max(1)) as u32;
    Some((
        to_logical(p.x, k),
        to_logical(p.y, k),
        f(s.width.max(1)),
        f(s.height.max(1)),
    ))
}

/// Bildschirm, auf dem das Fenster liegt.
fn screen_of(w: &dyn Window) -> Option<Rect> {
    let (x, y, sw, sh) = monitor_rect(&w.current_monitor()?)?;
    Some(Rect::new(x, y, sw as i32, sh as i32))
}

/// Lage des Inhalts (oben links, Bildschirm), soweit abfragbar (nicht unter Wayland).
fn content_pos(w: &dyn Window) -> Option<(i32, i32)> {
    let p = w.outer_position().ok()?;
    let s = w.surface_position();
    let k = pct();
    Some((to_logical(p.x + s.x, k), to_logical(p.y + s.y, k)))
}

/// Lage (logisch) für winit (Gerätepixel).
fn at(x: i32, y: i32) -> winit::dpi::Position {
    let k = pct();
    PhysicalPosition::new(crate::scale_edge(x, k), crate::scale_edge(y, k)).into()
}

/// Größe (logisch) für winit (Gerätepixel, höchstens [`MAX_WINDOW_SIDE`]).
/// BUG-099: Logische Größe eines Fensters vor einer Änderung des Systemfaktors `old_f` →
/// `new_f`: winit schlägt die Größe des Compositors mal neuem Faktor vor; vorher war es die
/// mal altem Faktor, geteilt durch die eigene Skalierung.
fn logical_before(
    writer: &winit::event::SurfaceSizeWriter,
    old_f: f64,
    new_f: f64,
) -> Option<(u32, u32)> {
    let s = writer.surface_size().ok()?;
    Some(logical_from((s.width, s.height), old_f, new_f, pct()))
}

/// Rechnung zu [`logical_before`]: vorgeschlagene Gerätegröße `suggested` beim Wechsel
/// `old_f` → `new_f`, eigene Skalierung `pct`.
pub fn logical_from(suggested: (u32, u32), old_f: f64, new_f: f64, pct: u16) -> (u32, u32) {
    let k = if new_f > 0.0 && old_f > 0.0 {
        old_f / new_f
    } else {
        1.0
    };
    let f = |v: u32| {
        let d = (f64::from(v) * k).round().min(f64::from(i32::MAX)) as i32;
        to_logical(d, pct).max(1) as u32
    };
    (f(suggested.0), f(suggested.1))
}

fn sized(w: u32, h: u32) -> winit::dpi::Size {
    let (w, h) = crate::scale_size((w, h), pct());
    PhysicalSize::new(w.min(MAX_WINDOW_SIDE), h.min(MAX_WINDOW_SIDE)).into()
}

/// Positioner für ein angebundenes Fenster: Rechteck `rect` relativ zum Elternfenster
/// (Breite/Höhe 0 = Punkt), Seite `side`; am Bildschirmrand umklappen, sonst hineinschieben.
pub fn positioner(rect: (i32, i32, u32, u32), side: AnchorSide) -> WindowPositioner {
    let (mut x, mut y, w, h) = rect;
    // Punkt: Rechteck 1 × 1 so, dass die Ankerkante auf dem Punkt liegt
    if w == 0 && side != AnchorSide::Below {
        x -= 1;
    }
    if h == 0 && side != AnchorSide::Right {
        y -= 1;
    }
    let (anchor, gravity) = match side {
        AnchorSide::Below => (WindowAnchor::BottomLeft, WindowGravity::BottomRight),
        AnchorSide::Right => (WindowAnchor::TopRight, WindowGravity::BottomRight),
        AnchorSide::BelowRight => (WindowAnchor::BottomRight, WindowGravity::BottomRight),
    };
    WindowPositioner::new(
        anchor,
        (at(x, y), sized(w.max(1), h.max(1))),
        at(0, 0),
        gravity,
        WindowConstraintAdjustment::FLIP_X
            | WindowConstraintAdjustment::FLIP_Y
            | WindowConstraintAdjustment::SLIDE_X
            | WindowConstraintAdjustment::SLIDE_Y,
    )
}

/// Plattform-Merkmale: Anwendungskennung (U1: Wayland `app_id`, X11 `WM_CLASS`), unter X11
/// für Menüs `override_redirect` mit Fenstertyp `_NET_WM_WINDOW_TYPE_POPUP_MENU`.
fn platform_attrs(wayland: bool, x11_menu: bool) -> Box<dyn PlatformWindowAttributes> {
    if wayland {
        use winit::platform::wayland::WindowAttributesWayland;
        Box::new(
            WindowAttributesWayland::default()
                .with_name(crate::icon::app_id(), crate::icon::instance()),
        )
    } else {
        use winit::platform::x11::{WindowAttributesX11, WindowType as X11Type};
        let a = WindowAttributesX11::default()
            .with_name(crate::icon::app_id(), crate::icon::instance());
        Box::new(if x11_menu {
            a.with_override_redirect(true)
                .with_x11_window_type(vec![X11Type::PopupMenu])
        } else {
            a
        })
    }
}

/// Unter Wayland angebundenes Fenster als `xdg_popup` an `parent`: `rect` relativ zu dessen
/// Inhalt. `grab` = Tastatur und Klicks außerhalb an das Popup (Menüs).
fn as_popup(
    attrs: WindowAttributes,
    parent: &dyn Window,
    rect: (i32, i32, u32, u32),
    side: AnchorSide,
    grab: bool,
) -> WindowAttributes {
    crate::wl_parent::with_parent(attrs, parent)
        .with_window_type(WindowType::Popup)
        .with_positioner(positioner(rect, side))
        .with_active(grab)
}

/// D0b (BUG-072): Fensteraktionen einer Antwort, die dem Fenster gelten, aus dem sie kommt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct WindowOps {
    minimize: bool,
    maximize: bool,
}

/// Minimieren/Maximieren aus der Antwort eines weiteren Fensters lösen: Sie wirken auf dieses
/// Fenster, nicht auf das Hauptfenster; der Rest der Antwort bleibt.
fn split_window_ops(r: Reaction) -> (WindowOps, Reaction) {
    (
        WindowOps {
            minimize: r.minimize,
            maximize: r.maximize,
        },
        Reaction {
            minimize: false,
            maximize: false,
            ..r
        },
    )
}

/// Mauslage in ganzen logischen Pixeln (D1).
fn pixel(p: PhysicalPosition<f64>) -> (i32, i32) {
    pointer_to_logical(p.x, p.y, pct())
}

/// Maustaste aus winit (Berührung zählt als linke Taste).
fn button_of(b: winit::event::ButtonSource) -> Option<PointerButton> {
    use winit::event::MouseButton as M;
    match b.mouse_button()? {
        M::Left => Some(PointerButton::Left),
        M::Right => Some(PointerButton::Right),
        M::Middle => Some(PointerButton::Middle),
        _ => None,
    }
}

/// Pfade aus einer URI-Liste (`file://…`, Prozentkodierung); andere Schemata entfallen.
pub fn paths_from_uris(uris: &[String]) -> Vec<std::path::PathBuf> {
    use std::os::unix::ffi::OsStringExt;
    uris.iter()
        .filter_map(|u| {
            let rest = u.trim().strip_prefix("file://")?;
            // Rechnername (leer oder localhost) bis zum ersten `/`
            let path = &rest[rest.find('/')?..];
            let b = path.as_bytes();
            let hex = |c: Option<&u8>| c.and_then(|&c| (c as char).to_digit(16));
            let mut out = Vec::with_capacity(b.len());
            let mut k = 0;
            while k < b.len() {
                match (b[k], hex(b.get(k + 1)), hex(b.get(k + 2))) {
                    (b'%', Some(h), Some(l)) => {
                        out.push((h * 16 + l) as u8);
                        k += 3;
                    }
                    (c, _, _) => {
                        out.push(c);
                        k += 1;
                    }
                }
            }
            Some(std::path::PathBuf::from(std::ffi::OsString::from_vec(out)))
        })
        .collect()
}

/// Taste aus winit (nur die für U2 benutzten).
fn key_of(k: &winit::keyboard::Key) -> Option<Key> {
    use winit::keyboard::{Key as K, NamedKey as N};
    Some(match k {
        K::Named(N::ArrowUp) => Key::Up,
        K::Named(N::ArrowDown) => Key::Down,
        K::Named(N::PageUp) => Key::PageUp,
        K::Named(N::PageDown) => Key::PageDown,
        K::Named(N::Home) => Key::Home,
        K::Named(N::End) => Key::End,
        K::Named(N::Enter) => Key::Enter,
        K::Named(N::Delete) => Key::Delete,
        K::Named(N::ArrowLeft) => Key::Left,
        K::Named(N::ArrowRight) => Key::Right,
        K::Named(N::Insert) => Key::Insert,
        K::Named(N::F2) => Key::F2,
        K::Named(N::F4) => Key::F4,
        K::Named(N::Backspace) => Key::Backspace,
        K::Named(N::Tab) => Key::Tab,
        K::Character(s) if s.as_str() == " " => Key::Space,
        K::Character(s) => {
            let mut c = s.chars();
            match (c.next(), c.next()) {
                (Some(ch), None) => Key::Char(ch.to_ascii_lowercase()),
                _ => return None,
            }
        }
        _ => return None,
    })
}

/// Größe auf Mindest- und Höchstgröße begrenzen.
pub fn clamp_size(
    size: (u32, u32),
    min: (u32, u32),
    max: (Option<u32>, Option<u32>),
) -> (u32, u32) {
    let one = |v: u32, lo: u32, hi: Option<u32>| {
        let v = hi.map_or(v, |h| v.min(h.max(lo)));
        v.max(lo).max(1)
    };
    (one(size.0, min.0, max.0), one(size.1, min.1, max.1))
}

/// BUG-109: Größe, die ein Fenster fester Größe (Mindest- = Höchstgröße) erneut erbitten
/// soll, wenn es logisch `actual` groß ist; `None` bei passender Größe (±1 px Rundung) oder
/// veränderbarem Fenster.
pub fn fixed_size_mismatch(spec: &ExtraSpec, actual: (u32, u32)) -> Option<(u32, u32)> {
    let fixed = spec.max_size == (Some(spec.min_size.0), Some(spec.min_size.1))
        && spec.min_size.0 > 0
        && spec.min_size.1 > 0;
    let off = actual.0.abs_diff(spec.min_size.0) > 1 || actual.1.abs_diff(spec.min_size.1) > 1;
    (fixed && off).then_some(spec.min_size)
}

/// Größte Fensterseite, die an winit geht; steht auch für „unbegrenzt“. Wayland überträgt
/// Größen als `i32` (negative Werte sind ein Protokollfehler, BUG-010), X11 als 32-Bit-Werte;
/// 16384 liegt weit über jedem Bildschirm und unter allen Grenzen.
pub const MAX_WINDOW_SIDE: u32 = 16_384;

/// Größen, die beim Öffnen an winit gehen (reine Funktion, testbar ohne Fenster).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowLimits {
    /// Anfangsgröße (innen).
    pub inner: (u32, u32),
    /// Mindestgröße (je Seite ≥ 1).
    pub min: (u32, u32),
    /// Höchstgröße; `None`, wenn keine Seite begrenzt ist. Eine freie Seite erhält
    /// [`MAX_WINDOW_SIDE`].
    pub max: Option<(u32, u32)>,
}

/// Anfangs-, Mindest- und Höchstgröße für winit: alle Seiten in 1 ..= [`MAX_WINDOW_SIDE`],
/// Mindestgröße ≤ Höchstgröße, Anfangsgröße dazwischen.
pub fn window_limits(
    initial: (u32, u32),
    min: (u32, u32),
    max: (Option<u32>, Option<u32>),
) -> WindowLimits {
    let cap = |v: u32| v.clamp(1, MAX_WINDOW_SIDE);
    let min = (cap(min.0), cap(min.1));
    let hi = |m: Option<u32>, lo: u32| m.map_or(MAX_WINDOW_SIDE, |m| cap(m).max(lo));
    let max_side = (hi(max.0, min.0), hi(max.1, min.1));
    let inner = (
        cap(initial.0).clamp(min.0, max_side.0),
        cap(initial.1).clamp(min.1, max_side.1),
    );
    WindowLimits {
        inner,
        min,
        max: (max.0.is_some() || max.1.is_some()).then_some(max_side),
    }
}

/// Rahmen für ein Fenster der Größe `window`: der Rahmen des Inhalts oben links, der Rest
/// durchsichtig (0), falls das Fenster größer ist als der Inhalt; sonst abgeschnitten.
pub fn fit_frame(frame: &[u32], size: (u32, u32), window: (u32, u32)) -> Vec<u32> {
    if size == window {
        return frame.to_vec();
    }
    let (w, h) = (window.0 as usize, window.1 as usize);
    let (fw, fh) = (size.0 as usize, size.1 as usize);
    let mut out = vec![0u32; w * h];
    let cw = w.min(fw);
    for y in 0..h.min(fh) {
        out[y * w..y * w + cw].copy_from_slice(&frame[y * fw..y * fw + cw]);
    }
    out
}

/// Fertiges Bild des Hauptfensters: logische Größe, Gerätegröße, Pixel (D1).
type Frame = ((u32, u32), (u32, u32), Vec<u32>);

/// Fehler der Fensterschicht.
#[derive(Debug)]
pub struct WindowError(pub String);

impl std::fmt::Display for WindowError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for WindowError {}

fn err(what: &str, e: impl std::fmt::Display) -> WindowError {
    WindowError(format!("{what}: {e}"))
}

struct Open {
    window: Rc<dyn Window>,
    surface: softbuffer::Surface<Rc<dyn Window>, Rc<dyn Window>>,
    /// Letzter Rahmen: Layoutgröße und Pixel.
    /// Bild: logische Größe, Gerätegröße, Pixel
    frame: Option<Frame>,
    /// Letzte Mausposition im Fenster.
    cursor: (i32, i32),
    /// Letzter Druck der linken Taste (Zeit, Lage) für Doppelklicks.
    last_press: Option<(Instant, (i32, i32))>,
    /// Letzte Lage beim Ziehen von Dateien über das Fenster (X2: Ablegen auf Registerkarten).
    drag_pos: Option<(i32, i32)>,
}

/// Ein offenes Menüfenster.
struct PopupWin {
    window: Rc<dyn Window>,
    surface: softbuffer::Surface<Rc<dyn Window>, Rc<dyn Window>>,
    spec: PopupSpec,
    cursor: (i32, i32),
}

/// Wartezeit ohne Fokus, bis Menüs schließen (Fokuswechsel zwischen eigenen Fenstern kommt als
/// Paar Verlust/Gewinn).
const FOCUS_GRACE: Duration = Duration::from_millis(200);

/// Zeiger in Bildschirmkoordinaten über eine eigene X11-Verbindung (nur zum Verschieben).
struct RootPointer {
    conn: x11rb::rust_connection::RustConnection,
    root: u32,
    /// Die Fensterverwaltung bietet `_NET_WM_MOVERESIZE` an (Größe ändern über sie, U6).
    wm_moveresize: bool,
    /// Die Fensterverwaltung bietet `_NET_ACTIVE_WINDOW` an (Fokus über sie, F6b).
    wm_active: bool,
}

impl RootPointer {
    fn connect() -> Option<Self> {
        use x11rb::connection::Connection;
        std::env::var_os("DISPLAY")?;
        let (conn, screen) = x11rb::rust_connection::RustConnection::connect(None).ok()?;
        let root = conn.setup().roots.get(screen)?.root;
        let wm_moveresize = wm_supports(&conn, root, b"_NET_WM_MOVERESIZE");
        let wm_active = wm_supports(&conn, root, b"_NET_ACTIVE_WINDOW");
        Some(RootPointer {
            conn,
            root,
            wm_moveresize,
            wm_active,
        })
    }

    /// Tastaturfokus ohne Fensterverwaltung selbst setzen (F6b): `focus_window` geht unter
    /// X11 über `_NET_ACTIVE_WINDOW`, das ohne Fensterverwaltung niemand ausführt.
    fn focus(&self, window: &dyn Window) -> bool {
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        use x11rb::connection::Connection;
        use x11rb::protocol::xproto::{ConnectionExt, InputFocus};
        if self.wm_active {
            return false;
        }
        let id = match window.window_handle().map(|h| h.as_raw()) {
            Ok(RawWindowHandle::Xlib(h)) => u32::try_from(h.window).ok(),
            Ok(RawWindowHandle::Xcb(h)) => Some(h.window.get()),
            _ => None,
        };
        if let Some(id) = id {
            let _ = self
                .conn
                .set_input_focus(InputFocus::PARENT, id, x11rb::CURRENT_TIME);
            let _ = self.conn.flush();
        }
        id.is_some()
    }

    fn position(&self) -> Option<(i32, i32)> {
        use x11rb::protocol::xproto::ConnectionExt;
        let r = self.conn.query_pointer(self.root).ok()?.reply().ok()?;
        let k = pct();
        Some((
            to_logical(i32::from(r.root_x), k),
            to_logical(i32::from(r.root_y), k),
        ))
    }
}

/// Steht `atom` in `_NET_SUPPORTED` der Wurzel?
fn wm_supports(conn: &x11rb::rust_connection::RustConnection, root: u32, atom: &[u8]) -> bool {
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt};
    let get = |name: &[u8]| {
        conn.intern_atom(true, name)
            .ok()
            .and_then(|c| c.reply().ok())
            .map(|r| r.atom)
            .filter(|&a| a != 0)
    };
    let (Some(supported), Some(want)) = (get(b"_NET_SUPPORTED"), get(atom)) else {
        return false;
    };
    conn.get_property(false, root, supported, AtomEnum::ATOM, 0, 4096)
        .ok()
        .and_then(|c| c.reply().ok())
        .and_then(|r| r.value32().map(|mut v| v.any(|a| a == want)))
        .unwrap_or(false)
}

/// Laufendes Verschieben: Fensterlage und Zeiger (Bildschirm) beim Druck; `target` = weiteres
/// Fenster (Schlüssel), sonst das Hauptfenster. Mit `followers` (eingerastete Fenster, die
/// mitgehen, mit ihrer Lage beim Druck), `others` (sichtbare Rechtecke der übrigen Fenster) und
/// dem eigenen Rand und der Größe zum Einrasten (U6).
struct Drag {
    window: (i32, i32),
    pointer: (i32, i32),
    target: Option<u64>,
    followers: Vec<(u64, (i32, i32))>,
    others: Vec<Rect>,
    insets: Insets,
    size: (u32, u32),
    screen: Option<Rect>,
}

/// Laufende Größenänderung ohne Fensterverwaltung (X11, U6): Lage, Größe und Zeiger beim Druck.
struct ResizeOp {
    target: Option<u64>,
    edge: Edge,
    pointer: (i32, i32),
    pos: (i32, i32),
    size: (u32, u32),
}

/// Ein offenes weiteres Fenster (U5).
struct ExtraWin {
    window: Rc<dyn Window>,
    surface: softbuffer::Surface<Rc<dyn Window>, Rc<dyn Window>>,
    spec: ExtraSpec,
    cursor: (i32, i32),
    last_press: Option<(Instant, (i32, i32))>,
    /// Tastaturfokus noch zu setzen (F6b): Unter X11 ohne Fensterverwaltung setzt ihn das
    /// Programm nach dem ersten Bild (dann ist das Fenster abgebildet) selbst.
    focus_pending: bool,
    /// Fokus selbst gesetzt (ohne Fensterverwaltung): beim Schließen geht er ans Hauptfenster
    /// zurück, sonst fiele er an die Wurzel und Tasten gingen verloren (F6b).
    self_focused: bool,
    /// BUG-099: Skalierungsfaktor des Systems für dieses Fenster (winit), zuletzt gesehen
    factor: f64,
}

struct App<C: WindowContent> {
    content: C,
    /// Nächster Aufruf von `tick`.
    next_tick: Option<Instant>,
    open: Option<Open>,
    error: Option<WindowError>,
    /// X11-Verbindung für den Zeiger; `None` = noch nicht versucht, `Some(None)` = keine.
    root_pointer: Option<Option<RootPointer>>,
    drag: Option<Drag>,
    /// Offene Menüfenster (U3).
    popups: Vec<PopupWin>,
    /// Eigene Fenster mit Fokus.
    focused: HashSet<WindowId>,
    /// Zeitpunkt, seit dem keins der eigenen Fenster den Fokus hat (nach einem Verlust).
    focus_lost: Option<Instant>,
    /// Weitere Fenster (U5).
    extras: Vec<ExtraWin>,
    /// Laufende Größenänderung (U6).
    resize: Option<ResizeOp>,
    /// Gesetzte Mauszeiger je Fenster (U6).
    cursors: Vec<(Option<u64>, CursorIcon)>,
    /// Alle Fenster versteckt (Infobereich, V1).
    hidden: bool,
    /// Ereignisschleife unter Wayland (Menüs als `xdg_popup`, V6).
    wayland: bool,
    /// Panik im Oberflächen-Thread (Antwort 437): keine Ereignisse mehr.
    panicked: bool,
    /// D1: Faktor des Systems für das Hauptfenster (winit `scale_factor`), soweit bekannt.
    system_scale: Option<f64>,
    /// BUG-096: gedrückte Zusatztasten (für Strg+Ziehen)
    mods: KeyModifiers,
    /// BUG-096 (Wayland): Strg+Ziehen an diesem Fenster angefordert, Ziehen startet gleich
    dnd_pending: Option<u64>,
    /// BUG-096 (Wayland): laufendes eigenes Ziehen (Kennmarke, Fenster)
    own_dnd: Option<(String, u64)>,
    /// BUG-096 (Wayland): das eigene Ziehen wurde über dem Hauptfenster losgelassen, die
    /// Kennmarke ist angefordert
    own_fetch: bool,
    /// BUG-096 (X11): Strg+Ziehen des Fensters läuft, beim Loslassen über dem Hauptfenster
    /// andocken
    dock_drag: Option<u64>,
}

/// BUG-096: Präfix der Kennmarke des internen Ziehens (Inhalt `text/plain`; ein eigener
/// MIME-Typ lässt sich mit winit 0.31 nicht anbieten, Rückfrage 538).
pub const DOCK_DND_PREFIX: &str = "x-jamplayer-dock:";

impl<C: WindowContent> App<C> {
    /// Fenster `t` (`None` = Hauptfenster).
    fn win_of(&self, t: Option<u64>) -> Option<Rc<dyn Window>> {
        match t {
            None => self.open.as_ref().map(|o| o.window.clone()),
            Some(k) => self
                .extras
                .iter()
                .find(|e| e.spec.key == k)
                .map(|e| e.window.clone()),
        }
    }

    /// Sichtbares Rechteck (Bildschirm) des Fensters `t`, soweit die Lage abfragbar ist.
    fn visible_rect(&self, t: Option<u64>) -> Option<Rect> {
        let w = self.win_of(t)?;
        let p = w.lpos().ok()?;
        let s = w.lsize();
        Some(
            self.content
                .visible_insets(t)
                .visible((p.x, p.y), (s.width, s.height)),
        )
    }

    /// Mindest- und Höchstgröße des Fensters `t`.
    fn limits_of(&self, t: Option<u64>) -> ((u32, u32), (Option<u32>, Option<u32>)) {
        match t {
            None => (self.content.min_size(), self.content.max_size()),
            Some(k) => self
                .extras
                .iter()
                .find(|e| e.spec.key == k)
                .map_or(((1, 1), (None, None)), |e| {
                    (e.spec.min_size, e.spec.max_size)
                }),
        }
    }

    /// Verschieben des Fensters `t` mit der Maus beginnen (X11: selbst, mit Einrasten und
    /// eingerasteten Fenstern; sonst über die Fensterverwaltung).
    fn begin_drag(&mut self, target: Option<u64>) {
        self.drag = None;
        self.dock_drag = None;
        // BUG-096: Strg+Ziehen an einem andockbaren Fenster
        if let Some(k) = target.filter(|&k| self.mods.ctrl && self.content.dock_drag_source(k)) {
            if self.wayland {
                self.dnd_pending = Some(k);
                return;
            }
            self.dock_drag = Some(k);
        }
        let Some(w) = self.win_of(target) else {
            return;
        };
        let p = match w.lpos() {
            Ok(p) => p,
            // Fensterlage nicht abfragbar (Wayland): Fensterverwaltung zieht
            Err(_) => {
                let _ = w.drag_window();
                return;
            }
        };
        let rp = self.root_pointer.get_or_insert_with(RootPointer::connect);
        let Some(pointer) = rp.as_ref().and_then(RootPointer::position) else {
            return;
        };
        let mut keys: Vec<Option<u64>> = vec![None];
        keys.extend(self.extras.iter().map(|e| Some(e.spec.key)));
        // ohne abfragbare Lage: weit weg (gehört zu keiner Gruppe)
        let far = Rect::new(-1_000_000, -1_000_000, 1, 1);
        let rects: Vec<Option<Rect>> = keys.iter().map(|&k| self.visible_rect(k)).collect();
        let plain: Vec<Rect> = rects.iter().map(|r| r.unwrap_or(far)).collect();
        let me = keys.iter().position(|&k| k == target).unwrap_or(0);
        let group: Vec<usize> = if target.is_none() {
            dock::group(&plain, me)
        } else {
            Vec::new()
        };
        let followers = group
            .iter()
            .filter_map(|&j| {
                let k = keys[j]?;
                let p = self.win_of(Some(k))?.lpos().ok()?;
                Some((k, (p.x, p.y)))
            })
            .collect();
        let others = (0..keys.len())
            .filter(|&j| j != me && !group.contains(&j))
            .filter_map(|j| rects[j])
            .collect();
        let s = w.lsize();
        self.drag = Some(Drag {
            window: (p.x, p.y),
            pointer,
            target,
            followers,
            others,
            insets: self.content.visible_insets(target),
            size: (s.width, s.height),
            screen: screen_of(&*w),
        });
    }

    /// Verschieben unter X11: Lage beim Druck + Zeigerstrecke, eingerastet; eingerastete
    /// Fenster gehen um denselben Betrag mit.
    fn follow_drag(&mut self) {
        let Some(d) = self.drag.as_ref() else {
            return;
        };
        let Some((x, y)) = self
            .root_pointer
            .as_ref()
            .and_then(Option::as_ref)
            .and_then(RootPointer::position)
        else {
            return;
        };
        let (mut wx, mut wy) = (d.window.0 + x - d.pointer.0, d.window.1 + y - d.pointer.1);
        let (sx, sy) = dock::snap_delta(
            d.insets.visible((wx, wy), d.size),
            &d.others,
            d.screen,
            dock::SNAP,
        );
        wx += sx;
        wy += sy;
        let (dx, dy) = (wx - d.window.0, wy - d.window.1);
        let moves: Vec<(Option<u64>, (i32, i32))> = std::iter::once((d.target, (wx, wy)))
            .chain(
                d.followers
                    .iter()
                    .map(|&(k, p)| (Some(k), (p.0 + dx, p.1 + dy))),
            )
            .collect();
        for (t, pos) in moves {
            if let Some(w) = self.win_of(t) {
                w.set_outer_position(at(pos.0, pos.1));
                // winit sendet das Verschieben erst beim nächsten Leeren der Verbindung; die
                // Abfrage danach leert sie.
                let _ = w.outer_position();
            }
            match t {
                None => self.content.moved(pos),
                Some(k) => self.content.extra_moved(k, pos),
            }
        }
    }

    /// Größe ändern beginnen: ohne Fensterverwaltung mit `_NET_WM_MOVERESIZE` selbst (X11),
    /// sonst über `drag_resize_window`.
    fn begin_resize(&mut self, target: Option<u64>, edge: Edge) {
        self.resize = None;
        self.drag = None;
        let Some(w) = self.win_of(target) else {
            return;
        };
        let rp = self.root_pointer.get_or_insert_with(RootPointer::connect);
        let own = rp.as_ref().filter(|r| !r.wm_moveresize);
        match (own.and_then(RootPointer::position), w.lpos()) {
            (Some(pointer), Ok(p)) => {
                let s = w.lsize();
                self.resize = Some(ResizeOp {
                    target,
                    edge,
                    pointer,
                    pos: (p.x, p.y),
                    size: (s.width, s.height),
                });
            }
            _ => {
                let _ = w.drag_resize_window(resize_direction(edge));
            }
        }
    }

    /// Größenänderung ohne Fensterverwaltung: Größe (und links die Lage) folgt der Maus.
    fn follow_resize(&mut self) {
        let Some(op) = self.resize.as_ref() else {
            return;
        };
        let Some((x, y)) = self
            .root_pointer
            .as_ref()
            .and_then(Option::as_ref)
            .and_then(RootPointer::position)
        else {
            return;
        };
        let (min, max) = self.limits_of(op.target);
        let max = (
            max.0
                .map(|m| m.min(MAX_WINDOW_SIDE))
                .or(Some(MAX_WINDOW_SIDE)),
            max.1
                .map(|m| m.min(MAX_WINDOW_SIDE))
                .or(Some(MAX_WINDOW_SIDE)),
        );
        let (pos, size) = dock::resized(
            op.edge,
            op.pos,
            op.size,
            (x - op.pointer.0, y - op.pointer.1),
            min,
            max,
        );
        let target = op.target;
        let Some(w) = self.win_of(target) else {
            return;
        };
        let cur = w.lsize();
        if (cur.width, cur.height) != size {
            let _ = w.request_surface_size(sized(size.0, size.1));
            w.request_redraw();
        }
        if w.lpos().is_ok_and(|p| (p.x, p.y) != pos) {
            w.set_outer_position(at(pos.0, pos.1));
            let _ = w.outer_position();
            match target {
                None => self.content.moved(pos),
                Some(k) => self.content.extra_moved(k, pos),
            }
        }
    }

    /// Mauszeiger über der Griffzone setzen (nur ohne laufendes Ziehen).
    fn update_cursor(&mut self, t: Option<u64>, x: i32, y: i32) {
        if self.drag.is_some() || self.resize.is_some() {
            return;
        }
        let icon = match self.content.edge_hit(t, x, y) {
            None => match self.content.cursor_hint(t, x, y) {
                Some(CursorHint::ColResize) => CursorIcon::ColResize,
                Some(CursorHint::RowResize) => CursorIcon::RowResize,
                None => CursorIcon::Default,
            },
            hit => cursor_for(hit),
        };
        let k = self.cursors.iter().position(|(w, _)| *w == t);
        if k.is_some_and(|k| self.cursors[k].1 == icon)
            || (k.is_none() && icon == CursorIcon::Default)
        {
            return;
        }
        if let Some(w) = self.win_of(t) {
            w.set_cursor(icon.into());
        }
        match k {
            Some(k) => self.cursors[k].1 = icon,
            None => self.cursors.push((t, icon)),
        }
    }

    /// Druck mit der linken Taste am Fensterrand abfangen; `true` = verbraucht.
    fn edge_press(&mut self, t: Option<u64>, event: PointerEvent) -> bool {
        let PointerEvent::Pressed(x, y, PointerButton::Left) = event else {
            return false;
        };
        match self.content.edge_hit(t, x, y) {
            Some(EdgeHit::Resize(e)) => self.begin_resize(t, e),
            Some(EdgeHit::Move) => self.begin_drag(t),
            None => return false,
        }
        true
    }

    /// Lage des Hauptfensters und Bildschirm für die Menüs.
    fn popup_env(&mut self) -> PopupEnv {
        let Some(o) = self.open.as_ref() else {
            return PopupEnv {
                origin: (0, 0),
                screen: (0, 0, MAX_WINDOW_SIDE, MAX_WINDOW_SIDE),
                positions: false,
                pointer: None,
            };
        };
        let origin = content_pos(&*o.window).unwrap_or((0, 0));
        let positions = !self.wayland && o.window.lpos().is_ok();
        let unlimited = (0, 0, MAX_WINDOW_SIDE, MAX_WINDOW_SIDE);
        // Wayland: Lagen relativ zum Elternfenster, der Compositor hält Popups am Bildschirm
        let screen = if positions {
            o.window
                .current_monitor()
                .and_then(|m| monitor_rect(&m))
                .unwrap_or(unlimited)
        } else {
            unlimited
        };
        let pointer = if positions && self.content.wants_screen_pointer() {
            self.root_pointer
                .get_or_insert_with(RootPointer::connect)
                .as_ref()
                .and_then(RootPointer::position)
        } else {
            None
        };
        PopupEnv {
            origin,
            screen,
            positions,
            pointer,
        }
    }

    /// Menüfenster `i` öffnen. Unter Wayland ein `xdg_popup` mit Grab: das erste am Eltern-
    /// fenster aus [`Anchor::parent`], Untermenüs am Menü davor (Rechteck relativ zu dessen Lage).
    fn open_popup(
        &self,
        el: &dyn ActiveEventLoop,
        i: usize,
        spec: PopupSpec,
    ) -> Result<PopupWin, WindowError> {
        let mut attrs = WindowAttributes::default()
            .with_title("Menü (jamplayer)")
            .with_decorations(false)
            .with_resizable(false)
            .with_active(false)
            .with_position(at(spec.pos.0, spec.pos.1))
            .with_surface_size(sized(spec.size.0.max(1), spec.size.1.max(1)))
            .with_platform_attributes(platform_attrs(self.wayland, true));
        if self.wayland {
            let (x, y, w, h) = spec.anchor.rect;
            let (parent, rect) = match i.checked_sub(1).and_then(|k| self.popups.get(k)) {
                Some(p) => (p.window.clone(), (x - p.spec.pos.0, y - p.spec.pos.1, w, h)),
                None => (
                    self.win_of(spec.anchor.parent)
                        .ok_or_else(|| WindowError("Menüfenster ohne Elternfenster".into()))?,
                    spec.anchor.rect,
                ),
            };
            attrs = as_popup(attrs, &*parent, rect, spec.anchor.side, true);
        }
        let window: Rc<dyn Window> =
            Rc::from(el.create_window(attrs).map_err(|e| err("Menüfenster", e))?);
        let context = softbuffer::Context::new(window.clone()).map_err(|e| err("softbuffer", e))?;
        let surface =
            softbuffer::Surface::new(&context, window.clone()).map_err(|e| err("softbuffer", e))?;
        window.request_redraw();
        Ok(PopupWin {
            window,
            surface,
            spec,
            cursor: (0, 0),
        })
    }

    /// Menüfenster an die Liste des Inhalts angleichen: schließen, neu öffnen (geänderte Lage
    /// oder Größe), neu zeichnen (geänderter Bildzähler).
    fn sync_popups(&mut self, el: &dyn ActiveEventLoop) {
        if self.open.is_none() {
            return;
        }
        let env = self.popup_env();
        let specs = self.content.popups(&env);
        if specs.is_empty() {
            self.focus_lost = None;
        }
        for (i, s) in specs.iter().enumerate() {
            match self.popups.get_mut(i) {
                Some(p)
                    if p.spec.pos == s.pos
                        && p.spec.size == s.size
                        && (!self.wayland || p.spec.anchor == s.anchor) =>
                {
                    if p.spec.generation != s.generation {
                        p.spec.generation = s.generation;
                        p.window.request_redraw();
                    }
                }
                _ => {
                    self.close_popups_from(i);
                    match self.open_popup(el, i, *s) {
                        Ok(p) => self.popups.push(p),
                        Err(e) => {
                            eprintln!("Warnung: {e}");
                            break;
                        }
                    }
                }
            }
        }
        self.close_popups_from(specs.len());
    }

    /// Menüfenster ab `i` schließen, das oberste zuerst (Wayland: Kind vor Elternfenster).
    fn close_popups_from(&mut self, i: usize) {
        while self.popups.len() > i {
            self.popups.pop();
        }
    }

    fn draw_popup(&mut self, i: usize) -> Result<(), WindowError> {
        let Some(surface) = self.content.render_popup(i) else {
            return Ok(());
        };
        let Some(p) = self.popups.get_mut(i) else {
            return Ok(());
        };
        let surface = surface.into_device(pct());
        let size = (surface.width(), surface.height());
        let ws = p.window.surface_size();
        let window = (ws.width.max(1), ws.height.max(1));
        let (Some(nw), Some(nh)) = (NonZeroU32::new(window.0), NonZeroU32::new(window.1)) else {
            return Ok(());
        };
        p.surface.resize(nw, nh).map_err(|e| err("softbuffer", e))?;
        let mut buffer = p.surface.buffer_mut().map_err(|e| err("softbuffer", e))?;
        buffer.copy_from_slice(&fit_frame(&surface.to_frame(), size, window));
        buffer.present().map_err(|e| err("softbuffer", e))?;
        Ok(())
    }

    /// Ereignis eines Menüfensters.
    fn popup_event(&mut self, el: &dyn ActiveEventLoop, i: usize, event: WindowEvent) {
        let ev = match event {
            WindowEvent::RedrawRequested => {
                if let Err(e) = self.draw_popup(i) {
                    eprintln!("Warnung: {e}");
                }
                return;
            }
            // vom Compositor geschlossen (Wayland: Klick außerhalb, `popup_done`)
            WindowEvent::CloseRequested | WindowEvent::Destroyed => {
                let r = self.content.popups_dismissed();
                self.simple_reaction(el, r);
                return;
            }
            WindowEvent::PointerMoved { position, .. }
            | WindowEvent::PointerEntered { position, .. } => {
                let p = pixel(position);
                self.popups[i].cursor = p;
                PointerEvent::Moved(p.0, p.1)
            }
            WindowEvent::PointerLeft { .. } => PointerEvent::Left,
            WindowEvent::PointerButton {
                state,
                button,
                position,
                ..
            } => {
                let Some(b) = button_of(button) else {
                    return;
                };
                self.popups[i].cursor = pixel(position);
                let (x, y) = self.popups[i].cursor;
                match state {
                    ElementState::Pressed => PointerEvent::Pressed(x, y, b),
                    ElementState::Released => PointerEvent::Released(x, y, b),
                }
            }
            // nachgereichte Tasten beim Fokuswechsel (X11) nicht noch einmal auswerten
            WindowEvent::KeyboardInput {
                event,
                is_synthetic,
                ..
            } => {
                if !is_synthetic {
                    self.keyboard(el, &event);
                }
                return;
            }
            WindowEvent::ModifiersChanged(m) => {
                self.modifiers_changed(m);
                return;
            }
            _ => return,
        };
        let r = self.content.popup_pointer(i, ev);
        self.simple_reaction(el, r);
    }

    /// Taste aus einem beliebigen eigenen Fenster.
    fn keyboard(&mut self, el: &dyn ActiveEventLoop, event: &winit::event::KeyEvent) {
        self.keyboard_from(el, event, None);
    }

    /// Taste aus dem Fenster `from` (`None` = Haupt- oder Menüfenster). Weitere Fenster mit
    /// eigener Tastatur (V2) bekommen alle Tasten mit dem eingegebenen Text.
    fn keyboard_from(
        &mut self,
        el: &dyn ActiveEventLoop,
        event: &winit::event::KeyEvent,
        from: Option<u64>,
    ) {
        if event.state != ElementState::Pressed {
            return;
        }
        let escape =
            event.logical_key == winit::keyboard::Key::Named(winit::keyboard::NamedKey::Escape);
        let key = if escape {
            Some(Key::Escape)
        } else {
            key_of(&event.logical_key)
        };
        let text = event
            .text
            .as_ref()
            .map(|t| t.as_str())
            .filter(|t| !t.is_empty() && !t.chars().any(char::is_control));
        if let Some(k) = from.filter(|&k| self.content.extra_wants_keys(k)) {
            let r = self.content.extra_key(k, key, text);
            self.simple_reaction(el, r);
            return;
        }
        // Eingabefeld des Hauptfensters mit Fokus (V4): Text und Escape dorthin
        if self.content.wants_text() && self.drag.is_none() {
            let r = self.content.text_key(key, text);
            self.simple_reaction(el, r);
            return;
        }
        if event.logical_key == winit::keyboard::Key::Named(winit::keyboard::NamedKey::Escape) {
            self.drag = None;
            self.pointer(el, PointerEvent::Cancel);
        } else if let Some(k) = key_of(&event.logical_key) {
            let r = self.content.key(k);
            self.simple_reaction(el, r);
        }
    }

    fn modifiers_changed(&mut self, m: winit::event::Modifiers) {
        let s = m.state();
        self.mods = KeyModifiers {
            shift: s.shift_key(),
            ctrl: s.control_key(),
            alt: s.alt_key(),
        };
        self.content.modifiers(self.mods);
    }

    /// BUG-096 (Wayland): angefordertes Strg+Ziehen starten – internes Ziehen und Ablegen mit
    /// einer Kennmarke (`text/plain`), Aktion „verschieben“, Programmbild als Ziehbild.
    fn start_dock_dnd(&mut self, el: &dyn ActiveEventLoop) {
        use winit::data_transfer::{DataTransferSendBuilder, TypeHint};
        use winit::event_loop::{DndAction, DragIcon};
        let Some(k) = self.dnd_pending.take() else {
            return;
        };
        let Some(w) = self.win_of(Some(k)) else {
            return;
        };
        static SERIAL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = SERIAL.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos());
        let token = format!("{DOCK_DND_PREFIX}{}:{k}:{n}:{nanos}", std::process::id());
        let data = DataTransferSendBuilder::new(token.clone())
            .with_type(TypeHint::Plaintext, |t: &String, _| Some(t.clone()))
            .build();
        let icon = crate::icon::drag_icon().map(|icon| DragIcon {
            icon,
            offset_x: -16,
            offset_y: -16,
        });
        match el.start_drag(w.id(), data, &[DndAction::Move], icon) {
            Ok(_) => self.own_dnd = Some((token, k)),
            Err(e) => eprintln!("Warnung: Ziehen zum Andocken nicht möglich ({e})"),
        }
    }

    /// BUG-096 (X11): Endet ein Strg+Ziehen des Fensters `key` mit dem Zeiger über dem
    /// Hauptfenster, dockt es an. `true`, wenn angedockt wurde.
    fn finish_dock_drag(&mut self, el: &dyn ActiveEventLoop, key: u64) -> bool {
        if self.dock_drag != Some(key) {
            return false;
        }
        self.dock_drag = None;
        let pointer = self
            .root_pointer
            .as_ref()
            .and_then(Option::as_ref)
            .and_then(RootPointer::position);
        let over = match (pointer, self.visible_rect(None)) {
            (Some((x, y)), Some(r)) => r.contains(x, y),
            _ => false,
        };
        if !over {
            return false;
        }
        self.drag = None;
        let r = self.content.dock_dropped(key);
        self.simple_reaction(el, r);
        true
    }
    fn open(&mut self, el: &dyn ActiveEventLoop) -> Result<Open, WindowError> {
        // D1: Faktor vor dem Öffnen – Einstellung, sonst der des Hauptbildschirms
        self.system_scale = el.primary_monitor().map(|m| m.scale_factor());
        crate::set_ui_scale_pct(crate::effective_scale(
            crate::scale_setting(),
            self.system_scale,
        ));
        let l = window_limits(
            self.content.initial_size(),
            self.content.min_size(),
            self.content.max_size(),
        );
        let mut attrs = WindowAttributes::default()
            .with_title(self.content.title())
            .with_decorations(false)
            .with_transparent(true)
            .with_surface_size(sized(l.inner.0, l.inner.1))
            .with_min_surface_size(sized(l.min.0, l.min.1))
            .with_platform_attributes(platform_attrs(self.wayland, false));
        // S12 (BUG-069): Wayland – Fensterbild über `xdg-toplevel-icon-v1` (falls angeboten);
        // die Leiste findet es so auch ohne installierte Desktop-Datei (AppImage)
        if self.wayland {
            attrs = attrs.with_window_icon(crate::icon::window_icon());
        }
        if let Some(hi) = l.max {
            attrs = attrs.with_max_surface_size(sized(hi.0, hi.1));
        }
        if let Some((x, y)) = self.content.initial_position() {
            attrs = attrs.with_position(at(x, y));
        }
        let window: Rc<dyn Window> =
            Rc::from(el.create_window(attrs).map_err(|e| err("Fenster", e))?);
        // Fensterbild unter X11 (`_NET_WM_ICON`); unter Wayland über app_id + Desktop-Datei
        {
            use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
            let id = match window.window_handle().map(|h| h.as_raw()) {
                Ok(RawWindowHandle::Xlib(h)) => u32::try_from(h.window).ok(),
                Ok(RawWindowHandle::Xcb(h)) => Some(h.window.get()),
                _ => None,
            };
            if let Some(id) = id {
                if let Err(e) = crate::icon::set_x11_icon(id) {
                    eprintln!("Warnung: Fensterbild nicht gesetzt ({e})");
                }
            }
        }
        let context = softbuffer::Context::new(window.clone()).map_err(|e| err("softbuffer", e))?;
        let surface =
            softbuffer::Surface::new(&context, window.clone()).map_err(|e| err("softbuffer", e))?;
        Ok(Open {
            window,
            surface,
            frame: None,
            cursor: (0, 0),
            last_press: None,
            drag_pos: None,
        })
    }

    /// Weiteres Fenster öffnen; mit [`ExtraSpec::anchor`] unter Wayland als `xdg_popup` ohne
    /// Grab am Elternfenster.
    fn open_extra(
        &self,
        el: &dyn ActiveEventLoop,
        spec: &ExtraSpec,
    ) -> Result<ExtraWin, WindowError> {
        let mut attrs = WindowAttributes::default()
            .with_title(spec.title.clone())
            .with_decorations(false)
            .with_transparent(true)
            .with_surface_size(sized(spec.size.0.max(1), spec.size.1.max(1)))
            .with_platform_attributes(platform_attrs(self.wayland, false));
        // S12 (BUG-069): auch weitere Fenster (abgedockte Playlist, Dialoge) mit Bild
        if self.wayland && spec.anchor.is_none() {
            attrs = attrs.with_window_icon(crate::icon::window_icon());
        }
        let l = window_limits(spec.size, spec.min_size, spec.max_size);
        let fixed = l.max.is_some_and(|m| m == l.min);
        attrs = attrs
            .with_resizable(!fixed)
            .with_min_surface_size(sized(l.min.0, l.min.1));
        if let Some(hi) = l.max {
            attrs = attrs.with_max_surface_size(sized(hi.0, hi.1));
        }
        if let Some((x, y)) = spec.pos {
            attrs = attrs.with_position(at(x, y));
        }
        if spec.on_top {
            attrs = attrs.with_window_level(WindowLevel::AlwaysOnTop);
        }
        if spec.passive {
            attrs = attrs.with_active(false);
        }
        if let (true, Some(a)) = (self.wayland, spec.anchor) {
            let parent = self
                .win_of(a.parent)
                .ok_or_else(|| WindowError("Fenster ohne Elternfenster".into()))?;
            attrs = as_popup(attrs, &*parent, a.rect, a.side, false);
        } else if self.wayland && spec.transient {
            if let Some(parent) = self.win_of(None) {
                attrs = crate::wl_parent::with_parent(attrs, &*parent);
            }
        }
        let window: Rc<dyn Window> = Rc::from(
            el.create_window(attrs)
                .map_err(|e| err("weiteres Fenster", e))?,
        );
        let context = softbuffer::Context::new(window.clone()).map_err(|e| err("softbuffer", e))?;
        let surface =
            softbuffer::Surface::new(&context, window.clone()).map_err(|e| err("softbuffer", e))?;
        window.request_redraw();
        let factor = window.scale_factor();
        Ok(ExtraWin {
            window,
            surface,
            spec: spec.clone(),
            cursor: (0, 0),
            last_press: None,
            focus_pending: false,
            self_focused: false,
            factor,
        })
    }

    /// Weitere Fenster an die Liste des Inhalts angleichen: öffnen, schließen, Größe und Bild.
    fn sync_extras(&mut self, el: &dyn ActiveEventLoop) {
        if self.open.is_none() {
            return;
        }
        let env = self.popup_env();
        let specs = self.content.extra_windows(&env);
        // Wayland: ein angebundenes Fenster mit neuem Anker öffnet neu (Lage nur beim Öffnen)
        let wayland = self.wayland;
        let mut refocus = false;
        self.extras.retain(|e| {
            let keep = specs
                .iter()
                .any(|s| s.key == e.spec.key && (!wayland || s.anchor == e.spec.anchor));
            refocus |= !keep && e.self_focused;
            keep
        });
        if refocus {
            if let (Some(Some(rp)), Some(o)) = (self.root_pointer.as_ref(), self.open.as_ref()) {
                rp.focus(&*o.window);
            }
        }
        if self
            .drag
            .as_ref()
            .and_then(|d| d.target)
            .is_some_and(|k| !self.extras.iter().any(|e| e.spec.key == k))
        {
            self.drag = None;
        }
        for s in specs {
            match self.extras.iter_mut().find(|e| e.spec.key == s.key) {
                Some(e) => {
                    if e.spec.size != s.size {
                        let _ = e
                            .window
                            .request_surface_size(sized(s.size.0.max(1), s.size.1.max(1)));
                        e.window.request_redraw();
                    }
                    if e.spec.generation != s.generation {
                        e.window.request_redraw();
                    }
                    if e.spec.title != s.title {
                        e.window.set_title(&s.title);
                    }
                    if e.spec.on_top != s.on_top {
                        e.window.set_window_level(if s.on_top {
                            WindowLevel::AlwaysOnTop
                        } else {
                            WindowLevel::Normal
                        });
                    }
                    e.spec = s;
                }
                None => match self.open_extra(el, &s) {
                    Ok(mut e) => {
                        if self.hidden && !s.standalone {
                            e.window.set_visible(false);
                        } else if self.content.extra_wants_keys(s.key) {
                            // Fenster mit Texteingabe (V2) bekommt die Tastatur (nach dem
                            // ersten Bild noch einmal, F6b)
                            e.window.focus_window();
                            e.focus_pending = !s.passive;
                        }
                        if let Some(p) = content_pos(&*e.window) {
                            self.content.extra_moved(s.key, p);
                        }
                        self.extras.push(e);
                    }
                    Err(e) => eprintln!("Warnung: {e}"),
                },
            }
        }
    }

    fn draw_extra(&mut self, i: usize) -> Result<(), WindowError> {
        let key = self.extras[i].spec.key;
        let ls = self.extras[i].window.lsize();
        let ws = self.extras[i].window.surface_size();
        let window = (ws.width.max(1), ws.height.max(1));
        // BUG-109: wie beim Hauptfenster in den Grenzen des Fensters zeichnen – ein Dialog
        // fester Größe bleibt so gezeichnet, wie er Mausereignisse auswertet, auch wenn der
        // Compositor eine andere Größe vorgibt
        let spec = &self.extras[i].spec;
        let size = clamp_size((ls.width, ls.height), spec.min_size, spec.max_size);
        let Some(surface) = self.content.render_extra(key, size) else {
            return Ok(());
        };
        let surface = surface.into_device(pct());
        let e = &mut self.extras[i];
        let size = (surface.width(), surface.height());
        let (Some(nw), Some(nh)) = (NonZeroU32::new(window.0), NonZeroU32::new(window.1)) else {
            return Ok(());
        };
        e.surface.resize(nw, nh).map_err(|e| err("softbuffer", e))?;
        let mut buffer = e.surface.buffer_mut().map_err(|e| err("softbuffer", e))?;
        buffer.copy_from_slice(&fit_frame(&surface.to_frame(), size, window));
        buffer.present().map_err(|e| err("softbuffer", e))?;
        Ok(())
    }

    /// Ereignis eines weiteren Fensters.
    fn extra_event(&mut self, el: &dyn ActiveEventLoop, i: usize, event: WindowEvent) {
        let key = self.extras[i].spec.key;
        let ev = match event {
            WindowEvent::RedrawRequested => {
                if let Err(e) = self.draw_extra(i) {
                    eprintln!("Warnung: {e}");
                }
                if std::mem::take(&mut self.extras[i].focus_pending) && !self.wayland {
                    let rp = self.root_pointer.get_or_insert_with(RootPointer::connect);
                    if let Some(rp) = rp.as_ref() {
                        self.extras[i].self_focused = rp.focus(&*self.extras[i].window);
                    }
                }
                return;
            }
            WindowEvent::CloseRequested => {
                let r = self.content.extra_closed(key);
                self.simple_reaction(el, r);
                return;
            }
            WindowEvent::Moved(_) => {
                if let Some(p) = content_pos(&*self.extras[i].window) {
                    self.content.extra_moved(key, p);
                }
                return;
            }
            WindowEvent::SurfaceResized(_) => {
                // BUG-109: Dialog fester Größe – vom Compositor anders gesetzt (etwa nach
                // einem Auswahldialog): die eigene Größe erneut erbitten
                let e = &self.extras[i];
                let ls = e.window.lsize();
                if let Some(want) = fixed_size_mismatch(&e.spec, (ls.width, ls.height)) {
                    let _ = e.window.request_surface_size(sized(want.0, want.1));
                }
                self.extras[i].window.request_redraw();
                return;
            }
            // BUG-099: neuer Faktor des Systems (Wayland: Fenster auf einer Ausgabe mit
            // Faktor 2) – logische Größe behalten, nicht die des Compositors
            WindowEvent::ScaleFactorChanged {
                scale_factor,
                mut surface_size_writer,
            } => {
                let e = &mut self.extras[i];
                if let Some(l) = logical_before(&surface_size_writer, e.factor, scale_factor) {
                    let lim = window_limits(l, e.spec.min_size, e.spec.max_size);
                    e.window
                        .set_min_surface_size(Some(sized(lim.min.0, lim.min.1)));
                    e.window
                        .set_max_surface_size(lim.max.map(|m| sized(m.0, m.1)));
                    let (w, h) = crate::scale_size(lim.inner, pct());
                    let _ = surface_size_writer.request_surface_size(PhysicalSize::new(
                        w.min(MAX_WINDOW_SIDE),
                        h.min(MAX_WINDOW_SIDE),
                    ));
                }
                e.factor = scale_factor;
                e.window.request_redraw();
                return;
            }
            WindowEvent::PointerMoved { position, .. }
            | WindowEvent::PointerEntered { position, .. } => {
                let p = pixel(position);
                self.extras[i].cursor = p;
                if self.resize.is_some() {
                    self.follow_resize();
                }
                self.update_cursor(Some(key), p.0, p.1);
                PointerEvent::Moved(p.0, p.1)
            }
            WindowEvent::PointerLeft { .. } => PointerEvent::Left,
            WindowEvent::PointerButton {
                state,
                button,
                position,
                ..
            } => {
                let Some(b) = button_of(button) else {
                    return;
                };
                self.extras[i].cursor = pixel(position);
                let (x, y) = self.extras[i].cursor;
                let ev = match state {
                    ElementState::Pressed => PointerEvent::Pressed(x, y, b),
                    ElementState::Released => PointerEvent::Released(x, y, b),
                };
                self.extra_pointer(el, key, ev);
                if let (ElementState::Pressed, PointerButton::Left) = (state, b) {
                    let now = Instant::now();
                    let Some(e) = self.extras.iter_mut().find(|e| e.spec.key == key) else {
                        return;
                    };
                    let double = e.last_press.is_some_and(|(t, (px, py))| {
                        now.duration_since(t) <= Duration::from_millis(500)
                            && (px - x).abs() <= 4
                            && (py - y).abs() <= 4
                    });
                    e.last_press = (!double).then_some((now, (x, y)));
                    if double {
                        self.extra_pointer(el, key, PointerEvent::DoubleClicked(x, y));
                    }
                }
                return;
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let notches = match delta {
                    MouseScrollDelta::LineDelta(_, y) => f64::from(y),
                    MouseScrollDelta::PixelDelta(p) => p.y / 120.0,
                    _ => 0.0,
                };
                if notches == 0.0 {
                    return;
                }
                let (x, y) = self.extras[i].cursor;
                PointerEvent::Wheel(x, y, notches)
            }
            WindowEvent::KeyboardInput {
                event,
                is_synthetic,
                ..
            } => {
                if !is_synthetic {
                    self.keyboard_from(el, &event, Some(key));
                }
                return;
            }
            WindowEvent::ModifiersChanged(m) => {
                self.modifiers_changed(m);
                return;
            }
            // BUG-096: eigenes Ziehen abgebrochen oder anderswo abgelegt (nicht über dem
            // Hauptfenster: dann bleibt keine Kennmarke für spätere Dateien stehen)
            WindowEvent::OutgoingDragCanceled { .. } | WindowEvent::OutgoingDragDropped { .. } => {
                if !self.own_fetch {
                    self.own_dnd = None;
                }
                return;
            }
            WindowEvent::Focused(f) => {
                if f {
                    self.extras[i].focus_pending = false;
                }
                let r = self.content.extra_focus(key, f);
                self.simple_reaction(el, r);
                return;
            }
            _ => return,
        };
        self.extra_pointer(el, key, ev);
    }

    /// Mausereignis an ein weiteres Fenster geben; Ziehen verschiebt dieses Fenster.
    fn extra_pointer(&mut self, el: &dyn ActiveEventLoop, key: u64, event: PointerEvent) {
        if matches!(event, PointerEvent::Released(..)) {
            if self.finish_dock_drag(el, key) {
                return;
            }
            self.drag = None;
            self.resize = None;
            self.dock_drag = None;
        }
        if self.edge_press(Some(key), event) {
            self.start_dock_dnd(el);
            return;
        }
        let r = self.content.extra_pointer(key, event);
        // D0b (BUG-072): Minimieren und Maximieren wirken auf das Fenster des Knopfs
        let (own, r) = split_window_ops(r);
        if let Some(w) = self
            .extras
            .iter()
            .find(|e| e.spec.key == key)
            .map(|e| e.window.clone())
        {
            if own.minimize {
                w.set_minimized(true);
            }
            if own.maximize {
                w.set_maximized(!w.is_maximized());
            }
            if r.start_drag {
                self.begin_drag(Some(key));
                self.start_dock_dnd(el);
            }
            if self.drag.is_some() {
                if r.move_by.is_some() {
                    self.follow_drag();
                }
            } else if let Some((dx, dy)) = r.move_by {
                if let Ok(p) = w.lpos() {
                    w.set_outer_position(at(p.x + dx, p.y + dy));
                    let _ = w.outer_position();
                }
            }
        }
        let r = Reaction {
            start_drag: false,
            move_by: None,
            ..r
        };
        self.simple_reaction(el, r);
        if let Some(k) = r.drag_extra {
            self.begin_drag(Some(k));
        }
    }

    /// Antwort ohne Ziehen umsetzen: neu zeichnen, nach vorn, minimieren, schließen.
    fn simple_reaction(&mut self, el: &dyn ActiveEventLoop, r: Reaction) {
        if let Some(o) = self.open.as_mut() {
            if r.redraw {
                o.frame = None;
                o.window.request_redraw();
            }
            if r.raise {
                o.window.set_minimized(false);
                o.window.focus_window();
            }
            if r.minimize {
                o.window.set_minimized(true);
            }
            if r.maximize {
                o.window.set_maximized(!o.window.is_maximized());
            }
        }
        self.apply_window_changes(r);
        if r.close {
            el.exit();
        }
        self.sync_popups(el);
        self.sync_extras(el);
    }

    /// Vordergrund und Größe (U3).
    fn apply_window_changes(&mut self, r: Reaction) {
        if let Some(v) = r.visible {
            self.set_all_visible(v);
        }
        let Some(o) = self.open.as_mut() else {
            return;
        };
        if let Some(top) = r.on_top {
            o.window.set_window_level(if top {
                WindowLevel::AlwaysOnTop
            } else {
                WindowLevel::Normal
            });
        }
        if let Some(size) = r.resize {
            let l = window_limits(size, self.content.min_size(), self.content.max_size());
            o.window.set_title(&self.content.title());
            o.window.set_min_surface_size(Some(sized(l.min.0, l.min.1)));
            o.window
                .set_max_surface_size(l.max.map(|m| sized(m.0, m.1)));
            // winit: `Some` = sofort übernommen (dann kommt kein Größenereignis)
            if o.window
                .request_surface_size(sized(l.inner.0, l.inner.1))
                .is_some()
            {
                let ls = o.window.lsize();
                self.content.surface_resized((ls.width, ls.height));
            }
            o.frame = None;
            o.window.request_redraw();
        }
    }

    /// Alle eigenen Fenster zeigen bzw. verstecken (V1). Beim Zeigen kommt das Hauptfenster
    /// nach vorn; laufendes Ziehen endet. Wayland kennt kein Verstecken (winit): dort werden
    /// die Fenster minimiert, Zeigen bittet um Aktivierung (Rückfrage 194).
    fn set_all_visible(&mut self, v: bool) {
        self.hidden = !v;
        self.drag = None;
        self.resize = None;
        let wayland = self.wayland;
        for e in self.extras.iter().filter(|e| !e.spec.standalone) {
            e.window.set_visible(v);
            if wayland && !v {
                e.window.set_minimized(true);
            }
        }
        if let Some(o) = self.open.as_mut() {
            o.window.set_visible(v);
            if wayland && !v {
                o.window.set_minimized(true);
            }
            if v {
                o.window.set_minimized(false);
                o.frame = None;
                o.window.request_redraw();
                o.window.focus_window();
            }
        }
    }

    /// Mausereignis an den Inhalt geben und dessen Antwort umsetzen.
    fn pointer(&mut self, el: &dyn ActiveEventLoop, event: PointerEvent) {
        if matches!(event, PointerEvent::Released(..)) {
            self.drag = None;
            self.resize = None;
        }
        if let PointerEvent::Moved(x, y) = event {
            if self.resize.is_some() {
                self.follow_resize();
            }
            self.update_cursor(None, x, y);
        }
        if self.edge_press(None, event) {
            return;
        }
        let r = self.content.pointer(event);
        if r.start_drag {
            self.begin_drag(None);
        }
        if self.drag.is_some() && r.move_by.is_some() {
            self.follow_drag();
        }
        let Some(o) = self.open.as_mut() else {
            return;
        };
        if let (None, Some((dx, dy))) = (self.drag.as_ref(), r.move_by) {
            if let Ok(p) = o.window.lpos() {
                o.window.set_outer_position(at(p.x + dx, p.y + dy));
                let _ = o.window.outer_position();
            }
        }
        if r.minimize {
            o.window.set_minimized(true);
        }
        if r.maximize {
            o.window.set_maximized(!o.window.is_maximized());
        }
        if r.redraw {
            o.frame = None;
            o.window.request_redraw();
        }
        self.apply_window_changes(r);
        if r.close {
            el.exit();
        }
        self.sync_popups(el);
        self.sync_extras(el);
        if let Some(k) = r.drag_extra {
            self.begin_drag(Some(k));
        }
    }

    fn draw(&mut self) -> Result<(), WindowError> {
        let Some(open) = self.open.as_mut() else {
            return Ok(());
        };
        let ls = open.window.lsize();
        let ws = open.window.surface_size();
        let window = (ws.width.max(1), ws.height.max(1));
        let size = clamp_size(
            (ls.width, ls.height),
            self.content.min_size(),
            self.content.max_size(),
        );
        if open.frame.as_ref().map(|(s, _, _)| *s) != Some(size) {
            let surface = self
                .content
                .render(size)
                .ok_or_else(|| WindowError(format!("Größe {}×{} zu groß", size.0, size.1)))?
                .into_device(pct());
            let dev = (surface.width(), surface.height());
            open.frame = Some((size, dev, surface.to_frame()));
        }
        let Some((_, size, frame)) = &open.frame else {
            return Ok(());
        };
        let (Some(nw), Some(nh)) = (NonZeroU32::new(window.0), NonZeroU32::new(window.1)) else {
            return Ok(());
        };
        open.surface
            .resize(nw, nh)
            .map_err(|e| err("softbuffer", e))?;
        let mut buffer = open
            .surface
            .buffer_mut()
            .map_err(|e| err("softbuffer", e))?;
        buffer.copy_from_slice(&fit_frame(frame, *size, window));
        buffer.present().map_err(|e| err("softbuffer", e))?;
        Ok(())
    }
}

impl<C: WindowContent> App<C> {
    /// D1 (`ui-scaling.md` §2.4): Faktor aus Einstellung und System neu bestimmen; bei einer
    /// Änderung alle Fenster auf logische Größe · s bringen. Die linke obere Ecke des
    /// Hauptfensters bleibt; weitere Fenster behalten ihren logischen Abstand zu ihr, so
    /// bleiben angedockte Fenster angedockt. Der Zwischenspeicher leert sich
    /// ([`crate::set_ui_scale_pct`]).
    fn check_scale(&mut self, writer: Option<&mut winit::event::SurfaceSizeWriter>) {
        self.check_scale_keeping(writer, None);
    }

    /// Wie [`App::check_scale`]; `main_l` = logische Größe des Hauptfensters vor einer
    /// Änderung des Systemfaktors (BUG-099). Dann wird das Hauptfenster auch bei gleichem
    /// Prozentwert (erzwungene Skalierung) auf `main_l` · s gebracht: winit behält sonst die
    /// Größe des Compositors, und die logische Größe verdoppelte sich (Wayland, Ausgabe mit
    /// Faktor 2).
    fn check_scale_keeping(
        &mut self,
        writer: Option<&mut winit::event::SurfaceSizeWriter>,
        main_l: Option<(u32, u32)>,
    ) {
        let new = crate::effective_scale(crate::scale_setting(), self.system_scale);
        let old = pct();
        let changed = new != old;
        if !changed && main_l.is_none() {
            return;
        }
        let main = self.open.as_ref().map(|o| {
            (
                main_l.map_or_else(|| o.window.lsize(), |l| PhysicalSize::new(l.0, l.1)),
                o.window.lpos().ok(),
                o.window.outer_position().ok(),
            )
        });
        let extras: Vec<_> = self
            .extras
            .iter()
            .map(|e| (e.window.lsize(), e.window.lpos().ok()))
            .collect();
        if changed {
            crate::set_ui_scale_pct(new);
        }
        self.drag = None;
        self.resize = None;
        let mut main_lpos = None;
        let mut main_dpos = None;
        if let (Some(o), Some((ls, lp, dp))) = (self.open.as_mut(), main) {
            let l = window_limits(
                (ls.width, ls.height),
                self.content.min_size(),
                self.content.max_size(),
            );
            o.window.set_min_surface_size(Some(sized(l.min.0, l.min.1)));
            o.window
                .set_max_surface_size(l.max.map(|m| sized(m.0, m.1)));
            let (w, h) = crate::scale_size(l.inner, new);
            let dev = PhysicalSize::new(w.min(MAX_WINDOW_SIDE), h.min(MAX_WINDOW_SIDE));
            match writer {
                Some(wr) => {
                    let _ = wr.request_surface_size(dev);
                }
                None => {
                    let _ = o.window.request_surface_size(dev.into());
                }
            }
            if let Some(dp) = dp {
                // Ecke bleibt (winit kann beim Umrechnen verschieben)
                o.window.set_outer_position(dp.into());
            }
            o.frame = None;
            o.window.request_redraw();
            main_lpos = lp;
            main_dpos = dp;
        }
        if !changed {
            // nur der Faktor des Hauptfensters: die übrigen melden ihren eigenen
            return;
        }
        let mut moved = Vec::new();
        for (e, (ls, lp)) in self.extras.iter_mut().zip(extras) {
            let l = window_limits((ls.width, ls.height), e.spec.min_size, e.spec.max_size);
            e.window.set_min_surface_size(Some(sized(l.min.0, l.min.1)));
            e.window
                .set_max_surface_size(l.max.map(|m| sized(m.0, m.1)));
            let _ = e.window.request_surface_size(sized(l.inner.0, l.inner.1));
            if let (Some(mp), Some(md), Some(p)) = (main_lpos, main_dpos, lp) {
                let x = md.x + crate::scale_edge(p.x - mp.x, new);
                let y = md.y + crate::scale_edge(p.y - mp.y, new);
                e.window
                    .set_outer_position(PhysicalPosition::new(x, y).into());
                moved.push((e.spec.key, (to_logical(x, new), to_logical(y, new))));
            }
            e.window.request_redraw();
        }
        for p in &self.popups {
            let _ = p
                .window
                .request_surface_size(sized(p.spec.size.0.max(1), p.spec.size.1.max(1)));
            p.window.request_redraw();
        }
        if let Some(md) = main_dpos {
            self.content
                .moved((to_logical(md.x, new), to_logical(md.y, new)));
        }
        for (k, p) in moved {
            self.content.extra_moved(k, p);
        }
    }

    /// Rohe Mausbewegung während des Verschiebens: winit meldet `CursorMoved` nicht, wenn die
    /// Maus relativ zum (mitbewegten) Fenster an derselben Stelle bleibt.
    fn on_device_event(
        &mut self,
        _el: &dyn ActiveEventLoop,
        _id: Option<winit::event::DeviceId>,
        event: winit::event::DeviceEvent,
    ) {
        if let winit::event::DeviceEvent::PointerMotion { .. } = event {
            if self.resize.is_some() {
                self.follow_resize();
            } else if self.drag.is_some() {
                self.follow_drag();
            }
        }
    }

    /// Takt (Testversion T2): nach Ablauf `tick`; bei Änderung den Rahmen verwerfen und neu
    /// zeichnen. Ohne Takt wartet die Schleife nur auf Ereignisse.
    fn on_about_to_wait(&mut self, el: &dyn ActiveEventLoop) {
        // D2: geänderte Einstellung „Skalierung“ übernehmen
        self.check_scale(None);
        // Fokus ganz verloren, während Menüs offen sind: schließen (U3)
        let mut focus_wake = None;
        if let Some(t) = self.focus_lost {
            if !self.focused.is_empty() || self.popups.is_empty() {
                self.focus_lost = None;
            } else if t.elapsed() >= FOCUS_GRACE {
                self.focus_lost = None;
                let r = self.content.popups_dismissed();
                self.simple_reaction(el, r);
            } else {
                focus_wake = Some(t + FOCUS_GRACE);
            }
        }
        let Some(interval) = self.content.tick_interval() else {
            el.set_control_flow(match focus_wake {
                Some(t) => ControlFlow::WaitUntil(t),
                None => ControlFlow::Wait,
            });
            return;
        };
        let now = Instant::now();
        if self.next_tick.is_none_or(|t| now >= t) {
            let r = self.content.external();
            let redraw = self.content.tick() | r.redraw;
            if let Some(o) = self.open.as_mut() {
                if redraw {
                    o.frame = None;
                    o.window.request_redraw();
                }
                if r.raise {
                    o.window.set_minimized(false);
                    o.window.set_visible(true);
                    o.window.focus_window();
                }
                if r.minimize {
                    o.window.set_minimized(true);
                }
                if r.maximize {
                    o.window.set_maximized(!o.window.is_maximized());
                }
            }
            if r.close {
                el.exit();
                return;
            }
            self.apply_window_changes(r);
            self.sync_popups(el);
            self.sync_extras(el);
            self.next_tick = Some(now + interval);
        }
        let wake = match (self.next_tick, focus_wake) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        if let Some(t) = wake {
            el.set_control_flow(ControlFlow::WaitUntil(t));
        }
    }

    fn on_can_create_surfaces(&mut self, el: &dyn ActiveEventLoop) {
        if self.open.is_some() {
            return;
        }
        {
            use winit::platform::wayland::ActiveEventLoopExtWayland;
            self.wayland = el.is_wayland();
        }
        match self.open(el) {
            Ok(o) => {
                o.window.request_redraw();
                // D1: tatsächlicher Faktor des Fensters
                let sf = o.window.scale_factor();
                self.system_scale = Some(sf);
                if let Some(p) = content_pos(&*o.window) {
                    self.content.moved(p);
                }
                let ls = o.window.lsize();
                self.content.surface_resized((ls.width, ls.height));
                self.open = Some(o);
                self.check_scale(None);
                self.sync_extras(el);
            }
            Err(e) => {
                self.error = Some(e);
                el.exit();
            }
        }
    }

    fn on_window_event(&mut self, el: &dyn ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if let WindowEvent::Focused(f) = event {
            if f {
                self.focused.insert(id);
                self.focus_lost = None;
            } else if self.focused.remove(&id) && self.focused.is_empty() {
                self.focus_lost = Some(Instant::now());
            }
        }
        if let Some(i) = self.popups.iter().position(|p| p.window.id() == id) {
            self.popup_event(el, i, event);
            return;
        }
        if let Some(i) = self.extras.iter().position(|e| e.window.id() == id) {
            self.extra_event(el, i, event);
            return;
        }
        if self.open.as_ref().is_some_and(|o| o.window.id() != id) {
            // geschlossenes Menüfenster (Ereignisse nach dem Schließen)
            return;
        }
        match event {
            WindowEvent::CloseRequested => {
                let r = self.content.close_requested();
                self.simple_reaction(el, r);
            }
            WindowEvent::Destroyed => el.exit(),
            WindowEvent::ScaleFactorChanged {
                scale_factor,
                mut surface_size_writer,
            } => {
                // D1 (§2.4): neuer Faktor des Systems (z. B. anderer Bildschirm). BUG-099:
                // logische Größe von vorher (winit behält die des Compositors)
                let old_f = self.system_scale.unwrap_or(scale_factor);
                let main_l = logical_before(&surface_size_writer, old_f, scale_factor)
                    .filter(|_| (old_f - scale_factor).abs() > f64::EPSILON);
                self.system_scale = Some(scale_factor);
                self.check_scale_keeping(Some(&mut surface_size_writer), main_l);
            }
            WindowEvent::SurfaceResized(_) => {
                if let Some(o) = &self.open {
                    o.window.request_redraw();
                    self.content.window_state(o.window.is_maximized());
                    let ls = o.window.lsize();
                    self.content.surface_resized((ls.width, ls.height));
                }
            }
            WindowEvent::Moved(_) => {
                if let Some(p) = self.open.as_ref().and_then(|o| content_pos(&*o.window)) {
                    self.content.moved(p);
                }
            }
            WindowEvent::PointerMoved { position, .. }
            | WindowEvent::PointerEntered { position, .. } => {
                let p = pixel(position);
                if let Some(o) = self.open.as_mut() {
                    o.cursor = p;
                }
                self.pointer(el, PointerEvent::Moved(p.0, p.1));
            }
            WindowEvent::PointerLeft { .. } => self.pointer(el, PointerEvent::Left),
            // Dateien ziehen (T5): annehmen, beim Loslassen die URI-Liste anfordern
            WindowEvent::DragEntered { id, .. } => {
                use winit::event_loop::DndAction;
                let _ = el.set_valid_dnd_actions(id, &[DndAction::Copy, DndAction::Move]);
            }
            WindowEvent::DragPosition { id, position, .. } => {
                use winit::event_loop::DndAction;
                if let Some(o) = self.open.as_mut() {
                    o.drag_pos = Some(pixel(position));
                }
                let _ = el.set_valid_dnd_actions(id, &[DndAction::Copy, DndAction::Move]);
            }
            WindowEvent::DragLeft { .. } => {
                if let Some(o) = self.open.as_mut() {
                    o.drag_pos = None;
                }
            }
            WindowEvent::DragDropped { id, .. } => {
                use winit::data_transfer::TypeHint;
                // BUG-096: eigenes Strg+Ziehen – Kennmarke anfordern und prüfen
                let hint = if self.own_dnd.is_some() {
                    self.own_fetch = true;
                    TypeHint::Plaintext
                } else {
                    TypeHint::UriList
                };
                let _ = el.fetch_data_transfer(id, &hint);
            }
            WindowEvent::DataTransferReceived { value, .. }
                if value.type_().hint() == Some(winit::data_transfer::TypeHint::Plaintext) =>
            {
                // BUG-096: nur die eigene Kennmarke dockt an; fremde Texte werden übergangen
                let text = value.try_as_string().unwrap_or_default();
                let own = self
                    .own_dnd
                    .as_ref()
                    .filter(|(t, _)| *t == text.trim_end_matches(['\r', '\n']))
                    .map(|&(_, k)| k);
                self.own_fetch = false;
                self.own_dnd = None;
                if let Some(k) = own {
                    if let Some(o) = self.open.as_mut() {
                        o.drag_pos = None;
                    }
                    let r = self.content.dock_dropped(k);
                    self.simple_reaction(el, r);
                }
            }
            WindowEvent::DataTransferReceived { value, .. } => {
                let paths = value
                    .try_as_uris()
                    .map(|u| paths_from_uris(&u))
                    .unwrap_or_default();
                if !paths.is_empty() {
                    let at = self.open.as_mut().and_then(|o| o.drag_pos.take());
                    let r = match at {
                        Some(at) => self.content.dropped_at(paths, at),
                        None => self.content.dropped(paths),
                    };
                    if let (true, Some(o)) = (r.redraw, self.open.as_mut()) {
                        o.frame = None;
                        o.window.request_redraw();
                    }
                }
            }
            WindowEvent::ModifiersChanged(m) => self.modifiers_changed(m),
            WindowEvent::Focused(f) => {
                let r = self.content.focus_changed(f);
                self.simple_reaction(el, r);
            }
            // nachgereichte Tasten beim Fokuswechsel (X11): sonst doppelte Eingabe (V2)
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } => self.keyboard(el, &event),
            WindowEvent::PointerButton {
                state,
                button,
                position,
                ..
            } => {
                let Some(b) = button_of(button) else {
                    return;
                };
                if let Some(o) = self.open.as_mut() {
                    o.cursor = pixel(position);
                }
                let (x, y) = self.open.as_ref().map_or((0, 0), |o| o.cursor);
                let ev = match state {
                    ElementState::Pressed => PointerEvent::Pressed(x, y, b),
                    ElementState::Released => PointerEvent::Released(x, y, b),
                };
                self.pointer(el, ev);
                if let (ElementState::Pressed, PointerButton::Left) = (state, b) {
                    let now = Instant::now();
                    let double = self.open.as_ref().and_then(|o| o.last_press).is_some_and(
                        |(t, (px, py))| {
                            now.duration_since(t) <= Duration::from_millis(500)
                                && (px - x).abs() <= 4
                                && (py - y).abs() <= 4
                        },
                    );
                    if let Some(o) = self.open.as_mut() {
                        o.last_press = (!double).then_some((now, (x, y)));
                    }
                    if double {
                        self.pointer(el, PointerEvent::DoubleClicked(x, y));
                    }
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                // Rasten: Zeilen direkt, Pixel je 120 als eine Raste [Festlegung JamPlayer]
                let notches = match delta {
                    MouseScrollDelta::LineDelta(_, y) => f64::from(y),
                    MouseScrollDelta::PixelDelta(p) => p.y / 120.0,
                    _ => 0.0,
                };
                let (x, y) = self.open.as_ref().map_or((0, 0), |o| o.cursor);
                if notches != 0.0 {
                    self.pointer(el, PointerEvent::Wheel(x, y, notches));
                }
            }
            WindowEvent::RedrawRequested => {
                if let Err(e) = self.draw() {
                    self.error = Some(e);
                    el.exit();
                }
            }
            _ => {}
        }
    }
}

/// Text einer Panik (Nachricht als `&str` oder `String`).
fn panic_message(p: &(dyn std::any::Any + Send)) -> String {
    p.downcast_ref::<&str>()
        .map(|s| (*s).to_owned())
        .or_else(|| p.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "unbekannt".to_owned())
}

impl<C: WindowContent> App<C> {
    /// Antwort 437: Ereignis im Oberflächen-Thread ausführen; bei einer Panik den Inhalt
    /// sichern lassen ([`WindowContent::emergency_save`]), die Schleife beenden und
    /// [`run`] mit einem Fehler zurückkehren lassen. Danach werden keine Ereignisse mehr
    /// zugestellt.
    fn guarded(&mut self, el: &dyn ActiveEventLoop, f: impl FnOnce(&mut Self)) {
        if self.catch_panic(f) {
            el.exit();
        }
    }

    /// Kern von [`App::guarded`] ohne Ereignisschleife; `true` nach einer Panik (auch einer
    /// früheren: dann läuft `f` nicht).
    fn catch_panic(&mut self, f: impl FnOnce(&mut Self)) -> bool {
        if self.panicked {
            return true;
        }
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(self)));
        if let Err(p) = r {
            self.panicked = true;
            let msg = panic_message(&*p);
            let saved = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                self.content.emergency_save()
            }));
            let note = if saved.is_ok() {
                "Playlists und Einstellungen gesichert"
            } else {
                "Sichern fehlgeschlagen"
            };
            self.error = Some(WindowError(format!(
                "Absturz im Oberflächen-Thread: {msg} ({note})"
            )));
        }
        self.panicked
    }
}

impl<C: WindowContent> ApplicationHandler for App<C> {
    fn device_event(
        &mut self,
        el: &dyn ActiveEventLoop,
        id: Option<winit::event::DeviceId>,
        event: winit::event::DeviceEvent,
    ) {
        self.guarded(el, |a| a.on_device_event(el, id, event));
    }

    fn about_to_wait(&mut self, el: &dyn ActiveEventLoop) {
        self.guarded(el, |a| a.on_about_to_wait(el));
    }

    fn can_create_surfaces(&mut self, el: &dyn ActiveEventLoop) {
        self.guarded(el, |a| a.on_can_create_surfaces(el));
    }

    fn window_event(&mut self, el: &dyn ActiveEventLoop, id: WindowId, event: WindowEvent) {
        self.guarded(el, |a| a.on_window_event(el, id, event));
    }
}

/// Öffnet ein Fenster für `content` und kehrt zurück, wenn es geschlossen wird.
/// Öffnet das Fenster und läuft bis zum Schließen; liefert den Inhalt zurück (z. B. um die
/// Sitzung zu speichern).
pub fn run<C: WindowContent>(content: C) -> Result<C, WindowError> {
    let event_loop = EventLoop::new().map_err(|e| err("Ereignisschleife", e))?;
    event_loop.set_control_flow(ControlFlow::Wait);
    // Rohe Mausbewegungen auch ohne Fokus (Verschieben ohne Fensterverwaltung)
    event_loop.listen_device_events(winit::event_loop::DeviceEvents::Always);
    let mut app = App {
        content,
        next_tick: None,
        open: None,
        error: None,
        root_pointer: None,
        drag: None,
        popups: Vec::new(),
        focused: HashSet::new(),
        focus_lost: None,
        extras: Vec::new(),
        resize: None,
        cursors: Vec::new(),
        hidden: false,
        wayland: false,
        panicked: false,
        system_scale: None,
        mods: KeyModifiers::default(),
        dnd_pending: None,
        own_dnd: None,
        own_fetch: false,
        dock_drag: None,
    };
    // Bis zum Ende laufen und danach den Inhalt zurückgeben: `run_app_on_demand` mit `&mut`
    let mut event_loop = event_loop;
    event_loop
        .run_on_demand_ext()
        .ok_or_else(|| WindowError("Ereignisschleife: run_on_demand fehlt".into()))?
        .run_app_on_demand(&mut app)
        .map_err(|e| err("Ereignisschleife", e))?;
    match app.error {
        Some(e) => Err(e),
        None => Ok(app.content),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// BUG-109: Dialoge fester Größe zeichnen in ihrer Größe und erbitten sie erneut, wenn der
    /// Compositor sie verändert; veränderbare Fenster folgen.
    #[test]
    fn fixed_dialogs_keep_their_size() {
        let fixed = ExtraSpec {
            size: (580, 450),
            min_size: (580, 450),
            max_size: (Some(580), Some(450)),
            ..ExtraSpec::default()
        };
        assert_eq!(fixed_size_mismatch(&fixed, (580, 450)), None);
        assert_eq!(fixed_size_mismatch(&fixed, (581, 451)), None);
        assert_eq!(fixed_size_mismatch(&fixed, (1160, 900)), Some((580, 450)));
        assert_eq!(fixed_size_mismatch(&fixed, (446, 346)), Some((580, 450)));
        assert_eq!(
            clamp_size((1160, 900), fixed.min_size, fixed.max_size),
            (580, 450)
        );
        let free = ExtraSpec {
            size: (400, 300),
            min_size: (200, 100),
            ..ExtraSpec::default()
        };
        assert_eq!(fixed_size_mismatch(&free, (800, 600)), None);
        assert_eq!(
            clamp_size((800, 600), free.min_size, free.max_size),
            (800, 600)
        );
    }

    /// BUG-099: logische Größe vor einem Wechsel des Systemfaktors (Wayland: Fenster betritt
    /// eine Ausgabe mit Faktor 2; winit schlägt die Größe des Compositors · 2 vor).
    #[test]
    fn logical_size_before_scale_change() {
        // 560 × 450 bei 130 % = 728 × 585 Gerätepixel bei Faktor 1, vorgeschlagen 1456 × 1170
        assert_eq!(logical_from((1456, 1170), 1.0, 2.0, 130), (560, 450));
        // automatisch: Faktor 1 → 2, eigene Skalierung noch 100 %
        assert_eq!(logical_from((1120, 900), 1.0, 2.0, 100), (560, 450));
        // zurück auf Faktor 1 bei 200 %
        assert_eq!(logical_from((560, 450), 2.0, 1.0, 200), (560, 450));
        // gebrochen (1,3) und unbekannt
        assert_eq!(logical_from((946, 761), 1.0, 1.3, 100), (728, 585));
        assert_eq!(logical_from((10, 0), 0.0, 2.0, 100), (10, 1));
    }

    /// D0b (BUG-072): Minimieren/Maximieren aus einem weiteren Fenster gehen an dieses
    /// Fenster; die übrige Antwort (neu zeichnen, Größe, Schließen) bleibt.
    #[test]
    fn extra_window_ops_stay_in_their_window() {
        let r = Reaction {
            maximize: true,
            minimize: true,
            redraw: true,
            resize: Some((10, 20)),
            ..Reaction::default()
        };
        let (own, rest) = split_window_ops(r);
        assert!(own.maximize && own.minimize);
        assert!(!rest.maximize && !rest.minimize);
        assert!(rest.redraw);
        assert_eq!(rest.resize, Some((10, 20)));
        let (own, _) = split_window_ops(Reaction::default());
        assert_eq!(own, WindowOps::default());
    }

    /// Antwort 437: Panik in einem Ereignis → Sichern, Fehler, keine weiteren Ereignisse.
    #[test]
    fn panic_in_event_saves_and_stops() {
        struct Content {
            saved: u32,
            events: u32,
        }
        impl WindowContent for Content {
            fn title(&self) -> String {
                String::new()
            }
            fn initial_size(&self) -> (u32, u32) {
                (1, 1)
            }
            fn min_size(&self) -> (u32, u32) {
                (1, 1)
            }
            fn max_size(&self) -> (Option<u32>, Option<u32>) {
                (None, None)
            }
            fn render(&mut self, _size: (u32, u32)) -> Option<Surface> {
                None
            }
            fn emergency_save(&mut self) {
                self.saved += 1;
            }
        }
        let mut app = App {
            content: Content {
                saved: 0,
                events: 0,
            },
            next_tick: None,
            open: None,
            error: None,
            root_pointer: None,
            drag: None,
            popups: Vec::new(),
            focused: HashSet::new(),
            focus_lost: None,
            extras: Vec::new(),
            resize: None,
            cursors: Vec::new(),
            hidden: false,
            wayland: false,
            panicked: false,
            system_scale: None,
            mods: KeyModifiers::default(),
            dnd_pending: None,
            own_dnd: None,
            own_fetch: false,
            dock_drag: None,
        };
        assert!(!app.catch_panic(|a| a.content.events += 1));
        assert!(app.error.is_none());
        // Ausgabe des Standard-Hooks im Testprotokoll ist erwartet
        assert!(app.catch_panic(|_| panic!("Testpanik")));
        assert_eq!(app.content.saved, 1);
        let e = app.error.as_ref().unwrap().0.clone();
        assert!(e.contains("Testpanik") && e.contains("gesichert"), "{e}");
        assert!(app.catch_panic(|a| a.content.events += 1));
        assert_eq!(app.content.events, 1, "keine Ereignisse mehr");
        assert_eq!(app.content.saved, 1, "einmal gesichert");
    }

    /// BUG-010: Keine Größe an winit über [`MAX_WINDOW_SIDE`] (Wayland: `i32`, u32::MAX wurde
    /// zu −1 → Protokollfehler „width and height must be positive or zero“).
    fn check(l: WindowLimits) {
        let sides = [l.inner, l.min, l.max.unwrap_or((1, 1))];
        for (w, h) in sides {
            assert!((1..=MAX_WINDOW_SIDE).contains(&w), "{l:?}");
            assert!((1..=MAX_WINDOW_SIDE).contains(&h), "{l:?}");
            assert!(i32::try_from(w).is_ok() && i32::try_from(h).is_ok());
        }
        if let Some(m) = l.max {
            assert!(l.min.0 <= m.0 && l.min.1 <= m.1, "{l:?}");
            assert!(l.inner.0 <= m.0 && l.inner.1 <= m.1, "{l:?}");
        }
        assert!(l.min.0 <= l.inner.0 && l.min.1 <= l.inner.1, "{l:?}");
    }

    #[test]
    fn limits_only_width() {
        let l = window_limits((300, 200), (100, 50), (Some(400), None));
        assert_eq!(l.inner, (300, 200));
        assert_eq!(l.min, (100, 50));
        assert_eq!(l.max, Some((400, MAX_WINDOW_SIDE)));
        check(l);
    }

    #[test]
    fn limits_only_height() {
        let l = window_limits((300, 200), (100, 50), (None, Some(150)));
        assert_eq!(l.inner, (300, 150));
        assert_eq!(l.max, Some((MAX_WINDOW_SIDE, 150)));
        check(l);
    }

    #[test]
    fn limits_both() {
        let l = window_limits((300, 200), (100, 50), (Some(250), Some(250)));
        assert_eq!(l.inner, (250, 200));
        assert_eq!(l.max, Some((250, 250)));
        check(l);
    }

    #[test]
    fn limits_none() {
        let l = window_limits((300, 200), (0, 0), (None, None));
        assert_eq!(l.inner, (300, 200));
        assert_eq!(l.min, (1, 1));
        assert_eq!(l.max, None);
        check(l);
    }

    /// V6: Positioner – Punkt als 1 × 1 mit der Ankerkante auf dem Punkt, Seiten, Umklappen
    /// und Verschieben in beiden Richtungen.
    #[test]
    fn positioner_for_sides() {
        let rect = |p: &WindowPositioner| {
            let (pos, size) = p.anchor_rect;
            let pos: PhysicalPosition<i32> = pos.to_physical(1.0);
            let size: PhysicalSize<u32> = size.to_physical(1.0);
            (pos.x, pos.y, size.width, size.height)
        };
        let p = positioner((20, 30, 0, 0), AnchorSide::Below);
        assert_eq!(rect(&p), (20, 29, 1, 1));
        assert_eq!(p.anchor, WindowAnchor::BottomLeft);
        assert_eq!(p.gravity, WindowGravity::BottomRight);
        assert_eq!(
            p.constraint_adjustment.bits(),
            0b1111,
            "flip_x|flip_y|slide_x|slide_y"
        );
        let p = positioner((10, 40, 100, 16), AnchorSide::Right);
        assert_eq!(rect(&p), (10, 40, 100, 16));
        assert_eq!(p.anchor, WindowAnchor::TopRight);
        let p = positioner((5, 6, 0, 0), AnchorSide::Right);
        assert_eq!(rect(&p), (4, 6, 1, 1));
        let p = positioner((38, 82, 24, 36), AnchorSide::BelowRight);
        assert_eq!(rect(&p), (38, 82, 24, 36));
        assert_eq!(p.anchor, WindowAnchor::BottomRight);
        assert_eq!(p.gravity, WindowGravity::BottomRight);
    }

    /// Dateien ziehen: `file://`-URIs mit Prozentkodierung, Rechnername, andere Schemata.
    #[test]
    fn uri_list_to_paths() {
        let uris = [
            "file:///home/a/Musik/Ein%20Lied%20%C3%A4.flac".to_owned(),
            "file://localhost/tmp/x.mp3\r".to_owned(),
            "https://example.org/a.mp3".to_owned(),
            "file:///tmp/100%".to_owned(),
        ];
        let p = paths_from_uris(&uris);
        assert_eq!(
            p,
            vec![
                std::path::PathBuf::from("/home/a/Musik/Ein Lied ä.flac"),
                std::path::PathBuf::from("/tmp/x.mp3"),
                std::path::PathBuf::from("/tmp/100%"),
            ]
        );
    }

    /// Extreme Werte: riesige Mindest-/Anfangsgröße, Höchstgröße kleiner als die Mindestgröße.
    #[test]
    fn limits_extreme() {
        let l = window_limits((u32::MAX, 0), (u32::MAX, 0), (None, Some(u32::MAX)));
        assert_eq!(l.min, (MAX_WINDOW_SIDE, 1));
        assert_eq!(l.max, Some((MAX_WINDOW_SIDE, MAX_WINDOW_SIDE)));
        check(l);
        let l = window_limits((300, 200), (500, 50), (Some(400), None));
        assert_eq!(l.max, Some((500, MAX_WINDOW_SIDE)));
        assert_eq!(l.inner, (500, 200));
        check(l);
    }
}
