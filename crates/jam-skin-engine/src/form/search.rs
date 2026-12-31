//! Schnellsuche (`skin-list-controls.md` v0.16 §3.8, Testversion 0.4 V4; BUG-119
//! `skin-library.md` v0.5 §3e: getrennt je Liste).
//!
//! Jedes `SearchEdit` gehört zu der Liste, an deren Pin `QuickSearch` seine Bindung
//! (`TargetPin="Action"`) hängt ([`SearchTarget`]: Playlist, Bibliothekstabelle,
//! Gruppierungsbaum; ohne solche Bindung die Playlist). Text und Eingabefokus liegen hier je
//! Liste (in allen eingebetteten und abgedockten Formularen gleich; mehrere Felder an derselben
//! Liste teilen den Text); das Bearbeiten (Schreibmarke, Markierung, Zwischenablage) macht der
//! Player mit seinem Texteditor und meldet den Text mit [`Form::set_search_text_for`]. Die
//! Playlist zeigt nur Treffer (`playlist.rs`), der erste Treffer wird ausgewählt; Tabelle und
//! Baum filtert der Player. Die Pins `Text`, `Focused` und `Cancel` jedes Felds folgen dem
//! Zustand seiner Liste.

use jam_render::{Pargb, Rect, Surface};

use super::{Form, NodeKind};
use crate::expr::ExprValue;
use crate::props;
use crate::text::HAlign;

/// Liste, die ein `SearchEdit` filtert (BUG-119, `skin-library.md` §3e).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum SearchTarget {
    /// `Playlist.QuickSearch` (Vorgabe ohne Bindung)
    #[default]
    Playlist,
    /// `MLTable.QuickSearch`
    Table,
    /// `MLGroupingTree.QuickSearch`
    Tree,
}

impl SearchTarget {
    /// Alle Ziele.
    pub const ALL: [SearchTarget; 3] = [
        SearchTarget::Playlist,
        SearchTarget::Table,
        SearchTarget::Tree,
    ];

    fn index(self) -> usize {
        match self {
            SearchTarget::Playlist => 0,
            SearchTarget::Table => 1,
            SearchTarget::Tree => 2,
        }
    }

    /// Ziel zum Namen bzw. zur Klasse einer Liste (`MLGroupingTree`, `MLTable`, `Playlist`).
    pub fn of_list(name: &str) -> Option<SearchTarget> {
        let n = name.trim();
        if n.eq_ignore_ascii_case("MLGroupingTree") {
            Some(SearchTarget::Tree)
        } else if n.eq_ignore_ascii_case("MLTable") {
            Some(SearchTarget::Table)
        } else if n.eq_ignore_ascii_case("Playlist") {
            Some(SearchTarget::Playlist)
        } else {
            None
        }
    }
}

/// Zustand der Schnellsuche einer Liste.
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

    /// Liste des Suchfelds `i` (BUG-119): Quelle der Bindung `<Liste>.QuickSearch` →
    /// `Action` (Name oder Klasse der Liste); ohne sie die Playlist.
    pub fn search_target_of(&self, i: usize) -> SearchTarget {
        self.nodes[i]
            .bindings
            .iter()
            .filter(|b| {
                b.target_pin.eq_ignore_ascii_case("Action")
                    && b.source_pin.trim().eq_ignore_ascii_case("QuickSearch")
            })
            .find_map(|b| {
                SearchTarget::of_list(&b.source)
                    .or_else(|| {
                        // Element dieses Namens: seine Liste (`link`) bzw. Klasse
                        let k = self.local_index(b.source.trim())?;
                        self.nodes[k]
                            .link
                            .as_deref()
                            .and_then(SearchTarget::of_list)
                    })
                    .or_else(|| self.object_class(&b.source).and_then(SearchTarget::of_list))
            })
            .unwrap_or_else(|| self.default_search_target())
    }

    /// Ohne Bindung (ältere Skins): im Formular der Bibliothek ohne Playlist die Tabelle,
    /// sonst die Playlist (wie bisher).
    fn default_search_target(&self) -> SearchTarget {
        let table = (0..self.nodes.len()).any(|k| {
            self.nodes[k]
                .link
                .as_deref()
                .is_some_and(|l| l.eq_ignore_ascii_case("MLTable"))
        });
        if table && !(0..self.nodes.len()).any(|k| self.is_playlist(k)) {
            SearchTarget::Table
        } else {
            SearchTarget::Playlist
        }
    }

    /// Liste des Suchfelds mit dem Namen `source` (unbekannt: Playlist).
    fn search_target_named(&self, source: &str) -> SearchTarget {
        self.local_index(source.trim())
            .filter(|&k| self.is_search_edit(k))
            .map(|k| self.search_target_of(k))
            .unwrap_or_default()
    }

    /// Zustand der Schnellsuche der Playlist.
    pub fn quick_search(&self) -> &QuickSearch {
        self.quick_search_for(SearchTarget::Playlist)
    }

    /// Zustand der Schnellsuche der Liste `t` (BUG-119).
    pub fn quick_search_for(&self, t: SearchTarget) -> &QuickSearch {
        &self.searches[t.index()]
    }

    /// Liste, deren Suchfeld den Eingabefokus hat (BUG-119).
    pub fn focused_search(&self) -> Option<SearchTarget> {
        SearchTarget::ALL
            .into_iter()
            .find(|t| self.searches[t.index()].focused)
    }

    /// Gibt es ein sichtbares Suchfeld der Liste `t` (auch in eingebetteten Formularen)?
    pub fn has_search_edit_for(&self, t: SearchTarget) -> bool {
        (0..self.nodes.len()).any(|i| {
            self.is_search_edit(i)
                && self.nodes[i].visible
                && !self.nodes[i].rect.is_empty()
                && self.search_target_of(i) == t
        }) || self.docked.iter().any(|d| d.form.has_search_edit_for(t))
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
        self.set_search_text_for(SearchTarget::Playlist, text, cursor)
    }

    /// Wie [`Form::set_search_text`] für die Liste `t` (BUG-119).
    pub fn set_search_text_for(&mut self, t: SearchTarget, text: &str, cursor: usize) -> bool {
        let mut q = self.searches[t.index()].clone();
        let text_changed = q.text != text;
        q.text = text.to_owned();
        q.cursor = cursor.min(q.text.len());
        if q == self.searches[t.index()] {
            return false;
        }
        self.store_search(t, &q, text_changed);
        self.relayout();
        true
    }

    /// Setzt die Markierung im Suchfeld (Anfang `anchor`, Ende an der Schreibmarke; `None` =
    /// keine; BUG-030). Liefert, ob neu zu zeichnen ist.
    pub fn set_search_selection(&mut self, anchor: Option<usize>) -> bool {
        self.set_search_selection_for(SearchTarget::Playlist, anchor)
    }

    /// Wie [`Form::set_search_selection`] für die Liste `t` (BUG-119).
    pub fn set_search_selection_for(&mut self, t: SearchTarget, anchor: Option<usize>) -> bool {
        let cur = &self.searches[t.index()];
        let anchor = anchor
            .map(|a| a.min(cur.text.len()))
            .filter(|&a| a != cur.cursor);
        if cur.anchor == anchor {
            return false;
        }
        let q = QuickSearch {
            anchor,
            ..cur.clone()
        };
        self.store_search(t, &q, false);
        self.relayout();
        true
    }

    /// Markierter Bereich des Suchfelds `i` (Rechteck in Zeilenhöhe) mit den Farben für Fläche
    /// und Schrift: `SelectionColor`/`SelectionTextColor` des Felds, sonst die Vorgaben
    /// (BUG-030).
    pub fn search_selection(&self, i: usize) -> Option<(Rect, u32, u32)> {
        let q = self.quick_search_for(self.search_target_of(i));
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

    /// Setzt oder nimmt den Eingabefokus des Suchfelds der Playlist. Liefert, ob sich etwas
    /// ändert.
    pub fn set_search_focus(&mut self, focused: bool) -> bool {
        self.set_search_focus_for(SearchTarget::Playlist, focused)
    }

    /// Eingabefokus des Suchfelds der Liste `t` setzen bzw. nehmen; mit Fokus verlieren die
    /// Felder der übrigen Listen ihn (BUG-119). Liefert, ob sich etwas ändert.
    pub fn set_search_focus_for(&mut self, t: SearchTarget, focused: bool) -> bool {
        let mut changed = false;
        for o in SearchTarget::ALL {
            let want = if o == t {
                focused
            } else if focused {
                false
            } else {
                continue;
            };
            if self.searches[o.index()].focused != want {
                let q = QuickSearch {
                    focused: want,
                    ..self.searches[o.index()].clone()
                };
                self.store_search(o, &q, false);
                changed = true;
            }
        }
        if changed {
            self.relayout();
        }
        changed
    }

    /// Eingabefokus auf das Suchfeld der Liste `t` (`None`: keins). Liefert, ob sich etwas
    /// ändert.
    pub fn focus_search_field(&mut self, t: Option<SearchTarget>) -> bool {
        match t {
            Some(t) => self.set_search_focus_for(t, true),
            None => {
                let mut changed = false;
                for o in SearchTarget::ALL {
                    changed |= self.set_search_focus_for(o, false);
                }
                changed
            }
        }
    }

    /// Zustand der Liste `t` in dieses und alle eingebetteten Formulare übernehmen; bei
    /// geändertem Text der Playlist die Auswahl der Playlists nachführen.
    fn store_search(&mut self, t: SearchTarget, q: &QuickSearch, text_changed: bool) {
        for d in self.docked.iter_mut().chain(self.undocked.iter_mut()) {
            d.form.store_search(t, q, text_changed);
        }
        self.searches[t.index()] = q.clone();
        if text_changed && t == SearchTarget::Playlist {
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
        let q = self.quick_search_for(self.search_target_named(source));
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
        let q = self.quick_search_for(self.search_target_of(i));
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
        self.search_cancel_target(i).is_some()
    }

    /// Liste des Felds, das der Knopf `i` mit `<SearchEdit>.Cancel` leert (BUG-119: nur
    /// dieses).
    pub(super) fn search_cancel_target(&self, i: usize) -> Option<SearchTarget> {
        self.nodes[i]
            .bindings
            .iter()
            .find(|b| {
                b.target_pin.eq_ignore_ascii_case("Action")
                    && self.is_search_cancel(&b.source, &b.source_pin)
            })
            .map(|b| self.search_target_named(&b.source))
    }

    /// Hat die Liste des Felds `source` Suchtext (Knopf `<source>.Cancel` verfügbar)?
    pub(super) fn search_named_has_text(&self, source: &str) -> bool {
        !self
            .quick_search_for(self.search_target_named(source))
            .text
            .is_empty()
    }
}
