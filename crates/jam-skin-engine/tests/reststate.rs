//! Ruhezustand eingebauter Quellen (`docs/spec/skin-data-providers.md` v0.3 §10) und
//! `skin-layout.md` v0.6 §7.2, Testfall 11. Alle Daten synthetisch.

use std::sync::Arc;

use jam_skin_engine::{ExprValue, Form, RestState};
use jam_skin_format::xml::{write_sxml, Element};
use jam_skin_format::{Resource, ResourceKind, Skin};

fn prop(name: &str, value: &str) -> Element {
    Element::new("property")
        .attr("name", name)
        .attr("value", value)
}

/// Objekt 5×5 (`laTop`) mit einem Binding auf `Visibility`.
fn bound(name: &str, source: &str, pin: &str, expr: &str) -> Element {
    let mut link = Element::new("link")
        .attr("Source", source)
        .attr("SourcePin", pin)
        .attr("TargetPin", "Visibility");
    if !expr.is_empty() {
        link = link.attr("Expression", expr);
    }
    Element::new("item")
        .attr("class", "LayoutContainer")
        .attr("name", name)
        .child(
            Element::new("properties")
                .child(prop("SizeMinimal", "5,5"))
                .child(
                    Element::new("property")
                        .attr("name", "Bindings")
                        .child(link),
                ),
        )
}

fn form(children: Vec<Element>) -> Form {
    let mut items = Element::new("items");
    items.children = children;
    let root = Element::new("item")
        .attr("class", "LayoutContainer")
        .attr("name", "Root")
        .child(items);
    let layout = Element::new("layout").child(Element::new("items").child(root));
    let schema = Element::new("skin").child(
        Element::new("forms")
            .child(Element::new("form").attr("name", "Main"))
            .child(Element::new("form").attr("name", "Docked")),
    );
    let mut s = Skin::new(None);
    for (name, doc) in [("Schema", schema), ("Main", layout)] {
        s.resources.push(Resource {
            kind: ResourceKind::Layout,
            name: name.into(),
            data: write_sxml(&doc).unwrap(),
        });
    }
    Form::load(&s, "Main").unwrap()
}

fn visible(f: &Form, n: &str) -> bool {
    f.find(n).unwrap_or_else(|| panic!("{n}")).visible
}

/// Testfall 11: prvPlayerState.State = 0, IsActive von Objekten = 0.
#[test]
fn case11_rest_state() {
    let mut f = form(vec![
        bound("Stopped", "prvPlayerState", "State", ""),
        bound("NotStopped", "prvPlayerState", "State", "NOT Value"),
        bound("X", "prvSleepTime", "Time", ""),
        bound("Hover", "X", "IsActive", ""),
    ]);
    assert!(!visible(&f, "Stopped"));
    assert!(visible(&f, "NotStopped"));
    assert!(!visible(&f, "Hover"));
    // Quelle ohne Eintrag: bleibt sichtbar (Übergangslösung), mit Warnung
    assert!(visible(&f, "X"));
    assert!(f.warnings().iter().any(|w| w.contains("prvSleepTime.Time")));
    assert!(!f.warnings().iter().any(|w| w.contains("prvPlayerState")));
    // auch nach dem Layout
    f.layout((20, 20));
    assert!(!visible(&f, "Stopped") && visible(&f, "NotStopped") && !visible(&f, "Hover"));
    assert_eq!(f.min_size(), (5, 10));
}

/// Weitere Einträge aus §10: Aktionen, Formular-Pins, Groß-/Kleinschreibung.
#[test]
fn rest_state_table() {
    let f = form(vec![
        bound("Repeat", "acPlayerRepeat", "State", "Value = 0"),
        bound("Radio", "acPlayerRadioCapture", "Action", ""),
        bound("Cover", "PRVPLAYINGFILEINFO", "coverart", ""),
        bound("Sched", "prvScheduler", "Time", "Value <> 0"),
        bound("Max", "Main", "Maximize", ""),
        bound("Active", "main", "Active", ""),
        bound("Docked", "Docked", "Visible", ""),
        // Formular-Pin ohne Eintrag: nicht angeboten → sichtbar
        bound("Other", "Docked", "Foo", "Value = 1"),
    ]);
    assert!(visible(&f, "Repeat"));
    assert!(!visible(&f, "Radio"));
    assert!(!visible(&f, "Cover"));
    assert!(!visible(&f, "Sched"));
    assert!(!visible(&f, "Max"));
    assert!(visible(&f, "Active"));
    assert!(visible(&f, "Docked"));
    assert!(visible(&f, "Other"));
}

/// Die Tabelle ist austauschbar (später echte Provider).
#[test]
fn pin_source_is_replaceable() {
    let mut f = form(vec![
        bound("Playing", "prvPlayerState", "State", "Value = 1"),
        bound("Hover", "Playing", "IsActive", ""),
    ]);
    assert!(!visible(&f, "Playing") && !visible(&f, "Hover"));
    let mut t = RestState::default();
    t.set_builtin("prvPlayerState", "State", ExprValue::Int(1));
    t.set_object_pin("IsActive", ExprValue::Int(1));
    f.set_pin_source(Arc::new(t));
    assert!(visible(&f, "Playing") && visible(&f, "Hover"));
    // leere Tabelle: nichts angeboten → Übergangslösung, sichtbar
    f.set_pin_source(Arc::new(RestState::empty()));
    assert!(visible(&f, "Playing"));
    assert!(f
        .warnings()
        .iter()
        .any(|w| w.contains("prvPlayerState.State")));
}
