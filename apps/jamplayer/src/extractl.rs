//! H5c (Antwort 451 Nr. 3 und 4): weitere Befehle und Menüs, die ACS4-Skins aufrufen.
//!
//! - **A-B-Wiederholung** (`acPlayerRepeatPartAB`, eigener Name `player.repeat_ab`): erster
//!   Druck merkt Punkt A, zweiter Punkt B (nach A), dritter hebt auf. Erreicht die Wiedergabe B,
//!   springt sie nach A; ein anderer Titel oder Stopp hebt auf [UNBESTÄTIGT, Rückfrage 455].
//! - **Visualisierung** (`acVisualNext`/`acVisualPrev`): nächste bzw. vorige Darstellung wie ein
//!   Klick auf die `VisualDisplay` (aus → Spektrum → Oszilloskop).
//! - **Playlist-Verwaltung** (`acPlaylistManager`): die Playlist-Liste (`pmPlaylistList`) an der
//!   Stelle des Drucks [UNBESTÄTIGT, Rückfrage 456].
//! - **`DSPPluginInfo`**: Meldung, dass JamPlayer keine DSP-Plugins lädt.
//! - **Eigene Inhalte für unbekannte Menüs** (Rückfragen 459–468, R2: 489), bis das Spec-Team sie
//!   beobachtet hat: [`FormWindow::extra_menu_items`].

use std::path::PathBuf;
use std::time::Duration;

use jam_core::PlayerState;
use jam_render::window::Reaction;
use jam_skin_engine::menu::{Mark, MenuItem};
use jam_skin_engine::{MenuRequest, PopupMenu, VisualMode};

use super::FormWindow;

/// Befehlskennung eines Eintrags eines `CustomContextMenu` (`custom:<Nr>`, Antwort 548).
const CUSTOM_PREFIX: &str = "custom:";
use crate::i18n::tr;

/// Stand der A-B-Wiederholung: Titel, Punkt A, Punkt B (falls gesetzt).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AbRepeat {
    pub track: Option<PathBuf>,
    pub a: Option<Duration>,
    pub b: Option<Duration>,
}

impl AbRepeat {
    /// Stand nach einem Druck bei `pos` im Titel `track`: A setzen, dann B (nach A), dann
    /// aufheben; in einem anderen Titel beginnt es neu mit A.
    pub fn pressed(&self, track: Option<PathBuf>, pos: Duration) -> AbRepeat {
        match (self.a, self.b, self.track == track) {
            (None, _, _) | (_, _, false) => AbRepeat {
                track,
                a: Some(pos),
                b: None,
            },
            (Some(a), None, true) if pos > a => AbRepeat {
                track,
                a: Some(a),
                b: Some(pos),
            },
            _ => AbRepeat::default(),
        }
    }

    /// Sprungziel A, wenn die Wiedergabe bei `pos` B erreicht hat.
    pub fn jump(&self, pos: Duration) -> Option<Duration> {
        match (self.a, self.b) {
            (Some(a), Some(b)) if pos >= b => Some(a),
            _ => None,
        }
    }
}

impl FormWindow {
    /// Weitere Befehle (siehe Moduldoku); `false`, wenn `a` keiner davon ist.
    pub(super) fn extra_command(&mut self, a: &str, r: &mut Reaction) -> bool {
        match a {
            "acPlayerRepeatPartAB" => r.redraw |= self.ab_press(),
            "acVisualNext" | "acVisualPrev" => {
                let now = self.form.visual_mode();
                let m = if a == "acVisualNext" {
                    now.next()
                } else {
                    now.prev()
                };
                self.visual_mode_changed(Some(m));
                r.redraw = true;
            }
            "acPlaylistManager" => {
                let (x, y) = self.form.last_press().unwrap_or((0, 0));
                self.menu_request =
                    Some((MenuRequest::Button(PopupMenu::PlaylistList, x, y), None));
                r.redraw = true;
            }
            "DSPPluginInfo" => {
                self.notice(tr("dsp.plugin_info"), tr("dsp.plugin_info.none"));
                r.redraw = true;
            }
            _ => return false,
        }
        true
    }

    /// Druck auf A-B: A setzen, dann B, dann aufheben. Liefert, ob sich etwas änderte.
    fn ab_press(&mut self) -> bool {
        let Some(l) = self.live.as_ref() else {
            return false;
        };
        let s = &l.session;
        if s.state() == PlayerState::Stopped {
            let had = self.ab != AbRepeat::default();
            self.ab = AbRepeat::default();
            return had;
        }
        let pos = s.position();
        let track = self.state.track.as_ref().map(|t| t.path.clone());
        self.ab = self.ab.pressed(track, pos);
        eprintln!(
            "A-B: {}",
            match (self.ab.a, self.ab.b) {
                (Some(a), Some(b)) =>
                    format!("{:.1} s – {:.1} s", a.as_secs_f64(), b.as_secs_f64()),
                (Some(a), None) => format!("A = {:.1} s", a.as_secs_f64()),
                _ => tr("ab.off").to_owned(),
            }
        );
        true
    }

    /// Takt der A-B-Wiederholung: bei B nach A springen; anderer Titel oder Stopp hebt auf.
    /// Liefert, ob gesprungen bzw. aufgehoben wurde.
    pub(super) fn ab_tick(&mut self) -> bool {
        if self.ab.a.is_none() {
            return false;
        }
        let track = self.state.track.as_ref().map(|t| t.path.clone());
        let Some(l) = self.live.as_mut() else {
            return false;
        };
        let s = &mut l.session;
        if s.state() == PlayerState::Stopped || track != self.ab.track {
            self.ab = AbRepeat::default();
            return true;
        }
        match self.ab.jump(s.position()) {
            Some(a) if s.state() == PlayerState::Playing => {
                s.seek(a);
                true
            }
            _ => false,
        }
    }

    /// Stand der A-B-Wiederholung (Tests).
    #[cfg(test)]
    pub fn ab_repeat(&self) -> &AbRepeat {
        &self.ab
    }

    /// Eigene Inhalte für Menüs, die der Player noch nicht kennt (H5c, Antwort 451 Nr. 4;
    /// je Menü eine Rückfrage 459–468). `None`: kein solches Menü.
    pub fn extra_menu_items(&self, name: &str) -> Option<Vec<MenuItem>> {
        let is = |n: &str| name.trim().eq_ignore_ascii_case(n);
        let lib = self.library.is_some();
        Some(if is("pmPlaylistMain") {
            // Hauptmenü der Playlist: wie das Kontextmenü der Playlist
            self.playlist_menu()
        } else if is("pmDisplay") {
            let m = self.form.visual_mode();
            vec![
                MenuItem::new("vis:off", tr("menu.vis.off"))
                    .mark(Mark::Radio, m == VisualMode::Off),
                MenuItem::new("vis:spectrum", tr("menu.vis.spectrum"))
                    .mark(Mark::Radio, m == VisualMode::Spectrum),
                MenuItem::new("vis:scope", tr("menu.vis.scope"))
                    .mark(Mark::Radio, m == VisualMode::Scope),
                MenuItem::separator(),
                MenuItem::new("ontop", tr("menu.ontop")).mark(Mark::Check, self.on_top),
            ]
        } else if is("pmJump") {
            let playing = self
                .live
                .as_ref()
                .is_some_and(|l| l.session.state() != PlayerState::Stopped);
            vec![
                MenuItem::new("search.quick", tr("menu.jump.title")),
                MenuItem::separator(),
                MenuItem::new("action:acPlayerSeekBackward", tr("menu.jump.back")).enabled(playing),
                MenuItem::new("action:acPlayerSeekForward", tr("menu.jump.forward"))
                    .enabled(playing),
                MenuItem::new("ab.press", tr("menu.jump.ab")).enabled(playing),
            ]
        } else if is("pmMLTable") || is("pmMLGroupingTree") || is("pmMLMisc") {
            self.ml_menu_items(&super::mlwin::MlMenu::Context)
        } else if is("pmMLMainMenu") {
            let mut v = self.ml_menu_items(&super::mlwin::MlMenu::Context);
            v.push(MenuItem::separator());
            v.push(MenuItem::submenu(
                "ml.grouping",
                tr("ml.menu.grouping"),
                self.ml_menu_items(&super::mlwin::MlMenu::Grouping),
            ));
            v
        } else if is("pmMLDelete") {
            vec![MenuItem::new("ml.remove", tr("ml.menu.remove")).enabled(lib)]
        } else if is("pmMLTableViews") {
            self.ml_menu_items(&super::mlwin::MlMenu::Grouping)
        } else if is("pmNewPlaylist") {
            // R2 (BUG-056, M5): neue Playlist, intelligente Playlist, Import
            // [UNBESTÄTIGT, Rückfrage 489]
            vec![
                MenuItem::new("plm.new", tr("pl.menu.new")),
                MenuItem::new("smart.new", tr("smart.menu.new")).enabled(self.smart_available()),
                MenuItem::separator(),
                MenuItem::new("plm.import", tr("pl.menu.import")),
            ]
        } else if is("pmPlaylistTabs") {
            // Liste der Playlists wie `pmPlaylistList`
            self.playlist_list_menu()
        } else if is("pmTray") {
            // wie das Menü des Infobereichs
            let playing = self
                .live
                .as_ref()
                .is_some_and(|l| l.session.state() == PlayerState::Playing);
            vec![
                MenuItem::new(
                    "action:acPlayerPlayPause",
                    tr(if playing { "tray.pause" } else { "tray.play" }),
                ),
                MenuItem::new("action:acPlayerStop", tr("tray.stop")),
                MenuItem::new("action:acPlayerNextTrack", tr("tray.next")),
                MenuItem::new("action:acPlayerPrevTrack", tr("tray.previous")),
                MenuItem::separator(),
                MenuItem::new("action:acMainExit", tr("tray.quit")),
            ]
        } else if is("CopyToClipboardContextMenu") {
            // Angaben bzw. Datei des laufenden Titels kopieren
            let has = self.state.track.is_some();
            vec![
                MenuItem::new(
                    "action:acPlayableFileCopyInfoToClipboard",
                    tr("act.file.copy_info"),
                )
                .enabled(has),
                MenuItem::new(
                    "action:acPlayableFileCopyFileToClipboard",
                    tr("act.file.copy_file"),
                )
                .enabled(has),
            ]
        } else if is("CustomContextMenu") {
            // Antwort 548: Einträge `<items><item>` des geöffneten `CustomContextMenu`
            // (Radio bzw. Haken nach `State`, bedienbar nach `Accessibility`); ohne Einträge
            // das Hauptmenü (Antwort 489)
            let entries = self
                .custom_menu_form()
                .map(|f| f.custom_menu_entries())
                .unwrap_or_default();
            if entries.is_empty() {
                self.main_menu()
            } else {
                entries
                    .iter()
                    .enumerate()
                    .map(|(k, e)| {
                        // BUG-114: `-` = Trennlinie; ohne `RadioItem` Häkchen-Eintrag
                        if e.separator {
                            return MenuItem::separator();
                        }
                        let mark = if e.radio { Mark::Radio } else { Mark::Check };
                        MenuItem::new(&format!("{CUSTOM_PREFIX}{k}"), &e.caption)
                            .mark(mark, e.checked)
                            .enabled(e.enabled)
                    })
                    .collect()
            }
        } else if is("LyricsBoxFontScalingContextMenu") {
            let has = self.forms.lyrics.is_some();
            vec![
                MenuItem::new("lyrics.copy", tr("menu.lyrics.copy")).enabled(has),
                MenuItem::separator(),
                // Schriftgröße folgt dem Skin; Stufen [UNBESTÄTIGT, Rückfrage 468]
                MenuItem::new("lyrics.scale", tr("menu.lyrics.scale")).enabled(false),
            ]
        } else {
            return None;
        })
    }

    /// Formular des Fensters, aus dem das Menü kam (Antwort 548: geöffnetes
    /// `CustomContextMenu`).
    fn custom_menu_form(&self) -> Option<&jam_skin_engine::Form> {
        match self.menu_parent {
            None => Some(&self.form),
            Some(super::eqwin::EQ_KEY) => self.eq.as_ref().map(|e| &e.form),
            Some(super::mlwin::ML_KEY) => self.forms.library.as_ref().map(|p| &p.form),
            Some(super::winlayout::PL_KEY) => {
                let name = &self.pl.as_ref()?.name;
                self.form.undocked_form(name)
            }
            // BUG-115: eigenes Fenster des Skins
            Some(k) => super::skinforms::index_of(k)
                .and_then(|k| self.forms.custom.get(k))
                .map(|p| &p.form),
        }
    }

    fn custom_menu_form_mut(&mut self) -> Option<&mut jam_skin_engine::Form> {
        match self.menu_parent {
            None => Some(&mut self.form),
            Some(super::eqwin::EQ_KEY) => self.eq.as_mut().map(|e| &mut e.form),
            Some(super::mlwin::ML_KEY) => self.forms.library.as_mut().map(|p| &mut p.form),
            Some(super::winlayout::PL_KEY) => {
                let name = self.pl.as_ref()?.name.clone();
                self.form.undocked_form_mut(&name)
            }
            Some(k) => super::skinforms::index_of(k)
                .and_then(|k| self.forms.custom.get_mut(k))
                .map(|p| &mut p.form),
        }
    }

    /// Menübefehle der eigenen Menüinhalte (`vis:…`, `ab.press`, `lyrics.copy`); `None`:
    /// keiner davon.
    pub(super) fn extra_menu_command(&mut self, id: &str) -> Option<Reaction> {
        let mut r = Reaction::default();
        if let Some(k) = id
            .strip_prefix(CUSTOM_PREFIX)
            .and_then(|k| k.parse::<usize>().ok())
        {
            // Antwort 548: Eintrag des `CustomContextMenu` schreibt seinen Wert (z. B. in
            // `ThemeController.Position`); geteilte Zähler gehen an alle Formulare
            let done = self
                .custom_menu_form_mut()
                .is_some_and(|f| f.custom_menu_choose(k));
            if done {
                self.run_commands(&mut r);
                self.update();
                r.redraw = true;
            }
            return Some(r);
        }
        match id {
            "vis:off" | "vis:spectrum" | "vis:scope" => {
                let m = match id {
                    "vis:spectrum" => VisualMode::Spectrum,
                    "vis:scope" => VisualMode::Scope,
                    _ => VisualMode::Off,
                };
                self.visual_mode_changed(Some(m));
                r.redraw = true;
            }
            "ab.press" => r.redraw = self.ab_press(),
            "lyrics.copy" => {
                if let Some(t) = self
                    .forms
                    .lyrics
                    .as_ref()
                    .map(|(_, l)| l.synced.text.clone())
                {
                    self.copy_text(&t);
                }
            }
            _ => return None,
        }
        Some(r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A-B: A, dann B nach A, dann aus; B vor A setzt nichts; anderer Titel beginnt neu.
    #[test]
    fn ab_states() {
        let t = Some(PathBuf::from("/m/1.wav"));
        let s = |x: u64| Duration::from_secs(x);
        let ab = AbRepeat::default().pressed(t.clone(), s(10));
        assert_eq!((ab.a, ab.b), (Some(s(10)), None));
        assert_eq!(ab.jump(s(100)), None);
        // B vor A: aufheben
        assert_eq!(ab.pressed(t.clone(), s(5)), AbRepeat::default());
        let ab = ab.pressed(t.clone(), s(20));
        assert_eq!((ab.a, ab.b), (Some(s(10)), Some(s(20))));
        assert_eq!(ab.jump(s(19)), None);
        assert_eq!(ab.jump(s(20)), Some(s(10)));
        assert_eq!(ab.pressed(t.clone(), s(30)), AbRepeat::default());
        // anderer Titel: neues A
        let other = ab.pressed(Some(PathBuf::from("/m/2.wav")), s(3));
        assert_eq!((other.a, other.b), (Some(s(3)), None));
    }
}
