//! Schnellsuche im Hauptfenster (`skin-list-controls.md` v0.16 §3.8, V4).
//!
//! Das `SearchEdit` des Skins nimmt Eingaben an, wenn es den Fokus hat (Klick ins Feld oder
//! Strg+F, JamPlayer-Festlegung). Bearbeitet wird mit dem Texteditor aus V2 ([`TextEdit`]):
//! Zeichen, ←/→, Pos1/Ende, Rücktaste, Entf, Strg+A/C/X/V. Jede Änderung geht an die Engine,
//! die die Playlist filtert und den ersten Treffer auswählt. Escape leert das Feld (Auswahl
//! bleibt), ein zweites Escape bzw. Tab nimmt den Fokus. ↑/↓/Bild↑/Bild↓/Pos1 mit Strg und ↵
//! bedienen die Playlist (↵ spielt den ausgewählten Treffer).

use jam_render::window::{Key, Reaction};

use super::FormWindow;
use crate::textedit::TextEdit;

impl FormWindow {
    /// Hat das Suchfeld den Eingabefokus (im Haupt- oder im abgelösten Playlist-Formular)?
    pub(super) fn search_focused(&self) -> bool {
        self.form.quick_search().focused || self.list_form().quick_search().focused
    }

    /// Nach Mausereignissen: Zustand des abgelösten Playlist-Formulars ins Hauptformular (und
    /// damit in alle) übernehmen und den Editor nachführen. Liefert, ob neu zu zeichnen ist.
    pub(super) fn sync_search(&mut self) -> bool {
        let lq = self.list_form().quick_search().clone();
        let mut changed = false;
        if lq != *self.form.quick_search() {
            changed |= self.form.set_search_text(&lq.text, lq.cursor);
            changed |= self.form.set_search_focus(lq.focused);
        }
        let text = self.form.quick_search().text.clone();
        if text != self.search.text {
            self.search = TextEdit::new(&text, false);
        }
        changed
    }

    /// Strg+F: Fokus ins Suchfeld, vorhandener Text markiert. `false` ohne Suchfeld.
    pub(super) fn focus_search(&mut self) -> bool {
        if !self.form.has_search_edit() && !self.list_form().has_search_edit() {
            return false;
        }
        self.search.select_all();
        self.form.set_search_focus(true);
        self.search_changed();
        true
    }

    /// Text und Schreibmarke an die Engine; abgelöstes Playlist-Fenster neu zeichnen.
    pub(super) fn search_changed(&mut self) {
        let (text, cursor) = (self.search.text.clone(), self.search.cursor);
        self.form.set_search_text(&text, cursor);
        // BUG-030: Markierung sichtbar
        self.form.set_search_selection(self.search.anchor);
        if let Some(p) = self.pl.as_mut() {
            p.generation += 1;
        }
    }

    /// Taste bei fokussiertem Suchfeld.
    pub(super) fn search_key(&mut self, k: Option<Key>, text: Option<&str>) -> Reaction {
        let m = self.modifiers;
        let redraw = Reaction {
            redraw: true,
            ..Reaction::default()
        };
        if let (Some(t), false, false) = (text, m.ctrl, m.alt) {
            self.search.insert(t);
            self.search_changed();
            return redraw;
        }
        let Some(k) = k else {
            return Reaction::default();
        };
        let e = &mut self.search;
        match k {
            Key::Escape if !e.text.is_empty() => *e = TextEdit::new("", false),
            Key::Escape | Key::Tab => {
                self.form.set_search_focus(false);
                self.search_changed();
                return redraw;
            }
            Key::Left => e.left(m.shift),
            Key::Right => e.right(m.shift),
            Key::Home if !m.ctrl => e.home(m.shift),
            Key::End if !m.ctrl => e.end(m.shift),
            Key::Backspace => e.backspace(),
            Key::Delete => e.delete(),
            Key::Char('a') if m.ctrl => e.select_all(),
            Key::Char('f') if m.ctrl => e.select_all(),
            Key::Char('c') if m.ctrl => {
                let s = e.selected_text();
                if !s.is_empty() {
                    self.search_clip.set(&s);
                }
                return Reaction::default();
            }
            Key::Char('x') if m.ctrl => {
                let s = e.selected_text();
                if !s.is_empty() {
                    self.search_clip.set(&s);
                    e.delete_selection();
                }
            }
            Key::Char('v') if m.ctrl => {
                let s = self.search_clip.get().replace(['\r', '\n'], " ");
                self.search.insert(&s);
            }
            // übrige Tasten wie sonst: ↑/↓/Bild↑/Bild↓/Strg+Pos1/Strg+Ende wählen Treffer,
            // ↵ spielt, F4, Einfg …
            _ => return self.key_inner(k),
        }
        self.search_changed();
        redraw
    }
}
