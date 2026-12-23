//! Tests Skript-Logik (Z5): Quelltext, Schritte mit Text und Baum, Handler, Umbenennen.

use super::*;
use crate::testskin;
use jam_skin_format::script::source::{compile_fsxml, strip_positions};

const HANDLER: &str = "procedure Execute(Sender, Arguments: TComponent);
begin
  { Kommentar }
  FindObject('Play').Set('Visible', False);
  Play.Set('Hint', 'x');
  Sender.Play := 1;
end;
";

/// Testskin mit echtem Skript `Klick` (Quelltext `src`).
fn skin_with_script(src: &str) -> (Skin, usize) {
    let mut s = testskin::skin();
    let i = s.resources.iter().position(|r| r.name == "Klick").unwrap();
    s.resources[i].data = compile_fsxml(src).unwrap();
    (s, i)
}

#[test]
fn source_and_edit_steps() {
    let (mut skin, i) = skin_with_script(HANDLER);
    let mut h = History::default();
    // ohne eigenen Text: Rückwandlung (ohne Kommentar)
    let shown = source_of(&skin, &h, i).unwrap();
    assert!(shown.starts_with(
        "procedure Execute(Sender, Arguments: TComponent);\nbegin\n  FindObject('Play')"
    ));
    assert!(!shown.contains("Kommentar"));
    // gültiger Text: Text und Baum
    let new = HANDLER.replace("False", "True");
    let st = edit_step(&skin, &h, i, &new, "x".into()).unwrap();
    assert_eq!(st.changes.len(), 1);
    h.push(&mut skin, st);
    assert_eq!(source_of(&skin, &h, i).unwrap(), new);
    let tree = read_fsxml(&skin.resources[i].data).unwrap();
    assert_eq!(
        strip_positions(&tree),
        strip_positions(&source::compile(&new).unwrap())
    );
    // fehlerhafter Text: nur der Text, Baum bleibt
    let bad = new.replace("True);", "True;");
    let st = edit_step(&skin, &h, i, &bad, "y".into()).unwrap();
    assert!(st.changes.is_empty());
    let data = skin.resources[i].data.clone();
    h.push(&mut skin, st);
    assert_eq!(skin.resources[i].data, data);
    let errs = errors(&skin, &h);
    assert_eq!(errs.len(), 1);
    assert_eq!(errs[0].0, "Klick");
    assert_eq!((errs[0].1.line, errs[0].1.column), (4, 41));
    // Rückgängig: Text und Baum zurück
    h.undo(&mut skin);
    assert_eq!(source_of(&skin, &h, i).unwrap(), new);
    h.undo(&mut skin);
    assert_eq!(source_of(&skin, &h, i).unwrap(), shown);
    assert_eq!(skin.resources[i].data, compile_fsxml(HANDLER).unwrap());
    h.redo(&mut skin);
    assert_eq!(source_of(&skin, &h, i).unwrap(), new);
    // gleicher Text: kein Schritt
    assert!(edit_step(&skin, &h, i, &new, "z".into()).is_none());
}

#[test]
fn handlers_and_skeletons() {
    let (mut skin, _) = skin_with_script(HANDLER);
    skin.resources.push(Resource {
        kind: ResourceKind::Script,
        name: "Zaehler".into(),
        data: compile_fsxml("procedure Execute(var State: Integer);\nbegin\nend;\n").unwrap(),
    });
    assert_eq!(handlers(&skin), ["Klick"]);
    let ev = skeleton_event("Play", "OnMouseDown");
    assert!(ev.contains("Arguments.Get('Button')"));
    assert!(is_event_handler(&compile_fsxml(&ev).unwrap()));
    let form = skeleton_form("AIMPMainForm");
    let p = Program::from_node(&source::compile(&form).unwrap()).unwrap();
    assert_eq!(
        p.entry_point().unwrap().params[0].group.names[0].name,
        "EventData"
    );
    assert!(!is_event_handler(&compile_fsxml(&form).unwrap()));
}

#[test]
fn rename_places_in_tree_and_text() {
    let (mut skin, i) = skin_with_script(HANDLER);
    let h = History::default();
    let (places, changes, texts) = rename_in_scripts(&skin, &h, "play", "Start");
    // Zeichenkette und Designator-Anfang; `Sender.Play` (Eigenschaft) bleibt
    assert_eq!(places.len(), 2, "{places:?}");
    assert!(places[0].literal && !places[1].literal);
    assert_eq!((places[0].line, places[1].line), (4, 5));
    assert!(texts.is_empty());
    assert_eq!(changes.len(), 1);
    skin.resources[i] = changes[0].after.clone().unwrap();
    let text = source_of(&skin, &h, i).unwrap();
    assert!(text.contains("FindObject('Start')") && text.contains("  Start.Set('Hint', 'x');"));
    assert!(text.contains("Sender.Play := 1;"));
    // mit eigenem Text: Kommentar bleibt, Text und Baum geändert
    let (mut skin, i) = skin_with_script(HANDLER);
    let mut h = History::default();
    let st = edit_step(
        &skin,
        &h,
        i,
        &format!("{HANDLER}// Play bleibt im Kommentar\n"),
        "e".into(),
    )
    .unwrap();
    h.push(&mut skin, st);
    let (places, changes, texts) = rename_in_scripts(&skin, &h, "Play", "Start");
    assert_eq!(places.len(), 2);
    assert_eq!(texts.len(), 1);
    let after = texts[0].after.as_deref().unwrap();
    assert!(after.contains("{ Kommentar }") && after.contains("// Play bleibt im Kommentar"));
    assert!(after.contains("FindObject('Start')") && after.contains("Sender.Play"));
    assert_eq!(changes.len(), 1);
    // kein Treffer: nichts
    let (p, c, t) = rename_in_scripts(&skin, &h, "Nirgends", "X");
    assert!(p.is_empty() && c.is_empty() && t.is_empty());
}
