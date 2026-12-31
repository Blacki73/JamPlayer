//! BUG-118 (M5 „Skin Settings“: Radioknöpfe wirken nicht, „Dark“ im Farbschema-Menü ändert
//! nichts): Ein `ScriptableOperatorCounter` mit Binding auf `Position` ließ sich bisher
//! weder per Knopf (`Action` mit Ausdruck an `<Zähler>.Position`) noch per
//! [`Form::write_pin`] (Menüeintrag) setzen – der Wert der Quelle galt immer. Jetzt gilt der
//! geschriebene Wert, bis sich die Quelle ändert [UNBESTÄTIGT, Rückfrage 553]. Eigener
//! Muster-Skin: `Src` (`LogicalOperatorCounter`, `Module` 3) → `TC`
//! (`ScriptableOperatorCounter`, `Module` 3, `Position` an `Src.Position`); Knopf „Dark“ mit
//! `Accessibility` `Value <> 2`, `Action` `2`, `State` `Value = 2` an `TC.Position`.

use jam_skin_engine::{ExprValue, Form, MouseButton};
use jam_skin_format::xml::{write_sxml, Element};
use jam_skin_format::{Resource, ResourceKind, Skin};

fn prop(name: &str, value: &str) -> Element {
    Element::new("property")
        .attr("name", name)
        .attr("value", value)
}

fn link(source: &str, pin: &str, target: &str, expr: Option<&str>) -> Element {
    let l = Element::new("link")
        .attr("Source", source)
        .attr("SourcePin", pin)
        .attr("TargetPin", target);
    match expr {
        Some(e) => l.attr("Expression", e),
        None => l,
    }
}

fn bindings(links: Vec<Element>) -> Element {
    let mut b = Element::new("property").attr("name", "Bindings");
    b.children = links;
    b
}

fn skin() -> Skin {
    let mut tc_props = Element::new("properties");
    tc_props.children = vec![
        prop("Module", "3"),
        bindings(vec![link("Src", "Position", "Position", None)]),
    ];
    let providers = Element::new("providers")
        .child(
            Element::new("provider")
                .attr("name", "Src")
                .attr("class", "LogicalOperatorCounter")
                .child(Element::new("properties").child(prop("Module", "3"))),
        )
        .child(
            Element::new("provider")
                .attr("name", "TC")
                .attr("class", "ScriptableOperatorCounter")
                .child(tc_props),
        );
    let button = Element::new("control")
        .attr("class", "Button")
        .attr("name", "Dark")
        .child(
            Element::new("properties")
                .child(
                    Element::new("property")
                        .attr("name", "PlaceInfo")
                        .attr("anchors", "1,1,0,0")
                        .attr("margins", "0,0,0,0")
                        .attr("Size", "20,20"),
                )
                .child(bindings(vec![
                    link("TC", "Position", "Accessibility", Some("Value <> 2")),
                    link("TC", "Position", "Action", Some("2")),
                    link("TC", "Position", "State", Some("Value = 2")),
                ])),
        );
    let doc = Element::new("layout")
        .child(
            Element::new("items").child(
                Element::new("item")
                    .attr("class", "LayoutContainer")
                    .attr("name", "Root")
                    .child(Element::new("properties").child(prop("Alignment", "laClient"))),
            ),
        )
        .child(Element::new("controls").child(button));
    let schema = Element::new("skin")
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
    s
}

fn tc(f: &Form) -> i64 {
    match f.pin_value("TC", "Position") {
        Some(ExprValue::Int(v)) => v,
        other => panic!("{other:?}"),
    }
}

#[test]
fn bound_counter_takes_writes_until_source_changes() {
    let mut f = Form::load(&skin(), "Main").unwrap();
    f.layout((40, 40));
    assert_eq!(tc(&f), 0);
    // Knopf „Dark“: schreibt 2, danach gesperrt
    f.pointer_move(5, 5);
    f.pointer_down(5, 5, MouseButton::Left);
    f.pointer_up(5, 5, MouseButton::Left);
    f.layout((40, 40));
    assert_eq!(tc(&f), 2, "Knopf wirkt am gebundenen Zähler");
    assert!(
        !f.find("Dark").unwrap().available,
        "Accessibility Value <> 2"
    );
    // Menüeintrag „Light“ (write_pin)
    assert!(f.write_pin("TC", "Position", &ExprValue::Int(1)));
    assert_eq!(tc(&f), 1, "write_pin wirkt");
    // gespeichert (von der Bedienung gesetzt)
    assert!(f
        .counter_positions()
        .iter()
        .any(|(n, v)| n == "TC" && *v == 1));
    // die Quelle ändert sich: der Zähler folgt wieder ihr
    assert!(f.write_pin("Src", "Position", &ExprValue::Int(2)));
    assert_eq!(tc(&f), 2, "Quelle geändert");
    assert!(f.write_pin("Src", "Position", &ExprValue::Int(0)));
    assert_eq!(tc(&f), 0);
}
