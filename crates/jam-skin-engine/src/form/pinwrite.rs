//! H5c (Antwort 451 Nr. 1): Aktionen auf Pins anderer Elemente. Ein Knopf, dessen `Action`
//! an `<Element>.<Pin>` gebunden ist (`Group.ActivePage`, `EQUALIZER.Visible`,
//! `PlaylistTabs.ScrollUp` …), schreibt beim Klick in diesen Pin [UNBESTÄTIGT, Rückfrage 453]:
//!
//! - mit Ausdruck: dessen Ergebnis mit `value` = jetziger Wert des Pins;
//! - ohne Ausdruck: Wahrheitswerte umschalten, `ActivePage` zyklisch um 1 weiter;
//! - Befehls-Pins (`ScrollUp`, `ScrollDown`, `Maximize`, `Minimize`, `Pin`, `Cancel`,
//!   `Close`, `Restore`) sind Befehle des Elements bzw. Formulars.
//!
//! Elemente dieses Formulars schreibt die Engine selbst; Elemente anderer Formulare gehen an
//! [`ActionHandler::set_pin`] (der Player reicht sie an das Fenster weiter, das sie hat), sonst
//! wie Formular-Pins (`InfoBoxWindow.Visible`, `<Formular>.Maximize`) als Aktion
//! `<Quelle>.<Pin>` an [`ActionHandler::execute`].

use super::Form;
use crate::expr::ExprValue;
use crate::providers::Binding;

/// Pins, die als Befehl des Elements bzw. Formulars gelten (kein Wert).
pub(super) const COMMAND_PINS: &[&str] = &[
    "ScrollUp",
    "ScrollDown",
    "Maximize",
    "Minimize",
    "Pin",
    "Cancel",
    "Close",
    "Restore",
];

/// Ist `pin` ein Befehls-Pin?
pub(super) fn is_command_pin(pin: &str) -> bool {
    COMMAND_PINS
        .iter()
        .any(|c| c.eq_ignore_ascii_case(pin.trim()))
}

/// Wohin ein Pin-Binding zeigt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Target {
    /// Objekt dieses Formulars (Index).
    Local(usize),
    /// Objekt eines anderen Formulars (§7.9).
    Foreign,
    /// Ein Formular (Fensterbefehle und -zustände: `Visible`, `Maximize` …).
    Window,
}

impl Form {
    /// Wohin zeigt `source`? `None`: kein Element und kein Formular (Aktion, Provider).
    fn pin_target(&self, source: &str) -> Option<Target> {
        let stem = |s: &str| jam_skin_format::strip_extension(s).to_ascii_lowercase();
        // nur benannte Objekte; verknüpfte Listen über ihren `link` (`MLTable.QuickSearch`,
        // `MLTable.GroupMode`) bleiben Aktionen des Players
        let is_form = stem(&self.name) == stem(source)
            || self.form_names.iter().any(|f| stem(f) == stem(source));
        // ein Objekt mit dem Namen eines Formulars (etwa die Wurzel) steht für das Formular
        if let Some(&k) = self.name_index.get(&source.trim().to_ascii_lowercase()) {
            if !is_form {
                return Some(Target::Local(k));
            }
        }
        if is_form {
            Some(Target::Window)
        } else {
            self.foreign_object(source).map(|_| Target::Foreign)
        }
    }

    /// Wie behandelt ein Klick die Aktion `source.pin` (Diagnose, `--skin-report`; H5c)?
    /// `Some("Pin")`: Wert eines Elements (dieses oder eines anderen Formulars) wird
    /// geschrieben; `Some("Befehl")`: Befehl eines Elements dieses Formulars; `None`: geht als
    /// Aktion `source.pin` an die Aktions-Schnittstelle.
    pub fn pin_action_kind(&self, source: &str, pin: &str) -> Option<&'static str> {
        let pin = pin.trim();
        if pin.is_empty() || pin.eq_ignore_ascii_case("Action") {
            return None;
        }
        if self.is_counter_position(source, pin) {
            return Some("Pin");
        }
        // R2: Knopf an `<Provider>.ContextMenu` öffnet ein Menü
        if pin.eq_ignore_ascii_case("ContextMenu")
            && (crate::PopupMenu::of_provider(source).is_some()
                || self.is_custom_context_menu(source))
        {
            return Some("Menü");
        }
        match self.pin_target(source.trim())? {
            Target::Window => None,
            Target::Local(_) if is_command_pin(pin) => {
                let is = |p: &str| pin.eq_ignore_ascii_case(p);
                (is("ScrollUp") || is("ScrollDown") || self.is_search_cancel(source, pin))
                    .then_some("Befehl")
            }
            Target::Foreign if is_command_pin(pin) => None,
            _ => Some("Pin"),
        }
    }

    /// Klick auf ein Element mit Aktions-Binding `b` auf einen Pin eines Elements bzw.
    /// Formulars. `None`: `b` zeigt auf keinen solchen Pin (weiter als Aktion).
    pub(super) fn element_pin_action(&mut self, b: &Binding) -> Option<bool> {
        let (source, pin) = (b.source.trim().to_owned(), b.source_pin.trim().to_owned());
        if pin.is_empty() || pin.eq_ignore_ascii_case("Action") {
            return None;
        }
        // R2 (BUG-056, M5 `ShowHideArt3.Position`): `Position` eines Zählers des Skins
        // schreiben – mit Ausdruck dessen Ergebnis (`value` = jetzige Position), sonst wie
        // ein Steuersignal um 1 weiter (modulo `Module`) [UNBESTÄTIGT, Rückfrage 488]
        if self.is_counter_position(&source, &pin) {
            let snapshot: Vec<bool> = self.nodes.iter().map(|n| n.visible).collect();
            let current = self
                .source_value(&source, &pin, &snapshot)
                .unwrap_or(ExprValue::Int(0));
            let new = match &b.expression {
                Some(_) => b.apply(current).as_int(),
                None => current.as_int() + 1,
            };
            self.scripts_log(format!("Pin „{source}.{pin}“ ← {new}"));
            self.write_counter(&source, new);
            return Some(true);
        }
        let target = self.pin_target(&source)?;
        if is_command_pin(&pin) {
            return Some(self.element_command(target, &source, &pin));
        }
        let snapshot: Vec<bool> = self.nodes.iter().map(|n| n.visible).collect();
        let shown = pin.eq_ignore_ascii_case("Visible") || pin.eq_ignore_ascii_case("Visibility");
        let current = match target {
            // `Visible` eines Objekts ist seine Sichtbarkeit (wie `Visibility`)
            Target::Local(k) if shown => ExprValue::Int(i64::from(snapshot[k])),
            Target::Foreign if shown => self
                .source_value(&source, "Visibility", &snapshot)
                .unwrap_or(ExprValue::Int(0)),
            _ => self
                .source_value(&source, &pin, &snapshot)
                .unwrap_or(ExprValue::Int(0)),
        };
        let new = match (&b.expression, target) {
            (Some(_), _) => b.apply(current),
            (None, Target::Local(k)) if pin.eq_ignore_ascii_case("ActivePage") => {
                let pages = self.nodes[k].items.len().max(1) as i64;
                ExprValue::Int((current.as_int() + 1).rem_euclid(pages))
            }
            (None, _) if pin.eq_ignore_ascii_case("ActivePage") => {
                ExprValue::Int(current.as_int() + 1)
            }
            (None, _) => ExprValue::Int(i64::from(!current.is_true())),
        };
        self.scripts_log(format!("Pin „{source}.{pin}“ ← {new:?}"));
        Some(match target {
            Target::Local(k) => {
                self.write_local_pin(k, &pin, new);
                true
            }
            Target::Foreign => {
                let done = self
                    .actions
                    .as_ref()
                    .is_some_and(|a| a.set_pin(&source, &pin, &new));
                done || self.execute_action(&format!("{source}.{pin}"))
            }
            // Fensterzustände schaltet der Player (`InfoBoxWindow.Visible` …)
            Target::Window => self.execute_action(&format!("{source}.{pin}")),
        })
    }

    /// Ist `source.pin` die `Position` eines Zählers des Skins (`LogicalOperatorCounter`,
    /// `ScriptableOperatorCounter` ohne Binding auf `Position`)?
    /// `Position` eines Zählers des Skins. BUG-118: auch mit Binding auf `Position`
    /// (`ScriptableOperatorCounter`, M5) – vorher wurde das Schreiben dort übergangen.
    fn is_counter_position(&self, source: &str, pin: &str) -> bool {
        pin.trim().eq_ignore_ascii_case("Position")
            && self
                .skin_provider(source.trim())
                .is_some_and(|p| matches!(p.state, crate::providers::ProviderState::Counter { .. }))
    }

    /// Wert der Quelle des Bindings auf `Position` eines Zählers (`None` ohne Binding).
    pub(super) fn counter_source_value(&self, name: &str) -> Option<i64> {
        let p = self.skin_provider(name)?;
        if !(p.is_scriptable() && p.input("Position").is_some()) {
            return None;
        }
        let snapshot: Vec<bool> = self.nodes.iter().map(|n| n.visible).collect();
        Some(self.provider_input(p, "Position", &snapshot, 0)?.as_int())
    }

    /// BUG-118: Gebundene Zähler, deren Quelle sich seit dem Schreiben geändert hat, folgen
    /// wieder der Quelle (die geschriebene Position verfällt).
    pub(super) fn release_held_counters(&mut self) {
        let held: Vec<(String, i64)> = self
            .providers
            .iter()
            .filter_map(|p| match p.state {
                crate::providers::ProviderState::Counter {
                    held: Some(h),
                    module,
                    ..
                } => Some((p.name.clone(), h.rem_euclid(module))),
                _ => None,
            })
            .collect();
        for (name, h) in held {
            let module = match self.providers.get(&name).map(|p| &p.state) {
                Some(crate::providers::ProviderState::Counter { module, .. }) => *module,
                _ => continue,
            };
            let now = self
                .counter_source_value(&name)
                .map(|v| v.rem_euclid(module));
            if now != Some(h) {
                self.providers.hold(&name, None);
            }
        }
    }

    /// Position `v` eines Zählers schreiben (BUG-118: bei gebundenem Zähler mit dem jetzigen
    /// Wert der Quelle) und für die übrigen Formulare merken.
    pub(super) fn write_counter(&mut self, name: &str, v: i64) {
        let src = self.counter_source_value(name);
        self.update_providers(|p| {
            p.set_position(name, v);
            p.hold(name, src);
        });
        self.note_counter_change(name);
    }

    /// Befehls-Pin `pin` des Elements bzw. Formulars `source`.
    fn element_command(&mut self, target: Target, source: &str, pin: &str) -> bool {
        let is = |p: &str| pin.eq_ignore_ascii_case(p);
        if let Target::Local(k) = target {
            // `<SearchEdit>.Cancel` leert das Feld (V4, wie bisher in `press_action`)
            if is("Cancel") && self.is_search_cancel(source, pin) {
                return true;
            }
            // Listen blättern um eine Raste; Registerleisten passen immer ganz (v0.5/v0.10,
            // nichts zu blättern)
            if is("ScrollUp") || is("ScrollDown") {
                let r = self.nodes[k].rect;
                let notches = if is("ScrollUp") { 1.0 } else { -1.0 };
                if self.is_playlist(k) || self.is_library_list(k) {
                    self.wheel(r.x + r.w / 2, r.y + r.h / 2, notches);
                }
                return true;
            }
        }
        self.execute_action(&format!("{source}.{pin}"))
    }

    /// Schreibt `value` in den Pin `pin` des Objekts `k` dieses Formulars:
    /// `Visible`/`Visibility` setzen seine Sichtbarkeit, `ActivePage` zeigt nur das Kind mit
    /// diesem Index, andere Pins liefern danach diesen Wert als Quelle.
    fn write_local_pin(&mut self, k: usize, pin: &str, value: ExprValue) {
        let is = |p: &str| pin.eq_ignore_ascii_case(p);
        if is("Visible") || is("Visibility") {
            self.vis_override.insert(k, value.is_true());
        } else if is("ActivePage") {
            let items = self.nodes[k].items.clone();
            if !items.is_empty() {
                let page = value.as_int().rem_euclid(items.len() as i64) as usize;
                for (j, c) in items.into_iter().enumerate() {
                    self.vis_override.insert(c, j == page);
                }
                self.pin_writes
                    .insert(pin_key(k, pin), ExprValue::Int(page as i64));
            }
        } else {
            self.pin_writes.insert(pin_key(k, pin), value);
        }
        self.refresh_bindings();
    }

    /// Geschriebener bzw. abgeleiteter Wert des Pins `pin` von Objekt `k` (H5c): ein per
    /// Klick geschriebener Wert, sonst `ActivePage` = Index des ersten sichtbaren Kindes.
    pub(super) fn written_pin(&self, k: usize, pin: &str, snapshot: &[bool]) -> Option<ExprValue> {
        if let Some(v) = self.pin_writes.get(&pin_key(k, pin)) {
            return Some(v.clone());
        }
        if pin.eq_ignore_ascii_case("ActivePage") {
            let items = &self.nodes[k].items;
            if !items.is_empty() {
                let page = items.iter().position(|&c| snapshot[c]).unwrap_or(0);
                return Some(ExprValue::Int(page as i64));
            }
        }
        None
    }

    /// Schreibt `value` in den Pin `pin` des Objekts `source` dieses oder eines eingebetteten
    /// Formulars (für Pins, die ein anderes Fenster per Klick setzt, H5c). Liefert, ob es das
    /// Objekt gab. Danach [`Form::layout`] bzw. [`Form::render`].
    pub fn write_pin(&mut self, source: &str, pin: &str, value: &ExprValue) -> bool {
        // BUG-112: `Position` eines Zählers des Skins (Menüeintrag „Light“ …)
        if self.is_counter_position(source, pin) {
            let source = source.trim().to_owned();
            let v = value.as_int();
            self.scripts_log(format!("Pin „{source}.Position“ ← {v}"));
            self.write_counter(&source, v);
            return true;
        }
        if let Some(k) = self.local_index(source) {
            self.write_local_pin(k, pin, value.clone());
            return true;
        }
        let mut docked = std::mem::take(&mut self.docked);
        let done = docked
            .iter_mut()
            .any(|d| d.form.write_pin(source, pin, value));
        self.docked = docked;
        if done {
            self.refresh_bindings();
        }
        done
    }
}

impl Form {
    /// BUG-112: neue Position des Zählers `name` für die übrigen Formulare merken.
    pub(super) fn note_counter_change(&mut self, name: &str) {
        let pos = self.providers().get(name).and_then(|p| match p.state {
            crate::providers::ProviderState::Counter { position, .. } => Some(position),
            _ => None,
        });
        if let Some(v) = pos {
            self.shared.note_counter(name, v);
        }
    }
}

fn pin_key(k: usize, pin: &str) -> (usize, String) {
    (k, pin.trim().to_ascii_lowercase())
}
