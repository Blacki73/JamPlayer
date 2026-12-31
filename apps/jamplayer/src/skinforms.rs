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

/// BUG-122: Formular für das Ablegen gezogener Dateien (fest, nie als eigenes Fenster).
pub const DROP_WHEEL_FORM: &str = "DropWheel";

/// Ist `master` das Hauptformular (`main`, auch `AIMPMainForm`)?
pub fn is_main_master(master: &str, main: &str) -> bool {
    let stem = |s: &str| jam_skin_format::strip_extension(s.trim()).to_ascii_lowercase();
    stem(master) == stem(main) || stem(master) == stem(super::MAIN_FORM)
}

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

/// BUG-121 (`skin-data-providers.md` v0.9 „Keine Doppeleinträge“): fester Eintrag des
/// Hauptmenüs, dem das eigene Fenster nach seinem `DisplayName` entspricht (`@Lng:16;`
/// Equalizer, `@Lng:2;` Musikbibliothek, `@Lng:3;` Playlist, `@Lng:8;` Visualisierung,
/// `@Lng:43;` Liedtext, Klartext „Information Box“ Infobox); nur mit `RegisterInMenu` = True.
/// Menü-IDs: `eq.window`, `library`, `infobox`; `playlist`, `visual`, `lyrics` haben im
/// Hauptmenü keinen festen Fenstereintrag.
pub fn fixed_entry_of(p: &SkinPane) -> Option<&'static str> {
    let registered = p
        .form
        .form_property("RegisterInMenu")
        .is_some_and(|v| v.trim().eq_ignore_ascii_case("true"));
    if !registered {
        return None;
    }
    let d = p.form.form_property("DisplayName")?.trim();
    let lng = |n: u32| d.eq_ignore_ascii_case(&format!("@Lng:{n};"));
    if lng(16) {
        Some("eq.window")
    } else if lng(2) {
        Some("library")
    } else if lng(3) {
        Some("playlist")
    } else if lng(8) {
        Some("visual")
    } else if lng(43) {
        Some("lyrics")
    } else if d.eq_ignore_ascii_case("Information Box") {
        Some("infobox")
    } else {
        None
    }
}

/// Feste Fenstereinträge des Hauptmenüs, die ein eigenes Fenster ersetzen kann (BUG-121).
pub const FIXED_WINDOW_ENTRIES: [&str; 3] = ["eq.window", "library", "infobox"];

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

    /// BUG-122 (v0.10): Ist das eigene Fenster `k` offen und sein Master sichtbar?
    /// Hauptformular immer; Equalizer, Bibliothek, Infobox, Tray-Steuerung nach ihrem Fenster;
    /// ein anderes eigenes Fenster nach seiner Sichtbarkeit (eine Stufe); sonst nie.
    pub(super) fn skin_window_shown(&self, k: usize) -> bool {
        self.skin_window_open(k)
            && self
                .forms
                .custom_masters
                .get(k)
                .is_some_and(|m| self.master_visible(m, true))
    }

    fn master_visible(&self, master: &str, deeper: bool) -> bool {
        let stem = |s: &str| jam_skin_format::strip_extension(s.trim()).to_ascii_lowercase();
        let m = stem(master);
        let is = |n: &str| m == stem(n);
        if is_main_master(master, self.form.name()) {
            true
        } else if is(super::eqwin::EQ_FORM) {
            self.equalizer_open()
        } else if is(super::mlwin::ML_FORM) {
            self.library_open()
        } else if is(super::formwins::INFOBOX_FORM) {
            self.infobox_open()
        } else if super::formwins::TRAY_FORMS.iter().any(|t| is(t)) {
            self.tray_control_open()
        } else if let (true, Some(j)) = (deeper, self.skin_window_index(master)) {
            self.skin_window_open(j)
                && self
                    .forms
                    .custom_masters
                    .get(j)
                    .is_some_and(|mm| self.master_visible(mm, false))
        } else {
            false
        }
    }

    /// BUG-121: eigenes Fenster, das den festen Hauptmenü-Eintrag `id` ersetzt.
    pub(super) fn skin_window_replacing(&self, id: &str) -> Option<usize> {
        self.forms
            .custom
            .iter()
            .position(|p| fixed_entry_of(p) == Some(id))
    }

    /// Fester Eintrag `item` des Hauptmenüs, ersetzt durch ein entsprechendes eigenes Fenster
    /// (gleicher Text und Platz, Haken = Fenster sichtbar, Befehl schaltet das Skin-Fenster);
    /// ohne solches Fenster unverändert (BUG-121).
    pub(super) fn replace_fixed_entry(&self, id: &str, item: MenuItem) -> MenuItem {
        match self.skin_window_replacing(id) {
            Some(k) => {
                let p = &self.forms.custom[k];
                MenuItem::new(&format!("{MENU_PREFIX}{}", p.name), &item.text)
                    .mark(Mark::Check, self.skin_window_shown(k))
            }
            None => item,
        }
    }

    /// Einträge der eigenen Fenster mit `RegisterInMenu` = True für das Hauptmenü (ohne die,
    /// die einen festen Eintrag ersetzen, BUG-121).
    pub(super) fn skin_window_menu_items(&self) -> Vec<MenuItem> {
        self.forms
            .custom
            .iter()
            .filter(|p| {
                p.form
                    .form_property("RegisterInMenu")
                    .is_some_and(|v| v.trim().eq_ignore_ascii_case("true"))
                    && !fixed_entry_of(p).is_some_and(|id| FIXED_WINDOW_ENTRIES.contains(&id))
            })
            .map(|p| {
                MenuItem::new(&format!("{MENU_PREFIX}{}", p.name), &display_name(p))
                    .mark(Mark::Check, p.open)
            })
            // BUG-137 Teil 2: per Skript abgedockte Formulare mit `RegisterInMenu` = True
            // (Schließen blendet ihr Fenster nur aus, hier wieder zeigen)
            .chain(self.undock_wins.iter().filter_map(|u| {
                let f = self.form.undocked_form(&u.name)?;
                f.form_property("RegisterInMenu")
                    .is_some_and(|v| v.trim().eq_ignore_ascii_case("true"))
                    .then(|| {
                        let shown = f
                            .form_property("DisplayName")
                            .map(|d| f.localize(d))
                            .filter(|d| !d.trim().is_empty())
                            .unwrap_or_else(|| u.name.clone());
                        MenuItem::new(&format!("{MENU_PREFIX}{}", u.name), &shown)
                            .mark(Mark::Check, u.open)
                    })
            }))
            .collect()
    }

    /// Menübefehl `skinwin:<Formular>`: Fenster umschalten. `None`: kein solcher Befehl.
    pub(super) fn skin_window_command(&mut self, id: &str) -> Option<bool> {
        let name = id.strip_prefix(MENU_PREFIX)?;
        if let Some(open) = self.undock_open(name) {
            return Some(self.set_undock_open(name, !open));
        }
        let k = self.skin_window_index(name)?;
        let open = !self.skin_window_open(k);
        Some(self.set_skin_window_open(k, open))
    }

    /// Gemerkte eigene Fenster mit dem jetzigen Stand des geladenen Skins (zum Speichern).
    pub(super) fn skin_windows_now(&self) -> SkinWindows {
        let mut all = self.skin_windows.clone();
        if let Some(k) = self.skin_key() {
            if !self.forms.custom.is_empty() {
                let m = all.entry(k.clone()).or_default();
                for p in &self.forms.custom {
                    m.insert(
                        p.name.clone(),
                        SkinWindow {
                            open: p.open,
                            pos: p.pos,
                            size: None,
                        },
                    );
                }
            }
            // BUG-137 Teil 2: Fenster abgedockter Formulare (mit Größe)
            if !self.undock_wins.is_empty() {
                let m = all.entry(k).or_default();
                for u in &self.undock_wins {
                    m.insert(
                        u.name.clone(),
                        SkinWindow {
                            open: u.open,
                            pos: u.pos,
                            size: Some(u.size),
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
                    size: None,
                });
            p.open = s.open;
            p.pos = s.pos;
            p.generation += 1;
        }
        // BUG-122: nicht beim Start, wenn der Master nicht das Hauptfenster ist
        let main = self.form.name().to_owned();
        let masters = self.forms.custom_masters.clone();
        for (p, m) in self.forms.custom.iter_mut().zip(masters) {
            if saved.is_empty() && !is_main_master(&m, &main) {
                p.open = false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testskin;
    use jam_render::window::{PointerButton, PointerEvent, PopupEnv, WindowContent};
    use jam_skin_engine::menu::Mark;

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

    fn more_forms() -> FormWindow {
        let (skin, _) = super::super::load_skin(&testskin::acs5_skin_forms_more()).unwrap();
        let mut w = FormWindow::load(&skin, super::super::MAIN_FORM, "t".into()).unwrap();
        w.render(w.size);
        w.moved((300, 200));
        w.update();
        w
    }

    fn shown_keys(w: &mut FormWindow) -> Vec<String> {
        let specs = w.extra_windows(&ENV);
        specs
            .iter()
            .filter_map(|e| index_of(e.key).and_then(|k| w.forms.custom.get(k)))
            .map(|p| p.name.clone())
            .collect()
    }

    /// BUG-122 (`skin-data-providers.md` v0.10): Feste Formulare (`DropWheel`) und Formulare
    /// ohne `master` sind keine eigenen Fenster; `LyricsTRY` (`master="TrayControl"`) ist beim
    /// Start zu und erscheint nur bei sichtbarer Tray-Steuerung; `VisualizationFrame` mit
    /// `InitialVisible` False ist beim Start zu. Beim Start offen: nur `opt`.
    #[test]
    fn only_proper_skin_windows_at_start() {
        let mut w = more_forms();
        let names: Vec<&str> = w.forms.custom.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["opt", "LyricsTRY", "VisualizationFrame", "EQ1"]);
        assert_eq!(shown_keys(&mut w), ["opt"], "beim Start nur opt");
        // LyricsTRY: eingeschaltet, aber ohne sichtbaren Master nicht zu sehen
        let k = w.skin_window_index("LyricsTRY").unwrap();
        w.set_skin_window_open(k, true);
        assert_eq!(shown_keys(&mut w), ["opt"]);
        assert!(w.show_tray_control());
        assert!(
            shown_keys(&mut w).contains(&"LyricsTRY".to_owned()),
            "mit Tray-Steuerung"
        );
        assert!(
            w.commands.unknown().is_empty(),
            "{:?}",
            w.commands.unknown()
        );
    }

    /// BUG-122 (M5): Rechtsklick auf das Cover (`VisualizationFrame.Visible` → `ContextMenu`)
    /// schaltet das Fenster um, ohne Menü; es ist so groß wie seine Mindestgröße (13 + 260 +
    /// 13), der Inhalt liegt bei (13, 13).
    #[test]
    fn right_click_on_cover_toggles_visualization_frame() {
        let mut w = more_forms();
        let (x, y, cw, ch) = testskin::MAIN_COVER;
        let (cx, cy) = (x + cw / 2, y + ch / 2);
        let right = |w: &mut FormWindow| {
            w.pointer(PointerEvent::Moved(cx, cy));
            w.pointer(PointerEvent::Pressed(cx, cy, PointerButton::Right));
            w.pointer(PointerEvent::Released(cx, cy, PointerButton::Right));
            w.update();
        };
        assert!(!shown_keys(&mut w).contains(&"VisualizationFrame".to_owned()));
        right(&mut w);
        assert!(w.menu_request.is_none() && w.menu.is_none(), "kein Menü");
        let specs = w.extra_windows(&ENV);
        let k = w.skin_window_index("VisualizationFrame").unwrap();
        let e = specs
            .iter()
            .find(|e| e.key == key_of(k))
            .expect("Fenster offen");
        let (vw, vh) = testskin::VISFRAME_CONTENT;
        assert_eq!(e.size, (vw + 26, vh + 26));
        w.render_extra(key_of(k), e.size);
        let r = w.forms.custom[k].form.find("VisualDisplay1").unwrap().rect;
        assert_eq!((r.x, r.y, r.w, r.h), (13, 13, vw as i32, vh as i32));
        right(&mut w);
        assert!(
            !shown_keys(&mut w).contains(&"VisualizationFrame".to_owned()),
            "wieder zu"
        );
    }

    /// BUG-121 (`skin-data-providers.md` v0.9): `EQ1` (`@Lng:16;`, `RegisterInMenu`) ersetzt
    /// den Equalizer-Eintrag des Hauptmenüs – genau einer, er schaltet das Skin-Formular. Ohne
    /// solches Formular bleibt der feste Eintrag.
    #[test]
    fn skin_equalizer_replaces_fixed_menu_entry() {
        let mut w = more_forms();
        let label = crate::i18n::tr("menu.eq.window");
        let eq: Vec<_> = w
            .main_menu()
            .into_iter()
            .filter(|i| i.text == label)
            .collect();
        assert_eq!(eq.len(), 1, "genau ein Equalizer-Eintrag");
        assert_eq!(eq[0].id, format!("{MENU_PREFIX}EQ1"));
        assert!(eq[0].mark == Mark::None);
        w.run_menu_command(&eq[0].id);
        assert!(
            shown_keys(&mut w).contains(&"EQ1".to_owned()),
            "Skin-Formular offen"
        );
        assert!(!w.equalizer_open(), "nicht der eigene Equalizer");
        let eq: Vec<_> = w
            .main_menu()
            .into_iter()
            .filter(|i| i.text == label)
            .collect();
        assert!(eq[0].mark == Mark::Check);
        // ohne solches Formular: fester Eintrag
        let (skin, _) = super::super::load_skin(&testskin::acs5_skin_window()).unwrap();
        let w2 = FormWindow::load(&skin, super::super::MAIN_FORM, "t".into()).unwrap();
        let eq: Vec<_> = w2
            .main_menu()
            .into_iter()
            .filter(|i| i.text == label)
            .collect();
        assert_eq!(eq.len(), 1);
        assert_eq!(eq[0].id, "eq.window");
    }

    /// BUG-135 (Charm „old skin“): echte Kette – Klick auf den Verweis → `OnHyperlinkClick`
    /// (`ThemeBackToOldSkinHelper`) → `ApplySkin('Bliss 4K')` → Skinwechsel; der Skin wird in
    /// den Skin-Ordnern über seinen Namen gefunden (Leerzeichen, ohne Endung, ohne Groß-/
    /// Kleinschreibung). Ist er nicht installiert, erscheint ein Hinweis, der Skin bleibt.
    #[test]
    fn old_skin_link_applies_skin_by_name() {
        let dir = std::env::temp_dir().join(format!("jam-bug135-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let start = dir.join("Charmlike.acs5");
        std::fs::write(&start, testskin::acs5_old_skin_link("bliss 4k")).unwrap();
        let target = dir.join("Bliss 4K.acs5");
        std::fs::write(&target, testskin::acs5()).unwrap();
        let open = |dir: &std::path::Path| {
            let (skin, _) =
                super::super::load_skin(&std::fs::read(dir.join("Charmlike.acs5")).unwrap())
                    .unwrap();
            let mut w = FormWindow::load(&skin, super::super::MAIN_FORM, "t".into()).unwrap();
            w.set_skin(&dir.join("Charmlike.acs5"), Some(dir.to_path_buf()));
            w.render(w.size);
            w.update();
            w
        };
        let click = |w: &mut FormWindow| {
            let r = w.form.find("OldSkin").expect("Verweis").rect;
            let (x, y) = (r.x + r.w / 2, r.y + r.h / 2);
            let hit = w.form.hit_test(x, y).expect("getroffen");
            assert_eq!(
                w.form.nodes()[hit.node].name.as_deref(),
                Some("OldSkin"),
                "Klick trifft den Verweis"
            );
            w.pointer(PointerEvent::Moved(x, y));
            w.pointer(PointerEvent::Pressed(x, y, PointerButton::Left));
            w.pointer(PointerEvent::Released(x, y, PointerButton::Left));
            w.update();
        };
        let mut w = open(&dir);
        click(&mut w);
        assert_eq!(w.skin_path(), Some(target.as_path()), "gewechselt");
        assert!(w.form.find("OldSkin").is_none(), "neuer Skin geladen");
        // nicht installiert: Hinweis, kein Wechsel
        std::fs::remove_file(&target).unwrap();
        let mut w = open(&dir);
        click(&mut w);
        assert_eq!(w.skin_path(), Some(start.as_path()));
        assert_eq!(
            w.msg_purpose(),
            Some(crate::skinwin::schedctl::MsgPurpose::Notice)
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// BUG-135: Suche über den Namen in allen Skin-Ordnern.
    #[test]
    fn find_skin_by_name_rules() {
        use std::path::PathBuf;
        let list: Vec<PathBuf> = [
            "/a/Bliss_4K.acs5",
            "/a/Charm.acs5",
            "/b/charm.acs4",
            "/b/JAMDark.jamps",
            "/b/Deep Dark.acs4",
        ]
        .iter()
        .map(PathBuf::from)
        .collect();
        let find = |n: &str| crate::start::find_skin_by_name(&list, n);
        assert_eq!(find("Bliss 4K"), Some(PathBuf::from("/a/Bliss_4K.acs5")));
        assert_eq!(find("charm"), Some(PathBuf::from("/a/Charm.acs5")));
        assert_eq!(find("Charm.acs4"), Some(PathBuf::from("/b/charm.acs4")));
        assert_eq!(find("DEEP DARK"), Some(PathBuf::from("/b/Deep Dark.acs4")));
        assert_eq!(
            find(""),
            Some(PathBuf::from("/b/JAMDark.jamps")),
            "Standard-Skin"
        );
        assert_eq!(find("Messa"), None);
    }

    /// BUG-142: Die Layout-Wahl ist die allererste Aktion nach dem Start (kein Zeichnen, kein
    /// Größenereignis des Hauptfensters vorher). `WindowState` gilt schon (`wsNormal`), also
    /// läuft `Width`/`Height` = 1 des Handlers: danach hat das Hauptfenster die Mindestgröße
    /// des neuen Layouts.
    #[test]
    fn layout_switch_as_first_action_sets_min_size() {
        let path = std::path::Path::new("/nirgends/Wechsel.acs5");
        for skin in [
            testskin::acs5_layout_switch(),
            testskin::acs5_layout_switch_m5(),
        ] {
            let (skin, _) = super::super::load_skin(&skin).unwrap();
            let mut w = FormWindow::load(&skin, super::super::MAIN_FORM, "t".into()).unwrap();
            w.set_skin(path, None);
            let start = w.size;
            let k = w.skin_window_index("opt").unwrap();
            w.set_skin_window_open(k, true);
            w.render_extra(key_of(k), (120, 40));
            // Klick auf „Modern“ (Tag 1) als erstes Ereignis überhaupt
            w.extra_pointer(
                key_of(k),
                PointerEvent::Pressed(60, 20, PointerButton::Left),
            );
            w.extra_pointer(
                key_of(k),
                PointerEvent::Released(60, 20, PointerButton::Left),
            );
            w.update();
            let r = w.external();
            let size = r.resize.expect("Größenänderung nach dem ersten Klick");
            w.render(size);
            w.update();
            assert_ne!(size, start);
            assert_eq!(
                w.size,
                testskin::LAYOUT_SWITCH_MIN[1],
                "Modern: Mindestgröße"
            );
            assert!(w.form.find("ModernPane").unwrap().visible);
        }
    }

    /// BUG-142 (`skin-layout.md` §2.2): Setzt das Skript keine Größe, wird das Fenster trotzdem
    /// auf die Mindestgröße des neuen Layouts vergrößert, nie verkleinert: 320×240 → Modern
    /// 450×278 (bei 320 Breite ist `Nav` ausgeblendet und die 48 hohe Ersatzzeile da, das
    /// zählt beim ersten Schritt mit) → Classic (200×118) bleibt 450×278; maximiert bleibt es.
    #[test]
    fn layout_switch_grows_window_to_min_without_script_size() {
        let path = std::path::Path::new("/nirgends/Wechsel.acs5");
        let (skin, _) = super::super::load_skin(&testskin::acs5_layout_switch_no_resize()).unwrap();
        let mut w = FormWindow::load(&skin, super::super::MAIN_FORM, "t".into()).unwrap();
        w.set_skin(path, None);
        assert_eq!(w.size, (320, 240));
        let k = w.skin_window_index("opt").unwrap();
        w.set_skin_window_open(k, true);
        w.render_extra(key_of(k), (120, 40));
        let choose = |w: &mut FormWindow, b: i32| {
            let (x, y) = (b * 40 + 20, 20);
            w.extra_pointer(key_of(k), PointerEvent::Pressed(x, y, PointerButton::Left));
            w.extra_pointer(key_of(k), PointerEvent::Released(x, y, PointerButton::Left));
            w.update();
            let r = w.external();
            w.render(r.resize.unwrap_or(w.size));
            w.update();
        };
        choose(&mut w, 1);
        assert_eq!(
            w.size,
            (450, 278),
            "Modern: auf die Mindestgröße vergrößert"
        );
        assert!(w.form.find("ModernPane").unwrap().visible);
        choose(&mut w, 2);
        assert_eq!(w.size, (450, 278), "Classic: nicht verkleinert");
        assert!(
            w.take_script_resize().is_none(),
            "danach nichts mehr zu tun"
        );
        // maximiert (kleines Testfenster): keine Größenänderung durch die Untergrenze
        choose(&mut w, 0);
        w.render((200, 150));
        w.window_state(true);
        choose(&mut w, 1);
        assert_eq!(w.size, (200, 150), "maximiert: Fensterverwaltung bestimmt");
    }

    /// BUG-142 (Antwort 578): Nach der Layout-Wahl zeichnet die Fensterschicht schon mit der
    /// neuen Mindestgröße (450×278), während das Fenster laut Fenstersystem noch 320×240 ist.
    /// Die Anforderung muss trotzdem kommen, bis zur Bestätigung wiederholt werden und mit
    /// der Bestätigung erledigt sein.
    #[test]
    fn layout_resize_waits_for_window_system() {
        use jam_render::window::WindowContent;
        let path = std::path::Path::new("/nirgends/Wechsel.acs5");
        let (skin, _) = super::super::load_skin(&testskin::acs5_layout_switch_no_resize()).unwrap();
        let mut w = FormWindow::load(&skin, super::super::MAIN_FORM, "t".into()).unwrap();
        w.set_skin(path, None);
        w.surface_resized((320, 240));
        w.render((320, 240));
        let k = w.skin_window_index("opt").unwrap();
        w.set_skin_window_open(k, true);
        w.render_extra(key_of(k), (120, 40));
        w.extra_pointer(
            key_of(k),
            PointerEvent::Pressed(60, 20, PointerButton::Left),
        );
        w.extra_pointer(
            key_of(k),
            PointerEvent::Released(60, 20, PointerButton::Left),
        );
        w.update();
        // wie `draw` der Fensterschicht: Fenstergröße auf die Mindestgröße begrenzt
        let drawn = jam_render::window::clamp_size((320, 240), w.min_size(), w.max_size());
        assert_ne!(
            drawn,
            (320, 240),
            "Muster: neue Mindestgröße größer als das Fenster"
        );
        w.render(drawn);
        let r = w.external();
        assert_eq!(
            r.resize,
            Some((450, 278)),
            "Anforderung trotz gezeichneter Größe"
        );
        // nicht bestätigt: nach einigen Takten erneut
        let again = (0..30)
            .filter_map(|_| w.external().resize)
            .collect::<Vec<_>>();
        assert!(
            !again.is_empty() && again.iter().all(|&s| s == (450, 278)),
            "{again:?}"
        );
        // bestätigt: erledigt
        w.surface_resized((450, 278));
        w.render((450, 278));
        assert!((0..30).all(|_| w.external().resize.is_none()));
        assert_eq!(w.size, (450, 278));
    }

    /// BUG-137 (`skin-kompatibilitaet.md` §3): Layout-Umschaltung per Skript wie Charm/M5 –
    /// Klick im Fenster „Skin Settings“ (`Tag`, `ThemeClickHandler`) stellt
    /// `ThemeSettingLayout`, dessen Skript (`Execute(var ALayout)`) läuft im Hauptformular:
    /// sichtbare Teile wechseln, Modern verbietet das Abdocken (`Restriction`), Classic dockt
    /// die Bibliothek ab (`Undock`, `RegisterInMenu`), Standard dockt sie wieder an; das
    /// Hauptfenster schrumpft auf die Mindestgröße des neuen Layouts (`Width`/`Height` = 1).
    /// Nach einem Neustart gilt das gespeicherte Layout.
    #[test]
    fn layout_switch_by_script() {
        let path = std::path::Path::new("/nirgends/Wechsel.acs5");
        let open = || {
            let (skin, _) = super::super::load_skin(&testskin::acs5_layout_switch()).unwrap();
            let mut w = FormWindow::load(&skin, super::super::MAIN_FORM, "t".into()).unwrap();
            w.set_skin(path, None);
            w
        };
        let mut w = open();
        w.render(w.size);
        w.update();
        let vis = |w: &FormWindow, n: &str| w.form.find(n).unwrap().visible;
        assert!(
            w.form.docked_form_named("Lib").is_some(),
            "Standard: angedockt"
        );
        assert!(!vis(&w, "ModernPane") && !vis(&w, "ClassicBar"));
        assert!(
            w.take_script_resize().is_none(),
            "beim Laden keine Größenänderung"
        );
        let k = w.skin_window_index("opt").unwrap();
        w.set_skin_window_open(k, true);
        w.render_extra(key_of(k), (120, 40));
        let choose = |w: &mut FormWindow, b: i32| {
            let (x, y) = (b * 40 + 20, 20);
            w.extra_pointer(key_of(k), PointerEvent::Moved(x, y));
            w.extra_pointer(key_of(k), PointerEvent::Pressed(x, y, PointerButton::Left));
            w.extra_pointer(key_of(k), PointerEvent::Released(x, y, PointerButton::Left));
            w.update();
            let r = w.external();
            if let Some(s) = r.resize {
                w.render(s);
            } else {
                w.render(w.size);
            }
            w.update();
            r.resize
        };
        let [std_min, modern_min, classic_min] = testskin::LAYOUT_SWITCH_MIN;
        // Modern
        assert_eq!(choose(&mut w, 1), Some(modern_min), "auf die Mindestgröße");
        assert!(vis(&w, "ModernPane") && !vis(&w, "ClassicBar"));
        assert!(w.form.docked_form_named("Lib").is_some());
        assert!(w.form.undock_restricted("Lib"), "Modern: kein Abdocken");
        // Classic (BUG-137 Nachtrag a: mit `CompactHost`, wie `jam-theme layout 1 1 --counter`)
        assert_eq!(choose(&mut w, 2), Some(classic_min));
        let (skin, _) = super::super::load_skin(&testskin::acs5_layout_switch()).unwrap();
        let tool = jam_tools::diag::settled_form_with(
            &skin,
            super::super::MAIN_FORM,
            Some((1, 1)),
            false,
            &[("ThemeSettingLayout".into(), 2)],
        )
        .unwrap();
        assert_eq!(tool.min_size(), classic_min, "Player = jam-theme layout");
        assert!(vis(&w, "CompactHost"), "schmal: Ersatzzeile sichtbar");
        assert!(vis(&w, "ClassicBar") && !vis(&w, "ModernPane"));
        let lib = w.form.undocked_form("Lib").expect("Classic: abgedockt");
        assert_eq!(lib.form_property("RegisterInMenu"), Some("True"));
        assert!(!w.form.undock_restricted("Lib"));
        assert_eq!(
            w.skin_counters_now()
                .get("wechsel.acs5")
                .and_then(|m| m.get("ThemeSettingLayout")),
            Some(&2),
            "gemerkt je Skin"
        );
        // Neustart mit gespeichertem Zustand: Classic
        let saved = w.window_layout();
        let mut w2 = open();
        w2.restore_layout(&saved);
        w2.render(w2.size);
        w2.update();
        assert!(
            w2.form.undocked_form("Lib").is_some(),
            "nach Neustart abgedockt"
        );
        assert!(vis(&w2, "ClassicBar"));
        // zurück zu Standard: wieder angedockt
        // (größer als bisher: die Mindestgröße des Formulars vergrößert das Fenster schon)
        let r0 = choose(&mut w, 0);
        assert_eq!(r0.unwrap_or(w.size), std_min);
        assert!(w.form.docked_form_named("Lib").is_some());
        assert!(!vis(&w, "ModernPane") && !vis(&w, "ClassicBar"));
        // maximiert: kein Verkleinern (Charm prüft `WindowState`)
        w.window_state(true);
        assert_eq!(choose(&mut w, 1), None);
        assert!(vis(&w, "ModernPane"));
    }

    /// BUG-137 Teil 2 (Antwort 570): Classic per Skript – die Bibliothek bekommt ein eigenes
    /// Fenster: Größe = Dock-Bereich (Modern 300×200) + `ContentExtends` (9 je Seite) =
    /// 318×218, mindestens ihre Mindestgröße; Lage mittig über dem Hauptfenster im
    /// Arbeitsbereich. Schließen blendet nur aus (abgedockt, im Menü wieder einblendbar);
    /// Standard dockt an, das Fenster ist weg. Nach einem Neustart in Classic erscheint es in
    /// gemerkter Lage und Größe.
    #[test]
    fn classic_library_gets_own_window() {
        use super::super::undockwin::UNDOCK_KEY0;
        let path = std::path::Path::new("/nirgends/Wechsel.acs5");
        let open = || {
            let (skin, _) = super::super::load_skin(&testskin::acs5_layout_switch()).unwrap();
            let mut w = FormWindow::load(&skin, super::super::MAIN_FORM, "t".into()).unwrap();
            w.set_skin(path, None);
            w.moved((300, 200));
            w.extra_windows(&ENV);
            w
        };
        let mut w = open();
        w.render(w.size);
        w.update();
        let k = w.skin_window_index("opt").unwrap();
        w.set_skin_window_open(k, true);
        w.render_extra(key_of(k), (120, 40));
        let choose = |w: &mut FormWindow, b: i32| {
            let (x, y) = (b * 40 + 20, 20);
            w.extra_pointer(key_of(k), PointerEvent::Moved(x, y));
            w.extra_pointer(key_of(k), PointerEvent::Pressed(x, y, PointerButton::Left));
            w.extra_pointer(key_of(k), PointerEvent::Released(x, y, PointerButton::Left));
            w.update();
            let r = w.external();
            w.render(r.resize.unwrap_or(w.size));
            w.update();
        };
        let lib_window = |w: &mut FormWindow| {
            w.extra_windows(&ENV)
                .into_iter()
                .find(|s| s.key == UNDOCK_KEY0)
        };
        choose(&mut w, 1);
        assert_eq!(w.size, testskin::LAYOUT_SWITCH_MIN[1], "Modern 450×230");
        assert!(lib_window(&mut w).is_none(), "angedockt: kein Fenster");
        // Classic: eigenes Fenster
        choose(&mut w, 2);
        let spec = lib_window(&mut w).expect("Fenster der Bibliothek");
        assert_eq!(spec.size, (318, 218), "Dock-Bereich 300×200 + 2 × 9");
        let (mw, mh) = testskin::LAYOUT_SWITCH_MIN[1];
        let want = (300 + (mw as i32 - 318) / 2, 200 + (mh as i32 - 218) / 2);
        assert_eq!(spec.pos, Some(want), "mittig über dem Hauptfenster");
        assert!(spec.title.starts_with("Library"), "{}", spec.title);
        let img = w.render_extra(UNDOCK_KEY0, spec.size).expect("Bild");
        assert_eq!((img.width(), img.height()), (318, 218));
        assert_eq!(
            w.size,
            testskin::LAYOUT_SWITCH_MIN[2],
            "Hauptfenster Classic"
        );
        // Schließen: nur ausblenden, bleibt abgedockt; Menü blendet wieder ein
        w.extra_closed(UNDOCK_KEY0);
        assert!(lib_window(&mut w).is_none());
        assert!(w.form.undocked_form("Lib").is_some(), "bleibt abgedockt");
        let item = w
            .skin_window_menu_items()
            .into_iter()
            .find(|i| i.text == "Library")
            .expect("Menüeintrag (RegisterInMenu)");
        assert!(item.mark == Mark::None);
        w.skin_window_command(&item.id);
        assert!(lib_window(&mut w).is_some());
        // verschoben und vergrößert, dann Neustart in Classic: gemerkte Lage und Größe
        w.extra_moved(UNDOCK_KEY0, (40, 50));
        w.render_extra(UNDOCK_KEY0, (400, 300));
        let saved = w.window_layout();
        let mut w2 = open();
        w2.restore_layout(&saved);
        w2.render(w2.size);
        w2.update();
        let s2 = lib_window(&mut w2).expect("nach Neustart eigenes Fenster");
        assert_eq!((s2.pos, s2.size), (Some((40, 50)), (400, 300)));
        // Standard: angedockt, Fenster weg
        choose(&mut w, 0);
        assert!(lib_window(&mut w).is_none(), "Fenster weg");
        assert!(
            w.form.docked_form_named("Lib").is_some(),
            "wieder angedockt"
        );
        // erneut Classic: gemerkte Lage hat Vorrang
        choose(&mut w, 2);
        let s3 = lib_window(&mut w).unwrap();
        assert_eq!(s3.pos, Some((40, 50)));
    }

    /// BUG-138 (`skin-kompatibilitaet.md` §4): M5 – die Layout-Wahl sind `Switch`-Elemente mit
    /// `OnClick` = `ThemeClickHandler` (Bindungen nur `Accessibility`/`State`); ein Klick ruft den
    /// Handler mit `Sender` = Schalter wie bei `Button`.
    #[test]
    fn m5_switches_run_on_click_handler() {
        let (skin, _) = super::super::load_skin(&testskin::acs5_layout_switch_m5()).unwrap();
        let mut w = FormWindow::load(&skin, super::super::MAIN_FORM, "t".into()).unwrap();
        w.set_skin(std::path::Path::new("/nirgends/M5.acs5"), None);
        w.render(w.size);
        w.update();
        let k = w.skin_window_index("opt").unwrap();
        w.set_skin_window_open(k, true);
        w.render_extra(key_of(k), (120, 40));
        let vis = |w: &FormWindow, n: &str| w.form.find(n).unwrap().visible;
        for (b, part) in [(1, "ModernPane"), (2, "ClassicBar")] {
            let (x, y) = (b * 40 + 20, 20);
            w.extra_pointer(key_of(k), PointerEvent::Moved(x, y));
            w.extra_pointer(key_of(k), PointerEvent::Pressed(x, y, PointerButton::Left));
            w.extra_pointer(key_of(k), PointerEvent::Released(x, y, PointerButton::Left));
            w.update();
            let r = w.external();
            w.render(r.resize.unwrap_or(w.size));
            w.update();
            w.render_extra(key_of(k), (120, 40));
            assert!(vis(&w, part), "Schalter {b}: {part} sichtbar");
            assert_eq!(
                w.skin_counters_now()
                    .get("m5.acs5")
                    .and_then(|m| m.get("ThemeSettingLayout")),
                Some(&i64::from(b))
            );
        }
        assert!(
            w.form.undocked_form("Lib").is_some(),
            "Classic per Schalter"
        );
    }

    /// N21 (erster Klick [UNBESTÄTIGT]): Direkt nach dem Start wirkt schon der erste Klick in
    /// das noch nicht aktive Fenster „Skin Settings“ – ohne vorherige Mausbewegung (Wayland,
    /// X11 ohne Fensterverwaltung), nicht erst der zweite.
    #[test]
    fn first_click_in_settings_window_acts() {
        let (skin, _) = super::super::load_skin(&testskin::acs5_layout_switch_m5()).unwrap();
        let mut w = FormWindow::load(&skin, super::super::MAIN_FORM, "t".into()).unwrap();
        w.set_skin(std::path::Path::new("/nirgends/M5.acs5"), None);
        w.render(w.size);
        w.update();
        let k = w.skin_window_index("opt").unwrap();
        w.set_skin_window_open(k, true);
        w.render_extra(key_of(k), (120, 40));
        // Fokus kommt (wie unter Wayland) mit bzw. nach dem Druck
        let (x, y) = (60, 20);
        w.extra_pointer(key_of(k), PointerEvent::Pressed(x, y, PointerButton::Left));
        w.extra_focus(key_of(k), true);
        w.extra_pointer(key_of(k), PointerEvent::Released(x, y, PointerButton::Left));
        w.update();
        w.render(w.size);
        w.update();
        assert_eq!(
            w.skin_counters_now()
                .get("m5.acs5")
                .and_then(|m| m.get("ThemeSettingLayout")),
            Some(&1),
            "erster Klick wirkt"
        );
    }
}
