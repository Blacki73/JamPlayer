//! W-7 (`skin-library.md` v0.4 §3c): Filterknopf eines Spaltenkopfs der Bibliothek je
//! Spaltenart – Auswahlliste (Menü, wie N6) für Genre, Labels und Bewertungen, sonst das
//! Aufklappfeld [`crate::filterwin`] (Textfilter bzw. Bereichsfilter). BUG-113: Beides sind
//! Menüfenster (Popups) direkt unter dem Spaltenkopf, links an ihm ausgerichtet; sie schließen
//! bei erneutem Klick auf den Filterknopf, Klick irgendwo außerhalb (auch in dieselbe Tabelle
//! oder ein anderes Fenster), Esc sowie beim Verschieben oder Größenändern des Fensters.
//! Schließen ohne OK verwirft die Änderung.

use jam_render::window::{Anchor, AnchorSide, Key, PointerEvent, PopupEnv, PopupSpec, Reaction};
use jam_render::Surface;

use super::mlwin::{filter_kind, FilterKind, ML_KEY};
use super::FormWindow;
use crate::filterwin::{Action, Filter, FilterPane, Kind};

impl FormWindow {
    /// Aufklappfeld für Spalte `c` an der Stelle `at` (relativ zum Inhalt des Fensters der
    /// Bibliothek: linke Kante des Kopfs, Unterkante der Kopfzeile) öffnen.
    pub fn ml_filter_open_at(&mut self, c: usize, at: (i32, i32)) -> bool {
        if !self.ml_filter_open(c) {
            return false;
        }
        let parent = (!self.ml_embedded()).then_some(ML_KEY);
        if let Some(p) = self.forms.ml.filter_pane.as_mut() {
            p.at = at;
            p.parent = parent;
        }
        true
    }

    /// Aufklappfeld für Spalte `c` öffnen (Text- bzw. Bereichsfilter). `false` bei anderen
    /// Spalten.
    pub fn ml_filter_open(&mut self, c: usize) -> bool {
        let kind = match filter_kind(c) {
            FilterKind::Text => Kind::Text,
            FilterKind::Year => Kind::Year,
            FilterKind::Date => Kind::Date,
            FilterKind::Choice | FilterKind::None => return false,
        };
        let look = self.form.menu_look();
        let ml = &self.forms.ml;
        let st = ml.column_state();
        let at = ml.filter_pane.as_ref().map(|p| (p.at, p.parent));
        let generation = ml.filter_pane.as_ref().map_or(0, |p| p.generation + 1);
        let mut pane = match kind {
            Kind::Text => {
                let values: Vec<String> = ml.filter_values(c).into_iter().map(|(v, _)| v).collect();
                FilterPane::text(
                    look,
                    c,
                    &values,
                    &st.text.get(&c).cloned().unwrap_or_default(),
                )
            }
            _ => FilterPane::range(
                look,
                c,
                kind,
                &st.ranges.get(&c).copied().unwrap_or_default(),
                crate::filterwin::today(),
            ),
        };
        if let Some((a, p)) = at {
            pane.at = a;
            pane.parent = p;
        }
        pane.generation = generation;
        pane.set_skin_colors(self.filter_box_colors());
        self.forms.ml.filter_pane = Some(pane);
        true
    }

    /// Menüfenster des Aufklappfelds (unter X11 in Bildschirmkoordinaten, unter Wayland
    /// als `xdg_popup` mit Grab am Fenster der Bibliothek).
    pub(super) fn filter_popup_spec(&self, env: &PopupEnv) -> Option<PopupSpec> {
        let p = self.forms.ml.filter_pane.as_ref()?;
        let origin = if env.positions {
            self.ml_origin().unwrap_or(env.origin)
        } else {
            env.origin
        };
        let size = p.size();
        Some(PopupSpec {
            pos: (origin.0 + p.at.0, origin.1 + p.at.1),
            size,
            generation: p.generation,
            anchor: Anchor {
                parent: p.parent,
                rect: (p.at.0, p.at.1, 0, 0),
                side: AnchorSide::Below,
            },
        })
    }

    pub(super) fn filter_render(&mut self) -> Option<Surface> {
        self.forms.ml.filter_pane.as_ref()?.render()
    }

    pub(super) fn filter_pointer(&mut self, event: PointerEvent) -> Reaction {
        let Some(p) = self.forms.ml.filter_pane.as_mut() else {
            return Reaction::default();
        };
        let a = p.pointer(event);
        self.filter_action(a)
    }

    pub(super) fn filter_key(&mut self, k: Option<Key>, text: Option<&str>) -> Reaction {
        let m = self.modifiers;
        let Some(p) = self.forms.ml.filter_pane.as_mut() else {
            return Reaction::default();
        };
        let a = p.key(k, text, m);
        self.filter_action(a)
    }

    /// Elternfenster des offenen Aufklappfelds (`None` = keins offen).
    pub(super) fn filter_parent(&self) -> Option<Option<u64>> {
        self.forms.ml.filter_pane.as_ref().map(|p| p.parent)
    }

    /// BUG-113: Druck irgendwo außerhalb des Aufklappfelds (eigene Fenster; unter Wayland
    /// schließt der Compositor das Popup selbst) schließt es ohne weitere Wirkung – auch der
    /// erneute Klick auf den Filterknopf. `None`: kein Druck oder nichts offen.
    pub(super) fn filter_close_on(&mut self, event: PointerEvent) -> Option<Reaction> {
        let press = matches!(
            event,
            PointerEvent::Pressed(..) | PointerEvent::DoubleClicked(..)
        );
        (press && self.filter_open_now()).then(|| self.filter_close())
    }

    pub(super) fn filter_open_now(&self) -> bool {
        self.forms.ml.filter_pane.is_some()
    }

    pub(super) fn filter_close(&mut self) -> Reaction {
        Reaction {
            redraw: self.forms.ml.filter_pane.take().is_some(),
            ..Reaction::default()
        }
    }

    /// Neues Aussehen (Skinwechsel).
    pub(super) fn filter_set_look(&mut self) {
        let look = self.form.menu_look();
        let colors = self.filter_box_colors();
        if let Some(p) = self.forms.ml.filter_pane.as_mut() {
            p.set_look(look);
            p.set_skin_colors(colors);
        }
    }

    /// `skin-library.md` §3d: Farben der Filterliste (`MLTable` › `StyleFilterBox`) aus dem
    /// Bibliotheksfenster bzw. dem Hauptformular (eingebettete Bibliothek).
    pub(super) fn filter_box_colors(&self) -> Option<jam_skin_engine::FilterBoxColors> {
        self.forms
            .library
            .as_ref()
            .and_then(|p| p.form.filter_box_colors())
            .or_else(|| self.form.filter_box_colors())
    }

    /// Bedienung des Dialogs (auch für Tests).
    pub fn filter_action(&mut self, a: Action) -> Reaction {
        match a {
            Action::None => Reaction::default(),
            Action::Redraw => Reaction {
                redraw: true,
                ..Reaction::default()
            },
            Action::Close => self.filter_close(),
            Action::Apply(c, f) => {
                self.forms.ml.filter_pane = None;
                match f {
                    Filter::Text(t) => self.forms.ml.set_text_filter(c, t),
                    Filter::Range(r) => self.forms.ml.set_range_filter(c, r),
                }
                self.ml_filter_applied();
                Reaction {
                    redraw: true,
                    ..Reaction::default()
                }
            }
        }
    }
}
