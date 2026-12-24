//! Podcasts im Hauptfenster (Y5, JamPlayer-Festlegung; Rückfragen 313 ff.).
//!
//! Die Abos ([`Library`]) liegen in der gemeinsamen Datenbank (H5d; bisher
//! `$XDG_DATA_HOME/jamplayer/podcasts.json`, beim ersten Start übernommen), geladene Folgen
//! unter `$XDG_DATA_HOME/jamplayer/podcasts/<Abo>/`. Abrufe und Downloads laufen in eigenen
//! Threads, der Takt holt die Ergebnisse. Aktualisiert wird beim Start (wenn es Abos gibt)
//! und danach alle N Stunden (Einstellungen, Seite „Podcasts“).
//!
//! Abspielen hängt die Folge an die Playlist „Podcasts“ (bei Bedarf angelegt; eine schon
//! vorhandene Zeile wird wiederverwendet) und startet sie – geladen von der Platte, sonst
//! gestreamt (spulbar über Range-Anfragen). Eine gemerkte Position wird angesprungen. Der
//! Takt merkt die Position der laufenden Folge (gespeichert alle 10 s, bei Pause, Wechsel
//! und Programmende); ab 95 % gilt die Folge als gehört.
//!
//! **Playlist „Podcasts“ (F6c, Wunsch des Projektinhabers):** enthält je Abo (Reihenfolge der
//! Abos) dessen **ungehörte** Folgen in Feed-Reihenfolge. Album = Titel des Podcasts (die
//! Playlist gruppiert nach Album), Interpret = Autor des Feeds (sonst der Titel). Gehörte
//! Folgen verlassen die Playlist, die laufende erst nach dem Wechsel [UNBESTÄTIGT, Rückfrage
//! 424]. Nach jedem Abruf, Download und jeder Statusänderung wird abgeglichen; Einträge, die
//! keine Folge sind (selbst hinzugefügt), bleiben am Ende. Die Playlist „Radio“ bleibt
//! unberührt.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use jam_core::PlayerState;
use jam_desktop::chooser::{self, Choice, ChooseKind};
use jam_net::podcast::search::{self, ItunesSearch, PodcastSource, SearchHit};
use jam_net::podcast::{self, Fetched, Library, Status};
use jam_net::Client;
use jam_render::window::{ExtraSpec, Key, PointerEvent, PopupEnv, Reaction};
use jam_render::Surface;

use super::FormWindow;
use crate::i18n::{tr, trf};
use crate::pcsearch::{self, SearchPane, PCS_KEY, PCS_OFFSET, PCS_SIZE};
use crate::pcwin::{Action, PcPane, PC_KEY, PC_OFFSET, PC_SIZE};
use crate::rbrowser;

/// Name der Playlist für Folgen.
pub const PODCAST_PLAYLIST: &str = "Podcasts";
/// Abstand der Speicherungen der Position während der Wiedergabe.
const SAVE_EVERY: Duration = Duration::from_secs(10);
/// Positionen darunter zählen nicht (Anfang bzw. vor dem Ansprung einer gemerkten Stelle).
const MIN_POSITION_MS: u64 = 2000;

/// Antwort eines Hintergrund-Threads.
enum Msg {
    Fetched(String, Result<Fetched, String>),
    Progress(String, String, u64, Option<u64>),
    Downloaded(String, String, Result<String, String>),
    Image(String, Option<PathBuf>),
    Opml(bool, Choice),
    /// Ergebnis der Podcast-Suche (F6c)
    Search(Result<Vec<SearchHit>, String>),
}

/// Zustand der Podcasts.
#[derive(Default)]
pub struct PcState {
    pub lib: Option<Library>,
    /// Datenordner (Tests); sonst `$XDG_DATA_HOME/jamplayer`
    pub dir: Option<PathBuf>,
    /// H5d: Datenbank (neben der Sitzung); `None` = Standardort
    pub db: Option<PathBuf>,
    pub pane: Option<PcPane>,
    chan: Option<(Sender<Msg>, Receiver<Msg>)>,
    /// Abos im Abruf (Adressen)
    refreshing: HashSet<String>,
    /// laufende Downloads mit Abbruchschalter
    downloads: HashMap<(String, String), Arc<AtomicBool>>,
    /// letzter Abruf aller Abos
    last_refresh: Option<Instant>,
    /// laufende Folge (Abo, Kennung) und letzte Speicherung
    playing: Option<(String, String)>,
    saved_at: Option<Instant>,
    dirty: bool,
    images: HashSet<String>,
    chooser: bool,
    /// Playlist „Podcasts“ abgleichen (F6c); `synced` = schon einmal abgeglichen
    pl_dirty: bool,
    pl_synced: bool,
    /// Dialog „Podcast suchen“ (F6c)
    pub search: Option<SearchPane>,
    /// Suchquelle (austauschbar; Vorgabe iTunes Search API)
    pub source: Option<Arc<dyn PodcastSource>>,
}

impl PcState {
    fn sender(&mut self) -> Sender<Msg> {
        self.chan.get_or_insert_with(channel).0.clone()
    }
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// Sieht eine abgelegte Adresse nach einem Feed aus (statt nach einer Audiodatei bzw. einem
/// Sender)? Endung `.rss`, `.xml`, `.atom`, `.rdf` oder „feed“/„rss“/„podcast“ im Pfad.
pub fn looks_like_feed(url: &str) -> bool {
    let l = url.trim().to_ascii_lowercase();
    if !(l.starts_with("http://") || l.starts_with("https://")) {
        return false;
    }
    let path = l.split(['?', '#']).next().unwrap_or("");
    let path = path.splitn(4, '/').nth(3).unwrap_or("");
    let ext = path
        .rsplit('/')
        .next()
        .unwrap_or("")
        .rsplit_once('.')
        .map(|(_, e)| e);
    if matches!(ext, Some("rss" | "xml" | "atom" | "rdf")) {
        return true;
    }
    if matches!(
        ext,
        Some("mp3" | "m4a" | "aac" | "ogg" | "opus" | "flac" | "wav" | "m3u" | "m3u8" | "pls")
    ) {
        return false;
    }
    path.contains("feed") || path.contains("rss") || path.contains("podcast")
}

impl FormWindow {
    /// Bibliothek laden (einmal; beim Setzen der Einstellungen).
    pub(super) fn pc_init(&mut self) {
        if self.pc.lib.is_some() {
            return;
        }
        let data = podcast::data_dir();
        let lib = match (self.pc.dir.clone(), self.pc.db.clone()) {
            (Some(d), _) => Library::load(Some(d)),
            // Unit-Tests lesen nie die Abos des Nutzers
            (None, _) if cfg!(test) => Library {
                root: std::env::temp_dir().join("jamplayer-test-podcasts"),
                ..Library::default()
            },
            // H5d: Datenbank neben der Sitzung, Folgen und alte Datei am bisherigen Ort
            (None, Some(db)) => Library::open(
                Some(db),
                data.as_ref()
                    .map(|d| d.join(podcast::STORE_FILE))
                    .as_deref(),
                data.map(|d| d.join(podcast::DIR_NAME))
                    .unwrap_or_else(|| std::env::temp_dir().join("jamplayer-podcasts")),
            ),
            (None, None) => Library::load(None),
        };
        self.pc.lib = Some(lib);
    }

    fn pc_lib(&mut self) -> &mut Library {
        self.pc_init();
        self.pc.lib.as_mut().expect("geladen")
    }

    fn pc_save(&mut self) {
        if let Some(l) = &self.pc.lib {
            if let Err(e) = l.save() {
                eprintln!("Podcasts: nicht gespeichert: {e}");
            }
        }
        self.pc.dirty = false;
        self.pc.saved_at = Some(Instant::now());
        self.pc.pl_dirty = true;
    }

    /// Eintrag der Playlist „Podcasts“ für Folge `guid` des Abos `k`.
    fn pc_entry(lib: &Library, k: usize, e: &podcast::Episode) -> jam_playlist::Entry {
        let s = &lib.subs[k];
        let loc = match lib.file_of(k, &e.guid) {
            Some(f) => jam_playlist::Location::File(f),
            None => jam_playlist::Location::Url(e.url.clone()),
        };
        let author = s.author.trim();
        jam_playlist::Entry {
            location: Some(loc),
            title: Some(e.title.clone()),
            artist: Some(if author.is_empty() { s.name() } else { author }.to_owned()),
            album: Some(s.name().to_owned()),
            duration: e.duration_secs.map(|d| Duration::from_secs(u64::from(d))),
            ..Default::default()
        }
    }

    /// Playlist „Podcasts“ mit den ungehörten Folgen abgleichen (F6c); `true` bei Änderung.
    /// Angelegt wird sie nur, wenn es ungehörte Folgen gibt.
    pub fn pc_sync_playlist(&mut self) -> bool {
        self.pc_init();
        let Some(lib) = self.pc.lib.as_ref() else {
            return false;
        };
        let Some(live) = self.live.as_mut() else {
            return false;
        };
        self.pc.pl_dirty = false;
        self.pc.pl_synced = true;
        let mut wanted: Vec<jam_playlist::Entry> = Vec::new();
        for (k, s) in lib.subs.iter().enumerate() {
            for e in s.episodes.iter().filter(|e| e.status != Status::Played) {
                wanted.push(Self::pc_entry(lib, k, e));
            }
        }
        let s = &mut live.session;
        let existing = s
            .playlists
            .all()
            .iter()
            .find(|p| p.name == PODCAST_PLAYLIST && p.smart.is_none())
            .map(|p| p.id);
        let id = match existing {
            Some(id) => id,
            None if wanted.is_empty() => return false,
            None => s.playlists.create(PODCAST_PLAYLIST),
        };
        let playing = s
            .now_playing()
            .map(|(i, _)| *i)
            .filter(|i| i.playlist == id)
            .map(|i| i.entry);
        let Ok(list) = s.playlists.get_mut(id) else {
            return false;
        };
        // vorhandene Zeilen: Kennung je Folge (Datei bzw. Adresse) behalten
        let mut rest: Vec<jam_playlist::Entry> = Vec::new();
        for old in list.entries() {
            let path = match &old.location {
                Some(jam_playlist::Location::File(p)) => p.clone(),
                Some(jam_playlist::Location::Url(u)) => PathBuf::from(u),
                None => continue,
            };
            match lib.locate(&path) {
                Some((k, g)) => {
                    let Some(e) = lib.subs[k].episodes.iter().find(|e| e.guid == g) else {
                        continue;
                    };
                    let want = Self::pc_entry(lib, k, e);
                    let alt = jam_playlist::Location::Url(e.url.clone());
                    if let Some(w) = wanted.iter_mut().find(|w| {
                        w.id.0 == 0
                            && (w.location == want.location || w.location.as_ref() == Some(&alt))
                    }) {
                        w.id = old.id;
                    }
                }
                None => rest.push(old.clone()),
            }
        }
        wanted.extend(rest);
        let changed = list.replace_keeping(wanted, playing);
        if changed {
            s.refresh();
            self.update();
        }
        changed
    }

    /// Fenster nachführen (Kopie der Abos).
    fn pc_sync_pane(&mut self) {
        let subs = self
            .pc
            .lib
            .as_ref()
            .map(|l| l.subs.clone())
            .unwrap_or_default();
        let n = self.pc.refreshing.len();
        if let Some(p) = self.pc.pane.as_mut() {
            p.set_subs(subs);
            p.refreshing = n;
        }
    }

    /// Fenster öffnen (bzw. offen lassen); `true` = neu gezeichnet.
    pub fn pc_open(&mut self) -> bool {
        if self.pc.pane.is_some() {
            return false;
        }
        let subs = self.pc_lib().subs.clone();
        let mut pane = PcPane::open(self.form.menu_look(), subs);
        pane.refreshing = self.pc.refreshing.len();
        self.pc.pane = Some(pane);
        true
    }

    /// Dialog „Podcast suchen und abonnieren“ (F6c; die Feed-Adresse lässt sich darin auch
    /// von Hand eingeben).
    pub fn pc_subscribe_dialog(&mut self) -> bool {
        if self.pc.search.is_some() {
            return false;
        }
        let country = match self.settings.podcasts.search_country.trim() {
            "" => search::country_from_env(),
            c => c.to_owned(),
        };
        let name = self.pc_source().name().to_owned();
        self.pc.search = Some(SearchPane::open(self.form.menu_look(), &country, &name));
        true
    }

    /// Suchquelle (Vorgabe: iTunes Search API).
    fn pc_source(&mut self) -> Arc<dyn PodcastSource> {
        self.pc
            .source
            .get_or_insert_with(|| Arc::new(ItunesSearch::new(Client::new())))
            .clone()
    }

    /// Suche im Hintergrund starten; das Land wird gemerkt.
    fn pc_search(&mut self, term: String, country: String) {
        if self.settings.podcasts.search_country != country {
            self.settings.podcasts.search_country = country.clone();
            self.save_settings();
        }
        let src = self.pc_source();
        let tx = self.pc.sender();
        if super::debug_enabled() {
            eprintln!("Podcasts: suche „{term}“ ({country}) über {}", src.name());
        }
        std::thread::spawn(move || {
            let r = src.search(&term, pcsearch::SEARCH_LIMIT, &country);
            let _ = tx.send(Msg::Search(r));
        });
    }

    /// Bedienung des Suchdialogs.
    pub fn pcs_action(&mut self, a: pcsearch::Action) -> Reaction {
        let redraw = |on: bool| Reaction {
            redraw: on,
            ..Reaction::default()
        };
        match a {
            pcsearch::Action::None => Reaction::default(),
            pcsearch::Action::Redraw => redraw(true),
            pcsearch::Action::Drag => Reaction {
                start_drag: true,
                ..Reaction::default()
            },
            pcsearch::Action::Close => redraw(self.pc.search.take().is_some()),
            pcsearch::Action::Search(t, c) => {
                self.pc_search(t, c);
                redraw(true)
            }
            pcsearch::Action::Subscribe(u) => {
                let added = self.pc_subscribe(&u);
                if let Some(p) = self.pc.search.as_mut() {
                    let key = if added {
                        "pcs.subscribed"
                    } else {
                        "pc.already"
                    };
                    p.set_note(tr(key).to_owned(), false);
                }
                redraw(true)
            }
            pcsearch::Action::OpenPage(u) => {
                super::menus::open_url(&u);
                Reaction::default()
            }
        }
    }

    /// Bilder der Treffer anfordern.
    fn pcs_request_images(&mut self) -> bool {
        let Some(p) = self.pc.search.as_mut() else {
            return false;
        };
        let want: Vec<String> = p
            .hits
            .iter()
            .map(|h| h.artwork.clone())
            .filter(|i| !i.is_empty() && !p.images.contains_key(i))
            .collect();
        let mut changed = false;
        for url in want {
            if self.pc.images.contains(&url) {
                continue;
            }
            if let Some(img) = rbrowser::logo(&url) {
                p.images.insert(url, Some(img));
                p.generation += 1;
                changed = true;
                continue;
            }
            let Some(cache) = rbrowser::cache() else {
                p.images.insert(url, None);
                continue;
            };
            self.pc.images.insert(url.clone());
            let tx = self.pc.chan.get_or_insert_with(channel).0.clone();
            std::thread::spawn(move || {
                let f = cache.fetch(&Client::new(), &url).ok();
                let _ = tx.send(Msg::Image(url, f));
            });
        }
        changed
    }

    pub(super) fn pcs_specs(&self, env: &PopupEnv) -> Vec<ExtraSpec> {
        let origin = self.main_pos.unwrap_or(env.origin);
        let Some(p) = self.pc.search.as_ref() else {
            return Vec::new();
        };
        vec![ExtraSpec {
            key: PCS_KEY,
            title: format!("{} – JamPlayer", tr("pcs.title")),
            size: PCS_SIZE,
            pos: Some(
                p.pos
                    .unwrap_or((origin.0 + PCS_OFFSET.0, origin.1 + PCS_OFFSET.1)),
            ),
            generation: p.generation,
            min_size: PCS_SIZE,
            max_size: (Some(PCS_SIZE.0), Some(PCS_SIZE.1)),
            ..ExtraSpec::default()
        }]
    }

    pub(super) fn pcs_render(&mut self, size: (u32, u32)) -> Option<Surface> {
        self.pc.search.as_ref()?.render(size)
    }

    pub(super) fn pcs_pointer(&mut self, event: PointerEvent) -> Reaction {
        let Some(p) = self.pc.search.as_mut() else {
            return Reaction::default();
        };
        let a = p.pointer(event, PCS_SIZE);
        self.pcs_action(a)
    }

    pub(super) fn pcs_key(&mut self, k: Option<Key>, text: Option<&str>) -> Reaction {
        let m = self.modifiers;
        let Some(p) = self.pc.search.as_mut() else {
            return Reaction::default();
        };
        let a = p.key(k, text, m);
        self.pcs_action(a)
    }

    pub(super) fn pcs_moved(&mut self, pos: (i32, i32)) {
        if let Some(p) = self.pc.search.as_mut() {
            p.pos = Some(pos);
        }
    }

    pub(super) fn pcs_close(&mut self) -> Reaction {
        self.pcs_action(pcsearch::Action::Close)
    }

    /// Feed abonnieren und gleich abrufen; `false`, wenn schon abonniert.
    pub fn pc_subscribe(&mut self, url: &str) -> bool {
        let url = url.trim().to_owned();
        let added = self.pc_lib().subscribe(&url, "");
        if added {
            self.pc_save();
            if super::debug_enabled() {
                eprintln!("Podcasts: abonniert {url}");
            }
        }
        self.pc_open();
        if let Some(p) = self.pc.pane.as_mut() {
            p.selected_sub = Some(url.clone());
            p.selected_ep = None;
            if !added {
                p.note = Some((tr("pc.already").to_owned(), false));
            }
        }
        self.pc_fetch(&url);
        self.pc_sync_pane();
        added
    }

    /// Takt nötig?
    pub(super) fn pc_active(&self) -> bool {
        self.pc.pane.is_some()
            || self.pc.search.is_some()
            || !self.pc.refreshing.is_empty()
            || !self.pc.downloads.is_empty()
            || self.pc.playing.is_some()
            || self.pc.chooser
    }

    fn pc_fetch(&mut self, url: &str) {
        if !self.pc.refreshing.insert(url.to_owned()) {
            return;
        }
        let Some(s) = self
            .pc
            .lib
            .as_ref()
            .and_then(|l| l.find(url).map(|k| &l.subs[k]))
        else {
            self.pc.refreshing.remove(url);
            return;
        };
        let (etag, lm) = if s.episodes.is_empty() {
            (String::new(), String::new())
        } else {
            (s.etag.clone(), s.last_modified.clone())
        };
        let tx = self.pc.sender();
        let url = url.to_owned();
        std::thread::spawn(move || {
            let r = podcast::fetch(&Client::new(), &url, &etag, &lm);
            let _ = tx.send(Msg::Fetched(url, r));
        });
    }

    /// Alle Abos abrufen.
    pub fn pc_refresh_all(&mut self) {
        self.pc.last_refresh = Some(Instant::now());
        let urls: Vec<String> = self.pc_lib().subs.iter().map(|s| s.url.clone()).collect();
        if super::debug_enabled() && !urls.is_empty() {
            eprintln!("Podcasts: aktualisiere {} Abos", urls.len());
        }
        for u in urls {
            self.pc_fetch(&u);
        }
        self.pc_sync_pane();
    }

    /// Takt: Antworten, Aktualisieren nach Plan, Position der laufenden Folge.
    pub(super) fn pc_tick(&mut self) -> bool {
        self.pc_init();
        let mut changed = false;
        // Aktualisieren beim Start und alle N Stunden
        let hours = self.settings.podcasts.refresh_hours;
        let has_subs = self.pc.lib.as_ref().is_some_and(|l| !l.subs.is_empty());
        let due = match self.pc.last_refresh {
            None => has_subs && hours > 0,
            Some(t) => hours > 0 && t.elapsed() >= Duration::from_secs(u64::from(hours) * 3600),
        };
        if due {
            self.pc_refresh_all();
            changed = true;
        }
        let mut msgs = Vec::new();
        if let Some((_, rx)) = &self.pc.chan {
            while let Ok(m) = rx.try_recv() {
                msgs.push(m);
            }
        }
        for m in msgs {
            changed |= self.pc_apply(m);
        }
        changed |= self.pc_track();
        if (self.pc.pl_dirty || !self.pc.pl_synced) && self.live.is_some() {
            changed |= self.pc_sync_playlist();
        }
        changed |= self.pcs_request_images();
        changed | self.pc_request_images()
    }

    fn pc_apply(&mut self, m: Msg) -> bool {
        let debug = super::debug_enabled();
        match m {
            Msg::Fetched(url, r) => {
                self.pc.refreshing.remove(&url);
                let t = now();
                let mut auto = None;
                let auto_on = self.settings.podcasts.auto_download;
                let Some(lib) = self.pc.lib.as_mut() else {
                    return false;
                };
                let Some(k) = lib.find(&url) else {
                    return false;
                };
                let s = &mut lib.subs[k];
                match r {
                    Ok(Fetched::NotModified) => {
                        s.checked = t;
                        s.error.clear();
                        if debug {
                            eprintln!("Podcasts: {} unverändert", s.name());
                        }
                    }
                    Ok(Fetched::Feed {
                        feed,
                        etag,
                        last_modified,
                    }) => {
                        let added = s.merge(&feed, t);
                        s.etag = etag;
                        s.last_modified = last_modified;
                        if debug {
                            eprintln!(
                                "Podcasts: {}: {} Folgen, {} neu",
                                s.name(),
                                s.episodes.len(),
                                added.len()
                            );
                        }
                        // neueste Folge automatisch laden, wenn sie neu ist
                        if auto_on {
                            if let Some(e) = s.episodes.first() {
                                if added.contains(&e.guid) && e.file.is_empty() {
                                    auto = Some(e.guid.clone());
                                }
                            }
                        }
                        for e in &s.episodes {
                            if !e.image.is_empty() || !s.image.is_empty() {
                                let img = if e.image.is_empty() {
                                    &s.image
                                } else {
                                    &e.image
                                };
                                rbrowser::register(&e.url, img);
                            }
                        }
                    }
                    Err(e) => {
                        s.checked = t;
                        s.error = e.clone();
                        if debug {
                            eprintln!("Podcasts: Abruf {url} fehlgeschlagen: {e}");
                        }
                    }
                }
                if let Some(g) = auto {
                    self.pc_download(&url, &g);
                }
                if self.pc.refreshing.is_empty() {
                    // gehörte, geladene Folgen aufräumen
                    let days = self.settings.podcasts.delete_after_days;
                    if let Some(lib) = self.pc.lib.as_mut() {
                        for p in lib.cleanup(days, t) {
                            if debug {
                                eprintln!("Podcasts: gelöscht {}", p.display());
                            }
                        }
                    }
                }
                self.pc_save();
                self.pc_sync_pane();
                true
            }
            Msg::Progress(url, guid, n, total) => {
                if let Some(p) = self.pc.pane.as_mut() {
                    p.downloads.insert((url, guid), (n, total));
                    p.generation += 1;
                    return true;
                }
                false
            }
            Msg::Downloaded(url, guid, r) => {
                self.pc.downloads.remove(&(url.clone(), guid.clone()));
                if let Some(p) = self.pc.pane.as_mut() {
                    p.downloads.remove(&(url.clone(), guid.clone()));
                }
                match r {
                    Ok(name) => {
                        if debug {
                            eprintln!("Podcasts: geladen {name}");
                        }
                        if let Some(lib) = self.pc.lib.as_mut() {
                            if let Some(k) = lib.find(&url) {
                                if let Some(e) = lib.subs[k].episode_mut(&guid) {
                                    e.file = name;
                                }
                            }
                        }
                        self.pc_save();
                    }
                    Err(e) if e == "abgebrochen" => {}
                    Err(e) => {
                        if debug {
                            eprintln!("Podcasts: Laden fehlgeschlagen: {e}");
                        }
                        if let Some(p) = self.pc.pane.as_mut() {
                            p.set_note(trf("pc.download.failed", &[("error", &e)]), true);
                        }
                    }
                }
                self.pc_sync_pane();
                true
            }
            Msg::Search(r) => match self.pc.search.as_mut() {
                Some(p) => {
                    p.set_hits(r);
                    true
                }
                None => false,
            },
            Msg::Image(url, file) => {
                let img = file
                    .filter(|f| rbrowser::logo_loaded(&url, f))
                    .and_then(|_| rbrowser::logo(&url));
                if let Some(p) = self.pc.search.as_mut() {
                    if p.hits.iter().any(|h| h.artwork == url) {
                        p.images.insert(url.clone(), img.clone());
                        p.generation += 1;
                    }
                }
                if let Some(p) = self.pc.pane.as_mut() {
                    p.images.insert(url, img);
                    p.generation += 1;
                    return true;
                }
                false
            }
            Msg::Opml(import, c) => {
                self.pc.chooser = false;
                match c {
                    Choice::Chosen(p) if !p.is_empty() => {
                        if import {
                            self.pc_import_opml(&p[0]);
                        } else {
                            self.pc_export_opml(&p[0]);
                        }
                    }
                    Choice::Unavailable(msg) => self.notice(tr("msg.no_chooser"), &msg),
                    _ => {}
                }
                true
            }
        }
    }

    /// OPML-Datei einlesen; neue Abos gleich abrufen.
    pub fn pc_import_opml(&mut self, path: &Path) -> usize {
        let r = std::fs::read(path)
            .map_err(|e| e.to_string())
            .and_then(|b| {
                let before = self.pc_lib().subs.len();
                let n = self.pc_lib().import_opml(&b)?;
                Ok((before, n))
            });
        let n = match r {
            Ok((before, n)) => {
                let urls: Vec<String> = self.pc_lib().subs[before..]
                    .iter()
                    .map(|s| s.url.clone())
                    .collect();
                self.pc_save();
                for u in urls {
                    self.pc_fetch(&u);
                }
                if let Some(p) = self.pc.pane.as_mut() {
                    p.set_note(trf("pc.imported", &[("n", &n.to_string())]), false);
                }
                n
            }
            Err(e) => {
                if let Some(p) = self.pc.pane.as_mut() {
                    p.set_note(trf("pc.import.failed", &[("error", &e)]), true);
                }
                0
            }
        };
        self.pc_sync_pane();
        n
    }

    /// Abos als OPML schreiben.
    pub fn pc_export_opml(&mut self, path: &Path) -> bool {
        let text = self.pc_lib().export_opml();
        let r = std::fs::write(path, text);
        let note = match &r {
            Ok(()) => (
                trf("pc.exported", &[("file", &path.display().to_string())]),
                false,
            ),
            Err(e) => (trf("pc.export.failed", &[("error", &e.to_string())]), true),
        };
        if let Some(p) = self.pc.pane.as_mut() {
            p.set_note(note.0, note.1);
        }
        r.is_ok()
    }

    fn pc_choose(&mut self, import: bool) {
        if self.pc.chooser {
            return;
        }
        self.pc.chooser = true;
        let tx = self.pc.sender();
        let suggested = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default()
            .join("podcasts.opml");
        std::thread::spawn(move || {
            let c = if import {
                chooser::choose(ChooseKind::Files, tr("pc.import"))
            } else {
                chooser::choose_save(tr("pc.export"), &suggested)
            };
            let _ = tx.send(Msg::Opml(import, c));
        });
    }

    /// Folge laden (Hintergrund).
    pub fn pc_download(&mut self, url: &str, guid: &str) {
        let key = (url.to_owned(), guid.to_owned());
        if self.pc.downloads.contains_key(&key) {
            return;
        }
        let lib = self.pc_lib();
        let Some(k) = lib.find(url) else {
            return;
        };
        let Some(dir) = lib.folder(k) else {
            return;
        };
        let Some(e) = lib.subs[k].episodes.iter().find(|e| e.guid == guid) else {
            return;
        };
        let name = e.file_name();
        let src = e.url.clone();
        self.pc_save();
        let cancel = Arc::new(AtomicBool::new(false));
        self.pc.downloads.insert(key.clone(), cancel.clone());
        if let Some(p) = self.pc.pane.as_mut() {
            p.downloads.insert(key.clone(), (0, None));
            p.generation += 1;
        }
        if super::debug_enabled() {
            eprintln!("Podcasts: lade {src}");
        }
        let tx = self.pc.sender();
        std::thread::spawn(move || {
            let mut last = Instant::now() - Duration::from_secs(1);
            let tx2 = tx.clone();
            let (u, g) = key.clone();
            let mut progress = |n: u64, t: Option<u64>| {
                if last.elapsed() >= Duration::from_millis(250) {
                    last = Instant::now();
                    let _ = tx2.send(Msg::Progress(u.clone(), g.clone(), n, t));
                }
            };
            let r = podcast::download(
                &Client::new(),
                &src,
                &dir.join(&name),
                &mut progress,
                &cancel,
            )
            .map(|()| name);
            let _ = tx.send(Msg::Downloaded(key.0, key.1, r));
        });
    }

    /// Folge abspielen: Playlist „Podcasts“, geladene Datei oder Adresse; gemerkte Position.
    pub fn pc_play(&mut self, url: &str, guid: &str) -> bool {
        self.pc_flush_position();
        let lib = self.pc_lib();
        let Some(k) = lib.find(url) else {
            return false;
        };
        let file = lib.file_of(k, guid);
        let s = &lib.subs[k];
        let Some(e) = s.episodes.iter().find(|e| e.guid == guid) else {
            return false;
        };
        let loc = match &file {
            Some(f) => jam_playlist::Location::File(f.clone()),
            None => jam_playlist::Location::Url(e.url.clone()),
        };
        let img = if e.image.is_empty() {
            &s.image
        } else {
            &e.image
        };
        rbrowser::register(&e.url, img);
        let mut entry = jam_playlist::Entry {
            location: Some(loc.clone()),
            ..Default::default()
        };
        let full = Self::pc_entry(lib, k, e);
        entry.title = full.title;
        entry.artist = full.artist;
        entry.album = full.album;
        entry.duration = full.duration;
        let resume = (e.status != Status::Played && e.position_ms > MIN_POSITION_MS)
            .then(|| Duration::from_millis(e.position_ms));
        let debug = super::debug_enabled();
        if debug {
            eprintln!(
                "Podcasts: spiele „{}“ ({}){}",
                e.title,
                if file.is_some() { "Datei" } else { "Stream" },
                resume.map_or(String::new(), |r| format!(" ab {} ms", r.as_millis()))
            );
        }
        let other = match &loc {
            jam_playlist::Location::File(_) => jam_playlist::Location::Url(e.url.clone()),
            jam_playlist::Location::Url(_) => jam_playlist::Location::Url(String::new()),
        };
        let key = (url.to_owned(), guid.to_owned());
        if !self.ensure_live() {
            return false;
        }
        // ungehörte Folgen stehen nach dem Abgleich schon in ihrer Gruppe (F6c)
        self.pc_sync_playlist();
        let Some(live) = self.live.as_mut() else {
            return false;
        };
        let lists = &mut live.session.playlists;
        let id = match lists
            .all()
            .iter()
            .find(|p| p.name == PODCAST_PLAYLIST && p.smart.is_none())
        {
            Some(p) => p.id,
            None => lists.create(PODCAST_PLAYLIST),
        };
        let Ok(list) = lists.get_mut(id) else {
            return false;
        };
        // vorhandene Zeile (Datei bzw. Adresse) wiederverwenden
        let existing = list
            .entries()
            .iter()
            .find(|x| x.location.as_ref() == Some(&loc) || x.location.as_ref() == Some(&other))
            .map(|x| x.id);
        let entry_id = match existing {
            Some(eid) => {
                let _ = list.update(eid, |x| {
                    x.location = entry.location.clone();
                });
                eid
            }
            None => match list.add(vec![entry]) {
                Ok(ids) if !ids.is_empty() => ids[0],
                _ => return false,
            },
        };
        let session = &mut live.session;
        let ok = session.play_item(jam_playlist::ItemRef {
            playlist: id,
            entry: entry_id,
        });
        if ok {
            if let Some(r) = resume {
                session.seek(r);
            }
            self.pc.playing = Some(key);
            self.pc.saved_at = Some(Instant::now());
        }
        self.update();
        ok
    }

    /// Position der laufenden Folge merken; `true` bei Änderung der Anzeige.
    fn pc_track(&mut self) -> bool {
        let cur = self.live.as_ref().and_then(|l| {
            let s = &l.session;
            let (_, info) = s.now_playing()?;
            Some((info.path.clone(), info.duration, s.position(), s.state()))
        });
        let located = cur
            .as_ref()
            .and_then(|(path, _, _, _)| self.pc.lib.as_ref().and_then(|l| l.locate(path)));
        let mut changed = false;
        let key = located.as_ref().map(|(k, g)| {
            let url = self
                .pc
                .lib
                .as_ref()
                .map(|l| l.subs[*k].url.clone())
                .unwrap_or_default();
            (url, g.clone())
        });
        // Wechsel bzw. Ende: alte Folge speichern
        if self.pc.playing != key {
            if self.pc.dirty {
                self.pc_save();
                changed = true;
            }
            self.pc.playing = key.clone();
        }
        let (Some((k, guid)), Some((_, dur, pos, state))) = (located, cur) else {
            return changed;
        };
        let pos_ms = pos.as_millis() as u64;
        if state != PlayerState::Stopped && pos_ms >= MIN_POSITION_MS {
            let dur_ms = dur.map(|d| d.as_millis() as u64);
            let t = now();
            if let Some(e) = self
                .pc
                .lib
                .as_mut()
                .and_then(|l| l.subs[k].episode_mut(&guid))
            {
                if e.status != Status::Played || pos_ms + 5000 < e.position_ms {
                    let before = (e.status, e.position_ms / 1000);
                    let played = e.set_position(pos_ms, dur_ms, t);
                    if played {
                        if super::debug_enabled() {
                            eprintln!("Podcasts: gehört „{}“", e.title);
                        }
                        self.pc.dirty = true;
                        self.pc_save();
                        changed = true;
                    } else if before != (e.status, e.position_ms / 1000) {
                        self.pc.dirty = true;
                    }
                }
            }
        }
        let save = self.pc.dirty
            && (state != PlayerState::Playing
                || self.pc.saved_at.is_none_or(|t| t.elapsed() >= SAVE_EVERY));
        if save {
            if super::debug_enabled() {
                eprintln!("Podcasts: Position {pos_ms} ms gemerkt");
            }
            self.pc_save();
            changed = true;
        }
        if changed {
            self.pc_sync_pane();
        }
        changed
    }

    /// Position sofort speichern (vor einem Wechsel und beim Beenden).
    fn pc_flush_position(&mut self) {
        self.pc_track();
        if self.pc.dirty {
            self.pc_save();
        }
    }

    /// Beim Beenden: Position speichern, Downloads abbrechen.
    pub fn pc_shutdown(&mut self) {
        self.pc_flush_position();
        for c in self.pc.downloads.values() {
            c.store(true, Ordering::Relaxed);
        }
    }

    /// Bilder der Abos anfragen.
    fn pc_request_images(&mut self) -> bool {
        let Some(p) = self.pc.pane.as_mut() else {
            return false;
        };
        let want: Vec<String> = p
            .subs
            .iter()
            .map(|s| s.image.trim().to_owned())
            .filter(|i| !i.is_empty() && !p.images.contains_key(i))
            .collect();
        let mut changed = false;
        for url in want {
            if self.pc.images.contains(&url) {
                continue;
            }
            if let Some(img) = rbrowser::logo(&url) {
                p.images.insert(url, Some(img));
                p.generation += 1;
                changed = true;
                continue;
            }
            let Some(cache) = rbrowser::cache() else {
                p.images.insert(url, None);
                continue;
            };
            self.pc.images.insert(url.clone());
            let tx = self.pc.chan.get_or_insert_with(channel).0.clone();
            std::thread::spawn(move || {
                let f = cache.fetch(&Client::new(), &url).ok();
                let _ = tx.send(Msg::Image(url, f));
            });
        }
        changed
    }

    pub(super) fn pc_specs(&self, env: &PopupEnv) -> Vec<ExtraSpec> {
        let origin = self.main_pos.unwrap_or(env.origin);
        let Some(p) = self.pc.pane.as_ref() else {
            return Vec::new();
        };
        vec![ExtraSpec {
            key: PC_KEY,
            title: format!("{} – JamPlayer", tr("pc.title")),
            size: PC_SIZE,
            pos: Some(
                p.pos
                    .unwrap_or((origin.0 + PC_OFFSET.0, origin.1 + PC_OFFSET.1)),
            ),
            generation: p.generation,
            min_size: PC_SIZE,
            max_size: (Some(PC_SIZE.0), Some(PC_SIZE.1)),
            ..ExtraSpec::default()
        }]
    }

    pub(super) fn pc_render(&mut self, size: (u32, u32)) -> Option<Surface> {
        self.pc.pane.as_ref()?.render(size)
    }

    pub(super) fn pc_pointer(&mut self, event: PointerEvent) -> Reaction {
        let Some(p) = self.pc.pane.as_mut() else {
            return Reaction::default();
        };
        let a = p.pointer(event, PC_SIZE);
        self.pc_action(a)
    }

    pub(super) fn pc_key(&mut self, k: Option<Key>, text: Option<&str>) -> Reaction {
        let m = self.modifiers;
        let Some(p) = self.pc.pane.as_mut() else {
            return Reaction::default();
        };
        let a = p.key(k, text, m);
        self.pc_action(a)
    }

    pub(super) fn pc_moved(&mut self, pos: (i32, i32)) {
        if let Some(p) = self.pc.pane.as_mut() {
            p.pos = Some(pos);
        }
    }

    pub(super) fn pc_close(&mut self) -> Reaction {
        self.pc.images.clear();
        Reaction {
            redraw: self.pc.pane.take().is_some(),
            ..Reaction::default()
        }
    }

    /// Bedienung des Fensters (auch für Tests).
    pub fn pc_action(&mut self, a: Action) -> Reaction {
        let redraw = |b| Reaction {
            redraw: b,
            ..Reaction::default()
        };
        match a {
            Action::None => Reaction::default(),
            Action::Redraw => redraw(true),
            Action::Drag => Reaction {
                start_drag: true,
                ..Reaction::default()
            },
            Action::Close => self.pc_close(),
            Action::Subscribe => redraw(self.pc_subscribe_dialog()),
            Action::Refresh => {
                self.pc_refresh_all();
                redraw(true)
            }
            Action::Import => {
                self.pc_choose(true);
                redraw(true)
            }
            Action::Export => {
                self.pc_choose(false);
                redraw(true)
            }
            Action::Play(u, g) => redraw(self.pc_play(&u, &g)),
            Action::Download(u, g) => {
                self.pc_download(&u, &g);
                redraw(true)
            }
            Action::CancelDownload(u, g) => {
                if let Some(c) = self.pc.downloads.get(&(u, g)) {
                    c.store(true, Ordering::Relaxed);
                }
                redraw(true)
            }
            Action::DeleteFile(u, g) => {
                let lib = self.pc_lib();
                if let Some(k) = lib.find(&u) {
                    lib.delete_file(k, &g);
                }
                self.pc_save();
                self.pc_sync_pane();
                redraw(true)
            }
            Action::MarkPlayed(u, g, played) => {
                let t = now();
                let lib = self.pc_lib();
                if let Some(k) = lib.find(&u) {
                    if let Some(e) = lib.subs[k].episode_mut(&g) {
                        e.mark_played(played, t);
                    }
                }
                self.pc_save();
                self.pc_sync_pane();
                redraw(true)
            }
            Action::Unsubscribe(u) => {
                let lib = self.pc_lib();
                if let Some(k) = lib.find(&u) {
                    lib.unsubscribe(k);
                }
                for ((su, _), c) in &self.pc.downloads {
                    if *su == u {
                        c.store(true, Ordering::Relaxed);
                    }
                }
                self.pc_save();
                if let Some(p) = self.pc.pane.as_mut() {
                    p.note = None;
                }
                self.pc_sync_pane();
                redraw(true)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::Mutex;

    use jam_audio::Player;
    use jam_core::AudioSpec;
    use jam_session::settings::Settings;
    use jam_session::Session;

    use super::super::{load_skin, MAIN_FORM};
    use super::*;
    use crate::testskin;

    /// WAV 8 kHz mono, `secs` Sekunden Stille.
    fn wav(secs: u32) -> Vec<u8> {
        let n = 8000 * secs * 2;
        let mut v = b"RIFF".to_vec();
        v.extend_from_slice(&(36 + n).to_le_bytes());
        v.extend_from_slice(b"WAVEfmt ");
        v.extend_from_slice(&16u32.to_le_bytes());
        for x in [1u16, 1] {
            v.extend_from_slice(&x.to_le_bytes());
        }
        v.extend_from_slice(&8000u32.to_le_bytes());
        v.extend_from_slice(&16000u32.to_le_bytes());
        for x in [2u16, 16] {
            v.extend_from_slice(&x.to_le_bytes());
        }
        v.extend_from_slice(b"data");
        v.extend_from_slice(&n.to_le_bytes());
        v.resize(v.len() + n as usize, 0);
        v
    }

    /// Attrappe: Feed mit einer Folge (20 s WAV, mit Bereichen); merkt sich die Anfragen.
    fn mock() -> (String, Arc<Mutex<Vec<String>>>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let log = Arc::new(Mutex::new(Vec::new()));
        let lg = log.clone();
        let b2 = base.clone();
        let audio = Arc::new(wav(20));
        std::thread::spawn(move || {
            for s in l.incoming() {
                let Ok(mut s) = s else { continue };
                let audio = audio.clone();
                let lg = lg.clone();
                let base = b2.clone();
                std::thread::spawn(move || {
                    let mut head = Vec::new();
                    let mut b = [0u8; 1];
                    while !head.ends_with(b"\r\n\r\n") {
                        if s.read(&mut b).unwrap_or(0) == 0 {
                            return;
                        }
                        head.push(b[0]);
                    }
                    let head = String::from_utf8_lossy(&head).into_owned();
                    let path = head.split_whitespace().nth(1).unwrap_or("").to_owned();
                    let range = head.lines().find_map(|l| {
                        l.strip_prefix("Range: bytes=")?
                            .split('-')
                            .next()?
                            .parse::<usize>()
                            .ok()
                    });
                    lg.lock().unwrap().push(format!("{path} {range:?}"));
                    if path == "/feed.xml" {
                        let body = format!(
                            "<rss><channel><title>Attrappen-Podcast</title><item>\
                             <title>Erste Folge</title><guid>g1</guid>\
                             <enclosure url=\"{base}/ep.wav\" type=\"audio/wav\"/>\
                             <itunes:duration>20</itunes:duration>\
                             <description>&lt;b&gt;Fett&lt;/b&gt; erklärt</description>\
                             </item></channel></rss>"
                        );
                        let _ = write!(
                            s,
                            "HTTP/1.0 200 OK\r\nETag: \"1\"\r\nContent-Length: {}\r\n\r\n{body}",
                            body.len()
                        );
                        return;
                    }
                    let a = range.unwrap_or(0).min(audio.len());
                    let head = if range.is_some() {
                        format!(
                            "HTTP/1.0 206 Partial\r\nContent-Type: audio/wav\r\n\
                             Content-Range: bytes {a}-{}/{}\r\nContent-Length: {}\r\n\r\n",
                            audio.len() - 1,
                            audio.len(),
                            audio.len() - a
                        )
                    } else {
                        format!(
                            "HTTP/1.0 200 OK\r\nContent-Type: audio/wav\r\nAccept-Ranges: bytes\r\n\
                             Content-Length: {}\r\n\r\n",
                            audio.len()
                        )
                    };
                    let _ = s.write_all(head.as_bytes());
                    let _ = s.write_all(&audio[a..]);
                });
            }
        });
        (base, log)
    }

    fn wait(win: &mut FormWindow, what: &str, f: impl Fn(&mut FormWindow) -> bool) {
        let t = Instant::now();
        while !f(win) {
            win.pc_tick();
            if let Some(l) = win.live.as_mut() {
                l.session.poll();
            }
            assert!(t.elapsed() < Duration::from_secs(20), "{what}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn episode(win: &FormWindow) -> podcast::Episode {
        win.pc.lib.as_ref().unwrap().subs[0].episodes[0].clone()
    }

    /// Abonnieren, streamen, Position merken (auch auf der Platte), fortsetzen, gehört ab
    /// 95 %, laden und von der Platte spielen, Abo entfernen.
    #[test]
    fn subscribe_stream_resume_played_download() {
        let (base, log) = mock();
        let dir = std::env::temp_dir().join(format!("jam-y5-pc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (player, mut pipe) = Player::offline(AudioSpec::new(8000, 1));
        player.set_volume(0.0);
        crate::radio::attach(&player, 2, 0);
        // Ausgabe abnehmen (doppelte Geschwindigkeit)
        std::thread::spawn(move || {
            let mut buf = vec![0f32; 160];
            for _ in 0..4000 {
                pipe.pull(&mut buf);
                std::thread::sleep(Duration::from_millis(10));
            }
        });
        let mut session = Session::new(player, 1);
        session.playlists.create("Default");
        let (skin, _) = load_skin(&testskin::acs5_forms()).unwrap();
        let mut win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        win.attach(session);
        win.pc.dir = Some(dir.clone());
        win.set_settings(Settings::default(), None);
        let feed = format!("{base}/feed.xml");
        assert!(win.pc_subscribe(&feed));
        assert!(!win.pc_subscribe(&feed), "doppelt");
        assert!(win.pc.pane.is_some());
        wait(&mut win, "Feed nicht abgerufen", |w| {
            w.pc.lib.as_ref().unwrap().subs[0].checked > 0
        });
        let e = episode(&win);
        assert_eq!(e.title, "Erste Folge");
        assert_eq!(e.description, "Fett erklärt");
        assert_eq!(
            win.pc.pane.as_ref().unwrap().subs[0].title,
            "Attrappen-Podcast"
        );
        assert!(dir.join(jam_store::DB_FILE).is_file());
        // streamen
        assert!(win.pc_play(&feed, "g1"));
        wait(&mut win, "Position nicht gemerkt", |w| {
            episode(w).position_ms >= 4000
        });
        assert_eq!(episode(&win).status, Status::Started);
        win.live.as_mut().unwrap().session.pause();
        wait(&mut win, "Pause nicht gespeichert", |w| {
            !w.pc.dirty && w.live.as_ref().unwrap().session.state() == PlayerState::Paused
        });
        let saved = episode(&win).position_ms;
        let on_disk = Library::load(Some(dir.clone()));
        assert_eq!(on_disk.subs[0].episodes[0].position_ms, saved);
        // anhalten, neu starten: fortgesetzt ab der Position (Range-Anfrage)
        win.live.as_mut().unwrap().session.stop();
        assert!(win.pc_play(&feed, "g1"));
        wait(&mut win, "nicht fortgesetzt", |w| {
            w.live.as_ref().unwrap().session.position().as_millis() as u64 + 500 >= saved
                && w.live.as_ref().unwrap().session.state() == PlayerState::Playing
        });
        assert!(log
            .lock()
            .unwrap()
            .iter()
            .any(|l| l.starts_with("/ep.wav Some(")));
        // Playlist „Podcasts“ mit einer Zeile
        {
            let s = &win.live.as_ref().unwrap().session;
            let pl = s
                .playlists
                .all()
                .iter()
                .find(|p| p.name == PODCAST_PLAYLIST)
                .unwrap();
            assert_eq!(pl.entries().len(), 1);
            assert_eq!(pl.entries()[0].title.as_deref(), Some("Erste Folge"));
        }
        // ans Ende: gehört
        win.live
            .as_mut()
            .unwrap()
            .session
            .seek(Duration::from_millis(19_500));
        wait(&mut win, "nicht gehört", |w| {
            episode(w).status == Status::Played
        });
        assert_eq!(episode(&win).position_ms, 0);
        win.live.as_mut().unwrap().session.stop();
        // von Hand ungehört
        win.pc_action(Action::MarkPlayed(feed.clone(), "g1".into(), false));
        assert_eq!(episode(&win).status, Status::New);
        // laden und von der Platte spielen
        win.pc_action(Action::Download(feed.clone(), "g1".into()));
        wait(&mut win, "nicht geladen", |w| !episode(w).file.is_empty());
        let file = win.pc.lib.as_ref().unwrap().file_of(0, "g1").unwrap();
        assert!(file.starts_with(dir.join("podcasts").join("Attrappen-Podcast")));
        assert_eq!(
            std::fs::metadata(&file).unwrap().len(),
            wav(20).len() as u64
        );
        assert!(win.pc_play(&feed, "g1"));
        wait(&mut win, "Datei spielt nicht", |w| {
            w.live
                .as_ref()
                .unwrap()
                .session
                .now_playing()
                .is_some_and(|(_, i)| i.path == file)
        });
        {
            let s = &win.live.as_ref().unwrap().session;
            let pl = s
                .playlists
                .all()
                .iter()
                .find(|p| p.name == PODCAST_PLAYLIST)
                .unwrap();
            assert_eq!(pl.entries().len(), 1, "Zeile wiederverwendet");
        }
        win.live.as_mut().unwrap().session.stop();
        // Abo entfernen: Datei weg
        win.pc_action(Action::Unsubscribe(feed.clone()));
        assert!(!file.exists());
        assert!(win.pc.lib.as_ref().unwrap().subs.is_empty());
        win.pc_close();
        assert!(win.pc.pane.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn feed_addresses_recognised() {
        assert!(looks_like_feed("https://example.invalid/podcast.rss"));
        assert!(looks_like_feed("http://h/feed/"));
        assert!(looks_like_feed("http://h/a/b.xml?x=1"));
        assert!(looks_like_feed("http://h/podcasts/sendung"));
        assert!(!looks_like_feed("http://h/stream.mp3"));
        assert!(!looks_like_feed("http://h/live"));
        assert!(!looks_like_feed("http://h/podcast/folge.mp3"));
        assert!(!looks_like_feed("/home/x/feed.xml"));
    }

    /// F6c: Playlist „Podcasts“: ungehörte Folgen je Abo, Album = Podcast, Interpret = Autor;
    /// gehörte verlassen sie, neue kommen in ihre Gruppe, Kennungen bleiben, „Radio“ bleibt.
    #[test]
    fn podcast_playlist_sync() {
        let (player, pipe) = Player::offline(AudioSpec::new(8000, 1));
        std::mem::forget(pipe);
        player.set_volume(0.0);
        let mut session = Session::new(player, 1);
        let radio = session.playlists.create("Radio");
        session
            .playlists
            .get_mut(radio)
            .unwrap()
            .add([jam_playlist::Entry::url("http://127.0.0.1:9/alt.mp3")])
            .unwrap();
        let (skin, _) = load_skin(&testskin::acs5_forms()).unwrap();
        let mut win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        win.attach(session);
        let ep = |g: &str, status: Status| podcast::Episode {
            guid: g.into(),
            title: format!("Folge {g}"),
            url: format!("http://127.0.0.1:9/{g}.mp3"),
            status,
            ..Default::default()
        };
        let sub = |url: &str, title: &str, author: &str, eps: Vec<podcast::Episode>| {
            podcast::Subscription {
                title: title.into(),
                author: author.into(),
                episodes: eps,
                ..podcast::Subscription::new(url)
            }
        };
        win.pc.lib = Some(Library {
            root: std::env::temp_dir().join(format!("jam-f6c-pc-{}", std::process::id())),
            subs: vec![
                sub(
                    "http://127.0.0.1:9/a.xml",
                    "Pod A",
                    "Autorin A",
                    vec![ep("a2", Status::New), ep("a1", Status::Played)],
                ),
                sub(
                    "http://127.0.0.1:9/b.xml",
                    "Pod B",
                    "",
                    vec![ep("b1", Status::Started)],
                ),
            ],
            ..Library::default()
        });
        assert!(win.pc_sync_playlist());
        let list = |w: &FormWindow| {
            let s = &w.live.as_ref().unwrap().session;
            let p = s
                .playlists
                .all()
                .iter()
                .find(|p| p.name == PODCAST_PLAYLIST)
                .unwrap();
            p.entries()
                .iter()
                .map(|e| {
                    (
                        e.id,
                        e.title.clone().unwrap(),
                        e.artist.clone().unwrap(),
                        e.album.clone().unwrap(),
                    )
                })
                .collect::<Vec<_>>()
        };
        let l = list(&win);
        let rows: Vec<(&str, &str, &str)> = l
            .iter()
            .map(|(_, t, a, b)| (t.as_str(), a.as_str(), b.as_str()))
            .collect();
        assert_eq!(
            rows,
            [
                ("Folge a2", "Autorin A", "Pod A"),
                ("Folge b1", "Pod B", "Pod B")
            ]
        );
        assert!(!win.pc_sync_playlist(), "unverändert");
        // neue Folge in Pod A, b1 gehört
        {
            let lib = win.pc.lib.as_mut().unwrap();
            lib.subs[0].episodes.insert(0, ep("a3", Status::New));
            lib.subs[1].episodes[0].status = Status::Played;
        }
        assert!(win.pc_sync_playlist());
        let l2 = list(&win);
        let titles: Vec<&str> = l2.iter().map(|r| r.1.as_str()).collect();
        assert_eq!(titles, ["Folge a3", "Folge a2"]);
        assert_eq!(l2[1].0, l[0].0, "Kennung von a2 bleibt");
        // Gruppen nach Album in der angezeigten Playlist
        let s = &mut win.live.as_mut().unwrap().session;
        let pid = s
            .playlists
            .all()
            .iter()
            .find(|p| p.name == PODCAST_PLAYLIST)
            .unwrap()
            .id;
        s.playlists.set_active(pid).unwrap();
        let mut tracks = HashMap::new();
        let st = super::super::playback_state(s, &mut tracks);
        assert!(st.group_by_album);
        assert_eq!(st.playlist[0].album.as_deref(), Some("Pod A"));
        // „Radio“ unberührt
        assert_eq!(s.playlists.get(radio).unwrap().len(), 1);
    }

    /// Attrappe einer Suchquelle (ohne Netz).
    struct FakeSource(Mutex<Vec<(String, String)>>);

    impl PodcastSource for FakeSource {
        fn name(&self) -> &str {
            "Attrappe"
        }
        fn search(&self, term: &str, limit: u32, country: &str) -> Result<Vec<SearchHit>, String> {
            self.0
                .lock()
                .unwrap()
                .push((term.to_owned(), country.to_owned()));
            assert_eq!(limit, pcsearch::SEARCH_LIMIT);
            Ok(vec![SearchHit {
                title: format!("Treffer {term}"),
                feed_url: "http://127.0.0.1:9/treffer.xml".into(),
                ..SearchHit::default()
            }])
        }
    }

    /// F6c: Suchdialog mit austauschbarer Quelle: Land vorbelegt und gemerkt, Treffer
    /// abonnieren (Feed aus dem Treffer).
    #[test]
    fn search_dialog_subscribes() {
        let (skin, _) = load_skin(&testskin::acs5_forms()).unwrap();
        let mut win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        let dir = std::env::temp_dir().join(format!("jam-f6c-pcs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        win.pc.dir = Some(dir.clone());
        let mut s = Settings::default();
        s.podcasts.search_country = "AT".into();
        win.set_settings(s, None);
        let src = Arc::new(FakeSource(Mutex::new(Vec::new())));
        win.pc.source = Some(src.clone());
        assert!(win.run_menu_command("podcast.subscribe").redraw);
        let p = win.pc.search.as_mut().unwrap();
        assert_eq!(p.country.text, "AT");
        assert_eq!(p.source, "Attrappe");
        p.key(None, Some("technik"), Default::default());
        let a = p.key(Some(Key::Enter), None, Default::default());
        win.pcs_action(a);
        let t = Instant::now();
        while win.pc.search.as_ref().unwrap().hits.is_empty() {
            win.pc_tick();
            assert!(t.elapsed() < Duration::from_secs(5), "keine Treffer");
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(
            *src.0.lock().unwrap(),
            [("technik".to_owned(), "AT".to_owned())]
        );
        let p = win.pc.search.as_mut().unwrap();
        p.select(0);
        assert_eq!(p.feed.text, "http://127.0.0.1:9/treffer.xml");
        let a = p.activate(crate::pcsearch::Target::Button(0));
        win.pcs_action(a);
        assert!(win
            .pc
            .lib
            .as_ref()
            .unwrap()
            .find("http://127.0.0.1:9/treffer.xml")
            .is_some());
        assert_eq!(
            win.pc.search.as_ref().unwrap().note.as_ref().unwrap().0,
            tr("pcs.subscribed")
        );
        win.pcs_close();
        assert!(win.pc.search.is_none());
        let _ = std::fs::remove_dir_all(dir);
    }
}
