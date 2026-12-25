//! Kleines Meldungsfenster (X3, JamPlayer-Festlegung; Rückfrage 240): Text und Knöpfe wie
//! „Ja/Nein“ oder „OK“ im Stil der Einstellungen (Farben und Schrift der Skin-Gruppe `menu`
//! mit Kontrastregel). Dient der Nachfrage beim Löschen einer Playlist (X2) und dem
//! 30-Sekunden-Hinweis vor Ruhezustand/Herunterfahren (Schlaftimer). Seit X6 zeigt es auch
//! die Hinweise mit nur „OK“ (Über JamPlayer, Fehler beim Öffnen eines Skins, beim Import
//! und Export von Playlists, fehlende Dateiauswahl), die vorher `zenity`/`kdialog` zeigte
//! (Rückfrage 248/269).
//!
//! Eingabe wählt den Standardknopf, Escape schließt (wie „Abbrechen“), ←/→ wechseln den
//! Standardknopf. Dazu Zeichenhilfen, die auch der Dialog „Schlaftimer und Wecker“ nutzt.

use jam_render::window::{Key, KeyModifiers, PointerButton, PointerEvent};
use jam_render::{Rect, Surface};
use jam_skin_engine::menu::MenuLook;

use crate::infowin::{palette, Palette};
// Zeichenhilfen der Dialoge: gemeinsam mit dem Skin-Editor in jam-ui (Z2)
pub(crate) use jam_ui::{
    choice, draw_text, foot_button, foot_line, frame, measure, style, wrap, ARROW_W, FOOT_H, HEAD_H,
};

/// Schlüssel des Fensters (weitere Fenster).
pub const MSG_KEY: u64 = 12;
/// Größe des Fensters.
pub const MSG_SIZE: (u32, u32) = (420, 170);
/// Größte Höhe des Fensters (lange Hinweise).
pub const MSG_MAX_H: i32 = 480;
/// Abstand zum Hauptfenster beim ersten Öffnen.
pub const MSG_OFFSET: (i32, i32) = (80, 70);

// Maße (Pixel)
const FOOT_BTN: (i32, i32) = (110, 24);
const LINE_H: i32 = 18;

/// Ergebnis einer Bedienung.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MsgAction {
    None,
    Redraw,
    /// Fenster am Kopf verschieben
    Drag,
    /// Schließen ohne Knopf (Escape, Fensterverwaltung)
    Close,
    /// Knopf gewählt (Kennung)
    Button(String),
}

/// Zustand des Fensters.
pub struct MsgPane {
    pub look: MenuLook,
    pub palette: Palette,
    pub title: String,
    pub text: String,
    /// Knöpfe (Kennung, Beschriftung) von links nach rechts
    pub buttons: Vec<(String, String)>,
    /// Standardknopf (Eingabe, fett)
    pub default: usize,
    /// Lage (Bildschirm), soweit bekannt
    pub pos: Option<(i32, i32)>,
    pub generation: u64,
    /// D0c: Hover/gedrückt der Knöpfe
    pub ui: jam_ui::Interact,
    /// BUG-091: zuletzt berechnete Fenstergröße (Faktor in Prozent, Größe). Die Größe wird bei
    /// jedem Takt für die Fensterliste gebraucht; der Umbruch misst den ganzen Text.
    size_cache: std::cell::Cell<Option<(u16, (u32, u32))>>,
}

impl MsgPane {
    pub fn open(
        look: MenuLook,
        title: &str,
        text: &str,
        buttons: Vec<(String, String)>,
        default: usize,
    ) -> MsgPane {
        let (palette, look) = palette(&look);
        MsgPane {
            look,
            palette,
            title: title.to_owned(),
            text: text.to_owned(),
            default: default.min(buttons.len().saturating_sub(1)),
            buttons,
            pos: None,
            generation: 0,
            ui: jam_ui::Interact::default(),
            size_cache: std::cell::Cell::new(None),
        }
    }

    /// Neues Aussehen (Skinwechsel).
    pub fn set_look(&mut self, look: MenuLook) {
        let (p, l) = palette(&look);
        self.palette = p;
        self.look = l;
        self.size_cache.set(None);
        self.generation += 1;
    }

    /// Text ändern (z. B. Countdown); neu gezeichnet nur bei Änderung.
    pub fn set_text(&mut self, text: &str) -> bool {
        if self.text == text {
            return false;
        }
        self.text = text.to_owned();
        self.size_cache.set(None);
        self.generation += 1;
        true
    }

    /// Fenstergröße: Breite [`MSG_SIZE`], Höhe nach der Zahl der Textzeilen (mindestens
    /// [`MSG_SIZE`], höchstens [`MSG_MAX_H`]; X6, Hinweise wie „Über“ oder Fehler).
    /// Zwischengespeichert, bis sich Text, Aussehen oder Faktor ändern (BUG-091).
    pub fn size(&self) -> (u32, u32) {
        let pct = jam_render::ui_scale_pct();
        if let Some((p, size)) = self.size_cache.get() {
            if p == pct {
                return size;
            }
        }
        let st = style(&self.look, false);
        let n = wrap(&self.look, &st, &self.text, MSG_SIZE.0 as i32 - 24).len() as i32;
        let h = (HEAD_H + 12 + n * LINE_H + 12 + FOOT_H).clamp(MSG_SIZE.1 as i32, MSG_MAX_H);
        let size = (MSG_SIZE.0, h as u32);
        self.size_cache.set(Some((pct, size)));
        size
    }

    fn button_rects(&self, size: (u32, u32)) -> Vec<Rect> {
        let (w, h) = (size.0 as i32, size.1 as i32);
        let y = h - FOOT_H + (FOOT_H - FOOT_BTN.1) / 2;
        let n = self.buttons.len() as i32;
        (0..n)
            .map(|k| {
                let x = w - 12 - (n - k) * FOOT_BTN.0 - (n - k - 1) * 8;
                Rect::new(x, y, FOOT_BTN.0, FOOT_BTN.1)
            })
            .collect()
    }

    /// Knopf unter (`x`, `y`).
    pub fn hit(&self, x: i32, y: i32, size: (u32, u32)) -> Option<usize> {
        self.button_rects(size)
            .iter()
            .position(|r| r.contains(x, y))
    }

    /// Knopf `k` wählen.
    pub fn activate(&mut self, k: usize) -> MsgAction {
        self.generation += 1;
        match self.buttons.get(k) {
            Some((id, _)) => MsgAction::Button(id.clone()),
            None => MsgAction::None,
        }
    }

    /// Mausereignis (Koordinaten im Fenster).
    pub fn pointer(&mut self, ev: PointerEvent, size: (u32, u32)) -> MsgAction {
        // D0c: Hover und Drücken der Knöpfe
        let changed = self.ui.pointer(&ev);
        if changed {
            self.generation += 1;
        }
        match ev {
            PointerEvent::Pressed(x, y, PointerButton::Left) => match self.hit(x, y, size) {
                Some(k) => self.activate(k),
                None if y < HEAD_H => MsgAction::Drag,
                None => MsgAction::None,
            },
            _ if changed => MsgAction::Redraw,
            _ => MsgAction::None,
        }
    }

    /// Taste.
    pub fn key(&mut self, k: Option<Key>, _text: Option<&str>, _m: KeyModifiers) -> MsgAction {
        let n = self.buttons.len();
        match k {
            Some(Key::Escape) => MsgAction::Close,
            Some(Key::Enter) | Some(Key::Space) => self.activate(self.default),
            Some(Key::Left) if self.default > 0 => {
                self.default -= 1;
                self.generation += 1;
                MsgAction::Redraw
            }
            Some(Key::Right) | Some(Key::Tab) if n > 0 => {
                self.default = (self.default + 1) % n;
                self.generation += 1;
                MsgAction::Redraw
            }
            _ => MsgAction::None,
        }
    }

    /// Bild des Fensters.
    pub fn render(&self, size: (u32, u32)) -> Option<Surface> {
        let mut s = Surface::for_ui(size.0, size.1)?;
        self.ui.begin();
        let (w, h) = (size.0 as i32, size.1 as i32);
        frame(&mut s, &self.look, &self.palette, &self.title);
        let st = style(&self.look, false);
        let lines = wrap(&self.look, &st, &self.text, w - 24);
        for (k, l) in lines.iter().enumerate() {
            let y = HEAD_H + 12 + k as i32 * LINE_H;
            if y + LINE_H > h - FOOT_H {
                break;
            }
            draw_text(&mut s, &self.look, &st, l, Rect::new(12, y, w - 24, LINE_H));
        }
        foot_line(&mut s, &self.palette, size);
        for (k, r) in self.button_rects(size).into_iter().enumerate() {
            let label = &self.buttons[k].1;
            foot_button(
                &mut s,
                &self.look,
                &self.palette,
                r,
                label,
                k == self.default,
                // Tastaturfokus: der Standardknopf (Pfeile/Tab wechseln, Eingabe wählt)
                self.ui.state(r, true).focused(k == self.default),
            );
        }
        Some(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pane() -> MsgPane {
        MsgPane::open(
            MenuLook::fallback(Default::default()),
            "Playlist löschen",
            "„Rock“ mit 3 Einträgen löschen?",
            vec![
                ("yes".into(), "Löschen".into()),
                ("no".into(), "Abbrechen".into()),
            ],
            0,
        )
    }

    /// BUG-091: Die Größe (Umbruch des ganzen Texts) wird einmal berechnet und bis zur
    /// nächsten Änderung von Text, Aussehen oder Faktor wiederverwendet – die Fensterliste
    /// fragt sie bei jedem Takt mehrmals ab.
    #[test]
    fn size_cached_until_text_changes() {
        let mut p = pane();
        assert!(p.size_cache.get().is_none());
        let small = p.size();
        let pct = jam_render::ui_scale_pct();
        assert_eq!(p.size_cache.get(), Some((pct, small)));
        // Zwischenspeicher wird genutzt (hier absichtlich verfälscht)
        p.size_cache.set(Some((pct, (1, 2))));
        assert_eq!(p.size(), (1, 2));
        // neuer Text: neu berechnet, längerer Text → höher
        let long = ["Zeile mit etwas Text"; 12].join("\n");
        assert!(p.set_text(&long));
        let big = p.size();
        assert!(big.1 > small.1, "{small:?} {big:?}");
        // Aussehen: neu berechnet
        p.size_cache.set(Some((pct, (1, 2))));
        p.set_look(MenuLook::fallback(Default::default()));
        assert_eq!(p.size(), big);
        // anderer Faktor: neu berechnet
        p.size_cache.set(Some((pct.wrapping_add(1), (1, 2))));
        assert_eq!(p.size(), big);
    }

    #[test]
    fn buttons_keys_and_text() {
        let mut p = pane();
        let m = KeyModifiers::default();
        let rects = p.button_rects(MSG_SIZE);
        assert_eq!(rects.len(), 2);
        assert!(rects[0].right() < rects[1].x, "nebeneinander");
        assert_eq!(rects[1].right(), MSG_SIZE.0 as i32 - 12);
        let (x, y) = (rects[1].x + 5, rects[1].y + 5);
        assert_eq!(
            p.pointer(PointerEvent::Pressed(x, y, PointerButton::Left), MSG_SIZE),
            MsgAction::Button("no".into())
        );
        assert_eq!(
            p.pointer(PointerEvent::Pressed(50, 10, PointerButton::Left), MSG_SIZE),
            MsgAction::Drag
        );
        assert_eq!(
            p.key(Some(Key::Enter), None, m),
            MsgAction::Button("yes".into())
        );
        assert_eq!(p.key(Some(Key::Right), None, m), MsgAction::Redraw);
        assert_eq!(
            p.key(Some(Key::Enter), None, m),
            MsgAction::Button("no".into())
        );
        assert_eq!(p.key(Some(Key::Escape), None, m), MsgAction::Close);
        let g = p.generation;
        assert!(!p.set_text("„Rock“ mit 3 Einträgen löschen?"));
        assert!(p.set_text("anders"));
        assert!(p.generation > g);
        assert!(p.render(MSG_SIZE).is_some());
    }
}
