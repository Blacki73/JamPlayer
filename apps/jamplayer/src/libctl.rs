//! Bibliothek im Hauptprogramm (W1): Musikordner aus den Einstellungen, Einlesen im
//! Hintergrund, Wiedergaben zählen, Bewertung für Anzeige (ab W3), Infobox-Daten und MPRIS,
//! Seite „Bibliothek“ im Einstellungsdialog. Die Bibliothek selbst steht in `jam-library`.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use jam_core::PlayerState;
use jam_library::{LibraryService, Observation};

use super::FormWindow;
use crate::i18n::tr;
use crate::settingswin::{LibraryModel, Page};

impl FormWindow {
    /// Bibliothek verbinden; die Musikordner kommen aus den Einstellungen.
    pub fn set_library(&mut self, lib: Arc<LibraryService>) {
        if let Some(d) = self.desktop.as_mut() {
            d.library = Some(lib.clone());
        }
        self.library = Some(lib);
        self.forms.ml.invalidate();
        self.apply_library_folders();
    }

    /// Verbundene Bibliothek (für Tests).
    #[cfg(test)]
    pub fn library(&self) -> Option<&Arc<LibraryService>> {
        self.library.as_ref()
    }

    /// Musikordner der Einstellungen an die Bibliothek geben (startet das Einlesen).
    pub(super) fn apply_library_folders(&self) {
        if let Some(l) = &self.library {
            l.set_folders(
                self.settings
                    .library_folders
                    .iter()
                    .map(PathBuf::from)
                    .collect(),
            );
        }
    }

    /// Nach jedem Abgleich mit der Sitzung: Wiedergabe beobachten und gezählte Wiedergaben
    /// eintragen (Regel in `jam_library::stats`).
    pub(super) fn library_observe(&mut self, now: Instant) {
        let (Some(lib), Some(live)) = (self.library.as_ref(), self.live.as_ref()) else {
            return;
        };
        let s = &live.session;
        let obs = s.now_playing().map(|(_, info)| Observation {
            start_id: info.tag,
            path: &info.path,
            position: s.position(),
            duration: info.duration,
            playing: s.state() == PlayerState::Playing,
        });
        let obs = obs.filter(|_| s.state() != PlayerState::Stopped);
        if let Some(path) = self.plays.observe(obs, now) {
            lib.record_play(&path);
        }
    }

    /// Bewertung der Datei aus der Bibliothek.
    pub(super) fn library_rating(&self, path: &Path) -> Option<u8> {
        self.library.as_ref()?.rating(path)
    }

    /// Takt: verzögertes Speichern; offene Seite „Bibliothek“ nachführen. `true` = neu
    /// zeichnen.
    pub(super) fn library_tick(&mut self) -> bool {
        let Some(lib) = &self.library else {
            return false;
        };
        lib.tick();
        let model = self.library_model();
        match self.prefs.as_mut() {
            Some(p) if p.page == Page::Library && p.model.library != model => {
                p.model.library = model;
                p.generation += 1;
                true
            }
            _ => false,
        }
    }

    /// Läuft gerade ein Einlesen (Takt nötig)?
    pub(super) fn library_busy(&self) -> bool {
        self.library.as_ref().is_some_and(|l| l.progress().running)
    }

    /// Werte der Seite „Bibliothek“; `None` ohne Bibliothek.
    pub(super) fn library_model(&self) -> Option<LibraryModel> {
        let lib = self.library.as_ref()?;
        let selected = self
            .prefs
            .as_ref()
            .and_then(|p| p.model.library.as_ref())
            .and_then(|m| m.selected);
        let folders: Vec<PathBuf> = self
            .settings
            .library_folders
            .iter()
            .map(PathBuf::from)
            .collect();
        Some(LibraryModel {
            selected: selected.filter(|&k| k < folders.len()),
            folders,
            write_ratings: self.settings.library_write_ratings,
            progress: lib.progress(),
            count: lib.read(jam_library::Library::len),
        })
    }

    /// Musikordner hinzufügen (aus der Dateiauswahl); `true` bei Änderung.
    pub(super) fn add_library_folders(&mut self, paths: &[PathBuf]) -> bool {
        let mut changed = false;
        for p in paths.iter().filter(|p| p.is_dir()) {
            let Some(text) = p.to_str() else {
                if let Some(pane) = self.prefs.as_mut() {
                    pane.message = Some((tr("set.lib.not_utf8").to_owned(), true));
                }
                continue;
            };
            if !self.settings.library_folders.iter().any(|f| f == text) {
                self.settings.library_folders.push(text.to_owned());
                changed = true;
            }
        }
        if changed {
            self.library_folders_changed();
        }
        changed
    }

    /// Musikordner Nr. `k` entfernen.
    pub(super) fn remove_library_folder(&mut self, k: usize) {
        if k < self.settings.library_folders.len() {
            self.settings.library_folders.remove(k);
            self.library_folders_changed();
        }
    }

    fn library_folders_changed(&mut self) {
        self.save_settings();
        self.apply_library_folders();
        let model = self.library_model();
        if let Some(p) = self.prefs.as_mut() {
            p.model.library = model;
            p.generation += 1;
        }
    }
}
