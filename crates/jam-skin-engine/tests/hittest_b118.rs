//! BUG-118 (`skin-resources.md` Nachtrag 2026-12-31, `HitTestMode`): Über einem Block-`Panel`
//! mit Radioknopf liegt (wie M5 „…line“) ein späteres, gleich großes Geschwister-`Panel` mit
//! Rahmenbild (6 Pixel deckend, innen durchsichtig) in einem `LayoutScrollView`.
//! `HitTestMode` = 2: die Maus nur auf dem deckenden Rahmen; 1: nie; 0 bzw. fehlend: im ganzen
//! Rechteck. Die Angabe wirkt an der Ressourcen-Referenz und am Verzeichniseintrag. Alles
//! synthetisch.

use jam_skin_engine::{ExprValue, Form, MouseButton};
use jam_skin_format::image::{
    write_aclimg32, Draw, DrawFlags, ImageFormat, Layout, Orientation, Pixels, SkinImage,
    StretchMode,
};
use jam_skin_format::xml::{write_sxml, Element};
use jam_skin_format::{Resource, ResourceKind, Skin};

const W: i32 = 40;
const BORDER: i32 = 6;

fn prop(name: &str, value: &str) -> Element {
    Element::new("property")
        .attr("name", name)
        .attr("value", value)
}

fn place(x: i32, y: i32, w: i32, h: i32) -> Element {
    Element::new("property")
        .attr("name", "PlaceInfo")
        .attr("anchors", "1,1,0,0")
        .attr("margins", format!("{x},{y},0,0"))
        .attr("Size", format!("{w},{h}"))
}

/// Rahmenbild W × W: Rand `BORDER` deckend grau, innen durchsichtig.
fn frame_image() -> Resource {
    let mut data = Vec::new();
    for y in 0..W {
        for x in 0..W {
            let edge = x < BORDER || y < BORDER || x >= W - BORDER || y >= W - BORDER;
            data.extend_from_slice(if edge {
                &[200, 200, 200, 255]
            } else {
                &[0, 0, 0, 0]
            });
        }
    }
    let img = SkinImage {
        source: ImageFormat::Aclimg32,
        version: 1,
        pixels: Some(Pixels {
            format: Pixels::detect_format(&data),
            width: W as u32,
            height: W as u32,
            data,
            compressed: true,
        }),
        layout: Some(Layout {
            orientation: Orientation::Horizontal,
            frame_count: 1,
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
        name: "Frame".into(),
        data: write_aclimg32(&img).unwrap(),
    }
}

/// `skin` = Eigenschaft `Skin` des Rahmens; `entry_attrs` = Zusatzattribute des
/// Verzeichniseintrags `T.Frame` (Bild `Frame`).
fn skin(frame_skin: Element, entry_attrs: &[(&str, &str)]) -> Skin {
    let mut res = Element::new("property")
        .attr("name", "Resource")
        .attr("value", "Frame");
    for (k, v) in entry_attrs {
        res = res.attr(*k, *v);
    }
    let entry = Element::new("item")
        .child(prop("ID", "T.Frame"))
        .child(prop("ResourceClassName", "TASETexture"))
        .child(res);
    let providers = Element::new("providers").child(
        Element::new("provider")
            .attr("name", "TC")
            .attr("class", "LogicalOperatorCounter")
            .child(Element::new("properties").child(prop("Module", "3"))),
    );
    // Radioknopf in der linken oberen Ecke des Blocks, reicht unter den oberen Rand
    let radio = Element::new("control")
        .attr("class", "Button")
        .attr("name", "Radio")
        .child(
            Element::new("properties").child(place(2, 2, 30, 30)).child(
                Element::new("property").attr("name", "Bindings").child(
                    Element::new("link")
                        .attr("Source", "TC")
                        .attr("SourcePin", "Position")
                        .attr("TargetPin", "Action")
                        .attr("Expression", "2"),
                ),
            ),
        );
    let block_panel = Element::new("control")
        .attr("class", "Panel")
        .attr("name", "Block")
        .child(Element::new("properties").child(place(0, 0, W, W)))
        .child(Element::new("controls").child(radio));
    let line = Element::new("control")
        .attr("class", "Panel")
        .attr("name", "Blockline")
        .child(
            Element::new("properties")
                .child(place(0, 0, W, W))
                .child(frame_skin),
        );
    let item = |name: &str, class: &str, props: Vec<Element>| {
        let mut p = Element::new("properties");
        p.children = props;
        Element::new("item")
            .attr("class", class)
            .attr("name", name)
            .child(p)
    };
    let mut block = item(
        "LayoutContainer17",
        "LayoutContainer",
        vec![prop("Alignment", "laTop"), prop("SizeMinimal", "0,40")],
    );
    block
        .children
        .push(Element::new("controls").child(block_panel).child(line));
    let mut more = item(
        "More",
        "LayoutContainer",
        vec![prop("Alignment", "laTop"), prop("SizeMinimal", "0,100")],
    );
    more.children.push(Element::new("controls"));
    let mut view = item(
        "View",
        "LayoutScrollView",
        vec![prop("Alignment", "laClient")],
    );
    view.children
        .push(Element::new("items").child(block).child(more));
    let mut c31 = item(
        "LayoutContainer31",
        "LayoutContainer",
        vec![prop("Alignment", "laClient")],
    );
    c31.children.push(Element::new("items").child(view));
    let doc = Element::new("layout").child(Element::new("items").child(c31));
    let schema = Element::new("skin")
        .child(Element::new("properties").child({
            let mut r = Element::new("resources");
            r.children = vec![entry];
            r
        }))
        .child(providers)
        .child(Element::new("forms").child(Element::new("form").attr("name", "Main")));
    let mut s = Skin::new(None);
    for (name, d) in [("Schema", schema), ("Main", doc)] {
        s.resources.push(Resource {
            kind: ResourceKind::Layout,
            name: name.into(),
            data: write_sxml(&d).unwrap(),
        });
    }
    s.resources.push(frame_image());
    s
}

/// `Skin` des Rahmens mit Bild direkt und `HitTestMode` (`None` = fehlt).
fn direct(mode: Option<&str>) -> Element {
    let mut e = Element::new("property")
        .attr("name", "Skin")
        .attr("value", "Frame")
        .attr("HitTestMask", "0");
    if let Some(m) = mode {
        e = e.attr("HitTestMode", m);
    }
    e
}

/// Name des getroffenen Elements bei (`x`, `y`) und ob ein Klick dort `TC` auf 2 setzt.
fn probe(s: &Skin, x: i32, y: i32) -> (String, bool) {
    let mut f = Form::load(s, "Main").unwrap();
    f.layout((W as u32, W as u32));
    let t = f.hit_test(x, y).expect("Treffer");
    let name = f
        .target_node(&t)
        .and_then(|n| n.name.clone())
        .unwrap_or_default();
    f.pointer_move(x, y);
    f.pointer_down(x, y, MouseButton::Left);
    f.pointer_up(x, y, MouseButton::Left);
    let acted = f.pin_value("TC", "Position") == Some(ExprValue::Int(2));
    (name, acted)
}

const INSIDE: (i32, i32) = (20, 20);
const ON_BORDER: (i32, i32) = (20, 3);

#[test]
fn hit_test_mode_2_passes_through_transparent_pixels() {
    let s = skin(direct(Some("2")), &[]);
    assert_eq!(probe(&s, INSIDE.0, INSIDE.1), ("Radio".into(), true));
    assert_eq!(
        probe(&s, ON_BORDER.0, ON_BORDER.1),
        ("Blockline".into(), false),
        "deckender Rahmen fängt den Klick"
    );
}

#[test]
fn hit_test_mode_1_always_passes_through() {
    let s = skin(direct(Some("1")), &[]);
    assert_eq!(probe(&s, INSIDE.0, INSIDE.1), ("Radio".into(), true));
    assert_eq!(probe(&s, ON_BORDER.0, ON_BORDER.1), ("Radio".into(), true));
}

#[test]
fn hit_test_mode_0_or_missing_takes_whole_rect() {
    for mode in [Some("0"), None] {
        let s = skin(direct(mode), &[]);
        assert_eq!(
            probe(&s, INSIDE.0, INSIDE.1),
            ("Blockline".into(), false),
            "{mode:?}"
        );
    }
}

/// Die Angabe am Verzeichniseintrag wirkt ebenso (Element verweist per `link`).
#[test]
fn hit_test_mode_from_directory_entry() {
    let linked = Element::new("property")
        .attr("name", "Skin")
        .attr("link", "T.Frame");
    let s = skin(linked, &[("HitTestMode", "2"), ("HitTestMask", "0")]);
    assert_eq!(probe(&s, INSIDE.0, INSIDE.1), ("Radio".into(), true));
    assert_eq!(probe(&s, ON_BORDER.0, ON_BORDER.1).0, "Blockline");
}
