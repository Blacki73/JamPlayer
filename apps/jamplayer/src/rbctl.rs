//! Radio-Browser im Hauptfenster (Y3b, JamPlayer-Festlegung; Rückfragen 299 ff.).
//!
//! „Radio-Browser …“ im Hauptmenü (Strg+Umschalt+R) öffnet das Fenster ([`crate::rbwin`]).
//! Abfragen laufen in eigenen Threads (Zeitlimits im Client), der Takt holt die Ergebnisse;
//! veraltete Antworten (neuere Anfrage desselben Reiters) fallen weg. Logos lädt ein
//! Hintergrund-Thread über den Plattenspeicher ([`jam_net::LogoCache`]).
//!
//! Abspielen hängt den Sender (Name als Titel, `url_resolved`) an die gezeigte Playlist an und
//! startet ihn; ist „Abrufe für Beliebtheitsstatistik melden“ an, geht im Hintergrund
//! `/json/url/{stationuuid}` an den Dienst.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};

use jam_net::radiobrowser::{Category, CategoryKind, Query, Station, Top, PAGE};
use jam_render::window::{ExtraSpec, Key, PointerEvent, PopupEnv, Reaction};
use jam_render::Surface;

use super::FormWindow;
use crate::i18n::{tr, trf};
use crate::rbrowser;
use crate::rbwin::{Action, RbPane, Tab, RB_KEY, RB_OFFSET, RB_SIZE};

/// Größe der Filterlisten (die meistgenutzten Einträge).
const FILTER_LIMIT: u32 = 300;

/// Antwort eines Hintergrund-Threads.
enum Msg {
    Stations {
        tab: Tab,
        append: bool,
        generation: u64,
        result: Result<Vec<Station>, String>,
    },
    Categories(usize, Result<Vec<Category>, String>),
    Favorites(Result<Vec<Station>, String>),
    Logo(String, Option<PathBuf>),
}

/// Zustand des Radio-Browsers.
#[derive(Default)]
pub struct RbState {
    pub pane: Option<RbPane>,
    chan: Option<(Sender<Msg>, Receiver<Msg>)>,
    logo_tx: Option<Sender<String>>,
    /// angefragte Logos
    pending: HashSet<String>,
    /// Nummer der letzten Anfrage je Reiter
    generation: [u64; 4],
    /// Filterlisten geladen (bzw. angefragt)
    categories: bool,
}

impl RbState {
    fn sender(&mut self) -> Sender<Msg> {
        self.chan.get_or_insert_with(channel).0.clone()
    }
}

impl FormWindow {
    /// Fenster öffnen (bzw. offen lassen); `true` = neu gezeichnet.
    pub fn rb_open(&mut self) -> bool {
        if self.rb.pane.is_some() {
            return false;
        }
        let rbs = &self.settings.radio_browser;
        rbrowser::register_favorites(&rbs.favorites);
        let pane = RbPane::open(
            self.form.menu_look(),
            rbs.favorites.clone(),
            rbs.report_clicks,
        );
        self.rb.pane = Some(pane);
        self.rb.categories = false;
        self.rb_load_categories();
        true
    }

    /// Takt nötig (Fenster offen)?
    pub(super) fn rb_active(&self) -> bool {
        self.rb.pane.is_some()
    }

    fn rb_load_categories(&mut self) {
        if self.rb.categories {
            return;
        }
        self.rb.categories = true;
        let tx = self.rb.sender();
        std::thread::spawn(move || {
            let b = rbrowser::browser();
            for (k, kind) in [
                CategoryKind::Tags,
                CategoryKind::Countries,
                CategoryKind::Languages,
            ]
            .into_iter()
            .enumerate()
            {
                let r = b
                    .categories(kind, "", FILTER_LIMIT)
                    .map_err(|e| e.to_string());
                let failed = r.is_err();
                if tx.send(Msg::Categories(k, r)).is_err() || failed {
                    // ohne Netz nicht dreimal warten
                    return;
                }
            }
        });
    }

    /// Anfrage für `tab` starten.
    fn rb_load(&mut self, tab: Tab, append: bool) {
        if self.rb.pane.is_none() {
            return;
        }
        let i = tab.index();
        self.rb.generation[i] += 1;
        let generation = self.rb.generation[i];
        let tx = self.rb.sender();
        let Some(p) = self.rb.pane.as_ref() else {
            return;
        };
        if tab == Tab::Favorites {
            let uuids: Vec<String> = p.favorites.iter().map(|f| f.uuid.clone()).collect();
            if uuids.is_empty() {
                return;
            }
            std::thread::spawn(move || {
                let r = rbrowser::browser()
                    .by_uuid(&uuids)
                    .map_err(|e| e.to_string());
                let _ = tx.send(Msg::Favorites(r));
            });
            return;
        }
        let offset = if append { p.lists[i].len() as u32 } else { 0 };
        let mut q = Query {
            offset,
            limit: PAGE,
            ..Query::default()
        };
        if tab == Tab::Search {
            q.name = p.search_text().to_owned();
            if let Some(c) = p.filter(0) {
                q.tag = c.name.clone();
            }
            if let Some(c) = p.filter(1) {
                if c.code.len() == 2 {
                    q.countrycode = c.code.clone();
                } else {
                    q.country = c.name.clone();
                }
            }
            if let Some(c) = p.filter(2) {
                q.language = c.name.clone();
            }
        }
        if super::debug_enabled() {
            eprintln!("Radio-Browser: Anfrage {tab:?} ab {offset} „{}“", q.name);
        }
        std::thread::spawn(move || {
            let b = rbrowser::browser();
            let r = match tab {
                Tab::Popular => b.top(Top::Click, offset, PAGE),
                Tab::Top => b.top(Top::Vote, offset, PAGE),
                _ => b.search(&q),
            };
            let _ = tx.send(Msg::Stations {
                tab,
                append,
                generation,
                result: r.map_err(|e| e.to_string()),
            });
        });
    }

    /// Takt: Antworten übernehmen, Logos anfragen; `true` bei Änderung.
    pub(super) fn rb_tick(&mut self) -> bool {
        let mut msgs = Vec::new();
        if let Some((_, rx)) = &self.rb.chan {
            while let Ok(m) = rx.try_recv() {
                msgs.push(m);
            }
        }
        let mut changed = false;
        for m in msgs {
            changed |= self.rb_apply(m);
        }
        changed | self.rb_request_logos()
    }

    fn rb_apply(&mut self, m: Msg) -> bool {
        let debug = super::debug_enabled();
        match m {
            Msg::Stations {
                tab,
                append,
                generation,
                result,
            } => {
                if generation != self.rb.generation[tab.index()] {
                    return false;
                }
                let Some(p) = self.rb.pane.as_mut() else {
                    return false;
                };
                if debug {
                    match &result {
                        Ok(v) => eprintln!("Radio-Browser: {} Sender ({tab:?})", v.len()),
                        Err(e) => eprintln!("Radio-Browser: Fehler: {e}"),
                    }
                }
                p.set_stations(tab, append, result);
                true
            }
            Msg::Categories(k, r) => {
                let Some(p) = self.rb.pane.as_mut() else {
                    return false;
                };
                match r {
                    Ok(list) => p.set_filter(k, list),
                    Err(e) => {
                        // Filter bleiben „Alle“; erneuter Versuch beim nächsten Öffnen
                        self.rb.categories = false;
                        if p.note.is_none() {
                            p.set_note(trf("rb.offline", &[("error", &e)]), true);
                        }
                    }
                }
                true
            }
            Msg::Favorites(r) => {
                // ohne Netz bleiben die gespeicherten Angaben
                let Ok(list) = r else {
                    return false;
                };
                let mut changed = false;
                for f in self.settings.radio_browser.favorites.iter_mut() {
                    if let Some(s) = list.iter().find(|s| s.stationuuid == f.uuid) {
                        let mut n = rbrowser::favorite_of(s);
                        n.name = f.name.clone();
                        if n != *f {
                            *f = n;
                            changed = true;
                        }
                    }
                }
                if changed {
                    rbrowser::register_favorites(&self.settings.radio_browser.favorites);
                    self.save_settings();
                    if let Some(p) = self.rb.pane.as_mut() {
                        p.favorites = self.settings.radio_browser.favorites.clone();
                        p.generation += 1;
                    }
                }
                changed
            }
            Msg::Logo(fav, file) => {
                let img = file
                    .filter(|f| rbrowser::logo_loaded(&fav, f))
                    .and_then(|_| rbrowser::logo(&fav));
                // Hauptfenster: Cover-Ersatz des laufenden Senders
                self.update();
                let Some(p) = self.rb.pane.as_mut() else {
                    return false;
                };
                p.logos.insert(fav, img);
                p.generation += 1;
                true
            }
        }
    }

    /// Logos der gezeigten Einträge anfragen (aus dem Speicher sofort, sonst im Hintergrund).
    fn rb_request_logos(&mut self) -> bool {
        let Some(p) = self.rb.pane.as_mut() else {
            return false;
        };
        let i = p.tab.index();
        let favs: Vec<String> = p
            .items()
            .iter()
            .skip(p.scroll[i])
            .take(20)
            .map(|s| s.favicon.trim().to_owned())
            .filter(|f| !f.is_empty() && !p.logos.contains_key(f))
            .collect();
        let mut changed = false;
        for fav in favs {
            if self.rb.pending.contains(&fav) {
                continue;
            }
            if let Some(img) = rbrowser::logo(&fav) {
                p.logos.insert(fav, Some(img));
                p.generation += 1;
                changed = true;
                continue;
            }
            if rbrowser::cache().is_none() {
                p.logos.insert(fav, None);
                continue;
            }
            self.rb.pending.insert(fav.clone());
            if self.rb.logo_tx.is_none() {
                let (ltx, lrx) = channel::<String>();
                let tx = self.rb.chan.get_or_insert_with(channel).0.clone();
                std::thread::spawn(move || {
                    let b = rbrowser::browser();
                    for url in lrx {
                        let f = rbrowser::cache().and_then(|c| c.fetch(b.client(), &url).ok());
                        if tx.send(Msg::Logo(url, f)).is_err() {
                            return;
                        }
                    }
                });
                self.rb.logo_tx = Some(ltx);
            }
            if let Some(t) = &self.rb.logo_tx {
                let _ = t.send(fav);
            }
        }
        changed
    }

    /// Sender abspielen: an die gezeigte Playlist anhängen und starten; Abruf melden.
    pub fn rb_play(&mut self, s: &Station) -> bool {
        let url = s.play_url().to_owned();
        if url.is_empty() || !self.ensure_live() {
            return false;
        }
        rbrowser::register(&url, &s.favicon);
        let mut e = jam_playlist::Entry::url(url.clone());
        e.title = Some(s.name.clone());
        let Some(live) = self.live.as_mut() else {
            return false;
        };
        let n = super::append_entries(&mut live.session, vec![e]);
        if n == 0 {
            return false;
        }
        crate::desktop::play_last_added(&mut live.session, n);
        if super::debug_enabled() {
            eprintln!("Radio-Browser: spiele „{}“ ({url})", s.name);
        }
        if self.settings.radio_browser.report_clicks && !s.stationuuid.is_empty() {
            let uuid = s.stationuuid.clone();
            let debug = super::debug_enabled();
            std::thread::spawn(move || {
                let r = rbrowser::browser().count_click(&uuid);
                if debug {
                    eprintln!("Radio-Browser: Abruf gemeldet ({uuid}): {r:?}");
                }
            });
        }
        self.update();
        true
    }

    /// Sender in die Playlist „Radio“.
    fn rb_add(&mut self, s: &Station) {
        rbrowser::register(s.play_url(), &s.favicon);
        let mut e = jam_playlist::Entry::url(s.play_url().to_owned());
        e.title = Some(s.name.clone());
        let n = self.save_stations(vec![e]);
        let text = if n > 0 {
            trf("rb.added", &[("name", &s.name)])
        } else {
            trf("rb.added.already", &[("name", &s.name)])
        };
        if let Some(p) = self.rb.pane.as_mut() {
            p.set_note(text, false);
        }
    }

    fn rb_toggle_favorite(&mut self, s: &Station) {
        let fav = rbrowser::favorite_of(s);
        rbrowser::register(&fav.url, &fav.favicon);
        let rbs = &mut self.settings.radio_browser;
        rbs.toggle_favorite(fav);
        let favs = rbs.favorites.clone();
        self.save_settings();
        if let Some(p) = self.rb.pane.as_mut() {
            p.favorites = favs;
            let n = p.favorites.len();
            if p.tab == Tab::Favorites {
                let i = p.tab.index();
                p.selected[i] = p.selected[i].filter(|&k| k < n);
            }
            p.generation += 1;
        }
    }

    pub(super) fn rb_specs(&self, env: &PopupEnv) -> Vec<ExtraSpec> {
        let origin = self.main_pos.unwrap_or(env.origin);
        let Some(p) = self.rb.pane.as_ref() else {
            return Vec::new();
        };
        vec![ExtraSpec {
            key: RB_KEY,
            title: format!("{} – JAM|Player", tr("rb.title")),
            size: RB_SIZE,
            pos: Some(
                p.pos
                    .unwrap_or((origin.0 + RB_OFFSET.0, origin.1 + RB_OFFSET.1)),
            ),
            generation: p.generation,
            min_size: RB_SIZE,
            max_size: (Some(RB_SIZE.0), Some(RB_SIZE.1)),
            ..ExtraSpec::default()
        }]
    }

    pub(super) fn rb_render(&mut self, size: (u32, u32)) -> Option<Surface> {
        self.rb.pane.as_ref()?.render(size)
    }

    pub(super) fn rb_pointer(&mut self, event: PointerEvent) -> Reaction {
        let Some(p) = self.rb.pane.as_mut() else {
            return Reaction::default();
        };
        let a = p.pointer(event, RB_SIZE);
        self.rb_action(a)
    }

    pub(super) fn rb_key(&mut self, k: Option<Key>, text: Option<&str>) -> Reaction {
        let m = self.modifiers;
        let Some(p) = self.rb.pane.as_mut() else {
            return Reaction::default();
        };
        let a = p.key(k, text, m);
        self.rb_action(a)
    }

    pub(super) fn rb_moved(&mut self, pos: (i32, i32)) {
        if let Some(p) = self.rb.pane.as_mut() {
            p.pos = Some(pos);
        }
    }

    pub(super) fn rb_close(&mut self) -> Reaction {
        // laufende Antworten verfallen (neue Nummern beim nächsten Öffnen)
        for g in &mut self.rb.generation {
            *g += 1;
        }
        self.rb.pending.clear();
        Reaction {
            redraw: self.rb.pane.take().is_some(),
            ..Reaction::default()
        }
    }

    /// Bedienung des Fensters (auch für Tests).
    pub fn rb_action(&mut self, a: Action) -> Reaction {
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
            Action::Close => self.rb_close(),
            Action::Load { tab, append } => {
                self.rb_load(tab, append);
                redraw(true)
            }
            Action::Play(s) => {
                self.rb_play(&s);
                redraw(true)
            }
            Action::AddToRadio(s) => {
                self.rb_add(&s);
                redraw(true)
            }
            Action::ToggleFavorite(s) => {
                self.rb_toggle_favorite(&s);
                redraw(true)
            }
            Action::ReportClicks(on) => {
                self.settings.radio_browser.report_clicks = on;
                self.save_settings();
                redraw(true)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use jam_audio::Player;
    use jam_core::AudioSpec;
    use jam_net::radiobrowser::{Discovery, RadioBrowser};
    use jam_render::window::WindowContent;
    use jam_session::settings::Settings;
    use jam_session::Session;

    use super::super::{load_skin, MAIN_FORM};
    use super::*;
    use crate::rbwin::Target;
    use crate::testskin;

    /// Attrappe des Dienstes auf 127.0.0.1; merkt sich die Pfade.
    fn mock() -> (String, Arc<Mutex<Vec<String>>>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let log = Arc::new(Mutex::new(Vec::new()));
        let lg = log.clone();
        std::thread::spawn(move || {
            for s in l.incoming() {
                let Ok(mut s) = s else { continue };
                let mut head = Vec::new();
                let mut b = [0u8; 1];
                while !head.ends_with(b"\r\n\r\n") {
                    if s.read(&mut b).unwrap_or(0) == 0 {
                        break;
                    }
                    head.push(b[0]);
                }
                let head = String::from_utf8_lossy(&head).into_owned();
                let path = head.split_whitespace().nth(1).unwrap_or("").to_owned();
                lg.lock().unwrap().push(path.clone());
                let body = if path.starts_with("/json/url/") {
                    r#"{"ok":"true"}"#.to_owned()
                } else if path.starts_with("/json/stations") {
                    r#"[{"stationuuid":"u1","name":"Attrappe","url":"http://127.0.0.1:9/a",
                    "url_resolved":"http://127.0.0.1:9/a","codec":"MP3","bitrate":128,
                    "hls":0,"favicon":"","tags":"","countrycode":"DE","language":"",
                    "votes":1,"clickcount":1,"lastcheckok":1}]"#
                        .to_owned()
                } else {
                    "[]".to_owned()
                };
                let _ = write!(
                    s,
                    "HTTP/1.0 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        (base, log)
    }

    fn wait(win: &mut FormWindow, what: &str, f: impl Fn(&mut FormWindow) -> bool) {
        let t = Instant::now();
        while !f(win) {
            win.rb_tick();
            assert!(t.elapsed() < Duration::from_secs(10), "{what}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Suche, Abspielen mit bzw. ohne Klickzählung, Favorit und Playlist „Radio“.
    #[test]
    fn search_play_clicks_and_favorites() {
        let (base, log) = mock();
        // Umlenkung auf die Attrappe
        rbrowser::set_browser(RadioBrowser::new(
            jam_net::Client::new(),
            Discovery::Fixed(vec![base]),
        ));
        let (player, pipe) = Player::offline(AudioSpec::new(8000, 1));
        std::mem::forget(pipe);
        player.set_volume(0.0);
        let mut session = Session::new(player, 1);
        session.playlists.create("Default");
        let (skin, _) = load_skin(&testskin::acs5_forms()).unwrap();
        let mut win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        win.attach(session);
        let mut s = Settings::default();
        s.radio_browser.report_clicks = false;
        win.set_settings(s, None);
        assert!(win.rb_open());
        let p = win.rb.pane.as_mut().unwrap();
        p.edit.insert("Attr");
        let a = p.key(Some(Key::Enter), None, Default::default());
        win.rb_action(a);
        wait(&mut win, "keine Ergebnisse", |w| {
            w.rb.pane.as_ref().unwrap().loaded[0]
        });
        let p = win.rb.pane.as_mut().unwrap();
        assert_eq!(p.items()[0].name, "Attrappe");
        // Abspielen ohne Klickzählung
        let a = p.activate(Target::Row(0));
        win.rb_action(a);
        let a = win.rb.pane.as_mut().unwrap().activate(Target::Button(0));
        win.rb_action(a);
        let sess = win.session().unwrap();
        let shown = super::super::shown_playlist(sess).unwrap();
        let entries = sess.playlists.get(shown).unwrap().entries();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].title.as_deref(), Some("Attrappe"));
        std::thread::sleep(Duration::from_millis(300));
        assert!(!log
            .lock()
            .unwrap()
            .iter()
            .any(|p| p.starts_with("/json/url/")));
        // mit Klickzählung
        let a = win.rb.pane.as_mut().unwrap().activate(Target::ReportClicks);
        assert_eq!(a, Action::ReportClicks(true));
        win.rb_action(a);
        assert!(win.settings.radio_browser.report_clicks);
        let a = win.rb.pane.as_mut().unwrap().activate(Target::Button(0));
        win.rb_action(a);
        let t = Instant::now();
        while !log.lock().unwrap().contains(&"/json/url/u1".to_owned()) {
            assert!(
                t.elapsed() < Duration::from_secs(10),
                "Abruf nicht gemeldet"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
        // Favorit und Playlist „Radio“
        let a = win.rb.pane.as_mut().unwrap().activate(Target::Button(2));
        win.rb_action(a);
        assert!(win.settings.radio_browser.is_favorite("u1"));
        let a = win.rb.pane.as_mut().unwrap().activate(Target::Button(1));
        win.rb_action(a);
        let sess = win.session().unwrap();
        let radio = sess
            .playlists
            .all()
            .iter()
            .find(|p| p.name == "Radio")
            .map(|p| p.id)
            .unwrap();
        assert_eq!(sess.playlists.get(radio).unwrap().entries().len(), 1);
        // Favoriten ohne Netz: Reiter zeigt die gespeicherten
        win.rb_close();
        rbrowser::set_browser(RadioBrowser::new(
            jam_net::Client::new(),
            Discovery::Fixed(vec!["http://127.0.0.1:9".into()]),
        ));
        assert!(win.rb_open());
        let a = win
            .rb
            .pane
            .as_mut()
            .unwrap()
            .activate(Target::Tab(Tab::Favorites));
        win.rb_action(a);
        assert_eq!(win.rb.pane.as_ref().unwrap().items()[0].name, "Attrappe");
        win.extra_closed(RB_KEY);
        assert!(win.rb.pane.is_none());
    }
}
