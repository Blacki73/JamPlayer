//! Internetradio (Y1): öffnet `http(s)://`-Adressen für die Engine ([`StreamOpener`]).
//!
//! - Anfrage mit `Icy-MetaData: 1`; `icy-metaint` trennt die Metadaten heraus
//!   ([`crate::icy`]), `StreamTitle` wird Interpret/Titel. `icy-name`, `icy-genre`, `icy-br`
//!   geben Sender, Genre und Bitrate.
//! - Zeigt die Adresse auf eine Playlist (`.pls`, `.m3u`, `.m3u8`, `.xspf` oder passender
//!   `Content-Type`), wird sie gelesen und die erste erreichbare Adresse daraus geöffnet
//!   (höchstens drei Stufen).
//! - Ein Netzthread füllt einen Ringpuffer von N Sekunden (nach `icy-br`, sonst 256 kbit/s);
//!   der Dekoder liest daraus. Läuft der Puffer leer, wartet der Leser, bis er wieder halb voll
//!   ist. Bricht die Verbindung ab, wird mit wachsendem Abstand (0,5 s, 1 s, 2 s …) neu
//!   verbunden, höchstens `retries`-mal hintereinander; danach endet der Strom.

use std::collections::{HashMap, VecDeque};
use std::io::{self, Read};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;

use jam_audio::{OpenedStream, StreamOpener};
use jam_playlist::formats::{self, Format};
use jam_playlist::Location;

use crate::http::{Client, HttpError, Response};
use crate::icy::{split_title, IcyReader};

/// Größte Playlist, die beim Auflösen gelesen wird.
const MAX_PLAYLIST: usize = 1 << 20;
/// Höchstens so viele Playlists ineinander.
const MAX_DEPTH: usize = 3;
/// Annahme ohne `icy-br` (kbit/s).
const DEFAULT_KBPS: u32 = 256;

/// Einstellungen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RadioSettings {
    /// Puffer in Sekunden
    pub buffer_secs: u32,
    /// Neue Verbindungsversuche hintereinander
    pub retries: u32,
    /// Wartezeit vor dem ersten neuen Versuch (verdoppelt sich je Versuch)
    pub backoff: Duration,
}

impl Default for RadioSettings {
    fn default() -> Self {
        RadioSettings {
            buffer_secs: 5,
            retries: 5,
            backoff: Duration::from_millis(500),
        }
    }
}

/// Verbindungszustand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LinkState {
    #[default]
    Connected,
    /// neuer Versuch Nr. n
    Reconnecting(u32),
    /// Strom zu Ende (nach allen Versuchen oder geschlossen)
    Ended,
}

/// Zustand eines laufenden Stroms (für die Anzeige).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StreamStatus {
    /// geöffnete Adresse (nach Playlist und Weiterleitungen)
    pub url: String,
    /// `icy-name`
    pub station: Option<String>,
    /// `icy-genre`
    pub genre: Option<String>,
    /// `icy-br` (kbit/s)
    pub bitrate_kbps: Option<u32>,
    /// `StreamTitle` wie gesendet
    pub stream_title: Option<String>,
    /// daraus (Trennung am ersten „ - “)
    pub artist: Option<String>,
    pub title: Option<String>,
    /// zählt jeden neuen `StreamTitle`
    pub title_changes: u64,
    /// Füllstand des Puffers in Prozent
    pub buffer_percent: u8,
    /// erfolgreiche neue Verbindungen
    pub reconnects: u32,
    pub state: LinkState,
}

struct Ring {
    data: VecDeque<u8>,
    cap: usize,
    ended: bool,
    /// schon gelesen (danach heißt „leer“: neu puffern)
    started: bool,
    /// wartet nach Leerlauf auf halben Puffer
    refill: bool,
}

struct Shared {
    ring: Mutex<Ring>,
    cond: Condvar,
    closed: AtomicBool,
    status: Arc<Mutex<StreamStatus>>,
    /// Nutzbytes in den Puffer geschrieben bzw. vom Dekoder gelesen
    pushed: AtomicU64,
    consumed: AtomicU64,
    /// `StreamTitle` mit Lage im Strom: gilt, sobald der Dekoder bis dorthin gelesen hat
    titles: Mutex<VecDeque<(u64, String)>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl Shared {
    fn close(&self) {
        self.closed.store(true, Ordering::Release);
        self.cond.notify_all();
    }

    fn is_closed(&self) -> bool {
        self.closed.load(Ordering::Acquire)
    }

    fn end(&self) {
        lock(&self.ring).ended = true;
        lock(&self.status).state = LinkState::Ended;
        self.cond.notify_all();
    }

    /// Bytes anhängen; wartet, solange der Puffer voll ist. `false`, wenn geschlossen.
    fn push(&self, mut data: &[u8]) -> bool {
        let mut g = lock(&self.ring);
        while !data.is_empty() {
            if self.is_closed() {
                return false;
            }
            let free = g.cap.saturating_sub(g.data.len());
            if free == 0 {
                g = self
                    .cond
                    .wait_timeout(g, Duration::from_millis(200))
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .0;
                continue;
            }
            let n = free.min(data.len());
            g.data.extend(&data[..n]);
            self.pushed.fetch_add(n as u64, Ordering::AcqRel);
            data = &data[n..];
            self.cond.notify_all();
        }
        true
    }

    /// Titel übernehmen, deren Lage der Dekoder erreicht hat.
    fn apply_titles(&self) {
        let at = self.consumed.load(Ordering::Acquire);
        let mut q = lock(&self.titles);
        while q.front().is_some_and(|(p, _)| *p <= at) {
            let (_, t) = q.pop_front().expect("geprüft");
            let mut st = lock(&self.status);
            if st.stream_title.as_deref() == Some(t.as_str()) {
                continue;
            }
            if std::env::var_os("JAMPLAYER_DEBUG").is_some() {
                eprintln!("Radio: Titel „{t}“");
            }
            let (a, ti) = split_title(&t);
            st.artist = a;
            st.title = ti;
            st.stream_title = Some(t);
            st.title_changes += 1;
        }
    }

    fn percent(&self) -> u8 {
        let g = lock(&self.ring);
        (g.data.len() * 100 / g.cap.max(1)).min(100) as u8
    }
}

/// Leser des Dekoders: blockiert, bis Daten da sind.
struct RingReader(Arc<Shared>);

impl Read for RingReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let s = &self.0;
        let mut g = lock(&s.ring);
        loop {
            if s.is_closed() {
                return Ok(0);
            }
            if g.refill && (g.data.len() >= g.cap / 2 || g.ended) {
                g.refill = false;
            }
            if !g.refill && !g.data.is_empty() {
                break;
            }
            if g.data.is_empty() && g.ended {
                return Ok(0);
            }
            if g.data.is_empty() && g.started {
                g.refill = true;
            }
            g = s
                .cond
                .wait_timeout(g, Duration::from_millis(200))
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .0;
        }
        let n = buf.len().min(g.data.len());
        for (d, b) in buf[..n].iter_mut().zip(g.data.drain(..n)) {
            *d = b;
        }
        g.started = true;
        drop(g);
        s.consumed.fetch_add(n as u64, Ordering::AcqRel);
        s.apply_titles();
        s.cond.notify_all();
        Ok(n)
    }
}

type Streams = Arc<Mutex<HashMap<u64, Arc<Shared>>>>;

/// Öffnet Radio-Adressen für die Engine und hält den Zustand der laufenden Ströme.
pub struct Radio {
    client: Client,
    settings: Mutex<RadioSettings>,
    streams: Streams,
}

impl Radio {
    pub fn new(client: Client) -> Radio {
        Radio {
            client,
            settings: Mutex::new(RadioSettings::default()),
            streams: Arc::default(),
        }
    }

    pub fn set_settings(&self, s: RadioSettings) {
        *lock(&self.settings) = s;
    }

    pub fn settings(&self) -> RadioSettings {
        *lock(&self.settings)
    }

    /// Zustand des Stroms zur Quelle `tag` (solange er offen ist).
    pub fn status(&self, tag: u64) -> Option<StreamStatus> {
        let s = lock(&self.streams).get(&tag)?.clone();
        let mut st = lock(&s.status).clone();
        st.buffer_percent = s.percent();
        Some(st)
    }

    /// Antwort für `url`; Playlists werden aufgelöst.
    fn connect(&self, url: &str, depth: usize) -> Result<Response, String> {
        let r = self
            .client
            .get(url, &[("Icy-MetaData", "1")])
            .map_err(|e| format!("{url}: {e}"))?;
        let Some(fmt) = playlist_format(&r) else {
            return Ok(r);
        };
        if depth >= MAX_DEPTH {
            return Err(format!("{url}: zu viele Playlists ineinander"));
        }
        let bytes = r
            .read_body(MAX_PLAYLIST)
            .map_err(|e: HttpError| format!("{url}: {e}"))?;
        let text = jam_playlist::text::decode(&bytes, jam_playlist::text::DEFAULT_FALLBACK);
        let entries = formats::parse(fmt, &text, Path::new("")).unwrap_or_default();
        let mut last = format!("{url}: Playlist ohne Netzadresse");
        for e in entries {
            if let Some(Location::Url(u)) = e.location {
                match self.connect(&u, depth + 1) {
                    Ok(r) => return Ok(r),
                    Err(e) => last = e,
                }
            }
        }
        Err(last)
    }
}

impl StreamOpener for Radio {
    fn open(&self, url: &str, tag: u64) -> Result<OpenedStream, String> {
        let r = self.connect(url, 0)?;
        let settings = self.settings();
        let kbps = r
            .header("icy-br")
            .and_then(|v| v.split(',').next()?.trim().parse::<u32>().ok())
            .filter(|&b| b > 0);
        let cap =
            (kbps.unwrap_or(DEFAULT_KBPS) as usize * 125 * settings.buffer_secs.max(1) as usize)
                .max(64 * 1024);
        let (ext, mime) = media_type(&r);
        let shared = Arc::new(Shared {
            ring: Mutex::new(Ring {
                data: VecDeque::with_capacity(cap),
                cap,
                ended: false,
                started: false,
                refill: false,
            }),
            cond: Condvar::new(),
            closed: AtomicBool::new(false),
            pushed: AtomicU64::new(0),
            consumed: AtomicU64::new(0),
            titles: Mutex::new(VecDeque::new()),
            status: Arc::new(Mutex::new(StreamStatus {
                url: r.url.to_string(),
                bitrate_kbps: kbps,
                ..StreamStatus::default()
            })),
        });
        let prev = lock(&self.streams).insert(tag, shared.clone());
        if let Some(p) = prev {
            p.close();
        }
        let client = self.client.clone();
        let s2 = shared.clone();
        std::thread::Builder::new()
            .name("jam-net-radio".into())
            .spawn(move || pump(&client, r, s2, settings))
            .map_err(|e| e.to_string())?;
        let streams = self.streams.clone();
        let s3 = shared.clone();
        let close = Arc::new(move || {
            s3.close();
            let mut m = lock(&streams);
            if m.get(&tag).is_some_and(|x| Arc::ptr_eq(x, &s3)) {
                m.remove(&tag);
            }
        });
        Ok(OpenedStream {
            reader: Box::new(RingReader(shared)),
            ext,
            mime,
            close,
        })
    }
}

/// Liest die Verbindung in den Puffer; verbindet nach Abbrüchen neu.
fn pump(client: &Client, first: Response, shared: Arc<Shared>, settings: RadioSettings) {
    let url = first.url.to_string();
    let debug = std::env::var_os("JAMPLAYER_DEBUG").is_some();
    let mut next = Some(first);
    let mut attempt = 0u32;
    loop {
        if shared.is_closed() {
            break;
        }
        let r = match next.take() {
            Some(r) => r,
            None => {
                attempt += 1;
                if attempt > settings.retries {
                    eprintln!("Radio: {url} nicht mehr erreichbar");
                    break;
                }
                lock(&shared.status).state = LinkState::Reconnecting(attempt);
                let wait = settings.backoff * 2u32.saturating_pow(attempt - 1).min(64);
                if !sleep_unless_closed(&shared, wait) {
                    break;
                }
                match client.get(&url, &[("Icy-MetaData", "1")]) {
                    Ok(r) => {
                        lock(&shared.status).reconnects += 1;
                        if debug {
                            eprintln!("Radio: neu verbunden (Versuch {attempt})");
                        }
                        r
                    }
                    Err(e) => {
                        eprintln!(
                            "Radio: Versuch {attempt}/{} fehlgeschlagen: {e}",
                            settings.retries
                        );
                        continue;
                    }
                }
            }
        };
        {
            let mut st = lock(&shared.status);
            st.state = LinkState::Connected;
            let text = |n: &str| r.header(n).map(str::to_owned).filter(|s| !s.is_empty());
            st.station = text("icy-name").or(st.station.take());
            st.genre = text("icy-genre").or(st.genre.take());
        }
        let metaint = r
            .header("icy-metaint")
            .and_then(|v| v.trim().parse::<usize>().ok())
            .unwrap_or(0);
        let mut rd = IcyReader::new(r.body, metaint, meta_callback(shared.clone()));
        let mut buf = [0u8; 8192];
        loop {
            if shared.is_closed() {
                return;
            }
            match rd.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    attempt = 0;
                    if !shared.push(&buf[..n]) {
                        return;
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => {
                    if debug {
                        eprintln!("Radio: Lesefehler: {e}");
                    }
                    break;
                }
            }
        }
        if !shared.is_closed() {
            eprintln!("Radio: Verbindung zu {url} unterbrochen");
        }
    }
    shared.end();
}

/// Rückruf für ICY-Metadaten: neuer `StreamTitle` mit seiner Lage im Strom (alle Nutzbytes
/// davor sind schon im Puffer).
fn meta_callback(shared: Arc<Shared>) -> Box<dyn FnMut(crate::icy::IcyMeta) + Send + Sync> {
    Box::new(move |m| {
        let Some(t) = m.title else {
            return;
        };
        let at = shared.pushed.load(Ordering::Acquire);
        lock(&shared.titles).push_back((at, t));
        // vor dem ersten Lesen bzw. bei leerem Puffer sofort
        shared.apply_titles();
    })
}

fn sleep_unless_closed(shared: &Shared, d: Duration) -> bool {
    let step = Duration::from_millis(50);
    let mut left = d;
    while !left.is_zero() {
        if shared.is_closed() {
            return false;
        }
        let s = left.min(step);
        std::thread::sleep(s);
        left -= s;
    }
    !shared.is_closed()
}

/// Ist die Antwort eine Playlist? (`Content-Type`, sonst Endung bei nicht-Audio-Typ)
fn playlist_format(r: &Response) -> Option<Format> {
    let ct = r
        .header("content-type")
        .map(|v| {
            v.split(';')
                .next()
                .unwrap_or("")
                .trim()
                .to_ascii_lowercase()
        })
        .unwrap_or_default();
    match ct.as_str() {
        "audio/x-scpls" | "audio/scpls" | "application/pls+xml" => return Some(Format::Pls),
        "audio/x-mpegurl" | "audio/mpegurl" | "application/x-mpegurl" => return Some(Format::M3u),
        "application/xspf+xml" => return Some(Format::Xspf),
        _ => {}
    }
    if ct.starts_with("audio/") || ct == "application/ogg" || r.icy {
        return None;
    }
    match r.url.extension().as_deref() {
        Some("pls") => Some(Format::Pls),
        Some("m3u") => Some(Format::M3u),
        Some("m3u8") => Some(Format::M3u8),
        Some("xspf") => Some(Format::Xspf),
        _ => None,
    }
}

/// Endung und MIME-Typ für das Erkennen des Formats.
fn media_type(r: &Response) -> (Option<String>, Option<String>) {
    let ct = r
        .header("content-type")
        .map(|v| {
            v.split(';')
                .next()
                .unwrap_or("")
                .trim()
                .to_ascii_lowercase()
        })
        .filter(|v| !v.is_empty());
    let ext = match ct.as_deref() {
        Some("audio/mpeg" | "audio/mp3" | "audio/mpeg3") => Some("mp3"),
        Some("audio/aac" | "audio/aacp" | "audio/x-aac") => Some("aac"),
        Some("application/ogg" | "audio/ogg" | "audio/vorbis" | "audio/x-ogg") => Some("ogg"),
        Some("audio/flac" | "audio/x-flac") => Some("flac"),
        Some("audio/wav" | "audio/x-wav" | "audio/wave") => Some("wav"),
        _ => None,
    }
    .map(str::to_owned)
    .or_else(|| r.url.extension());
    (ext, ct)
}
