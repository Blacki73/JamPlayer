//! `docs/spec/skin-layout.md` v0.10: Pin `Docked` (§7.12, Testfall 20), `ldDefault`
//! (§2.1, Testfall 21 in der Fassung v0.11) und BUG-003 (Formulare für Quellen aus anderen
//! Formularen, §7.9, höchstens einmal laden). Testfall 19 (v0.10) steht in `layout_v09.rs`.
//! Alle Daten synthetisch.

use std::time::{Duration, Instant};

use jam_render::Rect;
use jam_skin_engine::{Form, FormLoader};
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

fn layout(items: Vec<Element>) -> Element {
    let mut c = Element::new("items");
    c.children = items;
    Element::new("layout").child(c)
}

fn allowed_forms(default: &str) -> Element {
    Element::new("property")
        .attr("name", "AllowedForms")
        .attr("value", default)
        .attr("default", default)
        .child(Element::new("form").attr("name", default))
}

fn bindings(links: Vec<(&str, &str, &str)>) -> Element {
    let mut b = Element::new("property").attr("name", "Bindings");
    b.children = links
        .into_iter()
        .map(|(source, pin, expr)| {
            let mut l = Element::new("link")
                .attr("Source", source)
                .attr("SourcePin", pin)
                .attr("TargetPin", "Visibility");
            if !expr.is_empty() {
                l = l.attr("Expression", expr);
            }
            l
        })
        .collect();
    b
}

fn skin(forms: Vec<(String, Element)>) -> Skin {
    let mut f = Element::new("forms");
    for (name, _) in &forms {
        f = f.child(Element::new("form").attr("name", name.as_str()));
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
            name,
            data: write_sxml(&doc).unwrap(),
        });
    }
    s
}

fn rect(f: &Form, n: &str) -> Rect {
    f.find(n).unwrap_or_else(|| panic!("{n}")).rect
}

/// F2 mit Container `T`, der bei `F2.Docked` ausgeblendet wird.
fn docked_skin() -> Skin {
    let f1 = layout(vec![item(
        "LayoutDockSite",
        "Dock",
        &[("Alignment", "laClient"), ("SizeMinimal", "50,50")],
        vec![allowed_forms("F2")],
    )]);
    let f2 = layout(vec![
        item(
            "LayoutContainer",
            "T",
            &[("SizeMinimal", "0,10")],
            vec![bindings(vec![("F2", "Docked", "NOT Value")])],
        ),
        item(
            "LayoutContainer",
            "Body",
            &[("Alignment", "laClient")],
            vec![],
        ),
    ]);
    skin(vec![("F1".into(), f1), ("F2".into(), f2)])
}

/// Testfall 20: `Docked` blendet die Titelleiste eines eingebetteten Formulars aus.
#[test]
fn case20_docked_pin() {
    let s = docked_skin();
    let mut f1 = Form::load(&s, "F1").unwrap();
    f1.layout((200, 100));
    let dock = f1
        .nodes()
        .iter()
        .position(|n| n.class == "LayoutDockSite")
        .unwrap();
    let f2 = f1.docked_form(dock).unwrap();
    assert!(!f2.find("T").unwrap().visible);
    assert_eq!(rect(f2, "Body"), Rect::new(0, 0, 200, 100));
    // im Hauptformular: F2.Docked = 1 (sichtbarer Dock-Bereich)
    let mut alone = Form::load(&s, "F2").unwrap();
    alone.layout((200, 100));
    assert!(alone.find("T").unwrap().visible);
    assert_eq!(rect(&alone, "Body"), Rect::new(0, 10, 200, 90));
}

/// `<Formular>.Docked` im Hauptformular; unsichtbarer Dock-Bereich und fremde Formulare: 0.
#[test]
fn docked_pin_in_main_form() {
    let make = |dock_visible: &str| {
        let f1 = layout(vec![
            item(
                "LayoutDockSite",
                "Dock",
                &[("Alignment", "laClient"), ("Visible", dock_visible)],
                vec![allowed_forms("F2")],
            ),
            item(
                "LayoutContainer",
                "IfDocked",
                &[("SizeMinimal", "0,10")],
                vec![bindings(vec![("F2", "Docked", "")])],
            ),
            item(
                "LayoutContainer",
                "IfOtherDocked",
                &[("SizeMinimal", "0,10")],
                vec![bindings(vec![("F3", "Docked", "")])],
            ),
        ]);
        let f2 = layout(vec![item("LayoutContainer", "X", &[], vec![])]);
        let f3 = layout(vec![item("LayoutContainer", "Y", &[], vec![])]);
        let s = skin(vec![
            ("F1".into(), f1),
            ("F2".into(), f2),
            ("F3".into(), f3),
        ]);
        let mut f = Form::load(&s, "F1").unwrap();
        f.layout((100, 100));
        (
            f.find("IfDocked").unwrap().visible,
            f.find("IfOtherDocked").unwrap().visible,
        )
    };
    assert_eq!(make("True"), (true, false));
    assert_eq!(make("False"), (false, false));
}

/// Testfall 21 (v0.11): `ldDefault` an der Wurzel nebeneinander, in einem `laLeft`-Container
/// untereinander (Hilfe-Regel, §2.1).
#[test]
fn case21_ld_default() {
    let client = |name: &str, size: &str| {
        item(
            "LayoutContainer",
            name,
            &[("Alignment", "laClient"), ("SizeMinimal", size)],
            vec![],
        )
    };
    // Wurzel: ldHorizontal
    let s = skin(vec![(
        "Main".into(),
        layout(vec![client("A", "100,50"), client("B", "60,50")]),
    )]);
    let mut f = Form::load(&s, "Main").unwrap();
    assert_eq!(f.min_size(), (160, 50));
    f.layout((200, 50));
    // Rest 40 im Verhältnis 100:60 (§2.2 v0.12; Testfall 21 nennt noch 120/80, Rückfrage 59)
    assert_eq!(rect(&f, "A"), Rect::new(0, 0, 125, 50));
    assert_eq!(rect(&f, "B"), Rect::new(125, 0, 75, 50));
    // laLeft-Container: untereinander; ein laClient-Kind darin erbt die berechnete Richtung
    let mut inner = Element::new("items");
    inner.children = vec![client("C", "50,100"), client("D", "50,60")];
    let left = item("LayoutContainer", "L", &[("Alignment", "laLeft")], vec![]).child(inner);
    let s = skin(vec![("Main".into(), layout(vec![left]))]);
    let mut f = Form::load(&s, "Main").unwrap();
    assert_eq!(f.min_size(), (50, 160));
    f.layout((50, 200));
    assert_eq!(rect(&f, "L"), Rect::new(0, 0, 50, 200));
    assert_eq!(rect(&f, "C"), Rect::new(0, 0, 50, 125));
    assert_eq!(rect(&f, "D"), Rect::new(0, 125, 50, 75));
    // laClient-Kette unter laTop: erbt nebeneinander
    let mut deep = Element::new("items");
    deep.children = vec![client("E", "30,10"), client("G", "20,10")];
    let mid = item("LayoutContainer", "M", &[("Alignment", "laClient")], vec![]).child(deep);
    let mut mids = Element::new("items");
    mids.children = vec![mid];
    let top = item("LayoutContainer", "T", &[], vec![]).child(mids);
    let s = skin(vec![("Main".into(), layout(vec![top]))]);
    let mut f = Form::load(&s, "Main").unwrap();
    f.layout((100, 10));
    assert_eq!(rect(&f, "E"), Rect::new(0, 0, 60, 10));
    assert_eq!(rect(&f, "G"), Rect::new(60, 0, 40, 10));
}

/// Skin mit `n` Formularen; jedes bindet `per` Objekte an Container aller anderen Formulare
/// und zusätzlich an eine Quelle, die es nirgends gibt (alle Formulare werden durchsucht).
fn many_sources_skin(n: usize, per: usize) -> Skin {
    let forms = (0..n)
        .map(|i| {
            let mut items = Vec::new();
            for j in 0..n {
                if j == i {
                    continue;
                }
                for k in 0..per {
                    items.push(item(
                        "LayoutContainer",
                        &format!("U{i}_{j}_{k}"),
                        &[("SizeMinimal", "0,1")],
                        vec![bindings(vec![
                            (&format!("C{j}_{k}"), "Visibility", ""),
                            ("Nowhere", "Visibility", ""),
                        ])],
                    ));
                }
            }
            for k in 0..per {
                items.push(item(
                    "LayoutContainer",
                    &format!("C{i}_{k}"),
                    &[("SizeMinimal", "0,1")],
                    vec![],
                ));
            }
            (format!("F{i}"), layout(items))
        })
        .collect();
    skin(forms)
}

/// BUG-003: Jedes andere Formular wird für §7.9 höchstens einmal geladen, auch wenn die
/// anderen Formulare ihrerseits fremde Quellen brauchen.
#[test]

fn bug003_foreign_forms_loaded_once() {
    let (n, per) = (8, 20);
    let s = many_sources_skin(n, per);
    let start = Instant::now();
    let mut f = Form::load(&s, "F0").unwrap();
    f.layout((100, 1000));
    let elapsed = start.elapsed();
    // F0 selbst plus jedes andere Formular einmal
    assert_eq!(f.documents_loaded(), n);
    assert_eq!(f.foreign_objects().len(), (n - 1) * per);
    assert!(f.find("U0_1_0").unwrap().visible);
    assert!(
        elapsed < Duration::from_secs(5),
        "Laden dauerte {elapsed:?} (BUG-003)"
    );
}

/// H5b: `FormLoader` lädt mehrere Formulare mit gemeinsamem Zustand. Jedes Formular gleicht
/// dem von `Form::load`, andere Formulare (auch zuvor geladene) werden aber nicht erneut
/// berechnet (Nebenfenster brauchten sonst jedes Mal das Hauptformular).
#[test]
fn h5b_form_loader_shares_rest_states() {
    let (n, per) = (4, 3);
    let s = many_sources_skin(n, per);
    let mut loader = FormLoader::new(&s);
    let f0 = loader.load("F0").unwrap();
    assert_eq!(f0.documents_loaded(), n);
    for i in 1..n {
        let name = format!("F{i}");
        let shared = loader.load(&name).unwrap();
        let alone = Form::load(&s, &name).unwrap();
        // nur das Formular selbst; F0 und die übrigen kommen aus dem Zwischenspeicher
        assert_eq!(shared.documents_loaded(), 1, "{name}");
        assert_eq!(alone.documents_loaded(), n, "{name}");
        let key = |f: &Form| {
            let mut v: Vec<_> = f
                .foreign_objects()
                .iter()
                .map(|o| (o.form.clone(), o.name.clone(), o.visible))
                .collect();
            v.sort();
            v
        };
        assert_eq!(key(&shared), key(&alone), "{name}");
        assert_eq!(shared.foreign_objects().len(), (n - 1) * per);
    }
}

/// H5c: Ein Formular, das beim Laden eines anderen für §7.9 vollständig geladen wurde und
/// nicht vom Zyklenschutz abhing, wird vom `FormLoader` nicht erneut gelesen; das Ergebnis
/// gleicht `Form::load`. Formulare, die selbst Quellen im ladenden Formular haben, werden
/// weiterhin selbst gelesen (eigener Ladeweg).
#[test]
fn h5c_form_loader_reuses_complete_forms() {
    let f0 = layout(vec![
        item(
            "LayoutContainer",
            "A",
            &[("SizeMinimal", "0,1")],
            vec![bindings(vec![("C1", "Visibility", "")])],
        ),
        item("LayoutContainer", "B0", &[("SizeMinimal", "0,1")], vec![]),
    ]);
    let f1 = layout(vec![
        item("LayoutContainer", "C1", &[("SizeMinimal", "0,1")], vec![]),
        item(
            "LayoutContainer",
            "D1",
            &[("SizeMinimal", "0,1")],
            vec![bindings(vec![("C1", "Visibility", "NOT Value")])],
        ),
    ]);
    let f2 = layout(vec![item(
        "LayoutContainer",
        "E2",
        &[("SizeMinimal", "0,1")],
        vec![bindings(vec![("B0", "Visibility", "")])],
    )]);
    let s = skin(vec![
        ("F0".into(), f0),
        ("F1".into(), f1),
        ("F2".into(), f2),
    ]);
    let mut loader = FormLoader::new(&s);
    let main = loader.load("F0").unwrap();
    assert_eq!(main.documents_loaded(), 2);
    assert!(main.find("A").unwrap().visible);
    // F1 kommt aus dem Zwischenspeicher (kein Dokument gelesen) und gleicht Form::load
    let shared = loader.load("F1").unwrap();
    let alone = Form::load(&s, "F1").unwrap();
    assert_eq!(shared.documents_loaded(), 0);
    for n in ["C1", "D1"] {
        assert_eq!(
            shared.find(n).unwrap().visible,
            alone.find(n).unwrap().visible,
            "{n}"
        );
    }
    assert!(!shared.find("D1").unwrap().visible);
    assert_eq!(shared.warnings(), alone.warnings());
    // F2 braucht F0 (Ruhezustand aus dem Zwischenspeicher), wird aber selbst gelesen
    let f2 = loader.load("F2").unwrap();
    assert_eq!(f2.documents_loaded(), 1);
    assert_eq!(f2.foreign_objects().len(), 1);
}
