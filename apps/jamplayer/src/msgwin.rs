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
use jam_render::{Pargb, Rect, Surface};
use jam_skin_engine::menu::MenuLook;
use jam_skin_engine::text::{self, HAlign, TextStyle, VAlign};

use crate::infowin::{blit_fit, button, field_box, outline, palette, Palette};

/// Schlüssel des Fensters (weitere Fenster).
pub const MSG_KEY: u64 = 12;
/// Größe des Fensters.
pub const MSG_SIZE: (u32, u32) = (420, 170);
/// Größte Höhe des Fensters (lange Hinweise).
pub const MSG_MAX_H: i32 = 480;
/// Abstand zum Hauptfenster beim ersten Öffnen.
pub const MSG_OFFSET: (i32, i32) = (80, 70);

// Maße (Pixel)
pub(crate) const HEAD_H: i32 = 40;
pub(crate) const FOOT_H: i32 = 38;
const FOOT_BTN: (i32, i32) = (110, 24);
const LINE_H: i32 = 18;
pub(crate) const ARROW_W: i32 = 22;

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
        }
    }

    /// Neues Aussehen (Skinwechsel).
    pub fn set_look(&mut self, look: MenuLook) {
        let (p, l) = palette(&look);
        self.palette = p;
        self.look = l;
        self.generation += 1;
    }

    /// Text ändern (z. B. Countdown); neu gezeichnet nur bei Änderung.
    pub fn set_text(&mut self, text: &str) -> bool {
        if self.text == text {
            return false;
        }
        self.text = text.to_owned();
        self.generation += 1;
        true
    }

    /// Fenstergröße: Breite [`MSG_SIZE`], Höhe nach der Zahl der Textzeilen (mindestens
    /// [`MSG_SIZE`], höchstens [`MSG_MAX_H`]; X6, Hinweise wie „Über“ oder Fehler).
    pub fn size(&self) -> (u32, u32) {
        let st = style(&self.look, false);
        let n = wrap(&self.look, &st, &self.text, MSG_SIZE.0 as i32 - 24).len() as i32;
        let h = (HEAD_H + 12 + n * LINE_H + 12 + FOOT_H).clamp(MSG_SIZE.1 as i32, MSG_MAX_H);
        (MSG_SIZE.0, h as u32)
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
        match ev {
            PointerEvent::Pressed(x, y, PointerButton::Left) => match self.hit(x, y, size) {
                Some(k) => self.activate(k),
                None if y < HEAD_H => MsgAction::Drag,
                None => MsgAction::None,
            },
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
        let mut s = Surface::new(size.0, size.1)?;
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
            );
        }
        Some(s)
    }
}

/// Schrift des Dialogs (links, senkrecht mittig).
pub(crate) fn style(look: &MenuLook, bold: bool) -> TextStyle {
    let mut s = look.font.clone();
    s.bold = bold;
    s.halign = HAlign::Left;
    s.valign = VAlign::Center;
    s
}

/// Text in `rect` (beschnitten).
pub(crate) fn draw_text(s: &mut Surface, look: &MenuLook, st: &TextStyle, txt: &str, rect: Rect) {
    if txt.is_empty() || rect.w <= 0 {
        return;
    }
    let clip = rect.intersect(&s.bounds());
    if let Some(l) = text::layout_text_in(&look.fonts, st, txt, rect, clip, s.bounds()) {
        text::draw_mask(s, &l.mask, l.color, &clip);
    }
}

/// Breite eines Texts.
pub(crate) fn measure(look: &MenuLook, st: &TextStyle, txt: &str) -> i32 {
    if txt.is_empty() {
        return 0;
    }
    text::measure(&look.fonts, st, txt).unwrap_or(0)
}

/// Zeilen höchstens `width` breit, an Leerzeichen umbrochen; `\n` beginnt eine neue Zeile.
pub(crate) fn wrap(look: &MenuLook, st: &TextStyle, txt: &str, width: i32) -> Vec<String> {
    let mut out = Vec::new();
    for para in txt.split('\n') {
        let mut line = String::new();
        for word in para.split(' ') {
            let cand = if line.is_empty() {
                word.to_owned()
            } else {
                format!("{line} {word}")
            };
            if !line.is_empty() && measure(look, st, &cand) > width {
                out.push(std::mem::take(&mut line));
                line = word.to_owned();
            } else {
                line = cand;
            }
        }
        out.push(line);
    }
    out
}

/// Hintergrund, Rahmen und Kopf mit Programmsymbol und Titel.
pub(crate) fn frame(s: &mut Surface, look: &MenuLook, c: &Palette, title: &str) {
    let all = s.bounds();
    let w = all.w;
    s.fill_rect(all, Pargb::from_argb(c.bg), &all);
    outline(s, all, c.border);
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
            blit_fit(s, &icon, Rect::new(6, 4, 32, 32));
        }
    }
    draw_text(
        s,
        look,
        &style(look, true),
        title,
        Rect::new(46, 0, w - 60, HEAD_H),
    );
}

/// Trennlinie über der Fußleiste.
pub(crate) fn foot_line(s: &mut Surface, c: &Palette, size: (u32, u32)) {
    let all = s.bounds();
    let (w, h) = (size.0 as i32, size.1 as i32);
    s.fill_rect(
        Rect::new(8, h - FOOT_H, w - 16, 1),
        Pargb::from_argb(c.line),
        &all,
    );
}

/// Knopf mit mittiger Beschriftung (Standardknopf fett).
pub(crate) fn foot_button(
    s: &mut Surface,
    look: &MenuLook,
    c: &Palette,
    r: Rect,
    label: &str,
    default: bool,
) {
    button(s, r, c.field, c.border);
    let mut st = style(look, default);
    st.halign = HAlign::Center;
    draw_text(s, look, &st, label, r);
}

/// Auswahlfeld „‹ Wert ›“ (wie in den Einstellungen); `enabled = false` gedämpft.
pub(crate) fn choice(
    s: &mut Surface,
    look: &MenuLook,
    c: &Palette,
    r: Rect,
    value: &str,
    enabled: bool,
) {
    let mut st = style(look, false);
    if !enabled {
        st.color = c.dim;
    }
    field_box(s, r, c.field, c.border);
    for (x, glyph) in [(r.x, "‹"), (r.right() - ARROW_W, "›")] {
        let b = Rect::new(x, r.y, ARROW_W, r.h);
        button(s, b, c.head, c.border);
        let mut g = st.clone();
        g.halign = HAlign::Center;
        g.bold = true;
        draw_text(s, look, &g, glyph, b);
    }
    let mut v = st;
    v.halign = HAlign::Center;
    draw_text(
        s,
        look,
        &v,
        value,
        Rect::new(r.x + ARROW_W + 4, r.y, r.w - 2 * ARROW_W - 8, r.h),
    );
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
