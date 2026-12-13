//! `docs/spec/skin-layout.md` v0.9: Höchstgröße aus den Kindern (§7.11, Testfälle 16 und 17),
//! eingebettete Formulare in `LayoutDockSite` (§7.12, Testfälle 18 und 19) und
//! `skin-data-providers.md` v0.6 §10 (`<Formular>.Visible`). Alle Daten synthetisch.

use jam_render::{Rect, Surface};
use jam_skin_engine::Form;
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

fn layout(items: Vec<Element>) -> Element {
    with(Element::new("layout"), "items", items)
}

/// `AllowedForms` in der Form aus `skin-migration.md` §4.6.
fn allowed_forms(default: &str) -> Element {
    Element::new("property")
        .attr("name", "AllowedForms")
        .attr("value", default)
        .attr("default", default)
        .child(Element::new("form").attr("name", default))
}

fn visibility_link(source: &str, pin: &str, expr: &str) -> Element {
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

/// Skin mit Schema (Formulare in dieser Reihenfolge, optional `InitialSize`) und Formularen.
fn skin(forms: Vec<(&str, Element)>, initial: &[(&str, &str)]) -> Skin {
    let mut f = Element::new("forms");
    for (name, _) in &forms {
        let mut form = Element::new("form").attr("name", *name);
        if let Some((_, v)) = initial.iter().find(|(n, _)| n == name) {
            form = form.child(props(&[("InitialSize", v)], vec![]));
        }
        f = f.child(form);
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
    s
}

fn rect(f: &Form, n: &str) -> Rect {
    f.find(n).unwrap_or_else(|| panic!("{n}")).rect
}

fn pixel(s: &Surface, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * s.width() + x) * 4) as usize;
    let d = s.data();
    [d[i], d[i + 1], d[i + 2], d[i + 3]]
}

/// Testfall 16: festbreites `laTop`-Objekt begrenzt die Fensterbreite.
#[test]
fn case16_max_size_from_fixed_width_top() {
    let doc = layout(vec![
        item(
            "LayoutContainer",
            "A",
            &[("SizeMinimal", "300,50"), ("AllowResizeByWidth", "False")],
            vec![],
        ),
        item(
            "LayoutContainer",
            "B",
            &[("Alignment", "laClient"), ("SizeMinimal", "100,100")],
            vec![],
        ),
    ]);
    let s = skin(vec![("Main", doc)], &[("Main", "900,600")]);
    let mut f = Form::load(&s, "Main").unwrap();
    assert_eq!(f.max_size(), (Some(300), None));
    let size = f.initial_size();
    assert_eq!(size, (300, 600));
    f.layout(size);
    assert_eq!(rect(&f, "A"), Rect::new(0, 0, 300, 50));
    assert_eq!(rect(&f, "B"), Rect::new(0, 50, 300, 550));
}

/// Testfall 17: `laClient`-Kind mit `SizeMaximal` plus `laTop`-Kind der Höhe 20.
#[test]
fn case17_max_size_from_client() {
    let doc = layout(vec![
        item(
            "LayoutContainer",
            "T",
            &[("SizeMinimal", "0,20"), ("AllowResizeByHeight", "False")],
            vec![],
        ),
        item(
            "LayoutContainer",
            "C",
            &[
                ("Alignment", "laClient"),
                ("SizeMinimal", "50,50"),
                ("SizeMaximal", "400,300"),
            ],
            vec![],
        ),
    ]);
    let s = skin(vec![("Main", doc)], &[("Main", "1000,1000")]);
    let mut f = Form::load(&s, "Main").unwrap();
    assert_eq!(f.max_size(), (Some(400), Some(320)));
    assert_eq!(f.initial_size(), (400, 320));
    f.layout((400, 320));
    assert_eq!(rect(&f, "C"), Rect::new(0, 20, 400, 300));
}

/// Begrenzung durch Ränder und tiefer im Baum; unsichtbare Kinder begrenzen nicht.
#[test]
fn max_size_margins_nested_and_invisible() {
    let inner = with(
        item("LayoutContainer", "Outer", &[], vec![]),
        "items",
        vec![item(
            "LayoutContainer",
            "Inner",
            &[("SizeMinimal", "80,10"), ("SizeMaximal", "120,0")],
            vec![],
        )],
    );
    let doc = layout(vec![
        inner,
        item(
            "LayoutContainer",
            "M",
            &[
                ("SizeMinimal", "10,10"),
                ("AlignmentMargins", "5,0,7,0"),
                ("SizeMaximal", "200,0"),
            ],
            vec![],
        ),
        item(
            "LayoutContainer",
            "Hidden",
            &[
                ("SizeMinimal", "10,10"),
                ("SizeMaximal", "20,0"),
                ("Visible", "False"),
            ],
            vec![],
        ),
    ]);
    let s = skin(vec![("Main", doc)], &[]);
    let f = Form::load(&s, "Main").unwrap();
    // Outer (laTop) erbt die Grenze von Inner (laTop): 120; M: 200 + 5 + 7
    assert_eq!(f.max_size(), (Some(120), None));
}

/// Testfall 18: Das Formular im Dock-Bereich wird in dessen Rechteck gezeichnet.
#[test]
fn case18_dock_site_embeds_form() {
    let f1 = layout(vec![item(
        "LayoutDockSite",
        "Dock",
        &[("Alignment", "laClient")],
        vec![allowed_forms("f2")],
    )]);
    let f2 = with(
        layout(vec![item(
            "LayoutContainer",
            "F2Root",
            &[("Alignment", "laClient"), ("Color", "-16776961")],
            vec![],
        )]),
        "controls",
        vec![Element::new("control")
            .attr("class", "Panel")
            .attr("name", "F2Panel")
            .child(
                Element::new("properties")
                    .child(
                        Element::new("property")
                            .attr("name", "PlaceInfo")
                            .attr("anchors", "1,1,0,0")
                            .attr("margins", "4,6,0,0")
                            .attr("Size", "10,10"),
                    )
                    .child(prop("Color", "-65536")),
            )],
    );
    let s = skin(vec![("F1", f1), ("F2", f2)], &[]);
    let mut f = Form::load(&s, "F1").unwrap();
    assert!(f.warnings().is_empty(), "{:?}", f.warnings());
    // F2 öffnet kein eigenes Fenster, es ist im Dock-Bereich eingebettet
    assert_eq!(f.docked_form_names(), vec!["F2"]);
    f.layout((200, 100));
    let dock = f
        .nodes()
        .iter()
        .position(|n| n.class == "LayoutDockSite")
        .unwrap();
    let embedded = f.docked_form(dock).expect("eingebettet");
    assert!(embedded.is_embedded());
    // Rechtecke des eingebetteten Formulars: absolut im Fenster von F1
    assert_eq!(rect(embedded, "F2Root"), Rect::new(0, 0, 200, 100));
    assert_eq!(rect(embedded, "F2Panel"), Rect::new(4, 6, 10, 10));
    let mut sf = Surface::new(200, 100).unwrap();
    f.render(&mut sf);
    // BGRA: Blau füllt den Dock-Bereich, Rot vom Panel
    assert_eq!(pixel(&sf, 0, 0), [255, 0, 0, 255]);
    assert_eq!(pixel(&sf, 199, 99), [255, 0, 0, 255]);
    assert_eq!(pixel(&sf, 5, 7), [0, 0, 255, 255]);
}

/// Eingebettetes Formular an einem Dock-Bereich, der nicht bei (0,0) liegt; der unsichtbare
/// Dock-Bereich zeigt nichts.
#[test]
fn dock_site_offset_and_invisible() {
    let make = |dock_visible: &str| {
        let f1 = layout(vec![
            item(
                "LayoutContainer",
                "Top",
                &[("SizeMinimal", "0,30"), ("AllowResizeByHeight", "False")],
                vec![],
            ),
            item(
                "LayoutDockSite",
                "Dock",
                &[("Alignment", "laClient"), ("Visible", dock_visible)],
                vec![allowed_forms("F2")],
            ),
        ]);
        let f2 = layout(vec![item(
            "LayoutContainer",
            "F2Root",
            &[("Alignment", "laClient"), ("Color", "-16776961")],
            vec![],
        )]);
        let s = skin(vec![("F1", f1), ("F2", f2)], &[]);
        let mut f = Form::load(&s, "F1").unwrap();
        f.layout((100, 80));
        let mut sf = Surface::new(100, 80).unwrap();
        f.render(&mut sf);
        (f, sf)
    };
    let (f, sf) = make("True");
    let dock = f
        .nodes()
        .iter()
        .position(|n| n.class == "LayoutDockSite")
        .unwrap();
    assert_eq!(
        rect(f.docked_form(dock).unwrap(), "F2Root"),
        Rect::new(0, 30, 100, 50)
    );
    assert_eq!(pixel(&sf, 0, 29), [0, 0, 0, 0]);
    assert_eq!(pixel(&sf, 0, 30), [255, 0, 0, 255]);
    let (_, sf) = make("False");
    assert_eq!(pixel(&sf, 0, 30), [0, 0, 0, 0]);
}

/// Testfall 19 (v0.12): Wunschgröße des Docks = Mindestgröße von F2 im angedockten Zustand
/// minus `ContentExtends`; `SizeMinimal` des Docks zählt nicht.
#[test]
fn case19_dock_preferred_size() {
    let f1 = layout(vec![item(
        "LayoutDockSite",
        "Dock",
        &[
            ("Alignment", "laClient"),
            ("SizeMinimal", "50,50"),
            ("ContentExtends", "2,4,8,16"),
        ],
        vec![allowed_forms("F2")],
    )]);
    let f2 = layout(vec![
        // Titelleiste, angedockt ausgeblendet: zählt nicht mit
        item(
            "LayoutContainer",
            "Title",
            &[("SizeMinimal", "0,30")],
            vec![visibility_link("F2", "Docked", "NOT Value")],
        ),
        item(
            "LayoutContainer",
            "F2Root",
            &[("Alignment", "laClient"), ("SizeMinimal", "120,80")],
            vec![],
        ),
    ]);
    let s = skin(vec![("F1", f1), ("F2", f2)], &[]);
    let mut f = Form::load(&s, "F1").unwrap();
    let dock = f
        .nodes()
        .iter()
        .position(|n| n.class == "LayoutDockSite")
        .unwrap();
    assert_eq!(f.preferred_size(dock), (110, 60));
    assert_eq!(f.min_size(), (110, 60));
    // allein gerendert ist F2 mit Titelleiste 120×110
    let alone = Form::load(&s, "F2").unwrap();
    assert_eq!(alone.min_size(), (120, 110));
    f.layout((110, 60));
    assert_eq!(f.nodes()[dock].rect, Rect::new(0, 0, 110, 60));
    // F2 im um ContentExtends vergrößerten Rechteck: genau seine Mindestgröße
    let f2 = f.docked_form(dock).unwrap();
    assert_eq!(f2.nodes()[0].rect, Rect::new(-2, -4, 120, 80));
    assert!(!f2.find("Title").unwrap().visible);
}

/// Dock ohne eingebettetes Formular (kein `default`): `SizeMinimal` wie bei jedem
/// Hintergrundobjekt.
#[test]
fn dock_without_form_uses_size_minimal() {
    let f1 = layout(vec![item(
        "LayoutDockSite",
        "Dock",
        &[("Alignment", "laClient"), ("SizeMinimal", "50,40")],
        vec![],
    )]);
    let s = skin(vec![("F1", f1)], &[]);
    let f = Form::load(&s, "F1").unwrap();
    assert_eq!(f.min_size(), (50, 40));
}

/// `skin-data-providers.md` v0.6 §10: Formulare in sichtbaren Dock-Bereichen gelten als
/// sichtbar, im Hauptformular und im eingebetteten Formular selbst.
#[test]
fn docked_form_visible_pin() {
    let f1 = layout(vec![
        item(
            "LayoutDockSite",
            "Dock",
            &[("Alignment", "laClient")],
            vec![allowed_forms("ML")],
        ),
        item(
            "LayoutContainer",
            "IfShown",
            &[("SizeMinimal", "0,10")],
            vec![visibility_link("ML", "Visible", "")],
        ),
        item(
            "LayoutContainer",
            "IfOther",
            &[("SizeMinimal", "0,10")],
            vec![visibility_link("Other", "Visible", "")],
        ),
    ]);
    let ml = layout(vec![item(
        "LayoutContainer",
        "Self",
        &[("SizeMinimal", "10,10")],
        vec![visibility_link("ml", "Visible", "")],
    )]);
    let other = layout(vec![item(
        "LayoutContainer",
        "O",
        &[("SizeMinimal", "10,10")],
        vec![],
    )]);
    let s = skin(vec![("F1", f1), ("ML", ml), ("Other", other)], &[]);
    let mut f = Form::load(&s, "F1").unwrap();
    f.layout((100, 100));
    assert!(f.find("IfShown").unwrap().visible);
    assert!(!f.find("IfOther").unwrap().visible);
    let dock = f
        .nodes()
        .iter()
        .position(|n| n.class == "LayoutDockSite")
        .unwrap();
    assert!(f.docked_form(dock).unwrap().find("Self").unwrap().visible);
    // eigenständig geladen ist ML kein eingebettetes Formular: Visible = 0
    let mut alone = Form::load(&s, "ML").unwrap();
    alone.layout((10, 10));
    assert!(!alone.find("Self").unwrap().visible);
}

/// Ein Formular, das sich selbst eindockt, wird nicht rekursiv geladen.
#[test]
fn dock_cycle_is_skipped() {
    let f1 = layout(vec![item(
        "LayoutDockSite",
        "Dock",
        &[("Alignment", "laClient")],
        vec![allowed_forms("F1")],
    )]);
    let s = skin(vec![("F1", f1)], &[]);
    let f = Form::load(&s, "F1").unwrap();
    assert!(f.docked_form_names().is_empty());
    assert!(f.warnings().iter().any(|w| w.contains("Zyklus")));
}
