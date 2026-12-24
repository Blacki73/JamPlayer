//! Scrobbling im Hauptfenster (Y4, JamPlayer-Festlegung; Rückfragen 306 ff.).
//!
//! Der Takt beobachtet die Wiedergabe ([`Tracker`]: Hörzeit, Pause, Radio je ICY-Titel) und
//! gibt „spielt gerade“ und gehörte Titel an den [`Scrobbler`] (Hintergrund, Warteschlange in
//! `scrobble-queue.json` neben `settings.json`, H5d; bisher `$XDG_DATA_HOME/jamplayer`).
//! Zugangsdaten liegen in
//! `scrobble-credentials.json` neben `settings.json` (0600). Anmeldefehler erscheinen einmal
//! im Meldungsfenster.
//!
//! Anmeldung bei Last.fm/Libre.fm: „Anmelden …“ holt ein Token, öffnet die Freigabeseite im
//! Browser (`xdg-open`) und zeigt die Adresse; nach der Freigabe holt „Freigabe abschließen“
//! den Sitzungsschlüssel. ListenBrainz: Token eingeben, es wird mit `validate-token` geprüft.
//!
//! `JAMPLAYER_SCROBBLE_SPEED` (Zahl > 0) beschleunigt die Uhr der Hörzeit (Tests).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

use jam_core::PlayerState;
use jam_net::scrobble::audioscrobbler::{self, Audioscrobbler};
use jam_net::scrobble::listenbrainz::{self, ListenBrainz};
use jam_net::scrobble::rules::{Event, Observation, Tracker};
use jam_net::scrobble::{
    queue, unix_now, ErrorKind, ScrobbleError, Scrobbler, ServiceConfig, ServiceId, Track,
};
use jam_net::Client;
use jam_session::credentials::{ScrobbleCredentials, CREDENTIALS_FILE};

use super::FormWindow;
use crate::i18n::{tr, trf};
use crate::namewin::{NamePane, SecretField};
use crate::settingswin::{ScrobbleAction, ScrobbleModel};

/// Antwort eines Hintergrund-Threads der Anmeldung.
enum AuthMsg {
    Token(ServiceId, Result<(String, String), ScrobbleError>),
    Session(ServiceId, Result<(String, String), ScrobbleError>),
    ListenBrainz(String, Result<String, ScrobbleError>),
}

/// Prüfstand des ListenBrainz-Tokens.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
enum LbState {
    #[default]
    Unknown,
    Checking,
    Invalid(String),
}

/// Zustand des Scrobblings.
pub struct ScrobState {
    pub scrobbler: Option<Scrobbler>,
    tracker: Tracker,
    pub creds: ScrobbleCredentials,
    creds_path: Option<PathBuf>,
    /// Ort der Warteschlange (`None` = nur im Speicher)
    pub queue_path: Option<PathBuf>,
    start: Instant,
    speed: f64,
    /// Token, die auf die Freigabe im Browser warten
    pending: HashMap<ServiceId, String>,
    /// Anmeldung läuft (Hintergrund)
    busy: HashMap<ServiceId, bool>,
    /// letzte Meldung zur Anmeldung je Dienst
    note: HashMap<ServiceId, String>,
    chan: Option<(Sender<AuthMsg>, Receiver<AuthMsg>)>,
    lb: LbState,
    /// Freigabeseite im Browser öffnen (Tests: aus)
    pub open_browser: bool,
}

impl Default for ScrobState {
    fn default() -> Self {
        let speed = std::env::var("JAMPLAYER_SCROBBLE_SPEED")
            .ok()
            .and_then(|v| v.trim().parse::<f64>().ok())
            .filter(|v| *v > 0.0 && v.is_finite())
            .unwrap_or(1.0);
        let mut tracker = Tracker::default();
        tracker.max_step = tracker.max_step.mul_f64(speed);
        ScrobState {
            scrobbler: None,
            tracker,
            creds: ScrobbleCredentials::default(),
            creds_path: None,
            queue_path: queue::default_path(),
            start: Instant::now(),
            speed,
            pending: HashMap::new(),
            busy: HashMap::new(),
            note: HashMap::new(),
            chan: None,
            lb: LbState::Unknown,
            open_browser: true,
        }
    }
}

impl ScrobState {
    fn sender(&mut self) -> Sender<AuthMsg> {
        self.chan.get_or_insert_with(channel).0.clone()
    }

    /// Uhr der Hörzeit.
    fn now(&self) -> Duration {
        self.start.elapsed().mul_f64(self.speed)
    }
}

fn as_creds(c: &ScrobbleCredentials, id: ServiceId) -> (String, String, String) {
    match id {
        ServiceId::LibreFm => (
            audioscrobbler::LIBREFM_KEY.into(),
            audioscrobbler::LIBREFM_SECRET.into(),
            c.librefm_session.clone(),
        ),
        _ => (
            c.lastfm_key.clone(),
            c.lastfm_secret.clone(),
            c.lastfm_session.clone(),
        ),
    }
}

impl FormWindow {
    /// Beim Start (bzw. mit den Einstellungen): Zugangsdaten neben `settings.json` lesen und
    /// die Dienste einrichten.
    pub(super) fn scrob_init(&mut self) {
        self.scrob.creds_path = self
            .settings_path
            .as_ref()
            .and_then(|p| p.parent())
            .map(|d| d.join(CREDENTIALS_FILE));
        if let Some(p) = &self.scrob.creds_path {
            self.scrob.creds = ScrobbleCredentials::load(p);
        }
        // H5d: Warteschlange ebenfalls neben `settings.json` (Standard ~/.config/jamplayer)
        if let Some(d) = self.settings_path.as_ref().and_then(|p| p.parent()) {
            self.scrob.queue_path = Some(d.join(queue::FILE_NAME));
        }
        self.scrob_apply();
    }

    fn scrob_save_creds(&self) {
        if let Some(p) = &self.scrob.creds_path {
            if let Err(e) = self.scrob.creds.save(p) {
                eprintln!("Scrobbling: Zugangsdaten nicht gespeichert: {e}");
            }
        }
    }

    /// Eingeschaltete Dienste mit vollständigen Zugangsdaten.
    pub fn scrob_configs(&self) -> Vec<ServiceConfig> {
        let s = &self.settings.scrobble;
        let c = &self.scrob.creds;
        let mut v = Vec::new();
        if s.listenbrainz && !c.listenbrainz_token.trim().is_empty() {
            v.push(ServiceConfig::ListenBrainz {
                base: listenbrainz::base(),
                token: c.listenbrainz_token.trim().to_owned(),
            });
        }
        for (on, id) in [
            (s.lastfm, ServiceId::LastFm),
            (s.librefm, ServiceId::LibreFm),
        ] {
            let (key, secret, session) = as_creds(c, id);
            if on && !key.is_empty() && !secret.is_empty() && !session.is_empty() {
                v.push(ServiceConfig::Audioscrobbler {
                    id,
                    key,
                    secret,
                    session,
                });
            }
        }
        v
    }

    /// Dienste und Radio-Einstellung übernehmen (startet den Scrobbler bei Bedarf).
    pub(super) fn scrob_apply(&mut self) {
        let cfgs = self.scrob_configs();
        self.scrob.tracker.radio = self.settings.scrobble.radio;
        if self.scrob.scrobbler.is_none() && !cfgs.is_empty() {
            self.scrob.scrobbler = Some(Scrobbler::start(
                Client::new(),
                self.scrob.queue_path.clone(),
            ));
        }
        if let Some(s) = &self.scrob.scrobbler {
            s.set_services(cfgs);
        }
        self.scrob_refresh_page();
    }

    /// Was gerade läuft (ohne ausgeschlossene Ordner).
    fn scrob_observation(&self) -> Option<Observation> {
        let live = self.live.as_ref()?;
        let s = &live.session;
        let (_, info) = s.now_playing()?;
        let playing = match s.state() {
            PlayerState::Playing => true,
            PlayerState::Paused => false,
            PlayerState::Stopped => return None,
        };
        let entry_title = || s.now_playing_entry().and_then(|e| e.title.clone());
        if let Some(st) = crate::radio::status_of(info) {
            let title = st.stream_title.as_ref()?;
            let track = Track {
                artist: st.artist.clone().unwrap_or_default(),
                title: st.title.clone().unwrap_or_default(),
                album: st.station.clone().or_else(entry_title).unwrap_or_default(),
                duration_secs: 0,
            };
            // je Titel im Strom ein Abspielvorgang, wie die MPRIS-Kennung (Y6)
            return Some(Observation {
                key: format!("{}\n{}\n{title}", info.id.0, crate::radio::title_id(info)),
                track,
                stream: true,
                playing,
            });
        }
        if self.settings.scrobble.excluded(&info.path) {
            return None;
        }
        let dur = info
            .duration
            .or_else(|| info.end.map(|e| e.saturating_sub(info.start)))
            .map_or(0, |d| d.as_secs() as u32);
        Some(Observation {
            key: info.id.0.to_string(),
            track: Track {
                artist: info.artist.clone().unwrap_or_default(),
                title: info.title.clone().unwrap_or_default(),
                album: info.album.clone().unwrap_or_default(),
                duration_secs: dur,
            },
            stream: false,
            playing,
        })
    }

    /// Ist ein Takt nötig (Anmeldung im Hintergrund)?
    pub(super) fn scrob_active(&self) -> bool {
        self.scrob.busy.values().any(|b| *b) || self.scrob.lb == LbState::Checking
    }

    /// Takt: Hörzeit, Meldungen, Anmeldung; `true` = neu zeichnen.
    pub(super) fn scrob_tick(&mut self) -> bool {
        let mut changed = self.scrob_poll_auth();
        let Some(_) = self.scrob.scrobbler.as_ref() else {
            return changed;
        };
        if self.scrob_configs().is_empty() {
            return changed;
        }
        let obs = self.scrob_observation();
        let now = self.scrob.now();
        let events = self.scrob.tracker.observe(now, unix_now(), obs);
        let debug = super::debug_enabled();
        if let Some(s) = &self.scrob.scrobbler {
            for e in events {
                match e {
                    Event::NowPlaying(t) => {
                        if debug {
                            eprintln!("Scrobbling: spielt gerade „{}“ – „{}“", t.artist, t.title);
                        }
                        s.now_playing(&t);
                    }
                    Event::Scrobble(l) => {
                        if debug {
                            eprintln!(
                                "Scrobbling: gehört „{}“ – „{}“",
                                l.track.artist, l.track.title
                            );
                        }
                        s.scrobble(l);
                    }
                }
            }
        }
        let notices = self
            .scrob
            .scrobbler
            .as_ref()
            .map(Scrobbler::take_notices)
            .unwrap_or_default();
        for (id, msg) in notices {
            self.notice(
                tr("sc.auth.title"),
                &trf("sc.auth.text", &[("service", id.name()), ("error", &msg)]),
            );
            changed = true;
        }
        changed | self.scrob_refresh_page()
    }

    /// Seite „Scrobbling“ der offenen Einstellungen nachführen; `true` bei Änderung.
    pub(super) fn scrob_refresh_page(&mut self) -> bool {
        let Some(p) = self.prefs.as_ref() else {
            return false;
        };
        let m = self.scrobble_model();
        if p.model.scrobble == m {
            return false;
        }
        if let Some(p) = self.prefs.as_mut() {
            p.model.scrobble = m;
            p.generation += 1;
        }
        true
    }

    /// Werte der Seite „Scrobbling“.
    pub(super) fn scrobble_model(&self) -> ScrobbleModel {
        let c = &self.scrob.creds;
        let status = self
            .scrob
            .scrobbler
            .as_ref()
            .map(Scrobbler::status)
            .unwrap_or_default();
        let failed = |id| status.iter().any(|s| s.id == id && s.auth_failed);
        let lb = if c.listenbrainz_token.trim().is_empty() {
            tr("set.sc.token.enter").to_owned()
        } else {
            match &self.scrob.lb {
                LbState::Checking => tr("set.sc.checking").to_owned(),
                LbState::Invalid(_) => tr("set.sc.token.invalid").to_owned(),
                _ if failed(ServiceId::ListenBrainz) => tr("set.sc.token.invalid").to_owned(),
                LbState::Unknown if !c.listenbrainz_user.is_empty() => {
                    trf("set.sc.token.user", &[("user", &c.listenbrainz_user)])
                }
                LbState::Unknown => tr("set.sc.token.set").to_owned(),
            }
        };
        let keys = if c.lastfm_key.is_empty() || c.lastfm_secret.is_empty() {
            tr("set.sc.keys.enter").to_owned()
        } else {
            tr("set.sc.keys.set").to_owned()
        };
        let account = |id: ServiceId, session: &str, user: &str| -> String {
            if self.scrob.busy.get(&id).copied().unwrap_or(false) {
                tr("set.sc.checking").to_owned()
            } else if !session.is_empty() && failed(id) {
                tr("set.sc.relogin").to_owned()
            } else if !session.is_empty() {
                trf("set.sc.logout", &[("user", user)])
            } else if self.scrob.pending.contains_key(&id) {
                tr("set.sc.finish").to_owned()
            } else if id == ServiceId::LastFm
                && (c.lastfm_key.is_empty() || c.lastfm_secret.is_empty())
            {
                tr("set.sc.keys.first").to_owned()
            } else {
                tr("set.sc.login").to_owned()
            }
        };
        let n = self
            .scrob
            .scrobbler
            .as_ref()
            .map_or(0, Scrobbler::queue_len);
        ScrobbleModel {
            settings: self.settings.scrobble.clone(),
            lb,
            lastfm_keys: keys,
            lastfm: account(ServiceId::LastFm, &c.lastfm_session, &c.lastfm_user),
            librefm: account(ServiceId::LibreFm, &c.librefm_session, &c.librefm_user),
            queue: trf("set.sc.queue.n", &[("n", &n.to_string())]),
            exclude: trf(
                "set.sc.exclude.n",
                &[("n", &self.settings.scrobble.exclude.len().to_string())],
            ),
        }
    }

    /// Bedienung der Seite „Scrobbling“.
    pub(super) fn scrob_action(&mut self, a: ScrobbleAction) {
        match a {
            ScrobbleAction::LbToken => {
                let v = self.scrob.creds.listenbrainz_token.clone();
                self.scrob_ask(SecretField::ListenBrainzToken, &v);
            }
            ScrobbleAction::LastfmKeys => {
                let v = self.scrob.creds.lastfm_key.clone();
                self.scrob_ask(SecretField::LastfmKey, &v);
            }
            ScrobbleAction::Login(id) => self.scrob_login(id),
            ScrobbleAction::Flush => {
                if let Some(s) = &self.scrob.scrobbler {
                    s.flush();
                }
            }
            ScrobbleAction::Exclude => self.start_scrobble_exclude_chooser(),
        }
        self.scrob_refresh_page();
    }

    fn scrob_ask(&mut self, f: SecretField, value: &str) {
        let pos = self.plm.rename.as_ref().and_then(|p| p.pos);
        let mut pane = NamePane::secret(self.form.menu_look(), f, value);
        pane.pos = pos;
        self.plm.rename = Some(pane);
    }

    /// Eingabe aus dem Dialog übernehmen.
    pub(super) fn scrob_secret_entered(&mut self, f: SecretField, value: &str) {
        let v = value.trim().to_owned();
        let c = &mut self.scrob.creds;
        match f {
            SecretField::ListenBrainzToken => {
                c.listenbrainz_token = v.clone();
                c.listenbrainz_user.clear();
                self.scrob.lb = LbState::Unknown;
                if !v.is_empty() {
                    self.scrob.lb = LbState::Checking;
                    let tx = self.scrob.sender();
                    std::thread::spawn(move || {
                        let r = ListenBrainz::new(Client::new(), listenbrainz::base(), v.clone())
                            .validate();
                        let _ = tx.send(AuthMsg::ListenBrainz(v, r));
                    });
                }
            }
            SecretField::LastfmKey => {
                if c.lastfm_key != v {
                    // anderer Schlüssel: alte Sitzung gilt nicht mehr
                    c.lastfm_session.clear();
                    c.lastfm_user.clear();
                }
                c.lastfm_key = v;
                let s = c.lastfm_secret.clone();
                self.scrob_save_creds();
                self.scrob_apply();
                self.scrob_ask(SecretField::LastfmSecret, &s);
                return;
            }
            SecretField::LastfmSecret => {
                if c.lastfm_secret != v {
                    c.lastfm_session.clear();
                    c.lastfm_user.clear();
                }
                c.lastfm_secret = v;
            }
        }
        self.scrob_save_creds();
        self.scrob_apply();
    }

    /// Anmelden, Freigabe abschließen bzw. abmelden.
    fn scrob_login(&mut self, id: ServiceId) {
        if self.scrob.busy.get(&id).copied().unwrap_or(false) {
            return;
        }
        let (key, secret, session) = as_creds(&self.scrob.creds, id);
        let failed = self
            .scrob
            .scrobbler
            .as_ref()
            .is_some_and(|s| s.status().iter().any(|st| st.id == id && st.auth_failed));
        if !session.is_empty() && !failed {
            // abmelden
            match id {
                ServiceId::LibreFm => {
                    self.scrob.creds.librefm_session.clear();
                    self.scrob.creds.librefm_user.clear();
                }
                _ => {
                    self.scrob.creds.lastfm_session.clear();
                    self.scrob.creds.lastfm_user.clear();
                }
            }
            self.scrob_save_creds();
            self.scrob_apply();
            return;
        }
        if key.is_empty() || secret.is_empty() {
            let v = self.scrob.creds.lastfm_key.clone();
            self.scrob_ask(SecretField::LastfmKey, &v);
            return;
        }
        let api = Audioscrobbler::new(Client::new(), id, &key, &secret, "");
        let tx = self.scrob.sender();
        self.scrob.busy.insert(id, true);
        match self.scrob.pending.get(&id).cloned() {
            Some(token) => {
                std::thread::spawn(move || {
                    let _ = tx.send(AuthMsg::Session(id, api.get_session(&token)));
                });
            }
            None => {
                std::thread::spawn(move || {
                    let r = api.get_token().map(|t| {
                        let url = api.auth_url(&t);
                        (t, url)
                    });
                    let _ = tx.send(AuthMsg::Token(id, r));
                });
            }
        }
    }

    /// Antworten der Anmeldung übernehmen; `true` bei Änderung.
    fn scrob_poll_auth(&mut self) -> bool {
        let mut msgs = Vec::new();
        if let Some((_, rx)) = &self.scrob.chan {
            while let Ok(m) = rx.try_recv() {
                msgs.push(m);
            }
        }
        if msgs.is_empty() {
            return false;
        }
        for m in msgs {
            match m {
                AuthMsg::ListenBrainz(token, r) => {
                    if self.scrob.creds.listenbrainz_token != token {
                        continue;
                    }
                    match r {
                        Ok(user) => {
                            self.scrob.creds.listenbrainz_user = user;
                            self.scrob.lb = LbState::Unknown;
                            self.scrob_save_creds();
                        }
                        Err(e) if e.kind == ErrorKind::Auth => {
                            self.scrob.lb = LbState::Invalid(e.message)
                        }
                        // ohne Netz: Token bleibt ungeprüft
                        Err(_) => self.scrob.lb = LbState::Unknown,
                    }
                }
                AuthMsg::Token(id, r) => {
                    self.scrob.busy.insert(id, false);
                    match r {
                        Ok((token, url)) => {
                            self.scrob.pending.insert(id, token);
                            if self.scrob.open_browser {
                                let _ = std::process::Command::new("xdg-open")
                                    .arg(&url)
                                    .spawn()
                                    .map(|mut c| std::thread::spawn(move || c.wait()));
                            }
                            self.notice(
                                tr("sc.login.title"),
                                &trf("sc.login.text", &[("service", id.name()), ("url", &url)]),
                            );
                        }
                        Err(e) => self.notice(
                            tr("sc.login.title"),
                            &trf(
                                "sc.login.failed",
                                &[("service", id.name()), ("error", &e.message)],
                            ),
                        ),
                    }
                }
                AuthMsg::Session(id, r) => {
                    self.scrob.busy.insert(id, false);
                    match r {
                        Ok((sk, user)) => {
                            self.scrob.pending.remove(&id);
                            let c = &mut self.scrob.creds;
                            match id {
                                ServiceId::LibreFm => {
                                    c.librefm_session = sk;
                                    c.librefm_user = user;
                                }
                                _ => {
                                    c.lastfm_session = sk;
                                    c.lastfm_user = user;
                                }
                            }
                            self.scrob.note.remove(&id);
                            self.scrob_save_creds();
                            self.scrob_apply();
                        }
                        Err(e) => {
                            // nicht freigegeben (14) bleibt wartend, sonst neu beginnen
                            if !e.message.starts_with("14:") {
                                self.scrob.pending.remove(&id);
                            }
                            self.notice(
                                tr("sc.login.title"),
                                &trf(
                                    "sc.login.failed",
                                    &[("service", id.name()), ("error", &e.message)],
                                ),
                            );
                        }
                    }
                }
            }
        }
        self.scrob_refresh_page();
        true
    }

    /// Ordner aus der Ordnerauswahl aus- bzw. wieder einschließen.
    pub(super) fn scrob_exclude(&mut self, dir: &std::path::Path) -> bool {
        self.settings
            .scrobble
            .toggle_exclude(&dir.display().to_string());
        self.save_settings();
        self.scrob_refresh_page();
        true
    }
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};

    use jam_audio::Player;
    use jam_core::AudioSpec;
    use jam_render::window::WindowContent;
    use jam_session::settings::Settings;
    use jam_session::Session;

    use super::super::tests_support::wav;
    use super::super::{load_skin, MAIN_FORM};
    use super::*;
    use crate::testskin;

    /// Attrappe von ListenBrainz (Token „gut“): merkt sich die Rümpfe.
    fn mock() -> (String, Arc<Mutex<Vec<String>>>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let log = Arc::new(Mutex::new(Vec::new()));
        let lg = log.clone();
        std::thread::spawn(move || {
            for s in l.incoming() {
                let Ok(mut s) = s else { continue };
                let mut rd = BufReader::new(s.try_clone().unwrap());
                let mut head = Vec::new();
                loop {
                    let mut line = String::new();
                    if rd.read_line(&mut line).unwrap_or(0) == 0 || line.trim().is_empty() {
                        break;
                    }
                    head.push(line);
                }
                let len: usize = head
                    .iter()
                    .find_map(|l| {
                        l.to_ascii_lowercase()
                            .strip_prefix("content-length:")
                            .map(|v| v.trim().parse().unwrap_or(0))
                    })
                    .unwrap_or(0);
                let mut body = vec![0; len];
                let _ = rd.read_exact(&mut body);
                let ok = head.iter().any(|l| l.trim() == "Authorization: Token gut");
                let first = head.first().cloned().unwrap_or_default();
                let reply = if first.contains("validate-token") {
                    if ok {
                        r#"{"valid":true,"user_name":"nutzer"}"#
                    } else {
                        r#"{"valid":false,"message":"Token invalid."}"#
                    }
                } else if ok {
                    lg.lock()
                        .unwrap()
                        .push(String::from_utf8_lossy(&body).into_owned());
                    r#"{"status":"ok"}"#
                } else {
                    r#"{"error":"Invalid authorization token."}"#
                };
                let status = if ok || first.contains("validate-token") {
                    200
                } else {
                    401
                };
                let _ = write!(
                    s,
                    "HTTP/1.0 {status} X\r\nContent-Length: {}\r\n\r\n{reply}",
                    reply.len()
                );
            }
        });
        (base, log)
    }

    /// Fenster mit Sitzung und einem 60-s-Titel mit Tags; Einstellungen ohne Datei.
    fn window(tag: &str) -> (FormWindow, PathBuf) {
        let dir = std::env::temp_dir().join(format!("jam-y4-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (player, pipe) = Player::offline(AudioSpec::new(8000, 1));
        std::mem::forget(pipe);
        player.set_volume(0.0);
        let mut session = Session::new(player, 1);
        let id = session.playlists.create("Default");
        let p = dir.join("lied.wav");
        wav(&p, 8000, 600, "Lied");
        session
            .playlists
            .get_mut(id)
            .unwrap()
            .add(vec![jam_playlist::Entry::file(p)])
            .unwrap();
        let (skin, _) = load_skin(&testskin::acs5_forms()).unwrap();
        let mut win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        win.attach(session);
        win.scrob.queue_path = None;
        win.scrob.open_browser = false;
        (win, dir)
    }

    /// Token eingeben (geprüft), Dienst ein, „spielt gerade“; Anmeldefehler einmal als Hinweis.
    #[test]
    fn listenbrainz_token_model_and_auth_notice() {
        let (base, log) = mock();
        std::env::set_var(listenbrainz::ENV_BASE, &base);
        let (mut win, dir) = window("lb");
        let mut s = Settings::default();
        s.scrobble.listenbrainz = true;
        win.set_settings(s, None);
        assert!(win.scrob_configs().is_empty(), "ohne Token kein Dienst");
        assert_eq!(win.scrobble_model().lb, tr("set.sc.token.enter"));
        win.scrob_secret_entered(SecretField::ListenBrainzToken, " gut ");
        let t = Instant::now();
        while win.scrob.lb == LbState::Checking {
            win.scrob_tick();
            assert!(t.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(win.scrob.creds.listenbrainz_user, "nutzer");
        assert_eq!(
            win.scrobble_model().lb,
            trf("set.sc.token.user", &[("user", "nutzer")])
        );
        assert_eq!(win.scrob_configs().len(), 1);
        // falsches Token: als ungültig erkannt
        win.scrob_secret_entered(SecretField::ListenBrainzToken, "falsch");
        let t = Instant::now();
        while win.scrob.lb == LbState::Checking {
            win.scrob_tick();
            assert!(t.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(win.scrobble_model().lb, tr("set.sc.token.invalid"));
        // Scrobbler mit falschem Token: Anmeldefehler einmal als Hinweis
        win.scrob
            .scrobbler
            .as_ref()
            .unwrap()
            .scrobble(jam_net::scrobble::Listen {
                track: Track {
                    artist: "A".into(),
                    title: "B".into(),
                    ..Track::default()
                },
                listened_at: 1_700_000_000,
            });
        let t = Instant::now();
        while win.msg_purpose().is_none() {
            win.scrob_tick();
            assert!(t.elapsed() < Duration::from_secs(10), "kein Hinweis");
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(log.lock().unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Ausschluss nach Ordner, Radio aus: keine Beobachtung.
    #[test]
    fn exclusions_and_observation() {
        let (mut win, dir) = window("ex");
        win.session().unwrap().play();
        win.render((120, 250));
        let t = Instant::now();
        while win.scrob_observation().is_none() {
            win.session().unwrap().poll();
            assert!(t.elapsed() < Duration::from_secs(10), "spielt nicht");
            std::thread::sleep(Duration::from_millis(20));
        }
        let o = win.scrob_observation().unwrap();
        assert_eq!(o.track.title, "Lied");
        assert_eq!(o.track.duration_secs, 60);
        assert!(!o.stream);
        win.scrob_exclude(&dir);
        assert!(win.scrob_observation().is_none());
        assert_eq!(
            win.scrobble_model().exclude,
            trf("set.sc.exclude.n", &[("n", "1")])
        );
        win.scrob_exclude(&dir);
        assert!(win.scrob_observation().is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
