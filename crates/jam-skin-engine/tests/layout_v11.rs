//! `docs/spec/skin-layout.md` v0.11: Sichtbarkeit der Reihe nach (§7.5, Testfall 22),
//! `ContentExtends` (§7.12, Testfall 23), `ScrollBar` im Ruhebild (§7.13, Testfall 24) und
//! `skin-data-providers.md` v0.8 §10 (`<SearchEdit>.Text`). Testfall 21 (v0.11) steht in
//! `layout_v10.rs`. Alle Daten synthetisch.

use jam_render::{Rect, Surface};
use jam_skin_engine::Form;
use jam_skin_format::image::{
    write_aclimg32, Draw, DrawFlags, ImageFormat, Layout, Orientation, Pixels, SkinImage,
    StretchMode,
};
use jam_skin_format::xml::{write_sxml, Element};
use jam_skin_format::{Resource, ResourceKind, Skin};

fn prop(name: &str, value: &str) -> Element {
    Element::new("property")
        .attr("name", name)
        .attr("value", value)
}

fn props(list: &[(&str, &str)], extra: Vec<Element>) -> Element {
    let mut p = Element::new("properties");
    p.children = list.iter().map(|(n, v)| prop(n, v)).collect();
    p.children.extend(extra);
    p
}

fn item(class: &str, name: &str, list: &[(&str, &str)], extra: Vec<Element>) -> Element {
    Element::new("item")
        .attr("class", class)
        .attr("name", name)
        .child(props(list, extra))
}

fn with(mut el: Element, group: &str, children: Vec<Element>) -> Element {
    let mut c = Element::new(group);
    c.children = children;
    el.children.push(c);
    el
}

/// Steuerelement mit fester Lage (Anker links/oben).
fn control(class: &str, name: &str, place: (i32, i32, i32, i32), list: &[(&str, &str)]) -> Element {
    let (x, y, w, h) = place;
    let mut p = props(list, vec![]);
    p.children.insert(
        0,
        Element::new("property")
            .attr("name", "PlaceInfo")
            .attr("anchors", "1,1,0,0")
            .attr("margins", format!("{x},{y},0,0"))
            .attr("Size", format!("{w},{h}")),
    );
    Element::new("control")
        .attr("class", class)
        .attr("name", name)
        .child(p)
}

fn layout(items: Vec<Element>) -> Element {
    with(Element::new("layout"), "items", items)
}

fn visibility(source: &str, pin: &str, expr: &str) -> Element {
    let mut l = Element::new("link")
        .attr("Source", source)
        .attr("SourcePin", pin)
        .attr("TargetPin", "Visibility");
    if !expr.is_empty() {
        l = l.attr("Expression", expr);
    }
    let mut b = Element::new("property").attr("name", "Bindings");
    b.children = vec![l];
    b
}

fn skin(forms: Vec<(&str, Element)>, extra: Vec<Resource>) -> Skin {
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
    s.resources.extend(extra);
    s
}

/// Bild aus `colors.len()` nebeneinanderliegenden, einfarbigen Einzelbildern fw×fh (BGRA).
fn image(name: &str, fw: u32, fh: u32, colors: &[[u8; 4]]) -> Resource {
    let n = colors.len() as u32;
    let mut data = Vec::new();
    for _ in 0..fh {
        for c in colors {
            for _ in 0..fw {
                data.extend_from_slice(c);
            }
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

fn rect(f: &Form, n: &str) -> Rect {
    f.find(n).unwrap_or_else(|| panic!("{n}")).rect
}

fn visible(f: &Form, n: &str) -> bool {
    f.find(n).unwrap_or_else(|| panic!("{n}")).visible
}

fn pixel(s: &Surface, x: i32, y: i32) -> [u8; 4] {
    let i = ((y as u32 * s.width() + x as u32) * 4) as usize;
    let d = s.data();
    [d[i], d[i + 1], d[i + 2], d[i + 3]]
}

const RED: [u8; 4] = [0, 0, 255, 255];
const NONE: [u8; 4] = [0, 0, 0, 0];

/// Testfall 22: gegenseitige Bindings, der Reihe nach ausgewertet.
#[test]
fn case22_sequential_visibility() {
    let doc = layout(vec![
        item(
            "LayoutContainer",
            "A",
            &[("SizeMinimal", "0,30")],
            vec![visibility("B", "Visibility", "Value=0")],
        ),
        item(
            "LayoutContainer",
            "B",
            &[("SizeMinimal", "40,20")],
            vec![visibility("A", "Visibility", "Value=0")],
        ),
    ]);
    let s = skin(vec![("Main", doc)], vec![]);
    let mut f = Form::load(&s, "Main").unwrap();
    f.layout((100, 100));
    assert!(!visible(&f, "A"));
    assert!(visible(&f, "B"));
    assert!(
        !f.warnings().iter().any(|w| w.contains("nicht stabil")),
        "{:?}",
        f.warnings()
    );
    // B liegt oben (A ist ausgeblendet) und hat seine Wunschhöhe
    assert_eq!(rect(&f, "B"), Rect::new(0, 0, 100, 20));
    assert_eq!(f.min_size(), (40, 20));
}

/// Ein Objekt sieht den schon aktualisierten Wert eines vorher ausgewerteten Objekts.
#[test]
fn sequential_chain_within_one_pass() {
    // X wird per Binding ausgeblendet, Y folgt X, Z folgt Y – in einem Durchlauf
    let doc = layout(vec![
        item(
            "LayoutContainer",
            "X",
            &[("SizeMinimal", "0,10")],
            vec![visibility("prvPlayerState", "State", "")],
        ),
        item(
            "LayoutContainer",
            "Y",
            &[("SizeMinimal", "0,10")],
            vec![visibility("X", "Visibility", "")],
        ),
        item(
            "LayoutContainer",
            "Z",
            &[("SizeMinimal", "0,10")],
            vec![visibility("Y", "Visibility", "")],
        ),
    ]);
    let s = skin(vec![("Main", doc)], vec![]);
    let mut f = Form::load(&s, "Main").unwrap();
    f.layout((50, 50));
    assert!(!visible(&f, "X") && !visible(&f, "Y") && !visible(&f, "Z"));
}

/// Kippt die Sichtbarkeit dauerhaft, wird mit den letzten Werten noch einmal angeordnet.
#[test]
fn unstable_visibility_layout_matches_final_state() {
    // A blendet sich selbst aus, wenn es sichtbar ist (kippt in jedem Durchlauf)
    let doc = layout(vec![
        item(
            "LayoutContainer",
            "A",
            &[("SizeMinimal", "0,30")],
            vec![visibility("A", "Visibility", "Value=0")],
        ),
        item("LayoutContainer", "B", &[("SizeMinimal", "0,20")], vec![]),
    ]);
    let s = skin(vec![("Main", doc)], vec![]);
    let mut f = Form::load(&s, "Main").unwrap();
    f.layout((100, 100));
    assert!(f.warnings().iter().any(|w| w.contains("nicht stabil")));
    let expected_y = if visible(&f, "A") { 30 } else { 0 };
    assert_eq!(rect(&f, "B").y, expected_y);
}

/// Testfall 23: `ContentExtends` 2,4,8,16 an einem Dock 100×100.
#[test]
fn case23_content_extends() {
    // Dock bei (10,10) in einem 120×120-Formular, damit „außerhalb“ prüfbar ist
    let f1 = layout(vec![item(
        "LayoutDockSite",
        "Dock",
        &[
            ("Alignment", "laClient"),
            ("AlignmentMargins", "10,10,10,10"),
            ("ContentExtends", "2,4,8,16"),
        ],
        vec![Element::new("property")
            .attr("name", "AllowedForms")
            .attr("value", "F2")
            .attr("default", "F2")
            .child(Element::new("form").attr("name", "F2"))],
    )]);
    let f2 = layout(vec![item(
        "LayoutContainer",
        "Red",
        &[
            ("Alignment", "laClient"),
            ("AlignmentMargins", "20,20,20,20"),
            ("Color", "-65536"),
        ],
        vec![],
    )]);
    let s = skin(vec![("F1", f1), ("F2", f2)], vec![]);
    let mut f = Form::load(&s, "F1").unwrap();
    f.layout((120, 120));
    let dock = f
        .nodes()
        .iter()
        .position(|n| n.class == "LayoutDockSite")
        .unwrap();
    assert_eq!(f.nodes()[dock].rect, Rect::new(10, 10, 100, 100));
    let f2 = f.docked_form(dock).unwrap();
    // unbeschnittene Rechtecke (so auch in --dump-rects)
    assert_eq!(f2.nodes()[0].rect, Rect::new(8, 6, 110, 120));
    assert_eq!(rect(f2, "Red"), Rect::new(28, 26, 70, 80));
    let mut sf = Surface::new(120, 120).unwrap();
    f.render(&mut sf);
    // relativ zum Dock: x 18..=87, y 16..=95
    let (ox, oy) = (10, 10);
    assert_eq!(pixel(&sf, ox + 18, oy + 16), RED);
    assert_eq!(pixel(&sf, ox + 87, oy + 95), RED);
    assert_eq!(pixel(&sf, ox + 17, oy + 50), NONE);
    assert_eq!(pixel(&sf, ox + 88, oy + 50), NONE);
    assert_eq!(pixel(&sf, ox + 50, oy + 15), NONE);
    assert_eq!(pixel(&sf, ox + 50, oy + 96), NONE);
    // außerhalb des Docks nichts
    for y in 0..120 {
        for x in 0..120 {
            let inside = (10..110).contains(&x) && (10..110).contains(&y);
            if !inside {
                assert_eq!(pixel(&sf, x, y), NONE, "({x},{y})");
            }
        }
    }
}

const BG: [u8; 4] = [10, 20, 30, 255];
const UP: [[u8; 4]; 4] = [
    [200, 0, 0, 255],
    [201, 0, 0, 255],
    [202, 0, 0, 255],
    [203, 0, 0, 255],
];
const DOWN: [[u8; 4]; 4] = [
    [0, 200, 0, 255],
    [0, 201, 0, 255],
    [0, 202, 0, 255],
    [0, 203, 0, 255],
];

fn scrollbar_form(size: (i32, i32), orientation: Option<&str>) -> (Form, Surface) {
    let mut list = vec![
        ("Skin", "SbBg"),
        ("SkinButtonUp", "SbUp"),
        ("SkinButtonDown", "SbDown"),
        ("SkinThumb", "SbThumb"),
    ];
    if let Some(o) = orientation {
        list.push(("Orientation", o));
    }
    let doc = with(
        layout(vec![item(
            "LayoutContainer",
            "Holder",
            &[("Alignment", "laClient")],
            vec![],
        )]),
        "controls",
        vec![control("ScrollBar", "Sb", (0, 0, size.0, size.1), &list)],
    );
    let s = skin(
        vec![("Main", doc)],
        vec![
            image("SbBg", 17, 10, &[BG]),
            image("SbUp", 17, 24, &UP),
            image("SbDown", 17, 24, &DOWN),
            image("SbThumb", 17, 30, &[[1, 1, 1, 255]; 4]),
        ],
    );
    let mut f = Form::load(&s, "Main").unwrap();
    assert!(f.warnings().is_empty(), "{:?}", f.warnings());
    let (w, h) = (size.0.max(1) as u32, size.1.max(1) as u32);
    f.layout((w, h));
    let mut sf = Surface::new(w, h).unwrap();
    f.render(&mut sf);
    (f, sf)
}

/// Testfall 24: senkrechte `ScrollBar` 17×100 ohne `Orientation`.
#[test]
fn case24_scrollbar() {
    let (f, sf) = scrollbar_form((17, 100), None);
    assert_eq!(rect(&f, "Sb"), Rect::new(0, 0, 17, 100));
    for x in [0, 16] {
        assert_eq!(pixel(&sf, x, 0), UP[0]);
        assert_eq!(pixel(&sf, x, 23), UP[0]);
        assert_eq!(pixel(&sf, x, 24), BG);
        assert_eq!(pixel(&sf, x, 75), BG);
        assert_eq!(pixel(&sf, x, 76), DOWN[0]);
        assert_eq!(pixel(&sf, x, 99), DOWN[0]);
    }
    // kein Schieber: zwischen den Knöpfen nur Hintergrund
    for y in 24..76 {
        assert_eq!(pixel(&sf, 8, y), BG, "y={y}");
    }
}

/// Waagerechte `ScrollBar`: Knöpfe links und rechts, ein Einzelbild breit, auf die Höhe
/// gestreckt.
#[test]
fn scrollbar_horizontal() {
    let (_, sf) = scrollbar_form((100, 12), Some("oHorizontal"));
    assert_eq!(pixel(&sf, 0, 0), UP[0]);
    assert_eq!(pixel(&sf, 16, 11), UP[0]);
    assert_eq!(pixel(&sf, 17, 5), BG);
    assert_eq!(pixel(&sf, 82, 5), BG);
    assert_eq!(pixel(&sf, 83, 0), DOWN[0]);
    assert_eq!(pixel(&sf, 99, 11), DOWN[0]);
}

/// `skin-data-providers.md` v0.8 §10: `<SearchEdit>.Text` ist leer, als Zahl 0.
#[test]
fn search_edit_text_is_empty() {
    let doc = with(
        layout(vec![
            item(
                "LayoutContainer",
                "ClearButtonHolder",
                &[("SizeMinimal", "0,10")],
                vec![visibility("Search", "Text", "")],
            ),
            item(
                "LayoutContainer",
                "IfEmpty",
                &[("SizeMinimal", "0,10")],
                vec![visibility("Search", "Text", "Value = 0")],
            ),
        ]),
        "controls",
        vec![control("SearchEdit", "Search", (0, 0, 50, 10), &[])],
    );
    let s = skin(vec![("Main", doc)], vec![]);
    let mut f = Form::load(&s, "Main").unwrap();
    f.layout((100, 100));
    assert!(!visible(&f, "ClearButtonHolder"));
    assert!(visible(&f, "IfEmpty"));
}
