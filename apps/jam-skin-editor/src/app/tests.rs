//! Tests des Inspektors mit dem eigenen Testskin (`testskin.rs`, ACS5-Schreiber) und eigenen
//! ACS3/ACS4-Bytes (Builder aus den Tests von jam-skin-format).

use super::*;
use crate::testskin;
use jam_skin_engine::Form;
use jam_skin_format::migrate::migrate_skin;
use jam_skin_format::read_skin;

fn editor() -> Editor {
    let m = SkinModel::from_bytes(Path::new("test.acs5"), &testskin::acs5()).unwrap();
    let mut e = Editor::new();
    e.state_file = None;
    e.set_model(m);
    e.size = SIZE;
    e
}

fn labels(e: &Editor) -> Vec<String> {
    let m = e.model.as_ref().unwrap();
    e.visible_tree()
        .into_iter()
        .map(|k| {
            let t = &m.tree[k];
            if t.name.is_empty() {
                t.class.clone()
            } else {
                t.name.clone()
            }
        })
        .collect()
}

fn typ(e: &mut Editor, s: &str) {
    for c in s.chars() {
        e.key_event(None, Some(&c.to_string()));
    }
}

fn selected(e: &Editor) -> String {
    let m = e.model.as_ref().unwrap();
    m.tree[e.selected.unwrap()].name.clone()
}

/// Baum aller Formulare, Auf-/Zuklappen per Tastatur, Filter nach Name und Klasse.
#[test]
fn tree_keys_and_filter() {
    let mut e = editor();
    let m = e.model.as_ref().unwrap();
    let all: Vec<(&str, &str, usize)> = m
        .tree
        .iter()
        .map(|t| (t.name.as_str(), t.class.as_str(), t.depth))
        .collect();
    assert_eq!(
        all,
        [
            ("AIMPMainForm", "Form", 0),
            ("Main", "LayoutContainer", 1),
            ("Play", "Button", 2),
            ("Box", "Panel", 2),
            ("Inner", "Button", 3),
            ("Bar", "ScrollBar", 2),
            ("SecondForm", "Form", 0),
            ("Other", "LayoutContainer", 1),
        ]
    );
    // erstes Formular aufgeklappt
    assert_eq!(labels(&e), ["AIMPMainForm", "Main", "SecondForm"]);
    assert_eq!(selected(&e), "AIMPMainForm");
    // ↓ → Main, → klappt auf, → geht zum ersten Kind
    e.key_event(Some(Key::Down), None);
    assert_eq!(selected(&e), "Main");
    e.key_event(Some(Key::Right), None);
    assert_eq!(
        labels(&e),
        ["AIMPMainForm", "Main", "Play", "Box", "Bar", "SecondForm"]
    );
    e.key_event(Some(Key::Right), None);
    assert_eq!(selected(&e), "Play");
    // ← geht zum Elternteil, ← klappt zu
    e.key_event(Some(Key::Left), None);
    assert_eq!(selected(&e), "Main");
    e.key_event(Some(Key::Left), None);
    assert_eq!(labels(&e), ["AIMPMainForm", "Main", "SecondForm"]);
    // Ende, Pos1
    e.key_event(Some(Key::End), None);
    assert_eq!(selected(&e), "SecondForm");
    e.key_event(Some(Key::Home), None);
    assert_eq!(selected(&e), "AIMPMainForm");
    // Filter nach Name: Treffer mit Vorfahren, Auswahl auf den Treffer
    typ(&mut e, "inn");
    assert_eq!(e.tree_filter, "inn");
    assert_eq!(labels(&e), ["AIMPMainForm", "Main", "Box", "Inner"]);
    assert_eq!(selected(&e), "Inner");
    // Filter nach Klasse (ohne Groß-/Kleinschreibung)
    e.key_event(Some(Key::Escape), None);
    typ(&mut e, "BUTTON");
    assert_eq!(labels(&e), ["AIMPMainForm", "Main", "Play", "Box", "Inner"]);
    // Rücktaste
    e.key_event(Some(Key::Backspace), None);
    assert_eq!(e.tree_filter, "BUTTO");
    // kein Treffer
    e.key_event(Some(Key::Escape), None);
    typ(&mut e, "zzz");
    assert!(labels(&e).is_empty());
    e.key_event(Some(Key::Escape), None);
    assert_eq!(e.tree_filter, "");
    // Klick auf das Dreieck klappt auf
    let a = Areas::of(SIZE);
    let k = e
        .visible_tree()
        .iter()
        .position(|&k| e.model.as_ref().unwrap().tree[k].name == "Main")
        .unwrap();
    let y = a.list.y + 1 + k as i32 * ROW_H + 5;
    let x = a.list.x + 5 + INDENT + 3;
    e.pointer_event(PointerEvent::Pressed(x, y, PointerButton::Left));
    assert!(labels(&e).contains(&"Play".to_owned()));
}

fn prop_line<'a>(state: &'a str, name: &str) -> &'a str {
    state
        .lines()
        .find(|l| l.starts_with(&format!("prop={name}|")))
        .unwrap_or_else(|| panic!("{name} fehlt:\n{state}"))
}

/// Inspektor: Werte, Typen, Vorgaben aus der Spec, Abweichungen, OCR-Kennzeichen, Gruppen.
#[test]
fn inspector_values_and_defaults() {
    let mut e = editor();
    typ(&mut e, "play");
    assert_eq!(selected(&e), "Play");
    let s = e.state_text();
    assert!(s.contains("title=Play — Button (TASEButton)"), "{s}");
    assert_eq!(
        prop_line(&s, "FramesPerState"),
        "prop=FramesPerState|Zahl|3|4|abweichend"
    );
    assert_eq!(prop_line(&s, "Caption"), "prop=Caption|Text|-|(leer)|");
    assert_eq!(
        prop_line(&s, "Hint"),
        "prop=Hint|Text|Spielen|(leer)|abweichend"
    );
    assert!(prop_line(&s, "AutoSize").contains("[OCR?]"));
    assert_eq!(
        prop_line(&s, "OnClick"),
        "prop=OnClick|Ereignis|Klick|unbekannt|"
    );
    assert!(prop_line(&s, "-> Action").contains("acPlayerPlayPause.Action"));
    for g in [
        "title=TASEButton",
        "title=Gemeinsam: Steuerelemente",
        "title=Ereignisse",
    ] {
        assert!(s.contains(g), "{g}\n{s}");
    }
    assert!(s.contains("text=Lage im Ruhebild|10, 10 · 20 × 20"), "{s}");
    // Panel: Farbe als Hex, Vorgabe aus der Spec
    e.key_event(Some(Key::Escape), None);
    typ(&mut e, "box");
    let s = e.state_text();
    assert!(
        prop_line(&s, "Color").starts_with("prop=Color|Farbe|FF204080|"),
        "{s}"
    );
    // senkrechte Bildlaufleiste: Abschnitt mit oVertical
    e.key_event(Some(Key::Escape), None);
    typ(&mut e, "bar");
    let s = e.state_text();
    assert_eq!(
        prop_line(&s, "Orientation"),
        "prop=Orientation|Aufzählung|oVertical|oVertical|"
    );
    // Formular: Größen
    e.key_event(Some(Key::Escape), None);
    e.key_event(Some(Key::Home), None);
    let s = e.state_text();
    assert!(s.contains("title=Formular AIMPMainForm"), "{s}");
    assert!(s.contains("text=Anfangsgröße|160 × 90"), "{s}");
    // Container: Klasse LayoutContainer aus der Spec, Texture gesetzt
    typ(&mut e, "layoutc");
    assert_eq!(selected(&e), "Main");
    let s = e.state_text();
    assert!(s.contains("(TASELayoutContainer)"), "{s}");
    assert!(prop_line(&s, "Texture").starts_with("prop=Texture|Bild|Bg|No Image|"));
}

/// Ressourcen: Liste mit Filter, Rückverweise aus Formularen und Schema, ungenutzte Bilder.
#[test]
fn resources_and_back_references() {
    let mut e = editor();
    let m = e.model.as_ref().unwrap();
    let uses = |name: &str| -> Vec<String> {
        m.resources
            .iter()
            .find(|r| r.name == name)
            .unwrap()
            .uses
            .iter()
            .map(|u| u.label("Schema"))
            .collect()
    };
    assert_eq!(uses("Bg"), ["AIMPMainForm › Main › Texture"]);
    assert_eq!(
        uses("Btn"),
        [
            "AIMPMainForm › Play › Skin",
            "AIMPMainForm › Inner › Skin",
            "AIMPMainForm › Bar › Skin"
        ]
    );
    assert_eq!(
        uses("Bg2"),
        ["Schema › misc.Logo", "SecondForm › Other › Texture"]
    );
    assert!(uses("Unused").is_empty());
    assert_eq!(uses("Klick"), ["AIMPMainForm › Play › OnClick"]);
    // keine Layouts in der Liste
    assert!(m
        .resources
        .iter()
        .all(|r| r.kind != jam_skin_format::ResourceKind::Layout));
    // Tab wechselt, Filter auf Ressourcen
    e.key_event(Some(Key::F4), None);
    assert_eq!(e.tab, Tab::Resources);
    typ(&mut e, "bg");
    let names: Vec<String> = e
        .visible_resources()
        .into_iter()
        .map(|k| e.model.as_ref().unwrap().resources[k].name.clone())
        .collect();
    assert_eq!(names, ["Bg", "Bg2"]);
    e.key_event(Some(Key::Down), None);
    let s = e.state_text();
    assert!(s.contains("resource=Bg2"), "{s}");
    assert!(s.contains("title=Wird verwendet von (2)"), "{s}");
    // Z3: Rückverweise auf Elemente sind Sprünge
    assert!(s.contains("link=|SecondForm › Other › Texture"), "{s}");
    assert!(s.contains("text=Bild|80 × 40"), "{s}");
    // Vorschau des Bildes zeichnet ohne Fehler
    assert!(e.draw(SIZE).is_some());
}

/// Ruhebild wie `skin-render` (unabhängig berechnet).
fn rest_image(file: &[u8], form: &str) -> Surface {
    let skin = migrate_skin(&read_skin(file).unwrap().skin).unwrap().skin;
    let mut f = Form::load(&skin, form).unwrap();
    let size = f.initial_size();
    f.layout(size);
    let mut s = Surface::new(size.0, size.1).unwrap();
    f.render(&mut s);
    s
}

/// Bildvergleich: Vorschau = Ruhebild der Engine (pixelgleich), im Fenster auf dem
/// Schachbrett; Klick in die Vorschau wählt das Element, Rahmen darum.
#[test]
fn preview_matches_rest_image_and_click_selects() {
    let mut e = editor();
    let file = testskin::acs5();
    for (k, name) in ["AIMPMainForm", "SecondForm"].iter().enumerate() {
        let want = rest_image(&file, name);
        let got = e.model.as_ref().unwrap().forms[k].preview.as_ref().unwrap();
        assert_eq!((got.width(), got.height()), (want.width(), want.height()));
        assert!(got.data() == want.data(), "{name}: Vorschau weicht ab");
    }
    let want = rest_image(&file, "AIMPMainForm");
    assert_eq!((want.width(), want.height()), testskin::MAIN_SIZE);
    // im Fenster: Ruhebild über dem Schachbrett, ohne Rahmen (Formular gewählt)
    let win = e.draw(SIZE).unwrap();
    let (ox, oy) = e.preview_origin();
    let mut expect = Surface::new(want.width(), want.height()).unwrap();
    let eb = expect.bounds();
    ui::fill_checker(&mut expect, eb, (0, 0));
    ui::blit(&mut expect, &want, (0, 0), eb);
    let mut diff = 0;
    for y in 0..want.height() as i32 {
        for x in 0..want.width() as i32 {
            if win.pixel(ox + x, oy + y) != expect.pixel(x, y) {
                diff += 1;
            }
        }
    }
    assert_eq!(diff, 0, "Pixel im Fenster weichen ab");
    // Klick auf `Inner` (im Panel) wählt es im Baum, Vorfahren aufgeklappt
    let (bx, by, _, _) = testskin::BOX;
    let (ix, iy, _, _) = testskin::INNER;
    let (px, py) = (ox + bx + ix + 3, oy + by + iy + 3);
    e.pointer_event(PointerEvent::Pressed(px, py, PointerButton::Left));
    assert_eq!(selected(&e), "Inner");
    assert!(labels(&e).contains(&"Inner".to_owned()));
    let r = e.selected_rect().unwrap();
    assert_eq!((r.x, r.y, r.w, r.h), (bx + ix, by + iy, 10, 10));
    // Rahmen außen um das Element, Inneres unverändert (außer den Griffen, Z6)
    let win = e.draw(SIZE).unwrap();
    let frame = jam_render::Pargb::from_argb(e.palette.frame).0;
    // Griff links oben: weiß mit Rand in Rahmenfarbe
    assert_eq!(win.pixel(ox + r.x, oy + r.y), Some([255; 4]));
    assert_eq!(win.pixel(ox + r.x - 3, oy + r.y), Some(frame));
    assert_eq!(
        win.pixel(ox + r.x + 5, oy + r.y + 5),
        expect.pixel(r.x + 5, r.y + 5)
    );
    // Klick auf freie Fläche des Containers wählt den Container
    e.pointer_event(PointerEvent::Pressed(
        ox + 140,
        oy + 80,
        PointerButton::Left,
    ));
    assert_eq!(selected(&e), "Main");
    // umgekehrt: Auswahl im Baum setzt den Rahmen
    typ(&mut e, "play");
    let r = e.selected_rect().unwrap();
    assert_eq!((r.x, r.y), (testskin::PLAY.0, testskin::PLAY.1));
    // anderes Formular in der Vorschau
    e.key_event(Some(Key::Escape), None);
    e.key_event(Some(Key::End), None);
    assert_eq!(e.current_form(), Some(1));
}

/// ACS4 und ACS3 (Variante B) öffnen über die Umwandlung; Stufe 1 und kaputte Dateien melden
/// einen Fehler.
#[test]
fn opens_acs4_acs3_and_reports_errors() {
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
    for v in [Variant::Acs4, Variant::B] {
        let file = acs3_file(v, 5, Some(&info), arc.len() as u32, &zlib(&arc));
        let m = SkinModel::from_bytes(Path::new("probe"), &file)
            .unwrap_or_else(|e| panic!("{v:?}: {e}"));
        let names: Vec<&str> = m.tree.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["AIMPMainForm", "M", "B"], "{v:?}");
        assert!(m.forms[0].preview.is_some());
    }
    let e = SkinModel::from_bytes(Path::new("kaputt.acs5"), b"ACS5 kaputt")
        .err()
        .unwrap();
    assert!(e.starts_with("kaputt.acs5:"), "{e}");
    let e = SkinModel::from_bytes(Path::new("x.txt"), b"hallo")
        .err()
        .unwrap();
    assert!(e.contains("Signatur"), "{e}");
    // Editor zeigt den Fehler
    let mut ed = Editor::new();
    ed.open(Path::new("/nicht/vorhanden.acs5"));
    assert!(ed
        .message
        .as_deref()
        .is_some_and(|m| m.contains("vorhanden.acs5")));
    assert!(ed.draw(SIZE).is_some());
}

/// Fensterflächen passen auch in die Mindestgröße; Kopfzeile zieht, Schließen schließt.
#[test]
fn areas_head_and_close() {
    for size in [SIZE, MIN_SIZE] {
        let a = Areas::of(size);
        assert!(a.preview.w > 0 && a.preview.h > 0, "{size:?}");
        assert!(a.list.h > ROW_H * 5);
        assert!(a.right.x >= a.preview.right());
    }
    let mut e = editor();
    let a = Areas::of(SIZE);
    assert!(
        e.pointer_event(PointerEvent::Pressed(200, 5, PointerButton::Left))
            .start_drag
    );
    assert!(
        e.pointer_event(PointerEvent::Pressed(a.close.x + 5, 5, PointerButton::Left))
            .close
    );
    e.mods.ctrl = true;
    assert!(e.key_event(Some(Key::Char('q')), None).close);
    assert!(e.edge_hit(None, 500, 300).is_none());
    assert!(e
        .edge_hit(None, SIZE.0 as i32 - 1, SIZE.1 as i32 - 1)
        .is_some());
}

/// BUG-081: Die Schreibmarke steht auch im leeren Filterfeld (vor dem Hinweis).
#[test]
fn filter_caret_when_empty() {
    let mut e = editor();
    e.focus = Focus::List;
    let a = Areas::of(SIZE);
    let caret = |e: &Editor| {
        let s = e.draw(SIZE).unwrap().flattened();
        let x = a.filter.x + 5;
        let want = e.palette.fg;
        let px = [want as u8, (want >> 8) as u8, (want >> 16) as u8, 255];
        s.pixel(x, a.filter.y + a.filter.h / 2) == Some(px)
    };
    assert!(e.tree_filter.is_empty());
    assert!(caret(&e), "Schreibmarke im leeren Feld");
    e.focus = Focus::Inspector;
    assert!(!caret(&e), "ohne Fokus keine Schreibmarke");
}

/// BUG-081: Linke Liste mit Bildlaufleiste (Klick neben den Schieber blättert, Schieber
/// ziehen), rechte Spalte über die Trennlinie verstellbar und begrenzt.
#[test]
fn list_scrollbar_and_splitter() {
    let mut e = editor();
    // alles sichtbar: keine Leiste
    assert!(e.list_bar().is_none());
    let size = (1100, 200);
    e.size = size;
    e.key_event(Some(Key::Down), None);
    e.key_event(Some(Key::Right), None);
    let len = e.list_len();
    let rows = e.list_rows();
    assert!(len > rows, "{len} > {rows}");
    e.tree_scroll = 0;
    let (track, thumb) = e.list_bar().expect("Leiste");
    let a = e.areas();
    assert_eq!(track.right(), a.list.right() - 1);
    assert_eq!(thumb.y, track.y);
    assert_eq!(e.list_row_w(), a.list.w - 2 - BAR_W - 1);
    // Klick unter den Schieber: eine Seite weiter (begrenzt)
    let (bx, by) = (track.x + 2, track.bottom() - 1);
    e.pointer_event(PointerEvent::Pressed(bx, by, PointerButton::Left));
    e.pointer_event(PointerEvent::Released(bx, by, PointerButton::Left));
    assert_eq!(e.tree_scroll, rows.min(len - rows));
    // Schieber ganz nach oben bzw. unten ziehen
    let (_, th) = e.list_bar().unwrap();
    e.pointer_event(PointerEvent::Pressed(
        th.x + 2,
        th.y + 2,
        PointerButton::Left,
    ));
    e.pointer_event(PointerEvent::Moved(th.x + 2, track.y - 50));
    assert_eq!(e.tree_scroll, 0);
    e.pointer_event(PointerEvent::Moved(th.x + 2, track.bottom() + 50));
    assert_eq!(e.tree_scroll, len - rows);
    e.pointer_event(PointerEvent::Released(th.x + 2, 0, PointerButton::Left));
    assert!(e.bar_drag.is_none());
    assert!(e.draw(size).is_some());
    // Trennlinie: nach links ziehen verbreitert die rechte Spalte
    e.size = SIZE;
    let a = e.areas();
    assert_eq!(a.right.w, RIGHT_W);
    let (sx, sy) = (a.splitter.x + 3, a.splitter.y + 40);
    assert_eq!(e.hover_at(sx, sy), Some(Hover::Button(a.splitter)));
    e.pointer_event(PointerEvent::Pressed(sx, sy, PointerButton::Left));
    e.pointer_event(PointerEvent::Moved(sx - 100, sy));
    assert_eq!(e.areas().right.w, RIGHT_W + 100);
    assert_eq!(e.areas().preview.right() + 6, e.areas().right.x);
    // Grenzen: Vorschau behält PREVIEW_MIN, Spalte mindestens RIGHT_MIN
    e.pointer_event(PointerEvent::Moved(-2000, sy));
    assert_eq!(e.areas().preview.w, PREVIEW_MIN);
    e.pointer_event(PointerEvent::Moved(5000, sy));
    assert_eq!(e.areas().right.w, RIGHT_MIN);
    e.pointer_event(PointerEvent::Released(5000, sy, PointerButton::Left));
    assert_eq!(e.right_w, RIGHT_MIN);
    // weitere Bewegung ohne Ziehen ändert nichts
    e.pointer_event(PointerEvent::Moved(sx, sy));
    assert_eq!(e.right_w, RIGHT_MIN);
    assert!(e.draw(SIZE).is_some());
}
