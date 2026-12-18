//! `docs/spec/skin-layout.md` v0.16 §7.14: `LayoutSplitView` mit Teilerspur (Testfall 28).
//! Alle Daten synthetisch.

use jam_render::{Rect, Surface};
use jam_skin_engine::Form;
use jam_skin_format::image::{
    write_aclimg32, Draw, DrawFlags, ImageFormat, Layout, Orientation, Pixels, SkinImage,
    StretchMode,
};
use jam_skin_format::xml::{write_sxml, Element};
use jam_skin_format::{Resource, ResourceKind, Skin};

/// Deckende Farbe als BGRA-Pixel.
const fn px(r: u8, g: u8, b: u8) -> [u8; 4] {
    [b, g, r, 255]
}

const RED: [u8; 4] = px(255, 0, 0);
const GREEN: [u8; 4] = px(0, 160, 0);
const BLUE: [u8; 4] = px(0, 0, 255);

fn prop(name: &str, value: &str) -> Element {
    Element::new("property")
        .attr("name", name)
        .attr("value", value)
}

fn color(c: [u8; 4]) -> Element {
    let v = u32::from(c[3]) << 24 | u32::from(c[2]) << 16 | u32::from(c[1]) << 8 | u32::from(c[0]);
    Element::new("property")
        .attr("name", "Color")
        .child(prop("Value", &v.to_string()))
}

fn item(class: &str, name: &str, props: Vec<Element>, items: Vec<Element>) -> Element {
    let mut p = Element::new("properties");
    p.children = props;
    let mut el = Element::new("item")
        .attr("class", class)
        .attr("name", name)
        .child(p);
    if !items.is_empty() {
        let mut it = Element::new("items");
        it.children = items;
        el = el.child(it);
    }
    el
}

/// Einfarbiges Bild w × h, ein Einzelbild.
fn solid(name: &str, w: u32, h: u32, c: [u8; 4]) -> Resource {
    let data: Vec<u8> = c.repeat((w * h) as usize);
    let img = SkinImage {
        source: ImageFormat::Aclimg32,
        version: 1,
        pixels: Some(Pixels {
            format: Pixels::detect_format(&data),
            width: w,
            height: h,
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
        name: name.into(),
        data: write_aclimg32(&img).unwrap(),
    }
}

fn skin(root: Element, extra: Vec<Resource>) -> Skin {
    let doc = Element::new("layout").child(Element::new("items").child(root));
    let schema = Element::new("skin")
        .child(Element::new("forms").child(Element::new("form").attr("name", "Main")));
    let mut s = Skin::new(None);
    s.resources.push(Resource {
        kind: ResourceKind::Layout,
        name: "Schema".into(),
        data: write_sxml(&schema).unwrap(),
    });
    s.resources.push(Resource {
        kind: ResourceKind::Layout,
        name: "Main".into(),
        data: write_sxml(&doc).unwrap(),
    });
    s.resources.extend(extra);
    s
}

/// SplitView 300×100 mit A (`a_align`, 100 bzw. 30) und B (`laClient`), optional Splitter.
fn split(a_align: &str, splitter: Option<&str>, extra_child: bool) -> Skin {
    let size = if a_align == "laLeft" || a_align == "laRight" {
        "100,0"
    } else {
        "0,30"
    };
    let mut children = vec![
        item(
            "LayoutContainer",
            "A",
            vec![
                prop("Alignment", a_align),
                prop("SizeMinimal", size),
                color(GREEN),
            ],
            vec![],
        ),
        item(
            "LayoutContainer",
            "B",
            vec![prop("Alignment", "laClient"), color(BLUE)],
            vec![],
        ),
    ];
    if extra_child {
        children.push(item(
            "LayoutContainer",
            "C",
            vec![prop("Alignment", "laTop"), prop("SizeMinimal", "0,10")],
            vec![],
        ));
    }
    let mut props = vec![prop("Alignment", "laClient")];
    if let Some(t) = splitter {
        props.push(prop("TextureSplitter", t));
    }
    skin(
        item("LayoutSplitView", "S", props, children),
        vec![solid("split", 3, 10, RED), solid("splith", 10, 4, RED)],
    )
}

fn load(s: &Skin) -> (Form, Surface) {
    let mut f = Form::load(s, "Main").unwrap();
    f.layout((300, 100));
    let mut sf = Surface::new(300, 100).unwrap();
    f.render(&mut sf);
    (f, sf)
}

fn rect(f: &Form, n: &str) -> Rect {
    f.find(n).unwrap().rect
}

/// Testfall 28: A = (0, 0, 100, 100), Teiler rot bei x 100..102, B = (103, 0, 197, 100).
/// Ohne `TextureSplitter`: B = (100, 0, 200, 100).
#[test]
fn case28_split_view() {
    let (f, sf) = load(&split("laLeft", Some("split"), false));
    assert_eq!(rect(&f, "A"), Rect::new(0, 0, 100, 100));
    assert_eq!(rect(&f, "B"), Rect::new(103, 0, 197, 100));
    assert_eq!(
        f.find("S").unwrap().splitter,
        Some(Rect::new(100, 0, 3, 100))
    );
    for (x, y) in [(100, 0), (102, 99), (101, 50)] {
        assert_eq!(sf.pixel(x, y).unwrap(), RED, "({x},{y})");
    }
    assert_eq!(sf.pixel(99, 50).unwrap(), GREEN);
    assert_eq!(sf.pixel(103, 50).unwrap(), BLUE);
    let dump = f.dump_rects();
    assert!(dump.contains("splitter (100,0,3,100)"), "{dump}");
    // ohne Textur: Spur 0 dick
    let (f, _) = load(&split("laLeft", None, false));
    assert_eq!(rect(&f, "B"), Rect::new(100, 0, 200, 100));
    assert!(!f.dump_rects().contains("splitter (100,0,3"));
}

/// `laTop`: Dicke = Höhe des Einzelbilds; `laRight`: Spur links des Kinds.
#[test]
fn split_view_top_and_right() {
    let (f, sf) = load(&split("laTop", Some("splith"), false));
    assert_eq!(rect(&f, "A"), Rect::new(0, 0, 300, 30));
    assert_eq!(rect(&f, "B"), Rect::new(0, 34, 300, 66));
    assert_eq!(sf.pixel(150, 31).unwrap(), RED);
    let (f, _) = load(&split("laRight", Some("split"), false));
    assert_eq!(rect(&f, "A"), Rect::new(200, 0, 100, 100));
    assert_eq!(
        f.find("S").unwrap().splitter,
        Some(Rect::new(197, 0, 3, 100))
    );
    assert_eq!(rect(&f, "B"), Rect::new(0, 0, 197, 100));
}

/// Mehr als zwei Kinder: einfacher Container, keine Spur.
#[test]
fn split_view_three_children_plain() {
    let (f, _) = load(&split("laLeft", Some("split"), true));
    assert_eq!(f.find("S").unwrap().splitter, None);
    assert_eq!(rect(&f, "B").x, 100);
}
