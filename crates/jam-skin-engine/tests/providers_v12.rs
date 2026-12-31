//! `docs/spec/skin-data-providers.md` v0.12 §9.1: Operator-Provider des Skins (Testfall 9),
//! Abhängigkeiten zwischen Providern, Zyklen, Element- und Formular-Pins, gemeldete
//! Skriptaufrufe (`skin-script-runtime.md` v0.2 §2.1). Alle Daten synthetisch.

#[path = "common/pascal.rs"]
mod pascal;

use jam_skin_engine::{ExprValue, Form};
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

fn properties(list: &[(&str, &str)], extra: Vec<Element>) -> Element {
    let mut p = Element::new("properties");
    p.children = list.iter().map(|(n, v)| prop(n, v)).collect();
    p.children.extend(extra);
    p
}

/// Provider mit Eigenschaften und Eingängen (`TargetPin` = Eingangsname).
fn provider(name: &str, class: &str, list: &[(&str, &str)], inputs: Vec<Element>) -> Element {
    let extra = if inputs.is_empty() {
        vec![]
    } else {
        vec![bindings(inputs)]
    };
    Element::new("provider")
        .attr("name", name)
        .attr("class", class)
        .child(properties(list, extra))
}

/// Container `name` (oben angedockt, 10 hoch) mit Bindings.
fn bar(name: &str, links: Vec<Element>) -> Element {
    let extra = if links.is_empty() {
        vec![]
    } else {
        vec![bindings(links)]
    };
    Element::new("item")
        .attr("class", "LayoutContainer")
        .attr("name", name)
        .child(properties(
            &[("Alignment", "laTop"), ("SizeMinimal", "0,10")],
            extra,
        ))
}

/// Skin mit Schema (Provider, Formular „Main“) und dem Layout aus `items`.
fn skin(providers: Vec<Element>, items: Vec<Element>, extra: Vec<Resource>) -> Skin {
    let mut p = Element::new("providers");
    p.children = providers;
    let schema = Element::new("skin")
        .child(p)
        .child(Element::new("forms").child(Element::new("form").attr("name", "Main")));
    let mut it = Element::new("items");
    it.children = items;
    let main = Element::new("layout").child(it);
    let mut s = Skin::new(None);
    s.resources.push(Resource {
        kind: ResourceKind::Layout,
        name: "Schema".into(),
        data: write_sxml(&schema).unwrap(),
    });
    s.resources.push(Resource {
        kind: ResourceKind::Layout,
        name: "Main".into(),
        data: write_sxml(&main).unwrap(),
    });
    s.resources.extend(extra);
    s
}

fn load(s: &Skin) -> Form {
    let mut f = Form::load(s, "Main").unwrap();
    f.layout((100, 100));
    f
}

fn visible(f: &Form, n: &str) -> bool {
    f.find(n).unwrap_or_else(|| panic!("{n}")).visible
}

fn no_missing_sources(f: &Form) {
    assert!(
        f.warnings()
            .iter()
            .all(|w| !w.contains("noch nicht angeboten")),
        "{:?}",
        f.warnings()
    );
}

/// Testfall 9 (v0.12).
#[test]
fn case9_operator_providers() {
    let providers = vec![
        provider(
            "Layout",
            "ScriptableOperatorCounter",
            &[("Module", "3")],
            vec![],
        ),
        provider(
            "Or",
            "LogicalOperatorCommutator",
            &[("Expression", "Value1 or Value2")],
            vec![
                link("One", "Visibility", "Value1", ""),
                link("Zero", "Visibility", "Value2", ""),
            ],
        ),
        provider(
            "Cat",
            "StringOperatorConcatenator",
            &[("Expression", "%TextValue1 / %TextValue2")],
            vec![
                link("prvEqualizer", "Preset", "Value1", "If(1, 'a', 'x')"),
                link("prvEqualizer", "Preset", "Value2", "If(1, 'b', 'x')"),
            ],
        ),
        provider(
            "Delay",
            "LogicalOperatorDelayer",
            &[("Interval", "500")],
            vec![link("One", "Visibility", "Value1", "")],
        ),
    ];
    let items = vec![
        bar("One", vec![]),
        bar(
            "Zero",
            vec![link("Layout", "Position", "Visibility", "Value = 5")],
        ),
        bar(
            "Modern",
            vec![link("Layout", "Position", "Visibility", "Value = 1")],
        ),
        bar("OrShown", vec![link("Or", "Result", "Visibility", "")]),
        bar("Delayed", vec![link("Delay", "Result", "Visibility", "")]),
    ];
    let f = load(&skin(providers, items, vec![]));
    // Zähler Module 3 ohne Vorgabe: Position 0 → „Value = 1“ falsch → unsichtbar
    assert_eq!(f.pin_value("Layout", "Position"), Some(ExprValue::Int(0)));
    assert!(!visible(&f, "Modern"));
    // Commutator: Value1 = 1, Value2 = 0 → 1
    assert_eq!(f.pin_value("Or", "Result"), Some(ExprValue::Int(1)));
    assert!(visible(&f, "OrShown"));
    // Concatenator: „a / b“
    assert_eq!(
        f.pin_value("Cat", "Result"),
        Some(ExprValue::Text("a / b".into()))
    );
    // Delayer: Value1 = 1 → 1
    assert_eq!(f.pin_value("Delay", "Result"), Some(ExprValue::Int(1)));
    assert!(visible(&f, "Delayed"));
    no_missing_sources(&f);
}

/// Multiplexer, Timer, Concatenator mit `%ValueN`, Notificator, Zähler mit Binding auf
/// `Position`, Formular-Pins `NightMode` und `Visible`, Element-Pin `IsActive`.
#[test]
fn more_operators_and_pins() {
    let providers = vec![
        provider(
            "Mux",
            "LogicalOperatorMultiplexer",
            &[],
            vec![
                link("Two", "Position", "Switch", ""),
                link("One", "Visibility", "Value1", ""),
                link("AIMPMainForm", "NightMode", "Value2", ""),
            ],
        ),
        provider(
            "Two",
            "LogicalOperatorCounter",
            &[("Module", "5"), ("PositionDefault", "2")],
            vec![],
        ),
        provider(
            "Tick",
            "LogicalOperatorTimer",
            &[("Interval", "100")],
            vec![],
        ),
        provider(
            "TickOff",
            "LogicalOperatorTimer",
            &[],
            vec![link("AIMPMainForm", "NightMode", "Accessibility", "")],
        ),
        provider(
            "Num",
            "StringOperatorConcatenatorNotificator",
            &[("Expression", "%Value1-%Value2|%TextValue3")],
            vec![
                link("Two", "Position", "Value1", ""),
                link("Two", "Position", "Value2", "Value * 10"),
            ],
        ),
        provider(
            "Bound",
            "ScriptableOperatorCounter",
            &[("Module", "3")],
            vec![link("Two", "Position", "Position", "Value + 2")],
        ),
        provider(
            "Night",
            "LogicalOperatorCommutator",
            &[("Expression", "Value1 + Value2 * 10 + Value3 * 100")],
            vec![
                link("AIMPMainForm", "NightMode", "Value1", ""),
                link("AIMPMainForm", "Visible", "Value2", ""),
                link("One", "IsActive", "Value3", ""),
            ],
        ),
    ];
    let f = load(&skin(providers, vec![bar("One", vec![])], vec![]));
    // Switch = 2 → Value2 = NightMode = 0
    assert_eq!(f.pin_value("Mux", "Result"), Some(ExprValue::Int(0)));
    assert_eq!(f.pin_value("Tick", "Data"), Some(ExprValue::Int(1)));
    assert_eq!(f.pin_value("TickOff", "Data"), Some(ExprValue::Int(0)));
    // unbelegter Eingang 3: leerer Text
    assert_eq!(
        f.pin_value("Num", "Result"),
        Some(ExprValue::Text("2-20|".into()))
    );
    // Binding auf Position: (2 + 2) mod 3 = 1
    assert_eq!(f.pin_value("Bound", "Position"), Some(ExprValue::Int(1)));
    // NightMode 0, Visible (Hauptformular) 1, IsActive 0
    assert_eq!(f.pin_value("Night", "Result"), Some(ExprValue::Int(10)));
    no_missing_sources(&f);
}

/// Multiplexer: Switch außerhalb 1…9 → 0.
#[test]
fn multiplexer_out_of_range() {
    let providers = vec![provider(
        "Mux",
        "LogicalOperatorMultiplexer",
        &[],
        vec![link("One", "Visibility", "Value1", "")],
    )];
    let f = load(&skin(providers, vec![bar("One", vec![])], vec![]));
    assert_eq!(f.pin_value("Mux", "Result"), Some(ExprValue::Int(0)));
}

/// Provider hängen voneinander ab (Kette in beliebiger Reihenfolge im Schema); Zyklen liefern
/// keinen Wert und eine Warnung statt einer Endlosschleife.
#[test]
fn provider_chains_and_cycles() {
    let providers = vec![
        provider(
            "C",
            "LogicalOperatorCommutator",
            &[("Expression", "Value1 + 1")],
            vec![link("B", "Result", "Value1", "")],
        ),
        provider(
            "B",
            "LogicalOperatorDelayer",
            &[],
            vec![link("A", "Result", "Value1", "")],
        ),
        provider(
            "A",
            "LogicalOperatorCommutator",
            &[("Expression", "Value1 * 3")],
            vec![link("One", "Visibility", "Value1", "")],
        ),
        provider(
            "X",
            "LogicalOperatorCommutator",
            &[("Expression", "Value1")],
            vec![link("Y", "Result", "Value1", "")],
        ),
        provider(
            "Y",
            "LogicalOperatorDelayer",
            &[],
            vec![link("X", "Result", "Value1", "")],
        ),
        provider(
            "Self",
            "LogicalOperatorDelayer",
            &[],
            vec![link("Self", "Result", "Value1", "")],
        ),
        provider(
            "AfterCycle",
            "LogicalOperatorDelayer",
            &[],
            vec![link("X", "Result", "Value1", "")],
        ),
    ];
    let items = vec![
        bar("One", vec![]),
        bar(
            "Looped",
            vec![link("X", "Result", "Visibility", "Value = 0")],
        ),
    ];
    let f = load(&skin(providers, items, vec![]));
    assert_eq!(f.pin_value("C", "Result"), Some(ExprValue::Int(4)));
    assert_eq!(f.pin_value("X", "Result"), None);
    assert_eq!(f.pin_value("Self", "Result"), None);
    assert_eq!(f.pin_value("AfterCycle", "Result"), None);
    let cycles: Vec<String> = f
        .warnings()
        .into_iter()
        .filter(|w| w.contains("Zyklus"))
        .collect();
    assert_eq!(cycles.len(), 2, "{:?}", f.warnings());
    assert!(cycles.iter().any(|w| w.contains("X") && w.contains("Y")));
    // nicht angeboten → Objekt bleibt sichtbar (§7.2)
    assert!(visible(&f, "Looped"));
}

/// `skin-script-runtime.md` §2.1: Formularskript einmal beim Laden, Zählerskript je
/// Positionswechsel (Vorgabe → 0 → Quelle); seit Schritt 3n ausgeführt (Protokoll).
#[test]
fn script_calls_are_logged() {
    let script = |name: &str| Resource {
        kind: ResourceKind::Script,
        name: name.into(),
        data: pascal::fsxml(&format!(
            "procedure Execute(var State: Integer);
             begin OutputDebugString('{name} ' + IntToStr(State)); end;"
        )),
    };
    let form_script = Resource {
        kind: ResourceKind::Script,
        name: "Main".into(),
        data: pascal::fsxml(
            "procedure Execute(EventData: TComponent);
             begin OutputDebugString('Formular ' + EventData.Get('Name')); end;",
        ),
    };
    let providers = vec![
        // Quelle 1, keine Vorgabe: ein Aufruf mit 1
        provider(
            "S1",
            "ScriptableOperatorCounter",
            &[("Module", "4"), ("Script", "s1")],
            vec![link("One", "Visibility", "Position", "")],
        ),
        // Quelle 0 (NightMode): kein Aufruf
        provider(
            "S0",
            "ScriptableOperatorCounter",
            &[("Module", "4"), ("Script", "s0")],
            vec![link("AIMPMainForm", "NightMode", "Position", "")],
        ),
        // Vorgabe 3, Quelle 3: Aufrufe mit 0 und 3
        provider(
            "S3",
            "ScriptableOperatorCounter",
            &[("Module", "4"), ("PositionDefault", "3"), ("Script", "s3")],
            vec![link("One", "Visibility", "Position", "Value * 3")],
        ),
        // ohne Binding: BUG-137 (`skin-kompatibilitaet.md` §3, Vorschlag) einmal beim Laden mit
        // der Position (Vorgabe 2), danach bei jeder Änderung
        provider(
            "Free",
            "ScriptableOperatorCounter",
            &[
                ("Module", "4"),
                ("PositionDefault", "2"),
                ("Script", "free"),
            ],
            vec![],
        ),
    ];
    let s = skin(
        providers,
        vec![bar("One", vec![])],
        vec![
            form_script,
            script("Other"),
            script("s1"),
            script("s0"),
            script("s3"),
            script("free"),
        ],
    );
    let mut f = load(&s);
    f.layout((120, 100));
    let out: Vec<&str> = f
        .script_log()
        .iter()
        .map(String::as_str)
        .filter(|l| !l.contains("Execute"))
        .collect();
    assert_eq!(out, ["Formular Main", "s1 1", "s3 0", "s3 3", "free 2"]);
    let calls: Vec<&String> = f
        .script_log()
        .iter()
        .filter(|w| w.contains("Execute"))
        .collect();
    assert_eq!(calls.len(), 5, "{calls:?}");
    assert!(calls[0].contains("„Main“") && calls[0].contains("Formularskript"));
    assert!(calls
        .iter()
        .any(|w| w.contains("„S1“") && w.contains("State = 1")));
    assert!(!calls.iter().any(|w| w.contains("„S0“")));
    assert!(calls
        .iter()
        .any(|w| w.contains("„Free“") && w.contains("State = 2")));
    // erneutes Layout ohne Änderung: kein weiterer Aufruf
    f.layout((120, 100));
    let n = f
        .script_log()
        .iter()
        .filter(|w| w.contains("Execute"))
        .count();
    assert_eq!(n, 5);
}
