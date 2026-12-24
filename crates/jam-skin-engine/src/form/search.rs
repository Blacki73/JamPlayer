//! Schnellsuche der Playlist (`skin-list-controls.md` v0.16 §3.8, Testversion 0.4 V4).
//!
//! Der Text und der Eingabefokus des `SearchEdit` liegen hier (in allen eingebetteten und
//! abgedockten Formularen gleich); das Bearbeiten (Schreibmarke, Markierung, Zwischenablage)
//! macht der Player mit seinem Texteditor und meldet den Text mit
//! [`Form::set_search_text`]. Die Playlist zeigt nur Treffer (`playlist.rs`), der erste
//! Treffer wird ausgewählt; die Pins `Text`, `Focused` und `Cancel` des Felds folgen dem
//! Zustand.

use jam_render::{Pargb, Rect, Surface};

use super::{Form, NodeKind};
use crate::expr::ExprValue;
use crate::props;
use crate::text::HAlign;

/// Zustand der Schnellsuche.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QuickSearch {
    /// Eingegebener Text (leer = alle Einträge).
    pub text: String,
    /// Schreibmarke (Byte-Index in `text`).
    pub cursor: usize,
    /// Das Feld hat den Eingabefokus.
    pub focused: bool,
    /// Anfang der Markierung (Byte-Index; das andere Ende ist `cursor`), BUG-030.
    pub anchor: Option<usize>,
}

/// Vorgaben des `SearchEdit` für die Markierung (`skin-editor-properties.md`:
/// `SelectionColor` FF3096FA, `SelectionTextColor` FFFFFFFF; BUG-030).
pub const SELECTION_COLOR: u32 = 0xFF30_96FA;
/// Siehe [`SELECTION_COLOR`].
pub const SELECTION_TEXT_COLOR: u32 = 0xFFFF_FFFF;

impl QuickSearch {
    /// Kleingeschriebener Suchtext für den Vergleich (leer = kein Filter).
    pub fn needle(&self) -> String {
        self.text.to_lowercase()
    }
}

impl Form {
    /// Ist Objekt `i` ein `SearchEdit`?
    pub(super) fn is_search_edit(&self, i: usize) -> bool {
        let n = &self.nodes[i];
        n.kind == NodeKind::Control && n.class.eq_ignore_ascii_case("SearchEdit")
    }

    fn names_search_edit(&self, source: &str) -> bool {
        self.object_class(source)
            .is_some_and(|c| c.eq_ignore_ascii_case("SearchEdit"))
    }

    /// Zustand der Schnellsuche.
    pub fn quick_search(&self) -> &QuickSearch {
        &self.quick_search
    }

    /// Gibt es ein sichtbares `SearchEdit` (auch in eingebetteten Formularen)? Ziel von
    /// Strg+F (JamPlayer-Festlegung).
    pub fn has_search_edit(&self) -> bool {
        (0..self.nodes.len()).any(|i| {
            self.is_search_edit(i) && self.nodes[i].visible && !self.nodes[i].rect.is_empty()
        }) || self.docked.iter().any(|d| d.form.has_search_edit())
    }

    /// Setzt den Suchtext (Schreibmarke `cursor`). Ein geänderter, nicht leerer Text wählt
    /// in jeder Playlist den ersten Treffer aus und fokussiert ihn; leer gezeigt wird wieder
    /// alles, Auswahl und Fokus bleiben und der Fokus wird sichtbar gemacht (§3.8). Liefert,
    /// ob neu zu zeichnen ist.
    pub fn set_search_text(&mut self, text: &str, cursor: usize) -> bool {
        let mut q = self.quick_search.clone();
        let text_changed = q.text != text;
        q.text = text.to_owned();
        q.cursor = cursor.min(q.text.len());
        if q == self.quick_search {
            return false;
        }
        self.store_search(&q, text_changed);
        self.relayout();
        true
    }

    /// Setzt die Markierung im Suchfeld (Anfang `anchor`, Ende an der Schreibmarke; `None` =
    /// keine; BUG-030). Liefert, ob neu zu zeichnen ist.
    pub fn set_search_selection(&mut self, anchor: Option<usize>) -> bool {
        let anchor = anchor
            .map(|a| a.min(self.quick_search.text.len()))
            .filter(|&a| a != self.quick_search.cursor);
        if self.quick_search.anchor == anchor {
            return false;
        }
        let q = QuickSearch {
            anchor,
            ..self.quick_search.clone()
        };
        self.store_search(&q, false);
        self.relayout();
        true
    }

    /// Markierter Bereich des Suchfelds `i` (Rechteck in Zeilenhöhe) mit den Farben für Fläche
    /// und Schrift: `SelectionColor`/`SelectionTextColor` des Felds, sonst die Vorgaben
    /// (BUG-030).
    pub fn search_selection(&self, i: usize) -> Option<(Rect, u32, u32)> {
        let q = &self.quick_search;
        let anchor = q.anchor?;
        if !q.focused || q.text.is_empty() || anchor == q.cursor {
            return None;
        }
        let (shown, t) = self.text_layout(i)?;
        let dropped = q.text.len().saturating_sub(shown.len());
        let clampi = |k: usize| k.clamp(dropped, q.text.len());
        let (a, b) = (clampi(anchor.min(q.cursor)), clampi(anchor.max(q.cursor)));
        if a >= b || !q.text.is_char_boundary(a) || !q.text.is_char_boundary(b) {
            return None;
        }
        let xa = t.pen + self.search_prefix_width(i, &q.text[dropped..a]);
        let xb = t.pen + self.search_prefix_width(i, &q.text[dropped..b]);
        let h = (t.baseline - t.line_top + (t.ppem as i32 + 3) / 4).max(1);
        let color = |name: &str, dflt: u32| {
            props::find(&self.nodes[i].properties, name)
                .and_then(|p| crate::resources::ColorRef::parse_property(p, &mut Vec::new()))
                .and_then(|c| self.resources.resolve_color(&c))
                .filter(|c| c >> 24 != 0)
                .unwrap_or(dflt)
        };
        Some((
            Rect::new(xa, t.line_top, xb - xa, h),
            color("SelectionColor", SELECTION_COLOR),
            color("SelectionTextColor", SELECTION_TEXT_COLOR),
        ))
    }

    /// Setzt oder nimmt den Eingabefokus des Suchfelds. Liefert, ob sich etwas ändert.
    pub fn set_search_focus(&mut self, focused: bool) -> bool {
        if self.quick_search.focused == focused {
            return false;
        }
        let q = QuickSearch {
            focused,
            ..self.quick_search.clone()
        };
        self.store_search(&q, false);
        self.relayout();
        true
    }

    /// Zustand in dieses und alle eingebetteten Formulare übernehmen; bei geändertem Text die
    /// Auswahl der Playlists nachführen.
    fn store_search(&mut self, q: &QuickSearch, text_changed: bool) {
        for d in self.docked.iter_mut().chain(self.undocked.iter_mut()) {
            d.form.store_search(q, text_changed);
        }
        self.quick_search = q.clone();
        if text_changed {
            for i in 0..self.nodes.len() {
                if self.is_playlist(i) {
                    if q.text.is_empty() {
                        self.playlist_reveal_focus(i);
                    } else {
                        self.playlist_search_select(i);
                    }
                }
            }
        }
        self.refresh_bindings();
    }

    /// Pins `Text`, `Focused` und `Cancel` eines `SearchEdit` (`skin-list-controls.md` §2.3):
    /// Text, 1 mit Eingabefokus, `Cancel` = 1, wenn es etwas zu leeren gibt.
    pub(super) fn search_pin(&self, source: &str, pin: &str) -> Option<ExprValue> {
        if !self.names_search_edit(source) {
            return None;
        }
        let q = &self.quick_search;
        if pin.eq_ignore_ascii_case("Text") {
            Some(ExprValue::Text(q.text.clone()))
        } else if pin.eq_ignore_ascii_case("Focused") {
            Some(ExprValue::Int(i64::from(q.focused)))
        } else if pin.eq_ignore_ascii_case("Cancel") {
            Some(ExprValue::Int(i64::from(!q.text.is_empty())))
        } else {
            None
        }
    }

    /// Schreibmarke des Suchfelds `i` (1 px breit, Zeilenhöhe der Schrift, in der
    /// Schriftfarbe; JamPlayer-Festlegung): links vom Zeichen an der Schreibmarke.
    pub fn search_caret(&self, i: usize) -> Option<(Rect, u32)> {
        let q = &self.quick_search;
        let (x, t) = if q.text.is_empty() {
            // leeres Feld: Lage nach der Ausrichtung eines Platzhalters gleicher Schrift
            let (_, t) = self.text_layout_with(i, "|".to_owned())?;
            let align = props::value(&self.nodes[i].properties, "TextAlign")
                .and_then(HAlign::parse)
                .unwrap_or(HAlign::Left);
            let x = match align {
                HAlign::Left => t.pen,
                HAlign::Center => t.pen + t.measure / 2,
                HAlign::Right => t.pen + t.measure,
            };
            (x, t)
        } else {
            let (shown, t) = self.text_layout(i)?;
            let dropped = q.text.len().saturating_sub(shown.len());
            let at = q.cursor.clamp(dropped, q.text.len());
            let style_w = self.search_prefix_width(i, &q.text[dropped..at]);
            (t.pen + style_w, t)
        };
        let h = (t.baseline - t.line_top + (t.ppem as i32 + 3) / 4).max(1);
        let color = if q.text.is_empty() {
            self.text_font_of(i).color.unwrap_or(0xFF00_0000)
        } else {
            t.color
        };
        Some((Rect::new(x, t.line_top, 1, h), color | 0xFF00_0000))
    }

    /// Breite eines Textanfangs im Suchfeld `i` (Vorschub wie beim Zeichnen).
    fn search_prefix_width(&self, i: usize, prefix: &str) -> i32 {
        if prefix.is_empty() {
            return 0;
        }
        self.text_layout_with(i, prefix.to_owned())
            .map_or(0, |(_, t)| t.advance)
    }

    pub(super) fn render_search_caret(&self, i: usize, s: &mut Surface, clip: &Rect) {
        if let Some((r, c)) = self.search_caret(i) {
            let clip = clip.intersect(&self.nodes[i].rect);
            s.fill_rect(r, Pargb::from_argb(c), &clip);
        }
    }

    /// Ist die Aktion `source.pin` das Leeren eines Suchfelds (`<SearchEdit>.Cancel`)?
    pub(super) fn is_search_cancel(&self, source: &str, pin: &str) -> bool {
        pin.trim().eq_ignore_ascii_case("Cancel") && self.names_search_edit(source.trim())
    }

    /// Hat Objekt `i` die Aktion `<SearchEdit>.Cancel` (Knopf zum Leeren des Felds)?
    pub(super) fn has_search_cancel_action(&self, i: usize) -> bool {
        self.nodes[i].bindings.iter().any(|b| {
            b.target_pin.eq_ignore_ascii_case("Action")
                && self.is_search_cancel(&b.source, &b.source_pin)
        })
    }
}
