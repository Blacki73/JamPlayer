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
//! - **Rückgängig/Wiederholen (H4, Antwort 422):** je Playlist ein Verlauf
//!   (`jam_playlist::undo`, höchstens 50 Schritte bzw. 64 MiB, nicht über einen Neustart):
//!   Hinzufügen, Entfernen, Verschieben, Sortieren, Einfügen, Umbenennen, Löschen einer
//!   Playlist (der Schritt liegt in der danach angezeigten). Die Wiedergabe läuft weiter;
//!   wieder eingefügte Einträge werden ausgewählt [UNBESTÄTIGT, Rückfrage 442].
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
        let (can_undo, can_redo) = list.map_or((false, false), |l| {
            (l.history().can_undo(), l.history().can_redo())
        });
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
                .enabled(can_undo),
            MenuItem::new("misc.redo", tr("misc.redo"))
                .shortcut("Shift+Ctrl+Z")
                .enabled(can_redo),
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
            "misc.undo" | "misc.redo" => {
                return Some(Reaction {
                    redraw: self.undo_playlist(id == "misc.undo"),
                    ..Reaction::default()
                });
            }
            _ => return None,
        };
        Some(self.misc_list_key(key))
    }

    /// H4: Letzte Änderung der angezeigten Playlist zurücknehmen (`undo`) bzw. wiederholen.
    /// Die Wiedergabe läuft weiter; wieder eingefügte Einträge werden ausgewählt. Liefert,
    /// ob sich etwas geändert hat.
    pub fn undo_playlist(&mut self, undo: bool) -> bool {
        let Some(live) = self.live.as_mut() else {
            return false;
        };
        let s = &mut live.session;
        let Some(pid) = shown_playlist(s) else {
            return false;
        };
        let res = if undo {
            s.playlists.undo(pid)
        } else {
            s.playlists.redo(pid)
        };
        let done = match res {
            Ok(Some(u)) => u,
            Ok(None) => return false,
            Err(e) => {
                eprintln!("Playlist nicht geändert: {e}");
                return false;
            }
        };
        // Löschen zurückgenommen: die Playlist ist wieder da und angezeigt; ihre intelligente
        // Definition wurde beim Löschen entfernt → gewöhnliche Playlist
        if done.kind == jam_playlist::EditKind::DeletePlaylist {
            let _ = s.playlists.set_active(done.playlist);
            if let Ok(l) = s.playlists.get_mut(done.playlist) {
                if l.smart
                    .is_some_and(|sid| self.smart.store.get(sid).is_none())
                {
                    l.smart = None;
                    l.set_locked(false);
                }
            }
        }
        s.refresh();
        self.update();
        if !done.entries.is_empty() {
            let idx: Vec<usize> = self
                .live
                .as_ref()
                .and_then(|l| l.session.playlists.get(done.playlist))
                .map(|l| {
                    let want: HashSet<_> = done.entries.iter().copied().collect();
                    l.entries()
                        .iter()
                        .enumerate()
                        .filter(|(_, e)| want.contains(&e.id))
                        .map(|(k, _)| k)
                        .collect()
                })
                .unwrap_or_default();
            self.list_form_mut().key_playlist_select(&idx);
        }
        true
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
            live.rows.forget(&mut live.tracks, f);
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

/// H5d (Antwort zu 470): deaktivierte Einträge umschalten. Sie werden grau gezeichnet
/// (`FontDisabled` bzw. halbe Deckkraft, wie nicht verfügbare) und beim Weiterschalten
/// übersprungen.
impl FormWindow {
    /// Einträge, auf die das Kontextmenü wirkt: markierte, sonst der fokussierte.
    fn menu_entry_keys(&self) -> Vec<usize> {
        let ui = self.list_form().key_playlist_ui().unwrap_or_default();
        let mut ks = ui.selected_items();
        if ks.is_empty() {
            ks.extend(ui.focused_item());
        }
        ks.retain(|&k| k < self.shown_len());
        ks
    }

    /// Sind alle Einträge des Kontextmenüs deaktiviert? `None`: keine Einträge.
    pub fn menu_entries_disabled(&self) -> Option<bool> {
        let ks = self.menu_entry_keys();
        let s = &self.live.as_ref()?.session;
        let list = shown_playlist(s).and_then(|id| s.playlists.get(id))?;
        let v: Vec<bool> = ks
            .iter()
            .filter_map(|&k| list.entries().get(k).map(|e| e.disabled))
            .collect();
        (!v.is_empty()).then(|| v.iter().all(|&d| d))
    }

    /// Menüeintrag „Deaktivieren“ bzw. „Aktivieren“ (alle gewählten schon deaktiviert).
    pub fn disable_item(&self) -> MenuItem {
        let state = self.menu_entries_disabled();
        let text = if state == Some(true) {
            tr("menu.entries.enable")
        } else {
            tr("menu.entries.disable")
        };
        let item = MenuItem::new("entries.toggle_disabled", text)
            .enabled(state.is_some() && self.shown_smart().is_none());
        super::menus::with_key(item, self.bindings.label("toggle_disabled"))
    }

    /// Gewählte Einträge deaktivieren bzw. (alle schon deaktiviert) aktivieren.
    pub fn toggle_disabled(&mut self) -> bool {
        let Some(all) = self.menu_entries_disabled() else {
            return false;
        };
        if self.shown_smart().is_some() {
            return false;
        }
        let ks = self.menu_entry_keys();
        let Some(live) = self.live.as_mut() else {
            return false;
        };
        let s = &mut live.session;
        let Some(id) = shown_playlist(s) else {
            return false;
        };
        let Ok(list) = s.playlists.get_mut(id) else {
            return false;
        };
        let ids: Vec<_> = ks
            .iter()
            .filter_map(|&k| list.entries().get(k).map(|e| e.id))
            .collect();
        for e in ids {
            list.update(e, |x| x.disabled = !all);
        }
        // eingereihten Nachfolger neu bestimmen (übersprungene Einträge)
        s.refresh();
        self.update();
        true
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
        window_len(tag, 10)
    }

    /// Wie [`window`], Titel je `tenths` Zehntelsekunden lang.
    fn window_len(tag: &str, tenths: u32) -> (FormWindow, PathBuf) {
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
                wav(&p, 8000, tenths, &format!("Lied {n}"));
                jam_playlist::Entry::file(p)
            })
            .collect();
        let list = session.playlists.get_mut(id).unwrap();
        list.add(files).unwrap();
        list.clear_history();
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

    /// H5d (Antwort zu 470): „Deaktivieren“ im Kontextmenü (und Strg+Leertaste) schaltet die
    /// gewählten Einträge; sie werden grau gezeichnet (Überspringen: `jam-playlist`,
    /// `disabled_entries_are_skipped`); danach heißt der Eintrag „Aktivieren“.
    #[test]
    fn disable_and_enable_entries() {
        let (mut win, dir) = window("disable");
        let item = |w: &FormWindow| {
            w.playlist_menu()
                .into_iter()
                .find(|i| i.id == "entries.toggle_disabled")
                .unwrap()
        };
        assert!(!item(&win).enabled, "nichts gewählt");
        for _ in 0..3 {
            if win.list_form().key_playlist_ui().unwrap().focused_item() == Some(1) {
                break;
            }
            win.list_form_mut().key_down(ListKey::Down);
        }
        let focus = win.list_form().key_playlist_ui().unwrap().focused_item();
        assert_eq!(focus, Some(1));
        let it = item(&win);
        assert!(it.enabled);
        assert_eq!(it.text, tr("menu.entries.disable"));
        assert!(win.run_menu_command("entries.toggle_disabled").redraw);
        let disabled = |w: &FormWindow| {
            let s = &w.live.as_ref().unwrap().session;
            s.playlists
                .get(shown(w))
                .unwrap()
                .entries()
                .iter()
                .map(|e| e.disabled)
                .collect::<Vec<_>>()
        };
        assert_eq!(disabled(&win), [false, true, false]);
        assert!(win.state().playlist[1].disabled, "grau gezeichnet");
        assert_eq!(item(&win).text, tr("menu.entries.enable"));
        // Taste: wieder aktiv
        win.key_action("toggle_disabled");
        assert_eq!(disabled(&win), [false, false, false]);
        let _ = std::fs::remove_dir_all(dir);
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

    /// Einträge nach `ui-menus.md` §5; Rückgängig/Wiederholen nach dem Verlauf (H4).
    #[test]
    fn misc_menu_items() {
        let (win, dir) = window("items");
        let items = win.misc_items();
        assert_eq!(items.len(), 14, "11 Einträge und 3 Trennlinien");
        let get = |id: &str| items.iter().find(|i| i.id == id).unwrap();
        assert!(
            !get("misc.undo").enabled && !get("misc.redo").enabled,
            "kein Schritt"
        );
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

    fn names(win: &FormWindow) -> Vec<String> {
        let s = &win.live.as_ref().unwrap().session;
        s.playlists
            .get(shown(win))
            .unwrap()
            .entries()
            .iter()
            // Datei statt Anzeigename: die Wiedergabe trägt Titel nach
            .map(|e| {
                e.location
                    .as_ref()
                    .map(|l| l.display_name())
                    .unwrap_or_default()
            })
            .collect()
    }

    fn enabled(win: &FormWindow, id: &str) -> bool {
        win.misc_items().iter().any(|i| i.id == id && i.enabled)
    }

    /// H4: Menü und Tastenkürzel; Wiedergabe läuft weiter; Entfernen zurücknehmen wählt die
    /// Einträge wieder aus; neue Änderung verwirft Wiederholen.
    #[test]
    fn undo_redo_menu_and_keys() {
        // H5d: Titel je 60 s (bei 1 s endete die Wiedergabe unter Last vor der Prüfung)
        let (mut win, dir) = window_len("undo", 600);
        let start = names(&win);
        assert!(win.live.as_mut().unwrap().session.play());
        win.run_menu_command("sort.reverse");
        let reversed = names(&win);
        assert_ne!(reversed, start);
        assert!(enabled(&win, "misc.undo") && !enabled(&win, "misc.redo"));
        // Tastenkürzel (Standardbelegung)
        let b = crate::keys::Bindings::default();
        assert_eq!(
            b.action(
                jam_render::window::Key::Char('z'),
                jam_render::window::KeyModifiers {
                    shift: false,
                    ctrl: true,
                    alt: false,
                }
            ),
            Some("undo")
        );
        assert_eq!(
            b.action(
                jam_render::window::Key::Char('z'),
                jam_render::window::KeyModifiers {
                    shift: true,
                    ctrl: true,
                    alt: false,
                }
            ),
            Some("redo")
        );
        win.key_action("undo");
        assert_eq!(names(&win), start);
        assert!(enabled(&win, "misc.redo"));
        win.key_action("redo");
        assert_eq!(names(&win), reversed);
        win.run_menu_command("misc.undo");
        assert_eq!(names(&win), start);
        // Entfernen aller, zurücknehmen: wieder da und ausgewählt
        win.run_menu_command("misc.select_all");
        win.list_key(ListKey::Delete);
        assert!(names(&win).is_empty());
        assert!(!enabled(&win, "misc.redo"), "neue Änderung");
        win.run_menu_command("misc.undo");
        assert_eq!(names(&win), start);
        assert_eq!(win.misc_selected(), vec![0, 1, 2]);
        // BUG-054: der Zustand kommt vom Wiedergabe-Faden; unter Last kann „spielt“ noch
        // ausstehen – warten (höchstens 5 s), ein Halt bliebe aber bestehen
        let t = std::time::Instant::now();
        while win.live.as_ref().unwrap().session.state() != jam_core::PlayerState::Playing
            && t.elapsed() < std::time::Duration::from_secs(5)
        {
            std::thread::sleep(std::time::Duration::from_millis(10));
            win.update();
        }
        assert_eq!(
            win.live.as_ref().unwrap().session.state(),
            jam_core::PlayerState::Playing,
            "Wiedergabe nicht unterbrochen"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    /// H4: Umbenennen und Löschen einer Playlist zurücknehmen.
    #[test]
    fn undo_rename_and_delete() {
        let (mut win, dir) = window("undo-pl");
        let first = shown(&win);
        assert!(win.pl_rename(first, "Erste"));
        let second = win.pl_new().unwrap();
        assert_eq!(shown(&win), second);
        assert!(win.pl_delete(second));
        assert_eq!(shown(&win), first);
        win.run_menu_command("misc.undo");
        assert_eq!(shown(&win), second, "wieder da und angezeigt");
        win.run_menu_command("misc.redo");
        assert_eq!(shown(&win), first, "wieder gelöscht");
        win.run_menu_command("misc.undo");
        win.run_menu_command("misc.redo");
        let s = &win.live.as_ref().unwrap().session;
        assert_eq!(s.playlists.all().len(), 1);
        // Umbenennen liegt weiter im Verlauf der ersten (nach dem Löschschritt)
        win.run_menu_command("misc.undo");
        win.key_action("redo");
        let name = |w: &FormWindow| {
            w.live
                .as_ref()
                .unwrap()
                .session
                .playlists
                .get(first)
                .unwrap()
                .name
                .clone()
        };
        assert_eq!(name(&win), "Erste");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Antwort 437/443: Sichern bei einer Panik schreibt Sitzung (Playlists) und
    /// Einstellungen, einmal, atomar (keine Zwischendatei bleibt liegen); die vorigen Fassungen
    /// bleiben als `.bak`.
    #[test]
    fn emergency_save_writes_session_and_settings() {
        let (mut win, dir) = window("panic");
        let state = dir.join("state.json");
        let settings = dir.join("settings.json");
        std::fs::write(&state, "alt").unwrap();
        std::fs::write(&settings, "alt-e").unwrap();
        let calls = std::rc::Rc::new(std::cell::Cell::new(0));
        let (st, c) = (state.clone(), calls.clone());
        let save: super::super::SaveFn = std::rc::Rc::new(move |session, skin, w, emergency| {
            c.set(c.get() + 1);
            crate::save_all(Some(&st), None, session, skin, w, emergency);
        });
        let base = super::super::Windows {
            settings_path: Some(settings.clone()),
            ..Default::default()
        };
        win.set_emergency_save(save, dir.join("x.acs5"), base);
        win.emergency_save();
        win.emergency_save();
        assert_eq!(calls.get(), 1, "einmal");
        let saved = jam_session::state::SessionState::load(&state)
            .unwrap()
            .unwrap();
        assert!(!saved.is_empty());
        let text = std::fs::read_to_string(&state).unwrap();
        assert!(text.contains("1.wav") && text.contains("3.wav"));
        assert_eq!(
            std::fs::read_to_string(dir.join("state.json.bak")).unwrap(),
            "alt"
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("settings.json.bak")).unwrap(),
            "alt-e"
        );
        assert!(settings.exists());
        assert!(!dir.join("state.json.tmp").exists());
        let _ = std::fs::remove_dir_all(dir);
    }
}
