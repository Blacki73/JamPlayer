//! `docs/spec/skin-layout.md` v0.10: Pin `Docked` (§7.12, Testfall 20), `ldDefault` wie
//! `ldHorizontal` (§2.1, Testfall 21) und BUG-003 (Formulare für Quellen aus anderen
//! Formularen, §7.9, höchstens einmal laden). Testfall 19 (v0.10) steht in `layout_v09.rs`.
//! Alle Daten synthetisch.

use std::time::{Duration, Instant};

use jam_render::Rect;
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

/// Testfall 21: `ldDefault` legt zwei `laClient`-Kinder nebeneinander.
#[test]
fn case21_ld_default_is_horizontal() {
    let c = item("LayoutContainer", "C", &[("Alignment", "laClient")], vec![]);
    let mut items = Element::new("items");
    items.children = vec![
        item(
            "LayoutContainer",
            "A",
            &[("Alignment", "laClient"), ("SizeMinimal", "100,50")],
            vec![],
        ),
        item(
            "LayoutContainer",
            "B",
            &[("Alignment", "laClient"), ("SizeMinimal", "60,50")],
            vec![],
        ),
    ];
    let s = skin(vec![("Main".into(), layout(vec![c.child(items)]))]);
    let mut f = Form::load(&s, "Main").unwrap();
    assert_eq!(f.min_size(), (160, 50));
    f.layout((200, 50));
    assert_eq!(rect(&f, "A"), Rect::new(0, 0, 120, 50));
    assert_eq!(rect(&f, "B"), Rect::new(120, 0, 80, 50));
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
