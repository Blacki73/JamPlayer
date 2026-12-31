//! BUG-129 Rest 2 (`skin-kompatibilitaet.md` K7/K11): Charm meldete je einmal „Zugriff auf nil
//! (Set)“ bei `ThemeAppearanceSwitcher` für `mlTableToolbar`, `pwToolbar`, `mlbSeparator` – das
//! Skript lief in einem Formular, das die Elementnamen der übrigen Formulare beim ersten Layout
//! noch nicht kannte. Jetzt kennt jedes Formular sie ab dem Laden (`FormLoader`).
//!
//! Eigener Muster-Skin: Hauptformular `Main` mit eingebetteter Bibliothek `Lib`
//! (`LayoutDockSite`), Zusatzfenster `Settings` (`master` = `Main`) und ein nie geladenes
//! Formular `Loose`. Jedes Formular hat eine Leiste (`LayoutContainer`); dasselbe Skript setzt
//! `Color.ID` aller Leisten – als Formularskript beim ersten Layout jedes Formulars und als
//! Schema-Provider (`ScriptableEventHandler`) in jedem Formular-Kontext.

use jam_skin_engine::script::Value;
use jam_skin_engine::{Form, FormLoader};
use jam_skin_format::script::{source, write_fsxml};
use jam_skin_format::xml::{write_sxml, Element};
use jam_skin_format::{Resource, ResourceKind, Skin};

const BG: u32 = 0xFF10_2030;
const MARK: u32 = 0xFFF0_8000;

const BODY: &str = "
begin
  FindObject('MainBar').Set('Color.ID', 'C.Mark');
  FindObject('LibBar').Set('Color.ID', 'C.Mark');
  FindObject('SetBar').Set('Color.ID', 'C.Mark');
  FindObject('LooseBar').Set('Color.ID', 'C.Mark');
end;";

/// Schema-Provider (`ScriptableEventHandler`): `Execute(Sender, Arguments)`.
fn handler_script() -> String {
    format!("procedure Execute(Sender, Arguments: TComponent);{BODY}")
}

/// Formularskript: `Execute(Form)`.
fn form_script() -> String {
    format!("procedure Execute(Form: TComponent);{BODY}")
}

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

fn color(id: &str, v: u32) -> Element {
    Element::new("item")
        .child(prop("ID", id))
        .child(prop("ResourceClassName", "TACLResourceColor"))
        .child(nested("Resource", vec![prop("Value", &v.to_string())]))
}

fn bar(name: &str) -> Element {
    let mut p = Element::new("properties");
    p.children = vec![
        prop("Alignment", "laTop"),
        prop("SizeMinimal", "0,10"),
        nested("Color", vec![prop("ID", "C.Bg")]),
    ];
    Element::new("item")
        .attr("class", "LayoutContainer")
        .attr("name", name)
        .child(p)
}

fn layout(items: Vec<Element>) -> Element {
    let mut it = Element::new("items");
    it.children = items;
    Element::new("layout").child(it)
}

fn skin() -> Skin {
    let mut res = Element::new("resources");
    res.children = vec![color("C.Bg", BG), color("C.Mark", MARK)];
    let switcher = Element::new("provider")
        .attr("name", "Switcher")
        .attr("class", "ScriptableEventHandler")
        .child(Element::new("properties").child(prop("Script", "sSwitch")));
    let schema = Element::new("skin")
        .child(Element::new("properties").child(res))
        .child(Element::new("providers").child(switcher))
        .child(
            Element::new("forms")
                .child(Element::new("form").attr("name", "Main"))
                .child(Element::new("form").attr("name", "Lib"))
                .child(
                    Element::new("form")
                        .attr("name", "Settings")
                        .attr("master", "Main"),
                ),
        );
    let site = Element::new("item")
        .attr("class", "LayoutDockSite")
        .attr("name", "LibSite")
        .child(
            Element::new("properties")
                .child(prop("Alignment", "laClient"))
                .child(
                    Element::new("property")
                        .attr("name", "AllowedForms")
                        .attr("value", "Lib")
                        .attr("default", "Lib")
                        .child(Element::new("form").attr("name", "Lib")),
                ),
        );
    let mut s = Skin::new(None);
    for (name, d) in [
        ("Schema", schema),
        ("Main", layout(vec![bar("MainBar"), site])),
        ("Lib", layout(vec![bar("LibBar")])),
        ("Settings", layout(vec![bar("SetBar")])),
        ("Loose", layout(vec![bar("LooseBar")])),
    ] {
        s.resources.push(Resource {
            kind: ResourceKind::Layout,
            name: name.into(),
            data: write_sxml(&d).unwrap(),
        });
    }
    // dasselbe Skript als Formularskript jedes Formulars und als Schema-Provider
    for name in ["sSwitch", "Main", "Lib", "Settings"] {
        let src = if name == "sSwitch" {
            handler_script()
        } else {
            form_script()
        };
        s.resources.push(Resource {
            kind: ResourceKind::Script,
            name: name.into(),
            data: write_fsxml(&source::compile(&src).unwrap()).unwrap(),
        });
    }
    s
}

fn bar_color(f: &Form, name: &str) -> Option<u32> {
    let k = f
        .nodes()
        .iter()
        .position(|n| n.name.as_deref() == Some(name))
        .unwrap();
    f.color_of(k)
}

#[test]
fn find_object_in_every_form_context() {
    let skin = skin();
    let mut loader = FormLoader::new(&skin);
    let mut main = loader.load("Main").unwrap();
    let mut settings = loader.load("Settings").unwrap();
    // Formularskripte beim ersten Layout (Main samt eingebetteter Bibliothek, Zusatzfenster)
    main.layout((200, 100));
    settings.layout((100, 50));
    assert_eq!(main.take_script_errors(), Vec::<String>::new(), "Main/Lib");
    assert_eq!(
        settings.take_script_errors(),
        Vec::<String>::new(),
        "Settings"
    );
    // Schema-Provider in jedem Kontext
    main.run_event_handler("Switcher", Value::Nil, Value::Nil)
        .unwrap();
    settings
        .run_event_handler("Switcher", Value::Nil, Value::Nil)
        .unwrap();
    main.docked_form_named_mut("Lib")
        .unwrap()
        .run_event_handler("Switcher", Value::Nil, Value::Nil)
        .unwrap();
    assert_eq!(main.take_script_errors(), Vec::<String>::new());
    assert_eq!(settings.take_script_errors(), Vec::<String>::new());
    // Wirkung: eigenes und eingebettetes Formular direkt, das Zusatzfenster über die geteilten
    // Änderungen (wie der Player sie abgleicht)
    assert_eq!(bar_color(&main, "MainBar"), Some(MARK));
    assert_eq!(
        bar_color(main.docked_form_named("Lib").unwrap(), "LibBar"),
        Some(MARK)
    );
    let changes = main.take_shared_changes();
    settings.apply_shared_changes(&changes);
    assert_eq!(bar_color(&settings, "SetBar"), Some(MARK));
    let back = settings.take_shared_changes();
    main.apply_shared_changes(&back);
    assert_eq!(bar_color(&main, "MainBar"), Some(MARK));
}

/// Auch `Form::load` (ohne Lader des Players) kennt die Namen aller Layout-Dokumente.
#[test]
fn single_form_load_knows_other_documents() {
    let skin = skin();
    let mut f = Form::load(&skin, "Settings").unwrap();
    f.layout((100, 50));
    assert_eq!(f.take_script_errors(), Vec::<String>::new());
}
