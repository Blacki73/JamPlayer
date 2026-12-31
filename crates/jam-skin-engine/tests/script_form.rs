//! Skripte im Formular (`skin-script-runtime.md` v0.3 §2.1, §3.1, §4): Formularskript beim
//! Laden, Zählerskripte je Positionswechsel, `ScriptableEventHandler`, `Get`/`Set` an
//! Elementen, Providern und Ressourcen. Alle Skins und Skripte synthetisch; die Skripte als
//! FSXMLBIN mit dem eigenen Schreiber.

#[path = "common/pascal.rs"]
mod pascal;

use std::path::Path;

use jam_skin_engine::script::{args_object, Value};
use jam_skin_engine::Form;
use jam_skin_format::xml::{write_sxml, Element};
use jam_skin_format::{Resource, ResourceKind, Skin};

const TAHOMA: &str = "/usr/share/wine/fonts/tahoma.ttf";

fn prop(name: &str, value: &str) -> Element {
    Element::new("property")
        .attr("name", name)
        .attr("value", value)
}

fn nested(name: &str, children: Vec<Element>) -> Element {
    let mut p = Element::new("property").attr("name", name);
    p.children = children;
    p
}

fn link(source: &str, pin: &str, target: &str) -> Element {
    Element::new("link")
        .attr("Source", source)
        .attr("SourcePin", pin)
        .attr("TargetPin", target)
}

fn provider(name: &str, class: &str, list: &[(&str, &str)], inputs: Vec<Element>) -> Element {
    let mut p = Element::new("properties");
    p.children = list.iter().map(|(n, v)| prop(n, v)).collect();
    if !inputs.is_empty() {
        p.children.push(nested("Bindings", inputs));
    }
    Element::new("provider")
        .attr("name", name)
        .attr("class", class)
        .child(p)
}

fn control(class: &str, name: &str, place: (i32, i32, i32, i32), props: Vec<Element>) -> Element {
    let (x, y, w, h) = place;
    let mut p = Element::new("properties").child(
        Element::new("property")
            .attr("name", "PlaceInfo")
            .attr("anchors", "1,1,0,0")
            .attr("margins", format!("{x},{y},0,0"))
            .attr("Size", format!("{w},{h}")),
    );
    p.children.extend(props);
    Element::new("control")
        .attr("class", class)
        .attr("name", name)
        .child(p)
}

fn text_display(name: &str, y: i32) -> Element {
    control(
        "TextDisplay",
        name,
        (0, y, 200, 20),
        vec![nested(
            "Font",
            vec![
                prop("Name", "Tahoma"),
                prop("Height", "-11"),
                prop("Color", "-1"),
            ],
        )],
    )
}

fn color_entry(id: &str, value: u32) -> Element {
    Element::new("item")
        .child(prop("ID", id))
        .child(prop("ResourceClassName", "TACLResourceColor"))
        .child(nested("Resource", vec![prop("Value", &value.to_string())]))
}

fn script(name: &str, src: &str) -> Resource {
    Resource {
        kind: ResourceKind::Script,
        name: name.into(),
        data: pascal::fsxml(src),
    }
}

/// Skin mit Schema (Provider, Farben, Formular „Main“), einem Container „One“ (sichtbar,
/// Quelle 1), Steuerelementen und Skripten.
fn skin(providers: Vec<Element>, controls: Vec<Element>, scripts: Vec<Resource>) -> Skin {
    let mut p = Element::new("providers");
    p.children = providers;
    let mut res = Element::new("resources");
    res.children = vec![
        color_entry("Skin.Color.A", 0xFF11_2233),
        color_entry("Skin.Color.B", 0xFF44_5566),
    ];
    let schema = Element::new("skin")
        .child(Element::new("properties").child(res))
        .child(p)
        .child(Element::new("forms").child(Element::new("form").attr("name", "Main")));
    let mut items = Element::new("items");
    items.children = vec![Element::new("item")
        .attr("class", "LayoutContainer")
        .attr("name", "One")
        .child(Element::new("properties").child(prop("Alignment", "laClient")))];
    let mut c = Element::new("controls");
    c.children = controls;
    let main = Element::new("layout").child(items).child(c);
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
    s.resources.extend(scripts);
    s
}

fn load(s: &Skin) -> Form {
    let mut f = Form::load(s, "Main").unwrap();
    f.layout((200, 100));
    f
}

fn node<'a>(f: &'a Form, name: &str) -> &'a jam_skin_engine::Node {
    f.find(name).unwrap_or_else(|| panic!("{name}"))
}

fn template(f: &Form, name: &str) -> Option<String> {
    node(f, name)
        .properties
        .iter()
        .find(|p| p.get_attr("name") == Some("Template"))
        .and_then(|p| p.get_attr("value"))
        .map(str::to_owned)
}

const COUNTER_SCRIPT: &str = "
procedure Execute(var State: Integer);
begin
  FindObject('Lbl').Set('Template', FindObject('Lbl').Get('Template') + 'Pos ' + IntToStr(State) + ';');
  State := 2;
end;";

/// Ruhezustandstest: Zähler mit Binding 0 → 1 ruft sein Skript auf, das per
/// `Set('Template')` einen Text setzt; `--dump-rects` zeigt ihn.
#[test]
fn rest_state_counter_script_sets_template() {
    let providers = vec![
        provider(
            "C1",
            "ScriptableOperatorCounter",
            &[("Module", "4"), ("Script", "cs")],
            vec![link("One", "Visibility", "Position")],
        ),
        // Quelle 0: kein Aufruf
        provider(
            "C0",
            "ScriptableOperatorCounter",
            &[("Module", "4"), ("Script", "cs")],
            vec![link("AIMPMainForm", "NightMode", "Position")],
        ),
    ];
    let s = skin(
        providers,
        vec![text_display("Lbl", 0)],
        vec![script("cs", COUNTER_SCRIPT)],
    );
    let mut f = load(&s);
    assert_eq!(template(&f, "Lbl").as_deref(), Some("Pos 1;"));
    // State wird nicht zurückgeschrieben
    assert_eq!(f.pin_value("C1", "Position").map(|v| v.as_int()), Some(1));
    // weiteres Layout ohne Positionswechsel: kein weiterer Aufruf
    f.layout((200, 100));
    assert_eq!(template(&f, "Lbl").as_deref(), Some("Pos 1;"));
    let calls: Vec<&String> = f
        .script_log()
        .iter()
        .filter(|l| l.contains("Execute"))
        .collect();
    assert_eq!(calls.len(), 1, "{:?}", f.script_log());
    assert!(calls[0].contains("„C1“") && calls[0].contains("State = 1"));
    if !Path::new(TAHOMA).exists() {
        eprintln!("übersprungen: {TAHOMA} fehlt (siehe Containerfile)");
        return;
    }
    let dump = f.dump_rects();
    assert!(dump.contains("text „Pos 1;“ ("), "{dump}");
}

/// Vorgabe 3, Quelle 3: zwei Aufrufe mit 0 und 3 (runtime §2.1).
#[test]
fn counter_default_three_runs_twice() {
    let providers = vec![provider(
        "C3",
        "ScriptableOperatorCounter",
        &[("Module", "4"), ("PositionDefault", "3"), ("Script", "cs")],
        vec![link("One", "Visibility", "Position").attr("Expression", "Value * 3")],
    )];
    let s = skin(
        providers,
        vec![text_display("Lbl", 0)],
        vec![script("cs", COUNTER_SCRIPT)],
    );
    let f = load(&s);
    assert_eq!(template(&f, "Lbl").as_deref(), Some("Pos 0;Pos 3;"));
}

/// Formularskript einmal beim Laden mit `EventData` = Formular; `Visible` und `Width`
/// wirken auf das Layout; Formulareigenschaften werden protokolliert und ignoriert.
#[test]
fn form_script_runs_once() {
    let src = "
    procedure Execute(EventData: TComponent);
    begin
      FindObject('Lbl').Set('Template', EventData.Get('Name'));
      FindObject('Hidden').Set('Visible', False);
      FindObject('Wide').Set('Width', 50);
      EventData.Set('Restriction', 1);
      OutputDebugString('Formular ' + EventData.Get('Name'));
    end;";
    let s = skin(
        vec![],
        vec![
            text_display("Lbl", 0),
            control("Panel", "Hidden", (0, 20, 10, 10), vec![]),
            control("Panel", "Wide", (0, 40, 10, 10), vec![]),
        ],
        vec![script("Main", src)],
    );
    let mut f = load(&s);
    assert_eq!(template(&f, "Lbl").as_deref(), Some("Main"));
    assert!(!node(&f, "Hidden").visible);
    assert_eq!(node(&f, "Wide").rect.w, 50);
    f.layout((200, 100));
    let log = f.script_log();
    assert_eq!(
        log.iter().filter(|l| l.contains("Formularskript")).count(),
        1,
        "{log:?}"
    );
    assert!(log.iter().any(|l| l == "Formular Main"), "{log:?}");
    assert!(log.iter().any(|l| l.contains("Restriction")), "{log:?}");
}

/// Laufzeitfehler: abgebrochen, protokolliert, Skin läuft weiter (runtime §5, Testfall 2).
#[test]
fn runtime_error_is_logged_and_skin_continues() {
    let src = "
    procedure Execute(EventData: TComponent);
    begin
      try
        // BUG-139: nil-Zugriffe sind kein Fehler mehr; echter Laufzeitfehler
        FindObject('Lbl').Frobnicate(1);
      finally
        FindObject('Lbl').Set('Template', 'finally');
      end;
    end;";
    let s = skin(
        vec![],
        vec![text_display("Lbl", 0)],
        vec![script("Main", src)],
    );
    let f = load(&s);
    assert_eq!(template(&f, "Lbl").as_deref(), Some("finally"));
    assert!(
        f.warnings()
            .iter()
            .any(|w| w.contains("Laufzeitfehler") && w.contains("Frobnicate")),
        "{:?}",
        f.warnings()
    );
}

/// `ScriptableEventHandler`: Aufruf über die API mit Argumenten und aus einem anderen Skript
/// über `Execute` (`Sender = nil`).
#[test]
fn event_handler_via_execute() {
    let handler = "
    procedure Execute(Sender, Arguments: TComponent);
    var t: string;
    begin
      t := FindObject('Lbl').Get('Template');
      if Sender = nil then t := t + 'nil;'
      else t := t + Sender.Get('Name') + ':' + Arguments.Get('Button') + ';';
      FindObject('Lbl').Set('Template', t);
    end;";
    let form = "
    procedure Execute(EventData: TComponent);
    begin
      FindObject('H').Execute;
    end;";
    let s = skin(
        vec![provider(
            "H",
            "ScriptableEventHandler",
            &[("Script", "hs")],
            vec![],
        )],
        vec![text_display("Lbl", 0)],
        vec![script("hs", handler), script("Main", form)],
    );
    let mut f = load(&s);
    assert_eq!(template(&f, "Lbl").as_deref(), Some("nil;"));
    let sender = Value::Obj(jam_skin_engine::script::Obj::Host(
        jam_skin_engine::script::HostRef {
            kind: jam_skin_engine::script::HostKind::Element,
            name: "Lbl".into(),
        },
    ));
    let args = args_object(vec![("Button".into(), Value::str("mbLeft"))]);
    f.run_event_handler("H", sender, args).unwrap();
    assert_eq!(template(&f, "Lbl").as_deref(), Some("nil;Lbl:mbLeft;"));
    assert!(f
        .run_event_handler("Fehlt", Value::Nil, Value::Nil)
        .is_err());
}

/// Provider-Eigenschaften (`Expression`, `Position`, `Module`), `BindingsGetDataAs…`,
/// `FindResource(…).Set('ID', …)` und `ConfigGet`/`ConfigSet`.
#[test]
fn providers_resources_and_config() {
    let src = "
    procedure Execute(EventData: TComponent);
    var c: TComponent;
    begin
      c := FindObject('Com');
      c.Set('Expression', 'Value1 + 40');
      FindObject('Cnt').Set('Position', 7);
      ConfigSet('k', BindingsGetDataAsInteger('Com', 'Result'));
      FindObject('Lbl').Set('Template',
        Format('%s|%d|%d|%d|%s', c.Get('Expression'), ConfigGet('k', 0),
          FindObject('Cnt').Get('Position'), FindObject('Cnt').Get('Module'),
          BindingsGetDataAsText2('Cnt', 'Position', 'Value * 10')));
      BeginUpdateResources;
      FindResource('Skin.Color.A').Set('ID', 'Skin.Color.B');
      EndUpdateResources;
    end;";
    let s = skin(
        vec![
            provider(
                "Com",
                "LogicalOperatorCommutator",
                &[("Expression", "Value1")],
                vec![link("One", "Visibility", "Value1")],
            ),
            provider("Cnt", "LogicalOperatorCounter", &[("Module", "5")], vec![]),
        ],
        vec![text_display("Lbl", 0)],
        vec![script("Main", src)],
    );
    let f = load(&s);
    assert_eq!(
        template(&f, "Lbl").as_deref(),
        Some("Value1 + 40|41|2|5|20")
    );
    assert_eq!(f.pin_value("Com", "Result").map(|v| v.as_int()), Some(41));
    assert_eq!(f.resources().color("Skin.Color.A"), Some(0xFF44_5566));
}
