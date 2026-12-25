//! Tests des Bearbeitens (Z2): Editoren im Fenster, Rückgängig/Wiederholen mit Zusammenfassen,
//! Struktur, Speichern und Wiederöffnen; erwartete Bilder aus Varianten des eigenen Testskins.

use super::*;
use crate::edit::{self, PropKey};
use crate::testskin;
use jam_skin_format::xml::Element;
use jam_skin_format::{read_skin, ContainerFormat};

fn editor_from(bytes: &[u8]) -> Editor {
    let m = SkinModel::from_bytes(Path::new("test.acs5"), bytes).unwrap();
    let mut e = Editor::new();
    e.state_file = None;
    e.set_model(m);
    e.size = SIZE;
    e
}

fn editor() -> Editor {
    editor_from(&testskin::acs5())
}

fn select(e: &mut Editor, name: &str) {
    let k = e
        .model
        .as_ref()
        .unwrap()
        .tree
        .iter()
        .position(|t| t.name == name)
        .unwrap_or_else(|| panic!("{name} fehlt"));
    e.reveal_entry(k);
}

fn key(e: &mut Editor, k: Key) {
    e.key_event(Some(k), None);
}

fn typ(e: &mut Editor, s: &str) {
    for c in s.chars() {
        e.key_event(None, Some(&c.to_string()));
    }
}

fn ctrl(e: &mut Editor, c: char, shift: bool) {
    e.mods = KeyModifiers {
        ctrl: true,
        shift,
        alt: false,
    };
    e.key_event(Some(Key::Char(c)), None);
    e.mods = KeyModifiers::default();
}

/// Editor für die Zeile `row` des gewählten Elements öffnen (Tab, Zeile, Eingabe).
fn edit_row(e: &mut Editor, row: &str) {
    if e.focus == Focus::List {
        key(e, Key::Tab);
    }
    assert_eq!(e.focus, Focus::Inspector);
    e.insp_sel = Some(row.into());
    key(e, Key::Enter);
    assert_eq!(e.focus, Focus::Edit, "{row}: {:?}", e.info);
    assert!(e.editor.is_some());
}

/// Feld leeren (Rücktaste bis leer).
fn clear_field(e: &mut Editor) {
    let n = {
        let ed = e.editor.as_ref().unwrap();
        ed.fields[ed.focus].chars().count()
    };
    for _ in 0..n {
        key(e, Key::Backspace);
    }
}

fn preview(e: &Editor, fi: usize) -> Vec<u8> {
    e.model.as_ref().unwrap().forms[fi]
        .preview
        .as_ref()
        .unwrap()
        .data()
        .to_vec()
}

/// Ruhebild des Hauptformulars einer Testskin-Variante (Engine).
fn expected(play: (i32, i32, i32, i32), color: u32) -> Vec<u8> {
    let m = SkinModel::from_bytes(Path::new("v.acs5"), &testskin::acs5_with(play, color)).unwrap();
    m.forms[0].preview.as_ref().unwrap().data().to_vec()
}

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("jam-skin-editor-z2-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d.join(name)
}

/// Farbe ändern: Vorschau sofort, Eingaben eines Felds ein Schritt, Rückgängig/Wiederholen,
/// Titel mit Stern.
#[test]
fn color_edit_live_merged_undo_redo() {
    let mut e = editor();
    let original = preview(&e, 0);
    select(&mut e, "Box");
    edit_row(&mut e, "Color");
    assert_eq!(e.editor.as_ref().unwrap().fields, ["FF204080"]);
    clear_field(&mut e);
    typ(&mut e, "FF00FF00");
    assert!(e.editor.as_ref().unwrap().error.is_none());
    assert_eq!(preview(&e, 0), expected(testskin::PLAY, 0xFF00_FF00));
    assert_eq!(e.history.undo_len(), 1, "Eingaben zusammengefasst");
    assert!(e.dirty() && e.title().contains("test.acs5*"));
    key(&mut e, Key::Enter);
    assert!(e.editor.is_none());
    assert_eq!(e.history.undo_label(), Some("Color ändern"));
    assert!(e.cmd_label(Cmd::Undo).contains("Color ändern"));
    ctrl(&mut e, 'z', false);
    assert_eq!(preview(&e, 0), original);
    assert!(!e.dirty() && !e.title().contains('*'));
    assert_eq!(e.history.redo_label(), Some("Color ändern"));
    ctrl(&mut e, 'y', false);
    assert_eq!(preview(&e, 0), expected(testskin::PLAY, 0xFF00_FF00));
    ctrl(&mut e, 'z', false);
    ctrl(&mut e, 'z', true);
    assert_eq!(preview(&e, 0), expected(testskin::PLAY, 0xFF00_FF00));
    // Auswahl bleibt erhalten
    assert_eq!(
        e.model.as_ref().unwrap().tree[e.selected.unwrap()].name,
        "Box"
    );
    // neuer Editor im selben Feld: eigener Schritt
    edit_row(&mut e, "Color");
    clear_field(&mut e);
    typ(&mut e, "FF204080");
    key(&mut e, Key::Enter);
    assert_eq!(e.history.undo_len(), 2);
    assert_eq!(preview(&e, 0), original);
}

/// Lage ändern (Abstände), Abbrechen nimmt die Eingaben zurück; Vorgabe-Knopf; ungültige
/// Eingaben werden abgelehnt und begründet.
#[test]
fn position_edit_cancel_and_invalid() {
    let mut e = editor();
    let original = preview(&e, 0);
    select(&mut e, "Play");
    edit_row(&mut e, "PlaceInfo.margins");
    clear_field(&mut e);
    typ(&mut e, "40");
    assert_eq!(
        preview(&e, 0),
        expected((40, 10, 20, 20), testskin::BOX_COLOR)
    );
    // ungültig: nichts übernommen, Begründung
    typ(&mut e, "x");
    let err = e.editor.as_ref().unwrap().error.clone().unwrap();
    assert!(err.contains("Ganzzahl"), "{err}");
    assert_eq!(
        preview(&e, 0),
        expected((40, 10, 20, 20), testskin::BOX_COLOR)
    );
    key(&mut e, Key::Enter);
    assert!(e.editor.is_some(), "ungültig bleibt offen");
    key(&mut e, Key::Escape);
    assert!(e.editor.is_none());
    assert_eq!(preview(&e, 0), original);
    assert!(!e.dirty());
    assert_eq!(e.history.undo_len(), 0);
    // Anker nur 0/1
    edit_row(&mut e, "PlaceInfo.anchors");
    clear_field(&mut e);
    typ(&mut e, "7");
    assert!(e
        .editor
        .as_ref()
        .unwrap()
        .error
        .as_deref()
        .unwrap()
        .contains("0 oder 1"));
    key(&mut e, Key::Escape);
    assert!(!e.dirty());
    // FramesPerState weicht ab: Entf setzt auf die Vorgabe zurück
    e.insp_sel = Some("FramesPerState".into());
    key(&mut e, Key::Delete);
    let r = e.selected_row().unwrap();
    assert_eq!(r.value, None);
    assert_eq!(e.history.undo_label(), Some("FramesPerState auf Vorgabe"));
    ctrl(&mut e, 'z', false);
    assert_eq!(e.selected_row().unwrap().value.as_deref(), Some("3"));
}

/// Aufzählung, Bool, Text, Verweis und Schrift über das Fenster.
#[test]
fn other_editors_in_window() {
    let mut e = editor();
    select(&mut e, "Bar");
    edit_row(&mut e, "Orientation");
    assert!(e
        .editor
        .as_ref()
        .unwrap()
        .options
        .iter()
        .any(|o| o == "oHorizontal"));
    let i = e
        .editor
        .as_ref()
        .unwrap()
        .options
        .iter()
        .position(|o| o == "oHorizontal")
        .unwrap();
    let cur = e.editor.as_ref().unwrap().choice;
    for _ in 0..cur.abs_diff(i) {
        key(&mut e, if i > cur { Key::Down } else { Key::Up });
    }
    key(&mut e, Key::Enter);
    assert_eq!(
        e.selected_row().unwrap().value.as_deref(),
        Some("oHorizontal")
    );
    select(&mut e, "Play");
    edit_row(&mut e, "Hint");
    typ(&mut e, "!");
    key(&mut e, Key::Enter);
    assert_eq!(e.selected_row().unwrap().value.as_deref(), Some("Spielen!"));
    // Verweis: Liste der Bilder mit „keiner“
    edit_row(&mut e, "Skin");
    let opts = e.editor.as_ref().unwrap().options.clone();
    assert!(opts.contains(&"Bg2".to_owned()) && !opts.contains(&"Klick".to_owned()));
    assert!(e.draw(SIZE).is_some());
    key(&mut e, Key::Down);
    key(&mut e, Key::Enter);
    assert_ne!(e.selected_row().unwrap().value.as_deref(), Some("Btn"));
    // Ereignis: Skripte
    edit_row(&mut e, "OnClick");
    assert!(e
        .editor
        .as_ref()
        .unwrap()
        .options
        .contains(&"Klick".to_owned()));
    key(&mut e, Key::Escape);
    // Bool
    edit_row(&mut e, "AllowFading");
    key(&mut e, Key::Space);
    key(&mut e, Key::Enter);
    assert!(e.selected_row().unwrap().value.is_some());
    // Schrift: Name tippen, Stil
    edit_row(&mut e, "Fonts.Normal");
    typ(&mut e, "Sans");
    assert!(e.draw(SIZE).is_some());
    key(&mut e, Key::Enter);
    let m = e.model.as_ref().unwrap();
    let el = m.element(e.selected.unwrap()).unwrap();
    assert_eq!(
        edit::get_value(el, &PropKey::value("Fonts.Normal.Name")).as_deref(),
        Some("TahomaSans")
    );
    // Schritte: Orientation, Hint, Skin, AllowFading, Fonts.Normal
    assert_eq!(e.history.undo_len(), 5);
    for _ in 0..5 {
        ctrl(&mut e, 'z', false);
    }
    assert!(!e.dirty());
    assert_eq!(e.model.as_ref().unwrap().skin, {
        let mut s = SkinModel::from_bytes(Path::new("x.acs5"), &testskin::acs5())
            .unwrap()
            .skin;
        s.info = e.model.as_ref().unwrap().skin.info.clone();
        s
    });
}

fn layouts(e: &Editor) -> Vec<(String, Element)> {
    e.model
        .as_ref()
        .unwrap()
        .forms
        .iter()
        .map(|f| (f.name.clone(), f.layout.clone()))
        .collect()
}

fn names(e: &Editor) -> Vec<String> {
    e.model
        .as_ref()
        .unwrap()
        .tree
        .iter()
        .map(|t| t.name.clone())
        .collect()
}

/// Struktur: anlegen, duplizieren, umbenennen (eindeutig), verschieben (Tasten und Ziehen),
/// löschen, Formular anlegen/löschen; alles rückgängig und wiederholbar.
#[test]
fn structure_undo_redo() {
    let mut e = editor();
    let start = layouts(&e);
    let start_res = e.model.as_ref().unwrap().skin.resources.clone();
    select(&mut e, "Play");
    ctrl(&mut e, 'd', false);
    assert_eq!(
        e.model.as_ref().unwrap().tree[e.selected.unwrap()].name,
        "Play1"
    );
    // Umbenennen: vergeben → abgelehnt mit Begründung, dann gültig
    key(&mut e, Key::F2);
    assert!(matches!(e.modal, Some(Modal::Prompt { .. })));
    for _ in 0..5 {
        key(&mut e, Key::Backspace);
    }
    typ(&mut e, "Bar");
    key(&mut e, Key::Enter);
    match &e.modal {
        Some(Modal::Prompt {
            error: Some(err), ..
        }) => assert!(err.contains("vergeben"), "{err}"),
        m => panic!("{m:?}"),
    }
    for _ in 0..3 {
        key(&mut e, Key::Backspace);
    }
    typ(&mut e, "1x");
    key(&mut e, Key::Enter);
    assert!(matches!(
        &e.modal,
        Some(Modal::Prompt { error: Some(_), .. })
    ));
    for _ in 0..2 {
        key(&mut e, Key::Backspace);
    }
    typ(&mut e, "Stop");
    key(&mut e, Key::Enter);
    assert!(e.modal.is_none());
    assert_eq!(e.history.undo_label(), Some("Umbenennen Play1 -> Stop"));
    // verschieben: nach oben (vor Play), dann ins Panel einrücken geht nicht (Play ist kein
    // Behälter)… stattdessen per Ziehen in Box
    e.mods.alt = true;
    key(&mut e, Key::Up);
    e.mods.alt = false;
    let n = names(&e);
    let ps = n.iter().position(|x| x == "Stop").unwrap();
    assert_eq!(n[ps + 1], "Play");
    let from = e.selected.unwrap();
    let to = n.iter().position(|x| x == "Box").unwrap();
    e.drop_move(from, to, Place::Into);
    let m = e.model.as_ref().unwrap();
    let k = m.tree.iter().position(|t| t.name == "Stop").unwrap();
    assert_eq!(m.tree[m.tree[k].parent.unwrap()].name, "Box");
    // anlegen: Klasse wählen
    let classes = ops::element_classes();
    assert!(
        classes.iter().any(|c| c == "Button") && classes.iter().any(|c| c == "LayoutContainer")
    );
    key(&mut e, Key::Insert);
    let bi = classes.iter().position(|c| c == "TextDisplay").unwrap();
    for _ in 0..bi {
        key(&mut e, Key::Down);
    }
    key(&mut e, Key::Enter);
    let m = e.model.as_ref().unwrap();
    let sel = &m.tree[e.selected.unwrap()];
    assert_eq!(
        (sel.name.as_str(), sel.class.as_str()),
        ("TextDisplay", "TextDisplay")
    );
    // Stop war gewählt: TextDisplay landet hinter Stop im Panel
    assert_eq!(m.tree[sel.parent.unwrap()].name, "Box");
    // löschen
    select(&mut e, "Inner");
    key(&mut e, Key::Delete);
    assert!(!names(&e).contains(&"Inner".to_owned()));
    // Formular anlegen
    ctrl(&mut e, 'n', true);
    typ(&mut e, "Third");
    key(&mut e, Key::Enter);
    assert!(e.modal.is_none(), "{:?}", e.modal);
    let m = e.model.as_ref().unwrap();
    assert_eq!(m.forms.len(), 3);
    assert!(m.forms[2].form.is_ok() && m.forms[2].preview.is_some());
    assert_eq!(m.tree[e.selected.unwrap()].name, "Third");
    // Formular löschen
    select(&mut e, "SecondForm");
    key(&mut e, Key::Delete);
    assert_eq!(e.model.as_ref().unwrap().forms.len(), 2);
    let end = layouts(&e);
    let steps = e.history.undo_len();
    assert_eq!(steps, 8);
    for _ in 0..steps {
        ctrl(&mut e, 'z', false);
    }
    assert_eq!(layouts(&e), start);
    assert_eq!(e.model.as_ref().unwrap().skin.resources, start_res);
    assert!(!e.dirty());
    for _ in 0..steps {
        ctrl(&mut e, 'y', false);
    }
    assert_eq!(layouts(&e), end);
    assert!(e.history.redo_label().is_none());
}

/// Ziehen im Baum mit der Maus: Ziel wird angezeigt, Loslassen verschiebt.
#[test]
fn drag_in_tree() {
    let mut e = editor();
    let a = Areas::of(SIZE);
    select(&mut e, "Bar");
    let v = e.visible_tree();
    let n = names(&e);
    let row = |name: &str| {
        let k = n.iter().position(|x| x == name).unwrap();
        let i = v.iter().position(|&x| x == k).unwrap() as i32;
        a.list.y + 1 + i * ROW_H
    };
    let (yb, yp) = (row("Bar"), row("Play"));
    let x = a.list.x + 60;
    e.pointer_event(PointerEvent::Pressed(
        x,
        yb + ROW_H / 2,
        PointerButton::Left,
    ));
    e.pointer_event(PointerEvent::Moved(x, yp + 2));
    let d = e.drag.clone().unwrap();
    assert!(d.active);
    assert!(matches!(d.target, Some((_, Place::Before))));
    assert!(e.draw(SIZE).is_some());
    e.pointer_event(PointerEvent::Released(x, yp + 2, PointerButton::Left));
    let n = names(&e);
    let b = n.iter().position(|x| x == "Bar").unwrap();
    assert_eq!(n[b + 1], "Play");
    assert_eq!(e.history.undo_label(), Some("Verschieben: Bar"));
}

/// Speichern: unverändert inhaltsgleich; nach Änderung zeigt die Engine die Änderung; Stern weg.
#[test]
fn save_roundtrip_and_change_visible_after_reopen() {
    let mut e = editor();
    let p = tmp("rund.acs5");
    e.write_to(&p).unwrap();
    let back = read_skin(&std::fs::read(&p).unwrap()).unwrap().skin;
    assert_eq!(back.resources, testskin::skin().resources);
    // ändern und speichern
    select(&mut e, "Play");
    edit_row(&mut e, "PlaceInfo.margins");
    clear_field(&mut e);
    typ(&mut e, "40");
    key(&mut e, Key::Enter);
    assert!(e.dirty());
    ctrl(&mut e, 's', false);
    assert!(!e.dirty() && !e.title().contains('*'));
    assert!(e.info.as_deref().unwrap().contains("rund.acs5"));
    let m = SkinModel::open(&p).unwrap();
    assert_eq!(m.format, ContainerFormat::Acs5);
    assert_eq!(
        m.forms[0].preview.as_ref().unwrap().data(),
        &expected((40, 10, 20, 20), testskin::BOX_COLOR)[..]
    );
    // Rückgängig nach Speichern: wieder geändert
    ctrl(&mut e, 'z', false);
    assert!(e.dirty());
    let _ = std::fs::remove_file(&p);
}

/// Ältere Formate werden als neue `.acs5` gespeichert; Quelle bleibt unberührt.
#[test]
fn acs4_source_saved_as_new_acs5() {
    use crate::skin_bytes::{acs3_file, archive, info_block, zlib, Variant};
    let main = br#"<layout><items><item class="LayoutContainer" name="M"><properties><property name="Alignment" value="laClient"/><property name="SizeMinimal" value="50,20"/></properties><controls><control class="Button" name="B"><properties><property name="PlaceInfo" anchors="1,1,0,0" margins="2,2,0,0" Size="10,10"/></properties></control></controls></item></items></layout>"#;
    let schema = br#"<skin><forms><form name="AIMPMainForm"/></forms></skin>"#;
    let mut area = Vec::new();
    let mut entries = Vec::new();
    for (n, d) in [("AIMPMainForm.xml", &main[..]), ("Schema.xml", &schema[..])] {
        entries.push((n, area.len() as u32, d.len() as u32));
        area.extend_from_slice(d);
    }
    let arc = archive(&entries, &area);
    let info = info_block("Probe", "Ich", "", None);
    let file = acs3_file(Variant::Acs4, 5, Some(&info), arc.len() as u32, &zlib(&arc));
    let src = tmp("probe.acs4");
    std::fs::write(&src, &file).unwrap();
    let mut e = Editor::new();
    e.state_file = None;
    e.open(&src);
    assert_eq!(e.model.as_ref().unwrap().format, ContainerFormat::Acs4);
    assert_eq!(ops::with_acs5_extension(&src), tmp("probe.acs4.acs5"));
    assert_eq!(ops::with_acs5_extension(&tmp("a.ACS5")), tmp("a.ACS5"));
    select(&mut e, "B");
    edit_row(&mut e, "PlaceInfo.margins");
    clear_field(&mut e);
    typ(&mut e, "20");
    key(&mut e, Key::Enter);
    let dst = tmp("probe.acs5");
    e.write_to(&dst).unwrap();
    assert_eq!(std::fs::read(&src).unwrap(), file, "Quelle unverändert");
    assert_eq!(e.model.as_ref().unwrap().format, ContainerFormat::Acs5);
    assert_eq!(e.model.as_ref().unwrap().path, dst);
    let m = SkinModel::open(&dst).unwrap();
    assert_eq!(m.format, ContainerFormat::Acs5);
    let form = m.forms[0].form.as_ref().unwrap();
    let b = form
        .nodes()
        .iter()
        .find(|n| n.name.as_deref() == Some("B"))
        .unwrap();
    assert_eq!((b.rect.x, b.rect.y), (20, 2));
    let _ = std::fs::remove_file(&src);
    let _ = std::fs::remove_file(&dst);
}

/// Ungespeicherte Änderungen: Schließen fragt; Abbrechen bleibt, Verwerfen schließt.
#[test]
fn confirm_before_close() {
    let mut e = editor();
    assert!(e.close_requested().close);
    select(&mut e, "Play");
    ctrl(&mut e, 'd', false);
    let r = e.close_requested();
    assert!(!r.close);
    assert!(matches!(
        e.modal,
        Some(Modal::Confirm {
            then: After::Close,
            ..
        })
    ));
    assert!(e.state_text().contains("modal=confirm"));
    assert!(e.draw(SIZE).is_some());
    key(&mut e, Key::Escape);
    assert!(e.modal.is_none() && e.dirty());
    e.close_requested();
    key(&mut e, Key::Right);
    assert!(e.key_event(Some(Key::Enter), None).close);
    // Öffnen per Ablegen fragt ebenfalls
    let mut e = editor();
    select(&mut e, "Play");
    ctrl(&mut e, 'd', false);
    e.dropped(vec![PathBuf::from("/nicht/da.acs5")]);
    assert!(matches!(
        e.modal,
        Some(Modal::Confirm {
            then: After::Open(_),
            ..
        })
    ));
}

/// Menüs: Beschriftung mit Schritt, gesperrte Einträge, Klick führt aus.
#[test]
fn menus() {
    let mut e = editor();
    let a = Areas::of(SIZE);
    e.pointer_event(PointerEvent::Pressed(
        a.menu_edit.x + 5,
        a.menu_edit.y + 5,
        PointerButton::Left,
    ));
    assert_eq!(e.menu, Some(Menu::Edit));
    assert!(!e.enabled(Cmd::Undo));
    assert!(e.draw(SIZE).is_some());
    // „Duplizieren“ braucht ein Element: Formular gewählt → gesperrt
    assert!(!e.enabled(Cmd::Duplicate));
    key(&mut e, Key::Escape);
    assert_eq!(e.menu, None);
    select(&mut e, "Play");
    let (_, items) = e.menu_rects(Menu::Edit);
    let r = items
        .iter()
        .find(|(c, _)| *c == Some(Cmd::Duplicate))
        .unwrap()
        .1;
    e.pointer_event(PointerEvent::Pressed(
        a.menu_edit.x + 5,
        a.menu_edit.y + 5,
        PointerButton::Left,
    ));
    e.pointer_event(PointerEvent::Pressed(r.x + 5, r.y + 5, PointerButton::Left));
    assert_eq!(e.history.undo_len(), 1);
    assert_eq!(e.cmd_label(Cmd::Undo), "Rückgängig: Play duplizieren");
    assert!(e.state_text().contains("undo=Play duplizieren"));
}

/// BUG-105: Die Dateiauswahl „Skin öffnen“ zeigt `.jamps` (Filter „Skins“ voreingestellt,
/// daneben alle Dateien); eine abgelegte `.jamps` (auch mit Version im Namen) wird geöffnet.
#[test]
fn jamps_in_open_dialog_and_drop() {
    let f = open_filters();
    for p in ["*.jamps", "*.JAMPS", "*.acs5", "*.acs4", "*.acs3"] {
        assert!(
            f[0].patterns.iter().any(|x| x == p),
            "{p}: {:?}",
            f[0].patterns
        );
    }
    assert_eq!(f[1].patterns, ["*"]);
    assert!(is_skin_file(Path::new("/x/JAMDark-0.14.1.jamps")));
    assert!(is_skin_file(Path::new("/x/Alt.ACS5")));
    assert!(!is_skin_file(Path::new("/x/bild.png")));
    let skin = read_skin(&testskin::acs5()).unwrap().skin;
    let bytes = jam_skin_format::write_jamps(&skin, &[5; 16]).unwrap().data;
    let src = tmp("JAMDark-0.14.1.jamps");
    std::fs::write(&src, &bytes).unwrap();
    let mut e = Editor::new();
    e.state_file = None;
    e.dropped(vec![src.clone()]);
    let m = e.model.as_ref().expect("geöffnet");
    assert_eq!(m.path, src);
    assert!(matches!(m.format, ContainerFormat::Jamps { .. }));
}

/// J1 (`jamps-format.md` §5, Testfälle 2 und 6): `.jamps` öffnen und als `.jamps` speichern
/// (Erweiterung bleibt); „Als ACS5 exportieren“ entfernt `jam.LevelMeter`, meldet es und lässt
/// den geöffneten Skin unverändert; erforderliche Erweiterung: Export abgelehnt.
#[test]
fn jamps_save_and_export_acs5() {
    use jam_skin_format::xml::{read_any, write_sxml};
    let mut skin = read_skin(&testskin::acs5()).unwrap().skin;
    skin.info
        .get_or_insert_with(Default::default)
        .set_meta("JamExtensions", "jam.LevelMeter");
    // Pegelanzeige in das erste Formular mit Steuerelementen
    let r = skin
        .resources
        .iter_mut()
        .find(|r| r.kind == jam_skin_format::ResourceKind::Layout && r.name != "Schema")
        .unwrap();
    let (_, doc) = read_any(&r.data).unwrap();
    let mut root = doc.roots[0].clone();
    fn add(e: &mut Element) -> bool {
        if e.name == "controls" {
            e.children.push(
                Element::new("control")
                    .attr("class", "jam.LevelMeter")
                    .attr("name", "Pegel")
                    .child(
                        Element::new("properties").child(
                            Element::new("property")
                                .attr("name", "PlaceInfo")
                                .attr("anchors", "1,1,0,0")
                                .attr("margins", "0,0,0,0")
                                .attr("Size", "4,20"),
                        ),
                    ),
            );
            return true;
        }
        e.children.iter_mut().any(add)
    }
    assert!(add(&mut root));
    r.data = write_sxml(&root).unwrap();
    let bytes = jam_skin_format::write_jamps(&skin, &[5; 16]).unwrap().data;
    let src = tmp("probe-j1.jamps");
    std::fs::write(&src, &bytes).unwrap();
    let mut e = Editor::new();
    e.state_file = None;
    e.open(&src);
    assert!(matches!(
        e.model.as_ref().unwrap().format,
        ContainerFormat::Jamps { version: 1 }
    ));
    assert_eq!(ops::with_skin_extension(&src), src);
    // Speichern: bleibt .jamps mit Erweiterung
    e.write_to(&src).unwrap();
    let back = read_skin(&std::fs::read(&src).unwrap()).unwrap().skin;
    assert!(matches!(back.format, ContainerFormat::Jamps { .. }));
    assert_eq!(jam_skin_format::jamps::extension_elements(&back).len(), 1);
    assert!(e.modal.is_none());
    // Export als ACS5: Element entfernt, Meldung, Datei lädt; Modell bleibt .jamps
    let dst = tmp("probe-j1.acs5");
    e.export_acs5_to(&dst).unwrap();
    match &e.modal {
        Some(Modal::Report { lines, .. }) => assert!(
            lines.iter().any(|l| l.contains("Pegel (jam.LevelMeter)")),
            "{lines:?}"
        ),
        _ => panic!("keine Meldung"),
    }
    let out = read_skin(&std::fs::read(&dst).unwrap()).unwrap().skin;
    assert_eq!(out.format, ContainerFormat::Acs5);
    assert!(jam_skin_format::jamps::extension_elements(&out).is_empty());
    assert_eq!(e.model.as_ref().unwrap().path, src);
    // erforderliche Erweiterung: kein Export
    e.modal = None;
    e.model
        .as_mut()
        .unwrap()
        .skin
        .info
        .get_or_insert_with(Default::default)
        .set_meta("JamExtensions", "jam.LevelMeter:required");
    let _ = std::fs::remove_file(&dst);
    assert!(e.export_acs5_to(&dst).is_err());
    assert!(!dst.exists());
    assert!(matches!(e.modal, Some(Modal::Report { .. })));
    let _ = std::fs::remove_file(&src);
}
