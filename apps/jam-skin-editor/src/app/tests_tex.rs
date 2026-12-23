//! Tests des Textur-Editors im Fenster (Z4): Öffnen, Ränder per Editor und durch Ziehen,
//! Vorschau im Fenster = Zeichenroutine der Engine, Rückgängig, Einzelbilder, Zoom, Animation,
//! Pipette und Bereich, DPI-Varianten. Nur eigene, im Test erzeugte Daten.

use super::*;
use crate::res::testdata as td;
use crate::testskin;

fn editor() -> Editor {
    let m = SkinModel::from_bytes(Path::new("test.acs5"), &testskin::acs5()).unwrap();
    let mut e = Editor::new();
    e.state_file = None;
    e.set_model(m);
    e.size = SIZE;
    e
}

fn key(e: &mut Editor, k: Key) {
    e.key_event(Some(k), None);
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

fn alt(e: &mut Editor, k: Key) {
    e.mods = KeyModifiers {
        ctrl: false,
        shift: false,
        alt: true,
    };
    e.key_event(Some(k), None);
    e.mods = KeyModifiers::default();
}

/// Eigener Ordner je Aufruf (Tests laufen parallel und schreiben gleiche Dateinamen).
fn tmp(name: &str) -> PathBuf {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static N: AtomicUsize = AtomicUsize::new(0);
    let k = N.fetch_add(1, Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("jam-skin-editor-z4-{}-{k}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d.join(name)
}

/// Editor mit importiertem Musterbild (36×12, mit Alpha), Textur-Editor offen.
fn with_pattern() -> Editor {
    let mut e = editor();
    let p = tmp("muster.png");
    std::fs::write(&p, td::png(36, 12, &td::pattern(36, 12, true))).unwrap();
    e.import_files(std::slice::from_ref(&p));
    assert!(e.state_text().contains("resource=muster"));
    key(&mut e, Key::Enter);
    assert!(e.tex.is_some());
    e
}

fn image(e: &Editor) -> jam_skin_format::image::SkinImage {
    let m = e.model.as_ref().unwrap();
    let i = m
        .skin
        .resources
        .iter()
        .position(|r| r.name == "muster")
        .unwrap();
    crate::tex::image_at(&m.skin, i).unwrap()
}

/// Feld des offenen Editors ersetzen.
fn set_field(e: &mut Editor, k: usize, v: &str) {
    while e.editor.as_ref().unwrap().focus != k {
        key(e, Key::Tab);
    }
    let n = e.editor.as_ref().unwrap().fields[k].chars().count();
    for _ in 0..n {
        key(e, Key::Backspace);
    }
    typ(e, v);
}

/// Zeile `row` im Inspektor bearbeiten (Tab, Zeile, Enter).
fn edit_row(e: &mut Editor, row: &str) {
    if e.focus == Focus::List {
        key(e, Key::Tab);
    }
    e.insp_sel = Some(row.into());
    key(e, Key::Enter);
    assert_eq!(e.focus, Focus::Edit, "{row}");
}

/// Vorschau in Zielgröße aus dem Fensterbild (Lage aus dem Zustand).
fn window_preview(e: &Editor) -> (Vec<Option<[u8; 4]>>, u32, u32) {
    let s = e.state_text();
    let l = s
        .lines()
        .find_map(|l| l.strip_prefix("texpreview="))
        .unwrap();
    let v: Vec<i32> = l.split('|').map(|x| x.parse().unwrap()).collect();
    let win = e.draw(SIZE).unwrap();
    let mut out = Vec::new();
    for y in 0..v[3] {
        for x in 0..v[2] {
            out.push(win.pixel(v[0] + x, v[1] + y));
        }
    }
    (out, v[2] as u32, v[3] as u32)
}

fn engine_preview(img: &jam_skin_format::image::SkinImage, w: u32, h: u32) -> Vec<Option<[u8; 4]>> {
    let s = crate::tex::render(img, 0, w, h, true).unwrap();
    (0..h as i32)
        .flat_map(|y| (0..w as i32).map(move |x| (x, y)))
        .map(|(x, y)| s.pixel(x, y))
        .collect()
}

/// Öffnen, Ränder im Editor ändern (ein Schritt), Vorschau = Engine, Rückgängig, Schließen.
#[test]
fn margins_by_editor_preview_and_undo() {
    let mut e = with_pattern();
    let s = e.state_text();
    assert!(
        s.contains("tex=muster|zoom=4|frame=0|dpi=96|playing=false"),
        "{s}"
    );
    assert!(s.contains("prop=Margins|Liste|0,0,0,0|0,0,0,0|"), "{s}");
    assert!(s.contains("title=Textur muster (96 dpi)"), "{s}");
    let (before, w, h) = window_preview(&e);
    assert_eq!(before, engine_preview(&image(&e), w, h));
    // Ränder 5,3,6,2 über den Editor; jede Eingabe sofort, zusammen ein Schritt
    edit_row(&mut e, "Margins");
    set_field(&mut e, 0, "5");
    set_field(&mut e, 1, "3");
    set_field(&mut e, 2, "6");
    set_field(&mut e, 3, "2");
    key(&mut e, Key::Enter);
    let img = image(&e);
    assert_eq!(
        crate::tex::TexSettings::of(&img).margins,
        jam_skin_format::image::Margins {
            left: 5,
            top: 3,
            right: 6,
            bottom: 2
        }
    );
    let s = e.state_text();
    assert!(s.contains("undo=Textur: Margins ändern"), "{s}");
    assert!(s.contains("prop=Margins|Liste|5,3,6,2|"), "{s}");
    let (after, w2, h2) = window_preview(&e);
    assert_eq!((w2, h2), (w, h));
    assert_eq!(after, engine_preview(&img, w, h));
    assert_ne!(after, before);
    // zu große Ränder: abgelehnt mit Begründung
    edit_row(&mut e, "Margins");
    set_field(&mut e, 0, "40");
    assert!(e
        .editor
        .as_ref()
        .unwrap()
        .error
        .as_deref()
        .unwrap()
        .contains("links + rechts"));
    key(&mut e, Key::Escape);
    // ein Schritt zurück: wie vorher
    ctrl(&mut e, 'z');
    assert_eq!(window_preview(&e).0, before);
    ctrl(&mut e, 'y');
    assert_eq!(window_preview(&e).0, after);
    // Ressourcen-Inspektor zeigt die Einstellung auch ohne Textur-Editor
    e.focus = Focus::List;
    key(&mut e, Key::Escape);
    assert!(e.tex.is_none());
    assert!(e.state_text().contains("text=Margins|5,3,6,2"));
}

/// Einzelbilder (Anzahl gilt sofort, Vorschau je Einzelbild), Zoom, Animation.
#[test]
fn frames_zoom_and_animation() {
    let mut e = with_pattern();
    edit_row(&mut e, "Frames.Count");
    set_field(&mut e, 0, "3");
    key(&mut e, Key::Enter);
    assert_eq!(image(&e).frame_count(), 3);
    assert_eq!(e.tex_rects().frames.len(), 3);
    e.focus = Focus::List;
    alt(&mut e, Key::Right);
    alt(&mut e, Key::Right);
    assert!(e.state_text().contains("frame=2"));
    alt(&mut e, Key::Right);
    assert!(e.state_text().contains("frame=0"));
    // Klick auf die Kachel von Einzelbild 1
    let b = e.tex_rects().frames[1].1;
    e.pointer_event(PointerEvent::Pressed(b.x + 2, b.y + 2, PointerButton::Left));
    assert!(e.state_text().contains("frame=1"));
    // Zoom 4 → 8 → 16 (Grenze) → 8; Knöpfe
    ctrl(&mut e, '+');
    ctrl(&mut e, '+');
    ctrl(&mut e, '+');
    assert!(e.state_text().contains("zoom=16"));
    ctrl(&mut e, '-');
    assert!(e.state_text().contains("zoom=8"));
    let r = e.tex_rects();
    for _ in 0..5 {
        e.pointer_event(PointerEvent::Pressed(
            r.zoom_out.x + 2,
            r.zoom_out.y + 2,
            PointerButton::Left,
        ));
    }
    assert!(e.state_text().contains("zoom=1"));
    // Animation: Vorgabe 100 ms, Bildwechsel je Takt
    ctrl(&mut e, 'p');
    assert!(e.state_text().contains("playing=true"));
    assert_eq!(e.tick_interval(), Some(Duration::from_millis(100)));
    let a0 = e.tex.as_ref().unwrap().anim;
    assert!(e.tick());
    assert_eq!(e.tex.as_ref().unwrap().anim, (a0 + 1) % 3);
    assert!(e
        .state_text()
        .contains("text=Animation|alle 100 ms (Vorgabe; kein Animator nutzt das Bild)"));
    assert!(e.draw(SIZE).is_some());
    ctrl(&mut e, 'p');
    assert_eq!(e.tick_interval(), None);
    // Ein Einzelbild: keine Animation
    edit_row(&mut e, "Frames.Count");
    set_field(&mut e, 0, "1");
    key(&mut e, Key::Enter);
    e.focus = Focus::List;
    ctrl(&mut e, 'p');
    assert!(e.state_text().contains("playing=false"));
}

/// Randlinie ziehen (ein Schritt), Pipette und Bereich.
#[test]
fn drag_margin_pipette_and_area() {
    let mut e = with_pattern();
    let r = e.tex_rects();
    let s = e.state_text();
    let o: Vec<i32> = s
        .lines()
        .find_map(|l| l.strip_prefix("texorigin="))
        .unwrap()
        .split('|')
        .map(|x| x.parse().unwrap())
        .collect();
    let (ox, oy, z) = (o[0], o[1], 4);
    assert!(r.view.contains(ox, oy));
    // linke Randlinie liegt bei 0; auf 7 ziehen (über 3,5 hinweg)
    e.pointer_event(PointerEvent::Pressed(ox, oy + 20, PointerButton::Left));
    assert!(matches!(
        e.tex.as_ref().unwrap().drag,
        Some(texedit::TexDrag::Margin(0))
    ));
    e.pointer_event(PointerEvent::Moved(ox + 3 * z, oy + 20));
    e.pointer_event(PointerEvent::Moved(ox + 7 * z, oy + 20));
    e.pointer_event(PointerEvent::Released(
        ox + 7 * z,
        oy + 20,
        PointerButton::Left,
    ));
    assert_eq!(image(&e).margins().left, 7);
    assert!(e.state_text().contains("undo=Textur: Margins ändern"));
    ctrl(&mut e, 'z');
    assert_eq!(image(&e).margins().left, 0);
    assert!(e.state_text().contains("redo=Textur: Margins ändern"));
    ctrl(&mut e, 'y');
    // Pipette: Pixel (10, 4); Farbe wie im Bild (ARGB)
    let (px, py) = (10, 4);
    e.pointer_event(PointerEvent::Pressed(
        ox + px * z + 1,
        oy + py * z + 1,
        PointerButton::Left,
    ));
    e.pointer_event(PointerEvent::Released(
        ox + px * z + 1,
        oy + py * z + 1,
        PointerButton::Left,
    ));
    let c = crate::tex::pixel_argb(&image(&e), px as u32, py as u32).unwrap();
    let s = e.state_text();
    assert!(
        s.contains(&format!("text=Pipette|{px}, {py} · #{c:08X}")),
        "{s}"
    );
    // Bereich von (12, 2) bis (20, 9): 9 × 8
    e.pointer_event(PointerEvent::Pressed(
        ox + 12 * z + 1,
        oy + 2 * z + 1,
        PointerButton::Left,
    ));
    e.pointer_event(PointerEvent::Moved(ox + 20 * z + 1, oy + 9 * z + 1));
    e.pointer_event(PointerEvent::Released(
        ox + 20 * z + 1,
        oy + 9 * z + 1,
        PointerButton::Left,
    ));
    assert!(e.state_text().contains("text=Bereich|12, 2 · 9 × 8"));
    // Ziehen erzeugt keinen Schritt
    assert!(e.state_text().contains("undo=Textur: Margins ändern"));
    assert!(e.draw(SIZE).is_some());
}

/// DPI-Varianten: fehlende gemeldet, Import (ein Schritt), Umschalten, Vorschau je Variante,
/// Rückgängig.
#[test]
fn dpi_variants() {
    let mut e = with_pattern();
    let s = e.state_text();
    assert!(s.contains("text=144 dpi|muster-144 – fehlt"), "{s}");
    let m = e.model.as_ref().unwrap();
    let i = m
        .skin
        .resources
        .iter()
        .position(|r| r.name == "muster")
        .unwrap();
    let p = tmp("muster-144.png");
    std::fs::write(&p, td::png(54, 18, &td::pattern(54, 18, false))).unwrap();
    e.import_variant_file(i, 144, &p);
    let s = e.state_text();
    assert!(s.contains("tex=muster-144|zoom=4|frame=0|dpi=144"), "{s}");
    assert!(s.contains("resource=muster-144"), "{s}");
    assert!(
        s.contains("undo=DPI-Variante muster-144 importieren"),
        "{s}"
    );
    assert!(s.contains("text=144 dpi|muster-144 – angezeigt"), "{s}");
    assert!(s.contains("text=96 dpi|muster – vorhanden"), "{s}");
    // Vorschau der Variante: Zielgröße in deren Pixeln (Vorgabe 3 × 2 Einzelbilder)
    let (_, w, h) = window_preview(&e);
    assert_eq!((w, h), (54 * 3, 36));
    // Umschalten über die DPI-Taste
    let b = e.tex_rects().dpi[0].1;
    e.pointer_event(PointerEvent::Pressed(b.x + 2, b.y + 2, PointerButton::Left));
    assert!(e.state_text().contains("tex=muster|"));
    assert!(e.draw(SIZE).is_some());
    // Rückgängig entfernt Variante und Bildsatz
    ctrl(&mut e, 'z');
    let names: Vec<String> = e
        .model
        .as_ref()
        .unwrap()
        .skin
        .resources
        .iter()
        .map(|r| r.name.clone())
        .collect();
    assert!(!names.iter().any(|n| n == "muster-144"));
    assert_eq!(names.iter().filter(|n| *n == "muster").count(), 1);
}
