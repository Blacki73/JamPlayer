//! Tests der Ablage (Z6): Sammeln der Ressourcen, Text hin und zurück, Einfügen mit
//! eindeutigen Namen und Link-Korrektur, Ressourcen zwischen Skins.

use super::*;
use crate::testskin;
use jam_skin_format::script::source::{compile_fsxml, to_source};

const KLICK: &str = "procedure Execute(Sender, Arguments: TComponent);
begin
  FindObject('Play').Set('Hint', 'x');
  FindObject('Box').Set('Hint', 'y');
end;";

fn skin() -> Skin {
    let mut s = testskin::skin();
    let i = s.resources.iter().position(|r| r.name == "Klick").unwrap();
    s.resources[i].data = compile_fsxml(KLICK).unwrap();
    s
}

fn main_layout(s: &Skin) -> Element {
    let r = s
        .resources
        .iter()
        .find(|r| r.name == "AIMPMainForm")
        .unwrap();
    edit::read_doc(&r.data).unwrap().1
}

fn find<'a>(e: &'a Element, name: &str) -> Option<&'a Element> {
    if e.get_attr("name") == Some(name) && matches!(e.name.as_str(), "item" | "control") {
        return Some(e);
    }
    e.children.iter().find_map(|c| find(c, name))
}

fn value(e: &Element, prop: &str) -> Option<String> {
    e.children
        .iter()
        .filter(|c| c.name == "properties")
        .flat_map(|p| &p.children)
        .find(|p| p.get_attr("name") == Some(prop))
        .and_then(|p| p.get_attr("value"))
        .map(str::to_owned)
}

fn links(e: &Element) -> Vec<String> {
    let mut out = Vec::new();
    fn rec(e: &Element, out: &mut Vec<String>) {
        if e.name == "link" {
            out.push(e.get_attr("Source").unwrap_or("").to_owned());
        }
        for c in &e.children {
            rec(c, out);
        }
    }
    rec(e, &mut out);
    out
}

/// `Play` und `Box` (mit `Inner`, das an `Box` gebunden wird) aus dem Testskin.
fn sample(s: &Skin) -> Vec<Element> {
    let l = main_layout(s);
    let play = find(&l, "Play").unwrap().clone();
    let mut boxe = find(&l, "Box").unwrap().clone();
    // Inner bindet an Box (intern) und an Bar (außerhalb)
    let inner = boxe
        .children
        .iter_mut()
        .find(|c| c.name == "controls")
        .unwrap()
        .children
        .iter_mut()
        .find(|c| c.get_attr("name") == Some("Inner"))
        .unwrap();
    edit::set_binding(
        inner,
        None,
        Some(&[
            "Visibility".into(),
            "Box".into(),
            "Visibility".into(),
            String::new(),
            String::new(),
        ]),
    );
    edit::set_binding(
        inner,
        None,
        Some(&[
            "Action".into(),
            "Bar".into(),
            "Action".into(),
            String::new(),
            String::new(),
        ]),
    );
    vec![play, boxe]
}

#[test]
fn collect_and_text_round_trip() {
    let s = skin();
    let c = collect(&s, "AIMPMainForm", sample(&s));
    let names: Vec<&str> = c.resources.iter().map(|r| r.name.as_str()).collect();
    // Bild des Knopfs und Skript des Ereignisses; das Bild von SecondForm nicht
    assert_eq!(names, ["Btn", "Klick"]);
    let t = to_text(&c);
    assert!(t.contains(MIME) && t.contains("<jamskin-clipboard"));
    assert_eq!(from_text(&t), Some(c));
    assert_eq!(from_text("<layout/>"), None);
    assert_eq!(from_text("kein XML"), None);
}

#[test]
fn paste_same_skin_renames_and_fixes_links() {
    let s = skin();
    let c = collect(&s, "AIMPMainForm", sample(&s));
    let p = prepare(&s, &c, false);
    assert_eq!(
        p.renamed,
        [
            ("Play".to_owned(), "Play1".to_owned()),
            ("Box".into(), "Box1".into()),
            ("Inner".into(), "Inner1".into())
        ]
    );
    let play = &p.elements[0];
    assert_eq!(play.get_attr("name"), Some("Play1"));
    // Aktion außerhalb bleibt
    assert_eq!(links(play), ["acPlayerPlayPause"]);
    // Bindung intern → neuer Name, nach außen (Bar) bleibt
    let inner = find(&p.elements[1], "Inner1").unwrap();
    assert_eq!(links(inner), ["Box1", "Bar"]);
    // Bild gleich → wiederverwendet; Skript nennt Play → Kopie mit neuem Namen
    assert_eq!(p.resources.len(), 1);
    assert_eq!(p.resources[0].name, "Klick2");
    assert_eq!(value(play, "OnClick").as_deref(), Some("Klick2"));
    let src =
        to_source(&jam_skin_format::script::read_fsxml(&p.resources[0].data).unwrap()).unwrap();
    // FindObject('Play') im Teilbaum → Play1; Box ist ebenfalls kopiert → Box1
    assert!(
        src.contains("FindObject('Play1')") && src.contains("FindObject('Box1')"),
        "{src}"
    );
    assert_eq!(
        p.renamed_resources,
        [("Klick".to_owned(), "Klick2".to_owned())]
    );
}

#[test]
fn script_refs_outside_stay() {
    let s = skin();
    let l = main_layout(&s);
    let play = find(&l, "Play").unwrap().clone();
    let c = collect(&s, "AIMPMainForm", vec![play]);
    let p = prepare(&s, &c, false);
    let src =
        to_source(&jam_skin_format::script::read_fsxml(&p.resources[0].data).unwrap()).unwrap();
    assert!(
        src.contains("FindObject('Play1')") && src.contains("FindObject('Box')"),
        "{src}"
    );
}

#[test]
fn paste_other_skin_copies_and_renames_resources() {
    let s = skin();
    let c = collect(&s, "AIMPMainForm", sample(&s));
    // Ziel: Vorlage „Neuer Skin“ – kein Btn, kein Klick, keine gleichen Namen
    let t = crate::template::skin();
    let p = prepare(&t, &c, false);
    assert!(p.renamed.is_empty(), "{:?}", p.renamed);
    let names: Vec<&str> = p.resources.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["Btn", "Klick"]);
    assert_eq!(p.resources[1].data, compile_fsxml(KLICK).unwrap());
    // Ziel mit anderem Bild „Btn“ und gleichem Skript „Klick“
    let mut t2 = t.clone();
    let mut other = s
        .resources
        .iter()
        .find(|r| r.name == "Bg2")
        .unwrap()
        .clone();
    other.name = "Btn".into();
    t2.resources.push(other);
    t2.resources.push(
        s.resources
            .iter()
            .find(|r| r.name == "Klick")
            .unwrap()
            .clone(),
    );
    let p = prepare(&t2, &c, false);
    let names: Vec<&str> = p.resources.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["Btn2"]);
    assert_eq!(value(&p.elements[0], "Skin").as_deref(), Some("Btn2"));
    assert_eq!(value(&p.elements[0], "OnClick").as_deref(), Some("Klick"));
    assert_eq!(p.renamed_resources, [("Btn".to_owned(), "Btn2".to_owned())]);
}

#[test]
fn copy_scripts_always_for_clone() {
    let s = skin();
    let l = main_layout(&s);
    let c = Clip {
        form: "AIMPMainForm".into(),
        resources: referenced(&s, std::slice::from_ref(&l))
            .into_iter()
            .map(|i| s.resources[i].clone())
            .collect(),
        elements: vec![l],
    };
    let p = prepare(&s, &c, true);
    // alle Elemente umbenannt, Skript kopiert
    assert!(p.renamed.iter().any(|(o, n)| o == "Main" && n == "Main1"));
    let names: Vec<&str> = p.resources.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["Klick2"]);
    assert_eq!(skin_names(&s).len(), 6);
}
