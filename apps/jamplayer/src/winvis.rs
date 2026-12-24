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

use super::{eqwin, formwins, merge_reaction, mlwin, FormWindow, Reaction, MAIN_FORM};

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

    /// Fensterbefehl ohne Ziel: einmal melden (wie unbekannte Aktionen).
    fn report_window_command(&self, a: &str) {
        self.commands
            .report_unknown(format!("Fenster „{}“", crate::actnames::own_action_name(a)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
