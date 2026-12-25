//! Dialog „Playlist umbenennen“ (X2, JamPlayer-Festlegung): kleines eigenes Fenster im Stil
//! der Einstellungen (Farben und Schrift der Skin-Gruppe `menu` mit Kontrastregel).
//!
//! Ein Textfeld mit dem bisherigen Namen (ganz markiert), darunter „Umbenennen“ und
//! „Abbrechen“. Eingabe übernimmt, Escape bricht ab; ein leerer Name wird abgelehnt.
//!
//! Derselbe Dialog dient für „Adresse öffnen …“ (Y1, Internetradio): Feld „Adresse“, Knopf
//! „Öffnen“; angenommen werden `http://` und `https://` (ohne Schema wird `http://` ergänzt).

use jam_render::window::{Key, KeyModifiers, PointerButton, PointerEvent};
use jam_render::{Pargb, Rect, Surface};
use jam_skin_engine::menu::MenuLook;
use jam_skin_engine::text::{self, HAlign, TextStyle, VAlign};

use crate::i18n::tr;
use crate::infowin::{blit_fit, outline, palette, Palette};
use crate::textedit::TextEdit;
use jam_ui::{ui_button, Interact};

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

/// Zweck des Dialogs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// Playlist umbenennen (X2)
    Rename,
    /// Adresse öffnen (Y1)
    Address,
    /// Zugangsdaten fürs Scrobbling (Y4)
    Secret(SecretField),
    /// Erweiterte Suche (`acSearchAdvanced`, F6a BUG-029) [UNBESTÄTIGT, Rückfrage 410]
    Search,
}

/// Eingabefeld fürs Scrobbling (Y4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretField {
    ListenBrainzToken,
    LastfmKey,
    LastfmSecret,
}

impl Purpose {
    /// Schlüssel der Texte: Titel, Feldname, Knopf, Fehlermeldung.
    pub fn texts(self) -> [&'static str; 4] {
        match self {
            Purpose::Rename => [
                "pl.rename.title",
                "pl.rename.name",
                "pl.rename.ok",
                "pl.rename.err",
            ],
            Purpose::Address => ["url.title", "url.label", "url.ok", "url.err"],
            Purpose::Search => ["search.title", "search.label", "search.ok", "search.err"],
            Purpose::Secret(SecretField::ListenBrainzToken) => {
                ["sc.lb.title", "sc.lb.label", "sc.ok", "sc.err"]
            }
            Purpose::Secret(SecretField::LastfmKey) => {
                ["sc.key.title", "sc.key.label", "sc.next", "sc.err"]
            }
            Purpose::Secret(SecretField::LastfmSecret) => {
                ["sc.secret.title", "sc.secret.label", "sc.ok", "sc.err"]
            }
        }
    }
}

/// Eingegebene Adresse prüfen: `http(s)://host…`; ohne Schema wird `http://` ergänzt.
pub fn normalize_address(s: &str) -> Option<String> {
    let s = s.trim();
    if s.is_empty() || s.chars().any(char::is_whitespace) {
        return None;
    }
    let lower = s.to_ascii_lowercase();
    let full = if lower.starts_with("http://") || lower.starts_with("https://") {
        s.to_owned()
    } else if s.contains("://") {
        return None;
    } else {
        format!("http://{s}")
    };
    jam_net::Url::parse(&full).ok().map(|_| full)
}

/// Zustand des Dialogs.
pub struct NamePane {
    pub purpose: Purpose,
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
    /// D0c: Hover/gedrückt der Bedienelemente
    pub ui: Interact,
    /// Ablage für Strg+C/X/V (Desktop, sonst eigene)
    pub clipboard: jam_desktop::clipboard::Clipboard,
    /// Adresse (Y2, Antwort 279): letzte Adressen, neueste zuerst; ↑/↓ blättert
    pub history: Vec<String>,
    /// gewählter Eintrag der Liste; `None` = eigene Eingabe
    hist_pos: Option<usize>,
    /// eigene Eingabe vor dem Blättern
    draft: String,
}

impl NamePane {
    pub fn open(look: MenuLook, playlist: u64, name: &str) -> NamePane {
        let (palette, look) = palette(&look);
        let mut edit = TextEdit::new(name, false);
        edit.select_all();
        NamePane {
            purpose: Purpose::Rename,
            look,
            palette,
            playlist,
            edit,
            message: None,
            pos: None,
            generation: 0,
            ui: Interact::default(),
            clipboard: Default::default(),
            history: Vec::new(),
            hist_pos: None,
            draft: String::new(),
        }
    }

    /// Letzte Adressen blättern: `older` = ↑ (ältere), sonst ↓ (neuere, zuletzt die eigene
    /// Eingabe).
    fn browse(&mut self, older: bool) -> Action {
        if self.history.is_empty() {
            return Action::None;
        }
        let next = match (self.hist_pos, older) {
            (None, true) => {
                self.draft = self.edit.text.clone();
                Some(0)
            }
            (None, false) => return Action::None,
            (Some(p), true) => Some((p + 1).min(self.history.len() - 1)),
            (Some(0), false) => None,
            (Some(p), false) => Some(p - 1),
        };
        self.hist_pos = next;
        let text = match next {
            Some(p) => self.history[p].clone(),
            None => self.draft.clone(),
        };
        self.edit = TextEdit::new(&text, false);
        self.edit.end(false);
        self.message = None;
        Action::Redraw
    }

    /// Dialog „Adresse öffnen“ (Y1), Feld leer.
    pub fn address(look: MenuLook) -> NamePane {
        NamePane {
            purpose: Purpose::Address,
            ..NamePane::open(look, 0, "")
        }
    }

    /// Dialog „Erweiterte Suche“ (F6a), Feld mit dem bisherigen Suchtext.
    pub fn search(look: MenuLook, text: &str) -> NamePane {
        NamePane {
            purpose: Purpose::Search,
            ..NamePane::open(look, 0, text)
        }
    }

    /// Eingabe von Zugangsdaten (Y4), Feld mit dem bisherigen Wert.
    pub fn secret(look: MenuLook, field: SecretField, value: &str) -> NamePane {
        NamePane {
            purpose: Purpose::Secret(field),
            ..NamePane::open(look, 0, value)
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
        let value = match self.purpose {
            Purpose::Rename | Purpose::Search => (!name.is_empty()).then(|| name.to_owned()),
            Purpose::Address => normalize_address(name),
            // Zugangsdaten: ohne Leerraum (leer = löschen)
            Purpose::Secret(_) => (!name.chars().any(char::is_whitespace)).then(|| name.to_owned()),
        };
        match value {
            Some(v) => Action::Rename(v),
            None => {
                self.message = Some(tr(self.purpose.texts()[3]).to_owned());
                Action::Redraw
            }
        }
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
    /// Mausereignis (Koordinaten im Fenster); D0c: Hover und Drücken der Bedienelemente
    /// werden nachgeführt und neu gezeichnet, wenn sie sich ändern.
    pub fn pointer(&mut self, ev: PointerEvent, size: (u32, u32)) -> Action {
        let changed = self.ui.pointer(&ev);
        let a = self.pointer_inner(ev, size);
        if changed {
            self.generation += 1;
            if matches!(a, Action::None) {
                return Action::Redraw;
            }
        }
        a
    }

    fn pointer_inner(&mut self, ev: PointerEvent, size: (u32, u32)) -> Action {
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
            self.hist_pos = None;
            return Action::Redraw;
        }
        match k {
            Some(Key::Escape) => return Action::Close,
            Some(Key::Enter) => return self.validate(),
            Some(Key::Up) if self.purpose == Purpose::Address => return self.browse(true),
            Some(Key::Down) if self.purpose == Purpose::Address => return self.browse(false),
            Some(Key::Backspace) => e.backspace(),
            Some(Key::Delete) => e.delete(),
            Some(Key::Left) => e.left(m.shift),
            Some(Key::Right) => e.right(m.shift),
            Some(Key::Home) => e.home(m.shift),
            Some(Key::End) => e.end(m.shift),
            Some(Key::Char('a')) if m.ctrl => e.select_all(),
            // Zwischenablage (Y1: Adresse einfügen)
            Some(Key::Char('c')) if m.ctrl => {
                let s = e.selected_text();
                if !s.is_empty() {
                    self.clipboard.set(&s);
                }
                return Action::None;
            }
            Some(Key::Char('x')) if m.ctrl => {
                let s = e.selected_text();
                if !s.is_empty() {
                    self.clipboard.set(&s);
                    e.delete_selection();
                }
            }
            Some(Key::Char('v')) if m.ctrl => {
                let s = self.clipboard.get().replace(['\r', '\n'], " ");
                self.edit.insert(s.trim());
            }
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
        // BUG-034: gezeichnete Breite (wie BUG-024), nicht das Textmaß M
        text::drawn_width(&self.look.fonts, &self.style(false), txt).unwrap_or(0)
    }

    fn render_input(&self, s: &mut Surface, r: Rect) {
        let c = &self.palette;
        // D0c: das einzige Eingabefeld hat immer den Tastaturfokus
        jam_ui::input_box(s, c, &self.ui, r, true, true);
        let inner = Rect::new(r.x + 4, r.y + 1, r.w - 8, r.h - 2);
        let st = self.style(false);
        let e = &self.edit;
        let caret = self.measure(&e.text[..e.cursor]);
        let scroll = (caret - inner.w + 2).max(0);
        let sel = e.selection().map(|(a, b)| {
            let (xa, xb) = (self.measure(&e.text[..a]), self.measure(&e.text[..b]));
            Rect::new(inner.x + xa - scroll, inner.y + 1, xb - xa, inner.h - 2)
        });
        let clip = inner.intersect(&s.bounds());
        let tr = Rect::new(inner.x - scroll, inner.y, inner.w + scroll + 2000, inner.h);
        if !e.text.is_empty() {
            if let Some(l) =
                text::layout_text_in(&self.look.fonts, &st, &e.text, tr, clip, s.bounds())
            {
                jam_ui::draw_edit_text(s, &l, sel, clip);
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
        self.ui.begin();
        let mut s = Surface::for_ui(size.0, size.1)?;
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
            tr(self.purpose.texts()[0]),
            Rect::new(46, 0, w - 60, HEAD_H),
        );
        self.draw_text(
            &mut s,
            &self.style(false),
            tr(self.purpose.texts()[1]),
            Rect::new(LABEL_X, FIELD_Y, CTRL_X - LABEL_X - 8, FIELD_H),
        );
        self.render_input(&mut s, Self::field_rect(size));
        // Y2: Hinweis auf die letzten Adressen unter dem Feld
        if self.purpose == Purpose::Address && !self.history.is_empty() {
            let mut st = self.style(false);
            st.color = (c.fg & 0x00FF_FFFF) | 0xA000_0000;
            let hint = match self.hist_pos {
                Some(p) => crate::i18n::trf(
                    "url.history.pos",
                    &[
                        ("n", &(p + 1).to_string()),
                        ("count", &self.history.len().to_string()),
                    ],
                ),
                None => {
                    crate::i18n::trf("url.history", &[("count", &self.history.len().to_string())])
                }
            };
            let f = Self::field_rect(size);
            self.draw_text(&mut s, &st, &hint, Rect::new(f.x, f.bottom() + 4, f.w, 18));
        }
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
            ui_button(&mut s, c, &self.ui, r, c.field, true);
            let mut st = self.style(t == Target::Ok);
            st.halign = HAlign::Center;
            let label = if t == Target::Ok {
                tr(self.purpose.texts()[2])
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

    /// Adresse (Y1): Schema prüfen bzw. ergänzen; Fehlermeldung bei Unsinn.
    #[test]
    fn address_dialog_validates() {
        assert_eq!(
            normalize_address(" https://radio.example:8000/live "),
            Some("https://radio.example:8000/live".into())
        );
        assert_eq!(
            normalize_address("127.0.0.1:8000/a.pls"),
            Some("http://127.0.0.1:8000/a.pls".into())
        );
        assert_eq!(normalize_address("ftp://x/y"), None);
        assert_eq!(normalize_address("a b"), None);
        assert_eq!(normalize_address(""), None);
        let mut p = NamePane::address(MenuLook::fallback(Default::default()));
        p.clipboard.local_only = true;
        let m = KeyModifiers::default();
        // Strg+V fügt ein, Strg+A/Strg+X schneidet wieder aus
        let ctrl = KeyModifiers {
            ctrl: true,
            ..KeyModifiers::default()
        };
        p.clipboard.set("radio.test/a.pls\n");
        assert_eq!(p.key(Some(Key::Char('v')), None, ctrl), Action::Redraw);
        assert_eq!(p.edit.text, "radio.test/a.pls");
        p.key(Some(Key::Char('a')), None, ctrl);
        p.key(Some(Key::Char('x')), None, ctrl);
        assert_eq!(p.edit.text, "");
        // Y2: letzte Adressen mit ↑/↓, zurück zur eigenen Eingabe
        p.history = vec!["a.test/1".into(), "b.test/2".into()];
        p.key(None, Some("eigen"), m);
        assert_eq!(p.key(Some(Key::Up), None, m), Action::Redraw);
        assert_eq!(p.edit.text, "a.test/1");
        p.key(Some(Key::Up), None, m);
        p.key(Some(Key::Up), None, m);
        assert_eq!(p.edit.text, "b.test/2");
        assert!(p.render(NAME_SIZE).is_some());
        p.key(Some(Key::Down), None, m);
        p.key(Some(Key::Down), None, m);
        assert_eq!(p.edit.text, "eigen");
        assert_eq!(p.key(Some(Key::Down), None, m), Action::None);
        p.key(Some(Key::Up), None, m);
        assert_eq!(
            p.key(Some(Key::Enter), None, m),
            Action::Rename("http://a.test/1".into())
        );
        p.edit = TextEdit::new("", false);
        assert_eq!(p.key(Some(Key::Enter), None, m), Action::Redraw);
        assert!(p.message.is_some());
        p.key(None, Some("localhost/x"), m);
        assert_eq!(
            p.key(Some(Key::Enter), None, m),
            Action::Rename("http://localhost/x".into())
        );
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

    /// BUG-030/034: Markierung und Schreibmarke mit der gezeichneten Breite (wie BUG-024);
    /// Markierung in der deutlichen Vorgabefarbe, Text darin weiß; Löschen entfernt sie.
    #[test]
    fn selection_and_caret_use_drawn_width() {
        let m = KeyModifiers::default();
        let argb = |s: &Surface, x: i32, y: i32| u32::from_le_bytes(s.pixel(x, y).unwrap());
        for t in ["i", "Wm", "Hallo Welt", "größer 160 × 90", "iiiiiiii WWW"] {
            let mut p = NamePane::open(MenuLook::fallback(Default::default()), 1, t);
            let w = p.measure(t);
            assert_eq!(
                w,
                text::drawn_width(&p.look.fonts, &p.style(false), t).unwrap(),
                "„{t}“"
            );
            assert!(w > 0, "„{t}“: keine Schrift");
            let f = NamePane::field_rect(NAME_SIZE);
            let x0 = f.x + 4;
            let s = p.render(NAME_SIZE).unwrap();
            // Zeile über den Glyphen: Markierung genau von x0 bis x0 + w
            let row = f.y + 3;
            let cols: Vec<i32> = (f.x..f.right())
                .filter(|&x| argb(&s, x, row) == jam_ui::TEXT_SELECTION)
                .collect();
            assert_eq!(cols.first(), Some(&x0), "„{t}“");
            assert_eq!(cols.last(), Some(&(x0 + w - 1)), "„{t}“");
            // Text in der Markierung hell
            let mid = f.y + f.h / 2;
            assert!(
                (x0..x0 + w).any(|x| {
                    let c = argb(&s, x, mid);
                    c != jam_ui::TEXT_SELECTION && (c & 0xFF) > 0xC0 && ((c >> 16) & 0xFF) > 0xC0
                }),
                "„{t}“: Text in der Markierung nicht hell"
            );
            // Ende ohne Markierung: Schreibmarke bei x0 + w (Schriftfarbe)
            p.key(Some(Key::End), None, m);
            let s = p.render(NAME_SIZE).unwrap();
            assert_eq!(
                argb(&s, x0 + w, f.y + 4),
                p.palette.fg | 0xFF00_0000,
                "„{t}“"
            );
            assert!(!(f.x..f.right()).any(|x| argb(&s, x, row) == jam_ui::TEXT_SELECTION));
            // Umschalt+Pos1 markiert alles, Rücktaste löscht es
            p.key(Some(Key::Home), None, KeyModifiers { shift: true, ..m });
            assert_eq!(p.edit.selection(), Some((0, t.len())));
            p.key(Some(Key::Backspace), None, m);
            assert_eq!(p.edit.text, "");
        }
    }
}
