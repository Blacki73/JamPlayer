//! BUG-014: `SliderMasked` mit Wertekarte (`skin-layout.md` v0.20 §7.16, `ui-behaviour.md` v0.3
//! §2.3, Testfall 4 und die Belegwerte der Tabelle). Alle Daten synthetisch.

use std::sync::{Arc, Mutex};

use jam_render::Surface;
use jam_skin_engine::template::TextValue;
use jam_skin_engine::{
    slider_masked_frame, ActionHandler, ExprValue, Form, MouseButton, PinSource, RestState,
};
use jam_skin_format::image::{
    write_aclimg32, Draw, DrawFlags, ImageFormat, Layout, Orientation, Pixels, SkinImage,
    StretchMode,
};
use jam_skin_format::xml::{write_sxml, Element};
use jam_skin_format::{Resource, ResourceKind, Skin};

/// Kennfarbe des Einzelbilds k (deckend, BGRA).
const fn code(k: u32) -> [u8; 4] {
    [9, 7, k as u8, 255]
}

/// Deckendes Graupixel g (BGRA).
const fn gray(g: u8) -> [u8; 4] {
    [g, g, g, 255]
}

fn prop(name: &str, value: &str) -> Element {
    Element::new("property")
        .attr("name", name)
        .attr("value", value)
}

/// `n` Einzelbilder fw × fh nebeneinander: 0 … n − 2 in ihrer Kennfarbe, das letzte = Karte.
fn masked(fw: u32, fh: u32, n: u32, map: impl Fn(u32, u32) -> [u8; 4]) -> Resource {
    let mut data = Vec::new();
    for y in 0..fh {
        for x in 0..fw * n {
            let k = x / fw;
            data.extend_from_slice(&if k == n - 1 { map(x % fw, y) } else { code(k) });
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
        name: "Masked".into(),
        data: write_aclimg32(&img).unwrap(),
    }
}

/// Wie ein Player: merkt sich Schieberwerte und liefert sie als Position zurück.
#[derive(Debug, Default)]
struct Player {
    sliders: Mutex<Vec<f64>>,
    rest: RestState,
}

impl ActionHandler for Player {
    fn execute(&self, _name: &str) -> bool {
        true
    }
    fn set_slider(&self, _source: &str, _pin: &str, value: f64) -> bool {
        self.sliders.lock().unwrap().push(value);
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
        let last = self.sliders.lock().unwrap().last().copied();
        last.or_else(|| self.rest.slider_position(source, pin))
    }
}

/// Formular mit einem `SliderMasked` `M` (0, 0, w × h) an `prvVolume.Action`.
fn form(img: Resource, w: i32, h: i32) -> (Form, Arc<Player>) {
    let ctl = Element::new("control")
        .attr("class", "SliderMasked")
        .attr("name", "M")
        .child(
            Element::new("properties")
                .child(
                    Element::new("property")
                        .attr("name", "PlaceInfo")
                        .attr("anchors", "1,1,0,0")
                        .attr("margins", "0,0,0,0")
                        .attr("Size", format!("{w},{h}")),
                )
                .child(prop("Skin", "Masked"))
                .child(
                    Element::new("property").attr("name", "Bindings").child(
                        Element::new("link")
                            .attr("Source", "prvVolume")
                            .attr("SourcePin", "Action")
                            .attr("TargetPin", "Action"),
                    ),
                ),
        );
    let root = Element::new("item")
        .attr("class", "LayoutContainer")
        .attr("name", "Root")
        .child(Element::new("properties").child(prop("Alignment", "laClient")))
        .child(Element::new("controls").child(ctl));
    let doc = Element::new("layout").child(Element::new("items").child(root));
    let schema = Element::new("skin")
        .child(Element::new("forms").child(Element::new("form").attr("name", "Main")));
    let mut s = Skin::new(None);
    for (name, d) in [("Schema", schema), ("Main", doc)] {
        s.resources.push(Resource {
            kind: ResourceKind::Layout,
            name: name.into(),
            data: write_sxml(&d).unwrap(),
        });
    }
    s.resources.push(img);
    let mut f = Form::load(&s, "Main").unwrap();
    let p = Arc::new(Player::default());
    f.set_pin_source(p.clone());
    f.set_action_handler(p.clone());
    f.layout((w as u32, h as u32));
    (f, p)
}

/// Gezeigtes Einzelbild (Kennfarbe in der Mitte).
fn shown(f: &Form, w: i32, h: i32) -> u32 {
    let mut s = Surface::new(w as u32, h as u32).unwrap();
    f.render(&mut s);
    let p = s.pixel(w / 2, h / 2).unwrap();
    assert_eq!((p[0], p[1], p[3]), (9, 7, 255), "keine Kennfarbe: {p:?}");
    u32::from(p[2])
}

fn click(f: &mut Form, x: i32, y: i32) {
    f.pointer_move(x, y);
    f.pointer_down(x, y, MouseButton::Left);
    f.pointer_up(x, y, MouseButton::Left);
}

/// §7.16: Index min(⌊p · (n − 1)⌋, n − 2); die Wertekarte (n − 1) wird nie gezeichnet.
#[test]
fn frame_index_never_the_map() {
    assert_eq!(slider_masked_frame(1.0, 102), 100);
    assert_eq!(slider_masked_frame(0.995, 102), 100);
    assert_eq!(slider_masked_frame(0.8, 102), 80);
    assert_eq!(slider_masked_frame(0.8, 23), 17);
    assert_eq!(slider_masked_frame(0.0, 4), 0);
    assert_eq!(slider_masked_frame(1.0, 4), 2);
    assert_eq!(slider_masked_frame(1.0, 1), 0);
    assert_eq!(slider_masked_frame(1.0, 2), 0);
}

/// `ui-behaviour.md` Testfall 4: 4 Einzelbilder, Karte links g 64, rechts g 255, Ecke unten
/// rechts Alpha 0. p = 1 → Bild 2; Klick links → p = 64/255, Bild 0; Klick rechts → p = 1,
/// Bild 2; Klick in die Ecke → unverändert.
#[test]
fn testfall_4_value_map() {
    let img = masked(8, 8, 4, |x, y| {
        if x >= 6 && y >= 6 {
            [0; 4]
        } else if x < 4 {
            gray(64)
        } else {
            gray(255)
        }
    });
    let (mut f, p) = form(img, 16, 16);
    let m = f
        .nodes()
        .iter()
        .position(|n| n.name.as_deref() == Some("M"))
        .unwrap();
    // Karte auf das Element (16 × 16) gestreckt
    assert_eq!(f.slider_value_at(m, 2, 4), Some(64.0 / 255.0));
    assert_eq!(f.slider_value_at(m, 12, 4), Some(1.0));
    assert_eq!(f.slider_value_at(m, 14, 14), None);
    // p = 1
    click(&mut f, 12, 4);
    assert_eq!(p.sliders.lock().unwrap().last().copied(), Some(1.0));
    assert_eq!(shown(&f, 16, 16), 2);
    // links
    click(&mut f, 2, 4);
    let v = p.sliders.lock().unwrap().last().copied().unwrap();
    assert!((v - 64.0 / 255.0).abs() < 1e-9, "{v}");
    assert_eq!(shown(&f, 16, 16), 0);
    // rechts
    click(&mut f, 12, 4);
    assert_eq!(shown(&f, 16, 16), 2);
    // Ecke (Alpha 0): nichts übernommen
    let before = p.sliders.lock().unwrap().len();
    click(&mut f, 14, 14);
    assert_eq!(p.sliders.lock().unwrap().len(), before);
    assert_eq!(shown(&f, 16, 16), 2);
}

/// Belegwerte (Fantasy-artig nachgebaut: 102 Einzelbilder 94 × 94): Klickstellen mit ihren
/// Grauwerten ergeben p = g/255 und das gezeigte Einzelbild; Alpha 0 lässt den Wert stehen.
#[test]
fn table_values() {
    let marks: [((u32, u32), u8); 4] = [
        ((20, 47), 38),
        ((74, 47), 216),
        ((47, 14), 126),
        ((80, 70), 241),
    ];
    let img = masked(94, 94, 102, |x, y| {
        if (x, y) == (47, 82) {
            return [0; 4];
        }
        marks
            .iter()
            .find(|(p, _)| *p == (x, y))
            .map_or(gray(0), |(_, g)| gray(*g))
    });
    let (mut f, p) = form(img, 94, 94);
    for ((x, y), g, want) in [
        ((20, 47), 38u8, 15u32),
        ((74, 47), 216, 85),
        ((47, 14), 126, 49),
        ((80, 70), 241, 95),
    ] {
        click(&mut f, x, y);
        let v = p.sliders.lock().unwrap().last().copied().unwrap();
        assert!((v - f64::from(g) / 255.0).abs() < 1e-9, "({x}, {y}): {v}");
        assert_eq!(slider_masked_frame(v, 102), want);
        assert_eq!(shown(&f, 94, 94), want, "({x}, {y})");
    }
    // zurück auf 15, dann Alpha 0: unverändert 15
    click(&mut f, 20, 47);
    let n = p.sliders.lock().unwrap().len();
    click(&mut f, 47, 82);
    assert_eq!(p.sliders.lock().unwrap().len(), n);
    assert_eq!(shown(&f, 94, 94), 15);
}

/// Ziehen [UNBESTÄTIGT]: der Wert folgt der Karte; auf Alpha 0 bleibt der letzte Wert.
#[test]
fn drag_follows_map_and_keeps_value_on_transparent() {
    let img = masked(8, 8, 4, |x, y| {
        if x >= 6 && y >= 6 {
            [0; 4]
        } else if x < 4 {
            gray(64)
        } else {
            gray(255)
        }
    });
    let (mut f, p) = form(img, 16, 16);
    f.pointer_move(2, 4);
    f.pointer_down(2, 4, MouseButton::Left);
    assert_eq!(shown(&f, 16, 16), 0);
    f.pointer_move(12, 4);
    assert_eq!(shown(&f, 16, 16), 2);
    f.pointer_move(14, 14);
    assert_eq!(shown(&f, 16, 16), 2);
    f.pointer_up(14, 14, MouseButton::Left);
    assert_eq!(p.sliders.lock().unwrap().last().copied(), Some(1.0));
}
