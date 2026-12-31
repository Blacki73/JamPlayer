//! BUG-115 (`skin-data-providers.md` „Eigene Formulare des Skins als Fenster“): Formulare aus
//! `<forms>` mit `master` und eigener Layoutdatei, die kein Dock-Bereich zeigt und die
//! JamPlayer nicht schon als eigenes Fenster kennt (Equalizer, Infobox, Schnellinfo,
//! Tray-Steuerung, Bibliothek, Playlist), sind eigene Fenster des Skins (M5: `opt` „Skin
//! Settings“).
//!
//! - `<Formular>.Visible` als `Action` schaltet das Fenster um; `.Visible` und `.Active` = 1,
//!   solange es sichtbar ist.
//! - Geöffnet ohne Systemrahmen, mittig über dem Hauptfenster (unter Wayland bestimmt der
//!   Compositor die Lage); verschoben wird es wie die anderen Fenster über freie Flächen.
//! - `RegisterInMenu` = True: Eintrag mit `DisplayName` im Hauptmenü (Haken = sichtbar).
//! - Sichtbarkeit und Lage je Skin (`WindowLayout::skin_windows`); beim ersten Start verborgen.
//! - Provider, Verzeichnis und Farbschema teilt es mit den übrigen Fenstern (BUG-112).

use std::collections::BTreeMap;

use jam_session::state::SkinWindow;
use jam_skin_engine::menu::{Mark, MenuItem};

use super::formwins::{centered, SkinPane};
use super::FormWindow;

/// Fensterschlüssel des ersten eigenen Fensters (weitere fortlaufend).
pub const SKIN_WINDOW_KEY0: u64 = 100;
/// Präfix der Menübefehle (`skinwin:<Formular>`).
pub const MENU_PREFIX: &str = "skinwin:";

/// Gemerkte eigene Fenster je Skin (Dateiname klein → Formular → Zustand).
pub type SkinWindows = BTreeMap<String, BTreeMap<String, SkinWindow>>;

/// Schlüssel des eigenen Fensters `k`.
pub fn key_of(k: usize) -> u64 {
    SKIN_WINDOW_KEY0 + k as u64
}

/// Index zum Fensterschlüssel `key`.
pub fn index_of(key: u64) -> Option<usize> {
    key.checked_sub(SKIN_WINDOW_KEY0).map(|k| k as usize)
}

/// Titel eines eigenen Fensters: `DisplayName` (übersetzt), sonst der Formularname.
pub fn display_name(p: &SkinPane) -> String {
    p.form
        .form_property("DisplayName")
        .map(|d| p.form.localize(d).trim().to_owned())
        .filter(|d| !d.is_empty())
        .unwrap_or_else(|| p.name.clone())
}

impl FormWindow {
    /// Index des eigenen Fensters zum Formularnamen `form` (ohne Groß-/Kleinschreibung und
    /// Endung).
    pub(super) fn skin_window_index(&self, form: &str) -> Option<usize> {
        let stem = jam_skin_format::strip_extension(form.trim()).to_ascii_lowercase();
        self.forms
            .custom
            .iter()
            .position(|p| jam_skin_format::strip_extension(&p.name).to_ascii_lowercase() == stem)
    }

    /// Eigenes Fenster `k` zeigen bzw. verbergen; `true` bei Änderung. Beim ersten Zeigen
    /// mittig über dem Hauptfenster.
    pub fn set_skin_window_open(&mut self, k: usize, open: bool) -> bool {
        let main = self.main_pos.map(|p| (p, self.size));
        let screen = self.forms.screen;
        let Some(p) = self.forms.custom.get_mut(k) else {
            return false;
        };
        if p.open == open {
            return false;
        }
        p.open = open;
        if open && p.pos.is_none() {
            let size = p.size();
            p.pos = Some(match main {
                Some(((x, y), (w, h))) => (
                    x + (w as i32 - size.0 as i32) / 2,
                    y + (h as i32 - size.1 as i32) / 2,
                ),
                None => centered(screen, size),
            });
        }
        p.generation += 1;
        self.update();
        true
    }

    /// Ist das eigene Fenster `k` sichtbar?
    pub fn skin_window_open(&self, k: usize) -> bool {
        self.forms.custom.get(k).is_some_and(|p| p.open)
    }

    /// Einträge der eigenen Fenster mit `RegisterInMenu` = True für das Hauptmenü.
    pub(super) fn skin_window_menu_items(&self) -> Vec<MenuItem> {
        self.forms
            .custom
            .iter()
            .filter(|p| {
                p.form
                    .form_property("RegisterInMenu")
                    .is_some_and(|v| v.trim().eq_ignore_ascii_case("true"))
            })
            .map(|p| {
                MenuItem::new(&format!("{MENU_PREFIX}{}", p.name), &display_name(p))
                    .mark(Mark::Check, p.open)
            })
            .collect()
    }

    /// Menübefehl `skinwin:<Formular>`: Fenster umschalten. `None`: kein solcher Befehl.
    pub(super) fn skin_window_command(&mut self, id: &str) -> Option<bool> {
        let name = id.strip_prefix(MENU_PREFIX)?;
        let k = self.skin_window_index(name)?;
        let open = !self.skin_window_open(k);
        Some(self.set_skin_window_open(k, open))
    }

    /// Gemerkte eigene Fenster mit dem jetzigen Stand des geladenen Skins (zum Speichern).
    pub(super) fn skin_windows_now(&self) -> SkinWindows {
        let mut all = self.skin_windows.clone();
        if let Some(k) = self.skin_key() {
            if !self.forms.custom.is_empty() {
                let m = all.entry(k).or_default();
                for p in &self.forms.custom {
                    m.insert(
                        p.name.clone(),
                        SkinWindow {
                            open: p.open,
                            pos: p.pos,
                        },
                    );
                }
            }
        }
        all
    }

    /// Gemerkte eigene Fenster des geladenen Skins übernehmen (Start, Skinwechsel); ohne
    /// gemerkten Stand verborgen.
    pub(super) fn restore_skin_windows(&mut self) {
        let saved = self
            .skin_key()
            .and_then(|k| self.skin_windows.get(&k))
            .cloned()
            .unwrap_or_default();
        for p in &mut self.forms.custom {
            let s = saved
                .iter()
                .find(|(n, _)| n.eq_ignore_ascii_case(&p.name))
                .map(|(_, s)| *s)
                .unwrap_or_default();
            p.open = s.open;
            p.pos = s.pos;
            p.generation += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testskin;
    use jam_render::window::{PointerButton, PointerEvent, PopupEnv, WindowContent};

    const ENV: PopupEnv = PopupEnv {
        origin: (100, 100),
        screen: (0, 0, 1000, 800),
        positions: true,
        pointer: None,
    };

    /// BUG-115: Der ACS5-Muster-Skin der GUI-Tests hat das eigene Fenster `opt` (nach der
    /// Umwandlung); die bekannten Formulare (Infobox, Schnellinfo …) zählen nicht dazu. Der
    /// Menübefehl schaltet es um, sein Schließen-Knopf verbirgt es.
    #[test]
    fn acs5_sample_has_skin_window() {
        let (skin, _) = super::super::load_skin(&testskin::acs5_skin_window()).unwrap();
        let mut w = FormWindow::load(&skin, super::super::MAIN_FORM, "t".into()).unwrap();
        let names: Vec<&str> = w.forms.custom.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["opt"]);
        w.render(w.size);
        w.moved((200, 100));
        let items = w.skin_window_menu_items();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].text, "Skin Settings");
        w.run_menu_command(&items[0].id);
        let specs = w.extra_windows(&ENV);
        let e = specs.iter().find(|e| e.key == key_of(0)).expect("Fenster");
        assert_eq!(e.size, testskin::SKINWIN_SIZE);
        let (bx, by, bw, bh) = testskin::SKINWIN_CLOSE;
        let (x, y) = (bx + bw / 2, by + bh / 2);
        w.render_extra(key_of(0), testskin::SKINWIN_SIZE);
        w.extra_pointer(key_of(0), PointerEvent::Moved(x, y));
        w.extra_pointer(key_of(0), PointerEvent::Pressed(x, y, PointerButton::Left));
        w.extra_pointer(key_of(0), PointerEvent::Released(x, y, PointerButton::Left));
        assert!(!w.skin_window_open(0), "Schließen-Knopf");
        assert!(w.extra_windows(&ENV).iter().all(|e| e.key != key_of(0)));
    }
}
