//! `docs/spec/skin-layout.md` v0.8: mehrere Objekte oberster Ebene (§7.8, Testfall 13),
//! skinweite Objektnamen (§7.9, Testfall 14), Einzelbilder von Schaltflächen (§7.10,
//! Testfall 15) und `skin-data-providers.md` v0.5 §10. Alle Daten synthetisch.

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

fn link(source: &str, pin: &str, target: &str, expr: &str) -> Element {
    let mut l = Element::new("link")
        .attr("Source", source)
        .attr("SourcePin", pin)
        .attr("TargetPin", target);
    if !expr.is_empty() {
        l = l.attr("Expression", expr);
    }
    l
}

fn bindings(links: Vec<Element>) -> Element {
    let mut b = Element::new("property").attr("name", "Bindings");
    b.children = links;
    b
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

fn control(class: &str, name: &str, list: &[(&str, &str)], extra: Vec<Element>) -> Element {
    let mut p = props(list, extra);
    p.children.insert(
        0,
        Element::new("property")
            .attr("name", "PlaceInfo")
            .attr("anchors", "1,1,0,0")
            .attr("margins", "0,0,0,0")
            .attr("Size", "10,10"),
    );
    Element::new("control")
        .attr("class", class)
        .attr("name", name)
        .child(p)
}

/// `layout` mit Objekten oberster Ebene und Steuerelementen.
fn layout(items: Vec<Element>, controls: Vec<Element>) -> Element {
    let mut l = Element::new("layout");
    if !items.is_empty() {
        l = with(l, "items", items);
    }
    if !controls.is_empty() {
        l = with(l, "controls", controls);
    }
    l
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

fn rect(f: &Form, n: &str) -> Rect {
    f.find(n).unwrap_or_else(|| panic!("{n}")).rect
}

fn visible(f: &Form, n: &str) -> bool {
    f.find(n).unwrap_or_else(|| panic!("{n}")).visible
}

/// Testfall 13: `layout` als Wurzel-Container mit drei Objekten oberster Ebene.
#[test]
fn case13_multiple_top_level_objects() {
    let doc = layout(
        vec![
            item("LayoutContainer", "A", &[("SizeMinimal", "0,20")], vec![]),
            item(
                "LayoutContainer",
                "B",
                &[("Alignment", "laClient"), ("SizeMinimal", "100,50")],
                vec![],
            ),
            item(
                "LayoutContainer",
                "C",
                &[("Alignment", "laBottom"), ("SizeMinimal", "0,10")],
                vec![],
            ),
        ],
        // Steuerelemente direkt unter `layout` liegen im Wurzel-Container
        vec![control("Panel", "P", &[("Color", "-65536")], vec![])],
    );
    let s = skin(vec![("Main", doc)], vec![]);
    let mut f = Form::load(&s, "Main").unwrap();
    assert!(f.warnings().is_empty(), "{:?}", f.warnings());
    assert_eq!(f.min_size(), (100, 80));
    f.layout((100, 80));
    assert_eq!(rect(&f, "A"), Rect::new(0, 0, 100, 20));
    assert_eq!(rect(&f, "B"), Rect::new(0, 20, 100, 50));
    assert_eq!(rect(&f, "C"), Rect::new(0, 70, 100, 10));
    assert_eq!(rect(&f, "P"), Rect::new(0, 0, 10, 10));
    assert_eq!(f.nodes()[0].class, "layout");
    // größer: B wächst, A und C behalten ihre Höhe
    f.layout((120, 100));
    assert_eq!(rect(&f, "B"), Rect::new(0, 20, 120, 70));
    assert_eq!(rect(&f, "C"), Rect::new(0, 90, 120, 10));
}

/// §7.8: ein einziges Kind – volle Breite, Wunschhöhe; layout-Attribute gelten für die Wurzel.
#[test]
fn single_top_level_object_and_layout_attributes() {
    let mut doc = layout(
        vec![item(
            "LayoutContainer",
            "Only",
            &[("SizeMinimal", "40,30"), ("SizeMaximal", "60,0")],
            vec![],
        )],
        vec![],
    );
    doc = doc.attr("AllowResizeByHeight", "False");
    let s = skin(vec![("Main", doc)], vec![]);
    let mut f = Form::load(&s, "Main").unwrap();
    assert_eq!(f.min_size(), (40, 30));
    assert_eq!(f.max_size(), (Some(60), Some(30)));
    f.layout((50, 30));
    assert_eq!(rect(&f, "Only"), Rect::new(0, 0, 50, 30));
    // ohne item und control: Fehler
    let s = skin(vec![("Main", Element::new("layout"))], vec![]);
    assert!(Form::load(&s, "Main").is_err());
}

/// Testfall 14: Quelle in einem anderen Formular, im Ruhezustand jenes Formulars.
#[test]
fn case14_cross_form_sources() {
    let vis = |name: &str, source: &str| {
        item(
            "LayoutContainer",
            name,
            &[("SizeMinimal", "5,5")],
            vec![bindings(vec![link(source, "Visibility", "Visibility", "")])],
        )
    };
    let main = layout(
        vec![
            vis("ShowP1", "P1"),
            vis("ShowP2", "p2"),
            vis("ShowDup", "Dup"),
            // Quelle gibt es nirgends: bleibt sichtbar
            vis("ShowNone", "Nirgends"),
        ],
        vec![],
    );
    let f2 = layout(
        vec![with(
            item("LayoutTabbedGroup", "G", &[], vec![]),
            "items",
            vec![
                item("LayoutContainer", "P1", &[], vec![]),
                item("LayoutContainer", "P2", &[], vec![]),
            ],
        )],
        vec![],
    );
    // F3 nach F2: Dup ist in F2 unsichtbar, in F3 sichtbar → F2 gilt (Schema-Reihenfolge)
    let f3 = layout(
        vec![
            item("LayoutContainer", "Dup", &[], vec![]),
            // Rückverweis ins Hauptformular: kein Zyklus
            vis("Back", "ShowP1"),
        ],
        vec![],
    );
    let f2 = {
        let mut f2 = f2;
        let items = f2.children.iter_mut().find(|c| c.name == "items").unwrap();
        items.children.push(item(
            "LayoutContainer",
            "Dup",
            &[("Visible", "False")],
            vec![],
        ));
        f2
    };
    let s = skin(vec![("Main", main), ("F2", f2), ("F3", f3)], vec![]);
    let f = Form::load(&s, "Main").unwrap();
    assert!(visible(&f, "ShowP1"));
    assert!(!visible(&f, "ShowP2"));
    assert!(!visible(&f, "ShowDup"));
    assert!(visible(&f, "ShowNone"));
    let names: Vec<&str> = f
        .foreign_objects()
        .iter()
        .map(|o| o.name.as_str())
        .collect();
    assert_eq!(names, ["P1", "P2", "Dup"]);
    assert!(f.foreign_objects().iter().all(|o| o.form == "F2"));
    // auch das andere Formular lässt sich laden und sieht das Hauptformular
    let f3 = Form::load(&s, "F3").unwrap();
    assert!(visible(&f3, "Back"));
}

/// Vier Einzelbilder 1×1 nebeneinander in den Farben `colors` (BGRA).
fn frames(colors: &[[u8; 4]]) -> Vec<u8> {
    let data: Vec<u8> = colors.iter().flatten().copied().collect();
    let img = SkinImage {
        source: ImageFormat::Aclimg32,
        version: 1,
        pixels: Some(Pixels {
            format: Pixels::detect_format(&data),
            width: colors.len() as u32,
            height: 1,
            data,
            compressed: true,
        }),
        layout: Some(Layout {
            orientation: Orientation::Horizontal,
            frame_count: colors.len() as u32,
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
    write_aclimg32(&img).unwrap()
}

/// Farbe für Einzelbild k (eindeutig, deckend).
fn color(k: u8) -> [u8; 4] {
    [k * 20, 255 - k * 20, 100, 255]
}

/// Steuerelement 10×10 an x.
fn placed(class: &str, name: &str, x: i32, list: &[(&str, &str)], extra: Vec<Element>) -> Element {
    let mut c = control(class, name, list, extra);
    let p = &mut c.children[0].children[0];
    *p = Element::new("property")
        .attr("name", "PlaceInfo")
        .attr("anchors", "1,1,0,0")
        .attr("margins", format!("{x},0,0,0"))
        .attr("Size", "10,10");
    c
}

/// Testfall 15 und weitere Fälle aus §7.10: Einzelbild nach State und Verfügbarkeit.
#[test]
fn case15_button_frames() {
    let res = |name: &str, n: u8| Resource {
        kind: ResourceKind::Image,
        name: name.into(),
        data: frames(&(0..n).map(color).collect::<Vec<_>>()),
    };
    let act = |source: &str, pin: &str| bindings(vec![link(source, pin, "Action", "")]);
    // (Name, Klasse, Bild, Zusatzeigenschaften, Bindings, erwartetes Einzelbild)
    type Case<'a> = (
        &'a str,
        &'a str,
        &'a str,
        Vec<(&'a str, &'a str)>,
        Vec<Element>,
        u8,
    );
    let cases: Vec<Case> = vec![
        // Testfall 15: Blättern einer Registerleiste nicht verfügbar → Bild 3
        (
            "Scroll",
            "Button",
            "Four",
            vec![],
            vec![act("X", "ScrollDown")],
            3,
        ),
        ("Plain", "Button", "Four", vec![], vec![], 0),
        (
            "Play",
            "Button",
            "Four",
            vec![],
            vec![act("acPlayerPlay", "Action")],
            0,
        ),
        (
            "Radio",
            "Button",
            "Four",
            vec![],
            vec![act("acPlayerRadioCapture", "Action")],
            3,
        ),
        (
            "NoAccess",
            "Button",
            "Four",
            vec![],
            vec![bindings(vec![link(
                "prvPlayerState",
                "State",
                "Accessibility",
                "",
            )])],
            3,
        ),
        // Umschalter mit 8 Bildern: Zustand 1 aus dem Zähler → Gruppe 1
        (
            "Toggle",
            "Switch",
            "Eight",
            vec![],
            vec![bindings(vec![link("Z", "Position", "State", "")])],
            4,
        ),
        // dazu nicht verfügbar über eine Registerleiste in einem anderen Formular
        (
            "ToggleOff",
            "Switch",
            "Eight",
            vec![],
            vec![bindings(vec![
                link("Z", "Position", "State", ""),
                link("Y", "ScrollUp", "Action", ""),
            ])],
            7,
        ),
        // Zustand außerhalb (Gruppe 6 fehlt): Gruppe 0 (BUG-144, §5 v0.11; vorher die
        // letzte Gruppe)
        (
            "High",
            "Switch",
            "Eight",
            vec![],
            vec![bindings(vec![link("Z", "Position", "State", "Value + 5")])],
            0,
        ),
        // BUG-144 (§5 v0.11, M5 `Skinopt`): 7 Bilder → Gruppe zu 4, Gruppe 1 unvollständig:
        // `State` 1 wirkt nicht – verfügbar Bild 0, nicht verfügbar Bild 3
        (
            "Seven",
            "Switch",
            "SevenImg",
            vec![],
            vec![bindings(vec![link("Z", "Position", "State", "")])],
            0,
        ),
        (
            "SevenOff",
            "Switch",
            "SevenImg",
            vec![],
            vec![bindings(vec![
                link("Z", "Position", "State", ""),
                link("Y", "ScrollUp", "Action", ""),
            ])],
            3,
        ),
        // 12 Bilder → Gruppen zu 4: Zustand 2 → Bild 8 (unverändert)
        (
            "Twelve",
            "Switch",
            "TwelveImg",
            vec![],
            vec![bindings(vec![link("Z", "Position", "State", "Value + 1")])],
            8,
        ),
        // 5 Bilder → eine Gruppe zu 4: nicht verfügbar Bild 3 (vorher Gruppen zu 3: Bild 0)
        (
            "Five",
            "Button",
            "FiveImg",
            vec![],
            vec![act("X", "ScrollUp")],
            3,
        ),
        // 2 Bilder: kein Bild „nicht verfügbar“ → Bild 0 (unverändert)
        (
            "Two",
            "Button",
            "TwoImg",
            vec![],
            vec![act("X", "ScrollUp")],
            0,
        ),
        // 6 Bilder → Gruppen zu 3, kein Bild „nicht verfügbar“
        (
            "Six",
            "Button",
            "Six",
            vec![],
            vec![act("X", "ScrollUp")],
            0,
        ),
        // FramesPerState 6 → eine Gruppe mit Bild „nicht verfügbar“
        (
            "SixFps",
            "Button",
            "Six",
            vec![("FramesPerState", "6")],
            vec![act("X", "ScrollUp")],
            3,
        ),
    ];
    let mut controls = vec![placed("TabControl", "X", 0, &[], vec![])];
    for (k, (name, class, skin, list, extra, _)) in cases.iter().enumerate() {
        let mut l = vec![("Skin", *skin)];
        l.extend(list.iter().copied());
        controls.push(placed(class, name, 10 * k as i32, &l, extra.clone()));
    }
    let width = 10 * cases.len();
    let main = layout(
        vec![with(
            item(
                "LayoutContainer",
                "Bar",
                &[
                    ("Alignment", "laClient"),
                    ("SizeMinimal", &format!("{width},10")),
                ],
                vec![],
            ),
            "controls",
            controls,
        )],
        vec![],
    );
    let other = layout(
        vec![with(
            item("LayoutContainer", "Holder", &[], vec![]),
            "controls",
            vec![control("PlaylistTabs", "Y", &[], vec![])],
        )],
        vec![],
    );
    let mut s = skin(
        vec![("Main", main), ("Other", other)],
        vec![
            res("Four", 4),
            res("Eight", 8),
            res("Six", 6),
            res("SevenImg", 7),
            res("TwelveImg", 12),
            res("FiveImg", 5),
            res("TwoImg", 2),
        ],
    );
    let schema = Element::new("skin")
        .child(
            Element::new("forms")
                .child(Element::new("form").attr("name", "Main"))
                .child(Element::new("form").attr("name", "Other")),
        )
        .child(
            Element::new("providers").child(
                Element::new("provider")
                    .attr("name", "Z")
                    .attr("class", "LogicalOperatorCounter")
                    .child(props(&[("Module", "2"), ("PositionDefault", "1")], vec![])),
            ),
        );
    s.resources[0].data = write_sxml(&schema).unwrap();
    let mut f = Form::load(&s, "Main").unwrap();
    let size = f.min_size();
    assert_eq!(size, (width as u32, 10));
    f.layout(size);
    let mut surf = Surface::new(size.0, size.1).unwrap();
    f.render(&mut surf);
    for (k, (name, _, _, _, _, want)) in cases.iter().enumerate() {
        assert_eq!(
            surf.pixel(10 * k as i32 + 5, 5),
            Some(color(*want)),
            "{name}: Einzelbild {want}"
        );
    }
    assert!(!f.find("Scroll").unwrap().available);
    assert!(f.find("Plain").unwrap().available);
}
