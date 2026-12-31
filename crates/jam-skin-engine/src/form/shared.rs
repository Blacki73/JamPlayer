//! BUG-112 (`skin-library.md` §3d): Zustand, den alle Formulare eines Skins teilen – Positionen
//! der Zähler des Skins (Menüeintrag, Knopf; gespeichert je Skin) und Verzeichniseinträge, die
//! ein Skript geändert hat (`FindResource(…).Set(…)`, Farbschema). Jedes Formular hat eigene
//! Kopien von Providern und Verzeichnis; der Player gleicht sie hierüber ab.

use super::Form;
use crate::providers::ProviderState;
use crate::resources::ResourceEntry;

/// Änderungen eines Formulars für die übrigen Formulare des Skins.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SharedChanges {
    /// Zähler, deren Position die Bedienung gesetzt hat (Name, Position).
    pub counters: Vec<(String, i64)>,
    /// Von Skripten geänderte Verzeichniseinträge (neuester Stand je ID).
    pub resources: Vec<ResourceEntry>,
    /// BUG-129: Eigenschaften von Elementen eines anderen Fensters, die ein Skript gesetzt hat
    /// (Element, Eigenschaft, Wert als Text).
    pub elements: Vec<(String, String, String)>,
    /// BUG-137: Eigenschaften von Formularen, die ein Skript gesetzt hat (Formular,
    /// Eigenschaft, Wert als Text; `Visible`, `RegisterInMenu`).
    pub forms: Vec<(String, String, String)>,
    /// BUG-137: Methoden `Dock`/`Undock` an Formularen (Formular, Methode); führt der Player aus.
    pub form_calls: Vec<(String, String)>,
}

impl SharedChanges {
    /// Nichts geändert?
    pub fn is_empty(&self) -> bool {
        self.counters.is_empty()
            && self.resources.is_empty()
            && self.elements.is_empty()
            && self.forms.is_empty()
            && self.form_calls.is_empty()
    }

    /// `other` anhängen (spätere Werte gelten).
    pub fn extend(&mut self, other: SharedChanges) {
        for (n, v) in other.counters {
            self.note_counter(&n, v);
        }
        for e in other.resources {
            self.note_resource(e);
        }
        for (n, p, v) in other.elements {
            self.note_element(&n, &p, &v);
        }
        for (n, p, v) in other.forms {
            self.note_form(&n, &p, &v);
        }
        self.form_calls.extend(other.form_calls);
    }

    pub(super) fn note_form(&mut self, form: &str, prop: &str, value: &str) {
        self.forms
            .retain(|(n, p, _)| !(n.eq_ignore_ascii_case(form) && p.eq_ignore_ascii_case(prop)));
        self.forms
            .push((form.to_owned(), prop.to_owned(), value.to_owned()));
    }

    pub(super) fn note_form_call(&mut self, form: &str, method: &str) {
        self.form_calls.push((form.to_owned(), method.to_owned()));
    }

    pub(super) fn note_element(&mut self, name: &str, prop: &str, value: &str) {
        self.elements
            .retain(|(n, p, _)| !(n.eq_ignore_ascii_case(name) && p.eq_ignore_ascii_case(prop)));
        self.elements
            .push((name.to_owned(), prop.to_owned(), value.to_owned()));
    }

    pub(super) fn note_counter(&mut self, name: &str, v: i64) {
        self.counters.retain(|(n, _)| !n.eq_ignore_ascii_case(name));
        self.counters.push((name.to_owned(), v));
    }

    pub(super) fn note_resource(&mut self, e: ResourceEntry) {
        self.resources.retain(|x| x.id != e.id);
        self.resources.push(e);
    }
}

impl Form {
    /// Geteilte Änderungen seit dem letzten Aufruf (dieses und eingebettete Formulare).
    pub fn take_shared_changes(&mut self) -> SharedChanges {
        let mut out = std::mem::take(&mut self.shared);
        for d in self.docked.iter_mut().chain(self.undocked.iter_mut()) {
            out.extend(d.form.take_shared_changes());
        }
        out
    }

    /// Übernimmt geteilte Änderungen (dieses und eingebettete Formulare): Zähler, die es hier
    /// gibt, bekommen die Position; Verzeichniseinträge werden ersetzt. Die Skripte der
    /// Zähler laufen beim nächsten [`Form::layout`]. Liefert, ob sich etwas geändert hat; die
    /// Änderungen gelten nicht als eigene (kein Echo über [`Form::take_shared_changes`]).
    pub fn apply_shared_changes(&mut self, c: &SharedChanges) -> bool {
        let mut changed = false;
        for (name, v) in &c.counters {
            // angezeigter Wert (bei gebundenem Zähler ggf. der der Quelle, BUG-118)
            let is_counter = self
                .providers
                .get(name)
                .is_some_and(|p| matches!(p.state, ProviderState::Counter { .. }));
            let now = is_counter
                .then(|| self.pin_value(name, "Position").map(|v| v.as_int()))
                .flatten();
            // BUG-118: auch gebundene Zähler (dort gilt der Wert, bis sich die Quelle ändert)
            if now.is_some_and(|p| p != *v) {
                let src = self.counter_source_value(name);
                self.update_providers(|p| {
                    p.set_position(name, *v);
                    p.hold(name, src);
                });
                changed = true;
            }
        }
        // BUG-129: Element-Eigenschaften aus Skripten anderer Fenster
        for (name, prop, value) in &c.elements {
            changed |= self.apply_element_write(name, prop, value);
        }
        // BUG-137: Formular-Eigenschaften – `RegisterInMenu` am eigenen Formular, `Visible` an
        // einem hier eingebetteten
        for (form, prop, value) in &c.forms {
            changed |= self.apply_form_write(form, prop, value);
        }
        if !c.resources.is_empty() {
            self.resources.begin_update();
            for e in &c.resources {
                if self.resources.get(&e.id) != Some(e) {
                    self.resources.set(e.clone());
                    changed = true;
                }
            }
            self.resources.end_update();
        }
        let mut docked = std::mem::take(&mut self.docked);
        let mut undocked = std::mem::take(&mut self.undocked);
        for d in docked.iter_mut().chain(undocked.iter_mut()) {
            changed |= d.form.apply_shared_changes(c);
        }
        self.docked = docked;
        self.undocked = undocked;
        if changed {
            self.refresh_bindings();
        }
        changed
    }

    /// Positionen der Zähler des Skins, die die Bedienung setzt (`LogicalOperatorCounter`,
    /// `ScriptableOperatorCounter` ohne Binding auf `Position`), dieses und eingebetteter
    /// Formulare; zum Speichern je Skin (§3d).
    pub fn counter_positions(&self) -> Vec<(String, i64)> {
        let mut out: Vec<(String, i64)> = Vec::new();
        for p in self.providers.iter() {
            if let ProviderState::Counter { position, .. } = p.state {
                if self.user_counter(&p.name)
                    && !out.iter().any(|(n, _)| n.eq_ignore_ascii_case(&p.name))
                {
                    out.push((p.name.clone(), position));
                }
            }
        }
        for d in self.docked.iter().chain(self.undocked.iter()) {
            for (n, v) in d.form.counter_positions() {
                if !out.iter().any(|(m, _)| m.eq_ignore_ascii_case(&n)) {
                    out.push((n, v));
                }
            }
        }
        out
    }

    /// Zähler, dessen Position die Bedienung setzt: ohne Binding auf `Position`, oder
    /// gebunden und von der Bedienung geschrieben (BUG-118).
    fn user_counter(&self, name: &str) -> bool {
        self.providers.get(name).is_some_and(|p| match p.state {
            ProviderState::Counter { held, .. } => {
                !(p.is_scriptable() && p.input("Position").is_some()) || held.is_some()
            }
            _ => false,
        })
    }
}
