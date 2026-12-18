//! Tests der Skin-Engine (`docs/spec/skin-layout.md` Testfälle 1, 2, 5 und ein vollständiges
//! synthetisches ACS5 mit erwarteten Pixeln). Alle Daten synthetisch. Mit
//! `JAM_SKIN_ENGINE_TEST_OUT=<pfad>` wird die ACS5-Datei zusätzlich geschrieben (für skin-render).

use jam_render::{Rect, Surface};
use jam_skin_engine::{EngineError, Form, PlaceInfo};
use jam_skin_format::image::{
    write_aclimg32, Draw, DrawFlags, ImageFormat, Layout, Margins, Orientation, Pixels, SkinImage,
    StretchMode,
};
use jam_skin_format::xml::{write_sxml, Element, ImageSet, ImageSetVariant};
use jam_skin_format::{read_skin, write_acs5, Resource, ResourceKind, Skin};

fn props(list: &[(&str, &str)]) -> Element {
    let mut p = Element::new("properties");
    for (n, v) in list {
        p = p.child(Element::new("property").attr("name", *n).attr("value", *v));
    }
    p
}

fn item(class: &str, name: &str, list: &[(&str, &str)]) -> Element {
    Element::new("item")
        .attr("class", class)
        .attr("name", name)
        .child(props(list))
}

fn items(mut el: Element, children: Vec<Element>) -> Element {
    let mut c = Element::new("items");
    c.children = children;
    el.children.push(c);
    el
}

fn controls(mut el: Element, children: Vec<Element>) -> Element {
    let mut c = Element::new("controls");
    c.children = children;
    el.children.push(c);
    el
}

fn control(class: &str, name: &str, place: (&str, &str, &str), list: &[(&str, &str)]) -> Element {
    let mut p = props(list);
    p.children.insert(
        0,
        Element::new("property")
            .attr("name", "PlaceInfo")
            .attr("anchors", place.0)
            .attr("margins", place.1)
            .attr("Size", place.2),
    );
    Element::new("control")
        .attr("class", class)
        .attr("name", name)
        .child(p)
}

fn layout_doc(root: Element) -> Element {
    items(Element::new("layout"), vec![root])
}

fn skin_with(form: Element, extra: Vec<Resource>) -> Skin {
    let mut s = Skin::new(None);
    s.resources.push(Resource {
        kind: ResourceKind::Layout,
        name: "Main".into(),
        data: write_sxml(&layout_doc(form)).unwrap(),
    });
    s.resources.extend(extra);
    s
}

fn image(
    w: u32,
    h: u32,
    n: u32,
    margins: [u32; 4],
    stretch: StretchMode,
    px: impl Fn(u32, u32) -> [u8; 4],
) -> Vec<u8> {
    let mut data = Vec::new();
    for y in 0..h {
        for x in 0..w {
            data.extend_from_slice(&px(x, y));
        }
    }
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
            frame_count: n,
            margins: Margins {
                left: margins[0],
                top: margins[1],
                right: margins[2],
                bottom: margins[3],
            },
            ..Layout::default()
        }),
        draw: Some(Draw {
            flags: DrawFlags(1),
            stretch,
        }),
        fram: None,
        ifam: None,
        xdpi: Some(96),
        legacy: None,
        extra_chunks: Vec::new(),
        chunk_order: Vec::new(),
    };
    write_aclimg32(&img).unwrap()
}

fn rect_of(f: &Form, name: &str) -> Rect {
    f.find(name).unwrap_or_else(|| panic!("{name}")).rect
}

/// Testfall 1: laTop, laLeft (Level 1), laClient in 200×100.
#[test]
fn alignment_basic() {
    let root = items(
        item("LayoutContainer", "Root", &[("Alignment", "laClient")]),
        vec![
            item("LayoutContainer", "Client", &[("Alignment", "laClient")]),
            item(
                "LayoutContainer",
                "Left",
                &[
                    ("Alignment", "laLeft"),
                    ("AlignmentLevel", "1"),
                    ("SizeMinimal", "30,0"),
                ],
            ),
            // ohne Alignment = laTop (Vorgabe §2.1)
            item("LayoutContainer", "Top", &[("SizeMinimal", "0,20")]),
        ],
    );
    let skin = skin_with(root, vec![]);
    let mut f = Form::load(&skin, "Main").unwrap();
    f.layout((200, 100));
    assert_eq!(rect_of(&f, "Root"), Rect::new(0, 0, 200, 100));
    assert_eq!(rect_of(&f, "Top"), Rect::new(0, 0, 200, 20));
    assert_eq!(rect_of(&f, "Left"), Rect::new(0, 20, 30, 80));
    assert_eq!(rect_of(&f, "Client"), Rect::new(30, 20, 170, 80));
    // Mindestgröße ohne SizeMinimal an der Wurzel: Platzbedarf der Kinder
    assert_eq!(f.min_size(), (30, 20));
}

/// Weitere Regeln aus §2.2: Level, Ränder, unten/rechts, mehrere Client-Kinder, Min/Max.
#[test]
fn alignment_more() {
    let root = items(
        item("LayoutContainer", "Root", &[("SizeMinimal", "100,60")]),
        vec![
            item(
                "LayoutContainer",
                "T2",
                &[("SizeMinimal", "0,5"), ("AlignmentLevel", "2")],
            ),
            item(
                "LayoutContainer",
                "T1",
                &[
                    ("SizeMinimal", "0,10"),
                    ("AlignmentLevel", "1"),
                    ("AlignmentMargins", "1,2,3,4"),
                ],
            ),
            item(
                "LayoutContainer",
                "B",
                &[("Alignment", "laBottom"), ("SizeMinimal", "0,7")],
            ),
            item(
                "LayoutContainer",
                "R",
                &[
                    ("Alignment", "laRight"),
                    ("SizeMinimal", "8,0"),
                    ("SizeMaximal", "0,20"),
                ],
            ),
            item(
                "LayoutContainer",
                "C1",
                &[("Alignment", "laClient"), ("SizeMinimal", "10,0")],
            ),
            item(
                "LayoutContainer",
                "C2",
                &[
                    ("Alignment", "laClient"),
                    ("SizeMinimal", "20,0"),
                    ("AllowResizeByWidth", "False"),
                ],
            ),
            item(
                "LayoutContainer",
                "C3",
                &[("Alignment", "laClient"), ("Visible", "False")],
            ),
        ],
    );
    let mut root = root;
    // Client-Kinder nebeneinander
    root.children[0].children.push(
        Element::new("property")
            .attr("name", "LayoutDirection")
            .attr("value", "ldHorizontal"),
    );
    let skin = skin_with(root, vec![]);
    let mut f = Form::load(&skin, "Main").unwrap();
    assert_eq!(f.min_size(), (100, 60));
    f.layout((100, 60));
    // T1 (Level 1) liegt am Rand, mit Rändern 1,2,3,4
    assert_eq!(rect_of(&f, "T1"), Rect::new(1, 2, 96, 10));
    assert_eq!(rect_of(&f, "T2"), Rect::new(0, 16, 100, 5));
    assert_eq!(rect_of(&f, "B"), Rect::new(0, 53, 100, 7));
    // R: quer zur Ausrichtung volle Höhe trotz SizeMaximal 0,20 (skin-layout.md v0.14 §2.2
    // Schritt 4; vorher auf 20 begrenzt)
    assert_eq!(rect_of(&f, "R"), Rect::new(92, 21, 8, 32));
    // Rest 92×32: C2 fest 20, C1 bekommt den Rest
    assert_eq!(rect_of(&f, "C1"), Rect::new(0, 21, 72, 32));
    assert_eq!(rect_of(&f, "C2"), Rect::new(72, 21, 20, 32));
    assert!(!f.find("C3").unwrap().visible);
}

/// Testfall 2: PlaceInfo-Tabelle mit W = 300.
#[test]
fn place_info_table() {
    let p = |a: [bool; 4]| PlaceInfo {
        anchors: a,
        margins: [100, 5, 100, 5],
        size: (50, 10),
    };
    let w = (300, 40);
    // L
    assert_eq!(
        p([true, true, false, false]).place(w),
        Rect::new(100, 5, 50, 10)
    );
    // R
    assert_eq!(
        p([false, true, true, false]).place(w),
        Rect::new(150, 5, 50, 10)
    );
    // L+R: dehnen
    assert_eq!(
        p([true, true, true, false]).place(w),
        Rect::new(100, 5, 100, 10)
    );
    // keiner: symmetrisch, Entwurfsbreite 250 → x = 125 (Beispiel der Spec)
    assert_eq!(
        p([false, true, false, false]).place(w),
        Rect::new(125, 5, 50, 10)
    );
    // senkrecht: O+U dehnen, keiner symmetrisch (abrunden)
    assert_eq!(
        p([true, true, false, true]).place(w),
        Rect::new(100, 5, 50, 30)
    );
    assert_eq!(
        p([true, false, false, false]).place((300, 41)),
        Rect::new(100, 15, 50, 10)
    );
    // negative Breite → 0
    assert_eq!(p([true, true, true, false]).place((150, 40)).w, 0);
    // im Formular: Steuerelemente relativ zum Elternobjekt, verschachtelt
    let root = controls(
        item("LayoutContainer", "Root", &[("Alignment", "laClient")]),
        vec![controls(
            control("Panel", "P", ("1,1,1,1", "10,10,10,10", "0,0"), &[]),
            vec![control(
                "Button",
                "Btn",
                ("0,1,0,0", "100,0,100,0", "50,10"),
                &[],
            )],
        )],
    );
    let skin = skin_with(root, vec![]);
    let mut f = Form::load(&skin, "Main").unwrap();
    f.layout((320, 60));
    assert_eq!(rect_of(&f, "P"), Rect::new(10, 10, 300, 40));
    assert_eq!(rect_of(&f, "Btn"), Rect::new(10 + 125, 10, 50, 10));
}

/// Testfall 5: ClipChildren beschneidet Kinder auf das eigene Rechteck.
#[test]
fn clip_children() {
    for clip in [true, false] {
        let red = ("Color", "-65536"); // 0xFFFF0000, vorzeichenbehaftet (skin-resources.md §3.2)
        let child = controls(
            item(
                "LayoutContainer",
                "Box",
                &[
                    ("Alignment", "laLeft"),
                    ("SizeMinimal", "50,0"),
                    ("ClipChildren", if clip { "True" } else { "False" }),
                ],
            ),
            vec![control(
                "Panel",
                "Over",
                ("1,1,0,0", "40,0,0,0", "30,20"),
                &[red],
            )],
        );
        let root = items(
            item("LayoutContainer", "Root", &[("SizeMinimal", "100,20")]),
            vec![child],
        );
        let skin = skin_with(root, vec![]);
        let mut f = Form::load(&skin, "Main").unwrap();
        f.layout(f.min_size());
        assert_eq!(rect_of(&f, "Over"), Rect::new(40, 0, 30, 20));
        let mut s = Surface::new(100, 20).unwrap();
        f.render(&mut s);
        assert_eq!(s.pixel(45, 5), Some([0, 0, 255, 255]));
        let outside = s.pixel(60, 5).unwrap();
        if clip {
            assert_eq!(outside, [0; 4], "beschnitten");
        } else {
            assert_eq!(outside, [0, 0, 255, 255], "nicht beschnitten");
        }
    }
}

/// Synthetisches ACS5 mit kleinem Formular: Farbe, 9-Slice über Bildsatz, Button-Einzelbild 0,
/// gekachelte Textur, Z-Reihenfolge; Vergleich mit erwarteten Pixeln.
#[test]
fn render_synthetic_acs5() {
    // 6×6, Ränder 2: B = 40·x, G = 40·y, R = 200
    let nine = image(6, 6, 1, [2; 4], StretchMode::Stretch, |x, y| {
        [(x * 40) as u8, (y * 40) as u8, 200, 255]
    });
    // Button: 2 Einzelbilder 4×4 nebeneinander; 0 = grün, 1 = rot
    let btn = image(8, 4, 2, [0; 4], StretchMode::Stretch, |x, _| {
        if x < 4 {
            [0, 255, 0, 255]
        } else {
            [0, 0, 255, 255]
        }
    });
    // 2×1 gekachelt: schwarz/weiß, halbtransparent weiß
    let stripe = image(2, 1, 1, [0; 4], StretchMode::Tile, |x, _| {
        if x == 0 {
            [0, 0, 0, 255]
        } else {
            [128, 128, 128, 128]
        }
    });
    let set = ImageSet {
        variants: vec![
            ImageSetVariant {
                dpi: 96,
                image: "Bg.Skin".into(),
            },
            ImageSetVariant {
                dpi: 120,
                image: "Bg.Skin-120".into(),
            },
        ],
    };
    let big = image(9, 9, 1, [0; 4], StretchMode::Stretch, |_, _| [9, 9, 9, 255]);
    let root = controls(
        items(
            item(
                "LayoutContainer",
                "Root",
                &[("SizeMinimal", "40,30"), ("Color", "-16776961")], // 0xFF0000FF
            ),
            vec![
                item(
                    "LayoutTexture",
                    "Tex",
                    &[
                        ("Alignment", "laClient"),
                        ("AlignmentMargins", "1,1,1,1"),
                        ("Texture", "Bg.Skin"),
                    ],
                ),
                item(
                    "LayoutTexture",
                    "Stripe",
                    &[
                        ("Alignment", "laBottom"),
                        ("SizeMinimal", "0,1"),
                        ("Texture", "Stripe"),
                    ],
                ),
            ],
        ),
        vec![
            control(
                "Button",
                "Btn",
                ("0,0,1,1", "0,0,10,10", "4,4"),
                &[("Skin", "Btn")],
            ),
            // ZOrder: wird unter dem Button gezeichnet, obwohl später im Dokument
            control(
                "Panel",
                "Under",
                ("0,0,1,1", "0,0,9,9", "6,6"),
                &[("Color", "-1"), ("ZOrder", "-1")],
            ),
        ],
    );
    let res = |kind, name: &str, data: Vec<u8>| Resource {
        kind,
        name: name.into(),
        data,
    };
    let skin = skin_with(
        root,
        vec![
            res(ResourceKind::Image, "Bg.Skin", nine.clone()),
            res(ResourceKind::Image, "Bg.Skin-120", big),
            res(
                ResourceKind::ImageSet,
                "Bg.Skin",
                write_sxml(&set.to_element()).unwrap(),
            ),
            res(ResourceKind::Image, "Btn", btn),
            res(ResourceKind::Image, "Stripe", stripe),
        ],
    );
    let file = write_acs5(&skin, &[3u8; 16]).unwrap().data;
    // Für skin-render (nur eigene synthetische Datei)
    if let Ok(p) = std::env::var("JAM_SKIN_ENGINE_TEST_OUT") {
        std::fs::write(p, &file).unwrap();
    }
    let skin = read_skin(&file).unwrap().skin;
    let mut f = Form::load(&skin, "Main").unwrap();
    assert!(f.warnings().is_empty(), "{:?}", f.warnings());
    let size = f.min_size();
    assert_eq!(size, (40, 30));
    f.layout(size);
    assert_eq!(rect_of(&f, "Stripe"), Rect::new(0, 29, 40, 1));
    assert_eq!(rect_of(&f, "Tex"), Rect::new(1, 1, 38, 27));
    assert_eq!(rect_of(&f, "Btn"), Rect::new(26, 16, 4, 4));
    let mut s = Surface::new(size.0, size.1).unwrap();
    f.render(&mut s);
    let blue = [255, 0, 0, 255];
    let px = |x, y| s.pixel(x, y).unwrap();
    // Wurzelfarbe am Rand
    assert_eq!(px(0, 0), blue);
    assert_eq!(px(39, 15), blue);
    // 9-Slice: Ecken unverändert (96-dpi-Variante, nicht „Bg.Skin-120“)
    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        assert_eq!(
            px(1 + dx, 1 + dy),
            [(dx * 40) as u8, (dy * 40) as u8, 200, 255]
        );
        assert_eq!(
            px(37 + dx, 26 + dy),
            [(160 + dx * 40) as u8, (160 + dy * 40) as u8, 200, 255]
        );
    }
    // Mitte aus dem Innenbereich (2..4)
    let c = px(20, 14);
    assert!((80..=120).contains(&c[0]) && (80..=120).contains(&c[1]));
    // Button Einzelbild 0 (grün), über „Under“ (weiß, ZOrder -1)
    for y in 16..20 {
        for x in 26..30 {
            assert_eq!(px(x, y), [0, 255, 0, 255]);
        }
    }
    assert_eq!(px(25, 15), [255, 255, 255, 255]);
    // gekachelte Leiste unten: schwarz, dann halbtransparentes Weiß über Blau
    assert_eq!(px(0, 29), [0, 0, 0, 255]);
    assert_eq!(px(1, 29), [128 + 127, 128, 128, 255]);
    assert_eq!(px(2, 29), [0, 0, 0, 255]);
    // PNG-Ausgabe möglich
    assert!(s.to_png().unwrap().starts_with(b"\x89PNG"));
}

/// Fehlerfälle beim Laden.
#[test]
fn load_errors() {
    let skin = skin_with(
        item("LayoutContainer", "Root", &[("Texture", "Fehlt")]),
        vec![],
    );
    assert!(matches!(
        Form::load(&skin, "Nope"),
        Err(EngineError::NotFound(_))
    ));
    let f = Form::load(&skin, "main").unwrap();
    assert_eq!(f.warnings().len(), 1);
    let mut s = skin.clone();
    s.resources[0].data = write_sxml(&Element::new("layout")).unwrap();
    assert!(matches!(
        Form::load(&s, "Main"),
        Err(EngineError::Invalid(_))
    ));
    s.resources[0].data = b"kaputt".to_vec();
    assert!(Form::load(&s, "Main").is_err());
}
