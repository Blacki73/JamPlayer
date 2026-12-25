//! Intelligente Playlists im Hauptprogramm (W5, JamPlayer-Festlegung, Rückfragen 232–236).
//!
//! - Definitionen ([`jam_library::SmartStore`]) liegen in `smart-playlists.json` neben
//!   `library.json`; die Sitzung merkt sich an der Playlist nur die Kennung (`smart`) und ihre
//!   Einträge (Rückfrage 232).
//! - Eine intelligente Playlist ist gesperrt: Einträge lassen sich nicht von Hand hinzufügen,
//!   verschieben oder sortieren. Entf blendet sie aus (die Ausblendung steht in der
//!   Definition; das Registerkarten-Menü zeigt sie wieder) (Rückfrage 233).
//! - Abgleich bei jeder Änderung der Bibliothek (`Library::generation`): Einträge derselben
//!   Datei behalten ihre Kennung; der laufende Titel bleibt an seiner Stelle, auch wenn er
//!   nicht mehr passt (Rückfrage 235). Dazu einmal täglich und beim Öffnen der Registerkarte,
//!   wenn der Stand der Playlist älter als ein Tag ist (Antwort 235, W7), damit Regeln wie
//!   „in den letzten N Tagen“ auch ohne Änderung der Bibliothek nachziehen.
//! - Anzeige: Registerkarte mit dem Zusatz „(intelligent)“; Dialog in [`crate::smartwin`].

use std::collections::HashMap;
use std::path::PathBuf;

use jam_library::smart::{SmartPlaylist, SmartStore, SMART_FILE};
use jam_library::Track;
use jam_playlist::{Entry, PlaylistId};
use jam_render::window::{ExtraSpec, Key, PointerEvent, PopupEnv, Reaction};
use jam_render::Surface;
use jam_skin_engine::menu::MenuItem;

use super::{shown_playlist, FormWindow};
use crate::i18n::{tr, trf};
use crate::smartwin::{Action, SmartPane, SMART_KEY, SMART_OFFSET, SMART_SIZE};

/// Zustand der intelligenten Playlists.
#[derive(Default)]
pub struct SmartState {
    pub store: SmartStore,
    /// Ort von `smart-playlists.json`; `None` = nicht speichern
    pub file: Option<PathBuf>,
    /// Datei gelesen (oder nicht vorhanden); bei einem Lesefehler bleiben verwaiste
    /// Playlists gesperrt
    loaded: bool,
    /// Stand der Bibliothek beim letzten Abgleich
    synced: Option<u64>,
    /// Zeitpunkt (Unix-Sekunden) der letzten Berechnung je Definition
    computed: HashMap<u64, i64>,
    /// feste Uhr (Tests); `None` = Systemzeit
    clock: Option<i64>,
    /// offener Dialog
    pub pane: Option<SmartPane>,
}

/// Playlist-Eintrag aus einem Titel der Bibliothek (Angaben aus den Tags).
pub fn entry_of(t: &Track) -> Entry {
    let some = |s: &str| (!s.trim().is_empty()).then(|| s.to_owned());
    Entry {
        title: some(&t.tags.title),
        artist: some(&t.tags.artist),
        album: some(&t.tags.album),
        genre: some(&t.tags.genre),
        date: some(&t.tags.year),
        track_number: t.tags.track,
        duration: t.duration_ms.map(std::time::Duration::from_millis),
        ..Entry::file(t.path.clone())
    }
}

/// Anzeigename einer Playlist (Registerkarte): intelligente mit Zusatz.
pub fn tab_name(p: &jam_playlist::Playlist) -> String {
    if p.smart.is_some() {
        format!("{} {}", p.name, tr("smart.suffix"))
    } else {
        p.name.clone()
    }
}

/// Nach dieser Zeit (Sekunden) wird eine Playlist auch ohne Änderung der Bibliothek neu
/// berechnet (Antwort 235).
pub const RECOMPUTE_AFTER: i64 = 86_400;

impl FormWindow {
    /// Definitionen neben der Bibliotheksdatei laden (beim Verbinden der Bibliothek).
    pub(super) fn smart_load(&mut self) {
        let file = self
            .library
            .as_ref()
            .and_then(|l| l.file())
            .and_then(|f| f.parent())
            .map(|d| d.join(SMART_FILE));
        let (store, err) = match &file {
            Some(f) => SmartStore::load(f),
            None => (SmartStore::default(), None),
        };
        if let Some(e) = &err {
            eprintln!("{e}");
        }
        self.smart.loaded = err.is_none();
        self.smart.store = store;
        self.smart.file = file;
        self.smart.synced = None;
        self.smart.computed.clear();
    }

    /// Jetzt (Unix-Sekunden; in Tests die feste Uhr).
    fn smart_now(&self) -> i64 {
        self.smart
            .clock
            .unwrap_or_else(jam_library::service::unix_now)
    }

    /// Uhr festlegen (für Tests).
    #[cfg(test)]
    pub fn set_smart_clock(&mut self, t: i64) {
        self.smart.clock = Some(t);
    }

    /// Definitionen speichern.
    pub(super) fn smart_save(&self) {
        if let Some(f) = &self.smart.file {
            if let Err(e) = self.smart.store.save(f) {
                eprintln!("{}: {e}", f.display());
            }
        }
    }

    /// Definitionen (für Tests).
    #[cfg(test)]
    pub fn smart_store(&self) -> &SmartStore {
        &self.smart.store
    }

    /// Intelligente Playlists abgleichen: alle, wenn sich die Bibliothek geändert hat (bzw.
    /// bei `force`), sonst die, deren Stand älter als [`RECOMPUTE_AFTER`] ist (täglich; beim
    /// Öffnen der Registerkarte über [`FormWindow::show_playlist`]). Liefert, ob sich eine
    /// Playlist geändert hat.
    pub(super) fn smart_sync(&mut self, force: bool) -> bool {
        let Some(lib) = self.library.clone() else {
            return false;
        };
        let now = self.smart_now();
        let Some(live) = self.live.as_mut() else {
            return false;
        };
        let s = &mut live.session;
        let lists: Vec<(PlaylistId, u64)> = s
            .playlists
            .all()
            .iter()
            .filter_map(|p| p.smart.map(|k| (p.id, k)))
            .collect();
        let generation = lib.read(jam_library::Library::generation);
        let all = force || self.smart.synced != Some(generation);
        self.smart.synced = Some(generation);
        let computed = &self.smart.computed;
        let stale = |sid: u64| {
            computed
                .get(&sid)
                .is_none_or(|t| now - t >= RECOMPUTE_AFTER || now < *t)
        };
        let lists: Vec<(PlaylistId, u64)> = lists
            .into_iter()
            .filter(|(_, sid)| all || stale(*sid))
            .collect();
        if lists.is_empty() {
            return false;
        }
        let playing = s.now_playing().map(|n| n.0).or(s.nav.current());
        let mut changed = false;
        for (pid, sid) in lists {
            self.smart.computed.insert(sid, now);
            let Ok(list) = s.playlists.get_mut(pid) else {
                continue;
            };
            let Some(def) = self.smart.store.get(sid) else {
                // Definition fehlt (z. B. Datei gelöscht): wieder eine gewöhnliche Playlist
                if self.smart.loaded {
                    list.smart = None;
                    list.set_locked(false);
                    changed = true;
                }
                continue;
            };
            let wanted: Vec<Entry> =
                lib.read(|l| def.evaluate(l, now).into_iter().map(entry_of).collect());
            let keep = playing.filter(|i| i.playlist == pid).map(|i| i.entry);
            list.set_locked(true);
            changed |= list.sync_files(wanted, keep);
        }
        if changed {
            s.refresh();
        }
        changed
    }

    /// Kennung der Definition der Playlist Nr. `k` (Reihenfolge der Sitzung).
    pub(super) fn smart_id_at(&self, k: usize) -> Option<u64> {
        self.live.as_ref()?.session.playlists.all().get(k)?.smart
    }

    /// Kennung der Definition der angezeigten Playlist.
    pub(super) fn shown_smart(&self) -> Option<u64> {
        let s = &self.live.as_ref()?.session;
        s.playlists.get(shown_playlist(s)?)?.smart
    }

    /// Entf in einer intelligenten Playlist: Einträge (0-basiert) ausblenden.
    pub(super) fn smart_hide(&mut self, ks: &[usize]) -> bool {
        let Some(sid) = self.shown_smart() else {
            return false;
        };
        let paths: Vec<PathBuf> = ks
            .iter()
            .filter_map(|&k| self.state.playlist.get(k).map(|t| t.path.clone()))
            .collect();
        let Some(def) = self.smart.store.get_mut(sid) else {
            return false;
        };
        for p in paths {
            if !def.hidden.contains(&p) {
                def.hidden.push(p);
            }
        }
        self.smart_save();
        self.smart_sync(true);
        self.update();
        true
    }

    /// Ausgeblendete Titel der Playlist Nr. `k` wieder zeigen.
    fn smart_unhide(&mut self, k: usize) -> bool {
        let Some(def) = self
            .smart_id_at(k)
            .and_then(|id| self.smart.store.get_mut(id))
        else {
            return false;
        };
        def.hidden.clear();
        self.smart_save();
        self.smart_sync(true);
        self.update();
        true
    }

    /// Einträge für intelligente Playlists im Kontextmenü der Registerkarte `k` (W5; davor
    /// die Verwaltung, X2).
    pub(super) fn smart_tab_items(&self, k: usize) -> Vec<MenuItem> {
        let smart = self.smart_id_at(k);
        let mut v = vec![
            MenuItem::new(&format!("smart.edit:{k}"), tr("smart.menu.edit"))
                .enabled(smart.is_some() && self.library.is_some()),
        ];
        let hidden = smart
            .and_then(|id| self.smart.store.get(id))
            .map_or(0, |d| d.hidden.len());
        if hidden > 0 {
            v.push(MenuItem::new(
                &format!("smart.unhide:{k}"),
                &trf("smart.menu.unhide", &[("n", &hidden.to_string())]),
            ));
        }
        v.push(MenuItem::separator());
        v.push(MenuItem::new("smart.new", tr("smart.menu.new")).enabled(self.smart_available()));
        v
    }

    /// Lassen sich intelligente Playlists anlegen (Bibliothek und Sitzung, die sich auch erst
    /// beim Speichern öffnen darf)?
    pub(super) fn smart_available(&self) -> bool {
        (self.live.is_some() || self.opener.is_some()) && self.library.is_some()
    }

    /// Menübefehle `smart.*`.
    pub(super) fn smart_menu_command(&mut self, id: &str) -> Reaction {
        let k = |p: &str| id.strip_prefix(p).and_then(|k| k.parse::<usize>().ok());
        if id == "smart.new" {
            return self.smart_new();
        }
        if let Some(k) = k("smart.edit:") {
            return self.smart_edit(k);
        }
        if let Some(k) = k("smart.unhide:") {
            return Reaction {
                redraw: self.smart_unhide(k),
                ..Reaction::default()
            };
        }
        Reaction::default()
    }

    /// Dialog für eine neue intelligente Playlist öffnen.
    pub fn smart_new(&mut self) -> Reaction {
        if !self.smart_available() {
            return Reaction::default();
        }
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |d| d.as_nanos() as u64 | 1);
        let def = SmartPlaylist {
            seed,
            ..SmartPlaylist::default()
        };
        self.smart_open(def)
    }

    /// Dialog für die intelligente Playlist Nr. `k` öffnen.
    pub fn smart_edit(&mut self, k: usize) -> Reaction {
        let Some(def) = self
            .smart_id_at(k)
            .and_then(|id| self.smart.store.get(id))
            .cloned()
        else {
            return Reaction::default();
        };
        self.smart_open(def)
    }

    fn smart_open(&mut self, def: SmartPlaylist) -> Reaction {
        let pos = self.smart.pane.as_ref().and_then(|p| p.pos);
        let generation = self.smart.pane.as_ref().map_or(0, |p| p.generation + 1);
        let mut pane = SmartPane::open(self.form.menu_look(), def);
        pane.pos = pos;
        pane.generation = generation;
        self.smart.pane = Some(pane);
        self.smart_preview();
        Reaction {
            redraw: true,
            ..Reaction::default()
        }
    }

    /// Dialog offen (für Tests).
    #[cfg(test)]
    pub fn smart_pane(&mut self) -> Option<&mut SmartPane> {
        self.smart.pane.as_mut()
    }

    /// Vorschau (Anzahl der Titel) im Dialog neu berechnen.
    fn smart_preview(&mut self) {
        let lib = self.library.clone();
        let now = self.smart_now();
        if let Some(p) = self.smart.pane.as_mut() {
            p.preview = lib.map(|l| l.read(|l| p.def.evaluate(l, now).len()));
        }
    }

    /// Dialog übernehmen: Definition speichern, Playlist anlegen bzw. umbenennen, zeigen.
    fn smart_commit(&mut self) {
        let Some(pane) = self.smart.pane.take() else {
            return;
        };
        let def = pane.def;
        let name = def.name.clone();
        let id = if def.id == 0 {
            self.smart.store.add(def)
        } else {
            let id = def.id;
            match self.smart.store.get_mut(id) {
                Some(d) => *d = def,
                None => {
                    self.smart.store.playlists.push(def);
                }
            }
            id
        };
        self.smart_save();
        // ohne Sitzung (leerer Start) jetzt eine öffnen
        self.ensure_live();
        if let Some(live) = self.live.as_mut() {
            let s = &mut live.session;
            let existing = s
                .playlists
                .all()
                .iter()
                .find(|p| p.smart == Some(id))
                .map(|p| p.id);
            let pid = match existing {
                Some(p) => {
                    let _ = s.playlists.rename(p, name);
                    p
                }
                None => {
                    let p = s.playlists.create(name);
                    if let Ok(l) = s.playlists.get_mut(p) {
                        l.smart = Some(id);
                        l.set_locked(true);
                    }
                    p
                }
            };
            let _ = s.playlists.set_active(pid);
        }
        self.smart_sync(true);
        self.update();
    }

    pub(super) fn smart_specs(&self, env: &PopupEnv) -> Vec<ExtraSpec> {
        let Some(p) = self.smart.pane.as_ref() else {
            return Vec::new();
        };
        let origin = self.main_pos.unwrap_or(env.origin);
        let pos = p
            .pos
            .unwrap_or((origin.0 + SMART_OFFSET.0, origin.1 + SMART_OFFSET.1));
        let title = if p.def.id == 0 {
            tr("smart.title.new")
        } else {
            tr("smart.title.edit")
        };
        vec![ExtraSpec {
            key: SMART_KEY,
            title: format!("{title} – JAM|Player"),
            size: SMART_SIZE,
            pos: Some(pos),
            generation: p.generation,
            min_size: SMART_SIZE,
            max_size: (Some(SMART_SIZE.0), Some(SMART_SIZE.1)),
            ..ExtraSpec::default()
        }]
    }

    pub(super) fn smart_render(&mut self, size: (u32, u32)) -> Option<Surface> {
        self.smart.pane.as_ref()?.render(size)
    }

    pub(super) fn smart_pointer(&mut self, event: PointerEvent) -> Reaction {
        let Some(p) = self.smart.pane.as_mut() else {
            return Reaction::default();
        };
        let a = p.pointer(event, SMART_SIZE);
        self.smart_action(a)
    }

    pub(super) fn smart_key(&mut self, k: Option<Key>, text: Option<&str>) -> Reaction {
        let m = self.modifiers;
        let Some(p) = self.smart.pane.as_mut() else {
            return Reaction::default();
        };
        let a = p.key(k, text, m);
        self.smart_action(a)
    }

    pub(super) fn smart_moved(&mut self, pos: (i32, i32)) {
        if let Some(p) = self.smart.pane.as_mut() {
            p.pos = Some(pos);
        }
    }

    pub(super) fn smart_open_now(&self) -> bool {
        self.smart.pane.is_some()
    }

    pub(super) fn close_smart(&mut self) -> Reaction {
        Reaction {
            redraw: self.smart.pane.take().is_some(),
            ..Reaction::default()
        }
    }

    /// Bedienung des Dialogs (auch für Tests).
    pub fn smart_action(&mut self, a: Action) -> Reaction {
        let redraw = Reaction {
            redraw: true,
            ..Reaction::default()
        };
        match a {
            Action::None => Reaction::default(),
            Action::Redraw => redraw,
            Action::Changed => {
                self.smart_preview();
                redraw
            }
            Action::Drag => Reaction {
                start_drag: true,
                ..Reaction::default()
            },
            Action::Close => self.close_smart(),
            Action::Save => {
                self.smart_commit();
                redraw
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::time::Duration;

    use jam_audio::Player;
    use jam_core::AudioSpec;
    use jam_library::smart::{Field, Op, Rule};
    use jam_library::{LibraryService, Scanned};
    use jam_render::window::WindowContent;
    use jam_session::Session;

    use super::super::tests_support::wav;
    use super::super::{load_skin, MAIN_FORM};
    use super::*;
    use crate::smartwin::{ChoiceId, Target};
    use crate::testskin;

    /// Fenster mit Sitzung (Playlist „Default“), Bibliothek (drei Titel A, B, C als echte
    /// WAV-Dateien in `musik`) und dem Testskin mit Playlist-Registerkarten.
    fn smart_window(tag: &str) -> (FormWindow, Arc<LibraryService>, PathBuf) {
        let dir = std::env::temp_dir().join(format!("jam-w5-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let music = dir.join("musik");
        std::fs::create_dir_all(&music).unwrap();
        let (player, pipe) = Player::offline(AudioSpec::new(8000, 1));
        std::mem::forget(pipe);
        player.set_volume(0.0);
        let mut session = Session::new(player, 1);
        session.playlists.create("Default");
        let (skin, _) = load_skin(&testskin::acs5_forms()).unwrap();
        let mut win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        win.attach(session);
        let (lib, _) = LibraryService::open(Some(dir.join("library/library.json")));
        let lib = Arc::new(lib);
        win.set_library(lib.clone());
        assert!(lib.wait_idle(Duration::from_secs(30)));
        for (k, n) in ["A", "B", "C"].iter().enumerate() {
            let p = music.join(format!("{n}.wav"));
            wav(&p, 8000, 10, n);
            lib.write(|l| {
                l.apply_scanned(
                    Scanned {
                        path: p.clone(),
                        size: 1000,
                        mtime_ns: 1,
                        fingerprint: k as u64,
                        format: Some("WAV".into()),
                        duration_ms: Some(1000),
                        tags: jam_library::model::Tags {
                            title: (*n).into(),
                            ..Default::default()
                        },
                        ..Scanned::default()
                    },
                    1,
                );
            });
        }
        win.render((120, 250));
        (win, lib, dir)
    }

    fn titles(win: &FormWindow) -> Vec<String> {
        win.state()
            .playlist
            .iter()
            .map(|t| {
                t.path
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default()
            })
            .collect()
    }

    fn create_five_stars(win: &mut FormWindow) {
        win.smart_new();
        let p = win.smart_pane().unwrap();
        let a = p.activate(Target::Next(ChoiceId::Preset));
        assert_eq!(p.def.rules, [Rule::new(Field::Rating, Op::Is, "5")]);
        win.smart_action(a);
        assert_eq!(win.smart_pane().unwrap().preview, Some(0));
        let a = win.smart_pane().unwrap().activate(Target::Save);
        win.smart_action(a);
        assert!(win.smart_pane().is_none());
    }

    /// Vorgabe „5 Sterne“ anlegen: neue Registerkarte mit Zusatz, aktiv, leer; Bewerten
    /// eines Titels → er erscheint; Datei neben `library.json`; Sitzung kennt die Kennung.
    #[test]
    fn five_stars_follows_ratings() {
        let (mut win, lib, dir) = smart_window("five");
        let _ = win.update();
        create_five_stars(&mut win);
        let st = win.state();
        let star = format!("{} {}", tr("smart.preset.five_stars"), tr("smart.suffix"));
        assert_eq!(st.playlist_tabs.last(), Some(&star));
        assert_eq!(st.playlist_tab, st.playlist_tabs.len() - 1);
        assert!(st.playlist.is_empty());
        let b = dir.join("musik/B.wav");
        assert!(win.rate_paths(std::slice::from_ref(&b), 5));
        assert_eq!(titles(&win), ["B"]);
        win.rate_paths(&[dir.join("musik/A.wav")], 5);
        assert_eq!(titles(&win), ["A", "B"]);
        win.rate_paths(&[b], 2);
        assert_eq!(titles(&win), ["A"]);
        // Datei neben der Bibliothek
        let file = dir.join("library").join(SMART_FILE);
        let (back, err) = SmartStore::load(&file);
        assert!(err.is_none());
        assert_eq!(back.playlists.len(), 1);
        assert_eq!(back.playlists[0].name, tr("smart.preset.five_stars"));
        // Sitzung: Playlist gesperrt mit Kennung
        let s = win.into_session().unwrap();
        let json = s.snapshot().to_json();
        assert!(
            json.contains("\"smart\": 1") || json.contains("\"smart\":1"),
            "{json}"
        );
        drop(lib);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Entf blendet aus (Definition), Verschieben wird abgelehnt; der laufende Titel bleibt
    /// beim Abgleich stehen; Bearbeiten ändert Regeln und Namen derselben Playlist.
    #[test]
    fn hide_keep_playing_and_edit() {
        let (mut win, _lib, dir) = smart_window("hide");
        win.smart_new();
        let p = win.smart_pane().unwrap();
        p.def.name = "Alles".into();
        let a = p.activate(Target::Save);
        win.smart_action(a);
        assert_eq!(titles(&win), ["A", "B", "C"]);
        // Verschieben: abgelehnt
        win.commands()
            .push(super::super::Command::MoveEntries(vec![0], 3));
        let mut r = Reaction::default();
        win.run_commands(&mut r);
        win.update();
        assert_eq!(titles(&win), ["A", "B", "C"]);
        // Entf: B ausgeblendet
        win.commands()
            .push(super::super::Command::RemoveEntries(vec![1]));
        win.run_commands(&mut r);
        assert_eq!(titles(&win), ["A", "C"]);
        let id = win.smart_store().playlists[0].id;
        assert_eq!(win.smart_store().get(id).unwrap().hidden.len(), 1);
        // Menü der Karte: wieder einblenden
        let k = win.state().playlist_tab;
        let items = win.tab_menu(k);
        assert!(items.iter().any(|i| i.id.starts_with("smart.unhide:")));
        win.run_menu_command(&format!("smart.unhide:{k}"));
        assert_eq!(titles(&win), ["A", "B", "C"]);
        // C spielt; Bearbeiten: nur „A“ → C bleibt (laufend), B fällt weg
        win.commands().push(super::super::Command::PlayEntry(2));
        win.run_commands(&mut r);
        win.update();
        win.run_menu_command(&format!("smart.edit:{k}"));
        let p = win.smart_pane().unwrap();
        assert_eq!(p.def.name, "Alles");
        p.def
            .rules
            .push(Rule::new(Field::Folder, Op::Contains, "musik"));
        p.def.rules.push(Rule::new(Field::Rating, Op::Greater, "3"));
        p.def.match_all = true;
        p.def.name = "Gut".into();
        let a = p.activate(Target::Save);
        win.smart_action(a);
        assert_eq!(titles(&win), ["C"], "laufender Titel bleibt");
        let st = win.state();
        assert_eq!(
            st.playlist_tabs[k],
            format!("Gut {}", tr("smart.suffix")),
            "umbenannt, dieselbe Karte"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// W7 (Antwort 235): ohne Änderung der Bibliothek wird eine Playlist erst neu berechnet,
    /// wenn ihr Stand älter als ein Tag ist – im Takt (täglich) bzw. beim Öffnen ihrer Karte.
    #[test]
    fn recompute_after_a_day() {
        const DAY: i64 = RECOMPUTE_AFTER;
        // hinzugefügt bei t = 1; „Zuletzt hinzugefügt (30 Tage)“ eine Stunde vor Ablauf
        let t0 = 1 + 30 * DAY - 3600;
        let recent = |tag: &str| {
            let (mut win, lib, dir) = smart_window(tag);
            win.set_smart_clock(t0);
            win.smart_new();
            let p = win.smart_pane().unwrap();
            p.activate(Target::Next(ChoiceId::Preset));
            let a = p.activate(Target::Next(ChoiceId::Preset));
            assert_eq!(p.def.rules, [Rule::new(Field::Added, Op::Within, "30")]);
            win.smart_action(a);
            let a = win.smart_pane().unwrap().activate(Target::Save);
            win.smart_action(a);
            assert_eq!(titles(&win).len(), 3);
            // zwei Stunden später: abgelaufen, aber der Stand ist jünger als ein Tag
            win.set_smart_clock(t0 + 7200);
            win.update();
            assert_eq!(titles(&win).len(), 3, "nicht vor Ablauf eines Tages");
            (win, lib, dir)
        };
        // täglich im Takt (angezeigte Playlist)
        let (mut win, _lib, dir) = recent("daily");
        win.set_smart_clock(t0 + DAY);
        win.update();
        assert!(titles(&win).is_empty(), "nach einem Tag neu berechnet");
        let _ = std::fs::remove_dir_all(&dir);
        // beim Öffnen der Karte (vorher eine andere gezeigt)
        let (mut win, _lib, dir) = recent("open");
        let k = win.state().playlist_tab;
        win.show_playlist(0);
        win.set_smart_clock(t0 + DAY);
        win.show_playlist(k);
        assert!(titles(&win).is_empty(), "beim Öffnen neu berechnet");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// X2: Umbenennen ändert auch den Namen der Definition; Löschen entfernt die
    /// Definition.
    #[test]
    fn delete_smart_playlist_removes_definition() {
        let (mut win, _lib, dir) = smart_window("delete");
        create_five_stars(&mut win);
        let k = win.state().playlist_tab;
        let pid = win.session().unwrap().playlists.all()[k].id;
        win.pl_rename(pid, "Beste");
        assert_eq!(win.smart_store().playlists[0].name, "Beste");
        // ohne bewertete Titel leer: ohne Nachfrage gelöscht
        assert!(titles(&win).is_empty());
        win.run_menu_command(&format!("plm.delete:{k}"));
        assert_eq!(win.pl_asking(), None);
        assert!(
            win.smart_store().playlists.is_empty(),
            "Definition entfernt"
        );
        assert_eq!(win.session().unwrap().playlists.all().len(), 1);
        assert_eq!(win.state().playlist_tabs, ["Default"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Registerkarte anklicken wechselt die Playlist; Rechtsklick öffnet ihr Menü.
    #[test]
    fn tab_click_selects_playlist() {
        let (mut win, _lib, dir) = smart_window("tabs");
        create_five_stars(&mut win);
        let st = win.state();
        assert_eq!(st.playlist_tabs.len(), 2);
        assert_eq!(st.playlist_tab, 1);
        let (x, y, w, h) = crate::testskin::PL_TABS;
        // erste Karte (links)
        let (cx, cy) = (x + crate::testskin::PL_TAB_W / 2, y + h / 2);
        assert!(cx < x + w);
        win.pointer(jam_render::window::PointerEvent::Moved(cx, cy));
        win.pointer(jam_render::window::PointerEvent::Pressed(
            cx,
            cy,
            jam_render::window::PointerButton::Left,
        ));
        win.pointer(jam_render::window::PointerEvent::Released(
            cx,
            cy,
            jam_render::window::PointerButton::Left,
        ));
        win.tick();
        assert_eq!(win.state().playlist_tab, 0);
        // Rechtsklick auf die zweite: gewählt und Menü mit „Bearbeiten …“
        let cx2 = x + crate::testskin::PL_TAB_W + crate::testskin::PL_TAB_W / 2;
        win.pointer(jam_render::window::PointerEvent::Pressed(
            cx2,
            cy,
            jam_render::window::PointerButton::Right,
        ));
        win.tick();
        assert_eq!(win.state().playlist_tab, 1);
        let edit = |items: Vec<MenuItem>| {
            items
                .into_iter()
                .find(|i| i.id.starts_with("smart.edit:"))
                .unwrap()
        };
        assert!(edit(win.tab_menu(1)).enabled, "Bearbeiten verfügbar");
        assert!(!edit(win.tab_menu(0)).enabled, "gewöhnliche Playlist");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
