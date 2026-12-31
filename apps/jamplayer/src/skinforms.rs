//! BUG-115 (`skin-data-providers.md` „Eigene Formulare des Skins als Fenster“): Formulare aus
//! `<forms>` mit `master` und eigener Layoutdatei, die kein Dock-Bereich zeigt und die
//! JamPlayer nicht schon als eigenes Fenster kennt (Equalizer, Infobox, Schnellinfo,
//! Tray-Steuerung, Bibliothek, Playlist), sind eigene Fenster des Skins (M5: `opt` „Skin
//! Settings“).
//!
//! - `<Formular>.Visible` als `Action` schaltet das Fenster um; `.Visible` und `.Active` = 1,
//!   solange es sichtbar ist.
//! - Geöffnet ohne Systemrahmen in der Mindestgröße des Layouts (BUG-116: der Inhalt eines
//!   `LayoutScrollView` zählt nicht), mittig über dem Hauptfenster und ganz im Bildschirm
//!   (unter Wayland bestimmt der Compositor die Lage, das Hauptfenster ist Elternfenster);
//!   verschoben wird es wie die anderen Fenster über freie Flächen.
//! - `RegisterInMenu` = True: Eintrag mit `DisplayName` im Hauptmenü (Haken = sichtbar).
//! - Sichtbarkeit und Lage je Skin (`WindowLayout::skin_windows`); beim ersten Start sichtbar,
//!   außer `InitialVisible` = False (BUG-116, `skin-data-providers.md` v0.8).
//! - Provider, Verzeichnis und Farbschema teilt es mit den übrigen Fenstern (BUG-112).

use std::collections::BTreeMap;

use jam_session::state::SkinWindow;
use jam_skin_engine::menu::{Mark, MenuItem};

use super::formwins::{centered, clamp_into, SkinPane};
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

/// Beim ersten Start sichtbar? `InitialVisible` fehlt oder ist nicht `False` (v0.8).
pub fn initially_visible(p: &SkinPane) -> bool {
    !p.form
        .form_property("InitialVisible")
        .is_some_and(|v| v.trim().eq_ignore_ascii_case("false"))
}

impl FormWindow {
    /// Erste Lage eines eigenen Fensters der Größe `size`: mittig über dem Hauptfenster (ohne
    /// bekannte Lage mittig im Bildschirm), ganz im Bildschirm (BUG-116). Unter Wayland
    /// wertet der Compositor sie nicht aus.
    pub(super) fn skin_window_first_pos(&self, size: (u32, u32)) -> (i32, i32) {
        let screen = self.forms.screen;
        // Lage des Hauptfensters: gemeldet, sonst aus der Fensterschicht (`PopupEnv::origin`)
        let main = self
            .main_pos
            .or_else(|| (screen.2 > 0).then_some(self.forms.origin));
        let (x, y) = match main {
            Some((x, y)) => {
                let (w, h) = self.size;
                (
                    x + (w as i32 - size.0 as i32) / 2,
                    y + (h as i32 - size.1 as i32) / 2,
                )
            }
            None => centered(screen, size),
        };
        let (sx, sy, sw, sh) = screen;
        if sw == 0 || sh == 0 {
            return (x, y);
        }
        (clamp_into(x, size.0, sx, sw), clamp_into(y, size.1, sy, sh))
    }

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
        let Some(size) = self.forms.custom.get(k).map(SkinPane::size) else {
            return false;
        };
        let first = self.skin_window_first_pos(size);
        let Some(p) = self.forms.custom.get_mut(k) else {
            return false;
        };
        if p.open == open {
            return false;
        }
        p.open = open;
        if open && p.pos.is_none() {
            p.pos = Some(first);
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
    /// gemerkten Stand nach `InitialVisible` (fehlt = sichtbar), Lage beim ersten Zeigen.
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
                .unwrap_or(SkinWindow {
                    open: initially_visible(p),
                    pos: None,
                });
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

    /// BUG-115/116: Der ACS5-Muster-Skin der GUI-Tests hat das eigene Fenster `opt` (nach der
    /// Umwandlung); die bekannten Formulare (Infobox, Schnellinfo …) zählen nicht dazu. Ohne
    /// `InitialVisible` ist es beim ersten Start sichtbar (v0.8), mittig über dem Hauptfenster;
    /// sein Schließen-Knopf verbirgt es, der Menübefehl zeigt es wieder.
    #[test]
    fn acs5_sample_has_skin_window() {
        let (skin, _) = super::super::load_skin(&testskin::acs5_skin_window()).unwrap();
        let mut w = FormWindow::load(&skin, super::super::MAIN_FORM, "t".into()).unwrap();
        let names: Vec<&str> = w.forms.custom.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["opt"]);
        assert!(w.skin_window_open(0), "ohne InitialVisible sichtbar");
        w.render(w.size);
        w.moved((200, 100));
        let specs = w.extra_windows(&ENV);
        let e = specs.iter().find(|e| e.key == key_of(0)).expect("Fenster");
        // BUG-116: Größe aus der Textur, der 180 Pixel hohe Inhalt der Ansicht zählt nicht
        assert_eq!(e.size, testskin::SKINWIN_SIZE);
        assert!(e.transient, "Wayland: Hauptfenster als Elternfenster");
        // BUG-117: Symbol ohne Schrift zeichnet nichts, Deckkraft 10 fast unsichtbar
        let s = w.render_extra(key_of(0), testskin::SKINWIN_SIZE).unwrap();
        let at = |(x, y, w, h): (i32, i32, i32, i32)| {
            let rgba = s.to_rgba();
            let k = (((y + h / 2) as u32 * s.width() + (x + w / 2) as u32) * 4) as usize;
            [rgba[k], rgba[k + 1], rgba[k + 2]]
        };
        // `px` legt BGRA ab, `to_rgba` liefert RGB
        let b = testskin::SKINWIN_BG;
        let bg = [b[2], b[1], b[0]];
        assert_eq!(at(testskin::SKINWIN_ICON), bg, "kein Symbol");
        let faint = at(testskin::SKINWIN_FAINT);
        for (c, b) in faint.iter().zip(&bg) {
            let want = u32::from(*b) * 245 / 255;
            assert!(
                u32::from(*c).abs_diff(want) <= 1,
                "{faint:?} statt ≈ 96 % von {bg:?}"
            );
        }
        let (mw, mh) = w.size;
        let (sw, sh) = testskin::SKINWIN_SIZE;
        assert_eq!(
            e.pos,
            Some((
                200 + (mw as i32 - sw as i32) / 2,
                100 + (mh as i32 - sh as i32) / 2
            ))
        );
        let (bx, by, bw, bh) = testskin::SKINWIN_CLOSE;
        let (x, y) = (bx + bw / 2, by + bh / 2);
        w.render_extra(key_of(0), testskin::SKINWIN_SIZE);
        w.extra_pointer(key_of(0), PointerEvent::Moved(x, y));
        w.extra_pointer(key_of(0), PointerEvent::Pressed(x, y, PointerButton::Left));
        w.extra_pointer(key_of(0), PointerEvent::Released(x, y, PointerButton::Left));
        assert!(!w.skin_window_open(0), "Schließen-Knopf");
        assert!(w.extra_windows(&ENV).iter().all(|e| e.key != key_of(0)));
        let items = w.skin_window_menu_items();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].text, "Skin Settings");
        w.run_menu_command(&items[0].id);
        assert!(w.extra_windows(&ENV).iter().any(|e| e.key == key_of(0)));
    }

    /// BUG-116: Die erste Lage liegt ganz im Bildschirm (Hauptfenster am Rand bzw. Fenster
    /// höher als der Bildschirm: an den Rand geschoben, oben links zuerst).
    #[test]
    fn first_position_inside_screen() {
        let (skin, _) = super::super::load_skin(&testskin::acs5_skin_window()).unwrap();
        let mut w = FormWindow::load(&skin, super::super::MAIN_FORM, "t".into()).unwrap();
        w.render(w.size);
        w.extra_windows(&ENV);
        let (sw, sh) = testskin::SKINWIN_SIZE;
        // Hauptfenster unten rechts teils außerhalb
        w.moved((950, 780));
        assert_eq!(
            w.skin_window_first_pos((sw, sh)),
            (1000 - sw as i32, 800 - sh as i32)
        );
        // oben links außerhalb
        w.moved((-200, -300));
        assert_eq!(w.skin_window_first_pos((sw, sh)), (0, 0));
        // höher als der Bildschirm (wie M5 vorher mit 1211): Oberkante im Bildschirm
        w.moved((300, 200));
        assert_eq!(w.skin_window_first_pos((314, 1211)).1, 0);
    }

    /// BUG-118 (M5 „Skin Settings“): Radioknöpfe im ScrollView des eigenen Fensters
    /// (`LayoutContainer31` › `LayoutScrollView` › Block › `Panel` › `Button`, darüber das
    /// Rahmen-Panel „…line“ mit `HitTestMode` 2) reagieren auf Klicks ins durchsichtige Innere,
    /// nicht auf Klicks auf den deckenden Rahmen; nach dem Rollen mit dem Mausrad liegt der
    /// Treffer an der verschobenen Stelle.
    /// Die Marken für Position 1 bzw. 2 zeigen das Ergebnis im Fenster.
    #[test]
    fn radio_buttons_in_scroll_view_react() {
        let (skin, _) = super::super::load_skin(&testskin::acs5_skin_window()).unwrap();
        let mut w = FormWindow::load(&skin, super::super::MAIN_FORM, "t".into()).unwrap();
        w.render(w.size);
        w.update();
        w.extra_windows(&ENV);
        let key = key_of(0);
        let size = testskin::SKINWIN_SIZE;
        w.render_extra(key, size);
        let click = |w: &mut FormWindow, (x, y): (i32, i32)| {
            w.extra_pointer(key, PointerEvent::Moved(x, y));
            w.extra_pointer(key, PointerEvent::Pressed(x, y, PointerButton::Left));
            w.extra_pointer(key, PointerEvent::Released(x, y, PointerButton::Left));
            w.render_extra(key, size).unwrap()
        };
        let pos = |w: &FormWindow| w.form.pin_value("ThemeController", "Position");
        let mark = |s: &jam_render::Surface, k: usize| {
            let (x, y, mw, mh) = testskin::SKINWIN_MARKS[k];
            let c = testskin::SKINWIN_MARK_COLORS[k];
            let rgba = s.to_rgba();
            let i = (((y + mh / 2) as u32 * s.width() + (x + mw / 2) as u32) * 4) as usize;
            rgba[i..i + 3] == [c[2], c[1], c[0]]
        };
        let (rx, ry, rw, rh) = testskin::SKINWIN_RADIO;
        let bh = testskin::SKINWIN_BLOCK_H;
        let radio = |k: i32, off: i32| (rx + rw / 2, k * bh + ry + rh / 2 - off);
        // BUG-118: der deckende Rahmen „…line“ (`HitTestMode` 2) über dem Knopf fängt den Klick
        let border = (rx + rw / 2, testskin::SKINWIN_LINE - 1);
        assert!(border.1 >= ry, "Rahmen liegt über dem Knopf");
        click(&mut w, border);
        assert_eq!(pos(&w), Some(jam_skin_engine::ExprValue::Int(0)), "Rahmen");
        // erster Block (Wert 1) ohne Rollen: durch das durchsichtige Innere des Rahmens
        let s = click(&mut w, radio(0, 0));
        assert_eq!(pos(&w), Some(jam_skin_engine::ExprValue::Int(1)));
        assert!(mark(&s, 0) && !mark(&s, 1), "Marke 1");
        // Mausrad über der Ansicht bis ans Ende; dritter Block (Wert 2) an der neuen Stelle
        for _ in 0..20 {
            w.extra_pointer(key, PointerEvent::Wheel(25, 40, -1.0));
        }
        w.render_extra(key, size);
        let f = &w.forms.custom[0].form;
        let view = f
            .nodes()
            .iter()
            .position(|n| n.name.as_deref() == Some("OptScroll"))
            .unwrap();
        let off = f.scroll_view_offset(view);
        assert_eq!(off, 3 * bh - size.1 as i32, "ans Ende gerollt");
        let s = click(&mut w, radio(2, off));
        assert_eq!(
            pos(&w),
            Some(jam_skin_engine::ExprValue::Int(2)),
            "nach dem Rollen"
        );
        assert!(mark(&s, 1) && !mark(&s, 0), "Marke 2");
        // die alte Lage des ersten Knopfs trifft ihn nicht mehr
        click(&mut w, radio(0, 0));
        assert_eq!(pos(&w), Some(jam_skin_engine::ExprValue::Int(2)));
    }
}
