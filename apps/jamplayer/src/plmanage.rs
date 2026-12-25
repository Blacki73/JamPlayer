//! Playlists verwalten (X2, JamPlayer-Festlegung, Rückfragen 238–240): neu, umbenennen,
//! löschen, Reihenfolge der Registerkarten, Export und Import.
//!
//! - **Menüs:** Kontextmenü der Registerkarte und Playlist-Liste (`pmPlaylistList`) bieten
//!   „Neue Playlist“ (Strg+N), „Umbenennen …“ (F2), „Löschen“ (Strg+W; bei der letzten
//!   Playlist „Leeren“), „Exportieren …“ und „Importieren …“; die Kürzel sind belegbar.
//! - **Umbenennen:** kleiner Dialog im Stil der Einstellungen ([`crate::namewin`]).
//! - **Löschen:** mit Nachfrage im Meldungsfenster ([`crate::msgwin`], X3, Antwort 240), wenn
//!   die Playlist Einträge hat.
//!   Die letzte Playlist bleibt und wird geleert. Läuft die Wiedergabe aus ihr, stoppt sie;
//!   Warteschlange und Verlauf vergessen die Playlist. Bei einer intelligenten Playlist
//!   verschwindet auch ihre Definition.
//! - **Reihenfolge:** Ziehen einer Registerkarte auf eine andere (Engine: `move_tab`); die
//!   Sitzung speichert die Playlists in dieser Reihenfolge.
//! - **Export:** M3U8 (Vorgabe), M3U, XSPF, PLS nach der Endung des gewählten Namens; fehlende
//!   Angaben (Titel, Interpret, Album, Dauer) kommen aus den Tags.
//! - **Import:** Datei wählen oder Dateien auf die Registerleiste ziehen: je Playlist-Datei
//!   eine neue Playlist (Name = Dateiname ohne Endung); andere Dateien und Ordner zusammen in
//!   eine neue Playlist. Fehlende Dateien bleiben als Einträge.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};

use jam_desktop::chooser::{self, Choice, ChooseKind};
use jam_playlist::formats::{self, Format};
use jam_playlist::{Entry, PlaylistId};
use jam_render::window::{ExtraSpec, Key, PointerEvent, PopupEnv, Reaction};
use jam_render::Surface;
use jam_skin_engine::menu::MenuItem;

use super::schedctl::MsgPurpose;
use super::{entry_track, shown_playlist, FormWindow};
use crate::i18n::{tr, trf};
use crate::msgwin::MsgPane;
use crate::namewin::{Action, NamePane, Purpose, NAME_KEY, NAME_OFFSET, NAME_SIZE};

/// Wofür eine Dateiauswahl läuft.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlChoose {
    Export(PlaylistId),
    Import,
    /// Titelliste als Textdatei (`pmMisc`, F6c)
    Tracklist(PlaylistId),
}

/// Zustand der Playlist-Verwaltung im Fenster.
#[derive(Default)]
pub struct PlState {
    /// Dialog „Playlist umbenennen“
    pub rename: Option<NamePane>,
    /// Laufende Dateiauswahl (Export, Import)
    chooser: Option<Receiver<(PlChoose, Choice)>>,
    /// Ordner der letzten Ausfuhr (Vorschlag)
    last_dir: Option<PathBuf>,
}

/// Name, der unter `taken` noch frei ist: `base`, sonst `base (2)`, `base (3)` …
pub fn unique_name(base: &str, taken: &[String]) -> String {
    if !taken.iter().any(|t| t == base) {
        return base.to_owned();
    }
    (2..)
        .map(|n| format!("{base} ({n})"))
        .find(|c| !taken.iter().any(|t| t == c))
        .unwrap_or_else(|| base.to_owned())
}

impl FormWindow {
    fn pl_names(&self) -> Vec<String> {
        self.live.as_ref().map_or_else(Vec::new, |l| {
            l.session
                .playlists
                .all()
                .iter()
                .map(|p| p.name.clone())
                .collect()
        })
    }

    /// (Kennung, Name, Einträge) der Playlist Nr. `k`.
    fn pl_at(&self, k: usize) -> Option<(PlaylistId, String, usize)> {
        let p = self.live.as_ref()?.session.playlists.all().get(k)?;
        Some((p.id, p.name.clone(), p.len()))
    }

    /// Nummer der angezeigten Playlist.
    fn pl_shown_index(&self) -> Option<usize> {
        let s = &self.live.as_ref()?.session;
        let id = shown_playlist(s)?;
        s.playlists.all().iter().position(|p| p.id == id)
    }

    /// Befehle für die Playlist Nr. `k` (Kartenmenü, Playlist-Liste).
    pub(super) fn pl_items(&self, k: Option<usize>) -> Vec<MenuItem> {
        let key = |id: &str| self.bindings.label(id);
        let at = k.and_then(|k| self.pl_at(k));
        let last = self
            .live
            .as_ref()
            .is_some_and(|l| l.session.playlists.all().len() <= 1);
        let (rename, delete, export) = match (k, &at) {
            (Some(k), Some((_, _, n))) => (
                MenuItem::new(&format!("plm.rename:{k}"), tr("pl.menu.rename")),
                MenuItem::new(
                    &format!("plm.delete:{k}"),
                    tr(if last {
                        "pl.menu.clear"
                    } else {
                        "pl.menu.delete"
                    }),
                )
                .enabled(!last || *n > 0),
                MenuItem::new(&format!("plm.export:{k}"), tr("pl.menu.export")),
            ),
            _ => (
                MenuItem::new("plm.rename", tr("pl.menu.rename")).enabled(false),
                MenuItem::new("plm.delete", tr("pl.menu.delete")).enabled(false),
                MenuItem::new("plm.export", tr("pl.menu.export")).enabled(false),
            ),
        };
        vec![
            super::menus::with_key(
                MenuItem::new("plm.new", tr("pl.menu.new")),
                key("playlist_new"),
            ),
            super::menus::with_key(rename, key("playlist_rename")),
            super::menus::with_key(delete, key("playlist_delete")),
            MenuItem::separator(),
            export,
            MenuItem::new("plm.import", tr("pl.menu.import")),
        ]
    }

    /// Kontextmenü der Registerkarte `k`: Verwaltung, dann intelligente Playlists (W5).
    pub(super) fn tab_menu(&self, k: usize) -> Vec<MenuItem> {
        let mut v = self.pl_items(Some(k));
        v.push(MenuItem::separator());
        v.extend(self.smart_tab_items(k));
        v
    }

    /// Menübefehle `plm.*`.
    pub(super) fn pl_menu_command(&mut self, id: &str) -> Reaction {
        let k = |p: &str| id.strip_prefix(p).and_then(|k| k.parse::<usize>().ok());
        let redraw = |b: bool| Reaction {
            redraw: b,
            ..Reaction::default()
        };
        if id == "plm.new" {
            return redraw(self.pl_new().is_some());
        }
        if id == "plm.import" {
            self.pl_start_chooser(PlChoose::Import);
            return Reaction::default();
        }
        if let Some(k) = k("plm.rename:") {
            return redraw(self.pl_rename_open(k));
        }
        if let Some(k) = k("plm.delete:") {
            return redraw(self.pl_delete_request(k));
        }
        if let Some(k) = k("plm.export:") {
            if let Some((pid, _, _)) = self.pl_at(k) {
                self.pl_start_chooser(PlChoose::Export(pid));
            }
        }
        Reaction::default()
    }

    /// Lokale Tastenkürzel der Verwaltung (`playlist_*`).
    pub(super) fn pl_key_action(&mut self, id: &str) -> Option<Reaction> {
        let cmd = match id {
            "playlist_new" => "plm.new".to_owned(),
            "playlist_rename" => format!("plm.rename:{}", self.pl_shown_index()?),
            "playlist_delete" => format!("plm.delete:{}", self.pl_shown_index()?),
            _ => return None,
        };
        Some(self.pl_menu_command(&cmd))
    }

    /// Neue, leere Playlist („Neue Playlist“, bei Bedarf nummeriert) anlegen und zeigen.
    pub fn pl_new(&mut self) -> Option<PlaylistId> {
        if !self.ensure_live() {
            return None;
        }
        let name = unique_name(tr("pl.new_name"), &self.pl_names());
        let live = self.live.as_mut()?;
        let id = live.session.playlists.create(name);
        let _ = live.session.playlists.set_active(id);
        self.update();
        Some(id)
    }

    /// Dialog „Umbenennen“ für die Playlist Nr. `k` öffnen.
    pub fn pl_rename_open(&mut self, k: usize) -> bool {
        let Some((id, name, _)) = self.pl_at(k) else {
            return false;
        };
        let pos = self.plm.rename.as_ref().and_then(|p| p.pos);
        let generation = self.plm.rename.as_ref().map_or(0, |p| p.generation + 1);
        let mut pane = NamePane::open(self.form.menu_look(), id.0, &name);
        pane.pos = pos;
        pane.generation = generation;
        self.plm.rename = Some(pane);
        true
    }

    /// Dialog „Adresse öffnen …“ (Y1, Strg+U).
    pub fn url_open(&mut self) -> bool {
        let pos = self.plm.rename.as_ref().and_then(|p| p.pos);
        let generation = self.plm.rename.as_ref().map_or(0, |p| p.generation + 1);
        let mut pane = NamePane::address(self.form.menu_look());
        pane.history = self.settings.recent_urls.clone();
        pane.pos = pos;
        pane.generation = generation;
        self.plm.rename = Some(pane);
        true
    }

    /// Dialog „Erweiterte Suche“ öffnen (`acSearchAdvanced`, F6a).
    pub fn search_dialog(&mut self) -> bool {
        let pos = self.plm.rename.as_ref().and_then(|p| p.pos);
        let text = self.form.quick_search().text.clone();
        let mut pane = NamePane::search(self.form.menu_look(), &text);
        pane.pos = pos;
        self.plm.rename = Some(pane);
        true
    }

    /// Erweiterte Suche (F6a) [UNBESTÄTIGT, Rückfrage 410]: Text in Titel, Interpret, Album
    /// oder Pfad aller Playlists suchen, zuerst in der angezeigten; die erste Playlist mit
    /// Treffern wird gezeigt und mit der Schnellsuche gefiltert. Liefert, ob es Treffer gibt.
    pub fn search_all(&mut self, text: &str) -> bool {
        let needle = text.trim().to_lowercase();
        let Some(live) = self.live.as_mut() else {
            return false;
        };
        let s = &live.session;
        let shown = super::shown_playlist(s);
        // Angaben wie angezeigt (fehlende aus dem Dateikopf)
        let mut hit = |e: &jam_playlist::Entry| {
            let t = entry_track(e, &mut live.tracks);
            [&t.title, &t.artist, &t.album]
                .into_iter()
                .flatten()
                .any(|t| t.to_lowercase().contains(&needle))
                || t.path.to_string_lossy().to_lowercase().contains(&needle)
        };
        let all = s.playlists.all();
        let mut order: Vec<usize> = (0..all.len()).collect();
        order.sort_by_key(|&k| Some(all[k].id) != shown);
        let found = order
            .into_iter()
            .find(|&k| all[k].entries().iter().any(&mut hit))
            .map(|k| (k, Some(all[k].id) != shown));
        let Some((k, other)) = found else {
            self.notice(tr("search.title"), &trf("search.none", &[("text", text)]));
            return false;
        };
        if other {
            self.show_playlist(k);
        }
        if self.focus_search() {
            self.search = crate::textedit::TextEdit::new(text.trim(), false);
            self.search_changed();
        }
        true
    }

    /// Playlist `id` umbenennen (bei einer intelligenten auch ihre Definition).
    pub fn pl_rename(&mut self, id: PlaylistId, name: &str) -> bool {
        let name = name.trim();
        if name.is_empty() {
            return false;
        }
        let Some(live) = self.live.as_mut() else {
            return false;
        };
        let s = &mut live.session;
        let smart = s.playlists.get(id).and_then(|p| p.smart);
        if s.playlists.rename(id, name).is_err() {
            return false;
        }
        if let Some(def) = smart.and_then(|sid| self.smart.store.get_mut(sid)) {
            def.name = name.to_owned();
            self.smart_save();
        }
        self.update();
        true
    }

    /// Löschen der Playlist Nr. `k`: leer sofort, sonst erst nach Nachfrage.
    fn pl_delete_request(&mut self, k: usize) -> bool {
        let Some((id, _, n)) = self.pl_at(k) else {
            return false;
        };
        if n == 0 {
            return self.pl_delete(id);
        }
        let s = self.live.as_ref().map(|l| &l.session);
        let (name, n) = s
            .and_then(|s| s.playlists.get(id))
            .map_or((String::new(), 0), |p| (p.name.clone(), p.len()));
        let last = s.is_none_or(|s| s.playlists.all().len() <= 1);
        let args = [("name", name.as_str()), ("n", &n.to_string())];
        let (title, q, yes) = if last {
            (
                tr("pl.ask.clear_title"),
                trf("pl.ask.clear", &args),
                tr("pl.ask.clear_yes"),
            )
        } else {
            (
                tr("pl.ask.title"),
                trf("pl.ask.delete", &args),
                tr("pl.ask.yes"),
            )
        };
        let pane = MsgPane::open(
            self.form.menu_look(),
            title,
            &q,
            vec![
                ("yes".into(), yes.into()),
                ("no".into(), tr("pl.ask.no").into()),
            ],
            0,
        );
        self.msg_show(MsgPurpose::Delete(id), pane);
        true
    }

    /// Nachfrage geöffnet (für Tests): betroffene Playlist.
    #[cfg(test)]
    pub fn pl_asking(&self) -> Option<PlaylistId> {
        match self.msg_purpose()? {
            MsgPurpose::Delete(id) => Some(id),
            _ => None,
        }
    }

    /// Playlist `id` löschen (ohne Nachfrage). Die letzte wird geleert; die Wiedergabe aus
    /// ihr stoppt; eine intelligente verliert ihre Definition.
    pub fn pl_delete(&mut self, id: PlaylistId) -> bool {
        let Some(live) = self.live.as_mut() else {
            return false;
        };
        let s = &mut live.session;
        let Some(smart) = s.playlists.get(id).map(|p| p.smart) else {
            return false;
        };
        // laufend: hörbarer Titel, sonst der aktuelle, solange nicht gestoppt
        let running = s.now_playing().map(|(i, _)| i.playlist).or_else(|| {
            (s.state() != jam_core::PlayerState::Stopped)
                .then(|| s.nav.current())
                .flatten()
                .map(|i| i.playlist)
        });
        if running == Some(id) {
            s.stop();
        }
        s.forget_playlist(id);
        if s.playlists.all().len() <= 1 {
            if let Ok(l) = s.playlists.get_mut(id) {
                l.smart = None;
                l.set_locked(false);
                let _ = l.clear();
            }
        } else {
            let _ = s.playlists.remove(id);
        }
        s.refresh();
        if let Some(sid) = smart {
            self.smart.store.remove(sid);
            self.smart_save();
        }
        self.update();
        true
    }

    /// Registerkarte von Stelle `from` nach `to` ziehen.
    pub fn pl_move(&mut self, from: usize, to: usize) -> bool {
        let Some(live) = self.live.as_mut() else {
            return false;
        };
        let s = &mut live.session;
        let Some(id) = s.playlists.all().get(from).map(|p| p.id) else {
            return false;
        };
        if from == to || s.playlists.move_playlist(id, to).is_err() {
            return false;
        }
        self.update();
        true
    }

    /// Dateiauswahl für Export bzw. Import in einem eigenen Thread (eine zur Zeit).
    /// Dateiauswahl „Titelliste speichern“ (`pmMisc`, F6c).
    pub(super) fn pl_tracklist_chooser(&mut self, id: PlaylistId) {
        self.pl_start_chooser(PlChoose::Tracklist(id));
    }

    fn pl_start_chooser(&mut self, what: PlChoose) {
        if self.plm.chooser.is_some() {
            return;
        }
        let suggested = match what {
            PlChoose::Export(id) | PlChoose::Tracklist(id) => {
                let ext = if matches!(what, PlChoose::Export(_)) {
                    "m3u8"
                } else {
                    "txt"
                };
                let name = self
                    .live
                    .as_ref()
                    .and_then(|l| l.session.playlists.get(id))
                    .map_or_else(|| "Playlist".to_owned(), |p| p.name.clone());
                let dir = self
                    .plm
                    .last_dir
                    .clone()
                    .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
                    .unwrap_or_default();
                Some(dir.join(format!("{}.{ext}", file_safe(&name))))
            }
            PlChoose::Import => None,
        };
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let c = match &suggested {
                Some(p) if matches!(what, PlChoose::Tracklist(_)) => {
                    chooser::choose_save(tr("misc.save_tracklist"), p)
                }
                Some(p) => chooser::choose_save(tr("chooser.export"), p),
                None => chooser::choose(ChooseKind::Files, tr("chooser.import")),
            };
            let _ = tx.send((what, c));
        });
        self.plm.chooser = Some(rx);
    }

    /// Ergebnis der Dateiauswahl übernehmen; `true`, wenn sich etwas geändert hat.
    pub(super) fn pl_poll_chooser(&mut self) -> bool {
        let Some(rx) = &self.plm.chooser else {
            return false;
        };
        let (what, choice) = match rx.try_recv() {
            Ok(v) => v,
            Err(std::sync::mpsc::TryRecvError::Empty) => return false,
            Err(_) => {
                self.plm.chooser = None;
                return false;
            }
        };
        self.plm.chooser = None;
        match (what, choice) {
            (PlChoose::Export(id), Choice::Chosen(p)) if !p.is_empty() => {
                if let Err(e) = self.pl_export(id, &p[0]) {
                    self.notice(tr("pl.menu.export"), &e);
                    return true;
                }
                false
            }
            (PlChoose::Import, Choice::Chosen(p)) => self.pl_import(&p) > 0,
            (PlChoose::Tracklist(id), Choice::Chosen(p)) if !p.is_empty() => {
                if let Err(e) = self.pl_tracklist(id, &p[0]) {
                    self.notice(tr("misc.save_tracklist"), &e);
                    return true;
                }
                false
            }
            (_, Choice::Unavailable(msg)) => {
                self.notice(tr("msg.no_chooser"), &msg);
                true
            }
            _ => false,
        }
    }

    /// Playlist `id` nach `path` schreiben (Format nach der Endung, ohne Endung `.m3u8`).
    /// Liefert den geschriebenen Pfad.
    pub fn pl_export(&mut self, id: PlaylistId, path: &Path) -> Result<PathBuf, String> {
        let mut path = path.to_path_buf();
        if path.extension().is_none() {
            path.set_extension("m3u8");
        }
        let file = path.display().to_string();
        if !Format::from_path(&path).is_some_and(Format::writable) {
            return Err(trf("msg.export_format", &[("file", &file)]));
        }
        let live = self
            .live
            .as_mut()
            .ok_or_else(|| tr("menu.playlist.none").to_owned())?;
        let super::Live {
            session, tracks, ..
        } = live;
        let list = session
            .playlists
            .get(id)
            .ok_or_else(|| tr("menu.playlist.none").to_owned())?;
        // fehlende Angaben aus den Tags (wie angezeigt)
        let entries: Vec<Entry> = list
            .entries()
            .iter()
            .map(|e| {
                let mut e = e.clone();
                if e.location.as_ref().and_then(|l| l.as_path()).is_some() {
                    let t = entry_track(&e, tracks);
                    e.title = e.title.or(t.title);
                    e.artist = e.artist.or(t.artist);
                    e.album = e.album.or(t.album);
                    if e.duration.is_none() && t.duration_ms > 0 {
                        e.duration = Some(std::time::Duration::from_millis(t.duration_ms));
                    }
                }
                e
            })
            .collect();
        formats::write(&path, &entries)
            .map_err(|e| trf("msg.export_failed", &[("error", &format!("{file}: {e}"))]))?;
        self.plm.last_dir = path.parent().map(Path::to_path_buf);
        Ok(path)
    }

    /// Playlist-Dateien als neue Playlists übernehmen (je Datei eine, Name aus der Datei –
    /// `.aimppl4`: `Name=` – sonst Dateiname ohne Endung); andere Dateien und Ordner zusammen
    /// in eine neue Playlist. Die letzte neue wird gezeigt. Ein markierter Eintrag der Datei
    /// (`.aimppl4`: `PlaybackCursor`, X6) wird bei gestoppter Wiedergabe der aktuelle Titel
    /// (Rückfrage 266). Liefert die Zahl der neuen Playlists.
    pub fn pl_import(&mut self, paths: &[PathBuf]) -> usize {
        if paths.is_empty() || !self.ensure_live() {
            return 0;
        }
        let fallback = jam_playlist::text::DEFAULT_FALLBACK;
        let mut lists: Vec<(String, Vec<Entry>, Option<usize>)> = Vec::new();
        let mut loose: Vec<PathBuf> = Vec::new();
        for p in paths {
            if Format::from_path(p).is_none() {
                loose.push(p.clone());
                continue;
            }
            match formats::read_list(p, fallback) {
                Ok(l) => lists.push((l.name.unwrap_or_else(|| stem(p)), l.entries, l.cursor)),
                Err(e) => {
                    let msg = trf(
                        "msg.import_failed",
                        &[
                            ("file", &p.display().to_string()),
                            ("error", &e.to_string()),
                        ],
                    );
                    self.notice(tr("pl.menu.import"), &msg);
                }
            }
        }
        if !loose.is_empty() {
            let c = jam_session::collect::collect(&loose, fallback);
            for (p, e) in &c.errors {
                eprintln!("✗ {}: {e}", p.display());
            }
            if !c.entries.is_empty() {
                lists.push((stem(&loose[0]), c.entries, None));
            }
        }
        let mut taken = self.pl_names();
        let Some(live) = self.live.as_mut() else {
            return 0;
        };
        let s = &mut live.session;
        let mut last = None;
        let mut marked = None;
        for (name, entries, cursor) in &lists {
            let name = unique_name(name, &taken);
            taken.push(name.clone());
            let id = s.playlists.create(name);
            if let Ok(l) = s.playlists.get_mut(id) {
                let ids = l.add(entries.iter().cloned()).unwrap_or_default();
                if let Some(&entry) = cursor.and_then(|c| ids.get(c)) {
                    marked = Some(jam_playlist::ItemRef {
                        playlist: id,
                        entry,
                    });
                }
            }
            last = Some(id);
        }
        if let Some(id) = last {
            let _ = s.playlists.set_active(id);
        }
        // markierter Eintrag (`PlaybackCursor`): nur bei gestoppter Wiedergabe
        if let Some(item) = marked.filter(|_| s.state() == jam_core::PlayerState::Stopped) {
            s.nav.select(item, &s.playlists);
        }
        self.update();
        lists.len()
    }

    /// Dateien abgelegt bei (`x`, `y`): auf der Registerleiste importieren, sonst anhängen.
    pub(super) fn pl_dropped_at(&mut self, paths: Vec<PathBuf>, at: (i32, i32)) -> Reaction {
        if self.form.playlist_tabs_at(at.0, at.1) {
            let n = self.pl_import(&paths);
            return Reaction {
                redraw: n > 0,
                ..Reaction::default()
            };
        }
        jam_render::window::WindowContent::dropped(self, paths)
    }

    // --- Dialog „Umbenennen“ als weiteres Fenster ---

    pub(super) fn plm_specs(&self, env: &PopupEnv) -> Vec<ExtraSpec> {
        let Some(p) = self.plm.rename.as_ref() else {
            return Vec::new();
        };
        let origin = self.main_pos.unwrap_or(env.origin);
        let pos = p
            .pos
            .unwrap_or((origin.0 + NAME_OFFSET.0, origin.1 + NAME_OFFSET.1));
        vec![ExtraSpec {
            key: NAME_KEY,
            title: format!("{} – JAM|Player", tr(p.purpose.texts()[0])),
            size: NAME_SIZE,
            pos: Some(pos),
            generation: p.generation,
            min_size: NAME_SIZE,
            max_size: (Some(NAME_SIZE.0), Some(NAME_SIZE.1)),
            ..ExtraSpec::default()
        }]
    }

    pub(super) fn pl_name_render(&mut self, size: (u32, u32)) -> Option<Surface> {
        self.plm.rename.as_ref()?.render(size)
    }

    pub(super) fn pl_name_pointer(&mut self, event: PointerEvent) -> Reaction {
        let Some(p) = self.plm.rename.as_mut() else {
            return Reaction::default();
        };
        let a = p.pointer(event, NAME_SIZE);
        self.pl_name_action(a)
    }

    pub(super) fn pl_name_key(&mut self, k: Option<Key>, text: Option<&str>) -> Reaction {
        let m = self.modifiers;
        let Some(p) = self.plm.rename.as_mut() else {
            return Reaction::default();
        };
        let a = p.key(k, text, m);
        self.pl_name_action(a)
    }

    pub(super) fn pl_name_moved(&mut self, pos: (i32, i32)) {
        if let Some(p) = self.plm.rename.as_mut() {
            p.pos = Some(pos);
        }
    }

    pub(super) fn pl_name_open_now(&self) -> bool {
        self.plm.rename.is_some()
    }

    pub(super) fn pl_name_close(&mut self) -> Reaction {
        Reaction {
            redraw: self.plm.rename.take().is_some(),
            ..Reaction::default()
        }
    }

    /// Bedienung des Dialogs (auch für Tests).
    pub fn pl_name_action(&mut self, a: Action) -> Reaction {
        match a {
            Action::None => Reaction::default(),
            Action::Redraw => Reaction {
                redraw: true,
                ..Reaction::default()
            },
            Action::Drag => Reaction {
                start_drag: true,
                ..Reaction::default()
            },
            Action::Close => self.pl_name_close(),
            Action::Rename(name) => {
                let pane = self.plm.rename.take();
                match pane.map(|p| (p.purpose, PlaylistId(p.playlist))) {
                    Some((Purpose::Rename, id)) => {
                        self.pl_rename(id, &name);
                    }
                    // Y1: Adresse als Radio-Eintrag anhängen und abspielen
                    Some((Purpose::Address, _)) => {
                        // letzte Adressen (Y2, Antwort 279)
                        self.settings.remember_url(&name);
                        self.save_settings();
                        self.open_paths(&[PathBuf::from(name)]);
                    }
                    // Scrobbling (Y4): Token, Schlüssel, Secret
                    Some((Purpose::Secret(f), _)) => self.scrob_secret_entered(f, &name),
                    Some((Purpose::Search, _)) => {
                        self.search_all(&name);
                    }
                    None => {}
                }
                Reaction {
                    redraw: true,
                    ..Reaction::default()
                }
            }
        }
    }

    /// Dialog offen (für Tests).
    #[cfg(test)]
    pub fn pl_name_pane(&mut self) -> Option<&mut NamePane> {
        self.plm.rename.as_mut()
    }
}

/// Dateiname ohne Endung (Name einer importierten Playlist); bei Ordnern der Ordnername.
fn stem(p: &Path) -> String {
    let s = if p.is_dir() {
        p.file_name()
    } else {
        p.file_stem()
    };
    s.map(|s| s.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| tr("pl.new_name").to_owned())
}

/// Playlist-Name als Dateiname (ohne `/` und Steuerzeichen).
fn file_safe(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| if c == '/' || c.is_control() { '_' } else { c })
        .collect();
    let s = s.trim().trim_start_matches('.').to_owned();
    if s.is_empty() {
        "Playlist".to_owned()
    } else {
        s
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use jam_audio::Player;
    use jam_core::{AudioSpec, PlayerState};
    use jam_render::window::{KeyModifiers, PointerButton, PointerEvent, WindowContent};
    use jam_session::Session;

    use super::super::tests_support::wav;
    use super::super::{load_skin, MAIN_FORM};
    use super::*;
    use crate::msgwin::MsgAction;
    use crate::namewin::Action;
    use crate::testskin;

    /// Fenster (Testskin mit Playlist-Registerkarten) mit Sitzung: Playlist „Default“ mit
    /// drei WAV-Dateien „Ä 1“ … in `lieder mit Leerzeichen`.
    fn window(tag: &str) -> (FormWindow, PathBuf) {
        let dir = std::env::temp_dir().join(format!("jam-x2-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let music = dir.join("lieder mit Leerzeichen");
        std::fs::create_dir_all(&music).unwrap();
        let (player, pipe) = Player::offline(AudioSpec::new(8000, 1));
        std::mem::forget(pipe);
        player.set_volume(0.0);
        let mut session = Session::new(player, 1);
        let id = session.playlists.create("Default");
        let files: Vec<_> = (1..=3)
            .map(|n| {
                let p = music.join(format!("Ä {n}.wav"));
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

    fn names(win: &mut FormWindow) -> Vec<String> {
        win.session()
            .unwrap()
            .playlists
            .all()
            .iter()
            .map(|p| p.name.clone())
            .collect()
    }

    fn ids(items: &[MenuItem]) -> Vec<String> {
        items
            .iter()
            .filter(|i| !i.separator)
            .map(|i| i.id.clone())
            .collect()
    }

    /// Kartenmenü und Playlist-Liste: Verwaltung mit Tastenkürzeln; die letzte Playlist
    /// wird geleert statt gelöscht.
    #[test]
    fn menus_offer_management() {
        let (mut win, dir) = window("menus");
        let m = win.tab_menu(0);
        assert_eq!(
            &ids(&m)[..6],
            [
                "plm.new",
                "plm.rename:0",
                "plm.delete:0",
                "plm.export:0",
                "plm.import",
                "smart.edit:0"
            ]
        );
        assert_eq!(m[0].shortcut.as_deref(), Some("Strg+N"));
        assert_eq!(m[1].shortcut.as_deref(), Some("F2"));
        assert_eq!(m[2].text, "Leeren", "letzte Playlist");
        assert!(m[2].enabled, "hat Einträge");
        let l = win.playlist_list_menu();
        let l = ids(&l);
        assert!(l.contains(&"plm.rename:0".to_owned()), "{l:?}");
        assert!(l.contains(&"plm.import".to_owned()));
        // zweite Playlist: „Löschen“
        win.run_menu_command("plm.new");
        assert_eq!(names(&mut win), ["Default", "Neue Playlist"]);
        assert_eq!(win.state().playlist_tab, 1, "neue gezeigt");
        assert_eq!(win.tab_menu(0)[2].text, "Löschen");
        win.key_action("playlist_new");
        assert_eq!(
            names(&mut win),
            ["Default", "Neue Playlist", "Neue Playlist (2)"]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Umbenennen über den Dialog (F2), leerer Name abgelehnt; Löschen mit Nachfrage;
    /// laufende Playlist: Wiedergabe stoppt; letzte Playlist: geleert.
    #[test]
    fn rename_and_delete() {
        let (mut win, dir) = window("del");
        win.key_action("playlist_rename");
        let m = KeyModifiers::default();
        let p = win.pl_name_pane().unwrap();
        p.key(None, Some("Grüße aus Köln"), m);
        let a = p.key(Some(Key::Enter), None, m);
        assert_eq!(a, Action::Rename("Grüße aus Köln".into()));
        win.pl_name_action(a);
        assert!(win.pl_name_pane().is_none());
        assert_eq!(names(&mut win), ["Grüße aus Köln"]);
        assert_eq!(win.state().playlist_tabs, ["Grüße aus Köln"]);
        // leere Playlist ohne Nachfrage löschen
        win.run_menu_command("plm.new");
        win.run_menu_command("plm.delete:1");
        assert_eq!(names(&mut win), ["Grüße aus Köln"]);
        // laufende Playlist mit Einträgen: Nachfrage, dann gestoppt und weg
        win.run_menu_command("plm.new");
        win.show_playlist(0);
        win.commands().push(super::super::Command::PlayEntry(1));
        let mut r = Reaction::default();
        win.run_commands(&mut r);
        for _ in 0..100 {
            win.tick();
            if win.session().unwrap().state() == PlayerState::Playing {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert_eq!(win.session().unwrap().state(), PlayerState::Playing);
        win.run_menu_command("plm.delete:0");
        // Nachfrage im Meldungsfenster (X3, Antwort 240)
        win.pl_asking().expect("Nachfrage");
        assert_eq!(names(&mut win).len(), 2, "noch nicht gelöscht");
        let (_, pane) = win.sched.msg.as_ref().unwrap();
        assert_eq!(pane.title, "Playlist löschen");
        assert!(pane.text.contains("3 Einträgen"), "{}", pane.text);
        assert_eq!(pane.buttons[0].1, "Löschen");
        // „Abbrechen“ lässt sie stehen
        win.msg_action(MsgAction::Button("no".into()));
        assert_eq!(names(&mut win).len(), 2);
        assert!(win.pl_asking().is_none());
        win.run_menu_command("plm.delete:0");
        win.msg_action(MsgAction::Button("yes".into()));
        assert_eq!(names(&mut win), ["Neue Playlist"]);
        for _ in 0..100 {
            win.tick();
            if win.session().unwrap().state() == PlayerState::Stopped {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let s = win.session().unwrap();
        assert_eq!(s.state(), PlayerState::Stopped);
        assert_eq!(s.nav.current(), None);
        // letzte Playlist: bleibt, wird geleert
        win.add_paths(&[dir.join("lieder mit Leerzeichen")]);
        win.key_action("playlist_delete");
        win.pl_asking().expect("Nachfrage");
        assert_eq!(win.sched.msg.as_ref().unwrap().1.title, "Playlist leeren");
        // Eingabe wählt „Leeren“
        let a =
            win.sched
                .msg
                .as_mut()
                .unwrap()
                .1
                .key(Some(Key::Enter), None, KeyModifiers::default());
        win.msg_action(a);
        assert_eq!(names(&mut win), ["Neue Playlist"]);
        assert!(win.session().unwrap().playlists.all()[0].is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Registerkarte ziehen: Reihenfolge ändert sich und steht so in der Sitzung.
    #[test]
    fn drag_tab_reorders_and_session_keeps_it() {
        let (mut win, dir) = window("drag");
        win.run_menu_command("plm.new");
        let second = win.session().unwrap().playlists.all()[1].id;
        win.pl_rename(second, "Zwei");
        let (x, y, _, h) = testskin::PL_TABS;
        let cy = y + h / 2;
        let (c0, c1) = (x + testskin::PL_TAB_W / 2, x + testskin::PL_TAB_W * 3 / 2);
        win.pointer(PointerEvent::Moved(c1, cy));
        win.pointer(PointerEvent::Pressed(c1, cy, PointerButton::Left));
        win.pointer(PointerEvent::Moved(c0, cy));
        win.pointer(PointerEvent::Released(c0, cy, PointerButton::Left));
        win.tick();
        assert_eq!(names(&mut win), ["Zwei", "Default"]);
        assert_eq!(win.state().playlist_tabs, ["Zwei", "Default"]);
        let json = win.session().unwrap().snapshot().to_json();
        assert!(
            json.find("\"Zwei\"").unwrap() < json.find("\"Default\"").unwrap(),
            "{json}"
        );
        // Loslassen auf derselben Karte: nur wählen
        win.pointer(PointerEvent::Pressed(c1, cy, PointerButton::Left));
        win.pointer(PointerEvent::Released(c1, cy, PointerButton::Left));
        win.tick();
        assert_eq!(names(&mut win), ["Zwei", "Default"]);
        assert_eq!(win.state().playlist_tab, 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// X6 (`playlist-aimppl.md` v0.1): `.aimppl4` (UTF-16 LE mit BOM, CRLF) per Ablegen auf der
    /// Registerleiste: Name aus `Name=`, Pfade `Z:\` → `/`, anderes Laufwerk nicht verfügbar mit
    /// den Angaben aus der Datei, `PlaybackCursor` als aktueller Titel (gestoppt).
    #[test]
    fn import_aimppl4() {
        let (mut win, dir) = window("aimppl");
        let music = dir.join("lieder mit Leerzeichen");
        let z =
            |n: u32| format!("Z:{}", music.join(format!("Ä {n}.wav")).display()).replace('/', "\\");
        let text = [
            "#-----SUMMARY-----#".to_string(),
            "Name=Aus der Referenz".into(),
            "PlaybackCursor=1".into(),
            String::new(),
            "#-----CONTENT-----#".into(),
            format!("-{}", music.display()),
            format!("{}|Eins|||||||||||||1000|", z(1)),
            format!("{}|Zwei|||||||||||||1000|", z(2)),
            "D:\\Weg\\fehlt.wav|Fehlt|Jemand|Platte||Rock|1999|4||||0|0|0|0|0|0|1|2||||0||||"
                .into(),
        ]
        .join("\r\n");
        let mut bytes = vec![0xFF, 0xFE];
        for u in text.encode_utf16() {
            bytes.extend_from_slice(&u.to_le_bytes());
        }
        let file = dir.join("Default.aimppl4");
        std::fs::write(&file, bytes).unwrap();
        let (x0, y0, w, h) = testskin::PL_TABS;
        let r = win.dropped_at(vec![file], (x0 + w - 3, y0 + h / 2));
        assert!(r.redraw);
        assert_eq!(names(&mut win), ["Default", "Aus der Referenz"]);
        let st = win.state();
        assert_eq!(st.playlist_tab, 1);
        assert_eq!(st.playlist.len(), 3);
        assert_eq!(st.playlist_current, Some(1), "PlaybackCursor");
        assert_eq!(st.playlist[0].path, music.join("Ä 1.wav"));
        assert!(!st.playlist[0].missing);
        let gone = &st.playlist[2];
        assert!(gone.missing);
        assert_eq!(gone.path, PathBuf::from("/Weg/fehlt.wav"));
        assert_eq!(gone.title.as_deref(), Some("Fehlt"));
        assert_eq!(gone.artist.as_deref(), Some("Jemand"));
        assert_eq!(gone.album.as_deref(), Some("Platte"));
        assert_eq!(gone.track_number, Some(4));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// X6 (Rückfrage 248/269): Hinweise im eigenen Meldungsfenster statt `zenity` – Fehler beim
    /// Import, „Über JamPlayer“ (Höhe nach dem Text); „OK“ schließt; eine offene Nachfrage
    /// (Löschen) wird nicht ersetzt.
    #[test]
    fn notices_use_own_message_window() {
        let (mut win, dir) = window("notice");
        assert_eq!(win.pl_import(&[dir.join("gibt es nicht.m3u")]), 0);
        assert_eq!(win.msg_purpose(), Some(MsgPurpose::Notice));
        let size = win.sched.msg.as_ref().unwrap().1.size();
        assert_eq!(size, crate::msgwin::MSG_SIZE);
        assert!(win.msg_render(size).is_some());
        win.msg_action(MsgAction::Button("ok".into()));
        assert_eq!(win.msg_purpose(), None);
        // „Über“: längerer Text → höheres Fenster
        win.run_menu_command("about");
        assert_eq!(win.msg_purpose(), Some(MsgPurpose::Notice));
        let size = win.sched.msg.as_ref().unwrap().1.size();
        assert!(size.1 > crate::msgwin::MSG_SIZE.1, "{size:?}");
        assert!(win.msg_render(size).is_some());
        win.msg_action(MsgAction::Close);
        // Nachfrage bleibt vor einem Hinweis
        let music = dir.join("lieder mit Leerzeichen");
        assert_eq!(win.pl_import(&[music]), 1);
        let k = win.session().unwrap().playlists.all().len() - 1;
        let id = win.session().unwrap().playlists.all()[k].id;
        assert!(win.pl_delete_request(k));
        assert_eq!(win.msg_purpose(), Some(MsgPurpose::Delete(id)));
        assert_eq!(win.pl_import(&[dir.join("fehlt.pls")]), 0);
        assert_eq!(win.msg_purpose(), Some(MsgPurpose::Delete(id)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Export (M3U8 mit Tags aus den Dateien, XSPF) und Import als neue Playlists, auch per
    /// Ablegen auf der Registerleiste; fehlende Dateien bleiben.
    #[test]
    fn export_and_import() {
        let (mut win, dir) = window("io");
        let id = win.session().unwrap().playlists.all()[0].id;
        let out = win.pl_export(id, &dir.join("Ausgabe Ä")).unwrap();
        assert_eq!(out, dir.join("Ausgabe Ä.m3u8"), "Vorgabe M3U8");
        let text = std::fs::read_to_string(&out).unwrap();
        assert!(text.starts_with("#EXTM3U\n"), "{text}");
        assert!(
            text.contains("#EXTINF:1,Lied 1\nlieder mit Leerzeichen/Ä 1.wav\n"),
            "{text}"
        );
        let xspf = win.pl_export(id, &dir.join("liste.xspf")).unwrap();
        let x = std::fs::read_to_string(&xspf).unwrap();
        assert!(x.contains("%C3%84%201.wav</location>"), "{x}");
        assert!(x.contains("<duration>1000</duration>"), "{x}");
        assert!(win.pl_export(id, &dir.join("x.cue")).is_err());
        // eine Datei fehlt danach: bleibt als Eintrag
        std::fs::remove_file(dir.join("lieder mit Leerzeichen/Ä 3.wav")).unwrap();
        assert_eq!(win.pl_import(std::slice::from_ref(&out)), 1);
        assert_eq!(names(&mut win), ["Default", "Ausgabe Ä"]);
        assert_eq!(win.state().playlist_tab, 1);
        let s = win.session().unwrap();
        let a: Vec<_> = s.playlists.all()[0]
            .entries()
            .iter()
            .map(|e| e.location.clone())
            .collect();
        let b: Vec<_> = s.playlists.all()[1]
            .entries()
            .iter()
            .map(|e| e.location.clone())
            .collect();
        assert_eq!(a, b);
        assert_eq!(
            s.playlists.all()[1].entries()[2].title.as_deref(),
            Some("Lied 3"),
            "Titel aus #EXTINF für die fehlende Datei"
        );
        // Ablegen auf der Registerleiste: neue Playlist; anderswo: anhängen
        let (x0, y0, w, h) = testskin::PL_TABS;
        let r = win.dropped_at(vec![xspf.clone()], (x0 + w - 3, y0 + h / 2));
        assert!(r.redraw);
        assert_eq!(names(&mut win), ["Default", "Ausgabe Ä", "liste"]);
        let before = win.session().unwrap().playlists.all()[2].len();
        win.dropped_at(vec![dir.join("lieder mit Leerzeichen/Ä 1.wav")], (50, 150));
        assert_eq!(names(&mut win).len(), 3);
        assert_eq!(
            win.session().unwrap().playlists.all()[2].len(),
            before + 1,
            "angehängt"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unique_names_and_file_names() {
        let taken = vec!["A".to_owned(), "A (2)".to_owned()];
        assert_eq!(unique_name("A", &taken), "A (3)");
        assert_eq!(unique_name("B", &taken), "B");
        assert_eq!(file_safe("AC/DC: ../x"), "AC_DC: .._x");
        assert_eq!(file_safe(" .. "), "Playlist");
    }

    /// Y2: „Sender speichern“ legt die Playlist „Radio“ an bzw. hängt an (ohne Doppelte);
    /// Radio-Einträge zeigen keine Dauer und bilden in der Liste die Gruppe „Radio“.
    #[test]
    fn save_stations_to_radio_playlist() {
        let (mut win, dir) = window("radio");
        let s = win.session().unwrap();
        let id = s.playlists.all()[0].id;
        let mut a = jam_playlist::Entry::url("http://127.0.0.1:9/a");
        a.title = Some("Sender A".into());
        let b = jam_playlist::Entry::url("http://127.0.0.1:9/b");
        s.playlists
            .get_mut(id)
            .unwrap()
            .add([a.clone(), b.clone()])
            .unwrap();
        win.update();
        let st = win.state();
        assert!(st.playlist[3].stream && st.playlist[3].duration_ms == 0);
        assert_eq!(st.playlist[3].title.as_deref(), Some("Sender A"));
        assert_eq!(
            st.playlist[4].title.as_deref(),
            Some("http://127.0.0.1:9/b")
        );
        let menu = win.playlist_menu();
        assert!(menu.iter().any(|i| i.id == "radio.save"));
        assert_eq!(win.save_stations(vec![a.clone()]), 1);
        assert_eq!(names(&mut win), ["Default", "Radio"]);
        // schon enthalten: nichts doppelt; neue werden angehängt
        assert_eq!(win.save_stations(vec![a, b]), 1);
        let s = win.session().unwrap();
        let radio = &s.playlists.all()[1];
        assert_eq!(radio.len(), 2);
        assert_eq!(radio.entries()[0].title.as_deref(), Some("Sender A"));
        // die gezeigte Playlist bleibt
        assert_eq!(win.state().playlist_tab, 0);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
