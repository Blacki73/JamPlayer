//! Senden im Hintergrund (Y4).
//!
//! [`Scrobbler`] hält die Warteschlange und einen Thread, der je Dienst stapelweise sendet
//! ([`listenbrainz::MAX_BATCH`], [`audioscrobbler::MAX_BATCH`]). Fehlerarten:
//! - **Netz** (auch Überlastung, Ratenbegrenzung): Einträge bleiben, nächster Versuch nach
//!   einer Wartezeit, die sich bis [`MAX_BACKOFF`] verdoppelt; „Jetzt senden“ versucht sofort.
//! - **Anmeldung:** Der Dienst hält an, bis sich seine Zugangsdaten ändern; ein Hinweis
//!   ([`Scrobbler::take_notices`]) entsteht einmal.
//! - **Ungültig:** Die Einträge werden verworfen (der Dienst nimmt sie nie an).
//!
//! „Spielt gerade“ wird nicht gespeichert: geht es nicht hinaus, verfällt es.

use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use super::audioscrobbler::{self, Audioscrobbler};
use super::listenbrainz::{self, ListenBrainz};
use super::queue::{Entry, Queue};
use super::{ErrorKind, Listen, ScrobbleError, ServiceId, Track};
use crate::http::Client;

/// Erste Wartezeit nach einem Netzfehler.
pub const BACKOFF: Duration = Duration::from_secs(30);
/// Längste Wartezeit.
pub const MAX_BACKOFF: Duration = Duration::from_secs(3600);

/// Zugang zu einem Dienst.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServiceConfig {
    ListenBrainz {
        base: String,
        token: String,
    },
    Audioscrobbler {
        id: ServiceId,
        key: String,
        secret: String,
        session: String,
    },
}

impl ServiceConfig {
    pub fn id(&self) -> ServiceId {
        match self {
            ServiceConfig::ListenBrainz { .. } => ServiceId::ListenBrainz,
            ServiceConfig::Audioscrobbler { id, .. } => *id,
        }
    }
}

/// Zustand eines Dienstes für die Anzeige.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceStatus {
    pub id: ServiceId,
    /// wartende Einträge
    pub pending: usize,
    /// angehalten wegen ungültiger Anmeldung
    pub auth_failed: bool,
    pub last_error: Option<String>,
    /// gesendete Scrobbles (seit dem Start)
    pub sent: u64,
    /// nächster Versuch nach einem Netzfehler
    pub retry_in: Option<Duration>,
}

struct Svc {
    cfg: ServiceConfig,
    auth_failed: bool,
    backoff: Duration,
    due: Instant,
    last_error: Option<String>,
    sent: u64,
}

struct Shared {
    queue: Queue,
    svcs: Vec<Svc>,
    now_playing: Vec<(ServiceConfig, Track)>,
    notices: Vec<(ServiceId, String)>,
    stop: bool,
    wake: bool,
    /// laufende Sendungen (Tests: warten, bis alles erledigt ist)
    busy: usize,
}

type Inner = Arc<(Mutex<Shared>, Condvar)>;

/// Senden im Hintergrund (siehe Moduldoku).
pub struct Scrobbler {
    inner: Inner,
}

fn debug(msg: &str) {
    if std::env::var_os("JAMPLAYER_DEBUG").is_some() {
        eprintln!("Scrobbling: {msg}");
    }
}

/// Stapel senden.
fn send(client: &Client, cfg: &ServiceConfig, batch: &[Entry]) -> Result<u32, ScrobbleError> {
    let listens: Vec<Listen> = batch.iter().map(|e| e.listen.clone()).collect();
    match cfg {
        ServiceConfig::ListenBrainz { base, token } => {
            ListenBrainz::new(client.clone(), base.clone(), token.clone())
                .submit(&listens)
                .map(|_| 0)
        }
        ServiceConfig::Audioscrobbler {
            id,
            key,
            secret,
            session,
        } => Audioscrobbler::new(client.clone(), *id, key, secret, session)
            .scrobble(&listens)
            .map(|(_, ignored)| ignored),
    }
}

fn send_now_playing(client: &Client, cfg: &ServiceConfig, t: &Track) -> Result<(), ScrobbleError> {
    match cfg {
        ServiceConfig::ListenBrainz { base, token } => {
            ListenBrainz::new(client.clone(), base.clone(), token.clone()).now_playing(t)
        }
        ServiceConfig::Audioscrobbler {
            id,
            key,
            secret,
            session,
        } => Audioscrobbler::new(client.clone(), *id, key, secret, session).now_playing(t),
    }
}

fn batch_size(id: ServiceId) -> usize {
    match id {
        ServiceId::ListenBrainz => listenbrainz::MAX_BATCH,
        _ => audioscrobbler::MAX_BATCH,
    }
}

impl Shared {
    fn svc(&mut self, id: ServiceId) -> Option<&mut Svc> {
        self.svcs.iter_mut().find(|s| s.cfg.id() == id)
    }

    /// Anmeldefehler: anhalten, einmal melden.
    fn auth_failed(&mut self, id: ServiceId, e: &ScrobbleError) {
        if let Some(s) = self.svc(id) {
            s.last_error = Some(e.message.clone());
            if !s.auth_failed {
                s.auth_failed = true;
                self.notices.push((id, e.message.clone()));
            }
        }
    }

    fn save(&self) {
        if let Err(e) = self.queue.save() {
            eprintln!("Scrobbling: Warteschlange nicht gespeichert: {e}");
        }
    }
}

impl Scrobbler {
    /// Mit der Warteschlange in `queue` (`None` = nur im Speicher) und der Vorgabe
    /// [`BACKOFF`].
    pub fn start(client: Client, queue: Option<PathBuf>) -> Scrobbler {
        Scrobbler::with_backoff(client, queue, BACKOFF)
    }

    /// Wie [`Scrobbler::start`] mit eigener erster Wartezeit (Tests).
    pub fn with_backoff(client: Client, queue: Option<PathBuf>, first: Duration) -> Scrobbler {
        let inner: Inner = Arc::new((
            Mutex::new(Shared {
                queue: Queue::load(queue),
                svcs: Vec::new(),
                now_playing: Vec::new(),
                notices: Vec::new(),
                stop: false,
                wake: false,
                busy: 0,
            }),
            Condvar::new(),
        ));
        let th = inner.clone();
        std::thread::Builder::new()
            .name("scrobble".into())
            .spawn(move || run(th, client, first))
            .ok();
        Scrobbler { inner }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Shared> {
        self.inner.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn wake(&self, mut g: std::sync::MutexGuard<'_, Shared>) {
        g.wake = true;
        drop(g);
        self.inner.1.notify_all();
    }

    /// Eingeschaltete Dienste mit Zugangsdaten; bei geänderten Daten gilt ein Dienst wieder
    /// als angemeldet.
    pub fn set_services(&self, cfgs: Vec<ServiceConfig>) {
        let mut g = self.lock();
        let now = Instant::now();
        let mut old: Vec<Svc> = std::mem::take(&mut g.svcs);
        for cfg in cfgs {
            let keep = old.iter().position(|s| s.cfg == cfg).map(|k| old.remove(k));
            g.svcs.push(keep.unwrap_or(Svc {
                cfg,
                auth_failed: false,
                backoff: Duration::ZERO,
                due: now,
                last_error: None,
                sent: 0,
            }));
        }
        self.wake(g);
    }

    /// Eingeschaltete Dienste.
    pub fn services(&self) -> Vec<ServiceId> {
        self.lock().svcs.iter().map(|s| s.cfg.id()).collect()
    }

    /// „Spielt gerade“ an alle angemeldeten Dienste.
    pub fn now_playing(&self, t: &Track) {
        let mut g = self.lock();
        let np: Vec<(ServiceConfig, Track)> = g
            .svcs
            .iter()
            .filter(|s| !s.auth_failed)
            .map(|s| (s.cfg.clone(), t.clone()))
            .collect();
        g.now_playing.extend(np);
        self.wake(g);
    }

    /// Gehörten Titel für alle eingeschalteten Dienste vormerken (sofort gespeichert).
    pub fn scrobble(&self, l: Listen) {
        let mut g = self.lock();
        let ids: Vec<ServiceId> = g.svcs.iter().map(|s| s.cfg.id()).collect();
        if ids.is_empty() {
            return;
        }
        for id in ids {
            g.queue.push(id, l.clone());
        }
        g.save();
        self.wake(g);
    }

    /// Sofort senden (Wartezeiten aufheben).
    pub fn flush(&self) {
        let mut g = self.lock();
        let now = Instant::now();
        for s in &mut g.svcs {
            s.due = now;
            s.backoff = Duration::ZERO;
        }
        self.wake(g);
    }

    /// Größe der Warteschlange.
    pub fn queue_len(&self) -> usize {
        self.lock().queue.len()
    }

    /// Zustand je eingeschaltetem Dienst.
    pub fn status(&self) -> Vec<ServiceStatus> {
        let g = self.lock();
        let now = Instant::now();
        g.svcs
            .iter()
            .map(|s| {
                let id = s.cfg.id();
                ServiceStatus {
                    id,
                    pending: g.queue.count(id),
                    auth_failed: s.auth_failed,
                    last_error: s.last_error.clone(),
                    sent: s.sent,
                    retry_in: (s.backoff > Duration::ZERO && s.due > now).then(|| s.due - now),
                }
            })
            .collect()
    }

    /// Neue Hinweise zu Anmeldefehlern (je Fehlerfall einmal).
    pub fn take_notices(&self) -> Vec<(ServiceId, String)> {
        std::mem::take(&mut self.lock().notices)
    }

    /// Nichts mehr zu tun (alles gesendet oder wartend/angehalten)? Für Tests.
    pub fn idle(&self) -> bool {
        let g = self.lock();
        let now = Instant::now();
        g.busy == 0
            && !g.wake
            && g.now_playing.is_empty()
            && g.svcs
                .iter()
                .all(|s| s.auth_failed || s.due > now || g.queue.count(s.cfg.id()) == 0)
    }
}

impl Drop for Scrobbler {
    fn drop(&mut self) {
        let mut g = self.lock();
        g.stop = true;
        drop(g);
        self.inner.1.notify_all();
    }
}

fn run(inner: Inner, client: Client, first: Duration) {
    let (lock, cv) = (&inner.0, &inner.1);
    let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
    loop {
        if g.stop {
            return;
        }
        let now = Instant::now();
        let due: Vec<(ServiceConfig, Vec<Entry>)> = g
            .svcs
            .iter()
            .filter(|s| !s.auth_failed && s.due <= now)
            .map(|s| {
                let id = s.cfg.id();
                (s.cfg.clone(), g.queue.batch(id, batch_size(id)))
            })
            .filter(|(_, b)| !b.is_empty())
            .collect();
        let np = std::mem::take(&mut g.now_playing);
        if due.is_empty() && np.is_empty() {
            // schlafen bis zur nächsten fälligen Wartezeit (höchstens 60 s) oder bis Arbeit kommt
            let next = g
                .svcs
                .iter()
                .filter(|s| !s.auth_failed && g.queue.count(s.cfg.id()) > 0)
                .map(|s| s.due.saturating_duration_since(now))
                .min()
                .unwrap_or(Duration::from_secs(60))
                .clamp(Duration::from_millis(10), Duration::from_secs(60));
            g.wake = false;
            g = cv
                .wait_timeout_while(g, next, |s| !s.wake && !s.stop)
                .map(|r| r.0)
                .unwrap_or_else(|e| e.into_inner().0);
            continue;
        }
        g.wake = false;
        g.busy += 1;
        drop(g);
        let mut results = Vec::new();
        for (cfg, t) in &np {
            let r = send_now_playing(&client, cfg, t);
            match &r {
                Ok(()) => debug(&format!("{}: spielt gerade „{}“", cfg.id().name(), t.title)),
                Err(e) => debug(&format!(
                    "{}: spielt gerade nicht gesendet: {e}",
                    cfg.id().name()
                )),
            }
            if let Err(e) = r.filter_auth() {
                results.push((cfg.id(), Vec::new(), Err(e)));
            }
        }
        for (cfg, batch) in due {
            let r = send(&client, &cfg, &batch);
            match &r {
                Ok(_) => debug(&format!("{}: {} gesendet", cfg.id().name(), batch.len())),
                Err(e) => debug(&format!(
                    "{}: nicht gesendet ({:?}): {e}",
                    cfg.id().name(),
                    e.kind
                )),
            }
            results.push((cfg.id(), batch.iter().map(|e| e.id).collect(), r));
        }
        g = lock.lock().unwrap_or_else(|e| e.into_inner());
        g.busy -= 1;
        let now = Instant::now();
        let mut changed = false;
        for (id, ids, r) in results {
            match r {
                Ok(ignored) => {
                    g.queue.remove(&ids);
                    changed = true;
                    if let Some(s) = g.svc(id) {
                        s.sent += ids.len() as u64;
                        s.backoff = Duration::ZERO;
                        s.last_error = (ignored > 0).then(|| format!("{ignored} ignoriert"));
                    }
                }
                Err(e) => match e.kind {
                    ErrorKind::Auth => g.auth_failed(id, &e),
                    ErrorKind::Invalid => {
                        g.queue.remove(&ids);
                        changed = true;
                        if let Some(s) = g.svc(id) {
                            s.last_error = Some(e.message.clone());
                        }
                    }
                    ErrorKind::Network => {
                        if let Some(s) = g.svc(id) {
                            s.backoff = if s.backoff.is_zero() {
                                first
                            } else {
                                (s.backoff * 2).min(MAX_BACKOFF)
                            };
                            s.due = now + s.backoff;
                            s.last_error = Some(e.message.clone());
                        }
                    }
                },
            }
        }
        if changed {
            g.save();
        }
    }
}

/// Bei „spielt gerade“ zählen nur Anmeldefehler.
trait FilterAuth {
    fn filter_auth(self) -> Result<(), ScrobbleError>;
}

impl FilterAuth for Result<(), ScrobbleError> {
    fn filter_auth(self) -> Result<(), ScrobbleError> {
        match self {
            Err(e) if e.kind == ErrorKind::Auth => Err(e),
            _ => Ok(()),
        }
    }
}
