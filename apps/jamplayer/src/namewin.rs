//! Dialog „Playlist umbenennen“ (X2, JamPlayer-Festlegung): kleines eigenes Fenster im Stil
//! der Einstellungen (Farben und Schrift der Skin-Gruppe `menu` mit Kontrastregel).
//!
//! Ein Textfeld mit dem bisherigen Namen (ganz markiert), darunter „Umbenennen“ und
//! „Abbrechen“. Eingabe übernimmt, Escape bricht ab; ein leerer Name wird abgelehnt.

use jam_render::window::{Key, KeyModifiers, PointerButton, PointerEvent};
use jam_render::{Pargb, Rect, Surface};
use jam_skin_engine::menu::MenuLook;
use jam_skin_engine::text::{self, HAlign, TextStyle, VAlign};

use crate::i18n::tr;
use crate::infowin::{blit_fit, button, field_box, outline, palette, Palette};
use crate::textedit::TextEdit;

/// Schlüssel des Fensters (weitere Fenster).
pub const NAME_KEY: u64 = 11;
/// Größe des Fensters.
pub const NAME_SIZE: (u32, u32) = (380, 150);
/// Abstand zum Hauptfenster beim ersten Öffnen.
pub const NAME_OFFSET: (i32, i32) = (90, 60);

// Maße (Pixel)
const HEAD_H: i32 = 40;
const FIELD_Y: i32 = 58;
const FIELD_H: i32 = 22;
const LABEL_X: i32 = 12;
const CTRL_X: i32 = 80;
const FOOT_H: i32 = 38;
const FOOT_BTN: (i32, i32) = (110, 24);

/// Getroffene Stelle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Field,
    Ok,
    Cancel,
}

/// Ergebnis einer Bedienung.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    None,
    Redraw,
    /// Fenster am Kopf verschieben
    Drag,
    /// Abbrechen
    Close,
    /// Übernehmen (Name beschnitten, nicht leer)
    Rename(String),
}

/// Zustand des Dialogs.
pub struct NamePane {
    pub look: MenuLook,
    pub palette: Palette,
    /// Kennung der Playlist (`PlaylistId.0`)
    pub playlist: u64,
    pub edit: TextEdit,
    /// Fehlermeldung in der Fußleiste
    pub message: Option<String>,
    /// Lage (Bildschirm), soweit bekannt
    pub pos: Option<(i32, i32)>,
    pub generation: u64,
}

impl NamePane {
    pub fn open(look: MenuLook, playlist: u64, name: &str) -> NamePane {
        let (palette, look) = palette(&look);
        let mut edit = TextEdit::new(name, false);
        edit.select_all();
        NamePane {
            look,
            palette,
            playlist,
            edit,
            message: None,
            pos: None,
            generation: 0,
        }
    }

    /// Neues Aussehen (Skinwechsel).
    pub fn set_look(&mut self, look: MenuLook) {
        let (p, l) = palette(&look);
        self.palette = p;
        self.look = l;
        self.generation += 1;
    }

    fn style(&self, bold: bool) -> TextStyle {
        let mut s = self.look.font.clone();
        s.bold = bold;
        s.halign = HAlign::Left;
        s.valign = VAlign::Center;
        s
    }

    fn field_rect(size: (u32, u32)) -> Rect {
        Rect::new(CTRL_X, FIELD_Y, size.0 as i32 - CTRL_X - 12, FIELD_H)
    }

    fn foot_buttons(size: (u32, u32)) -> [(Target, Rect); 2] {
        let (w, h) = (size.0 as i32, size.1 as i32);
        let y = h - FOOT_H + (FOOT_H - FOOT_BTN.1) / 2;
        [
            (
                Target::Ok,
                Rect::new(w - 2 * FOOT_BTN.0 - 20, y, FOOT_BTN.0, FOOT_BTN.1),
            ),
            (
                Target::Cancel,
                Rect::new(w - FOOT_BTN.0 - 12, y, FOOT_BTN.0, FOOT_BTN.1),
            ),
        ]
    }

    /// Stelle unter (`x`, `y`).
    pub fn hit(&self, x: i32, y: i32, size: (u32, u32)) -> Option<Target> {
        if Self::field_rect(size).contains(x, y) {
            return Some(Target::Field);
        }
        Self::foot_buttons(size)
            .into_iter()
            .find(|(_, r)| r.contains(x, y))
            .map(|(t, _)| t)
    }

    /// Übernehmen, wenn der Name nicht leer ist; sonst Meldung.
    fn validate(&mut self) -> Action {
        let name = self.edit.text.trim();
        if name.is_empty() {
            self.message = Some(tr("pl.rename.err").to_owned());
            return Action::Redraw;
        }
        Action::Rename(name.to_owned())
    }

    /// Ziel ausführen (Klick).
    pub fn activate(&mut self, t: Target) -> Action {
        self.generation += 1;
        match t {
            Target::Field => Action::Redraw,
            Target::Ok => self.validate(),
            Target::Cancel => Action::Close,
        }
    }

    /// Mausereignis (Koordinaten im Fenster).
    pub fn pointer(&mut self, ev: PointerEvent, size: (u32, u32)) -> Action {
        match ev {
            PointerEvent::Pressed(x, y, PointerButton::Left) => match self.hit(x, y, size) {
                Some(t) => self.activate(t),
                None if y < HEAD_H => Action::Drag,
                None => Action::None,
            },
            _ => Action::None,
        }
    }

    /// Taste bzw. Texteingabe.
    pub fn key(&mut self, k: Option<Key>, text: Option<&str>, m: KeyModifiers) -> Action {
        self.generation += 1;
        let e = &mut self.edit;
        // eingegebener Text zuerst (Zeichentasten kommen mit Taste und Text)
        if let (Some(t), false, false) = (text, m.ctrl, m.alt) {
            if t.chars().any(char::is_control) {
                return Action::None;
            }
            e.insert(t);
            self.message = None;
            return Action::Redraw;
        }
        match k {
            Some(Key::Escape) => return Action::Close,
            Some(Key::Enter) => return self.validate(),
            Some(Key::Backspace) => e.backspace(),
            Some(Key::Delete) => e.delete(),
            Some(Key::Left) => e.left(m.shift),
            Some(Key::Right) => e.right(m.shift),
            Some(Key::Home) => e.home(m.shift),
            Some(Key::End) => e.end(m.shift),
            Some(Key::Char('a')) if m.ctrl => e.select_all(),
            _ => return Action::None,
        }
        self.message = None;
        Action::Redraw
    }

    fn draw_text(&self, s: &mut Surface, st: &TextStyle, txt: &str, rect: Rect) {
        if txt.is_empty() || rect.w <= 0 {
            return;
        }
        let clip = rect.intersect(&s.bounds());
        if let Some(l) = text::layout_text_in(&self.look.fonts, st, txt, rect, clip, s.bounds()) {
            text::draw_mask(s, &l.mask, l.color, &clip);
        }
    }

    fn measure(&self, txt: &str) -> i32 {
        if txt.is_empty() {
            return 0;
        }
        text::measure(&self.look.fonts, &self.style(false), txt).unwrap_or(0)
    }

    fn render_input(&self, s: &mut Surface, r: Rect) {
        let c = &self.palette;
        field_box(s, r, c.field, c.select);
        let inner = Rect::new(r.x + 4, r.y + 1, r.w - 8, r.h - 2);
        let st = self.style(false);
        let e = &self.edit;
        let caret = self.measure(&e.text[..e.cursor]);
        let scroll = (caret - inner.w + 2).max(0);
        if let Some((a, b)) = e.selection() {
            let (xa, xb) = (self.measure(&e.text[..a]), self.measure(&e.text[..b]));
            let sr = Rect::new(inner.x + xa - scroll, inner.y + 1, xb - xa, inner.h - 2);
            s.fill_rect(sr, Pargb::from_argb(c.select), &inner);
        }
        let clip = inner.intersect(&s.bounds());
        let tr = Rect::new(inner.x - scroll, inner.y, inner.w + scroll + 2000, inner.h);
        if !e.text.is_empty() {
            if let Some(l) =
                text::layout_text_in(&self.look.fonts, &st, &e.text, tr, clip, s.bounds())
            {
                text::draw_mask(s, &l.mask, l.color, &clip);
            }
        }
        s.fill_rect(
            Rect::new(inner.x + caret - scroll, inner.y + 2, 1, inner.h - 4),
            Pargb::from_argb(c.fg),
            &inner,
        );
    }

    /// Bild des Dialogs.
    pub fn render(&self, size: (u32, u32)) -> Option<Surface> {
        let mut s = Surface::new(size.0, size.1)?;
        let c = &self.palette;
        let all = s.bounds();
        let (w, h) = (size.0 as i32, size.1 as i32);
        s.fill_rect(all, Pargb::from_argb(c.bg), &all);
        outline(&mut s, all, c.border);
        s.fill_rect(
            Rect::new(1, 1, w - 2, HEAD_H - 1),
            Pargb::from_argb(c.head),
            &all,
        );
        if let Some(img) = jam_render::icon::images()
            .into_iter()
            .find(|i| i.size == 32)
        {
            if let Some(icon) = Surface::from_rgba(img.size, img.size, &img.rgba) {
                blit_fit(&mut s, &icon, Rect::new(6, 4, 32, 32));
            }
        }
        self.draw_text(
            &mut s,
            &self.style(true),
            tr("pl.rename.title"),
            Rect::new(46, 0, w - 60, HEAD_H),
        );
        self.draw_text(
            &mut s,
            &self.style(false),
            tr("pl.rename.name"),
            Rect::new(LABEL_X, FIELD_Y, CTRL_X - LABEL_X - 8, FIELD_H),
        );
        self.render_input(&mut s, Self::field_rect(size));
        let foot_y = h - FOOT_H;
        s.fill_rect(
            Rect::new(8, foot_y, w - 16, 1),
            Pargb::from_argb(c.line),
            &all,
        );
        if let Some(m) = &self.message {
            let mut st = self.style(false);
            st.color = c.error;
            self.draw_text(
                &mut s,
                &st,
                m,
                Rect::new(12, foot_y, w - 2 * FOOT_BTN.0 - 44, FOOT_H),
            );
        }
        for (t, r) in Self::foot_buttons(size) {
            button(&mut s, r, c.field, c.border);
            let mut st = self.style(t == Target::Ok);
            st.halign = HAlign::Center;
            let label = if t == Target::Ok {
                tr("pl.rename.ok")
            } else {
                tr("pl.rename.cancel")
            };
            self.draw_text(&mut s, &st, label, r);
        }
        Some(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pane() -> NamePane {
        NamePane::open(MenuLook::fallback(Default::default()), 7, "Default")
    }

    fn center(r: Rect) -> (i32, i32) {
        (r.x + r.w / 2, r.y + r.h / 2)
    }

    /// Name ganz markiert: Tippen ersetzt ihn; Eingabe übernimmt, Escape bricht ab.
    #[test]
    fn typing_replaces_and_enter_renames() {
        let mut p = pane();
        let m = KeyModifiers::default();
        assert_eq!(p.key(None, Some("Rock"), m), Action::Redraw);
        // Zeichentaste: Taste und Text zugleich (wie vom Fenster gemeldet)
        assert_eq!(p.key(Some(Key::Space), Some(" "), m), Action::Redraw);
        assert_eq!(p.key(Some(Key::Char('ä')), Some("Ä"), m), Action::Redraw);
        assert_eq!(
            p.key(Some(Key::Enter), None, m),
            Action::Rename("Rock Ä".into())
        );
        assert_eq!(p.key(Some(Key::Escape), None, m), Action::Close);
        assert!(p.render(NAME_SIZE).is_some());
    }

    /// Leerer Name: Meldung statt Umbenennen; Knöpfe und Kopf.
    #[test]
    fn empty_name_rejected_and_buttons() {
        let mut p = pane();
        let m = KeyModifiers::default();
        p.key(Some(Key::Backspace), None, m);
        assert_eq!(p.edit.text, "");
        assert_eq!(p.key(None, Some("   "), m), Action::Redraw);
        let [(_, ok), (_, cancel)] = NamePane::foot_buttons(NAME_SIZE);
        let (x, y) = center(ok);
        assert_eq!(
            p.pointer(PointerEvent::Pressed(x, y, PointerButton::Left), NAME_SIZE),
            Action::Redraw
        );
        assert!(p.message.is_some());
        let (x, y) = center(cancel);
        assert_eq!(
            p.pointer(PointerEvent::Pressed(x, y, PointerButton::Left), NAME_SIZE),
            Action::Close
        );
        assert_eq!(
            p.pointer(
                PointerEvent::Pressed(200, 10, PointerButton::Left),
                NAME_SIZE
            ),
            Action::Drag
        );
        assert!(p.render(NAME_SIZE).is_some());
    }
}
