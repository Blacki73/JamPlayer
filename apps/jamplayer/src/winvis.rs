//! H5d (Antwort zu 453–472): Fensterbefehle auf Formularnamen, wie sie ACS4-Skins schreiben.
//!
//! - `<Formular>.Visible` (bzw. `Visibility`) blendet das Formular ein und aus
//!   [UNBESTÄTIGT, Rückfrage 476]:
//!   1. ist es in einem Dock-Bereich eingebettet (auch `PlaylistFrame`), wird der Dock-Bereich
//!      ein- bzw. ausgeblendet ([`jam_skin_engine::Form::toggle_docked`]);
//!   2. sonst die Fenster, die JamPlayer kennt: Equalizer (`EqualizerFrame`, `EQUALIZER`, jeder
//!      Name mit „Equalizer“), Infobox (`InfoBoxWindow`, `Info`), Musikbibliothek
//!      (`MusicLibraryFrame`, jeder Name mit „Library“);
//!   3. sonst bleibt der Befehl ohne Wirkung und wird einmal gemeldet.
//! - `<Formular>.Pin` (Andocken bzw. Anheften) [UNBESTÄTIGT, Rückfrage 477]: beim Hauptformular
//!   „Immer im Vordergrund“ (`acMainStayOnTop`), bei der Playlist Andocken bzw. Ablösen (U6).
//! - `TrayControl.PinChildren` [UNBESTÄTIGT, Rückfrage 477]: „Immer im Vordergrund“ der
//!   Tray-Steuerung (wie `TrayControl.StayOnTop`); siehe [`super::formwins`].
//! - R2c (BUG-058, Rückfragen 499–501): Bei Skins aus ACS4 (`CompatibilityMode` 4) sind
//!   `PlaylistFrame` und `MusicLibraryFrame` beim ersten Start ohne gemerkten Zustand
//!   verborgen und das Hauptfenster hat seine Grundgröße – R2d (Antwort 500): die
//!   Mindestgröße des Hauptformulars nach `SizeMinimal` (und Texturen) seiner sichtbaren
//!   Elemente ohne `AutoHide`, kompakte Ansicht. `<Formular>.Visible` klappt sie auf bzw. zu:
//!   das Fenster wächst bzw. schrumpft nur in der Höhe um den Platz des Dock-Bereichs
//!   (Rückfrage 502). Sichtbarkeit und Größe werden je Skin gemerkt
//!   ([`jam_session::state::SkinFrames`]).

use super::{eqwin, formwins, merge_reaction, mlwin, FormWindow, Reaction, MAIN_FORM};
use jam_session::state::SkinFrames;

/// R2c (BUG-058): Formulare, die ACS4-Skins beim ersten Start einklappen.
pub const FOLD_FRAMES: [&str; 2] = ["PlaylistFrame", mlwin::ML_FORM];

/// Pins, die als Fensterbefehl auf einen Formularnamen gelten.
pub const WINDOW_PINS: &[&str] = &["Visible", "Visibility", "Pin"];

/// Ist `name` (`<Quelle>.<Pin>`) ein Fensterbefehl auf einen Formularnamen?
pub fn is_window_command(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(form, pin)| {
        !form.trim().is_empty()
            && WINDOW_PINS
                .iter()
                .any(|p| p.eq_ignore_ascii_case(pin.trim()))
    })
}

/// Welches Fenster meint der Formularname?
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Known {
    Main,
    Playlist,
    Equalizer,
    InfoBox,
    Library,
}

/// Fenster zu einem Formularnamen (ohne Groß-/Kleinschreibung, Endung egal).
pub fn known_window(form: &str) -> Option<Known> {
    let f = jam_skin_format::strip_extension(form.trim()).to_ascii_lowercase();
    let is = |n: &str| f == n.to_ascii_lowercase();
    if is(MAIN_FORM) || is("JAMPMainForm") {
        Some(Known::Main)
    } else if is("PlaylistFrame") {
        Some(Known::Playlist)
    } else if is(eqwin::EQ_FORM) || f.contains("equalizer") {
        Some(Known::Equalizer)
    } else if is(formwins::INFOBOX_FORM) || is("Info") {
        Some(Known::InfoBox)
    } else if is(mlwin::ML_FORM) || f.contains("library") {
        Some(Known::Library)
    } else {
        None
    }
}

impl FormWindow {
    /// Fensterbefehl `a` (`<Formular>.Visible`/`.Pin`); `false`, wenn `a` keiner ist.
    pub(super) fn window_command(&mut self, a: &str, r: &mut Reaction) -> bool {
        if !is_window_command(a) {
            return false;
        }
        let Some((form, pin)) = a.rsplit_once('.') else {
            return false;
        };
        let (form, pin) = (form.trim(), pin.trim());
        if pin.eq_ignore_ascii_case("Pin") {
            match known_window(form) {
                Some(Known::Main) => merge_reaction(r, self.run_menu_command("ontop")),
                Some(Known::Playlist) if self.has_detachable() => {
                    let id = if self.playlist_detached() {
                        "pl.dock"
                    } else {
                        "pl.detach"
                    };
                    merge_reaction(r, self.run_menu_command(id));
                }
                _ => self.report_window_command(a),
            }
            return true;
        }
        // R2c (BUG-058): ACS4 – aufklappen bzw. einklappen, das Fenster folgt
        if self.acs4 {
            if let Some(size) = self.fold_toggle(form) {
                r.redraw = true;
                r.resize = Some(size);
                return true;
            }
        }
        // Visible: zuerst ein eingebettetes Formular (Dock-Bereich)
        if self.form.toggle_docked(form).is_some() {
            r.redraw = true;
            return true;
        }
        match known_window(form) {
            Some(Known::Equalizer) => {
                let open = !self.equalizer_open();
                r.redraw |= self.set_equalizer_open(open);
            }
            Some(Known::InfoBox) => {
                let open = !self.infobox_open();
                r.redraw |= self.set_infobox_open(open);
            }
            Some(Known::Library) => {
                let open = !self.library_open();
                r.redraw |= self.set_library_open(open);
            }
            _ => self.report_window_command(a),
        }
        true
    }

    /// Schlüssel des Skins für [`SkinFrames`]: Dateiname in Kleinbuchstaben.
    fn skin_key(&self) -> Option<String> {
        let p = self.skin_path.as_ref()?;
        Some(p.file_name()?.to_string_lossy().to_lowercase())
    }

    /// Aktueller Zustand des ACS4-Skins zum Merken; `None` bei anderen Skins.
    pub(super) fn frame_state_now(&self) -> Option<(String, SkinFrames)> {
        if !self.acs4 {
            return None;
        }
        let key = self.skin_key()?;
        let shown = |n: &str| self.form.docked_shown(n);
        Some((
            key,
            SkinFrames {
                playlist: shown(FOLD_FRAMES[0]).unwrap_or(true),
                library: shown(FOLD_FRAMES[1]).unwrap_or_else(|| self.library_open()),
                w: self.size.0,
                h: self.size.1,
            },
        ))
    }

    /// Zustand des ACS4-Skins anwenden: gemerkt, sonst erster Start (eingebettete Formulare
    /// verborgen, Grundgröße). Liefert die Größe des Hauptfensters; `None` bei anderen Skins.
    pub(super) fn apply_frame_state(&mut self) -> Option<(u32, u32)> {
        if !self.acs4 {
            return None;
        }
        let key = self.skin_key()?;
        match self.skin_frames.get(&key).copied() {
            None => {
                // Platz der Dock-Bereiche in der Startgröße (fürs spätere Aufklappen)
                let full = self.form.initial_size();
                self.form.layout(full);
                for n in FOLD_FRAMES {
                    if self.form.docked_shown(n) == Some(true) {
                        let e = self.form.docked_extent(n).unwrap_or_default();
                        self.folds.insert(n.to_ascii_lowercase(), e);
                        self.form.set_docked_shown(n, false);
                    }
                }
                self.set_library_open(false);
                // R2d (Antwort 500): Grundgröße = Mindestgröße ohne die Dock-Bereiche;
                // angeordnet, bis sie sich nicht mehr ändert (Sichtbarkeiten hängen am Layout)
                let mut size = self.form.min_size();
                for _ in 0..4 {
                    self.form.layout(size);
                    let next = self.form.min_size();
                    if next == size {
                        break;
                    }
                    size = next;
                }
                Some(super::winlayout::clamp_to(&self.form, size))
            }
            Some(e) => {
                for (n, want) in FOLD_FRAMES.into_iter().zip([e.playlist, e.library]) {
                    if self.form.set_docked_shown(n, want).is_none() && n == mlwin::ML_FORM {
                        self.set_library_open(want);
                    }
                }
                let size = if e.w > 0 && e.h > 0 {
                    (e.w, e.h)
                } else {
                    self.form.initial_size()
                };
                Some(super::winlayout::clamp_to(&self.form, size))
            }
        }
    }

    /// Eingebettetes Formular `form` auf- bzw. zuklappen; neue Fenstergröße, `None` ohne
    /// Dock-Bereich.
    fn fold_toggle(&mut self, form: &str) -> Option<(u32, u32)> {
        let shown = self.form.docked_shown(form)?;
        let key = jam_skin_format::strip_extension(form.trim()).to_ascii_lowercase();
        let (w, h) = self.size;
        let size = if shown {
            self.form.layout(self.size);
            let e = self.form.docked_extent(form).unwrap_or_default();
            self.folds.insert(key, e);
            self.form.set_docked_shown(form, false);
            // R2d: nur die Höhe ändert sich
            (w, h.saturating_sub(e.1))
        } else {
            let e = self
                .folds
                .get(&key)
                .copied()
                .or_else(|| self.form.docked_initial_extent(form))
                .unwrap_or_default();
            self.form.set_docked_shown(form, true);
            (w, h + e.1)
        };
        let size = super::winlayout::clamp_to(&self.form, size);
        self.size = size;
        Some(size)
    }

    /// Fensterbefehl ohne Ziel: einmal melden (wie unbekannte Aktionen).
    fn report_window_command(&self, a: &str) {
        self.commands
            .report_unknown(format!("Fenster „{}“", crate::actnames::own_action_name(a)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testskin;
    use jam_render::window::{PointerButton, PointerEvent, WindowContent};
    use jam_session::state::WindowLayout;
    use std::path::Path;

    fn click(w: &mut FormWindow, (x, y, bw, bh): (i32, i32, i32, i32)) -> Reaction {
        let (cx, cy) = (x + bw / 2, y + bh / 2);
        w.pointer(PointerEvent::Moved(cx, cy));
        w.pointer(PointerEvent::Pressed(cx, cy, PointerButton::Left));
        w.pointer(PointerEvent::Released(cx, cy, PointerButton::Left))
    }

    fn frames_window(layout: &WindowLayout) -> FormWindow {
        let (skin, _) = super::super::load_skin(&testskin::acs4_frames()).unwrap();
        let mut w = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        w.set_skin(Path::new("/nirgends/Klappen.acs4"), None);
        w.restore_layout(layout);
        w
    }

    /// R2c (BUG-058): eigenes ACS4-Muster mit `PlaylistFrame` und `MusicLibraryFrame` in
    /// Dock-Bereichen und Knöpfen `…Visible` → `Action`. Erster Start ohne gemerkten Zustand:
    /// beide verborgen, Hauptfenster in der Grundgröße (nur der Kopf); die Knöpfe klappen auf
    /// und zu, das Fenster folgt; der Zustand wird je Skin gemerkt und beim nächsten Start
    /// übernommen. Ein ACS5-Skin bleibt, wie er ist.
    #[test]
    fn acs4_frames_start_compact_and_unfold() {
        let data = testskin::acs4_frames();
        assert_eq!(
            jam_skin_format::read_skin(&data).unwrap().skin.format,
            jam_skin_format::ContainerFormat::Acs4
        );
        let (tw, th) = testskin::FRAMES_TOP;
        let (pl, ml) = (testskin::FRAMES_PL_H, testskin::FRAMES_ML_H);
        let mut win = frames_window(&WindowLayout::default());
        assert!(win.acs4);
        assert_eq!(win.form.docked_shown("PlaylistFrame"), Some(false));
        assert_eq!(win.form.docked_shown("MusicLibraryFrame"), Some(false));
        // R2d: Startgröße des Formulars breiter als die Schwelle von `Wide`
        assert_eq!(
            win.form.initial_size().0,
            testskin::FRAMES_INITIAL_W,
            "InitialSize"
        );
        let compact = win.initial_size();
        assert_eq!(compact, (tw, th), "Grundgröße = Mindestgröße (SizeMinimal)");
        win.render(compact).unwrap();
        let wide = |w: &FormWindow| w.form.find("Wide").map(|n| n.visible);
        assert_eq!(wide(&win), Some(false), "AutoHide unter der Schwelle");
        // Playlist aufklappen
        let r = click(&mut win, testskin::FRAMES_PL_BTN);
        assert_eq!(r.resize, Some((tw, th + pl)), "nur die Höhe wächst");
        assert_eq!(win.form.docked_shown("PlaylistFrame"), Some(true));
        win.render((tw, th + pl)).unwrap();
        assert_eq!(wide(&win), Some(false));
        // Bibliothek aufklappen
        let r = click(&mut win, testskin::FRAMES_ML_BTN);
        assert_eq!(r.resize, Some((tw, th + pl + ml)));
        assert_eq!(win.form.docked_shown("MusicLibraryFrame"), Some(true));
        win.render((tw, th + pl + ml)).unwrap();
        assert_eq!(
            win.window_layout().skin_frames.get("klappen.acs4"),
            Some(&SkinFrames {
                playlist: true,
                library: true,
                w: tw,
                h: th + pl + ml,
            })
        );
        // Playlist wieder zuklappen
        let r = click(&mut win, testskin::FRAMES_PL_BTN);
        assert_eq!(r.resize, Some((tw, th + ml)));
        win.render((tw, th + ml)).unwrap();
        let saved = win.window_layout();
        // nächster Start: gemerkter Zustand
        let w2 = frames_window(&saved);
        assert_eq!(w2.form.docked_shown("PlaylistFrame"), Some(false));
        assert_eq!(w2.form.docked_shown("MusicLibraryFrame"), Some(true));
        assert_eq!(w2.initial_size(), (tw, th + ml));
        // ein anderer ACS4-Skin startet trotzdem kompakt
        let (skin, _) = super::super::load_skin(&testskin::acs4_frames()).unwrap();
        let mut w3 = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        w3.set_skin(Path::new("/nirgends/Anders.acs4"), None);
        w3.restore_layout(&saved);
        assert_eq!(w3.initial_size(), (tw, th));
        // breiter als die Schwelle: `Wide` erscheint (Gegenprobe zur Regel)
        w3.render((testskin::FRAMES_INITIAL_W, th)).unwrap();
        assert_eq!(wide(&w3), Some(true));
        // ACS5: eingebettete Playlist sichtbar, kein Eintrag
        let (skin, _) = super::super::load_skin(&testskin::acs5()).unwrap();
        let mut w4 = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        w4.set_skin(Path::new("/nirgends/Test.acs5"), None);
        w4.restore_layout(&WindowLayout::default());
        assert!(!w4.acs4);
        assert_eq!(w4.form.docked_shown("PlaylistFrame"), Some(true));
        assert!(w4.window_layout().skin_frames.is_empty());
    }

    #[test]
    fn names_and_pins() {
        assert!(is_window_command("EQUALIZER.Visible"));
        assert!(is_window_command("Tools.visibility"));
        assert!(is_window_command("AIMPMainForm.Pin"));
        assert!(!is_window_command("Tools.Text"));
        assert!(!is_window_command(".Visible"));
        assert_eq!(known_window("EQUALIZER"), Some(Known::Equalizer));
        assert_eq!(known_window("EqualizerFrame"), Some(Known::Equalizer));
        assert_eq!(known_window("Info"), Some(Known::InfoBox));
        assert_eq!(known_window("JAMPMainForm"), Some(Known::Main));
        assert_eq!(known_window("MusicLibraryFrame"), Some(Known::Library));
        assert_eq!(known_window("Visualizer"), None);
    }
}
