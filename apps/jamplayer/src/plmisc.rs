//! Menü „Verschiedenes“ der Playlist (`pmMisc`, `ui-menus.md` §5, F6c).
//!
//! Aktuellen zeigen · Tags neu lesen (alle bzw. ausgewählte) · Titelliste speichern · —
//! Rückgängig · Wiederholen · — · Neue Dateien finden · Fehlende Dateien finden … · —
//! Alle Dateien auswählen · Alle aktiven auswählen · Auswahl aufheben.
//!
//! - **Tags neu lesen:** verwirft die gemerkten Titeldaten der Dateien; sie werden beim
//!   nächsten Aufbau der Liste neu gelesen (auch „nicht verfügbar“).
//! - **Titelliste speichern:** Textdatei (UTF-8), je Eintrag eine Zeile
//!   „Nr. Interpret – Titel (m:ss)“ [UNBESTÄTIGT, Rückfrage 421].
//! - **Rückgängig/Wiederholen:** vorerst nicht verfügbar [Rückfrage 422].
//! - **Neue Dateien finden:** durchsucht die Ordner der Dateien der Playlist (mit
//!   Unterordnern) und hängt Audiodateien an, die noch nicht in ihr stehen [UNBESTÄTIGT,
//!   Rückfrage 423].
//! - **Fehlende Dateien finden …:** prüft die Dateien neu und fragt, ob fehlende entfernt
//!   werden sollen [UNBESTÄTIGT, Rückfrage 423].
//! - **Alle aktiven auswählen:** alle verfügbaren (nicht fehlenden) Einträge.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use jam_playlist::{Entry, PlaylistId};
use jam_render::window::Reaction;
use jam_skin_engine::menu::MenuItem;
use jam_skin_engine::ListKey;

use super::schedctl::MsgPurpose;
use super::{shown_playlist, FormWindow};
use crate::i18n::{tr, trf};
use crate::msgwin::MsgPane;

/// Zeile der Titelliste: „Nr. Name (m:ss)“; ohne Dauer ohne Klammer.
pub fn tracklist_line(n: usize, name: &str, duration: Option<Duration>) -> String {
    match duration.filter(|d| !d.is_zero()) {
        Some(d) => {
            let s = d.as_secs();
            format!("{n}. {name} ({}:{:02})", s / 60, s % 60)
        }
        None => format!("{n}. {name}"),
    }
}

impl FormWindow {
    /// Einträge des Menüs `pmMisc`.
    pub fn misc_items(&self) -> Vec<MenuItem> {
        let s = self.live.as_ref().map(|l| &l.session);
        let list = s.and_then(|s| s.playlists.get(shown_playlist(s)?));
        let n = list.map_or(0, |l| l.len());
        let has_files = list.is_some_and(|l| {
            l.entries()
                .iter()
                .any(|e| e.location.as_ref().and_then(|l| l.as_path()).is_some())
        });
        let ui = self.list_form().key_playlist_ui().unwrap_or_default();
        let selected = !ui.selected_items().is_empty();
        let current = s.is_some_and(|s| {
            let c = s.now_playing().map(|(i, _)| *i).or(s.nav.current());
            c.is_some_and(|c| Some(c.playlist) == shown_playlist(s))
        });
        vec![
            MenuItem::new("misc.show_current", tr("misc.show_current")).enabled(current),
            MenuItem::new("misc.reload_all", tr("misc.reload_all"))
                .enabled(has_files)
                .glyph(3),
            MenuItem::new("misc.reload_selected", tr("misc.reload_selected")).enabled(selected),
            MenuItem::new("misc.save_tracklist", tr("misc.save_tracklist"))
                .enabled(n > 0)
                .glyph(8),
            MenuItem::separator(),
            MenuItem::new("misc.undo", tr("misc.undo"))
                .shortcut("Ctrl+Z")
                .enabled(false),
            MenuItem::new("misc.redo", tr("misc.redo"))
                .shortcut("Shift+Ctrl+Z")
                .enabled(false),
            MenuItem::separator(),
            MenuItem::new("misc.find_new", tr("misc.find_new")).enabled(has_files),
            MenuItem::new("misc.find_missing", tr("misc.find_missing")).enabled(has_files),
            MenuItem::separator(),
            MenuItem::new("misc.select_all", tr("misc.select_all")).enabled(n > 0),
            MenuItem::new("misc.select_enabled", tr("misc.select_enabled")).enabled(n > 0),
            MenuItem::new("misc.select_none", tr("misc.select_none")).enabled(selected),
        ]
    }

    /// Befehl `misc.*` ausführen; `None`, wenn `id` keiner ist.
    pub(super) fn misc_command(&mut self, id: &str) -> Option<Reaction> {
        let key = match id {
            "misc.show_current" => ListKey::ShowCurrent,
            "misc.select_all" => ListKey::SelectAll,
            "misc.select_enabled" => ListKey::SelectAvailable,
            "misc.select_none" => ListKey::ClearSelection,
            "misc.reload_all" | "misc.reload_selected" => {
                let only = (id == "misc.reload_selected").then(|| self.misc_selected());
                self.reload_tags(only.as_deref());
                return Some(Reaction {
                    redraw: true,
                    ..Reaction::default()
                });
            }
            "misc.save_tracklist" => {
                let pid = self
                    .live
                    .as_ref()
                    .and_then(|l| shown_playlist(&l.session))?;
                self.pl_tracklist_chooser(pid);
                return Some(Reaction::default());
            }
            "misc.find_new" => {
                let n = self.find_new_files();
                self.notice(
                    tr("misc.find_new"),
                    &trf("misc.find_new.done", &[("n", &n.to_string())]),
                );
                return Some(Reaction {
                    redraw: true,
                    ..Reaction::default()
                });
            }
            "misc.find_missing" => {
                self.find_missing_files();
                return Some(Reaction {
                    redraw: true,
                    ..Reaction::default()
                });
            }
            "misc.undo" | "misc.redo" => return Some(Reaction::default()),
            _ => return None,
        };
        Some(self.misc_list_key(key))
    }

    fn misc_list_key(&mut self, k: ListKey) -> Reaction {
        self.list_key(k)
    }

    /// Gewählte Einträge der angezeigten Playlist.
    fn misc_selected(&self) -> Vec<usize> {
        self.list_form()
            .key_playlist_ui()
            .map(|u| u.selected_items())
            .unwrap_or_default()
    }

    /// Dateien der angezeigten Playlist (Einträge `only`, sonst alle).
    fn shown_files(&self, only: Option<&[usize]>) -> Vec<PathBuf> {
        let Some(s) = self.live.as_ref().map(|l| &l.session) else {
            return Vec::new();
        };
        let Some(list) = shown_playlist(s).and_then(|id| s.playlists.get(id)) else {
            return Vec::new();
        };
        list.entries()
            .iter()
            .enumerate()
            .filter(|(k, _)| only.is_none_or(|o| o.contains(k)))
            .filter_map(|(_, e)| Some(e.location.as_ref()?.as_path()?.to_path_buf()))
            .collect()
    }

    /// Tags der Dateien neu lesen (Einträge `only` der angezeigten Playlist, sonst alle);
    /// liefert die Anzahl der Dateien.
    pub fn reload_tags(&mut self, only: Option<&[usize]>) -> usize {
        let files = self.shown_files(only);
        let Some(live) = self.live.as_mut() else {
            return 0;
        };
        for f in &files {
            live.tracks.remove(f);
        }
        self.update();
        files.len()
    }

    /// Titelliste der Playlist `pid` in die Datei `path` schreiben.
    pub fn pl_tracklist(&mut self, pid: PlaylistId, path: &Path) -> Result<(), String> {
        let text = self.tracklist_text(pid).ok_or_else(|| "—".to_owned())?;
        std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Text der Titelliste der Playlist `pid`.
    pub fn tracklist_text(&mut self, pid: PlaylistId) -> Option<String> {
        let live = self.live.as_mut()?;
        let list = live.session.playlists.get(pid)?;
        let mut out = String::new();
        for (k, e) in list.entries().iter().enumerate() {
            let t = super::entry_track(e, &mut live.tracks);
            let name = match (&t.artist, &t.title) {
                (Some(a), Some(ti)) => format!("{a} – {ti}"),
                (None, Some(ti)) => ti.clone(),
                _ => e.display_name(),
            };
            let d = e
                .duration
                .or_else(|| (t.duration_ms > 0).then(|| Duration::from_millis(t.duration_ms)));
            out.push_str(&tracklist_line(k + 1, &name, d));
            out.push('\n');
        }
        Some(out)
    }

    /// Neue Dateien in den Ordnern der angezeigten Playlist anhängen; liefert die Anzahl.
    pub fn find_new_files(&mut self) -> usize {
        let files = self.shown_files(None);
        let known: HashSet<&PathBuf> = files.iter().collect();
        let mut dirs: Vec<PathBuf> = files
            .iter()
            .filter_map(|f| f.parent().map(Path::to_path_buf))
            .collect();
        dirs.sort();
        dirs.dedup();
        // Unterordner bereits erfasster Ordner nicht doppelt durchsuchen
        let roots: Vec<PathBuf> = dirs
            .iter()
            .filter(|d| !dirs.iter().any(|o| o != *d && d.starts_with(o)))
            .cloned()
            .collect();
        let c = jam_session::collect::collect(&roots, jam_playlist::text::DEFAULT_FALLBACK);
        let new: Vec<Entry> = c
            .entries
            .into_iter()
            .filter(|e| {
                e.location
                    .as_ref()
                    .and_then(|l| l.as_path())
                    .is_some_and(|p| !known.contains(&p.to_path_buf()))
            })
            .collect();
        let Some(live) = self.live.as_mut() else {
            return 0;
        };
        let s = &mut live.session;
        if shown_playlist(s)
            .and_then(|id| s.playlists.get(id))
            .is_some_and(|p| p.smart.is_some())
        {
            return 0;
        }
        let n = super::append_entries(s, new);
        self.update();
        n
    }

    /// Fehlende Dateien der angezeigten Playlist (Einträge, 0-basiert) nach neuer Prüfung.
    pub fn missing_entries(&mut self) -> Vec<usize> {
        self.reload_tags(None);
        let Some(s) = self.live.as_ref().map(|l| &l.session) else {
            return Vec::new();
        };
        let Some(list) = shown_playlist(s).and_then(|id| s.playlists.get(id)) else {
            return Vec::new();
        };
        list.entries()
            .iter()
            .enumerate()
            .filter(|(_, e)| {
                e.location
                    .as_ref()
                    .and_then(|l| l.as_path())
                    .is_some_and(|p| !p.exists())
            })
            .map(|(k, _)| k)
            .collect()
    }

    /// „Fehlende Dateien finden …“: Hinweis bzw. Nachfrage, ob sie entfernt werden sollen.
    fn find_missing_files(&mut self) {
        let gone = self.missing_entries();
        let Some(pid) = self.live.as_ref().and_then(|l| shown_playlist(&l.session)) else {
            return;
        };
        if gone.is_empty() {
            self.notice(tr("misc.find_missing"), tr("misc.find_missing.none"));
            return;
        }
        let pane = MsgPane::open(
            self.form.menu_look(),
            tr("misc.find_missing"),
            &trf("misc.find_missing.ask", &[("n", &gone.len().to_string())]),
            vec![
                ("yes".into(), tr("misc.find_missing.remove").into()),
                ("no".into(), tr("pl.ask.no").into()),
            ],
            0,
        );
        self.msg_show(MsgPurpose::RemoveMissing(pid), pane);
    }

    /// Fehlende Dateien aus der Playlist `pid` entfernen; liefert die Anzahl.
    pub fn remove_missing(&mut self, pid: PlaylistId) -> usize {
        let Some(live) = self.live.as_mut() else {
            return 0;
        };
        let s = &mut live.session;
        let Ok(list) = s.playlists.get_mut(pid) else {
            return 0;
        };
        let n = list
            .remove_where(|e| {
                e.location
                    .as_ref()
                    .and_then(|l| l.as_path())
                    .is_some_and(|p| !p.exists())
            })
            .unwrap_or(0);
        s.refresh();
        self.update();
        n
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use jam_audio::Player;
    use jam_core::AudioSpec;
    use jam_session::Session;

    use super::super::tests_support::wav;
    use super::super::{load_skin, MAIN_FORM};
    use super::*;
    use crate::testskin;
    use jam_render::window::WindowContent;

    /// Fenster mit Playlist „Default“ aus drei WAV-Dateien „Lied 1“ … (je 1 s).
    fn window(tag: &str) -> (FormWindow, PathBuf) {
        let dir = std::env::temp_dir().join(format!("jam-f6c-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        let (player, pipe) = Player::offline(AudioSpec::new(8000, 1));
        std::mem::forget(pipe);
        player.set_volume(0.0);
        let mut session = Session::new(player, 1);
        let id = session.playlists.create("Default");
        let files: Vec<_> = (1..=3)
            .map(|n| {
                let p = dir.join(format!("{n}.wav"));
                wav(&p, 8000, 10, &format!("Lied {n}"));
                jam_playlist::Entry::file(p)
            })
            .collect();
        session.playlists.get_mut(id).unwrap().add(files).unwrap();
        let (skin, _) = load_skin(&testskin::acs5_forms()).unwrap();
        let mut win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        win.attach(session);
        win.render((120, 250));
        (win, dir)
    }

    fn shown(win: &FormWindow) -> PlaylistId {
        win.live
            .as_ref()
            .and_then(|l| shown_playlist(&l.session))
            .unwrap()
    }

    #[test]
    fn tracklist_lines() {
        assert_eq!(
            tracklist_line(3, "A – B", Some(Duration::from_secs(125))),
            "3. A – B (2:05)"
        );
        assert_eq!(tracklist_line(1, "x", None), "1. x");
        assert_eq!(tracklist_line(1, "x", Some(Duration::ZERO)), "1. x");
    }

    /// Einträge nach `ui-menus.md` §5; Rückgängig/Wiederholen ausgegraut (Rückfrage 422).
    #[test]
    fn misc_menu_items() {
        let (win, dir) = window("items");
        let items = win.misc_items();
        assert_eq!(items.len(), 14, "11 Einträge und 3 Trennlinien");
        let get = |id: &str| items.iter().find(|i| i.id == id).unwrap();
        assert!(!get("misc.undo").enabled && !get("misc.redo").enabled);
        assert!(get("misc.reload_all").enabled && get("misc.select_all").enabled);
        assert!(!get("misc.reload_selected").enabled, "nichts gewählt");
        assert!(!get("misc.show_current").enabled, "kein aktueller Titel");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn selection_commands() {
        let (mut win, dir) = window("sel");
        win.run_menu_command("misc.select_all");
        assert_eq!(win.misc_selected(), vec![0, 1, 2]);
        win.run_menu_command("misc.select_none");
        assert!(win.misc_selected().is_empty());
        std::fs::remove_file(dir.join("2.wav")).unwrap();
        win.reload_tags(None);
        win.render((120, 250));
        win.run_menu_command("misc.select_enabled");
        assert_eq!(win.misc_selected(), vec![0, 2], "fehlende nicht wählen");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn tracklist_and_reload_tags() {
        let (mut win, dir) = window("tl");
        let pid = shown(&win);
        let text = win.tracklist_text(pid).unwrap();
        assert_eq!(
            text,
            "1. Lied 1 (0:01)\n2. Lied 2 (0:01)\n3. Lied 3 (0:01)\n"
        );
        // Tags geändert: erst nach „Tags neu lesen“ sichtbar
        wav(&dir.join("2.wav"), 8000, 20, "Neu");
        assert!(win.tracklist_text(pid).unwrap().contains("2. Lied 2"));
        assert_eq!(win.reload_tags(Some(&[1])), 1);
        assert!(win.tracklist_text(pid).unwrap().contains("2. Neu (0:02)"));
        let out = dir.join("liste.txt");
        win.pl_tracklist(pid, &out).unwrap();
        assert!(std::fs::read_to_string(&out)
            .unwrap()
            .starts_with("1. Lied 1"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn find_new_and_missing_files() {
        let (mut win, dir) = window("find");
        wav(&dir.join("sub/4.wav"), 8000, 10, "Lied 4");
        std::fs::write(dir.join("notiz.txt"), "x").unwrap();
        assert_eq!(win.find_new_files(), 1);
        assert_eq!(win.find_new_files(), 0, "schon vorhanden");
        std::fs::remove_file(dir.join("1.wav")).unwrap();
        assert_eq!(win.missing_entries(), vec![0]);
        win.run_menu_command("misc.find_missing");
        assert!(matches!(
            win.msg_purpose(),
            Some(MsgPurpose::RemoveMissing(_))
        ));
        let pid = shown(&win);
        assert_eq!(win.remove_missing(pid), 1);
        assert!(win.missing_entries().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }
}
