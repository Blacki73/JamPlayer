//! BUG-112 (`skin-library.md` §3d): Farbschema eines Skins per Skript. Eigener Muster-Skin
//! nach der beschriebenen Kette: `ThemeController` (`LogicalOperatorCounter`, `Module` 3) und
//! `AIMPMainForm.NightMode` → `ThemeSwitcherHelper` (`LogicalOperatorCommutator`,
//! `If(Value1=0, Value2, Value1=2)`) → `ThemeSwitcher` (`ScriptableOperatorCounter`) mit einem
//! Skript, das `FindResource(Name).Set('ID', Name + '.Light'/'.Dark')` zwischen
//! `BeginUpdateResources`/`EndUpdateResources` aufruft. Alles synthetisch.

#[path = "common/pascal.rs"]
mod pascal;

use std::sync::Arc;

use jam_render::Surface;
use jam_skin_engine::{ExprValue, Form, RestState};
use jam_skin_format::xml::{write_sxml, Element};
use jam_skin_format::{Resource, ResourceKind, Skin};

const LIGHT: u32 = 0xFFEE_DDCC;
const DARK: u32 = 0xFF22_3344;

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

fn color_value(id: &str, value: u32) -> Element {
    Element::new("item")
        .child(prop("ID", id))
        .child(prop("ResourceClassName", "TACLResourceColor"))
        .child(nested("Resource", vec![prop("Value", &value.to_string())]))
}

fn color_link(id: &str, to: &str) -> Element {
    Element::new("item")
        .child(prop("ID", id))
        .child(prop("ResourceClassName", "TACLResourceColor"))
        .child(nested("Resource", vec![prop("ID", to)]))
}

pub const THEME_SCRIPT: &str = "
procedure Execute(var State: Integer);
var s: string;
begin
  if State = 1 then s := 'Dark' else s := 'Light';
  BeginUpdateResources;
  FindResource('Test.Color.Bg').Set('ID', 'Test.Color.Bg.' + s);
  EndUpdateResources;
end;";

/// Schema mit den Farben und der Kette, Formular „Main“ mit einem `Panel` in
/// `Test.Color.Bg` (`laClient`).
fn theme_skin() -> Skin {
    let panel = Element::new("control")
        .attr("class", "Panel")
        .attr("name", "Bg")
        .child(
            Element::new("properties")
                .child(
                    Element::new("property")
                        .attr("name", "PlaceInfo")
                        .attr("anchors", "1,1,0,0")
                        .attr("margins", "0,0,0,0")
                        .attr("Size", "100,60"),
                )
                .child(nested("Color", vec![prop("ID", "Test.Color.Bg")])),
        );
    theme_skin_with(vec![], vec![panel], THEME_SCRIPT)
}

/// Wie [`theme_skin`] mit weiteren Verzeichniseinträgen, Steuerelementen und Skript.
fn theme_skin_with(extra: Vec<Element>, controls: Vec<Element>, script: &str) -> Skin {
    let mut res = Element::new("resources");
    res.children = vec![
        color_link("Test.Color.Bg", "Test.Color.Bg.Light"),
        color_value("Test.Color.Bg.Light", LIGHT),
        color_value("Test.Color.Bg.Dark", DARK),
    ];
    res.children.extend(extra);
    let mut providers = Element::new("providers");
    providers.children = vec![
        provider(
            "ThemeController",
            "LogicalOperatorCounter",
            &[("Module", "3")],
            vec![],
        ),
        provider(
            "ThemeSwitcherHelper",
            "LogicalOperatorCommutator",
            &[("Expression", "If(Value1=0, Value2, Value1=2)")],
            vec![
                link("ThemeController", "Position", "Value1"),
                link("AIMPMainForm", "NightMode", "Value2"),
            ],
        ),
        provider(
            "ThemeSwitcher",
            "ScriptableOperatorCounter",
            &[("Module", "2"), ("Script", "ThemeSwitcher")],
            vec![link("ThemeSwitcherHelper", "Result", "Position")],
        ),
    ];
    let schema = Element::new("skin")
        .child(Element::new("properties").child(res))
        .child(providers)
        .child(Element::new("forms").child(Element::new("form").attr("name", "Main")));
    let mut c = Element::new("controls");
    c.children = controls;
    let main = Element::new("layout").child(c);
    let mut s = Skin::new(None);
    for (name, d) in [("Schema", schema), ("Main", main)] {
        s.resources.push(Resource {
            kind: ResourceKind::Layout,
            name: name.into(),
            data: write_sxml(&d).unwrap(),
        });
    }
    s.resources.push(Resource {
        kind: ResourceKind::Script,
        name: "ThemeSwitcher".into(),
        data: pascal::fsxml(script),
    });
    s
}

fn pixel(f: &Form) -> u32 {
    let mut s = Surface::new(100, 60).unwrap();
    f.render(&mut s);
    let rgba = s.to_rgba();
    let k = (30 * 100 + 50) * 4;
    0xFF00_0000 | u32::from(rgba[k]) << 16 | u32::from(rgba[k + 1]) << 8 | u32::from(rgba[k + 2])
}

fn night(f: &mut Form, on: bool) {
    let mut r = RestState::default();
    r.set_form_pin("NightMode", ExprValue::Int(i64::from(on)));
    f.set_pin_source(Arc::new(r));
    f.layout((100, 60));
}

/// Kette vollständig: Auto folgt `NightMode`, Hell/Dunkel über `ThemeController.Position`
/// (geschrieben wie von einem Knopf bzw. Menüeintrag); `Set('ID', …)` wirkt auf den
/// Verzeichniseintrag, die Farbe des Panels wird neu aufgelöst und gezeichnet.
#[test]
fn theme_switcher_chain_recolors() {
    let mut f = Form::load(&theme_skin(), "Main").unwrap();
    f.layout((100, 60));
    assert!(
        f.warnings().iter().all(|w| !w.contains("Skript")),
        "{:?}",
        f.warnings()
    );
    assert_eq!(pixel(&f), LIGHT, "Auto, NightMode 0 → hell");
    night(&mut f, true);
    assert_eq!(pixel(&f), DARK, "Auto, NightMode 1 → dunkel");
    assert_eq!(f.resources().color("Test.Color.Bg"), Some(DARK));
    // Hell (1) trotz NightMode
    assert!(f.write_pin("ThemeController", "Position", &ExprValue::Int(1)));
    f.layout((100, 60));
    assert_eq!(pixel(&f), LIGHT, "Hell");
    assert!(f.write_pin("ThemeController", "Position", &ExprValue::Int(2)));
    f.layout((100, 60));
    assert_eq!(pixel(&f), DARK, "Dunkel");
    night(&mut f, false);
    assert_eq!(pixel(&f), DARK, "Dunkel bleibt ohne NightMode");
    assert!(f.write_pin("ThemeController", "Position", &ExprValue::Int(0)));
    f.layout((100, 60));
    assert_eq!(pixel(&f), LIGHT, "wieder Auto");
}

/// Zwei Formulare desselben Skins (wie Hauptfenster und abgedocktes Fenster): die Wahl im
/// einen geht über [`Form::take_shared_changes`] / [`Form::apply_shared_changes`] ans andere
/// – Zählerposition und geänderte Verzeichniseinträge; die Position lässt sich je Skin
/// speichern ([`Form::counter_positions`]).
#[test]
fn theme_choice_reaches_other_forms() {
    let s = theme_skin();
    let mut a = Form::load(&s, "Main").unwrap();
    let mut b = Form::load(&s, "Main").unwrap();
    a.layout((100, 60));
    b.layout((100, 60));
    let _ = a.take_shared_changes();
    let _ = b.take_shared_changes();
    assert!(a.write_pin("ThemeController", "Position", &ExprValue::Int(2)));
    a.layout((100, 60));
    assert_eq!(pixel(&a), DARK);
    let c = a.take_shared_changes();
    assert_eq!(c.counters, vec![("ThemeController".to_owned(), 2)]);
    assert!(c.resources.iter().any(|e| e.id == "Test.Color.Bg"));
    assert!(b.apply_shared_changes(&c));
    b.layout((100, 60));
    assert_eq!(pixel(&b), DARK);
    // kein Echo
    assert!(b.take_shared_changes().counters.is_empty());
    assert!(!b.apply_shared_changes(&c));
    assert_eq!(
        b.counter_positions(),
        vec![("ThemeController".to_owned(), 2)]
    );
    // gespeicherte Position beim nächsten Start vor dem ersten Layout setzen
    let mut fresh = Form::load(&s, "Main").unwrap();
    let restore = jam_skin_engine::SharedChanges {
        counters: b.counter_positions(),
        ..jam_skin_engine::SharedChanges::default()
    };
    fresh.apply_shared_changes(&restore);
    fresh.layout((100, 60));
    assert_eq!(pixel(&fresh), DARK);
}

const TAHOMA: &str = "/usr/share/wine/fonts/tahoma.ttf";

/// Hervorhebung beim Überfahren je Liste (§3d, Antwort 545): `RowColorHovered` der
/// Bibliothekstabelle verweist auf einen Verzeichniseintrag, dessen helle Variante
/// durchsichtig ist (wie `Skin.Color.None`) und dessen dunkle deckt. Hell: keine
/// Hervorhebung; nach dem Wechsel auf Dunkel löst die Liste die Farbe neu auf und hebt hervor.
#[test]
fn hover_color_follows_theme() {
    if !std::path::Path::new(TAHOMA).exists() {
        eprintln!("übersprungen: {TAHOMA} fehlt (siehe Containerfile)");
        return;
    }
    const HOVER: u32 = 0xFF10_C040;
    let script = "
procedure Execute(var State: Integer);
var s: string;
begin
  if State = 1 then s := 'Dark' else s := 'Light';
  BeginUpdateResources;
  FindResource('Test.Color.Bg').Set('ID', 'Test.Color.Bg.' + s);
  FindResource('Test.Color.Hover').Set('ID', 'Test.Color.Hover.' + s);
  EndUpdateResources;
end;";
    let extra = vec![
        color_link("Test.Color.Hover", "Test.Color.Hover.Light"),
        color_value("Test.Color.Hover.Light", 0),
        color_value("Test.Color.Hover.Dark", HOVER),
    ];
    let mut tbl = Element::new("control").attr("name", "Tbl").child(
        Element::new("properties")
            .child(
                Element::new("property")
                    .attr("name", "PlaceInfo")
                    .attr("anchors", "1,1,0,0")
                    .attr("margins", "0,0,0,0")
                    .attr("Size", "300,100"),
            )
            .child(nested(
                "Font",
                vec![
                    prop("Name", "Tahoma"),
                    prop("Height", "-11"),
                    prop("Color", "-1"),
                ],
            ))
            .child(nested(
                "Style",
                vec![nested(
                    "RowColorHovered",
                    vec![prop("ID", "Test.Color.Hover")],
                )],
            )),
    );
    tbl.attributes.push(("link".into(), "MLTable".into()));
    let s = theme_skin_with(extra, vec![tbl], script);
    let mut f = Form::load(&s, "Main").unwrap();
    let rest = |night: bool| {
        let mut st = RestState::default();
        st.set_form_pin("NightMode", ExprValue::Int(i64::from(night)));
        let cells = vec!["MMMM".to_string(); jam_skin_engine::ML_COLUMNS.len()];
        st.set_library(jam_skin_engine::LibraryView {
            rows: Arc::new(vec![cells.clone(), cells]),
            selected: vec![false, false],
            ..Default::default()
        });
        Arc::new(st)
    };
    f.set_pin_source(rest(false));
    f.layout((300, 100));
    let y1 = (0..100)
        .find(|&y| f.library_hit(150, y) == Some(jam_skin_engine::LibraryHit::Row(1)))
        .expect("Zeile 1");
    let shot = |f: &Form| {
        let mut sf = Surface::new(300, 100).unwrap();
        f.render(&mut sf);
        sf.to_rgba()
    };
    let has_hover = |px: &[u8]| {
        px.chunks(4).any(|p| {
            (p[0], p[1], p[2]) == (0x40, 0xC0, 0x10) || (p[0], p[1], p[2]) == (0x10, 0xC0, 0x40)
        })
    };
    f.pointer_move(150, y1 + 2);
    assert!(
        !has_hover(&shot(&f)),
        "hell: durchsichtig, keine Hervorhebung"
    );
    f.set_pin_source(rest(true));
    f.layout((300, 100));
    f.pointer_move(150, y1 + 3);
    assert!(
        has_hover(&shot(&f)),
        "dunkel: Hervorhebung in der neuen Farbe"
    );
}

/// `PlaybackState::night_mode` (Portal des Desktops) setzt `<Formular>.NightMode`.
#[test]
fn night_mode_from_playback_state() {
    let mut f = Form::load(&theme_skin(), "Main").unwrap();
    let st = jam_skin_engine::PlaybackState {
        night_mode: true,
        ..Default::default()
    };
    f.set_pin_source(Arc::new(st.pin_source()));
    f.layout((100, 60));
    assert_eq!(pixel(&f), DARK);
    f.set_pin_source(Arc::new(
        jam_skin_engine::PlaybackState::default().pin_source(),
    ));
    f.layout((100, 60));
    assert_eq!(pixel(&f), LIGHT);
}

/// Bibliothekstabelle (`link` = `MLTable`) mit `StyleFilterBox` › `StyleTreeList` aus `list`.
fn table_with_filter_box(list: Vec<Element>) -> Element {
    let mut tbl = Element::new("control").attr("name", "Tbl").child(
        Element::new("properties")
            .child(
                Element::new("property")
                    .attr("name", "PlaceInfo")
                    .attr("anchors", "1,1,0,0")
                    .attr("margins", "0,0,0,0")
                    .attr("Size", "100,60"),
            )
            .child(nested(
                "StyleFilterBox",
                vec![nested("StyleTreeList", list)],
            )),
    );
    tbl.attributes.push(("link".into(), "MLTable".into()));
    tbl
}

/// `skin-library.md` §3d (2026-12-26): Farben der Filterliste aus `MLTable` ›
/// `StyleFilterBox` › `StyleTreeList` (Hintergrund, Zeilen, Hover, Schrift); Alpha 0
/// (`Skin.Color.None`) gilt als nicht gesetzt; das Farbschema wirkt auch hier.
#[test]
fn filter_box_colors_follow_theme() {
    const HOVER: u32 = 0xFFED_A559;
    const TEXT: u32 = 0xFF10_2030;
    let script = "
procedure Execute(var State: Integer);
var s: string;
begin
  if State = 1 then s := 'Dark' else s := 'Light';
  BeginUpdateResources;
  FindResource('Test.Color.Bg').Set('ID', 'Test.Color.Bg.' + s);
  FindResource('Test.Color.Hover').Set('ID', 'Test.Color.Hover.' + s);
  EndUpdateResources;
end;";
    let extra = vec![
        color_link("Test.Color.Hover", "Test.Color.Hover.Light"),
        color_value("Test.Color.Hover.Light", HOVER),
        color_value("Test.Color.Hover.Dark", 0),
        color_value("Test.Color.Text", TEXT),
        color_value("Test.Color.None", 0),
    ];
    let id = |name: &str, to: &str| nested(name, vec![prop("ID", to)]);
    let tbl = table_with_filter_box(vec![
        id("BackgroundColor", "Test.Color.Bg"),
        id("RowColor1", "Test.Color.None"),
        id("RowColor2", "Test.Color.Bg"),
        id("RowColorHovered", "Test.Color.Hover"),
        id("RowColorHoveredText", "Test.Color.Text"),
        id("RowColorText", "Test.Color.Text"),
    ]);
    let s = theme_skin_with(extra, vec![tbl], script);
    let mut f = Form::load(&s, "Main").unwrap();
    night(&mut f, false);
    let c = f.filter_box_colors().expect("Farben der Filterliste");
    assert_eq!(c.background, Some(LIGHT));
    assert_eq!(c.rows, [None, Some(LIGHT)]);
    assert_eq!(c.hover, Some(HOVER));
    assert_eq!(c.hover_text, Some(TEXT));
    assert_eq!(c.text, Some(TEXT));
    assert_eq!((c.border, c.selected_text), (None, None));
    night(&mut f, true);
    let c = f.filter_box_colors().unwrap();
    assert_eq!(c.background, Some(DARK));
    assert_eq!(c.hover, None, "dunkel: Skin.Color.None, keine Hervorhebung");
    // ohne Gruppe bzw. ohne gesetzte Farbe: keine Skin-Farben
    let empty = theme_skin_with(vec![], vec![table_with_filter_box(vec![])], THEME_SCRIPT);
    assert_eq!(
        Form::load(&empty, "Main").unwrap().filter_box_colors(),
        None
    );
    assert_eq!(
        Form::load(&theme_skin(), "Main")
            .unwrap()
            .filter_box_colors(),
        None
    );
}
