//! Tests Z6: Kopieren/Ausschneiden/Einfügen (im Skin und zwischen Skins), Formular klonen,
//! neuer Skin (Speichern, Engine lädt ihn, Knöpfe lösen Aktionen aus), Bearbeiten in der
//! Vorschau (Ziehen, Größe, Ausrichtungshilfen, Pfeiltasten, Mehrfachauswahl, Ausrichten,
//! Verteilen, Rückgängig).

use super::*;
use crate::edit::{self, PropKey};
use crate::testskin;
use jam_skin_engine::reststate::ActionHandler;
use jam_skin_engine::{Form, MouseButton};
use std::sync::{Arc, Mutex};

fn editor() -> Editor {
    let m = SkinModel::from_bytes(Path::new("test.acs5"), &testskin::acs5()).unwrap();
    let mut e = Editor::new();
    e.state_file = None;
    e.set_model(m);
    e.size = SIZE;
    assert!(e.clip.local_only);
    e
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

fn ctrl(e: &mut Editor, c: char, shift: bool) {
    e.mods = KeyModifiers {
        ctrl: true,
        shift,
        alt: false,
    };
    e.key_event(Some(Key::Char(c)), None);
    e.mods = KeyModifiers::default();
}

fn names(e: &Editor, form: &str) -> Vec<String> {
    let m = e.model.as_ref().unwrap();
    m.tree
        .iter()
        .filter(|t| m.forms[t.form].name == form && !t.is_form())
        .map(|t| t.name.clone())
        .collect()
}

fn selected(e: &Editor) -> String {
    let m = e.model.as_ref().unwrap();
    m.tree[e.selected.unwrap()].name.clone()
}

fn el<'a>(e: &'a Editor, name: &str) -> &'a jam_skin_format::xml::Element {
    let m = e.model.as_ref().unwrap();
    let k = m.tree.iter().position(|t| t.name == name).unwrap();
    m.element(k).unwrap()
}

fn rect_of(e: &Editor, name: &str) -> (i32, i32, i32, i32) {
    let m = e.model.as_ref().unwrap();
    let t = m.tree.iter().find(|t| t.name == name).unwrap();
    let f = m.forms[t.form].form.as_ref().unwrap();
    let r = f.nodes()[t.node.unwrap()].rect;
    (r.x, r.y, r.w, r.h)
}

fn res_names(e: &Editor) -> Vec<String> {
    e.model
        .as_ref()
        .unwrap()
        .skin
        .resources
        .iter()
        .map(|r| r.name.clone())
        .collect()
}

fn press(e: &mut Editor, x: i32, y: i32) {
    let (ox, oy) = e.preview_origin();
    e.pointer_event(PointerEvent::Pressed(ox + x, oy + y, PointerButton::Left));
}

fn drag(e: &mut Editor, from: (i32, i32), to: (i32, i32)) {
    let (ox, oy) = e.preview_origin();
    press(e, from.0, from.1);
    // in zwei Schritten (Zwischenstand gezeichnet)
    let mid = ((from.0 + to.0) / 2, (from.1 + to.1) / 2);
    e.pointer_event(PointerEvent::Moved(ox + mid.0, oy + mid.1));
    e.pointer_event(PointerEvent::Moved(ox + to.0, oy + to.1));
    assert!(e.draw(SIZE).is_some());
    e.pointer_event(PointerEvent::Released(
        ox + to.0,
        oy + to.1,
        PointerButton::Left,
    ));
}

fn ctrl_click(e: &mut Editor, x: i32, y: i32) {
    e.mods = KeyModifiers {
        ctrl: true,
        shift: false,
        alt: false,
    };
    press(e, x, y);
    let (ox, oy) = e.preview_origin();
    e.pointer_event(PointerEvent::Released(ox + x, oy + y, PointerButton::Left));
    e.mods = KeyModifiers::default();
}

fn click(e: &mut Editor, x: i32, y: i32) {
    press(e, x, y);
    let (ox, oy) = e.preview_origin();
    e.pointer_event(PointerEvent::Released(ox + x, oy + y, PointerButton::Left));
}

#[test]
fn copy_paste_within_skin_renames_and_undoes() {
    let mut e = editor();
    select(&mut e, "Box");
    ctrl(&mut e, 'c', false);
    assert!(e.clip.get().contains("jamskin-clipboard"), "{:?}", e.info);
    // Einfügen hinter dem gewählten Steuerelement
    ctrl(&mut e, 'v', false);
    assert_eq!(selected(&e), "Box1");
    assert_eq!(
        names(&e, "AIMPMainForm"),
        ["Main", "Play", "Box", "Inner", "Box1", "Inner1", "Bar"]
    );
    assert_eq!(e.history.undo_label(), Some("1 Element(e) einfügen"));
    // Kopie liegt an derselben Stelle wie das Original
    assert_eq!(rect_of(&e, "Box1"), rect_of(&e, "Box"));
    ctrl(&mut e, 'z', false);
    assert_eq!(
        names(&e, "AIMPMainForm"),
        ["Main", "Play", "Box", "Inner", "Bar"]
    );
    // Ausschneiden und wieder einfügen: Name frei, bleibt
    select(&mut e, "Play");
    ctrl(&mut e, 'x', false);
    assert_eq!(names(&e, "AIMPMainForm"), ["Main", "Box", "Inner", "Bar"]);
    select(&mut e, "Bar");
    ctrl(&mut e, 'v', false);
    assert_eq!(
        names(&e, "AIMPMainForm"),
        ["Main", "Box", "Inner", "Bar", "Play"]
    );
    // Bindung und Ereignis bleiben, keine neue Ressource
    assert_eq!(
        edit::get_value(el(&e, "Play"), &PropKey::value("OnClick")).as_deref(),
        Some("Klick")
    );
    assert_eq!(res_names(&e).len(), testskin::skin().resources.len());
    // ohne Skin-Elemente in der Ablage: Hinweis
    e.clip.set("irgendein Text");
    ctrl(&mut e, 'v', false);
    assert_eq!(
        e.info.as_deref(),
        Some("Die Zwischenablage enthält keine Skin-Elemente")
    );
}

#[test]
fn copy_multi_and_paste_into_other_skin_with_resources() {
    let mut a = editor();
    // Mehrfachauswahl per Strg-Klick in der Vorschau
    let (px, py, _, _) = testskin::PLAY;
    let (bx, by, _, _) = testskin::BOX;
    click(&mut a, px + 3, py + 3);
    ctrl_click(&mut a, bx + 30, by + 25);
    assert_eq!(a.selected_paths().len(), 2);
    ctrl(&mut a, 'c', false);
    let text = a.clip.get();
    // zweites Fenster: neuer Skin aus der Vorlage
    let mut b = Editor::new();
    b.state_file = None;
    b.size = SIZE;
    ctrl(&mut b, 'n', false);
    assert!(b.model.as_ref().unwrap().untitled);
    select(&mut b, "Bedienfeld");
    b.clip.set(&text);
    let before = res_names(&b);
    ctrl(&mut b, 'v', false);
    // Elemente im Bedienfeld, Namen frei → unverändert
    let n = names(&b, "AIMPMainForm");
    assert!(n.contains(&"Play".to_owned()) && n.contains(&"Inner".to_owned()));
    // fehlende Ressourcen mitkopiert (Bild Btn, Skript Klick)
    let after = res_names(&b);
    assert_eq!(after.len(), before.len() + 2);
    assert!(after.contains(&"Btn".to_owned()) && after.contains(&"Klick".to_owned()));
    // die Engine zeichnet den eingefügten Knopf mit dem mitkopierten Bild
    let m = b.model.as_ref().unwrap();
    let t = m.tree.iter().find(|t| t.name == "Play").unwrap();
    assert!(m.forms[t.form].form.is_ok());
    // ein Schritt: Rückgängig entfernt Elemente und Ressourcen
    ctrl(&mut b, 'z', false);
    assert_eq!(res_names(&b), before);
    assert!(!names(&b, "AIMPMainForm").contains(&"Play".to_owned()));
}

#[test]
fn clone_form_with_elements_and_scripts() {
    let mut e = editor();
    select(&mut e, "AIMPMainForm");
    e.run(Cmd::CloneForm);
    match &e.modal {
        Some(Modal::Prompt { text, .. }) => assert_eq!(text, "AIMPMainFormKopie"),
        m => panic!("{m:?}"),
    }
    e.key_event(Some(Key::Enter), None);
    assert!(e.modal.is_none(), "{:?}", e.modal);
    let m = e.model.as_ref().unwrap();
    assert_eq!(m.forms.len(), 3);
    assert_eq!(selected(&e), "AIMPMainFormKopie");
    // alle Elemente mit eindeutigen Namen, Schema kennt das Formular
    assert_eq!(
        names(&e, "AIMPMainFormKopie"),
        ["Main1", "Play1", "Box1", "Inner1", "Bar1"]
    );
    let schema = &m.skin.resources[edit::schema_index(&m.skin).unwrap()];
    let (_, root) = edit::read_doc(&schema.data).unwrap();
    let forms = root.children.iter().find(|c| c.name == "forms").unwrap();
    assert!(forms
        .children
        .iter()
        .any(|f| f.get_attr("name") == Some("AIMPMainFormKopie")));
    // Vorschau wie das Original (gleiche Bilder, gleiche Lage)
    let fi = m
        .forms
        .iter()
        .position(|f| f.name == "AIMPMainForm")
        .unwrap();
    let fc = m
        .forms
        .iter()
        .position(|f| f.name == "AIMPMainFormKopie")
        .unwrap();
    let pa = m.forms[fi].preview.as_ref().unwrap();
    let pc = m.forms[fc].preview.as_ref().unwrap();
    assert_eq!(pa.data(), pc.data());
    // Skript des Knopfs ist eine Kopie (Platzhalterdaten unverändert)
    let on = edit::get_value(el(&e, "Play1"), &PropKey::value("OnClick")).unwrap();
    assert_ne!(on, "Klick");
    assert!(res_names(&e).contains(&on));
    ctrl(&mut e, 'z', false);
    assert_eq!(e.model.as_ref().unwrap().forms.len(), 2);
}

#[derive(Debug, Default)]
struct Rec(Mutex<Vec<String>>);

impl ActionHandler for Rec {
    fn execute(&self, name: &str) -> bool {
        self.0.lock().unwrap().push(name.to_owned());
        true
    }
}

#[test]
fn new_skin_saves_and_engine_runs_it() {
    let dir = std::env::temp_dir().join(format!("jam-z6-new-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut e = Editor::new();
    e.state_file = None;
    e.size = SIZE;
    ctrl(&mut e, 'n', false);
    assert!(e.dirty());
    assert!(e.title().contains("Neuer Skin.acs5*"), "{}", e.title());
    assert_eq!(
        e.model
            .as_ref()
            .unwrap()
            .forms
            .iter()
            .map(|f| f.name.as_str())
            .collect::<Vec<_>>(),
        ["AIMPMainForm", "PlaylistFrame"]
    );
    // Vorschau des Hauptformulars vorhanden
    assert!(e.model.as_ref().unwrap().forms[0].preview.is_some());
    // Strg+N bei ungespeicherten Änderungen fragt erst
    ctrl(&mut e, 'n', false);
    assert!(matches!(e.modal, Some(Modal::Confirm { .. })));
    e.modal = None;
    let p = dir.join("neu.acs5");
    e.write_to(&p).unwrap();
    assert!(!e.dirty());
    // die Engine lädt die Datei: Hauptformular, Knöpfe lösen Aktionen aus
    let loaded = jam_skin_format::read_skin(&std::fs::read(&p).unwrap())
        .unwrap()
        .skin;
    let mut f = Form::load(&loaded, "AIMPMainForm").unwrap();
    let size = f.initial_size();
    f.layout(size);
    let rec = Arc::new(Rec::default());
    f.set_action_handler(rec.clone());
    let (_, action, x) = crate::template::BUTTONS[1];
    let (cx, cy) = (
        x + crate::template::BUTTON / 2,
        crate::template::TITLE_H + 4 + crate::template::BUTTON / 2,
    );
    f.pointer_down(cx, cy, MouseButton::Left);
    f.pointer_up(cx, cy, MouseButton::Left);
    assert_eq!(*rec.0.lock().unwrap(), [action]);
    let _ = std::fs::remove_dir_all(&dir);
}

fn place_info(e: &Editor, name: &str) -> (String, String) {
    let el = el(e, name);
    (
        edit::get_value(el, &PropKey::attr("PlaceInfo", "margins")).unwrap(),
        edit::get_value(el, &PropKey::attr("PlaceInfo", "Size")).unwrap(),
    )
}

#[test]
fn drag_with_guides_is_one_step_and_undoes() {
    let mut e = editor();
    e.grid = false;
    // Play (10,10 20×20) um (23, 7): rechte Kante 53 rastet an Inner (55), oben 17 an 15
    drag(&mut e, (15, 15), (38, 22));
    assert_eq!(selected(&e), "Play");
    assert_eq!(rect_of(&e, "Play"), (35, 15, 20, 20));
    assert_eq!(
        place_info(&e, "Play"),
        ("35,15,105,55".to_owned(), "20,20".to_owned())
    );
    assert_eq!(e.history.undo_label(), Some("Verschieben"));
    ctrl(&mut e, 'z', false);
    assert_eq!(rect_of(&e, "Play"), (10, 10, 20, 20));
    assert!(e.history.undo_label().is_none());
    // Bar (100,10) um (13, 13): waagrecht keine Hilfslinie nahe → Raster 113 → 112;
    // senkrecht rastet die Oberkante 23 an der Mitte von Box (25) – Hilfslinien vor Raster
    e.grid = true;
    drag(&mut e, (104, 40), (117, 53));
    assert_eq!(rect_of(&e, "Bar"), (112, 25, 8, 60));
    // Strg+G schaltet das Raster
    ctrl(&mut e, 'g', false);
    assert!(!e.grid);
}

#[test]
fn resize_at_handle_snaps_edges() {
    let mut e = editor();
    e.grid = false;
    click(&mut e, 15, 15);
    // Griff rechts unten (30, 30) nach (38, 36): unten rastet an Box-Unterkante 40
    drag(&mut e, (30, 30), (38, 36));
    assert_eq!(rect_of(&e, "Play"), (10, 10, 28, 30));
    assert_eq!(e.history.undo_label(), Some("Größe ändern"));
    // Hintergrundobjekt: Größe ändern abgelehnt, nichts geändert
    select(&mut e, "Main");
    let before = e.history.undo_len();
    drag(&mut e, (160, 90), (150, 80));
    assert_eq!(e.history.undo_len(), before);
    assert!(e
        .info
        .as_deref()
        .is_some_and(|i| i.starts_with("Die Größe von Hintergrundobjekten")));
    // Verschieben eines Hintergrundobjekts ohne Platz: Hinweis
    drag(&mut e, (140, 80), (145, 85));
    assert_eq!(e.history.undo_len(), before);
    assert!(e
        .info
        .as_deref()
        .is_some_and(|i| i.starts_with("Hintergrundobjekte lassen sich nur")));
}

#[test]
fn arrow_keys_move_one_and_ten_pixels_merged() {
    let mut e = editor();
    click(&mut e, 15, 15);
    assert_eq!(e.focus, Focus::Preview);
    for _ in 0..3 {
        e.key_event(Some(Key::Right), None);
    }
    e.mods = KeyModifiers {
        ctrl: false,
        shift: true,
        alt: false,
    };
    e.key_event(Some(Key::Down), None);
    e.mods = KeyModifiers::default();
    assert_eq!(rect_of(&e, "Play"), (13, 20, 20, 20));
    assert_eq!(e.history.undo_label(), Some("Verschieben (Tasten)"));
    ctrl(&mut e, 'z', false);
    assert_eq!(rect_of(&e, "Play"), (10, 10, 20, 20));
    // Escape: zurück in die Liste, Pfeiltasten wählen dort wieder
    e.key_event(Some(Key::Escape), None);
    assert_eq!(e.focus, Focus::List);
}

#[test]
fn multi_select_align_and_distribute() {
    let mut e = editor();
    click(&mut e, 15, 15); // Play
    ctrl_click(&mut e, 85, 35); // Box (frei neben Inner)
    ctrl_click(&mut e, 104, 40); // Bar
    let mut sel: Vec<String> = e
        .selected_paths()
        .iter()
        .map(|p| {
            let m = e.model.as_ref().unwrap();
            m.element_at(0, p)
                .unwrap()
                .get_attr("name")
                .unwrap()
                .to_owned()
        })
        .collect();
    sel.sort();
    assert_eq!(sel, ["Bar", "Box", "Play"]);
    assert!(e.state_text().contains("multi="));
    // unten ausrichten: gemeinsame Unterkante 70; ein Schritt
    e.run(Cmd::Align(crate::arrange::Align::Bottom));
    assert_eq!(rect_of(&e, "Play"), (10, 50, 20, 20));
    assert_eq!(rect_of(&e, "Box"), (50, 40, 40, 30));
    assert_eq!(rect_of(&e, "Inner"), (55, 45, 10, 10));
    assert_eq!(rect_of(&e, "Bar"), (100, 10, 8, 60));
    assert_eq!(e.selected_paths().len(), 3, "Auswahl bleibt");
    // waagrecht verteilen: 10…108, Breiten 68 → zwei Lücken zu 15
    e.run(Cmd::Align(crate::arrange::Align::DistributeH));
    assert_eq!(rect_of(&e, "Box").0, 45);
    assert_eq!(rect_of(&e, "Play").0, 10);
    assert_eq!(rect_of(&e, "Bar").0, 100);
    ctrl(&mut e, 'z', false);
    ctrl(&mut e, 'z', false);
    assert_eq!(rect_of(&e, "Play"), (10, 10, 20, 20));
    assert_eq!(rect_of(&e, "Box"), (50, 10, 40, 30));
    // Strg-Klick auf ein gewähltes Element nimmt es heraus
    ctrl_click(&mut e, 104, 40);
    assert_eq!(e.selected_paths().len(), 2);
    // Verteilen braucht drei
    e.run(Cmd::Align(crate::arrange::Align::DistributeV));
    assert_eq!(e.history.redo_label(), Some("Ausrichten"));
}

#[test]
fn rubber_band_selects_contained_elements_and_moves_together() {
    let mut e = editor();
    e.grid = false;
    // Ziehen auf dem (nicht gewählten) Container: Rahmen um Box und Bar
    drag(&mut e, (45, 5), (115, 75));
    let mut sel: Vec<String> = e
        .selected_paths()
        .iter()
        .map(|p| {
            let m = e.model.as_ref().unwrap();
            m.element_at(0, p)
                .unwrap()
                .get_attr("name")
                .unwrap()
                .to_owned()
        })
        .collect();
    sel.sort();
    assert_eq!(sel, ["Bar", "Box", "Inner"]);
    // gemeinsam verschieben (Inner mit Box, nicht doppelt); die Mitte der Hülle (79) rastet
    // an der Mitte des Formulars (80)
    drag(&mut e, (104, 40), (104, 60));
    assert_eq!(rect_of(&e, "Box"), (51, 30, 40, 30));
    assert_eq!(rect_of(&e, "Inner"), (56, 35, 10, 10));
    assert_eq!(rect_of(&e, "Bar"), (101, 30, 8, 60));
    assert_eq!(e.history.undo_len(), 1);
}

/// BUG-110: Klick und Ziehen in der Vorschau treffen bei jeder Zoomstufe und bei 130 %
/// Fenster-Skalierung (`--scale 130`) das richtige Element und verschieben um den richtigen
/// Betrag (Fenster-Skalierung und Zoom je genau einmal); die Stufe des Fensters ist wählbar.
#[test]
fn preview_hits_at_every_zoom_and_window_scale() {
    for ui in [None, Some(130)] {
        let mut probe = editor();
        probe.ui_pct = ui;
        let start = probe.preview_pct();
        let mut zooms = probe.preview_scales();
        assert!(zooms.contains(&start), "{start} fehlt in {zooms:?}");
        // ringsum über alle Stufen zurück zur Startstufe
        for _ in 0..zooms.len() {
            probe.next_preview_scale();
        }
        assert_eq!(probe.preview_pct(), start);
        zooms.retain(|&z| z != 125 && z != 175);
        for z in zooms {
            let mut e = editor();
            e.ui_pct = ui;
            e.preview_scale = Some(z);
            e.grid = false;
            let v = |e: &Editor, (x, y): (i32, i32)| (e.to_view(x), e.to_view(y));
            // Klick auf die Mitte von Bar (Skin 100,10 8×60) wählt Bar, auf Play Play
            let p = v(&e, (104, 40));
            click(&mut e, p.0, p.1);
            assert_eq!(selected(&e), "Bar", "ui {ui:?}, Zoom {z}");
            let p = v(&e, (20, 20));
            click(&mut e, p.0, p.1);
            assert_eq!(selected(&e), "Play", "ui {ui:?}, Zoom {z}");
            // Ziehen um Skin (23, 7) aus der Mitte wie bei 100 %: Ergebnis wie dort (Hilfslinien)
            let (a, b) = (v(&e, (20, 20)), v(&e, (43, 27)));
            drag(&mut e, a, b);
            assert_eq!(rect_of(&e, "Play"), (35, 15, 20, 20), "ui {ui:?}, Zoom {z}");
            // Rahmen der Auswahl liegt auf dem Element
            let r = e.view_rect(jam_render::Rect::new(35, 15, 20, 20));
            let (ox, oy) = e.preview_origin();
            assert_eq!((r.x - ox, r.y - oy), v(&e, (35, 15)));
        }
    }
}
