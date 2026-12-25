//! `skin-script-runtime.md` v0.4 §2.1 (Namensauflösung: Element vor Provider) und
//! Skript-Interpreter Teil 2 (Phase 5 Schritt 3o): `Get('Bindings')` an Elementen,
//! `ConfigGet`/`ConfigSet` mit Datei, Eingabeereignisse, Aktionen, Visualisierung,
//! `BeginUpdate`/`EndUpdate`, `Dock`/`Undock`. Alle Skins und Skripte synthetisch; die Skripte
//! als FSXMLBIN mit dem eigenen Schreiber.

#[path = "common/pascal.rs"]
mod pascal;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use jam_skin_engine::script::VisData;
use jam_skin_engine::{skin_config_path, ActionHandler, Form, MouseButton};
use jam_skin_format::container::SkinInfo;
use jam_skin_format::xml::{write_sxml, Element};
use jam_skin_format::{Resource, ResourceKind, Skin};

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

fn control(class: &str, name: &str, y: i32, props: Vec<Element>) -> Element {
    let mut p = Element::new("properties").child(
        Element::new("property")
            .attr("name", "PlaceInfo")
            .attr("anchors", "1,1,0,0")
            .attr("margins", format!("0,{y},0,0"))
            .attr("Size", "200,20"),
    );
    p.children.extend(props);
    Element::new("control")
        .attr("class", class)
        .attr("name", name)
        .child(p)
}

fn item(class: &str, name: &str, list: &[(&str, &str)], extra: Vec<Element>) -> Element {
    let mut p = Element::new("properties");
    p.children = list.iter().map(|(n, v)| prop(n, v)).collect();
    p.children.extend(extra);
    Element::new("item")
        .attr("class", class)
        .attr("name", name)
        .child(p)
}

fn script(name: &str, src: &str) -> Resource {
    Resource {
        kind: ResourceKind::Script,
        name: name.into(),
        data: pascal::fsxml(src),
    }
}

/// Skin mit Schema (Provider, Formulare) und Layouts `(Name, items, controls)`.
fn skin_forms(
    providers: Vec<Element>,
    forms: Vec<(&str, Vec<Element>, Vec<Element>)>,
    scripts: Vec<Resource>,
) -> Skin {
    let mut p = Element::new("providers");
    p.children = providers;
    let mut fl = Element::new("forms");
    for (name, _, _) in &forms {
        fl = fl.child(Element::new("form").attr("name", *name));
    }
    let schema = Element::new("skin").child(p).child(fl);
    let mut s = Skin::new(None);
    s.resources.push(Resource {
        kind: ResourceKind::Layout,
        name: "Schema".into(),
        data: write_sxml(&schema).unwrap(),
    });
    for (name, items, controls) in forms {
        let mut it = Element::new("items");
        it.children = items;
        let mut c = Element::new("controls");
        c.children = controls;
        s.resources.push(Resource {
            kind: ResourceKind::Layout,
            name: name.into(),
            data: write_sxml(&Element::new("layout").child(it).child(c)).unwrap(),
        });
    }
    s.resources.extend(scripts);
    s
}

/// Ein Formular „Main“ mit Container „One“ (`laClient`) und Steuerelementen.
fn skin(providers: Vec<Element>, controls: Vec<Element>, scripts: Vec<Resource>) -> Skin {
    let one = item(
        "LayoutContainer",
        "One",
        &[("Alignment", "laClient")],
        vec![],
    );
    skin_forms(providers, vec![("Main", vec![one], controls)], scripts)
}

fn load(s: &Skin) -> Form {
    let mut f = Form::load(s, "Main").unwrap();
    f.layout((200, 100));
    f
}

fn index(f: &Form, name: &str) -> usize {
    f.nodes()
        .iter()
        .position(|n| n.name.as_deref() == Some(name))
        .unwrap_or_else(|| panic!("{name}"))
}

fn template(f: &Form, name: &str) -> Option<String> {
    f.find(name)
        .unwrap()
        .properties
        .iter()
        .find(|p| p.get_attr("name") == Some("Template"))
        .and_then(|p| p.get_attr("value"))
        .map(str::to_owned)
}

fn display(name: &str, y: i32, source: Option<(&str, &str)>) -> Element {
    let extra = match source {
        Some((s, p)) => vec![nested("Bindings", vec![link(s, p, "DisplayValue")])],
        None => vec![],
    };
    control("TextDisplay", name, y, extra)
}

/// runtime v0.4 §2.1: Textanzeige `K1` und Zähler `K1`. `FindObject('K1')` liefert die
/// Anzeige; eine Anzeige an `K1.Position` bleibt leer, weil das Element keinen Pin `Position`
/// hat. Ein Zähler ohne gleichnamiges Element (`C2`) wird wie bisher aufgelöst.
#[test]
fn element_before_provider_of_same_name() {
    let src = "
    procedure Execute(EventData: TComponent);
    begin
      FindObject('K1').Set('Template', 'Hallo');
    end;";
    let s = skin(
        vec![
            provider(
                "K1",
                "LogicalOperatorCounter",
                &[("Module", "5"), ("PositionDefault", "3")],
                vec![],
            ),
            provider(
                "C2",
                "LogicalOperatorCounter",
                &[("Module", "5"), ("PositionDefault", "2")],
                vec![],
            ),
        ],
        vec![
            display("K1", 0, None),
            display("Show", 20, Some(("K1", "Position"))),
            display("ShowC2", 40, Some(("C2", "Position"))),
        ],
        vec![script("Main", src)],
    );
    let f = load(&s);
    assert_eq!(template(&f, "K1").as_deref(), Some("Hallo"));
    assert_eq!(f.text_of(index(&f, "K1")).as_deref(), Some("Hallo"));
    assert_eq!(f.text_of(index(&f, "Show")), None);
    assert_eq!(f.pin_value("K1", "Position"), None);
    assert_eq!(f.text_of(index(&f, "ShowC2")).as_deref(), Some("2"));
}

/// `Obj.Get('Bindings')` an einem Element: Verknüpfungen anlegen, lesen, ändern, löschen;
/// die Wirkung (Sichtbarkeit, Anzeige) gilt sofort.
#[test]
fn element_bindings_from_script() {
    let src = "
    procedure Execute(EventData: TComponent);
    var B: TASEBindings; L: TASEBindingLink; t: string;
    begin
      B := TASEBindings(FindObject('Lbl').Get('Bindings'));
      L := B.LinkAdd('DisplayValue');
      L.Set('Source', 'Cnt');
      L.Set('SourcePin', 'Position');
      t := IntToStr(B.GetDataAsInteger('DisplayValue')) + '|' + L.Get('Source');
      if B.LinkFind('Fehlt') = nil then t := t + '|nil';
      FindObject('Box').Get('Bindings').LinkAdd('Zero', 'Position', 'Visibility');
      if not FindObject('Box').Get('Visible') then t := t + '|aus';
      L := FindObject('Gone').Get('Bindings').LinkFind('Visibility');
      t := t + '|' + L.Get('Source');
      FindObject('Gone').Get('Bindings').LinkDelete('Visibility');
      FindObject('Out').Set('Template', t);
    end;";
    let s = skin(
        vec![
            provider(
                "Cnt",
                "LogicalOperatorCounter",
                &[("Module", "9"), ("PositionDefault", "4")],
                vec![],
            ),
            provider("Zero", "LogicalOperatorCounter", &[("Module", "2")], vec![]),
        ],
        vec![
            display("Lbl", 0, None),
            display("Out", 20, None),
            control("Panel", "Box", 40, vec![]),
            control(
                "Panel",
                "Gone",
                60,
                vec![nested(
                    "Bindings",
                    vec![link("Zero", "Position", "Visibility")],
                )],
            ),
        ],
        vec![script("Main", src)],
    );
    let f = load(&s);
    assert_eq!(template(&f, "Out").as_deref(), Some("4|Cnt|nil|aus|Zero"));
    assert_eq!(f.text_of(index(&f, "Lbl")).as_deref(), Some("4"));
    assert!(!f.find("Box").unwrap().visible);
    assert!(f.find("Gone").unwrap().visible);
    assert!(f.find("Gone").unwrap().bindings.is_empty());
}

/// `BeginUpdate`/`EndUpdate`: Neuberechnung erst am Ende; ohne sie sofort.
#[test]
fn begin_end_update_defers_recalculation() {
    let src = "
    procedure Execute(EventData: TComponent);
    var t: string; A, B: TComponent;
    begin
      A := FindObject('A'); B := FindObject('B');
      A.Set('Visible', False);
      t := BoolToStr(A.Get('Visible'), True);
      B.BeginUpdate;
      B.Set('Visible', False);
      B.BeginUpdate;
      B.Set('Width', 50);
      B.EndUpdate;
      t := t + ',' + BoolToStr(B.Get('Visible'), True);
      B.EndUpdate;
      t := t + ',' + BoolToStr(B.Get('Visible'), True);
      B.Set('Visible', True);
      t := t + ',' + IntToStr(B.Get('Width'));
      FindObject('Out').Set('Template', t);
    end;";
    let s = skin(
        vec![],
        vec![
            display("Out", 0, None),
            control("Panel", "A", 20, vec![]),
            control("Panel", "B", 40, vec![]),
        ],
        vec![script("Main", src)],
    );
    let f = load(&s);
    assert_eq!(template(&f, "Out").as_deref(), Some("False,True,False,50"));
}

fn config_file(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("script_v04");
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join(name);
    let _ = std::fs::remove_file(&p);
    p
}

/// `ConfigGet`/`ConfigSet` mit Datei: Werte überdauern das Laden; Vorgabepfad je Skin.
#[test]
fn config_is_stored_in_file() {
    let src = "
    procedure Execute(EventData: TComponent);
    var n: Integer;
    begin
      n := ConfigGet('Zahl', 0);
      ConfigSet('Zahl', n + 1);
      ConfigSet('Text', 'a=b' + Chr(10) + 'c');
      ConfigSet('Wahr', True);
      ConfigSet('Bruch', 0.25);
      FindObject('Out').Set('Template', IntToStr(n) + '|' + ConfigGet('Text', '') + '|' +
        BoolToStr(ConfigGet('Wahr', False), True) + '|' + FloatToStr(ConfigGet('Bruch', 0)));
    end;";
    let s = skin(
        vec![],
        vec![display("Out", 0, None)],
        vec![script("Main", src)],
    );
    let path = config_file("Test.ini");
    let run = || {
        let mut f = Form::load(&s, "Main").unwrap();
        assert_eq!(
            f.config_path(),
            None,
            "Testskin ohne Namen: nur im Speicher"
        );
        f.set_config_path(Some(path.clone()));
        f.layout((200, 100));
        template(&f, "Out").unwrap()
    };
    assert_eq!(run(), "0|a=b\nc|True|0.25");
    assert_eq!(run(), "1|a=b\nc|True|0.25");
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("[Config]"), "{text}");
    assert!(text.contains("Zahl=i:2"), "{text}");
    assert!(text.contains("Text=s:a\\x3Db\\x0Ac"), "{text}");
    // Vorgabe: $XDG_CONFIG_HOME/jamplayer/skins/<Skin>.ini
    let mut named = s.clone();
    named.info = Some(SkinInfo {
        name: "Mein Skin".into(),
        author: String::new(),
        description: String::new(),
        preview: None,
        meta: Vec::new(),
    });
    let f = Form::load(&named, "Main").unwrap();
    let expected = skin_config_path(
        "Mein Skin",
        std::env::var_os("XDG_CONFIG_HOME").as_deref(),
        std::env::var_os("HOME").as_deref(),
    );
    assert_eq!(f.config_path().map(PathBuf::from), expected);
    if let Some(p) = expected {
        assert!(p.ends_with("jamplayer/skins/Mein Skin.ini"), "{p:?}");
    }
}

#[derive(Debug, Default)]
struct Recorder(Mutex<Vec<String>>);

impl ActionHandler for Recorder {
    fn execute(&self, name: &str) -> bool {
        self.0.lock().unwrap().push(name.to_owned());
        true
    }
}

/// Eingabeereignisse: `OnClick` (Skriptressource) mit `Action`-Binding, `OnMouseDown`
/// (ScriptableEventHandler) mit X/Y/Button, `Execute` an Aktionen und `ExecuteAction`.
#[test]
fn input_events_and_actions() {
    let on_click = "
    procedure Execute(Sender, Arguments: TComponent);
    begin
      FindObject('Out').Set('Template', 'Klick ' + Sender.Get('Name') + ' ' + BoolToStr(Arguments = nil, True));
      FindObject('acStop').Execute;
      Sender.Get('Bindings').ExecuteAction('Action');
    end;";
    let on_mouse = "
    procedure Execute(Sender, Arguments: TComponent);
    begin
      FindObject('Out').Set('Template', Format('%s %d,%d %s', Sender.Get('Name'),
        Arguments.Get('X'), Arguments.Get('Y'), Arguments.Get('Button')));
    end;";
    let s = skin(
        vec![provider(
            "Mouse",
            "ScriptableEventHandler",
            &[("Script", "mouse")],
            vec![],
        )],
        vec![
            display("Out", 0, None),
            control(
                "Button",
                "Btn",
                20,
                vec![
                    prop("OnClick", "click"),
                    prop("OnMouseDown", "Mouse"),
                    prop("OnMouseUp", "Fehlt"),
                    nested("Bindings", vec![link("acPlay", "Action", "Action")]),
                ],
            ),
            control("Panel", "Plain", 40, vec![]),
        ],
        vec![script("click", on_click), script("mouse", on_mouse)],
    );
    let mut f = load(&s);
    let rec = Arc::new(Recorder::default());
    f.set_action_handler(rec.clone());
    assert!(f.click("Btn").unwrap());
    assert_eq!(template(&f, "Out").as_deref(), Some("Klick Btn True"));
    assert_eq!(*rec.0.lock().unwrap(), ["acStop", "acPlay", "acPlay"]);
    assert!(f.mouse_down("Btn", 3, 4, MouseButton::Right).unwrap());
    assert_eq!(template(&f, "Out").as_deref(), Some("Btn 3,4 mbRight"));
    assert!(f.mouse_up("Btn", 0, 0, MouseButton::Left).is_err());
    assert!(!f.click("Plain").unwrap());
    assert!(f.click("Fehlt").is_err());
    assert!(f
        .script_log()
        .iter()
        .any(|l| l.contains("Aktion „acStop“ ausgeführt")));
}

/// `ScriptableVisualizationHandler`: `Execute(Data)` mit Daten über die API.
#[test]
fn visualization_handler() {
    let src = "
    procedure Execute(Data: TVisualizationData);
    var i: Integer; s: Double;
    begin
      s := 0;
      for i := 0 to 255 do s := s + Data.Spectrum[2, i];
      FindObject('Out').Set('Template', FloatToStr(s) + ' ' + FloatToStr(Data.Waveform[0, 0]));
    end;";
    let s = skin(
        vec![provider(
            "Vis",
            "ScriptableVisualizationHandler",
            &[("Script", "vis")],
            vec![],
        )],
        vec![display("Out", 0, None)],
        vec![script("vis", src)],
    );
    let mut f = load(&s);
    let mut d = VisData::default();
    d.spectrum[2] = vec![0.5; 256];
    d.waveform[0] = vec![-1.0; 512];
    assert_eq!(f.run_visualization(d), 1);
    assert_eq!(template(&f, "Out").as_deref(), Some("128 -1"));
}

/// `Undock`/`Dock` aus dem Formularskript und über die API (`skin-layout.md` §7.12).
#[test]
fn undock_and_dock() {
    let src = "
    procedure Execute(EventData: TComponent);
    begin
      FindObject('F2').Undock;
    end;";
    let allowed = Element::new("property")
        .attr("name", "AllowedForms")
        .attr("value", "F2")
        .attr("default", "F2")
        .child(Element::new("form").attr("name", "F2"));
    let f1_items = vec![
        item(
            "LayoutContainer",
            "IfDocked",
            &[("Alignment", "laTop"), ("SizeMinimal", "0,10")],
            vec![nested("Bindings", vec![link("F2", "Docked", "Visibility")])],
        ),
        item(
            "LayoutDockSite",
            "Dock",
            &[("Alignment", "laClient")],
            vec![allowed],
        ),
    ];
    let f2_items = vec![item(
        "LayoutContainer",
        "X",
        &[("Alignment", "laClient")],
        vec![],
    )];
    let s = skin_forms(
        vec![],
        vec![("F1", f1_items, vec![]), ("F2", f2_items, vec![])],
        vec![script("F1", src)],
    );
    let mut f = Form::load(&s, "F1").unwrap();
    assert_eq!(f.docked_form_names(), ["F2"]);
    f.layout((200, 100));
    let dock = index(&f, "Dock");
    assert!(f.docked_form(dock).is_none());
    assert_eq!(f.undocked_form_names(), ["F2"]);
    assert!(!f.find("IfDocked").unwrap().visible);
    assert!(f.dock("F2"));
    assert!(f.docked_form(dock).is_some());
    assert!(f.find("IfDocked").unwrap().visible);
    assert!(!f.dock("F2"));
    assert!(f.undock("F2"));
    assert!(!f.find("IfDocked").unwrap().visible);
}
