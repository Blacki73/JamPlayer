//! Dateiinfo-Fenster im Hauptprogramm (V2): Öffnen (F4, Kontextmenü), Blättern, Speichern und
//! danach Playlist-Einträge, Titeldaten und MPRIS aktualisieren. Das Fenster selbst steht in
//! [`crate::infowin`].

use std::path::{Path, PathBuf};

use jam_render::window::{ExtraSpec, Key, PointerEvent, PopupEnv, Reaction};
use jam_render::Surface;
use jam_tags::fileinfo::{self, TagFields};

use super::{menus, shown_playlist, FormWindow};
use crate::infowin::{Action, After, InfoPane, INFO_KEY, INFO_OFFSET, INFO_SIZE};

/// Leerer Text = Feld fehlt.
fn opt(s: &str) -> Option<String> {
    let t = s.trim();
    (!t.is_empty()).then(|| t.to_owned())
}

/// Titelnummer aus „7“ oder „7/12“.
fn track_number(s: &str) -> Option<u32> {
    s.split('/').next()?.trim().parse().ok()
}

impl FormWindow {
    /// Einträge zum Blättern und der Startindex (Rückfrage 195): mehrere markierte Einträge,
    /// sonst alle Einträge der Playlist; Start beim Eintrag mit Fokus. Nur Dateien.
    pub(super) fn info_items(&self) -> Option<(Vec<PathBuf>, usize)> {
        let s = &self.live.as_ref()?.session;
        let list = s.playlists.get(shown_playlist(s)?)?;
        let paths: Vec<Option<PathBuf>> = list
            .entries()
            .iter()
            .map(|e| {
                e.location
                    .as_ref()
                    .and_then(|l| l.as_path())
                    .map(Path::to_path_buf)
            })
            .collect();
        let ui = self.list_form().key_playlist_ui().unwrap_or_default();
        let selected: Vec<usize> = ui
            .selected_items()
            .into_iter()
            .filter(|&k| k < paths.len())
            .collect();
        let focus = ui.focused_item().filter(|&k| k < paths.len());
        let set: Vec<usize> = if selected.len() > 1 {
            selected.clone()
        } else {
            (0..paths.len()).collect()
        };
        let start = focus
            .filter(|k| set.contains(k))
            .or(selected.first().copied())
            .or(set.first().copied());
        let mut items = Vec::new();
        let mut index = 0;
        for k in set {
            if let Some(p) = &paths[k] {
                if Some(k) == start {
                    index = items.len();
                }
                items.push(p.clone());
            }
        }
        (!items.is_empty()).then_some((items, index))
    }

    /// Dateiinfo öffnen (bzw. im offenen Fenster den aktuellen Eintrag zeigen).
    pub(super) fn open_info(&mut self) -> Reaction {
        let Some((items, index)) = self.info_items() else {
            return Reaction::default();
        };
        self.open_info_paths(items, index)
    }

    /// Dateiinfo für `items` ab `index` öffnen (V3: laufender Titel aus der Infobox, Eintrag
    /// der Schnellinfo).
    pub(super) fn open_info_paths(&mut self, items: Vec<PathBuf>, index: usize) -> Reaction {
        if items.is_empty() {
            return Reaction::default();
        }
        // offenes Fenster: bei Änderungen erst nachfragen (Rückfrage 198)
        if let Some(p) = self.info.as_mut() {
            let a = p.request(After::Replace(items, index));
            return self.info_action(a);
        }
        let pos = self.info.as_ref().and_then(|p| p.pos);
        let generation = self.info.as_ref().map_or(0, |p| p.generation + 1);
        let mut pane = InfoPane::open(self.form.menu_look(), items, index);
        pane.pos = pos;
        pane.generation += generation;
        self.info = Some(pane);
        Reaction {
            redraw: true,
            ..Reaction::default()
        }
    }

    /// Dateiinfo (für Tests).
    #[cfg(test)]
    pub fn info_pane(&mut self) -> Option<&mut InfoPane> {
        self.info.as_mut()
    }

    pub(super) fn info_specs(&self, env: &PopupEnv) -> Vec<ExtraSpec> {
        let Some(p) = self.info.as_ref() else {
            return Vec::new();
        };
        let origin = self.main_pos.unwrap_or(env.origin);
        let pos = p
            .pos
            .unwrap_or((origin.0 + INFO_OFFSET.0, origin.1 + INFO_OFFSET.1));
        vec![ExtraSpec {
            key: INFO_KEY,
            title: format!("{} – JAM|Player", crate::i18n::tr("info.title")),
            size: INFO_SIZE,
            pos: Some(pos),
            generation: p.generation,
            min_size: INFO_SIZE,
            max_size: (Some(INFO_SIZE.0), Some(INFO_SIZE.1)),
            ..ExtraSpec::default()
        }]
    }

    pub(super) fn info_render(&mut self, size: (u32, u32)) -> Option<Surface> {
        self.info.as_mut()?.render(size)
    }

    pub(super) fn info_pointer(&mut self, event: PointerEvent) -> Reaction {
        let m = self.modifiers;
        let Some(p) = self.info.as_mut() else {
            return Reaction::default();
        };
        let a = p.pointer(event, m, INFO_SIZE);
        self.info_action(a)
    }

    pub(super) fn info_key(&mut self, k: Option<Key>, text: Option<&str>) -> Reaction {
        let m = self.modifiers;
        let Some(p) = self.info.as_mut() else {
            return Reaction::default();
        };
        let a = p.key(k, text, m);
        self.info_action(a)
    }

    pub(super) fn info_moved(&mut self, pos: (i32, i32)) {
        if let Some(p) = self.info.as_mut() {
            p.pos = Some(pos);
        }
    }

    /// Schließen durch die Fensterverwaltung: bei Änderungen erst nachfragen.
    pub(super) fn info_close_requested(&mut self) -> Reaction {
        match self.info.as_mut() {
            Some(p) => {
                let a = p.request(After::Close);
                self.info_action(a)
            }
            None => Reaction::default(),
        }
    }

    pub(super) fn close_info(&mut self) -> Reaction {
        Reaction {
            redraw: self.info.take().is_some(),
            ..Reaction::default()
        }
    }

    fn info_action(&mut self, a: Action) -> Reaction {
        let redraw = Reaction {
            redraw: true,
            ..Reaction::default()
        };
        let Some(p) = self.info.as_mut() else {
            return Reaction::default();
        };
        match a {
            Action::None => Reaction::default(),
            Action::Redraw => redraw,
            Action::Drag => Reaction {
                start_drag: true,
                ..Reaction::default()
            },
            Action::OpenFolder => {
                menus::open_folder(p.path());
                Reaction::default()
            }
            Action::Save => {
                self.save_info();
                redraw
            }
            Action::Do(after) => self.info_after(after),
            Action::SaveThen(after) => {
                if self.save_info() {
                    self.info_after(after)
                } else {
                    redraw
                }
            }
        }
    }

    /// Entschiedene Folge ausführen (schließen, blättern, neue Einträge).
    fn info_after(&mut self, after: After) -> Reaction {
        let Some(p) = self.info.as_mut() else {
            return Reaction::default();
        };
        match after {
            After::Close => return self.close_info(),
            After::Goto(i) => p.load(i),
            After::Replace(items, index) => {
                p.items = items;
                p.load(index);
            }
        }
        Reaction {
            redraw: true,
            ..Reaction::default()
        }
    }

    /// Felder in die Datei schreiben (nur wenn sie seit dem Lesen gleich geblieben ist) und
    /// danach Playlist, Titeldaten und MPRIS aktualisieren.
    pub(super) fn save_info(&mut self) -> bool {
        let Some(p) = self.info.as_mut() else {
            return false;
        };
        let Some(info) = p.info.as_ref() else {
            return false;
        };
        let path = info.path.clone();
        let fields = p.current();
        match fileinfo::write_tags(&path, info.stamp, &fields) {
            Ok(_) => {
                p.load(p.index);
                p.message = Some((crate::i18n::tr("info.saved").into(), false));
                self.tags_changed(&path, &fields);
                true
            }
            Err(e) => {
                p.message = Some((e.to_string(), true));
                false
            }
        }
    }

    /// Neue Tags der Datei `path` überall übernehmen.
    fn tags_changed(&mut self, path: &Path, f: &TagFields) {
        let Some(live) = self.live.as_mut() else {
            return;
        };
        live.rows.forget(&mut live.tracks, path);
        let s = &mut live.session;
        let lists: Vec<_> = s.playlists.all().iter().map(|l| l.id).collect();
        for id in lists {
            let Ok(list) = s.playlists.get_mut(id) else {
                continue;
            };
            let ids: Vec<_> = list
                .entries()
                .iter()
                .filter(|e| {
                    e.range.is_none() && e.location.as_ref().and_then(|l| l.as_path()) == Some(path)
                })
                .map(|e| e.id)
                .collect();
            for e in ids {
                list.update(e, |e| {
                    e.title = opt(&f.title);
                    e.artist = opt(&f.artist);
                    e.album = opt(&f.album);
                    e.genre = opt(&f.genre);
                    e.date = opt(&f.year);
                    e.track_number = track_number(&f.track);
                });
            }
        }
        s.update_playing(path, |t| {
            if !t.start.is_zero() || t.end.is_some() {
                return;
            }
            t.title = opt(&f.title);
            t.artist = opt(&f.artist);
            t.album = opt(&f.album);
            t.album_artist = opt(&f.album_artist);
            t.genre = opt(&f.genre);
            t.date = opt(&f.year);
            t.track_number = track_number(&f.track);
            t.comment = opt(&f.comment);
        });
        self.update();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skinwin::tests_support::wav;
    use crate::skinwin::{load_skin, MAIN_FORM};
    use crate::testskin;
    use jam_session::Session;

    /// F4 öffnet die Dateiinfo zum Eintrag mit Fokus über alle Einträge; Speichern schreibt
    /// den Titel in die Datei und übernimmt ihn in Playlist und laufenden Titel (MPRIS).
    #[test]
    fn f4_edit_and_save_updates_playlist() {
        let dir = std::env::temp_dir().join(format!("jam-v2-info-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("a.wav");
        let b = dir.join("b.wav");
        wav(&a, 44_100, 10, "Alt A");
        wav(&b, 44_100, 10, "Alt B");
        let (player, mut pipe) = jam_audio::Player::offline(jam_core::AudioSpec::new(44_100, 2));
        let mut session = Session::new(player, 1);
        let id = session.playlists.create("Default");
        session
            .playlists
            .get_mut(id)
            .unwrap()
            .add([jam_playlist::Entry::file(&a), jam_playlist::Entry::file(&b)])
            .unwrap();
        assert!(session.play());
        let (skin, _) = load_skin(&testskin::acs5()).unwrap();
        let mut win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        win.attach(session);
        win.frame(testskin::SIZE).unwrap();
        // bis der erste Titel hörbar ist (TrackStarted)
        let mut buf = vec![0f32; 2 * 441];
        let start = std::time::Instant::now();
        while win.session().unwrap().now_playing().is_none() {
            assert!(start.elapsed().as_secs() < 20, "Titel startet nicht");
            pipe.pull(&mut buf);
            std::thread::sleep(std::time::Duration::from_millis(5));
            win.update();
        }
        assert!(win.info.is_none());
        let r = jam_render::window::WindowContent::key(&mut win, Key::F4);
        assert!(r.redraw);
        let p = win.info_pane().expect("Dateiinfo offen");
        p.clipboard.local_only = true;
        assert_eq!(p.items, vec![a.clone(), b.clone()]);
        assert_eq!(p.current().title, "Alt A");
        p.fields[0] = crate::textedit::TextEdit::new("Neu A", false);
        p.fields[6] = crate::textedit::TextEdit::new("3/9", false);
        win.save_info();
        let p = win.info_pane().unwrap();
        assert_eq!(p.message, Some(("Gespeichert.".into(), false)));
        assert!(!p.dirty());
        assert_eq!(fileinfo::read(&a).unwrap().tags.title, "Neu A");
        let s = win.session().unwrap();
        let e = &s.playlists.get(id).unwrap().entries()[0];
        assert_eq!(e.title.as_deref(), Some("Neu A"));
        assert_eq!(e.track_number, Some(3));
        assert_eq!(
            s.now_playing().unwrap().1.title.as_deref(),
            Some("Neu A"),
            "laufender Titel (MPRIS)"
        );
        // Datei von außen geändert: Meldung, keine Änderung
        let p = win.info_pane().unwrap();
        p.fields[0] = crate::textedit::TextEdit::new("Noch neuer", false);
        let mut bytes = std::fs::read(&a).unwrap();
        bytes.extend_from_slice(&[0; 2]);
        std::fs::write(&a, &bytes).unwrap();
        win.save_info();
        let p = win.info_pane().unwrap();
        assert!(p
            .message
            .as_ref()
            .is_some_and(|(m, err)| *err && m.contains("geändert")));
        assert_eq!(std::fs::read(&a).unwrap(), bytes);
        // Schließen durch die Fensterverwaltung: Rückfrage; „Ja“ scheitert (Datei geändert),
        // das Fenster bleibt offen; „Nein“ schließt
        let r = jam_render::window::WindowContent::extra_closed(&mut win, INFO_KEY);
        assert!(r.redraw && win.info.as_ref().is_some_and(|p| p.ask.is_some()));
        let act = win.info_pane().unwrap().answer(0);
        assert_eq!(act, Action::SaveThen(After::Close));
        win.info_action(act);
        assert!(win.info.is_some(), "Speichern gescheitert: bleibt offen");
        assert_eq!(std::fs::read(&a).unwrap(), bytes);
        jam_render::window::WindowContent::extra_closed(&mut win, INFO_KEY);
        let r = win.info_key(None, Some("n"));
        assert!(r.redraw && win.info.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn number_parsing() {
        assert_eq!(track_number("7/12"), Some(7));
        assert_eq!(track_number(" 3 "), Some(3));
        assert_eq!(track_number("x"), None);
        assert_eq!(opt("  "), None);
        assert_eq!(opt(" a "), Some("a".into()));
    }
}
