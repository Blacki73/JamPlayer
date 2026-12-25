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
//!   verbunden, höchstens `retries`-mal hintereinander; danach endet der Strom. Jede neue
//!   Verbindung beginnt einen neuen Teilstrom (Y2): der Dekoder fängt dort neu an.
//! - **HLS (Y2):** Ist die Playlist eine HLS-Playlist, wird sie live gelesen
//!   ([`crate::hlslive`]); Segmente werden zum Elementarstrom ausgepackt, Diskontinuitäten
//!   beginnen einen neuen Teilstrom, Titel kommen aus `#EXTINF` bzw. ID3.
//! - **Aufnahme (Y3):** [`Radio::start_recording`] schneidet den Strom mit ([`crate::record`]).
//!   Die Aufnahme beginnt an der Stelle, die gerade zu hören ist (der ungelesene Inhalt des
//!   Puffers wird zuerst geschrieben), und folgt dann den Bytes, wie sie in den Puffer kommen;
//!   Titelwechsel teilen genau an ihrer Lage im Strom. Sie endet mit dem Sender.

use std::collections::{HashMap, VecDeque};
use std::io::{self, Read};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;

use jam_audio::{OpenedStream, SeekSource, StreamOpener};
use jam_playlist::formats::{self, Format};
use jam_playlist::Location;

use crate::hlslive::{Chunk, HlsLive};
use crate::http::{Client, HttpError, Response};
use crate::icy::{split_title, IcyReader};
use crate::ogg::{Headers, Splitter};
use crate::record::{is_ogg, RecordOptions, RecordStatus, Recorder};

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
    /// HLS: höchste Bandbreite der Variante in kbit/s (`None` = die höchste)
    pub max_kbps: Option<u32>,
}

impl Default for RadioSettings {
    fn default() -> Self {
        RadioSettings {
            buffer_secs: 5,
            retries: 5,
            backoff: Duration::from_millis(500),
            max_kbps: None,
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
    /// gelesene Nutzbytes
    read_pos: u64,
    /// Beginn neuer Teilströme (Lage in Nutzbytes; Wiederverbinden, HLS-Diskontinuität)
    boundaries: VecDeque<u64>,
    /// an einer Grenze: `read` meldet Ende, bis `restart` sie freigibt
    at_boundary: bool,
}

struct Shared {
    ring: Mutex<Ring>,
    cond: Condvar,
    closed: AtomicBool,
    status: Arc<Mutex<StreamStatus>>,
    /// Nutzbytes in den Puffer geschrieben bzw. vom Dekoder gelesen
    pushed: AtomicU64,
    consumed: AtomicU64,
    /// Bytes, deren Audio die Engine ausgegeben hat (Hörposition, BUG-045)
    played: AtomicU64,
    /// Die Engine meldet die Hörposition; sonst (Leser ohne Engine) gilt die gelesene Lage
    played_reported: AtomicBool,
    /// `StreamTitle` mit Lage im Strom: gilt, sobald die Engine das Audio bis dorthin
    /// übernommen hat (hörbarer Abschnitt, BUG-045)
    titles: Mutex<VecDeque<(u64, String)>>,
    /// Endung der Rohdaten (`mp3`, `aac`, `ogg` …) für die Aufnahme
    ext: String,
    /// Ogg: Seiten und Kopfseiten des Stroms (für die Aufnahme immer mitgeführt)
    ogg: Mutex<Option<(Splitter, Headers)>>,
    /// Aufnahme (Y3); Sperrfolge: `ring` → `ogg` → `rec`
    rec: Mutex<Option<Recorder>>,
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
        if let Some(r) = lock(&self.rec).as_mut() {
            r.finish();
        }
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
            self.record(&data[..n]);
            self.pushed.fetch_add(n as u64, Ordering::AcqRel);
            data = &data[n..];
            self.cond.notify_all();
        }
        true
    }

    /// Neue Bytes an die Aufnahme (unter der Sperre des Puffers aufrufen).
    fn record(&self, d: &[u8]) {
        let mut ogg = lock(&self.ogg);
        if let Some((sp, hd)) = ogg.as_mut() {
            let pages = sp.feed(d);
            if pages.is_empty() {
                return;
            }
            let mut rec = lock(&self.rec);
            for p in pages {
                let header = hd.observe(&p);
                if let Some(r) = rec.as_mut() {
                    r.page(&p, header, hd.bytes());
                }
            }
        } else if let Some(r) = lock(&self.rec).as_mut() {
            r.write(d);
        }
    }

    /// Aufnahme beginnen: zuerst der ungelesene Inhalt des Puffers (mit den Titelwechseln
    /// darin), dann alles Neue.
    fn start_recording(&self, opts: RecordOptions) {
        let ring = lock(&self.ring);
        let ogg = lock(&self.ogg);
        let mut rec = lock(&self.rec);
        if let Some(r) = rec.as_mut() {
            r.finish();
        }
        let st = lock(&self.status).clone();
        let station = opts
            .station
            .clone()
            .filter(|s| !s.trim().is_empty())
            .or(st.station.clone())
            .unwrap_or_else(|| {
                crate::url::Url::parse(&st.url).map_or_else(|_| st.url.clone(), |u| u.host)
            });
        let mut r = Recorder::new(opts, &self.ext, &st.url, station, st.stream_title.clone());
        // Titel, die im ungelesenen Teil liegen
        let titles: Vec<(u64, String)> = lock(&self.titles).iter().cloned().collect();
        let data: Vec<u8> = ring.data.iter().copied().collect();
        let mut pos = ring.read_pos;
        let mut rest = &data[..];
        let mut snap_split = Splitter::default();
        let mut snap_hd = Headers::default();
        let shared_hd = ogg
            .as_ref()
            .map(|(_, h)| h.bytes().to_vec())
            .unwrap_or_default();
        let mut feed = |r: &mut Recorder, bytes: &[u8]| {
            if r.ogg() {
                for p in snap_split.feed(bytes) {
                    let header = snap_hd.observe(&p);
                    let hd = if snap_hd.bytes().is_empty() {
                        &shared_hd[..]
                    } else {
                        snap_hd.bytes()
                    };
                    r.page(&p, header, hd);
                }
            } else {
                r.write(bytes);
            }
        };
        for (at, t) in titles {
            if at > pos {
                let n = ((at - pos) as usize).min(rest.len());
                feed(&mut r, &rest[..n]);
                rest = &rest[n..];
                pos += n as u64;
            }
            r.title(&t);
        }
        feed(&mut r, rest);
        *rec = Some(r);
    }

    /// Hier beginnt ein neuer Teilstrom (vor dem Schreiben seiner ersten Bytes aufrufen).
    pub(crate) fn mark_boundary(&self) {
        let mut g = lock(&self.ring);
        let at = self.pushed.load(Ordering::Acquire);
        if at > 0 && g.boundaries.back() != Some(&at) {
            g.boundaries.push_back(at);
        }
    }

    /// Nach dem Ende an einer Grenze: weiter mit dem neuen Teilstrom.
    fn restart(&self) -> bool {
        let mut g = lock(&self.ring);
        std::mem::take(&mut g.at_boundary)
    }

    /// Neuer Titel an der aktuellen Schreibposition (gilt, sobald der Dekoder dort ist).
    fn title_here(&self, t: String) {
        let at = self.pushed.load(Ordering::Acquire);
        if let Some(r) = lock(&self.rec).as_mut() {
            r.title(&t);
        }
        lock(&self.titles).push_back((at, t));
        // vor dem ersten Lesen bzw. bei leerem Puffer sofort
        self.apply_titles();
    }

    /// Hörposition melden (Engine) und fällige Titel übernehmen.
    fn played_to(&self, at: u64) {
        self.played_reported.store(true, Ordering::Release);
        self.played.fetch_max(at, Ordering::AcqRel);
        self.apply_titles();
    }

    /// Titel übernehmen, deren Lage die Hörposition (ohne Engine: die gelesene Lage)
    /// erreicht hat.
    fn apply_titles(&self) {
        let at = if self.played_reported.load(Ordering::Acquire) {
            self.played.load(Ordering::Acquire)
        } else {
            self.consumed.load(Ordering::Acquire)
        };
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
            if s.is_closed() || g.at_boundary {
                return Ok(0);
            }
            // Grenze erreicht: einmal Ende für den alten Dekoder
            if g.boundaries.front() == Some(&g.read_pos) {
                g.boundaries.pop_front();
                g.at_boundary = true;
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
        let mut n = buf.len().min(g.data.len());
        if let Some(&b) = g.boundaries.front() {
            n = n.min((b - g.read_pos) as usize);
        }
        for (d, b) in buf[..n].iter_mut().zip(g.data.drain(..n)) {
            *d = b;
        }
        g.read_pos += n as u64;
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

    /// Aufnahme des Stroms zur Quelle `tag` beginnen (eine laufende wird abgeschlossen).
    pub fn start_recording(&self, tag: u64, opts: RecordOptions) -> Result<(), String> {
        let s = lock(&self.streams)
            .get(&tag)
            .cloned()
            .ok_or("kein Radiostrom geöffnet")?;
        // WAV/FLAC ohne Ogg: Kopfdaten nur am Anfang des Stroms, mittendrin keine gültige Datei
        if matches!(s.ext.as_str(), "flac" | "wav") {
            return Err(format!(
                "Aufnahme von {}-Sendern wird nicht unterstützt",
                s.ext.to_uppercase()
            ));
        }
        s.start_recording(opts);
        Ok(())
    }

    /// Aufnahme beenden (laufende Datei abschließen).
    pub fn stop_recording(&self, tag: u64) {
        let s = lock(&self.streams).get(&tag).cloned();
        if let Some(s) = s {
            if let Some(r) = lock(&s.rec).as_mut() {
                r.finish();
            }
        }
    }

    /// Alle laufenden Aufnahmen abschließen (z. B. beim Beenden).
    pub fn stop_all_recordings(&self) {
        let all: Vec<Arc<Shared>> = lock(&self.streams).values().cloned().collect();
        for s in all {
            if let Some(r) = lock(&s.rec).as_mut() {
                r.finish();
            }
        }
    }

    /// Zustand der (letzten) Aufnahme des Stroms `tag`.
    pub fn recording(&self, tag: u64) -> Option<RecordStatus> {
        let s = lock(&self.streams).get(&tag)?.clone();
        let st = lock(&s.rec).as_ref().map(Recorder::status);
        st
    }

    /// Läuft gerade eine Aufnahme des Stroms `tag`?
    pub fn is_recording(&self, tag: u64) -> bool {
        let Some(s) = lock(&self.streams).get(&tag).cloned() else {
            return false;
        };
        let on = lock(&s.rec).as_ref().is_some_and(Recorder::active);
        on
    }

    /// Verbindung für `url`; Playlists werden aufgelöst, HLS erkannt.
    fn connect(&self, url: &str, depth: usize) -> Result<Conn, String> {
        let r = self
            .client
            .get(url, &[("Icy-MetaData", "1")])
            .map_err(|e| format!("{url}: {e}"))?;
        let Some(fmt) = playlist_format(&r) else {
            return Ok(Conn::Icy(r));
        };
        if depth >= MAX_DEPTH {
            return Err(format!("{url}: zu viele Playlists ineinander"));
        }
        let base = r.url.clone();
        let bytes = r
            .read_body(MAX_PLAYLIST)
            .map_err(|e: HttpError| format!("{url}: {e}"))?;
        let text = jam_playlist::text::decode(&bytes, jam_playlist::text::DEFAULT_FALLBACK);
        if crate::hls::is_hls(&text) {
            let max = self.settings().max_kbps.map(|k| u64::from(k) * 1000);
            return HlsLive::start(&self.client, &text, &base, max).map(Conn::Hls);
        }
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

/// Quelle für den Netzthread.
enum Source {
    Icy(Response),
    Hls(HlsLive),
}

/// Geöffnete Quelle.
enum Conn {
    Icy(Response),
    Hls(HlsLive),
}

impl StreamOpener for Radio {
    fn open(&self, url: &str, tag: u64) -> Result<OpenedStream, String> {
        let settings = self.settings();
        let (r, first) = match self.connect(url, 0)? {
            // Datei auf dem Server (Podcast-Folge, Y5): spulbar, mit Länge
            Conn::Icy(r) if crate::httpseek::is_file_response(&r) => {
                let (ext, mime) = media_type(&r);
                let src = crate::httpseek::HttpSeek::from_response(self.client.clone(), r);
                let closed = src.closer();
                if std::env::var_os("JAMPLAYER_DEBUG").is_some() {
                    eprintln!(
                        "Netz: Datei {url} ({} Bytes, Bereiche: {})",
                        src.byte_len().unwrap_or(0),
                        if src.ranges { "ja" } else { "nein" }
                    );
                }
                return Ok(OpenedStream {
                    reader: Box::new(std::io::empty()),
                    ext,
                    mime,
                    close: Arc::new(move || closed.store(true, Ordering::Relaxed)),
                    restart: None,
                    seekable: Some(Box::new(src)),
                    played: None,
                });
            }
            Conn::Icy(r) => (Source::Icy(r), None),
            Conn::Hls(mut h) => {
                // erstes Segment schon hier: Format und Bitrate für den Dekoder
                let sleep = |d: Duration| {
                    std::thread::sleep(d.min(Duration::from_secs(30)));
                    true
                };
                let c = h
                    .next_chunk(&self.client, &sleep)?
                    .ok_or("HLS: keine Segmente")?;
                (Source::Hls(h), Some(c))
            }
        };
        let kbps = match (&r, &first) {
            (Source::Icy(r), _) => r
                .header("icy-br")
                .and_then(|v| v.split(',').next()?.trim().parse::<u32>().ok())
                .filter(|&b| b > 0),
            (Source::Hls(h), Some(c)) => h.bandwidth.map(|b| (b / 1000) as u32).or_else(|| {
                (c.duration > 0.0)
                    .then_some((c.bytes.len() as f64 * 8.0 / c.duration / 1000.0) as u32)
            }),
            (Source::Hls(h), None) => h.bandwidth.map(|b| (b / 1000) as u32),
        };
        let cap =
            (kbps.unwrap_or(DEFAULT_KBPS) as usize * 125 * settings.buffer_secs.max(1) as usize)
                .max(64 * 1024);
        // Sender und Genre schon jetzt (Aufnahme gleich nach dem Öffnen, Y3)
        let (station, genre) = match &r {
            Source::Icy(r) => {
                let text = |n: &str| r.header(n).map(str::to_owned).filter(|s| !s.is_empty());
                (text("icy-name"), text("icy-genre"))
            }
            Source::Hls(_) => (None, None),
        };
        let (ext, mime, status_url) = match &r {
            Source::Icy(r) => {
                let (e, m) = media_type(r);
                (e, m, r.url.to_string())
            }
            Source::Hls(h) => (
                h.codec.map(|c| c.ext().to_owned()),
                None,
                h.media_url.clone(),
            ),
        };
        let shared = Arc::new(Shared {
            ring: Mutex::new(Ring {
                data: VecDeque::with_capacity(cap),
                cap,
                ended: false,
                started: false,
                refill: false,
                read_pos: 0,
                boundaries: VecDeque::new(),
                at_boundary: false,
            }),
            cond: Condvar::new(),
            closed: AtomicBool::new(false),
            pushed: AtomicU64::new(0),
            consumed: AtomicU64::new(0),
            played: AtomicU64::new(0),
            played_reported: AtomicBool::new(false),
            titles: Mutex::new(VecDeque::new()),
            ext: ext.clone().unwrap_or_else(|| "mp3".into()),
            ogg: Mutex::new(
                ext.as_deref()
                    .is_some_and(is_ogg)
                    .then(|| (Splitter::default(), Headers::default())),
            ),
            rec: Mutex::new(None),
            status: Arc::new(Mutex::new(StreamStatus {
                url: status_url,
                bitrate_kbps: kbps,
                station,
                genre,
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
            .spawn(move || {
                // H2: Panik beim Lesen/Auspacken (ICY, HLS, TS, fMP4 …) beendet den Strom wie
                // ein Verbindungsende – die Wiedergabe meldet das Ende, der Player läuft weiter.
                let s6 = s2.clone();
                let r = jam_core::guard("Radio", move || match r {
                    Source::Icy(r) => pump(&client, r, s2, settings),
                    Source::Hls(h) => pump_hls(&client, h, first, s2, settings),
                });
                if let Err(m) = r {
                    eprintln!("{m}");
                    s6.end();
                }
            })
            .map_err(|e| e.to_string())?;
        let streams = self.streams.clone();
        let s3 = shared.clone();
        let s5 = shared.clone();
        let s4 = shared.clone();
        let restart = Arc::new(move || s4.restart());
        let close = Arc::new(move || {
            s3.close();
            // Aufnahme endet mit dem Sender
            if let Some(r) = lock(&s3.rec).as_mut() {
                r.finish();
            }
            let mut m = lock(&streams);
            if s3.played_reported.load(Ordering::Acquire) {
                // Engine (BUG-045): der Rest ist noch nicht gespielt, Titel folgen weiter der
                // Hörposition; der Zustand bleibt bis zum nächsten geschlossenen Strom
                lock(&s3.ring).data = VecDeque::new();
                m.retain(|_, x| Arc::ptr_eq(x, &s3) || !x.is_closed());
            } else if m.get(&tag).is_some_and(|x| Arc::ptr_eq(x, &s3)) {
                m.remove(&tag);
            }
        });
        Ok(OpenedStream {
            reader: Box::new(RingReader(shared)),
            ext,
            mime,
            close,
            restart: Some(restart),
            seekable: None,
            played: Some(Arc::new(move |at| s5.played_to(at))),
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
                        // neuer Teilstrom (Antwort 275): Dekoder fängt neu an
                        shared.mark_boundary();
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

/// Ausgepacktes HLS-Segment in den Puffer; `false`, wenn geschlossen.
fn push_chunk(shared: &Shared, c: Chunk) -> bool {
    if c.restart {
        shared.mark_boundary();
    }
    for t in c.titles {
        shared.title_here(t);
    }
    shared.push(&c.bytes)
}

/// HLS (Y2): Segmente holen und in den Puffer schreiben; Fehler wie Abbrüche behandeln.
fn pump_hls(
    client: &Client,
    mut h: HlsLive,
    first: Option<Chunk>,
    shared: Arc<Shared>,
    settings: RadioSettings,
) {
    if let Some(c) = first {
        if !push_chunk(&shared, c) {
            return;
        }
    }
    let s2 = shared.clone();
    let sleep = move |d: Duration| sleep_unless_closed(&s2, d);
    let mut attempt = 0u32;
    loop {
        if shared.is_closed() {
            return;
        }
        match h.next_chunk(client, &sleep) {
            Ok(Some(c)) => {
                if attempt > 0 {
                    lock(&shared.status).state = LinkState::Connected;
                    lock(&shared.status).reconnects += 1;
                }
                attempt = 0;
                if !push_chunk(&shared, c) {
                    return;
                }
            }
            Ok(None) => break,
            Err(e) => {
                attempt += 1;
                eprintln!("Radio (HLS): {e}");
                if attempt > settings.retries {
                    break;
                }
                lock(&shared.status).state = LinkState::Reconnecting(attempt);
                let wait = settings.backoff * 2u32.saturating_pow(attempt - 1).min(64);
                if !sleep_unless_closed(&shared, wait) {
                    return;
                }
            }
        }
    }
    shared.end();
}

/// Rückruf für ICY-Metadaten: neuer `StreamTitle` mit seiner Lage im Strom (alle Nutzbytes
/// davor sind schon im Puffer).
fn meta_callback(shared: Arc<Shared>) -> Box<dyn FnMut(crate::icy::IcyMeta) + Send + Sync> {
    Box::new(move |m| {
        if let Some(t) = m.title {
            shared.title_here(t);
        }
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
        "application/vnd.apple.mpegurl" | "audio/mpegurl8" => return Some(Format::M3u8),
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
        Some("audio/mp4" | "audio/x-m4a" | "audio/m4a") => Some("m4a"),
        _ => None,
    }
    .map(str::to_owned)
    .or_else(|| r.url.extension());
    (ext, ct)
}
