//! `docs/spec/skin-layout.md` v0.13 §7.12: Dock-Bereich mit eingebettetem Formular ohne
//! Untergrenze `SizeMinimal` (Testfall 27). Alle Daten synthetisch.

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

/// Testfall 27: Mit eingebettetem Formular ist `SizeMinimal` des Dock-Bereichs beim Anordnen
/// keine Untergrenze. BUG-125 (Antwort 559, BlissLite): zur Mindestgröße zählt es aber wieder
/// (das Größere aus `SizeMinimal` und der Mindestgröße des Formulars) – vorher 100×150.
#[test]
fn case27_dock_without_lower_bound() {
    let f1 = layout(vec![
        item(
            "LayoutContainer",
            "Top",
            &[("Alignment", "laTop"), ("SizeMinimal", "0,50")],
            vec![],
        ),
        item(
            "LayoutDockSite",
            "Dock",
            &[("Alignment", "laClient"), ("SizeMinimal", "100,300")],
            vec![allowed_forms("F2")],
        ),
    ]);
    let f2 = layout(vec![item(
        "LayoutContainer",
        "F2Root",
        &[("Alignment", "laClient"), ("SizeMinimal", "100,100")],
        vec![],
    )]);
    let s = skin(vec![("F1", f1), ("F2", f2)], &[]);
    let mut f = Form::load(&s, "F1").unwrap();
    assert_eq!(f.min_size(), (100, 50 + 300));
    f.layout((100, 150));
    assert_eq!(rect(&f, "Top"), Rect::new(0, 0, 100, 50));
    assert_eq!(rect(&f, "Dock"), Rect::new(0, 50, 100, 100));
    let mut sf = Surface::new(100, 150).unwrap();
    f.render(&mut sf);
}

/// Ohne eingebettetes Formular bleibt `SizeMinimal` die Untergrenze beim Anordnen.
#[test]
fn dock_without_form_keeps_lower_bound() {
    let f1 = layout(vec![
        item(
            "LayoutContainer",
            "Top",
            &[("Alignment", "laTop"), ("SizeMinimal", "0,50")],
            vec![],
        ),
        item(
            "LayoutDockSite",
            "Dock",
            &[("Alignment", "laClient"), ("SizeMinimal", "100,300")],
            vec![],
        ),
    ]);
    let s = skin(vec![("F1", f1)], &[]);
    let mut f = Form::load(&s, "F1").unwrap();
    f.layout((100, 150));
    assert_eq!(rect(&f, "Dock").h, 300);
}
