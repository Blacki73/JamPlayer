//! Antwort 548 (`skin-library.md` §3d): Kontextmenü eines Providers der Klasse
//! `CustomContextMenu` (Farbschema-Menü `ThemeSwitcherMenu`).
//!
//! - Einträge `<items><item>` mit `Caption`, `RadioItem`, `RadioGroupIndex`, `Glyph` und den
//!   Bindungen `Action` (Klick schreibt den Wert des Ausdrucks in den Quell-Pin), `State`
//!   (gewählt, solange der Ausdruck wahr ist; `Value` = Quellwert) und `Accessibility`
//!   (bedienbar, solange wahr).
//! - Ein Knopf mit `<Menü>.ContextMenu → ContextMenu` öffnet das Menü beim Rechtsklick; sein
//!   Linksklick behält die eigene `Action` (ohne `Action` öffnet auch der Linksklick das Menü).
//!   Das geöffnete Menü merkt sich das oberste Formular, bis ein Eintrag gewählt wird.

use super::Form;
use crate::expr::ExprValue;
use crate::providers::Binding;

/// Ein Eintrag des geöffneten `CustomContextMenu` zur Anzeige.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomMenuEntry {
    /// Beschriftung (`Caption`, `@Lng:N;` ersetzt)
    pub caption: String,
    /// Radio-Eintrag (`RadioItem`)
    pub radio: bool,
    /// `RadioGroupIndex`
    pub group: i64,
    /// gewählt (`State` wahr)
    pub checked: bool,
    /// bedienbar (`Accessibility` nicht 0)
    pub enabled: bool,
    /// `Glyph` (Bildname)
    pub glyph: Option<String>,
    /// BUG-114: `Caption` = `-` ist eine Trennlinie
    pub separator: bool,
}

impl Form {
    /// Name des `CustomContextMenu`, an dessen `ContextMenu` Knopf `k` gebunden ist.
    pub(super) fn custom_menu_of(&self, k: usize) -> Option<String> {
        self.nodes[k]
            .bindings
            .iter()
            .find(|b| {
                b.source_pin.trim().eq_ignore_ascii_case("ContextMenu")
                    && self.is_custom_context_menu(&b.source)
            })
            .map(|b| b.source.trim().to_owned())
    }

    /// Merkt das `CustomContextMenu` `name` des Formulars am Weg `forms` als geöffnet.
    pub(super) fn note_custom_menu(&mut self, forms: &[usize], name: String) {
        self.custom_menu = Some((forms.to_vec(), name));
    }

    /// Name des zuletzt geöffneten `CustomContextMenu` (für die Diagnose und Tests).
    pub fn open_custom_menu(&self) -> Option<&str> {
        self.custom_menu.as_ref().map(|(_, n)| n.as_str())
    }

    /// Wert einer Bindung eines Eintrags (`Value` = Quellwert durch den Ausdruck).
    fn item_value(&self, b: &Binding) -> Option<ExprValue> {
        let snapshot: Vec<bool> = self.nodes.iter().map(|n| n.visible).collect();
        self.source_value(&b.source, &b.source_pin, &snapshot)
            .map(|v| b.apply(v))
    }

    fn item_bool(&self, bindings: &[Binding], pin: &str) -> Option<bool> {
        bindings
            .iter()
            .rev()
            .filter(|b| b.target_pin.eq_ignore_ascii_case(pin))
            .find_map(|b| self.item_value(b))
            .map(|v| v.is_true())
    }

    /// Einträge des Menüs `name` dieses Formulars.
    pub fn custom_menu_entries_of(&self, name: &str) -> Vec<CustomMenuEntry> {
        let Some(p) = self.providers.get(name.trim()) else {
            return Vec::new();
        };
        p.items
            .iter()
            .map(|it| CustomMenuEntry {
                caption: self.localization.localize(&it.caption),
                radio: it.radio,
                group: it.group,
                checked: self.item_bool(&it.bindings, "State").unwrap_or(false),
                enabled: self
                    .item_bool(&it.bindings, "Accessibility")
                    .unwrap_or(true),
                glyph: it.glyph.clone(),
                separator: it.caption.trim() == "-",
            })
            .collect()
    }

    /// Einträge des geöffneten `CustomContextMenu` (leer, wenn keins offen ist).
    pub fn custom_menu_entries(&self) -> Vec<CustomMenuEntry> {
        let Some((forms, name)) = &self.custom_menu else {
            return Vec::new();
        };
        self.target_form(forms)
            .map(|f| f.custom_menu_entries_of(name))
            .unwrap_or_default()
    }

    /// Eintrag `i` des Menüs `name` dieses Formulars wählen: die `Action`-Bindung schreibt den
    /// Wert ihres Ausdrucks in den Quell-Pin (Zähler, Pin eines Elements), sonst geht sie als
    /// Aktion an den Player. Liefert, ob etwas geschah.
    pub fn custom_menu_choose_of(&mut self, name: &str, i: usize) -> bool {
        let Some(it) = self
            .providers
            .get(name.trim())
            .and_then(|p| p.items.get(i))
            .cloned()
        else {
            return false;
        };
        if it.caption.trim() == "-"
            || !self
                .item_bool(&it.bindings, "Accessibility")
                .unwrap_or(true)
        {
            return false;
        }
        let Some(b) =
            it.bindings.iter().rev().find(|b| {
                b.target_pin.eq_ignore_ascii_case("Action") && !b.source.trim().is_empty()
            })
        else {
            return false;
        };
        if self.element_pin_action(b).is_some() {
            self.relayout();
            return true;
        }
        let (s, p) = (b.source.trim(), b.source_pin.trim());
        let action = if p.is_empty() || p.eq_ignore_ascii_case("Action") {
            s.to_owned()
        } else {
            format!("{s}.{p}")
        };
        self.execute_action(&action);
        self.relayout();
        true
    }

    /// Eintrag `i` des geöffneten `CustomContextMenu` wählen (schließt es).
    pub fn custom_menu_choose(&mut self, i: usize) -> bool {
        let Some((forms, name)) = self.custom_menu.take() else {
            return false;
        };
        let done = self
            .target_form_mut(&forms)
            .is_some_and(|f| f.custom_menu_choose_of(&name, i));
        if done {
            self.refresh_bindings();
        }
        done
    }
}
