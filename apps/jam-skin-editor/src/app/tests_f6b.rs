//! Tests zu BUG-043 (F6b): Rückmeldung unter der Maus (Zeilen, Knöpfe, Rahmen in der
//! Vorschau; neu gezeichnet nur bei Wechsel) und Doppelklick auf Bild bzw. Skript in der
//! Ressourcenliste. Nur eigene, im Test erzeugte Daten.

use super::*;
use crate::testskin;
use jam_skin_format::script::source::compile_fsxml;
use jam_skin_format::{write_acs5, ResourceKind};

const KLICK: &str = "procedure Execute(Sender, Arguments: TComponent);
begin
end;";

/// Testskin, in dem `Klick` ein echtes Skript ist.
fn editor() -> Editor {
    let mut s = testskin::skin();
    let i = s.resources.iter().position(|r| r.name == "Klick").unwrap();
    s.resources[i].data = compile_fsxml(KLICK).unwrap();
    let bytes = write_acs5(&s, &[5u8; 16]).unwrap().data;
    let m = SkinModel::from_bytes(Path::new("test.acs5"), &bytes).unwrap();
    let mut e = Editor::new();
    e.state_file = None;
    e.set_model(m);
    e.size = SIZE;
    e
}

/// Mitte der sichtbaren Listenzeile `i`.
fn row(e: &Editor, i: usize) -> (i32, i32) {
    let a = Areas::of(e.size);
    (a.list.x + 30, a.list.y + 1 + i as i32 * ROW_H + ROW_H / 2)
}

#[test]
fn hover_rows_buttons_and_preview_frame() {
    let mut e = editor();
    let plain = e.draw(e.size).unwrap();
    // Zeile im Baum: neu zeichnen nur beim Wechsel
    let (x, y) = row(&e, 1);
    assert!(e.pointer_event(PointerEvent::Moved(x, y)).redraw);
    let Some(Hover::Row(r)) = e.hover else {
        panic!("{:?}", e.hover);
    };
    assert!(r.contains(x, y));
    assert!(!e.pointer_event(PointerEvent::Moved(x + 3, y)).redraw);
    let hovered = e.draw(e.size).unwrap();
    assert_ne!(
        hovered.pixel(r.x + 5, r.y),
        plain.pixel(r.x + 5, r.y),
        "kein Rahmen um die Zeile"
    );
    // Menü „Datei“ im Kopf
    let a = Areas::of(e.size);
    let (mx, my) = (a.menu_file.x + 2, a.menu_file.y + 2);
    assert!(e.pointer_event(PointerEvent::Moved(mx, my)).redraw);
    assert_eq!(e.hover, Some(Hover::Button(a.menu_file)));
    // aufgeklappt: Eintrag unter der Maus
    e.pointer_event(PointerEvent::Pressed(mx, my, PointerButton::Left));
    let (_, items) = e.menu_rects(e.menu.unwrap());
    let (_, ir) = items
        .iter()
        .find(|(c, _)| c.is_some_and(|c| e.enabled(c)))
        .copied()
        .unwrap();
    assert!(
        e.pointer_event(PointerEvent::Moved(ir.x + 5, ir.y + 2))
            .redraw
    );
    assert_eq!(e.hover, Some(Hover::Row(ir)));
    e.menu = None;
    // Vorschau: Rahmen um das Element unter der Maus
    let k = e
        .model
        .as_ref()
        .unwrap()
        .tree
        .iter()
        .position(|t| t.name == "Play")
        .unwrap();
    e.select_entry(Some(k));
    let fi = e.current_form().unwrap();
    let (ox, oy) = e.preview_origin();
    let m = e.model.as_ref().unwrap();
    let f = m.forms[fi].form.as_ref().unwrap();
    let n = f
        .nodes()
        .iter()
        .position(|n| n.name.as_deref() == Some("Play"))
        .unwrap();
    let pr = f.nodes()[n].rect;
    let (px, py) = (pr.x + ox + pr.w / 2, pr.y + oy + pr.h / 2);
    assert_eq!(m.node_at(fi, px - ox, py - oy), Some(n));
    assert!(e.pointer_event(PointerEvent::Moved(px, py)).redraw);
    let want = Rect::new(pr.x + ox, pr.y + oy, pr.w, pr.h);
    assert_eq!(e.hover, Some(Hover::Element(want)));
    let s = e.draw(e.size).unwrap();
    let keep = e.hover.take();
    let without = e.draw(e.size).unwrap();
    e.hover = keep;
    // Rahmen 1 px um das Element (über dem Rahmen der Auswahl)
    let changed = (want.x..want.right())
        .filter(|&x| s.pixel(x, want.y - 1) != without.pixel(x, want.y - 1))
        .count();
    assert!(
        changed as i32 >= want.w - 2,
        "kein Rahmen um das Element ({changed})"
    );
    // weg aus dem Fenster: Rückmeldung weg
    assert!(e.pointer_event(PointerEvent::Left).redraw);
    assert_eq!(e.hover, None);
    assert!(!e.pointer_event(PointerEvent::Left).redraw);
}

#[test]
fn double_click_opens_texture_and_script_editor() {
    let mut e = editor();
    e.key_event(Some(Key::F4), None);
    assert_eq!(e.tab, Tab::Resources);
    let m = e.model.as_ref().unwrap();
    let v = e.visible_resources();
    let pos = |pred: &dyn Fn(usize) -> bool| v.iter().position(|&k| pred(k)).unwrap();
    let img = pos(&|k| m.skin.resources[k].kind == ResourceKind::Image);
    let script = pos(&|k| m.skin.resources[k].name == "Klick");
    // Bild: Doppelklick öffnet den Textur-Editor
    e.res_scroll = img;
    let (x, y) = row(&e, 0);
    e.pointer_event(PointerEvent::Pressed(x, y, PointerButton::Left));
    e.pointer_event(PointerEvent::Released(x, y, PointerButton::Left));
    assert!(e.pointer_event(PointerEvent::DoubleClicked(x, y)).redraw);
    assert!(e.tex.is_some(), "kein Textur-Editor");
    e.run(Cmd::EditTexture);
    assert!(e.tex.is_none());
    // Skript: Doppelklick öffnet den Skript-Editor
    e.res_scroll = script;
    let (x, y) = row(&e, 0);
    e.pointer_event(PointerEvent::DoubleClicked(x, y));
    assert!(e.script.is_some(), "kein Skript-Editor");
}

/// Messung (F6b, BUG-043; nur von Hand mit `--ignored --nocapture`): Zeit je Bild und je
/// Mausbewegung (mit und ohne Wechsel der Rückmeldung).
#[test]
#[ignore]
fn editor_frame_times() {
    let mut e = editor();
    let reps = 50u32;
    let t = std::time::Instant::now();
    for _ in 0..reps {
        e.draw(e.size);
    }
    let draw = t.elapsed() / reps;
    let (x, y) = row(&e, 1);
    let t = std::time::Instant::now();
    let mut redraws = 0;
    for k in 0..reps {
        if e.pointer_event(PointerEvent::Moved(x + (k % 7) as i32, y))
            .redraw
        {
            redraws += 1;
        }
    }
    let mv = t.elapsed() / reps;
    eprintln!("Messung Editor: Bild {draw:?}, Mausbewegung {mv:?} ({redraws} von {reps} zeichnen)");
}
