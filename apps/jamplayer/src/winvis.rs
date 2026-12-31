//! H5d (Antwort zu 453–472): Fensterbefehle auf Formularnamen, wie sie ACS4-Skins schreiben.
//!
//! - `<Formular>.Visible` (bzw. `Visibility`) blendet das Formular ein und aus
//!   [UNBESTÄTIGT, Rückfrage 476]:
//!   1. ist es in einem Dock-Bereich eingebettet (auch `PlaylistFrame`), wird der Dock-Bereich
//!      ein- bzw. ausgeblendet ([`jam_skin_engine::Form::toggle_docked`]);
//!   2. sonst die Fenster, die JamPlayer kennt: Equalizer (`EqualizerFrame`, `EQUALIZER`, jeder
//!      Name mit „Equalizer“), Infobox (`InfoBoxWindow`, `Info`), Musikbibliothek
//!      (`MusicLibraryFrame`, jeder Name mit „Library“);
//!   3. BUG-115: sonst ein eigenes Fenster des Skins ([`super::skinforms`]); geprüft vor 2.;
//!   4. sonst bleibt der Befehl ohne Wirkung und wird einmal gemeldet.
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

/// R2c (BUG-058): Formulare, die ACS4-Skins und .jamps beim ersten Start einklappen.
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
        // S2 (BUG-062): abgedockte Playlist – ihr eigenes Fenster aus- bzw. einblenden (auch
        // ihr Schließen-Knopf)
        let stem = jam_skin_format::strip_extension(form).to_ascii_lowercase();
        if let Some(p) = self
            .pl
            .as_mut()
            .filter(|p| p.open && p.name.to_ascii_lowercase() == stem)
        {
            p.hidden = !p.hidden;
            p.generation += 1;
            r.redraw = true;
            return true;
        }
        // R2c (BUG-058): ACS4 und .jamps (jamps-format.md v0.3 §6) – aufklappen bzw. einklappen, das Fenster folgt
        if self.fold_docks {
            if let Some(size) = self.fold_toggle(form) {
                r.redraw = true;
                r.resize = Some(size);
                return true;
            }
        }
        // BUG-137 Teil 2: Fenster eines per Skript abgedockten Formulars – nur ein-/ausblenden
        if let Some(open) = self.undock_open(form) {
            r.redraw |= self.set_undock_open(form, !open);
            return true;
        }
        // Visible: zuerst ein eingebettetes Formular (Dock-Bereich)
        if self.form.toggle_docked(form).is_some() {
            r.redraw = true;
            return true;
        }
        // BUG-115: eigenes Fenster des Skins umschalten
        if let Some(k) = self.skin_window_index(form) {
            let open = !self.skin_window_open(k);
            r.redraw |= self.set_skin_window_open(k, open);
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
            // BUG-146: per Skript abgedockte Bibliothek unter anderem Namen – ihr Fenster
            // ein- bzw. ausblenden, nicht das eigene Bibliotheksfenster öffnen
            Some(Known::Library) if self.ml_undocked_name().is_some() => {
                if let Some(n) = self.ml_undocked_name() {
                    r.redraw |= self.set_undock_open(&n, false);
                }
            }
            // N7 (BUG-082): eingebettete Bibliothek unter anderem Namen (M5: `ml`)
            Some(Known::Library) if self.form.toggle_docked(&self.ml_docked_name()).is_some() => {
                r.redraw = true;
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
    pub(super) fn skin_key(&self) -> Option<String> {
        let p = self.skin_path.as_ref()?;
        Some(p.file_name()?.to_string_lossy().to_lowercase())
    }

    /// BUG-125 (`skin-kompatibilitaet.md` v0.2, Antwort 560): Ist das eingebettete Formular
    /// `name` beim ersten Start verborgen (`InitialVisible` = False im Schema)?
    pub(super) fn docked_initially_hidden(&self, name: &str) -> bool {
        self.form
            .docked_form_named(name)
            .and_then(|f| f.form_property("InitialVisible"))
            .is_some_and(|v| v.trim().eq_ignore_ascii_case("false"))
    }

    /// Klappen die Dock-Bereiche dieses Skins (Startsichtbarkeit nach `InitialVisible` oder
    /// Fenster folgt den Dock-Bereichen nach R2c/`jamps-format.md` §6)?
    fn frames_managed(&self) -> bool {
        self.fold_docks
            || [FOLD_FRAMES[0].to_owned(), self.ml_docked_name()]
                .iter()
                .any(|n| self.docked_initially_hidden(n))
    }

    /// Aktueller Zustand der Dock-Bereiche zum Merken; `None` bei Skins ohne klappbare Bereiche.
    pub(super) fn frame_state_now(&self) -> Option<(String, SkinFrames)> {
        if !self.frames_managed() {
            return None;
        }
        let key = self.skin_key()?;
        let shown = |n: &str| self.form.docked_shown(n);
        Some((
            key,
            SkinFrames {
                playlist: shown(FOLD_FRAMES[0]).unwrap_or(true),
                library: shown(&self.ml_docked_name()).unwrap_or_else(|| self.library_open()),
                w: self.size.0,
                h: self.size.1,
            },
        ))
    }

    /// Zustand der Dock-Bereiche anwenden: gemerkt, sonst erster Start – BUG-125 (Antwort 560):
    /// verborgen sind nur eingebettete Formulare mit `InitialVisible` = False, unabhängig vom
    /// Format; dann Grundgröße. Liefert die Größe des Hauptfensters; `None`, wenn nichts zu tun
    /// ist.
    pub(super) fn apply_frame_state(&mut self) -> Option<(u32, u32)> {
        if !self.frames_managed() {
            return None;
        }
        let key = self.skin_key()?;
        match self.skin_frames.get(&key).copied() {
            None => {
                let hide: Vec<String> = [FOLD_FRAMES[0].to_owned(), self.ml_docked_name()]
                    .into_iter()
                    .filter(|n| self.docked_initially_hidden(n))
                    .collect();
                if hide.is_empty() {
                    return None;
                }
                // Platz der Dock-Bereiche in der Startgröße (fürs spätere Aufklappen)
                let full = self.form.initial_size();
                self.form.layout(full);
                for n in &hide {
                    let n = n.as_str();
                    if self.form.docked_shown(n) == Some(true) {
                        let e = self.form.docked_extent(n).unwrap_or_default();
                        self.folds.insert(n.to_ascii_lowercase(), e);
                        self.form.set_docked_shown(n, false);
                    }
                }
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
                let names = [FOLD_FRAMES[0].to_owned(), self.ml_docked_name()];
                for (k, (n, want)) in names.iter().zip([e.playlist, e.library]).enumerate() {
                    if self.form.set_docked_shown(n, want).is_none() && k == 1 {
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
        frames_window_variant(layout, testskin::FramesVariant::Stacked)
    }

    fn frames_window_variant(layout: &WindowLayout, v: testskin::FramesVariant) -> FormWindow {
        let (skin, _) = super::super::load_skin(&testskin::acs4_frames_variant(v)).unwrap();
        let mut w = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        w.set_skin(Path::new("/nirgends/Klappen.acs4"), None);
        w.restore_layout(layout);
        w
    }

    /// S8 (BUG-066): ACS4-Muster mit eingebetteter Bibliothek und ohne Equalizer-Formular.
    /// Hauptmenü: „Musikbibliothek“ ist wählbar, ihr Haken folgt dem Bereich
    /// `MusicLibraryFrame`, die Wahl klappt ihn auf und zu (das Fenster folgt); „Equalizer“ ist
    /// wählbar und öffnet das eigene Equalizer-Fenster: Schieber, Ein/Aus, Voreinstellung,
    /// Zurücksetzen und Schließen wirken auf den Equalizer der Sitzung.
    #[test]
    fn acs4_menu_library_frame_and_own_equalizer() {
        use super::super::eqwin::EQ_KEY;
        use super::super::owneq::OWN_EQ_SIZE;
        use jam_render::window::WindowContent;
        let (tw, th) = testskin::FRAMES_TOP;
        let mut win = frames_window(&WindowLayout::default());
        let (player, pipe) = jam_audio::Player::offline(jam_core::AudioSpec::new(8000, 1));
        std::mem::forget(pipe);
        win.attach(jam_session::Session::new(player, 1));
        let size = win.initial_size();
        assert_eq!(size, (tw, th), "kompakt");
        win.render(size).unwrap();
        assert!(!win.skin_has_equalizer());
        let main = |w: &FormWindow, id: &str| {
            w.main_menu()
                .into_iter()
                .find(|m| m.id == id)
                .unwrap_or_else(|| panic!("{id} fehlt"))
        };
        let lib = main(&win, "library");
        assert!(lib.enabled, "Musikbibliothek wählbar");
        assert_eq!(lib.mark, jam_skin_engine::menu::Mark::None);
        let r = win.run_menu_command("library");
        assert_eq!(
            r.resize,
            Some((tw, th + testskin::FRAMES_ML_H)),
            "aufgeklappt"
        );
        assert_eq!(win.form.docked_shown("MusicLibraryFrame"), Some(true));
        let lib = main(&win, "library");
        assert_eq!(lib.mark, jam_skin_engine::menu::Mark::Check);
        win.render((tw, th + testskin::FRAMES_ML_H)).unwrap();
        let r = win.run_menu_command("library");
        assert_eq!(r.resize, Some((tw, th)), "eingeklappt");
        // Equalizer: eigenes Fenster
        let eq = main(&win, "eq.window");
        assert!(eq.enabled, "Equalizer wählbar");
        win.run_menu_command("eq.window");
        assert!(win.equalizer_open());
        let env = jam_render::window::PopupEnv {
            origin: (100, 100),
            screen: (0, 0, 1600, 1200),
            positions: false,
            pointer: None,
        };
        let specs = win.extra_windows(&env);
        let spec = specs.iter().find(|s| s.key == EQ_KEY).expect("Fenster");
        assert_eq!(spec.size, OWN_EQ_SIZE);
        assert!(win.render_extra(EQ_KEY, OWN_EQ_SIZE).is_some());
        let dsp = |w: &FormWindow| w.live.as_ref().unwrap().session.player().dsp();
        // Band 0 ganz oben: +15 dB, schaltet ein
        let (bx, by) = super::super::owneq::slider_point(1, 1.0);
        win.extra_pointer(EQ_KEY, PointerEvent::Pressed(bx, by, PointerButton::Left));
        win.extra_pointer(EQ_KEY, PointerEvent::Released(bx, by, PointerButton::Left));
        assert_eq!(dsp(&win).eq.gains_db[0], 15.0);
        assert!(dsp(&win).eq.enabled);
        // Vorverstärkung ziehen: von oben nach unten → −15 dB
        let (px, py) = super::super::owneq::slider_point(0, 1.0);
        let (_, py2) = super::super::owneq::slider_point(0, 0.0);
        win.extra_pointer(EQ_KEY, PointerEvent::Pressed(px, py, PointerButton::Left));
        win.extra_pointer(EQ_KEY, PointerEvent::Moved(px, py2));
        win.extra_pointer(EQ_KEY, PointerEvent::Released(px, py2, PointerButton::Left));
        assert_eq!(dsp(&win).eq.preamp_db, -15.0);
        // Ein/Aus, Voreinstellung (weiter: „Rock“), Zurücksetzen
        let press = |w: &mut FormWindow, t: super::super::owneq::Target| {
            let (x, y) = super::super::owneq::target_point(t);
            w.extra_pointer(EQ_KEY, PointerEvent::Pressed(x, y, PointerButton::Left));
            w.extra_pointer(EQ_KEY, PointerEvent::Released(x, y, PointerButton::Left));
        };
        use super::super::owneq::Target;
        press(&mut win, Target::Enabled);
        assert!(!dsp(&win).eq.enabled);
        press(&mut win, Target::PresetNext);
        let rock = &jam_dsp::window_presets()[1];
        assert_eq!(dsp(&win).eq.gains_db, rock.gains_db);
        assert!(dsp(&win).eq.enabled);
        press(&mut win, Target::Reset);
        assert_eq!(dsp(&win).eq.gains_db, [0.0; jam_dsp::BANDS]);
        press(&mut win, Target::Close);
        assert!(!win.equalizer_open());
        assert!(win.extra_windows(&env).iter().all(|s| s.key != EQ_KEY));
    }

    /// J4 (`theme-jamdark.md` §5.1/§7), `jamps-format.md` v0.3 §6 und Testfall 7: JAM Dark aus
    /// `themes/jamdark` (ohne `CompatibilityMode`, Rückfrage 521) – erster Start kompakt 560×230
    /// ohne Playlist; der Knopf „Playlist“ der rechten Leiste blendet die angedockte Playlist ein
    /// (560×450) und wieder aus; Abdocken verkleinert, Andocken vergrößert das Hauptfenster; keine
    /// Meldung „nicht unterstützt“. Dieselbe Datei als `.acs5` startet ebenso kompakt
    /// (`InitialVisible`, BUG-125) und behält beim Einblenden die Größe (ACS5-Regel).
    #[test]
    fn jamdark_playlist_hide_and_detach() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes/jamdark");
        let built = jam_tools::theme::build(&dir).unwrap();
        assert_eq!(built.skin.compatibility_mode, None);
        let data = jam_skin_format::write_jamps(&built.skin, &[3; 16])
            .unwrap()
            .data;
        let (skin, _) = super::super::load_skin(&data).unwrap();
        let mut win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        win.set_skin(Path::new("/nirgends/JAMDark.jamps"), None);
        win.restore_layout(&WindowLayout::default());
        let size = win.initial_size();
        assert_eq!(size, (560, 230), "kompakt");
        win.render(size).unwrap();
        let btn = (530, 135, 24, 24);
        let r = click(&mut win, btn);
        assert_eq!(r.resize, Some((560, 450)), "einblenden vergrößert");
        win.render((560, 450)).unwrap();
        let r = click(&mut win, btn);
        assert_eq!(r.resize, Some((560, 230)), "ausblenden verkleinert");
        win.render((560, 230)).unwrap();
        let r = click(&mut win, btn);
        assert_eq!(r.resize, Some((560, 450)));
        win.render((560, 450)).unwrap();
        assert!(win.has_detachable());
        let r = win.detach_playlist(false);
        assert_eq!(r.resize, Some((560, 230)), "abdocken verkleinert");
        win.render((560, 230)).unwrap();
        assert!(win.playlist_detached());
        let r = win.dock_playlist();
        assert_eq!(r.resize, Some((560, 450)), "andocken vergrößert");
        assert!(
            win.commands.unknown().is_empty(),
            "{:?}",
            win.commands.unknown()
        );
        // Testfall 7: als ACS5 ausgegeben – BUG-125 (Antwort 560): Start ebenso kompakt nach
        // `InitialVisible` (vorher sichtbar 560×450); Einblenden ändert die Größe nicht
        let jam_skin_format::jamps::Acs5Export::Ready(acs5, _) =
            jam_skin_format::jamps::strip_for_acs5(&built.skin).unwrap()
        else {
            panic!("Export blockiert")
        };
        let data = jam_skin_format::write_acs5(&acs5, &[3; 16]).unwrap().data;
        let (skin, _) = super::super::load_skin(&data).unwrap();
        let mut win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        win.set_skin(Path::new("/nirgends/JAMDark.acs5"), None);
        win.restore_layout(&WindowLayout::default());
        assert_eq!(
            win.initial_size(),
            (560, 230),
            "kompakt nach InitialVisible"
        );
        assert_eq!(win.form.docked_shown("PlaylistFrame"), Some(false));
        win.render((560, 230)).unwrap();
        let r = click(&mut win, btn);
        assert_eq!(r.resize, None, "ACS5: Größe bleibt");
        assert_eq!(win.form.docked_shown("PlaylistFrame"), Some(true));
    }

    /// BUG-099: Abdocken verkleinert das Hauptfenster von JAM Dark um den Bereich der Playlist –
    /// auch nach Ändern der Größe, wiederholt und mit einem anders benannten Skin (Dateiname
    /// mit Version) – und vergrößert es nie, auch nicht als ACS5 unter der Startgröße.
    #[test]
    fn jamdark_detach_never_enlarges() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes/jamdark");
        let built = jam_tools::theme::build(&dir).unwrap();
        let data = jam_skin_format::write_jamps(&built.skin, &[3; 16])
            .unwrap()
            .data;
        let (skin, _) = super::super::load_skin(&data).unwrap();
        let btn = (530, 135, 24, 24);
        for name in ["JAMDark.jamps", "JAMDark-0.14.1.jamps"] {
            let mut win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
            win.set_skin(&Path::new("/nirgends").join(name), None);
            win.restore_layout(&WindowLayout::default());
            win.render((560, 230)).unwrap();
            assert_eq!(click(&mut win, btn).resize, Some((560, 450)));
            // vom Nutzer vergrößert: nur die Höhe der Playlist geht weg
            win.render((700, 600)).unwrap();
            let r = win.detach_playlist(false);
            assert_eq!(r.resize, Some((700, 230)), "{name}");
            win.render((700, 230)).unwrap();
            assert_eq!(win.dock_playlist().resize, Some((700, 600)), "{name}");
            win.render((700, 600)).unwrap();
            // wiederholt, auch durch Ziehen
            for drag in [false, true, false] {
                let r = win.detach_playlist(drag);
                assert_eq!(r.resize, Some((700, 230)), "{name} {drag}");
                win.render((700, 230)).unwrap();
                assert_eq!(win.dock_playlist().resize, Some((700, 600)));
                win.render((700, 600)).unwrap();
            }
        }
        // als ACS5 (natives Verhalten, kein Nachbar): kleiner als die Startgröße gezogen,
        // Abdocken vergrößert nicht auf die Startgröße
        let jam_skin_format::jamps::Acs5Export::Ready(acs5, _) =
            jam_skin_format::jamps::strip_for_acs5(&built.skin).unwrap()
        else {
            panic!("Export blockiert")
        };
        let data = jam_skin_format::write_acs5(&acs5, &[3; 16]).unwrap().data;
        let (skin, _) = super::super::load_skin(&data).unwrap();
        let mut win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        win.set_skin(Path::new("/nirgends/JAMDark.acs5"), None);
        win.restore_layout(&WindowLayout::default());
        let min = win.form.min_size();
        let small = (min.0.max(560), min.1.max(300));
        win.render(small).unwrap();
        let r = win.detach_playlist(false);
        let s = r.resize.expect("Größe beim Abdocken");
        assert!(s.0 <= small.0 && s.1 <= small.1, "{s:?} > {small:?}");
    }

    /// N6 (BUG-077, Antwort 532): Startzustand der Nebenfenster steht im Schema.
    #[test]
    fn jamdark_side_windows_hidden_initially() {
        // Antwort 532: Equalizer, Bibliothek und Infobox beim ersten Laden verborgen, im Menü
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes/jamdark");
        let built = jam_tools::theme::build(&dir).unwrap();
        for (name, display) in [
            ("EqualizerFrame", "Equalizer"),
            ("MusicLibraryFrame", "Music Library"),
            ("InfoBoxWindow", "Information Box"),
        ] {
            let form = jam_skin_engine::Form::load(&built.skin, name).unwrap();
            assert_eq!(
                form.form_property("InitialVisible"),
                Some("False"),
                "{name}"
            );
            assert_eq!(form.form_property("RegisterInMenu"), Some("True"), "{name}");
            assert_eq!(form.form_property("DisplayName"), Some(display), "{name}");
        }
        let main = jam_skin_engine::Form::load(&built.skin, "AIMPMainForm").unwrap();
        assert_eq!(main.form_property("InitialVisible"), None);
    }

    /// W-4/W-5: Spaltenköpfe der Bibliothek in JAM Dark 10 px höher als in 0.14.1, Text 8 px vom
    /// linken und rechten Rand (`theme-jamdark.md` v0.6).
    #[test]
    fn jamdark_library_header_taller() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes/jamdark");
        let built = jam_tools::theme::build(&dir).unwrap();
        let header = |skin: &jam_skin_format::Skin| {
            let mut form = jam_skin_engine::Form::load(skin, "MusicLibraryFrame").unwrap();
            let size = form.initial_size();
            form.layout(size);
            let mut surf = jam_render::Surface::new(size.0, size.1).unwrap();
            form.render(&mut surf);
            let r = form
                .nodes()
                .iter()
                .find(|n| n.link.as_deref() == Some("MLTable"))
                .unwrap()
                .rect;
            form.library_header_bottom().expect("Kopfzeile") - r.y
        };
        let now = header(&built.skin);
        // Vergleich: dieselben Bilder ohne Inhaltsabstände (Stand 0.14.1)
        let mut old = built.skin.clone();
        for r in old.resources.iter_mut().filter(|r| {
            r.kind == jam_skin_format::ResourceKind::Image && r.name.starts_with("ML.ColumnHeader@")
        }) {
            let mut img = jam_skin_format::image::read_image(&r.data).unwrap();
            let l = img.layout.as_mut().unwrap();
            let c = l.content_offsets;
            // Varianten je dpi: umgerechnet (96 dpi: 8, 5, 8, 5)
            let k = f64::from(img.xdpi.unwrap_or(96)) / 96.0;
            let px = |v: f64| (v * k).round() as i32;
            assert_eq!(
                (c.left, c.top, c.right, c.bottom),
                (px(8.0), px(5.0), px(8.0), px(5.0)),
                "{}",
                r.name
            );
            l.content_offsets = Default::default();
            r.data = jam_skin_format::image::write_aclimg32(&img).unwrap();
        }
        let before = header(&old);
        assert_eq!(now - before, 10, "{before} → {now}");
    }

    /// N2 (BUG-077): JAM Dark setzt die Farben der Bibliothekslisten selbst, und zwar dort, wo
    /// die Referenzumgebung sie liest: unter `Style` (`skin-list-controls.md` §3.1), beim
    /// Gruppierungsbaum zusätzlich unter `StyleTreeList` (Rückfrage 509); nichts davon auf
    /// Elementebene. Gezeichnet: Grund und Zeilen in den Skin-Farben, nicht hell.
    #[test]
    fn jamdark_library_colors_explicit() {
        use jam_skin_format::xml::Element;
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes/jamdark");
        let built = jam_tools::theme::build(&dir).unwrap();
        let mut form = jam_skin_engine::Form::load(&built.skin, "MusicLibraryFrame").unwrap();
        let find = |ps: &[Element], n: &str| -> bool {
            ps.iter().any(|e| {
                e.get_attr("name")
                    .is_some_and(|v| v.eq_ignore_ascii_case(n))
            })
        };
        let group = |ps: &[Element], g: &str| -> Vec<Element> {
            ps.iter()
                .find(|e| e.get_attr("name") == Some(g))
                .map(|e| e.children.clone())
                .unwrap_or_default()
        };
        const COLORS: [&str; 6] = [
            "BackgroundColor",
            "RowColor1",
            "RowColor2",
            "RowColorText",
            "RowColorSelectedText",
            "RowColorFocusedText",
        ];
        for (link, tree) in [("MLTable", false), ("MLGroupingTree", true)] {
            let n = form
                .nodes()
                .iter()
                .find(|n| n.link.as_deref() == Some(link))
                .unwrap_or_else(|| panic!("{link} fehlt"));
            let style = group(&n.properties, "Style");
            for c in COLORS {
                assert!(find(&style, c), "{link}: Style.{c} fehlt");
                assert!(!find(&n.properties, c), "{link}: {c} auf Elementebene");
            }
            assert!(find(&style, "Borders") && find(&style, "ParentBackground"));
            if tree {
                let t = group(&n.properties, "StyleTreeList");
                for c in COLORS {
                    assert!(find(&t, c), "StyleTreeList.{c} fehlt");
                }
            }
        }
        let size = form.initial_size();
        form.layout(size);
        let mut surf = jam_render::Surface::new(size.0, size.1).unwrap();
        form.render(&mut surf);
        let px = |x: i32, y: i32| {
            let p = surf.pixel(x, y).unwrap();
            [p[2], p[1], p[0]] // BGRA
        };
        let (window, surface) = ([0x1B, 0x1B, 0x1E], [0x22, 0x22, 0x26]);
        for link in ["MLTable", "MLGroupingTree"] {
            let r = form
                .nodes()
                .iter()
                .find(|n| n.link.as_deref() == Some(link))
                .unwrap()
                .rect;
            // unten links im Zeilenbereich (ohne Bildlaufleisten, Kopf und Index)
            let c = px(r.x + 2, r.y + r.h - 20);
            assert!(
                c == window || c == surface,
                "{link}: Grund {c:?} statt Skin-Farbe"
            );
        }
    }

    /// BUG-094 (`theme-jamdark.md` §5.1 v0.3): JAM Dark hat rechts neben dem Informationsblock
    /// eine ACS5-Spektrumanzeige mit 24 Bändern in den Farben des Themes, links neben der
    /// schmalen Pegelanzeige `jam.LevelMeter`, die bleibt; die Textzeilen enden davor.
    #[test]
    fn jamdark_spectrum_beside_level_meter() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes/jamdark");
        let built = jam_tools::theme::build(&dir).unwrap();
        let mut form = jam_skin_engine::Form::load(&built.skin, MAIN_FORM).unwrap();
        form.layout((560, 230));
        let i = form
            .nodes()
            .iter()
            .position(|n| n.name.as_deref() == Some("mfSpectrum"))
            .expect("Spektrumanzeige");
        let spec = form.nodes()[i].clone();
        assert!(spec.class.eq_ignore_ascii_case("SpectrumDisplay"));
        let (n, w, gap) = form.spectrum_columns(i);
        assert_eq!((n, w, gap), (24, 2, 1));
        let meter = form.find("mfLevel").expect("Pegelanzeige bleibt").rect;
        assert_eq!(
            spec.rect.right() + 8,
            meter.x,
            "links neben der Pegelanzeige"
        );
        assert_eq!((spec.rect.y, spec.rect.h), (meter.y, meter.h));
        for line in ["mfTitle", "mfLine2", "mfLine3", "mfLine4", "mfLine5"] {
            let r = form.find(line).unwrap().rect;
            assert!(
                r.right() <= spec.rect.x,
                "{line} endet vor der Anzeige: {r:?}"
            );
        }
        // Farben des Themes (Quelle): Säulen Akzent 2, Spitzen Akzent 1
        let xml = std::fs::read_to_string(dir.join("AIMPMainForm.xml")).unwrap();
        let at = xml.find("name=\"mfSpectrum\"").unwrap();
        let block = &xml[at..at + xml[at..].find("</control>").unwrap()];
        let accent = |name: &str| {
            let k = block.find(&format!("name=\"{name}\"")).unwrap();
            let v = &block[k..];
            let k = v.find("value=\"").unwrap() + 7;
            v[k..k + v[k..].find('"').unwrap()].to_owned()
        };
        assert_eq!(accent("Color"), "Skin.Color.Accent2");
        assert_eq!(accent("PeakColor"), "Skin.Color.Accent1");
    }

    /// Nachbesserung JAM Dark: Die Zeitanzeige beginnt bündig mit dem Cover (x 13); von den drei
    /// Anzeigen der Dauer ist genau die zur Länge der Position passende sichtbar (m:ss, mm:ss,
    /// h:mm:ss), sie beginnt ein Leerzeichen hinter der Position.
    #[test]
    fn jamdark_time_display_follows_position() {
        use jam_skin_engine::playback::{PlayStatus, PlaybackState, TrackData};
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes/jamdark");
        let built = jam_tools::theme::build(&dir).unwrap();
        let mut form = jam_skin_engine::Form::load(&built.skin, MAIN_FORM).unwrap();
        let x_of = |f: &jam_skin_engine::Form, n: &str| f.find(n).map(|n| (n.rect.x, n.visible));
        for (pos_s, shown) in [(14, 0), (754, 1), (3700, 2)] {
            let st = PlaybackState {
                status: PlayStatus::Playing,
                position_ms: pos_s * 1000,
                track: Some(TrackData {
                    duration_ms: 4_000_000,
                    ..TrackData::default()
                }),
                ..PlaybackState::default()
            };
            form.set_pin_source(std::sync::Arc::new(st.pin_source()));
            form.refresh_bindings();
            form.layout((560, 450));
            assert_eq!(x_of(&form, "mfPosition"), Some((13, true)));
            for k in 0..3 {
                let (_, vis) = x_of(&form, &format!("mfDuration{k}")).unwrap();
                assert_eq!(vis, k == shown, "Position {pos_s} s, Dauer {k}");
            }
        }
        let xs: Vec<i32> = (0..3)
            .map(|k| x_of(&form, &format!("mfDuration{k}")).unwrap().0)
            .collect();
        assert_eq!(xs, [13 + 21 + 3, 13 + 27 + 3, 13 + 36 + 3]);
    }

    /// S2 (BUG-061, BUG-062): ACS4-Muster mit gemerktem Zustand (Playlist sichtbar). Der Knopf
    /// `PlaylistFrame.Visible` blendet die eingedockte Playlist aus und ein, das Fenster
    /// schrumpft bzw. wächst um ihre Höhe (auch ohne vorher gemessenen Platz); Abdocken
    /// verkleinert, Andocken vergrößert das Hauptfenster; abgedockt blendet derselbe Knopf bzw.
    /// der Schließen-Knopf (dieselbe Aktion) ihr Fenster aus und ein, `PlaylistFrame.Visible`
    /// folgt; keine Meldung „nicht unterstützt“.
    #[test]
    fn acs4_playlist_hide_detach_and_close() {
        let (tw, th) = testskin::FRAMES_TOP;
        let pl = testskin::FRAMES_PL_H;
        let mut l = WindowLayout::default();
        l.skin_frames.insert(
            "klappen.acs4".into(),
            SkinFrames {
                playlist: true,
                library: false,
                w: tw,
                h: th + pl,
            },
        );
        let mut win = frames_window(&l);
        assert_eq!(win.initial_size(), (tw, th + pl));
        win.render((tw, th + pl)).unwrap();
        // eingedockt ausblenden und einblenden
        let r = click(&mut win, testskin::FRAMES_PL_BTN);
        assert_eq!(r.resize, Some((tw, th)), "ausblenden verkleinert");
        win.render((tw, th)).unwrap();
        let r = click(&mut win, testskin::FRAMES_PL_BTN);
        assert_eq!(r.resize, Some((tw, th + pl)), "einblenden vergrößert");
        win.render((tw, th + pl)).unwrap();
        // abdocken: das Hauptfenster verliert die Höhe der Playlist
        assert!(win.has_detachable());
        let r = win.detach_playlist(false);
        assert_eq!(r.resize, Some((tw, th)), "abdocken verkleinert");
        win.render((tw, th)).unwrap();
        assert!(win.playlist_detached());
        assert_eq!(win.pl_specs().len(), 1);
        let shown = |w: &mut FormWindow| {
            w.update();
            w.form
                .pin_value("PlaylistFrame", "Visible")
                .map(|v| v.is_true())
        };
        assert_eq!(shown(&mut win), Some(true));
        // abgedockt: der Knopf blendet ihr Fenster aus, das Hauptfenster bleibt
        let r = click(&mut win, testskin::FRAMES_PL_BTN);
        assert_eq!(r.resize, None);
        assert!(r.redraw);
        assert!(win.pl_specs().is_empty(), "Fenster verborgen");
        assert_eq!(shown(&mut win), Some(false), "Zustand am Knopf");
        click(&mut win, testskin::FRAMES_PL_BTN);
        assert_eq!(win.pl_specs().len(), 1, "wieder da");
        assert_eq!(shown(&mut win), Some(true));
        // Schließen-Knopf der abgedockten Playlist (dieselbe Aktion aus ihrem Formular)
        use jam_skin_engine::ActionHandler;
        assert!(super::super::Handler(win.commands.clone()).execute("PlaylistFrame.Visible"));
        let mut r = Reaction::default();
        win.run_commands(&mut r);
        assert!(win.pl_specs().is_empty());
        assert!(
            win.commands.unknown().is_empty(),
            "{:?}",
            win.commands.unknown()
        );
        // andocken: das Hauptfenster wächst wieder um die Playlist, sie ist sichtbar
        let r = win.dock_playlist();
        assert_eq!(r.resize, Some((tw, th + pl)), "andocken vergrößert");
        assert!(!win.playlist_detached());
        assert_eq!(win.form.docked_shown("PlaylistFrame"), Some(true));
    }

    /// Gemerkter Zustand des Musters: Playlist sichtbar, Bibliothek wie `library`, Größe.
    fn frames_memory(library: bool, w: u32, h: u32) -> WindowLayout {
        let mut l = WindowLayout::default();
        l.skin_frames.insert(
            "klappen.acs4".into(),
            SkinFrames {
                playlist: true,
                library,
                w,
                h,
            },
        );
        l
    }

    /// D0a (BUG-061, Befund Messa): Abdocken durch Ziehen der Reiterleiste aus dem
    /// Hauptfenster. Innerhalb des Fensters bleibt alles, ein Loslassen vergisst den Druck;
    /// verlässt die Maus mit gedrückter Taste das Fenster, dockt die Playlist ab und das
    /// Hauptfenster verliert ihre Höhe – auch wenn ihr Dock-Bereich eine Mindesthöhe hat (der
    /// leere Bereich ist verborgen). Andocken stellt die Höhe wieder her.
    #[test]
    fn acs4_drag_playlist_head_detaches_and_shrinks() {
        use jam_render::window::{PointerButton, WindowContent};
        let (tw, th) = testskin::FRAMES_TOP;
        let pl = testskin::FRAMES_PL_H;
        let l = frames_memory(false, tw, th + pl);
        let mut win = frames_window_variant(&l, testskin::FramesVariant::StackedTabs);
        assert_eq!(win.initial_size(), (tw, th + pl));
        win.render((tw, th + pl)).unwrap();
        let (x, y) = (10, th as i32 + 5);
        // ACS4: `PlaylistTabs` wird beim Umwandeln zu `TabControl`
        assert_eq!(win.form.class_at(x, y), Some("TabControl"));
        // Druck, Loslassen, dann hinaus: nichts
        win.pointer(PointerEvent::Pressed(x, y, PointerButton::Left));
        win.pointer(PointerEvent::Released(x, y, PointerButton::Left));
        let r = win.pointer(PointerEvent::Moved(x, (th + pl) as i32 + 30));
        assert_eq!(r.resize, None);
        assert!(!win.playlist_detached());
        // Druck, innerhalb ziehen: nichts; hinaus: abgedockt, Fenster kleiner
        win.pointer(PointerEvent::Pressed(x, y, PointerButton::Left));
        let r = win.pointer(PointerEvent::Moved(x + 30, y + 40));
        assert_eq!(r.resize, None);
        let r = win.pointer(PointerEvent::Moved(x, (th + pl) as i32 + 30));
        assert_eq!(r.resize, Some((tw, th)), "abdocken verkleinert");
        assert!(win.playlist_detached());
        assert_eq!(win.pl_specs().len(), 1);
        assert!(
            win.form.min_size().1 <= th,
            "keine Mindesthöhe des leeren Bereichs"
        );
        win.render((tw, th)).unwrap();
        // andocken: wieder mit Playlist
        let r = win.dock_playlist();
        assert_eq!(r.resize, Some((tw, th + pl)), "andocken vergrößert");
        assert_eq!(win.form.docked_shown("PlaylistFrame"), Some(true));
    }

    /// D0d (BUG-074, Befund M5): Playlist neben der Bibliothek. Ziehen der Reiterleiste aus
    /// dem Fenster dockt ab; das Hauptfenster behält seine Größe, die Bibliothek nimmt die
    /// ganze Breite ein. Andocken: gleiche Größe, Playlist wieder links.
    #[test]
    fn acs4_side_playlist_detach_keeps_size() {
        use jam_render::window::{PointerButton, WindowContent};
        let (_, th) = testskin::FRAMES_TOP;
        let pl = testskin::FRAMES_PL_H;
        let size = (testskin::FRAMES_INITIAL_W, th + pl);
        let l = frames_memory(true, size.0, size.1);
        let mut win = frames_window_variant(&l, testskin::FramesVariant::Side);
        assert_eq!(win.initial_size(), size);
        win.render(size).unwrap();
        let plr = win.form.docked_form_rect("PlaylistFrame").unwrap();
        let mlr = win.form.docked_form_rect("MusicLibraryFrame").unwrap();
        assert_eq!(plr.w, testskin::FRAMES_SIDE_PL_W as i32, "{plr:?}");
        assert_eq!(mlr.x, plr.right(), "Bibliothek rechts daneben");
        assert_eq!(win.form.docked_beside_neighbor("PlaylistFrame"), Some(true));
        let (x, y) = (10, th as i32 + 5);
        // ACS4: `PlaylistTabs` wird beim Umwandeln zu `TabControl`
        assert_eq!(win.form.class_at(x, y), Some("TabControl"));
        win.pointer(PointerEvent::Pressed(x, y, PointerButton::Left));
        let r = win.pointer(PointerEvent::Moved(-20, y));
        assert_eq!(r.resize, Some(size), "Größe bleibt");
        assert!(win.playlist_detached());
        win.render(size).unwrap();
        let mlr = win.form.docked_form_rect("MusicLibraryFrame").unwrap();
        assert_eq!(
            (mlr.x, mlr.w),
            (0, size.0 as i32),
            "Bibliothek füllt die Breite"
        );
        let r = win.dock_playlist();
        assert_eq!(r.resize, Some(size), "Größe bleibt beim Andocken");
        win.render(size).unwrap();
        let plr = win.form.docked_form_rect("PlaylistFrame").unwrap();
        assert_eq!(plr.w, testskin::FRAMES_SIDE_PL_W as i32);
    }

    /// BUG-082 (M5, Prüfliste 0.13.0): Playlist-Bereich `laClient` in einem Behälter ohne
    /// Textur, Bibliothek `laRight` mit fester Breite. Nach dem Abdocken ist der leere Behälter
    /// verborgen und die Bibliothek nimmt die ganze Breite ein (keine durchsichtige Fläche);
    /// Klicks in den frei gewordenen Teil treffen die Bibliothek. Andocken stellt alles her.
    #[test]
    fn acs4_nested_side_playlist_detach_fills() {
        use jam_render::window::{PointerButton, WindowContent};
        let (_, th) = testskin::FRAMES_TOP;
        let size = (
            testskin::FRAMES_INITIAL_W.max(testskin::FRAMES_SIDE_PL_W + testskin::FRAMES_SIDE_ML_W),
            th + testskin::FRAMES_PL_H,
        );
        let l = frames_memory(true, size.0, size.1);
        let mut win = frames_window_variant(&l, testskin::FramesVariant::SideNested);
        win.render(size).unwrap();
        let mlr = win.form.docked_form_rect("MusicLibraryFrame").unwrap();
        let plr = win.form.docked_form_rect("PlaylistFrame").unwrap();
        let ml_w = mlr.w;
        assert!(ml_w >= testskin::FRAMES_SIDE_ML_W as i32, "{mlr:?}");
        assert!(ml_w < size.0 as i32 / 2 + 60, "{mlr:?}");
        assert_eq!(plr.right(), mlr.x, "Playlist links daneben");
        assert_eq!(win.form.docked_beside_neighbor("PlaylistFrame"), Some(true));
        let (x, y) = (10, th as i32 + 5);
        win.pointer(PointerEvent::Pressed(x, y, PointerButton::Left));
        let r = win.pointer(PointerEvent::Moved(-20, y));
        assert_eq!(r.resize, Some(size), "Größe bleibt");
        assert!(win.playlist_detached());
        let s = win.render(size).unwrap();
        let mlr = win.form.docked_form_rect("MusicLibraryFrame").unwrap();
        assert_eq!(
            (mlr.x, mlr.w),
            (0, size.0 as i32),
            "Bibliothek füllt die Breite"
        );
        // keine durchsichtige Fläche, wo die Playlist war
        let s = s.flattened();
        let alpha = s.pixel(x, y + 20).map(|p| p[3]);
        assert_eq!(alpha, Some(255), "Fläche gedeckt");
        assert_eq!(
            win.form.class_at(x, y + 20).is_some(),
            win.form.class_at(mlr.right() - 5, y + 20).is_some()
        );
        let r = win.dock_playlist();
        assert_eq!(r.resize, Some(size), "Größe bleibt beim Andocken");
        win.render(size).unwrap();
        let mlr = win.form.docked_form_rect("MusicLibraryFrame").unwrap();
        let plr = win.form.docked_form_rect("PlaylistFrame").unwrap();
        assert_eq!(mlr.w, ml_w);
        assert_eq!(plr.right(), mlr.x);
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
        assert!(win.fold_docks);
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
        assert!(!w4.fold_docks);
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

    /// BUG-125 (`skin-kompatibilitaet.md` §1/K2, Antworten 559/560): Dieselbe Struktur wie
    /// BlissLite als ACS3 (Variante B), ACS4 und ACS5 startet gleich – 450×607 mit eingebetteter Playlist
    /// (`SizeMinimal` des Dock-Bereichs zählt), die Bibliothek als eigenes Fenster, gleiches
    /// Bild; der Start hängt nicht am Format.
    #[test]
    fn bliss_structure_same_in_acs4_and_acs5() {
        let mut frames = Vec::new();
        for (fmt, file) in [
            // N12: auch ACS3 Variante B (nach der Umwandlung derselbe Objektbaum)
            (testskin::BlissFormat::Acs3B, "BlissNachbau.acs3"),
            (testskin::BlissFormat::Acs4, "BlissNachbau.acs4"),
            (testskin::BlissFormat::Acs5, "BlissNachbau.acs5"),
        ] {
            let (skin, _) = super::super::load_skin(&testskin::bliss_like(fmt)).unwrap();
            let mut win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
            win.set_skin(Path::new(&format!("/nirgends/{file}")), None);
            win.restore_layout(&WindowLayout::default());
            let size = win.initial_size();
            assert_eq!(size, testskin::BLISS_SIZE, "{fmt:?}");
            assert_eq!(
                win.form.docked_shown("PlaylistFrame"),
                Some(true),
                "{fmt:?}"
            );
            assert!(
                win.library_open(),
                "{fmt:?}: Bibliothek als eigenes Fenster"
            );
            let s = win.render(size).unwrap();
            frames.push(s.data().to_vec());
        }
        assert!(frames[0] == frames[1], "gleiches Bild in ACS3 und ACS4");
        assert!(frames[1] == frames[2], "gleiches Bild in ACS4 und ACS5");
    }

    /// W-8 (`theme-jamdark.md` v0.7 §5 Nr. 1): JAM Dark zeigt bei laufender Aufnahme
    /// „recording“ in Rot unter der Zeitanzeige, linksbündig mit ihr, in der Zeile der
    /// Transportknöpfe ohne sie zu überdecken; es blinkt 1 s an / 1 s aus über Skin-Mittel
    /// (Zeitgeber `RecBlinkTimer` → Zähler `RecBlink`) – als `.jamps` und als ACS5-Export
    /// gleich. Ohne Aufnahme verborgen.
    #[test]
    fn jamdark_recording_indicator_blinks() {
        use jam_skin_engine::{PlaybackState, RadioCapture};
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes/jamdark");
        let built = jam_tools::theme::build(&dir).unwrap();
        let jam_skin_format::jamps::Acs5Export::Ready(acs5, _) =
            jam_skin_format::jamps::strip_for_acs5(&built.skin).unwrap()
        else {
            panic!("Export blockiert")
        };
        let jamps = jam_skin_format::write_jamps(&built.skin, &[3; 16])
            .unwrap()
            .data;
        let acs5 = jam_skin_format::write_acs5(&acs5, &[3; 16]).unwrap().data;
        let recording = |on: bool| {
            let st = PlaybackState {
                radio_capture: Some(RadioCapture {
                    active: on,
                    ..RadioCapture::default()
                }),
                ..PlaybackState::default()
            };
            std::sync::Arc::new(st.pin_source())
        };
        for data in [jamps, acs5] {
            let (skin, _) = super::super::load_skin(&data).unwrap();
            let mut f = jam_skin_engine::Form::load(&skin, MAIN_FORM).unwrap();
            f.set_pin_source(recording(false));
            f.layout((560, 230));
            let rec = |f: &jam_skin_engine::Form| f.find("mfRecording").unwrap().visible;
            assert!(!rec(&f), "ohne Aufnahme verborgen");
            f.set_pin_source(recording(true));
            f.layout((560, 230));
            assert!(rec(&f), "Aufnahme: sichtbar");
            // Zeittakt ab Beginn der Aufnahme (der Player taktet laufend)
            f.advance_clock(0);
            let r = f.find("mfRecording").unwrap().rect;
            let pos = f.find("mfPosition").unwrap().rect;
            assert_eq!(r.x, pos.x, "linksbündig mit der Zeitanzeige");
            assert!(r.y >= pos.bottom(), "unter der Zeitanzeige");
            let prev = f.find("mfPrev").unwrap().rect;
            assert!(r.right() <= prev.x, "überdeckt keinen Knopf");
            assert!(
                r.y < prev.bottom() && r.bottom() > prev.y,
                "Zeile der Transportknöpfe"
            );
            // Blinken: nach 1 s aus, nach 2 s wieder an
            f.advance_clock(1000);
            f.layout((560, 230));
            assert!(!rec(&f), "1 s: aus");
            f.advance_clock(2000);
            f.layout((560, 230));
            assert!(rec(&f), "2 s: an");
            // Aufnahme beendet: verborgen
            f.set_pin_source(recording(false));
            f.layout((560, 230));
            assert!(!rec(&f));
        }
    }
}
