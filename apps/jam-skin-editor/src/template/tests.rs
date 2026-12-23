//! Tests der Vorlage „Neuer Skin“ (Z6): Engine lädt das Hauptformular samt Playlist, das
//! Ruhebild zeigt Titelleiste, Bedienfeld und Knöpfe, die Knöpfe lösen ihre Aktionen aus.

use super::*;
use jam_render::{Pargb, Surface};
use jam_skin_engine::reststate::ActionHandler;
use jam_skin_engine::{Form, MouseButton};
use std::sync::{Arc, Mutex};

#[derive(Debug, Default)]
struct Rec(Mutex<Vec<String>>);

impl ActionHandler for Rec {
    fn execute(&self, name: &str) -> bool {
        self.0.lock().unwrap().push(name.to_owned());
        true
    }
}

fn bgra(c: [u8; 4]) -> [u8; 4] {
    // Surface-Pixel sind vormultipliziertes BGRA; die Vorlage ist deckend
    Pargb::from_argb(0xFF00_0000 | u32::from(c[2]) << 16 | u32::from(c[1]) << 8 | u32::from(c[0])).0
}

#[test]
fn engine_loads_and_renders_main_form() {
    let s = skin();
    let bytes = jam_skin_format::write_acs5(&s, &[3u8; 16]).unwrap().data;
    let back = jam_skin_format::read_skin(&bytes).unwrap().skin;
    let mut f = Form::load(&back, "AIMPMainForm").unwrap();
    let size = f.initial_size();
    assert_eq!(size, (WIDTH as u32, (TITLE_H + PANEL_H + LIST_H) as u32));
    f.layout(size);
    let mut img = Surface::new(size.0, size.1).unwrap();
    f.render(&mut img);
    // Titelleiste (frei neben dem Titeltext), Bedienfeld, Knopf „Abspielen“ (Einzelbild 0)
    assert_eq!(img.pixel(215, 10), Some(bgra(TITLE_COLOR)));
    assert_eq!(img.pixel(120, TITLE_H + 26), Some(bgra(PANEL_COLOR)));
    let (_, _, bx) = BUTTONS[1];
    assert_eq!(
        img.pixel(bx + 3, TITLE_H + 4 + 3),
        Some(bgra(px(78, 84, 96)))
    );
    // Symbol (hell) in der Mitte des Knopfs
    assert_eq!(
        img.pixel(bx + BUTTON / 2, TITLE_H + 4 + BUTTON / 2),
        Some(bgra(px(235, 238, 242)))
    );
    // Playlist eingebettet, Elemente vorhanden
    for n in [
        "Titeltext",
        "Zeit",
        "Titelinfo",
        "Lautstaerke",
        "Schliessen",
    ] {
        assert!(f.find(n).is_some(), "{n}");
    }
    assert!(f.warnings().is_empty(), "{:?}", f.warnings());
}

#[test]
fn buttons_trigger_actions() {
    let s = skin();
    let mut f = Form::load(&s, "AIMPMainForm").unwrap();
    let size = f.initial_size();
    f.layout(size);
    let rec = Arc::new(Rec::default());
    f.set_action_handler(rec.clone());
    let mut want = Vec::new();
    for (_, action, x) in BUTTONS {
        let (cx, cy) = (x + BUTTON / 2, TITLE_H + 4 + BUTTON / 2);
        f.pointer_down(cx, cy, MouseButton::Left);
        f.pointer_up(cx, cy, MouseButton::Left);
        want.push(action.to_owned());
    }
    // Schließen rechts oben
    let (cx, cy) = (WIDTH - 12, 10);
    f.pointer_down(cx, cy, MouseButton::Left);
    f.pointer_up(cx, cy, MouseButton::Left);
    want.push("acMainExit".into());
    assert_eq!(*rec.0.lock().unwrap(), want);
    // freie Fläche der Titelleiste zieht das Fenster
    let r = f.pointer_down(250, 10, MouseButton::Left);
    assert!(r.window_drag_started);
    f.pointer_up(250, 10, MouseButton::Left);
}
