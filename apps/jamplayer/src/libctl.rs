//! Bibliothek im Hauptprogramm (W1): Musikordner aus den Einstellungen, Einlesen im
//! Hintergrund, Wiedergaben zählen, Bewertung für Anzeige (ab W3), Infobox-Daten und MPRIS,
//! Seite „Bibliothek“ im Einstellungsdialog. Die Bibliothek selbst steht in `jam-library`.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use jam_core::PlayerState;
use jam_library::{LibraryService, Observation};

use super::FormWindow;
use crate::i18n::{tr, trf};
use crate::settingswin::{LibraryModel, Page};
use jam_skin_engine::menu::{Mark, MenuItem};

impl FormWindow {
    /// Bibliothek verbinden; die Musikordner kommen aus den Einstellungen.
    pub fn set_library(&mut self, lib: Arc<LibraryService>) {
        if let Some(d) = self.desktop.as_mut() {
            d.library = Some(lib.clone());
            d.covers = Some(self.covers.clone());
        }
        self.library = Some(lib);
        self.forms.ml.invalidate();
        // intelligente Playlists: Definitionen neben `library.json` (W5)
        self.smart_load();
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

    /// Bewertung `stars` (0…5) für `paths` setzen (W3): in der Bibliothek, Dateien außerhalb
    /// der Musikordner als „nicht indexiert“, auf Wunsch auch in die Dateien. Danach Zustand,
    /// Bibliotheksfenster und MPRIS (beim nächsten Abgleich) neu. `true` = neu zeichnen.
    pub(super) fn rate_paths(&mut self, paths: &[PathBuf], stars: u8) -> bool {
        let Some(lib) = self.library.clone() else {
            return false;
        };
        // S1 (W7): Podcast-Folgen erhalten keine Bewertung
        let paths: Vec<PathBuf> = paths
            .iter()
            .filter(|p| !self.pc.episodes.contains(*p))
            .cloned()
            .collect();
        if paths.is_empty() {
            return false;
        }
        let write = self.settings.library_write_ratings;
        for p in &paths {
            if let Err(e) = lib.set_rating(p, stars.min(5), write) {
                eprintln!("{}: {e}", p.display());
            }
        }
        self.forms.ml.invalidate();
        self.update();
        for p in self.forms.forms_mut() {
            p.generation += 1;
        }
        true
    }

    /// Plattenspeicher der Cover (W3) setzen; MPRIS bekommt denselben Speicher.
    pub fn set_cover_dir(&mut self, dir: Option<PathBuf>) {
        self.covers = Arc::new(std::sync::Mutex::new(crate::covers::CoverStore::new(dir)));
        if let Some(d) = self.desktop.as_mut() {
            d.covers = Some(self.covers.clone());
        }
    }

    /// Cover der Titeldatei (W3): über den Verweis der Bibliothek, sonst direkt.
    pub(super) fn cover_for(&self, path: &Path) -> Option<jam_skin_engine::CoverArt> {
        let mut c = self.covers.lock().unwrap_or_else(|e| e.into_inner());
        c.get(path, self.library.as_deref())
            .map(jam_skin_engine::CoverArt)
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

    /// Läuft gerade ein Einlesen oder die Übernahme (H5e) (Takt nötig)?
    pub(super) fn library_busy(&self) -> bool {
        self.library.as_ref().is_some_and(|l| {
            let p = l.progress();
            p.running || p.importing
        })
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

/// Untermenü „Bewertung ▸“ (W3): Keine, 1–5 Sterne; Kennungen `<prefix>0` … `<prefix>5`,
/// Radiopunkt am Wert `current`.
pub fn rating_items(prefix: &str, current: u8) -> Vec<MenuItem> {
    let mut items = vec![
        MenuItem::new(&format!("{prefix}0"), tr("ml.menu.rating.none"))
            .mark(Mark::Radio, current == 0),
    ];
    for n in 1..=5u8 {
        let label = if n == 1 {
            tr("ml.menu.star1").to_owned()
        } else {
            trf("ml.menu.stars", &[("n", &n.to_string())])
        };
        items.push(MenuItem::new(&format!("{prefix}{n}"), &label).mark(Mark::Radio, current == n));
    }
    items
}
