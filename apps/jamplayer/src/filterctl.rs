//! W-7 (`skin-library.md` v0.3 §3c): Filterknopf eines Spaltenkopfs der Bibliothek je
//! Spaltenart – Auswahlliste (Menü, wie N6) für Genre, Labels und Bewertungen, sonst der Dialog
//! [`crate::filterwin`] als weiteres Fenster (Textfilter bzw. Bereichsfilter).

use jam_render::window::{ExtraSpec, Key, PointerEvent, PopupEnv, Reaction};
use jam_render::Surface;

use super::mlwin::{filter_kind, FilterKind};
use super::FormWindow;
use crate::filterwin::{Action, Filter, FilterPane, Kind, FILTER_KEY};
use crate::i18n::trf;

/// Abstand zum Hauptfenster beim ersten Öffnen.
const FILTER_OFFSET: (i32, i32) = (120, 80);

impl FormWindow {
    /// Dialog für Spalte `c` öffnen (Text- bzw. Bereichsfilter). `false` bei anderen Spalten.
    pub fn ml_filter_open(&mut self, c: usize) -> bool {
        let kind = match filter_kind(c) {
            FilterKind::Text => Kind::Text,
            FilterKind::Year => Kind::Year,
            FilterKind::Date => Kind::Date,
            FilterKind::Choice | FilterKind::None => return false,
        };
        let title = crate::i18n::engine_texts(crate::i18n::lang())
            .columns
            .get(c)
            .cloned()
            .unwrap_or_default();
        let look = self.form.menu_look();
        let ml = &self.forms.ml;
        let st = ml.column_state();
        let pos = ml.filter_pane.as_ref().and_then(|p| p.pos);
        let generation = ml.filter_pane.as_ref().map_or(0, |p| p.generation + 1);
        let mut pane = match kind {
            Kind::Text => {
                let values: Vec<String> = ml.filter_values(c).into_iter().map(|(v, _)| v).collect();
                FilterPane::text(
                    look,
                    c,
                    &title,
                    &values,
                    &st.text.get(&c).cloned().unwrap_or_default(),
                )
            }
            _ => FilterPane::range(
                look,
                c,
                &title,
                kind,
                &st.ranges.get(&c).copied().unwrap_or_default(),
                crate::filterwin::today(),
            ),
        };
        pane.pos = pos;
        pane.generation = generation;
        pane.set_skin_colors(self.filter_box_colors());
        self.forms.ml.filter_pane = Some(pane);
        true
    }

    pub(super) fn filter_specs(&self, env: &PopupEnv) -> Vec<ExtraSpec> {
        let Some(p) = self.forms.ml.filter_pane.as_ref() else {
            return Vec::new();
        };
        let origin = self.main_pos.unwrap_or(env.origin);
        let pos = p
            .pos
            .unwrap_or((origin.0 + FILTER_OFFSET.0, origin.1 + FILTER_OFFSET.1));
        let size = p.size();
        vec![ExtraSpec {
            key: FILTER_KEY,
            title: format!(
                "{} – JAM|Player",
                trf("ml.filter.title", &[("col", &p.title)])
            ),
            size,
            pos: Some(pos),
            generation: p.generation,
            min_size: size,
            max_size: (Some(size.0), Some(size.1)),
            ..ExtraSpec::default()
        }]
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

    pub(super) fn filter_moved(&mut self, pos: (i32, i32)) {
        if let Some(p) = self.forms.ml.filter_pane.as_mut() {
            p.pos = Some(pos);
        }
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
            Action::Drag => Reaction {
                start_drag: true,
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
