//! Tests des Skript-Editors und der Bindungen (Z5): Öffnen, Tippen mit laufender Prüfung,
//! Sprung zum Fehler, Rückgängig im Verlauf, Einrücken, Suchen, Speichern mit Fehler nur nach
//! Rückfrage, Handler anlegen (Engine führt ihn aus), Formularskript, Bindungen bearbeiten,
//! Umbenennen in Skripten. Nur eigene, im Test erzeugte Daten.

use super::*;
use crate::testskin;
use jam_skin_format::script::read_fsxml;
use jam_skin_format::script::source::{compile, compile_fsxml, strip_positions};
use jam_skin_format::{read_skin, write_acs5, Skin};

const KLICK: &str = "procedure Execute(Sender, Arguments: TComponent);
begin
  FindObject('Box').Set('Hint', 'alt');
end;";

/// Testskin, in dem `Klick` ein echtes Skript ist.
fn skin() -> Skin {
    let mut s = testskin::skin();
    let i = s.resources.iter().position(|r| r.name == "Klick").unwrap();
    s.resources[i].data = compile_fsxml(KLICK).unwrap();
    s
}

fn editor() -> Editor {
    let bytes = write_acs5(&skin(), &[5u8; 16]).unwrap().data;
    let m = SkinModel::from_bytes(Path::new("test.acs5"), &bytes).unwrap();
    let mut e = Editor::new();
    e.state_file = None;
    e.set_model(m);
    e.size = SIZE;
    e
}

fn key(e: &mut Editor, k: Key) {
    e.key_event(Some(k), None);
}

fn shift(e: &mut Editor, k: Key) {
    e.mods.shift = true;
    e.key_event(Some(k), None);
    e.mods = KeyModifiers::default();
}

fn typ(e: &mut Editor, s: &str) {
    for c in s.chars() {
        e.key_event(None, Some(&c.to_string()));
    }
}

fn ctrl(e: &mut Editor, c: char) {
    e.mods = KeyModifiers {
        ctrl: true,
        shift: false,
        alt: false,
    };
    e.key_event(Some(Key::Char(c)), None);
    e.mods = KeyModifiers::default();
}

fn tmp(name: &str) -> PathBuf {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static N: AtomicUsize = AtomicUsize::new(0);
    let k = N.fetch_add(1, Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("jam-skin-editor-z5-{}-{k}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d.join(name)
}

fn select(e: &mut Editor, name: &str) {
    let k = e
        .model
        .as_ref()
        .unwrap()
        .tree
        .iter()
        .position(|t| t.name == name)
        .unwrap();
    e.reveal_entry(k);
}

fn open_klick(e: &mut Editor) {
    e.tab = Tab::Resources;
    e.focus = Focus::List;
    let k = e
        .model
        .as_ref()
        .unwrap()
        .resources
        .iter()
        .position(|r| r.name == "Klick")
        .unwrap();
    e.res_selected = Some(k);
    key(e, Key::Enter);
    assert_eq!(e.focus, Focus::Code);
}

fn res<'a>(e: &'a Editor, name: &str) -> &'a jam_skin_format::Resource {
    e.model
        .as_ref()
        .unwrap()
        .skin
        .resources
        .iter()
        .find(|r| r.name == name)
        .unwrap_or_else(|| panic!("{name} fehlt"))
}

fn state_line(e: &Editor, prefix: &str) -> String {
    e.state_text()
        .lines()
        .find(|l| l.starts_with(prefix))
        .unwrap_or_else(|| panic!("{prefix} fehlt:\n{}", e.state_text()))
        .to_owned()
}

/// Öffnen, Tippen (zusammengefasst), Fehler mit Lage, Sprung, Rückgängig/Wiederholen im Verlauf,
/// alter Baum bleibt bei Fehlern, Kommentarhinweis, Bild zeichnet sich.
#[test]
fn open_type_error_jump_undo() {
    let mut e = editor();
    open_klick(&mut e);
    assert_eq!(state_line(&e, "script="), "script=Klick|1|1|code");
    assert_eq!(state_line(&e, "script_error="), "script_error=-");
    let original = e.script_text();
    assert_eq!(original, format!("{KLICK}\n"));
    let tree = res(&e, "Klick").data.clone();
    // Zeile 3 ans Ende, `);` löschen: Fehler in Zeile 4
    key(&mut e, Key::Down);
    key(&mut e, Key::Down);
    key(&mut e, Key::End);
    key(&mut e, Key::Backspace);
    key(&mut e, Key::Backspace);
    assert!(
        state_line(&e, "script_error=").starts_with("script_error=4:1:"),
        "{}",
        e.state_text()
    );
    assert_eq!(res(&e, "Klick").data, tree, "alter Baum bleibt");
    // Sprung zur Fehlerstelle
    key(&mut e, Key::Home);
    ctrl(&mut e, 'g');
    assert_eq!(state_line(&e, "script="), "script=Klick|4|1|code");
    // Rückgängig: Text wieder fehlerfrei
    ctrl(&mut e, 'z');
    assert_eq!(e.script_text(), original);
    assert_eq!(state_line(&e, "script_error="), "script_error=-");
    ctrl(&mut e, 'y');
    assert!(e.script_error().is_some());
    ctrl(&mut e, 'z');
    // Tippen: ein Schritt, Baum folgt sofort
    key(&mut e, Key::Up);
    key(&mut e, Key::End);
    let before = e.history.undo_len();
    typ(&mut e, " FindObject('Box').Set('Visible', False);");
    assert_eq!(e.history.undo_len(), before + 1, "Eingaben zusammengefasst");
    assert_eq!(state_line(&e, "script_error="), "script_error=-");
    let t = read_fsxml(&res(&e, "Klick").data).unwrap();
    assert_eq!(
        strip_positions(&t),
        strip_positions(&compile(&e.script_text()).unwrap())
    );
    assert!(e.dirty());
    // Kommentar: Hinweis
    key(&mut e, Key::Enter);
    typ(&mut e, "// Hinweis");
    assert!(e.state_text().contains("script_comments=true"));
    assert!(e.draw(e.size).is_some());
    // Escape schließt, Enter öffnet wieder mit demselben Text
    let text = e.script_text();
    key(&mut e, Key::Escape);
    assert!(e.script.is_none() && e.focus == Focus::List);
    key(&mut e, Key::Enter);
    assert_eq!(e.script_text(), text);
}

/// Einrücken mit Tab/Umschalt+Tab, neue Zeile übernimmt Einrückung, Suchen mit Strg+F.
#[test]
fn indent_newline_find() {
    let mut e = editor();
    open_klick(&mut e);
    // Zeilen 2–3 auswählen und einrücken
    key(&mut e, Key::Down);
    shift(&mut e, Key::Down);
    shift(&mut e, Key::End);
    key(&mut e, Key::Tab);
    let lines: Vec<String> = e.script_text().lines().map(str::to_owned).collect();
    assert_eq!(lines[1], "  begin");
    assert_eq!(lines[2], "    FindObject('Box').Set('Hint', 'alt');");
    shift(&mut e, Key::Tab);
    assert_eq!(e.script_text(), format!("{KLICK}\n"));
    // neue Zeile nach `begin`: eine Stufe tiefer
    key(&mut e, Key::Up);
    key(&mut e, Key::End);
    key(&mut e, Key::Enter);
    assert_eq!(state_line(&e, "script="), "script=Klick|3|3|code");
    // ohne Auswahl: Tab fügt Leerzeichen bis zur nächsten Stufe ein
    key(&mut e, Key::Tab);
    assert_eq!(e.script_text().lines().nth(2), Some("    "));
    // Zeilenumbruch und Leerzeichen sind fortlaufende Eingabe: ein Schritt
    ctrl(&mut e, 'z');
    assert_eq!(e.script_text(), format!("{KLICK}\n"));
    // Suchen (ohne Groß-/Kleinschreibung), Treffer ausgewählt
    ctrl(&mut e, 'f');
    typ(&mut e, "hint");
    assert!(e.state_text().contains("script_find=hint"));
    assert!(state_line(&e, "script=").ends_with("|find"));
    key(&mut e, Key::Enter);
    let v = e.script.as_ref().unwrap();
    assert_eq!((v.anchor, v.cur), (Some((2, 25)), (2, 29)));
    key(&mut e, Key::Escape);
    assert!(e.script.as_ref().unwrap().find.is_none());
    // nicht gefunden: Meldung
    ctrl(&mut e, 'f');
    typ(&mut e, "nirgends");
    key(&mut e, Key::Enter);
    assert!(e.message.as_deref().unwrap_or("").contains("nirgends"));
}

/// Speichern mit Skriptfehler nur nach Rückfrage; „Zum Fehler“ springt, „Mit altem Baum
/// speichern“ schreibt den zuletzt gültigen Baum.
#[test]
fn save_with_error_asks() {
    let mut e = editor();
    let p = tmp("fehler.acs5");
    e.write_to(&p).unwrap();
    open_klick(&mut e);
    key(&mut e, Key::Down);
    key(&mut e, Key::Down);
    key(&mut e, Key::End);
    typ(&mut e, " x =");
    let tree = res(&e, "Klick").data.clone();
    ctrl(&mut e, 's');
    assert!(matches!(e.modal, Some(Modal::Ask { .. })), "{:?}", e.modal);
    assert!(e.state_text().contains("modal=ask"));
    assert!(e.draw(e.size).is_some());
    // Vorgabe: „Zum Fehler“
    key(&mut e, Key::Enter);
    assert!(e.modal.is_none());
    assert_eq!(e.focus, Focus::Code);
    let err = e.script_error().unwrap();
    let v = e.script.as_ref().unwrap();
    assert_eq!(
        (v.cur.0 + 1, v.cur.1 + 1),
        (err.line as usize, err.column as usize)
    );
    assert!(e.dirty());
    // jetzt speichern mit altem Baum
    ctrl(&mut e, 's');
    if let Some(Modal::Ask { sel, .. }) = &mut e.modal {
        *sel = 0;
    }
    key(&mut e, Key::Enter);
    assert!(e.modal.is_none());
    assert!(!e.dirty());
    let back = read_skin(&std::fs::read(&p).unwrap()).unwrap().skin;
    let k = back.resources.iter().find(|r| r.name == "Klick").unwrap();
    assert_eq!(k.data, tree);
    let _ = std::fs::remove_file(&p);
}

/// Handler anlegen (Strg+H auf der Ereigniszeile): Skript mit Gerüst, Eigenschaft gesetzt, ein
/// Schritt; im Editor ergänzt, gespeichert, die Engine führt ihn beim Klick aus.
#[test]
fn new_handler_runs_in_engine() {
    let mut e = editor();
    select(&mut e, "Play");
    key(&mut e, Key::Tab);
    assert_eq!(e.focus, Focus::Inspector);
    e.insp_sel = Some("OnClick".into());
    // Auswahl im Ereignis-Editor: Handler-Skripte
    key(&mut e, Key::Enter);
    let opts = e.editor.as_ref().unwrap().options.clone();
    assert!(opts.iter().any(|o| o == "Klick"), "{opts:?}");
    key(&mut e, Key::Escape);
    e.focus = Focus::Inspector;
    e.insp_sel = Some("OnClick".into());
    let before = e.history.undo_len();
    ctrl(&mut e, 'h');
    assert_eq!(e.history.undo_len(), before + 1);
    assert!(e.script.is_some(), "{:?} {:?}", e.info, e.message);
    assert_eq!(e.script.as_ref().unwrap().name, "Play_OnClick");
    assert_eq!(e.focus, Focus::Code);
    assert!(e
        .script_text()
        .starts_with("procedure Execute(Sender, Arguments: TComponent);"));
    // Rumpf ergänzen (Zeile 3 ist der Hinweis-Kommentar)
    key(&mut e, Key::Down);
    key(&mut e, Key::Down);
    key(&mut e, Key::End);
    key(&mut e, Key::Enter);
    typ(&mut e, "FindObject('Box').Set('Hint', 'geklickt');");
    assert_eq!(state_line(&e, "script_error="), "script_error=-");
    let p = tmp("handler.acs5");
    e.write_to(&p).unwrap();
    let back = read_skin(&std::fs::read(&p).unwrap()).unwrap().skin;
    let mut f = jam_skin_engine::Form::load(&back, "AIMPMainForm").unwrap();
    f.layout((200, 100));
    assert_eq!(
        f.fire_event("Play", "Click", vec![]),
        Ok(true),
        "{:?}",
        f.script_log()
    );
    let hint = f
        .find("Box")
        .unwrap()
        .properties
        .iter()
        .find(|p| p.get_attr("name") == Some("Hint"))
        .and_then(|p| p.get_attr("value"))
        .map(str::to_owned);
    assert_eq!(hint.as_deref(), Some("geklickt"));
    // Rückgängig nimmt Text, Skript und Eigenschaft zurück
    key(&mut e, Key::Escape);
    while e.history.undo_len() > before {
        ctrl(&mut e, 'z');
    }
    assert!(!e
        .model
        .as_ref()
        .unwrap()
        .skin
        .resources
        .iter()
        .any(|r| r.name == "Play_OnClick"));
    let _ = std::fs::remove_file(&p);
}

/// Formularskript (Strg+H auf dem Formular): läuft beim Laden und setzt eine Eigenschaft.
#[test]
fn form_script_runs_at_load() {
    let mut e = editor();
    select(&mut e, "AIMPMainForm");
    ctrl(&mut e, 'h');
    assert_eq!(e.script.as_ref().unwrap().name, "AIMPMainForm");
    key(&mut e, Key::Down);
    key(&mut e, Key::Down);
    key(&mut e, Key::End);
    key(&mut e, Key::Enter);
    typ(&mut e, "FindObject('Box').Set('Hint', 'geladen');");
    assert_eq!(state_line(&e, "script_error="), "script_error=-");
    let p = tmp("form.acs5");
    e.write_to(&p).unwrap();
    let back = read_skin(&std::fs::read(&p).unwrap()).unwrap().skin;
    let mut f = jam_skin_engine::Form::load(&back, "AIMPMainForm").unwrap();
    f.layout((200, 100));
    let hint = f
        .find("Box")
        .unwrap()
        .properties
        .iter()
        .find(|p| p.get_attr("name") == Some("Hint"))
        .and_then(|p| p.get_attr("value"))
        .map(str::to_owned);
    assert_eq!(hint.as_deref(), Some("geladen"), "{:?}", f.script_log());
    let _ = std::fs::remove_file(&p);
}

fn box_visible(e: &Editor) -> bool {
    let f = e.model.as_ref().unwrap().forms[0].form.as_ref().unwrap();
    f.find("Box").unwrap().visible
}

/// Bindungen: neue Bindung mit Ausdruck (Fehler im Editor, Engine-Wert in der Vorschau),
/// Ausdruck ändern, Bindung löschen; Rückgängig.
#[test]
fn bindings_edit_and_engine_value() {
    let mut e = editor();
    assert!(box_visible(&e));
    select(&mut e, "Box");
    key(&mut e, Key::Tab);
    e.insp_sel = Some("Bindings".into());
    key(&mut e, Key::Enter);
    assert_eq!(e.focus, Focus::Edit, "{:?}", e.info);
    typ(&mut e, "Visibility");
    key(&mut e, Key::Tab);
    typ(&mut e, "Play");
    key(&mut e, Key::Tab);
    typ(&mut e, "Visibility");
    key(&mut e, Key::Tab);
    typ(&mut e, "(Value - 1");
    let err = e.editor.as_ref().unwrap().error.clone().unwrap_or_default();
    assert!(err.contains("Ausdruck"), "{err}");
    typ(&mut e, ")");
    assert_eq!(e.editor.as_ref().unwrap().error, None);
    key(&mut e, Key::Enter);
    assert!(!box_visible(&e), "Ausdruck Value - 1 blendet aus");
    // Zeile der Bindung zeigt den Ausdruck
    let row = e
        .rows()
        .into_iter()
        .find(|r| r.name == "-> Visibility")
        .unwrap();
    assert!(row.value.unwrap().contains("(Value - 1)"));
    // Ausdruck entfernen: sichtbar
    e.insp_sel = Some("-> Visibility".into());
    key(&mut e, Key::Enter);
    e.editor.as_mut().unwrap().focus = 3;
    for _ in 0..11 {
        key(&mut e, Key::Backspace);
    }
    key(&mut e, Key::Enter);
    assert!(box_visible(&e));
    // Bindung löschen (Zurücksetzen), Rückgängig
    e.insp_sel = Some("-> Visibility".into());
    e.reset_selected_row();
    assert!(!e.rows().iter().any(|r| r.name == "-> Visibility"));
    ctrl(&mut e, 'z');
    assert!(e.rows().iter().any(|r| r.name == "-> Visibility"));
    ctrl(&mut e, 'z');
    assert!(!box_visible(&e));
}

/// Umbenennen eines Elements bietet die Fundstellen in Skripten an (Liste, Bestätigung).
#[test]
fn rename_offers_scripts() {
    let mut e = editor();
    select(&mut e, "Box");
    assert!(e.rename(e.selected.unwrap(), "Kasten").is_ok());
    let Some(Modal::Ask { lines, .. }) = &e.modal else {
        panic!("keine Rückfrage: {:?}", e.modal);
    };
    assert_eq!(lines.len(), 1);
    assert!(lines[0].starts_with("Klick 3:"), "{lines:?}");
    assert!(e.draw(e.size).is_some());
    let before = e.history.undo_len();
    key(&mut e, Key::Enter);
    assert_eq!(e.history.undo_len(), before + 1);
    let text =
        jam_skin_format::script::source::to_source(&read_fsxml(&res(&e, "Klick").data).unwrap())
            .unwrap();
    assert!(text.contains("FindObject('Kasten')"), "{text}");
    // „Nicht ändern“
    let mut e = editor();
    select(&mut e, "Box");
    e.rename(e.selected.unwrap(), "Kasten").unwrap();
    if let Some(Modal::Ask { sel, .. }) = &mut e.modal {
        *sel = 1;
    }
    key(&mut e, Key::Enter);
    assert_eq!(res(&e, "Klick").data, compile_fsxml(KLICK).unwrap());
}

/// Nicht lesbares Skript: leerer Text mit Meldung; neuer Text ersetzt es.
#[test]
fn unreadable_script_starts_empty() {
    let bytes = testskin::acs5();
    let m = SkinModel::from_bytes(Path::new("t.acs5"), &bytes).unwrap();
    let mut e = Editor::new();
    e.state_file = None;
    e.set_model(m);
    e.size = SIZE;
    open_klick(&mut e);
    assert!(e.script.as_ref().unwrap().unreadable.is_some());
    assert_eq!(e.script_text(), "");
    assert!(e.draw(e.size).is_some());
    typ(&mut e, "procedure Execute; begin end;");
    assert_eq!(state_line(&e, "script_error="), "script_error=-");
    assert!(jam_skin_format::script::read_program(&res(&e, "Klick").data).is_ok());
}

impl Editor {
    /// Eigenschaftszeilen des Inspektors (Test).
    fn rows(&self) -> Vec<crate::inspect::Row> {
        self.inspector_lines()
            .into_iter()
            .filter_map(|l| match l {
                InspLine::Prop(r) => Some(r),
                _ => None,
            })
            .collect()
    }
}
