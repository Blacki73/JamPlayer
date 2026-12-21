//! `docs/spec/ui-behaviour.md` v0.1 (Testversion T3): Treffertest, Knöpfe (§2.2), Schieberegler
//! (§2.3), Verschieben des Fensters (§1) mit den drei Testfällen der Spec. Alle Daten
//! synthetisch.

use std::sync::{Arc, Mutex};

use jam_render::Surface;
use jam_skin_engine::template::TextValue;
use jam_skin_engine::{
    ActionHandler, ExprValue, Form, MouseButton, MouseLook, PinSource, RestState,
};
use jam_skin_format::image::{
    write_aclimg32, Draw, DrawFlags, ImageFormat, Layout, Orientation, Pixels, SkinImage,
    StretchMode,
};
use jam_skin_format::xml::{write_sxml, Element};
use jam_skin_format::{Resource, ResourceKind, Skin};

const fn px(r: u8, g: u8, b: u8) -> [u8; 4] {
    [b, g, r, 255]
}

/// Einzelbilder des Knopfs: normal, Maus darüber, gedrückt, nicht verfügbar.
const LOOK: [[u8; 4]; 4] = [
    px(255, 0, 0),
    px(0, 160, 0),
    px(0, 0, 255),
    px(128, 128, 128),
];
const GRAY: [u8; 4] = px(100, 100, 100);
const THUMB: [u8; 4] = px(250, 250, 0);

fn prop(name: &str, value: &str) -> Element {
    Element::new("property")
        .attr("name", name)
        .attr("value", value)
}

fn frames(name: &str, fw: u32, fh: u32, n: u32, f: impl Fn(u32) -> [u8; 4]) -> Resource {
    let mut data = Vec::new();
    for _ in 0..fh {
        for x in 0..fw * n {
            data.extend_from_slice(&f(x / fw));
        }
    }
    let img = SkinImage {
        source: ImageFormat::Aclimg32,
        version: 1,
        pixels: Some(Pixels {
            format: Pixels::detect_format(&data),
            width: fw * n,
            height: fh,
            data,
            compressed: true,
        }),
        layout: Some(Layout {
            orientation: Orientation::Horizontal,
            frame_count: n,
            ..Layout::default()
        }),
        draw: Some(Draw {
            flags: DrawFlags(1),
            stretch: StretchMode::Stretch,
        }),
        fram: None,
        ifam: None,
        xdpi: Some(96),
        legacy: None,
        extra_chunks: Vec::new(),
        chunk_order: Vec::new(),
    };
    Resource {
        kind: ResourceKind::Image,
        name: name.into(),
        data: write_aclimg32(&img).unwrap(),
    }
}

fn control(
    class: &str,
    name: &str,
    r: (i32, i32, i32, i32),
    props: Vec<Element>,
    action: (&str, &str),
) -> Element {
    let mut p = Element::new("properties").child(
        Element::new("property")
            .attr("name", "PlaceInfo")
            .attr("anchors", "1,1,0,0")
            .attr("margins", format!("{},{},0,0", r.0, r.1))
            .attr("Size", format!("{},{}", r.2, r.3)),
    );
    p.children.extend(props);
    p = p.child(
        Element::new("property").attr("name", "Bindings").child(
            Element::new("link")
                .attr("Source", action.0)
                .attr("SourcePin", action.1)
                .attr("TargetPin", "Action"),
        ),
    );
    Element::new("control")
        .attr("class", class)
        .attr("name", name)
        .child(p)
}

fn button(name: &str, x: i32, y: i32, action: &str) -> Element {
    control(
        "Button",
        name,
        (x, y, 20, 20),
        vec![prop("Skin", "Btn")],
        (action, "Action"),
    )
}

fn root(name: &str, controls: Vec<Element>, extra: Vec<Element>) -> Element {
    let mut c = Element::new("controls");
    c.children = controls;
    let mut p = Element::new("properties").child(prop("Alignment", "laClient"));
    p.children.extend(extra);
    let mut items = Element::new("items");
    items.children = vec![Element::new("item")
        .attr("class", "LayoutContainer")
        .attr("name", name)
        .child(p)
        .child(c)];
    Element::new("layout").child(items)
}

fn skin(forms: Vec<(&str, Element)>) -> Skin {
    let mut f = Element::new("forms");
    for (name, _) in &forms {
        f = f.child(Element::new("form").attr("name", *name));
    }
    let mut s = Skin::new(None);
    s.resources.push(Resource {
        kind: ResourceKind::Layout,
        name: "Schema".into(),
        data: write_sxml(&Element::new("skin").child(f)).unwrap(),
    });
    for (name, doc) in forms {
        s.resources.push(Resource {
            kind: ResourceKind::Layout,
            name: name.into(),
            data: write_sxml(&doc).unwrap(),
        });
    }
    s.resources
        .push(frames("Btn", 20, 20, 4, |k| LOOK[k as usize]));
    s.resources.push(frames("Track", 4, 10, 1, |_| GRAY));
    s.resources.push(frames("Thumb", 12, 10, 1, |_| THUMB));
    s
}

/// Aktions-Schnittstelle und Quelle in einem: merkt sich Aktionen und Schieberwerte, die
/// Schieberwerte liefert sie als Position zurück (wie ein Player).
#[derive(Debug, Default)]
struct Player {
    actions: Mutex<Vec<String>>,
    sliders: Mutex<Vec<(String, f64)>>,
    rest: RestState,
}

impl Player {
    fn actions(&self) -> Vec<String> {
        self.actions.lock().unwrap().clone()
    }
    fn sliders(&self) -> Vec<(String, f64)> {
        self.sliders.lock().unwrap().clone()
    }
}

impl ActionHandler for Player {
    fn execute(&self, name: &str) -> bool {
        self.actions.lock().unwrap().push(name.to_owned());
        true
    }
    fn set_slider(&self, source: &str, _pin: &str, value: f64) -> bool {
        self.sliders
            .lock()
            .unwrap()
            .push((source.to_owned(), value));
        true
    }
}

impl PinSource for Player {
    fn builtin(&self, source: &str, pin: &str) -> Option<ExprValue> {
        self.rest.builtin(source, pin)
    }
    fn form_pin(&self, form: &str, pin: &str) -> Option<ExprValue> {
        self.rest.form_pin(form, pin)
    }
    fn object_pin(&self, object: &str, class: Option<&str>, pin: &str) -> Option<ExprValue> {
        self.rest.object_pin(object, class, pin)
    }
    fn action_available(&self, source: &str, pin: &str, class: Option<&str>) -> bool {
        self.rest.action_available(source, pin, class)
    }
    fn display_value(&self, source: &str, class: Option<&str>, pin: &str) -> Option<TextValue> {
        self.rest.display_value(source, class, pin)
    }
    fn slider_position(&self, source: &str, pin: &str) -> Option<f64> {
        let last = self
            .sliders
            .lock()
            .unwrap()
            .iter()
            .rev()
            .find(|(s, _)| s == source)
            .map(|(_, v)| *v);
        last.or_else(|| self.rest.slider_position(source, pin))
    }
}

/// Hauptformular 200 × 60: Knopf `Stop` (10, 10), nicht verfügbarer Knopf `Rec` (40, 10),
/// Lautstärkeregler `Vol` (20, 40, 160 × 10, Schieber 12), `SeekBar` `Seek` (100, 10, 80 × 10).
fn main_form() -> (Form, Arc<Player>) {
    let doc = root(
        "Root",
        vec![
            button("Stop", 10, 10, "acPlayerStop"),
            button("Rec", 40, 10, "acPlayerRadioCapture"),
            control(
                "Slider",
                "Vol",
                (20, 40, 160, 10),
                vec![prop("Skin", "Track"), prop("SkinThumb", "Thumb")],
                ("prvVolume", "Action"),
            ),
            control(
                "SeekBar",
                "Seek",
                (100, 10, 80, 10),
                vec![prop("Skin", "Track"), prop("SkinThumb", "Thumb")],
                ("prvPlayerState", "Action"),
            ),
        ],
        vec![],
    );
    let s = skin(vec![("Main", doc)]);
    let mut f = Form::load(&s, "Main").unwrap();
    let p = Arc::new(Player::default());
    f.set_pin_source(p.clone());
    f.set_action_handler(p.clone());
    f.layout((200, 60));
    (f, p)
}

fn pixel(f: &mut Form, x: i32, y: i32) -> [u8; 4] {
    f.layout((200, 60));
    let mut s = Surface::new(200, 60).unwrap();
    f.render(&mut s);
    s.pixel(x, y).unwrap()
}

fn idx(f: &Form, name: &str) -> usize {
    f.nodes()
        .iter()
        .position(|n| n.name.as_deref() == Some(name))
        .unwrap()
}

/// Testfall 1: Einzelbilder des Knopfs, eingefangene Maus, Aktion nur beim Loslassen über
/// dem Knopf.
#[test]
fn button_frames_and_action_on_release() {
    let (mut f, p) = main_form();
    let k = idx(&f, "Stop");
    assert_eq!(pixel(&mut f, 15, 15), LOOK[0]);
    assert!(f.pointer_move(15, 15).redraw);
    assert_eq!(f.nodes()[k].mouse, MouseLook::Hover);
    assert_eq!(pixel(&mut f, 15, 15), LOOK[1]);
    let r = f.pointer_down(15, 15, MouseButton::Left);
    assert!(r.redraw && !r.window_drag_started);
    assert_eq!(pixel(&mut f, 15, 15), LOOK[2]);
    // heraus gezogen: Bild 2 bleibt, das Fenster bewegt sich nicht
    let r = f.pointer_move(120, 30);
    assert_eq!(r.move_window, None);
    assert_eq!(pixel(&mut f, 15, 15), LOOK[2]);
    // außerhalb losgelassen: Bild 0, keine Aktion
    let r = f.pointer_up(120, 30, MouseButton::Left);
    assert!(!r.acted);
    assert_eq!(pixel(&mut f, 15, 15), LOOK[0]);
    assert!(p.actions().is_empty());
    // innerhalb losgelassen: Aktion, Bild 1
    f.pointer_move(15, 15);
    f.pointer_down(15, 15, MouseButton::Left);
    f.pointer_move(120, 30);
    f.pointer_move(16, 16);
    assert_eq!(pixel(&mut f, 15, 15), LOOK[2]);
    let r = f.pointer_up(16, 16, MouseButton::Left);
    assert!(r.acted);
    assert_eq!(p.actions(), ["acPlayerStop"]);
    assert_eq!(pixel(&mut f, 15, 15), LOOK[1]);
    // Maus verlässt das Fenster
    assert!(f.pointer_leave().redraw);
    assert_eq!(pixel(&mut f, 15, 15), LOOK[0]);
    // rechte Taste: keine Aktion
    f.pointer_down(15, 15, MouseButton::Right);
    f.pointer_up(15, 15, MouseButton::Right);
    assert_eq!(p.actions().len(), 1);
}

/// Nicht verfügbare Knöpfe reagieren nicht (Bild 3 bleibt, keine Aktion) und sperren das
/// Verschieben.
#[test]
fn unavailable_button_ignores_mouse() {
    let (mut f, p) = main_form();
    assert_eq!(pixel(&mut f, 45, 15), LOOK[3]);
    f.pointer_move(45, 15);
    assert_eq!(pixel(&mut f, 45, 15), LOOK[3]);
    let r = f.pointer_down(45, 15, MouseButton::Left);
    assert!(!r.window_drag_started);
    assert_eq!(pixel(&mut f, 45, 15), LOOK[3]);
    assert_eq!(f.pointer_move(60, 30).move_window, None);
    f.pointer_up(45, 15, MouseButton::Left);
    assert!(p.actions().is_empty());
}

/// Testfall 2: Regler W 160, tw 12, p 0,8.
#[test]
fn slider_jump_wheel_and_drag() {
    let (mut f, p) = main_form();
    let k = idx(&f, "Vol");
    let left = |f: &Form| f.slider_thumb_rect(k).unwrap().x - 20;
    assert_eq!(left(&f), 118);
    // Klick bei x 40 auf die Bahn: Sprung, Schiebermitte unter der Maus
    f.pointer_down(20 + 40, 45, MouseButton::Left);
    let v = f.slider_position(k);
    assert!((v - 34.0 / 148.0).abs() < 1e-9, "{v}");
    assert!((v - 0.2297).abs() < 1e-4);
    // Lautstärke laufend übernommen
    assert_eq!(p.sliders().len(), 1);
    f.pointer_up(20 + 40, 45, MouseButton::Left);
    assert!((f.slider_position(k) - v).abs() < 1e-9);
    assert!((left(&f) - 34).abs() <= 1, "{}", left(&f));
    // zwei Rasten hoch: +0,04; eine runter: −0,02
    assert!(f.wheel(60, 45, 2.0).acted);
    assert!((f.slider_position(k) - (v + 0.04)).abs() < 1e-9);
    f.wheel(60, 45, -1.0);
    assert!((f.slider_position(k) - (v + 0.02)).abs() < 1e-9);
    // Mausrad außerhalb eines Reglers: nichts
    assert!(!f.wheel(150, 5, 1.0).acted);
    // Druck bei x 40, Zug nach x 120: Schieber links 114
    f.pointer_down(20 + 40, 45, MouseButton::Left);
    f.pointer_move(20 + 120, 45);
    assert_eq!(left(&f), 114);
    // Maus 32 px unterhalb: nur x zählt
    f.pointer_move(20 + 120, 45 + 32);
    assert_eq!(left(&f), 114);
    f.pointer_up(20 + 120, 45 + 32, MouseButton::Left);
    assert_eq!(left(&f), 114);
    let (src, last) = p.sliders().last().cloned().unwrap();
    assert_eq!(src, "prvVolume");
    assert!((last - 114.0 / 148.0).abs() < 1e-9);
}

/// `SeekBar`: Zwischenstand nur anzeigen, Position beim Loslassen übernehmen.
#[test]
fn seekbar_commits_on_release() {
    let (mut f, p) = main_form();
    let k = idx(&f, "Seek");
    assert_eq!(f.slider_position(k), 0.0);
    f.pointer_down(100 + 40, 15, MouseButton::Left);
    f.pointer_move(100 + 50, 15);
    assert!((f.slider_position(k) - 44.0 / 68.0).abs() < 1e-9);
    assert!(p.sliders().is_empty(), "noch nicht übernommen");
    // Schieber zeigt den Zwischenstand
    assert_eq!(pixel(&mut f, 100 + 50, 15), THUMB);
    f.pointer_up(100 + 50, 15, MouseButton::Left);
    let s = p.sliders();
    assert_eq!(s.len(), 1);
    assert_eq!(s[0].0, "prvPlayerState");
    assert!((s[0].1 - 44.0 / 68.0).abs() < 1e-9);
}

/// Testfall 3: Druck auf eine freie Fläche, Zug um (dx, dy) → Fenster um (dx, dy); Druck auf
/// ein Steuerelement → kein Verschieben.
#[test]
fn window_drag_on_free_area() {
    let (mut f, _) = main_form();
    assert_eq!(f.hit_test(150, 30), None);
    // Fensterlage auf dem Bildschirm; die Maus liefert Koordinaten relativ zum Fenster
    let mut win = (340, 180);
    let press = (150, 30);
    let r = f.pointer_down(press.0, press.1, MouseButton::Left);
    assert!(r.window_drag_started);
    let (dx, dy) = (100, 60);
    for step in 1..=10 {
        let screen = (
            340 + press.0 + dx * step / 10,
            180 + press.1 + dy * step / 10,
        );
        let r = f.pointer_move(screen.0 - win.0, screen.1 - win.1);
        if let Some((mx, my)) = r.move_window {
            win = (win.0 + mx, win.1 + my);
        }
    }
    assert_eq!(win, (440, 240));
    f.pointer_up(press.0, press.1, MouseButton::Left);
    // nach dem Loslassen bewegt sich nichts mehr
    assert_eq!(f.pointer_move(10, 50).move_window, None);
    // Druck auf ein Steuerelement (Regler): kein Verschieben
    let r = f.pointer_down(25, 45, MouseButton::Left);
    assert!(!r.window_drag_started);
    assert_eq!(f.pointer_move(80, 20).move_window, None);
    f.pointer_up(80, 20, MouseButton::Left);
}

/// Treffertest über eingebettete Formulare: der Knopf im angedockten Formular wird
/// getroffen, seine Aktion läuft über die Schnittstelle des Hauptformulars.
#[test]
fn hit_test_reaches_docked_forms() {
    let dock = Element::new("item")
        .attr("class", "LayoutDockSite")
        .attr("name", "Dock")
        .child(
            Element::new("properties")
                .child(prop("Alignment", "laClient"))
                .child(
                    Element::new("property")
                        .attr("name", "AllowedForms")
                        .attr("value", "PL")
                        .attr("default", "PL")
                        .child(Element::new("form").attr("name", "PL")),
                ),
        );
    let mut main = root(
        "Root",
        vec![button("Play", 10, 5, "acPlayerPlayPause")],
        vec![],
    );
    // Dock-Bereich als Kind der Wurzel unter einem 30 px hohen Kopf
    let head = Element::new("item")
        .attr("class", "LayoutContainer")
        .attr("name", "Head")
        .child(
            Element::new("properties")
                .child(prop("Alignment", "laTop"))
                .child(prop("SizeMinimal", "0,30")),
        );
    let root_item = &mut main.children[0].children[0];
    root_item
        .children
        .push(Element::new("items").child(head).child(dock));
    let pl = root(
        "PLRoot",
        vec![button("Next", 5, 5, "acPlayerNextTrack")],
        vec![],
    );
    let s = skin(vec![("Main", main), ("PL", pl)]);
    let mut f = Form::load(&s, "Main").unwrap();
    let p = Arc::new(Player::default());
    f.set_pin_source(p.clone());
    f.set_action_handler(p.clone());
    f.layout((100, 80));
    assert_eq!(f.docked_form_names(), ["PL"]);
    // Kopf: Knopf des Hauptformulars
    let t = f.hit_test(15, 10).unwrap();
    assert!(t.forms.is_empty());
    // Playlist ab y 30: Knopf bei (5, 35)
    let t = f.hit_test(10, 40).unwrap();
    assert_eq!(t.forms.len(), 1);
    assert_eq!(f.target_node(&t).unwrap().name.as_deref(), Some("Next"));
    f.pointer_down(10, 40, MouseButton::Left);
    let mut sf = Surface::new(100, 80).unwrap();
    f.render(&mut sf);
    assert_eq!(sf.pixel(10, 40).unwrap(), LOOK[2]);
    assert!(f.pointer_up(10, 40, MouseButton::Left).acted);
    assert_eq!(p.actions(), ["acPlayerNextTrack"]);
    // freie Fläche der Playlist: Fenster ziehen
    assert!(
        f.pointer_down(80, 70, MouseButton::Left)
            .window_drag_started
    );
}

/// `ui-behaviour.md` v0.2: Escape bricht das Ziehen ab (alter Wert wieder übergeben).
#[test]
fn escape_cancels_slider_drag() {
    let (mut f, p) = main_form();
    let k = idx(&f, "Vol");
    f.pointer_down(20 + 40, 45, MouseButton::Left);
    f.pointer_move(20 + 100, 45);
    assert!((f.slider_position(k) - 0.8).abs() > 0.1);
    let r = f.pointer_cancel();
    assert!(r.redraw && r.acted);
    assert!((f.slider_position(k) - 0.8).abs() < 1e-9);
    let (src, v) = p.sliders().last().cloned().unwrap();
    assert_eq!(src, "prvVolume");
    assert!((v - 0.8).abs() < 1e-9);
    // danach keine Bewegung mehr
    let n = p.sliders().len();
    f.pointer_move(20 + 140, 45);
    f.pointer_up(20 + 140, 45, MouseButton::Left);
    assert_eq!(p.sliders().len(), n);
    // SeekBar (nicht laufend): Abbruch übergibt nichts
    f.pointer_down(100 + 40, 15, MouseButton::Left);
    f.pointer_cancel();
    assert_eq!(p.sliders().len(), n);
    assert_eq!(f.slider_position(idx(&f, "Seek")), 0.0);
    // gedrückter Knopf: ohne Aktion zurück auf Bild 0
    f.pointer_move(15, 15);
    f.pointer_down(15, 15, MouseButton::Left);
    f.pointer_cancel();
    assert_eq!(f.nodes()[idx(&f, "Stop")].mouse, MouseLook::Normal);
    f.pointer_up(15, 15, MouseButton::Left);
    assert!(p.actions().is_empty());
}

/// `ui-behaviour.md` v0.2: Rechtsklick setzt einen Regler auf `PositionDefault` (Balance
/// Mitte); ohne festgelegte Vorgabe (Lautstärke) nichts.
#[test]
fn right_click_resets_slider_to_default() {
    let doc = root(
        "Root",
        vec![
            control(
                "Slider",
                "Bal",
                (20, 10, 100, 10),
                vec![prop("Skin", "Track"), prop("SkinThumb", "Thumb")],
                ("prvBalance", "Action"),
            ),
            control(
                "Slider",
                "Vol",
                (20, 30, 100, 10),
                vec![prop("Skin", "Track"), prop("SkinThumb", "Thumb")],
                ("prvVolume", "Action"),
            ),
        ],
        vec![],
    );
    let s = skin(vec![("Main", doc)]);
    let mut f = Form::load(&s, "Main").unwrap();
    let p = Arc::new(Player::default());
    f.set_pin_source(p.clone());
    f.set_action_handler(p.clone());
    f.layout((200, 60));
    let r = f.pointer_down(30, 15, MouseButton::Right);
    assert!(r.acted && !r.window_drag_started);
    assert_eq!(p.sliders(), [("prvBalance".to_owned(), 0.5)]);
    f.pointer_up(30, 15, MouseButton::Right);
    assert!(!f.pointer_down(30, 35, MouseButton::Right).acted);
    assert_eq!(p.sliders().len(), 1);
    // Rechtsklick auf freie Fläche: kein Verschieben
    assert!(
        !f.pointer_down(150, 50, MouseButton::Right)
            .window_drag_started
    );
}

/// Antwort 130 b: Mausrad an der Position 5 s je Raste (`SeekInc=5`), Lautstärke 2 %,
/// Tempo/Geschwindigkeit 1 Einheit, andere 0,02.
#[test]
fn wheel_steps_from_profile() {
    use jam_skin_engine::{PlayStatus, PlaybackState, TrackData};
    let st = PlaybackState {
        status: PlayStatus::Paused,
        position_ms: 5_000,
        track: Some(TrackData {
            duration_ms: 100_000,
            ..TrackData::default()
        }),
        ..PlaybackState::default()
    };
    let r = st.pin_source();
    assert!((r.slider_step("prvPlayerState", "Action") - 0.05).abs() < 1e-12);
    assert!((r.slider_step("prvVolume", "Action") - 0.02).abs() < 1e-12);
    assert!((r.slider_step("prvSpeed", "Action") - 0.4).abs() < 1e-12);
    assert!((r.slider_step("prvTempo", "Action") - 1.0 / 2.2).abs() < 1e-12);
    assert!((r.slider_step("prvBalance", "Action") - 0.02).abs() < 1e-12);
    // gestoppt: kein Titel, kein Schritt
    let r = PlaybackState::default().pin_source();
    assert_eq!(r.slider_step("prvPlayerState", "Action"), 0.0);
    assert_eq!(r.slider_default("prvSpeed", "Action"), Some(0.2));
    assert_eq!(r.slider_default("prvVolume", "Action"), None);
    assert_eq!(r.slider_default("prvTempo", "Action"), Some(0.0));
}
