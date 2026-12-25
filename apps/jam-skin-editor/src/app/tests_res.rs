//! Tests des Ressourcen-Repositorys im Fenster (Z3): Import je Art (ein Schritt), Namenskonflikt,
//! Ersetzen mit Bildvergleich, Umbenennen mit Verweis-Korrektur, Löschen mit Warnung,
//! „Ungenutzte finden“ (ohne „möglicherweise genutzt“), Filter, Sprünge, Export, Speichern und
//! Wiederöffnen. Nur eigene, im Test erzeugte Daten.

use super::*;
use crate::res::testdata as td;
use crate::res::{self, Imported};
use crate::testskin;
use jam_skin_format::{read_skin, write_acs5, Resource, ResourceKind};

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

fn key(e: &mut Editor, k: Key) {
    e.key_event(Some(k), None);
}

fn typ(e: &mut Editor, s: &str) {
    for c in s.chars() {
        e.key_event(None, Some(&c.to_string()));
    }
}

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("jam-skin-editor-z3-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d.join(name)
}

fn names(e: &Editor) -> Vec<String> {
    e.model
        .as_ref()
        .unwrap()
        .skin
        .resources
        .iter()
        .filter(|r| r.kind != ResourceKind::Layout)
        .map(|r| r.name.clone())
        .collect()
}

fn res<'a>(e: &'a Editor, name: &str) -> &'a Resource {
    e.model
        .as_ref()
        .unwrap()
        .skin
        .resources
        .iter()
        .find(|r| r.name == name && r.kind != ResourceKind::Layout)
        .unwrap_or_else(|| panic!("{name} fehlt"))
}

/// Ressource in der Liste wählen (Ressourcenansicht).
fn select_res(e: &mut Editor, name: &str) {
    e.tab = Tab::Resources;
    e.focus = Focus::List;
    let k = e
        .model
        .as_ref()
        .unwrap()
        .resources
        .iter()
        .position(|r| r.name == name)
        .unwrap_or_else(|| panic!("{name} fehlt"));
    e.res_selected = Some(k);
}

fn preview(e: &Editor) -> Vec<u8> {
    e.model.as_ref().unwrap().forms[0]
        .preview
        .as_ref()
        .unwrap()
        .data()
        .to_vec()
}

/// Ruhebild des Hauptformulars eines geänderten Testskins.
fn preview_of(skin: &jam_skin_format::Skin) -> Vec<u8> {
    let bytes = write_acs5(skin, &[5u8; 16]).unwrap().data;
    let m = SkinModel::from_bytes(Path::new("v.acs5"), &bytes).unwrap();
    m.forms[0].preview.as_ref().unwrap().data().to_vec()
}

fn solid_png(w: u32, h: u32, px: [u8; 4]) -> Vec<u8> {
    td::png(w, h, &px.repeat((w * h) as usize))
}

/// Import je Art über Dateien: PNG, JPEG, BMP, TrueType, Skript; Unbekanntes wird abgelehnt und
/// gemeldet. Alles ein Schritt; Rückgängig/Wiederholen.
#[test]
fn import_each_kind_one_step() {
    let mut e = editor();
    let files = [
        ("Stern.png", td::png(5, 3, &td::pattern(5, 3, true))),
        ("Foto.jpg", td::jpeg_gray192()),
        ("Alt.bmp", td::bmp(2, 2, &td::pattern(2, 2, false), 24)),
        ("Schrift.ttf", td::ttf("Meine Schrift")),
        ("Hilfe.script", td::script(&["Hallo"])),
        ("liesmich.txt", b"nur Text".to_vec()),
    ];
    let paths: Vec<PathBuf> = files
        .iter()
        .map(|(n, d)| {
            let p = tmp(n);
            std::fs::write(&p, d).unwrap();
            p
        })
        .collect();
    let before = names(&e);
    e.import_files(&paths);
    let after = names(&e);
    assert_eq!(after.len(), before.len() + 5);
    for (n, k) in [
        ("Stern", ResourceKind::Image),
        ("Foto", ResourceKind::Image),
        ("Alt", ResourceKind::Image),
        ("Schrift", ResourceKind::Font),
        ("Hilfe", ResourceKind::Script),
    ] {
        assert_eq!(res(&e, n).kind, k, "{n}");
    }
    // JPEG: 8×8 grau
    let img = res::resource_surface(res(&e, "Foto")).unwrap();
    assert_eq!((img.width(), img.height()), (8, 8));
    // Meldung für die abgelehnte Datei, Auswahl auf dem zuletzt importierten
    let s = e.state_text();
    assert!(s.contains("modal=report"), "{s}");
    assert!(
        matches!(&e.modal, Some(Modal::Report { lines, .. }) if lines.len() == 1 && lines[0].starts_with("liesmich.txt")),
        "{:?}",
        e.modal
    );
    assert!(s.contains("resource=Hilfe"), "{s}");
    assert!(s.contains("undo=5 Ressource(n) importieren"), "{s}");
    key(&mut e, Key::Enter);
    assert!(e.modal.is_none());
    // ein Schritt
    e.run(Cmd::Undo);
    assert_eq!(names(&e), before);
    e.run(Cmd::Redo);
    assert_eq!(names(&e), after);
    // neue Ressourcen gelten als ungenutzt (das Skript nennt „Hallo“, kein Ressourcenname)
    let s = e.state_text();
    assert!(s.contains("res=Stern|Bild|unused"), "{s}");
    assert!(e.draw(SIZE).is_some());
}

/// Namenskonflikt: Umbenennen (Vorgabe), Ersetzen (Name bleibt, Vorschau ändert sich),
/// Überspringen; mehrere Dateien gleichen Namens innerhalb eines Imports.
#[test]
fn import_conflict_rename_replace_skip() {
    let mut e = editor();
    let red = solid_png(40, 10, [255, 0, 0, 255]);
    let item = |name: &str| {
        let mut i = res::import_bytes("x.png", &red).unwrap();
        i.name = name.into();
        (format!("{name}.png"), Ok::<Imported, String>(i))
    };
    // Umbenennen: Enter mit Vorgabe
    e.import_items(vec![item("Btn")]);
    let s = e.state_text();
    assert!(s.contains("modal=conflict"), "{s}");
    assert!(e.draw(SIZE).is_some());
    key(&mut e, Key::Enter);
    assert!(e.modal.is_none());
    assert!(names(&e).contains(&"Btn2".to_owned()));
    assert!(e.state_text().contains("resource=Btn2"));
    // Ersetzen: Knopf links, Enter; Name bleibt, Vorschau zeigt den neuen Inhalt
    let old_preview = preview(&e);
    let n = names(&e).len();
    e.import_items(vec![item("btn")]);
    key(&mut e, Key::Left);
    key(&mut e, Key::Enter);
    assert_eq!(names(&e).len(), n);
    let btn = res(&e, "Btn");
    assert_eq!(btn.data, res::import_bytes("x.png", &red).unwrap().data);
    let mut want = testskin::skin();
    let k = want.resources.iter().position(|r| r.name == "Btn").unwrap();
    want.resources[k].data = btn.data.clone();
    assert_ne!(preview(&e), old_preview);
    assert_eq!(preview(&e), preview_of(&want));
    e.run(Cmd::Undo);
    assert_eq!(preview(&e), old_preview);
    // Überspringen per Escape: nichts geändert, der Rest des Imports läuft weiter
    let n = names(&e).len();
    e.import_items(vec![item("Bg"), item("Neu"), item("Neu")]);
    key(&mut e, Key::Escape);
    assert!(e.modal.is_none());
    let after = names(&e);
    assert_eq!(after.len(), n + 2);
    assert!(after.contains(&"Neu".to_owned()) && after.contains(&"Neu2".to_owned()));
    // Klick auf „Überspringen“
    e.import_items(vec![item("Bg")]);
    let r = e.modal_rects();
    let b = r.buttons[2];
    e.pointer_event(PointerEvent::Pressed(b.x + 5, b.y + 5, PointerButton::Left));
    assert!(e.modal.is_none());
    assert_eq!(names(&e).len(), n + 2);
}

/// Ersetzen: Inhalt neu, Name bleibt; Vorschau = Ruhebild mit dem neuen Bild; falsche Art
/// abgelehnt; Rückgängig.
#[test]
fn replace_content_with_image_comparison() {
    let mut e = editor();
    let old = preview(&e);
    let (w, h) = testskin::MAIN_SIZE;
    let png = solid_png(w, h, [10, 20, 200, 255]);
    let p = tmp("blau.png");
    std::fs::write(&p, &png).unwrap();
    let idx = res(&e, "Bg");
    let idx = e
        .model
        .as_ref()
        .unwrap()
        .skin
        .resources
        .iter()
        .position(|r| std::ptr::eq(r, idx))
        .unwrap();
    e.replace_from(idx, &p);
    assert_eq!(res(&e, "Bg").name, "Bg");
    let mut want = testskin::skin();
    want.resources[idx].data = res::import_bytes("blau.png", &png).unwrap().data;
    assert_eq!(preview(&e), preview_of(&want));
    assert_ne!(preview(&e), old);
    // Vorschau im Fenster: Pixel blau in der Containerfläche (oben links, außerhalb der Knöpfe)
    let win = e.draw(SIZE).unwrap();
    let (ox, oy) = e.preview_origin();
    let blue = jam_render::Pargb::from_argb(0xFF0A_14C8).0;
    assert_eq!(win.pixel(ox + 2, oy + 2), Some(blue));
    assert!(e.state_text().contains("undo=Inhalt von Bg ersetzen"));
    // falsche Art: Schrift statt Bild
    let f = tmp("s.ttf");
    std::fs::write(&f, td::ttf("X")).unwrap();
    e.replace_from(idx, &f);
    assert!(e.message.as_deref().unwrap().contains("passt nicht"));
    assert_eq!(preview(&e), preview_of(&want));
    e.run(Cmd::Undo);
    assert_eq!(preview(&e), old);
}

/// Umbenennen mit Verweis-Korrektur: alle Eigenschaften ziehen nach, Liste der Stellen,
/// Vorschau unverändert, Rückgängig.
#[test]
fn rename_corrects_links_and_reports() {
    let mut e = editor();
    let old = preview(&e);
    select_res(&mut e, "Btn");
    key(&mut e, Key::F2);
    assert!(e.state_text().contains("modal=rename"));
    for _ in 0..3 {
        key(&mut e, Key::Backspace);
    }
    typ(&mut e, "Knopf");
    key(&mut e, Key::Enter);
    let Some(Modal::Report { lines, title, .. }) = &e.modal else {
        panic!("{:?}", e.modal)
    };
    assert_eq!(title, "Umbenannt: 3 Stelle(n) angepasst");
    assert_eq!(
        lines,
        &[
            "AIMPMainForm / Play / Skin",
            "AIMPMainForm / Inner / Skin",
            "AIMPMainForm / Bar / Skin"
        ]
    );
    assert!(e.draw(SIZE).is_some());
    key(&mut e, Key::Escape);
    let s = e.state_text();
    assert!(s.contains("resource=Knopf"), "{s}");
    assert!(s.contains("res=Knopf|Bild|used"), "{s}");
    assert!(s.contains("title=Wird verwendet von (3)"), "{s}");
    assert_eq!(preview(&e), old);
    // vergebener Name: Fehler im Dialog
    key(&mut e, Key::F2);
    for _ in 0..5 {
        key(&mut e, Key::Backspace);
    }
    typ(&mut e, "bg");
    key(&mut e, Key::Enter);
    assert!(
        matches!(&e.modal, Some(Modal::Prompt { error: Some(_), .. })),
        "{:?}",
        e.modal
    );
    key(&mut e, Key::Escape);
    // Rückgängig: Name und Verweise zurück
    e.run(Cmd::Undo);
    assert!(e.state_text().contains("res=Btn|Bild|used"));
    assert_eq!(preview(&e), old);
}

/// Löschen: benutzte Ressource erst nach Warnung (Abbrechen ist Vorgabe), ungenutzte sofort;
/// Rückgängig stellt her.
#[test]
fn delete_with_warning() {
    let mut e = editor();
    let before = names(&e);
    select_res(&mut e, "Btn");
    key(&mut e, Key::Delete);
    let Some(Modal::ConfirmDelete { lines, .. }) = &e.modal else {
        panic!("{:?}", e.modal)
    };
    assert_eq!(lines.len(), 3);
    assert!(e.draw(SIZE).is_some());
    key(&mut e, Key::Enter);
    assert_eq!(names(&e), before);
    key(&mut e, Key::Delete);
    key(&mut e, Key::Left);
    key(&mut e, Key::Enter);
    assert!(!names(&e).contains(&"Btn".to_owned()));
    assert!(e.state_text().contains("undo=Ressource Btn löschen"));
    // ungenutzt: ohne Rückfrage
    select_res(&mut e, "Unused");
    key(&mut e, Key::Delete);
    assert!(e.modal.is_none());
    assert!(!names(&e).contains(&"Unused".to_owned()));
    e.run(Cmd::Undo);
    e.run(Cmd::Undo);
    assert_eq!(names(&e), before);
}

/// Testskin mit Ressourcen, die die Engine möglicherweise lädt.
fn skin_with_possibly() -> Vec<u8> {
    let mut s = testskin::skin();
    let img = s
        .resources
        .iter()
        .find(|r| r.name == "Unused")
        .unwrap()
        .clone();
    s.resources.push(Resource {
        name: "Bg-144".into(),
        ..img.clone()
    });
    s.resources.push(Resource {
        name: "Vorgemerkt".into(),
        ..img.clone()
    });
    s.resources.push(Resource {
        name: "Wirklich weg".into(),
        ..img
    });
    s.resources.push(Resource {
        kind: ResourceKind::Script,
        name: "SecondForm".into(),
        data: td::script(&["Vorgemerkt"]),
    });
    write_acs5(&s, &[5u8; 16]).unwrap().data
}

/// „Ungenutzte finden“: möglicherweise genutzte (DPI-Variante, Formularskript, im Skript
/// genannt) nicht wählbar; Filter „Ungenutzt“; Löschen der gewählten in einem Schritt.
#[test]
fn find_unused_and_filter() {
    let mut e = editor_from(&skin_with_possibly());
    let s = e.state_text();
    for l in [
        "res=Unused|Bild|unused",
        "res=Wirklich weg|Bild|unused",
        "res=Bg-144|Bild|possibly",
        "res=Vorgemerkt|Bild|possibly",
        "res=SecondForm|Skript|possibly",
        "res=Btn|Bild|used",
    ] {
        assert!(s.contains(l), "{l}\n{s}");
    }
    // Inspektor nennt den Grund
    select_res(&mut e, "Bg-144");
    assert!(e
        .state_text()
        .contains("text=Möglicherweise genutzt|DPI-Variante von „Bg“"));
    // Filter
    e.run(Cmd::ToggleUnused);
    let shown: Vec<String> = e
        .visible_resources()
        .into_iter()
        .map(|k| e.model.as_ref().unwrap().resources[k].name.clone())
        .collect();
    assert_eq!(shown, ["Unused", "Wirklich weg"]);
    assert!(e.state_text().contains("unused_only=true"));
    // Schalter neben dem Filterfeld schaltet zurück
    let (_, t) = Areas::of(SIZE).res_filter();
    e.pointer_event(PointerEvent::Pressed(t.x + 5, t.y + 5, PointerButton::Left));
    assert!(!e.res_unused_only);
    assert!(e.draw(SIZE).is_some());
    // Dialog
    e.run(Cmd::FindUnused);
    let Some(Modal::Unused { items, .. }) = &e.modal else {
        panic!("{:?}", e.modal)
    };
    let view: Vec<(String, bool, bool)> = items
        .iter()
        .map(|i| (i.label.clone(), i.checked, i.reason.is_some()))
        .collect();
    assert_eq!(view.len(), 5);
    assert_eq!(&view[0], &("Unused (Bild)".to_owned(), true, false));
    assert_eq!(&view[1], &("Wirklich weg (Bild)".to_owned(), true, false));
    assert!(view[2..].iter().all(|(_, c, r)| !c && *r));
    assert!(e.draw(SIZE).is_some());
    // „Unused“ abwählen, möglicherweise genutzte lassen sich nicht wählen
    key(&mut e, Key::Space);
    key(&mut e, Key::End);
    key(&mut e, Key::Space);
    let Some(Modal::Unused { items, .. }) = &e.modal else {
        panic!()
    };
    assert_eq!(items.iter().filter(|i| i.checked).count(), 1);
    key(&mut e, Key::Enter);
    let n = names(&e);
    assert!(!n.contains(&"Wirklich weg".to_owned()));
    for k in ["Unused", "Bg-144", "Vorgemerkt", "SecondForm"] {
        assert!(n.contains(&k.to_owned()), "{k}");
    }
    e.run(Cmd::Undo);
    assert!(names(&e).contains(&"Wirklich weg".to_owned()));
}

/// Abhängigkeiten: Ressource → Elemente (Sprung in den Baum), Element → Ressourcen (Sprung in
/// die Liste), per Tastatur und Klick.
#[test]
fn dependency_jumps() {
    let mut e = editor();
    select_res(&mut e, "Bg2");
    key(&mut e, Key::Tab);
    assert_eq!(e.focus, Focus::Inspector);
    assert_eq!(e.insp_sel.as_deref(), Some("@SecondForm › Other › Texture"));
    key(&mut e, Key::Enter);
    assert_eq!(e.tab, Tab::Tree);
    let s = e.state_text();
    assert!(
        s.contains("selected=SecondForm/Other/LayoutContainer"),
        "{s}"
    );
    // Element → Ressourcen
    let k = e
        .model
        .as_ref()
        .unwrap()
        .tree
        .iter()
        .position(|t| t.name == "Play")
        .unwrap();
    e.reveal_entry(k);
    let s = e.state_text();
    assert!(s.contains("title=Verwendete Ressourcen (2)"), "{s}");
    assert!(s.contains("link=Skin|Btn (Bild)"), "{s}");
    assert!(s.contains("link=OnClick|Klick (Skript)"), "{s}");
    // Klick auf die Zeile springt
    let lines = e.inspector_lines();
    let i = lines
        .iter()
        .position(|l| matches!(l, InspLine::Link(_, v, _) if v == "Btn (Bild)"))
        .unwrap();
    let vis = e.insp_rows_visible();
    if i >= vis {
        e.insp_scroll = i + 1 - vis;
    }
    let ia = e.insp_area();
    let y = ia.y + (i - e.insp_scroll) as i32 * ROW_H + 3;
    e.pointer_event(PointerEvent::Pressed(ia.x + 40, y, PointerButton::Left));
    assert_eq!(e.tab, Tab::Resources);
    assert!(e.state_text().contains("resource=Btn"));
    assert!(e.draw(SIZE).is_some());
}

/// Export: PNG pixelgleich, Originalformat bytegleich, alle in einen Ordner.
#[test]
fn export_single_and_all() {
    let mut e = editor();
    let skin = e.model.as_ref().unwrap().skin.clone();
    let i = skin.resources.iter().position(|r| r.name == "Btn").unwrap();
    let p = tmp("btn.png");
    e.export_to(i, true, &p);
    assert!(e.info.as_deref().unwrap().contains("btn.png"));
    let back = jam_render::decode_png(&std::fs::read(&p).unwrap()).unwrap();
    let want = res::resource_surface(&skin.resources[i]).unwrap();
    assert_eq!(
        (back.width, back.height, back.data),
        (want.width(), want.height(), want.to_rgba())
    );
    // Original: Bytes gleich; Wiedereinlesen ergibt dieselbe Ressource
    let p = tmp("btn.img");
    e.export_to(i, false, &p);
    let raw = std::fs::read(&p).unwrap();
    assert_eq!(raw, skin.resources[i].data);
    assert_eq!(res::import_bytes("btn.img", &raw).unwrap().data, raw);
    // alle
    let dir = tmp("alle");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // Bitmap gleichen Namens wie ein Bild: zweiter Dateiname mit Zahl
    e.model.as_mut().unwrap().skin.resources.push(Resource {
        kind: ResourceKind::Bitmap,
        name: "Btn".into(),
        data: td::bmp(2, 2, &td::pattern(2, 2, false), 24),
    });
    e.export_all_to(true, &dir);
    let mut files: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|d| d.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    files.sort();
    assert_eq!(
        files,
        [
            "Bg.png",
            "Bg2.png",
            "Btn.png",
            "Btn_2.png",
            "Klick.script",
            "Unused.png"
        ]
    );
    assert!(e
        .info
        .as_deref()
        .unwrap()
        .starts_with("6 Ressourcen exportiert"));
}

/// Speichern und Wiederöffnen: importiertes Bild, einem Element zugewiesen, zeigt die Engine.
#[test]
fn import_assign_save_reopen() {
    let mut e = editor();
    let png = solid_png(10, 10, [250, 250, 0, 255]);
    let p = tmp("neu.png");
    std::fs::write(&p, &png).unwrap();
    e.import_files(std::slice::from_ref(&p));
    assert!(e.state_text().contains("resource=neu"));
    // Play.Skin = neu über den Editor (letzter Eintrag der Bildliste)
    e.tab = Tab::Tree;
    let k = e
        .model
        .as_ref()
        .unwrap()
        .tree
        .iter()
        .position(|t| t.name == "Play")
        .unwrap();
    e.reveal_entry(k);
    key(&mut e, Key::Tab);
    e.insp_sel = Some("Skin".into());
    key(&mut e, Key::Enter);
    key(&mut e, Key::End);
    key(&mut e, Key::Enter);
    assert_eq!(e.selected_row().unwrap().value.as_deref(), Some("neu"));
    // erwartet: Testskin mit neuem Bild und Play.Skin = neu
    let saved = tmp("neu.acs5");
    e.write_to(&saved).unwrap();
    let m = SkinModel::open(&saved).unwrap();
    let back = read_skin(&std::fs::read(&saved).unwrap()).unwrap().skin;
    assert!(back
        .resources
        .iter()
        .any(|r| r.name == "neu" && r.kind == ResourceKind::Image));
    assert_eq!(
        m.forms[0].preview.as_ref().unwrap().data(),
        &preview(&e)[..]
    );
    assert!(m
        .resources
        .iter()
        .any(|r| r.name == "neu" && !r.uses.is_empty()));
    // gelb im Knopfbereich
    let (px, py, _, _) = testskin::PLAY;
    let pv = m.forms[0].preview.as_ref().unwrap();
    assert_eq!(
        pv.pixel(px + 2, py + 2),
        Some(jam_render::Pargb::from_argb(0xFFFA_FA00).0)
    );
}

/// BUG-111: eigener Testskin mit Ressourcen-Verzeichnis (`skin-resources.md` §1, §4.1): `Play`
/// verweist mit `link` auf `Test.Tex.Alias` → `Test.Tex.Menu` (`TASETexture`, `Scalable=1`)
/// → Bild `MenuRes`; Bildsatz `MenuRes.imgset` mit 96/120/144/192 (192 fehlt als Bild).
fn directory_skin() -> Vec<u8> {
    use jam_skin_format::xml::{read_any, write_sxml, Element, ImageSet, ImageSetVariant};
    let mut skin = testskin::skin();
    let doc = |r: &Resource| read_any(&r.data).unwrap().1.into_single_root().unwrap();
    let prop = |n: &str, v: &str| Element::new("property").attr("name", n).attr("value", v);
    let item = |id: &str, res: Element| {
        Element::new("item")
            .child(prop("ID", id))
            .child(prop("ResourceClassName", "TASETexture"))
            .child(res)
    };
    let si = skin
        .resources
        .iter()
        .position(|r| r.name == "Schema")
        .unwrap();
    let mut schema = doc(&skin.resources[si]);
    let group = Element::new("resources")
        .child(item(
            "Test.Tex.Menu",
            Element::new("property")
                .attr("name", "Resource")
                .attr("value", "MenuRes")
                .attr("Scalable", "1"),
        ))
        .child(item(
            "Test.Tex.Alias",
            Element::new("property")
                .attr("name", "Resource")
                .attr("link", "Test.Tex.Menu"),
        ));
    schema
        .children
        .iter_mut()
        .find(|c| c.name == "properties")
        .unwrap()
        .children
        .push(group);
    skin.resources[si].data = write_sxml(&schema).unwrap();
    // Play: Skin über das Verzeichnis
    fn relink(e: &mut Element, inside_play: bool) {
        let play = inside_play || e.get_attr("name") == Some("Play");
        for c in &mut e.children {
            if play && c.name == "property" && c.get_attr("name") == Some("Skin") {
                c.attributes.retain(|(k, _)| k != "value");
                c.attributes.push(("link".into(), "Test.Tex.Alias".into()));
            } else if c.get_attr("name") != Some("Inner") {
                relink(c, play);
            }
        }
    }
    let fi = skin
        .resources
        .iter()
        .position(|r| r.name == "AIMPMainForm")
        .unwrap();
    let mut form = doc(&skin.resources[fi]);
    relink(&mut form, false);
    skin.resources[fi].data = write_sxml(&form).unwrap();
    let btn = skin
        .resources
        .iter()
        .find(|r| r.name == "Btn")
        .unwrap()
        .clone();
    for n in ["MenuRes", "MenuRes-120", "MenuRes-144"] {
        skin.resources.push(Resource {
            name: n.into(),
            ..btn.clone()
        });
    }
    let set = ImageSet {
        variants: [
            (96, "MenuRes"),
            (120, "MenuRes-120"),
            (144, "MenuRes-144"),
            (192, "MenuRes-192"),
        ]
        .iter()
        .map(|&(dpi, image)| ImageSetVariant {
            dpi,
            image: image.into(),
        })
        .collect(),
    };
    skin.resources.push(Resource {
        kind: ResourceKind::ImageSet,
        name: "MenuRes.imgset".into(),
        data: write_sxml(&set.to_element()).unwrap(),
    });
    write_acs5(&skin, &[5u8; 16]).unwrap().data
}

/// BUG-111: „Verwendete Ressourcen“ zeigt die Kette Element → Verzeichniseinträge → Bild →
/// Bildsatz → DPI-Varianten, jedes Glied mit Ressource anklickbar; umgekehrt nennt das Bild
/// das Element.
#[test]
fn used_resources_follow_directory_chain() {
    let mut e = editor_from(&directory_skin());
    let m = e.model.as_ref().unwrap();
    let k = m.tree.iter().position(|t| t.name == "Play").unwrap();
    let idx = |n: &str| m.skin.resources.iter().position(|r| r.name == n).unwrap();
    let (img, set, v120, v144) = (
        idx("MenuRes"),
        idx("MenuRes.imgset"),
        idx("MenuRes-120"),
        idx("MenuRes-144"),
    );
    e.reveal_entry(k);
    let lines = e.inspector_lines();
    let shown: Vec<String> = lines
        .iter()
        .filter_map(|l| match l {
            InspLine::Link(a, b, Jump::Resource(i)) => Some(format!("{a}|{b}|{i}")),
            InspLine::Text(a, b) => Some(format!("{a}|{b}|-")),
            _ => None,
        })
        .collect();
    let want = [
        format!("Skin|Verzeichnis: Test.Tex.Alias (TASETexture)|{img}"),
        format!("|Verzeichnis: Test.Tex.Menu (TASETexture, Scalable=1)|{img}"),
        format!("|MenuRes (Bild)|{img}"),
        format!(
            "|MenuRes.imgset ({})|{set}",
            kind_label(ResourceKind::ImageSet)
        ),
        format!("|96 dpi: MenuRes|{img}"),
        format!("|120 dpi: MenuRes-120|{v120}"),
        format!("|144 dpi: MenuRes-144|{v144}"),
        "|MenuRes-192 (fehlt)|-".to_owned(),
    ];
    let at = shown
        .iter()
        .position(|s| s == &want[0])
        .unwrap_or_else(|| panic!("{shown:#?}"));
    assert_eq!(&shown[at..at + want.len()], &want, "{shown:#?}");
    // Titel zählt verschiedene Ressourcen: Bild (= 96), Bildsatz, 120, 144 und Skript Klick
    assert!(
        lines
            .iter()
            .any(|l| matches!(l, InspLine::Title(t) if t == "Verwendete Ressourcen (5)")),
        "{lines:#?}"
    );
    // Klick auf die Variante 120 springt in die Ressourcenliste
    let i = lines
        .iter()
        .position(|l| matches!(l, InspLine::Link(_, v, _) if v == "120 dpi: MenuRes-120"))
        .unwrap();
    let vis = e.insp_rows_visible();
    if i >= vis {
        e.insp_scroll = i + 1 - vis;
    }
    let ia = e.insp_area();
    let y = ia.y + (i - e.insp_scroll) as i32 * ROW_H + 3;
    e.pointer_event(PointerEvent::Pressed(ia.x + 40, y, PointerButton::Left));
    assert_eq!(e.tab, Tab::Resources);
    assert!(
        e.state_text().contains("resource=MenuRes-120"),
        "{}",
        e.state_text()
    );
    // umgekehrt: Bild und Variante nennen Play (über das Verzeichnis)
    for n in ["MenuRes", "MenuRes-120", "MenuRes.imgset"] {
        select_res(&mut e, n);
        let lines = e.inspector_lines();
        assert!(
            lines
                .iter()
                .any(|l| matches!(l, InspLine::Link(_, t, Jump::Element(f, el))
                if f == "AIMPMainForm" && el == "Play" && t.contains("Skin → Test.Tex.Alias"))),
            "{n}: {lines:#?}"
        );
    }
    assert!(e.draw(SIZE).is_some());
}
