//! Podcast-Suche (F6c, Entscheidung des Projektinhabers).
//!
//! Quelle ist austauschbar ([`PodcastSource`]); eingebaut ist die iTunes Search API
//! (`https://itunes.apple.com/search?media=podcast&entity=podcast&term=…&limit=…&country=…`).
//! Aus der Antwort (JSON, `results`) werden gelesen: `collectionName` (sonst `trackName`) als
//! Titel, `artistName` als Autor, `primaryGenreName` als Genre, `feedUrl` als Feed-Adresse
//! (in Apples Doku nicht belegt, durch einen Abruf von Hand am 2026-12-24 bestätigt),
//! `artworkUrl600` (sonst `artworkUrl100`) als Bild und `collectionViewUrl` als Seite des
//! Podcasts. Treffer ohne Feed-Adresse fallen weg.
//!
//! Höchstens [`MAX_PER_MINUTE`] Abrufe je Minute ([`Throttle`]: weitere warten auf einen freien
//! Platz); gleiche Anfragen kommen eine Stunde lang aus dem Zwischenspeicher.

use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::Client;

/// Höchstzahl der Abrufe je Minute (Vorgabe des Projektinhabers: etwa 20).
pub const MAX_PER_MINUTE: usize = 20;
/// Gültigkeit eines zwischengespeicherten Ergebnisses.
pub const CACHE_TTL: Duration = Duration::from_secs(3600);
/// Adresse der iTunes Search API.
pub const ITUNES_SEARCH: &str = "https://itunes.apple.com/search";
/// Größte Antwort (Bytes).
const MAX_BODY: usize = 4 << 20;

/// Ein Treffer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchHit {
    pub title: String,
    pub author: String,
    pub genre: String,
    /// Adresse des Feeds (zum Abonnieren)
    pub feed_url: String,
    /// Bild (600 bzw. 100 Pixel)
    pub artwork: String,
    /// Seite des Podcasts bei der Quelle
    pub page_url: String,
}

/// Austauschbare Suchquelle.
pub trait PodcastSource: Send + Sync {
    /// Name für den Vermerk im Dialog („Suche über …“).
    fn name(&self) -> &str;
    /// Suche nach `term`, höchstens `limit` Treffer, Land `country` (ISO 3166, zwei Buchstaben).
    fn search(&self, term: &str, limit: u32, country: &str) -> Result<Vec<SearchHit>, String>;
}

/// Gleitendes Fenster: höchstens `max` Abrufe je `window`.
#[derive(Debug)]
pub struct Throttle {
    max: usize,
    window: Duration,
    times: VecDeque<Instant>,
}

impl Throttle {
    pub fn new(max: usize, window: Duration) -> Throttle {
        Throttle {
            max: max.max(1),
            window,
            times: VecDeque::new(),
        }
    }

    /// Wartezeit bis zum nächsten freien Platz (0 = sofort); belegt ihn nicht.
    pub fn wait_time(&mut self, now: Instant) -> Duration {
        while self
            .times
            .front()
            .is_some_and(|t| now.duration_since(*t) >= self.window)
        {
            self.times.pop_front();
        }
        if self.times.len() < self.max {
            return Duration::ZERO;
        }
        let oldest = *self.times.front().expect("voll");
        (oldest + self.window).saturating_duration_since(now)
    }

    /// Abruf zur Zeit `now` vermerken.
    pub fn record(&mut self, now: Instant) {
        self.times.push_back(now);
    }
}

/// Wert eines JSON-Feldes als Text.
fn text(v: &serde_json::Value, key: &str) -> String {
    v.get(key)
        .and_then(|x| x.as_str())
        .unwrap_or_default()
        .trim()
        .to_owned()
}

/// Antwort der iTunes Search API lesen.
pub fn parse_itunes(body: &[u8]) -> Result<Vec<SearchHit>, String> {
    let v: serde_json::Value =
        serde_json::from_slice(body).map_err(|e| format!("Antwort nicht lesbar: {e}"))?;
    let results = v
        .get("results")
        .and_then(|r| r.as_array())
        .ok_or("Antwort ohne „results“")?;
    Ok(results
        .iter()
        .filter_map(|r| {
            let feed_url = text(r, "feedUrl");
            if feed_url.is_empty() {
                return None;
            }
            let mut title = text(r, "collectionName");
            if title.is_empty() {
                title = text(r, "trackName");
            }
            let mut artwork = text(r, "artworkUrl600");
            if artwork.is_empty() {
                artwork = text(r, "artworkUrl100");
            }
            Some(SearchHit {
                title,
                author: text(r, "artistName"),
                genre: text(r, "primaryGenreName"),
                feed_url,
                artwork,
                page_url: text(r, "collectionViewUrl"),
            })
        })
        .collect())
}

/// Prozentkodierung eines Abfragewerts (RFC 3986, ungeschützt nur `A–Z a–z 0–9 - . _ ~`).
pub fn query_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Land aus dem Gebietsschema (`de_DE.UTF-8` → `DE`); sonst `US`.
pub fn country_from_locale(locale: &str) -> String {
    let l = locale.split(['.', '@']).next().unwrap_or("");
    match l.split_once('_') {
        Some((_, c)) if c.len() == 2 && c.chars().all(|c| c.is_ascii_alphabetic()) => {
            c.to_ascii_uppercase()
        }
        _ => "US".to_owned(),
    }
}

/// Land aus `LC_ALL`, `LC_MESSAGES` bzw. `LANG`.
pub fn country_from_env() -> String {
    let loc = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|k| std::env::var(k).ok())
        .find(|v| !v.is_empty())
        .unwrap_or_default();
    country_from_locale(&loc)
}

/// iTunes Search API mit Drosselung und Zwischenspeicher.
pub struct ItunesSearch {
    client: Client,
    /// Basisadresse (Tests: Attrappe auf 127.0.0.1)
    base: String,
    throttle: Mutex<Throttle>,
    cache: Mutex<HashMap<String, (Instant, Vec<SearchHit>)>>,
}

impl ItunesSearch {
    pub fn new(client: Client) -> ItunesSearch {
        Self::with_base(client, ITUNES_SEARCH)
    }

    /// Mit anderer Basisadresse (Tests).
    pub fn with_base(client: Client, base: &str) -> ItunesSearch {
        ItunesSearch {
            client,
            base: base.to_owned(),
            throttle: Mutex::new(Throttle::new(MAX_PER_MINUTE, Duration::from_secs(60))),
            cache: Mutex::new(HashMap::new()),
        }
    }

    /// Andere Drosselung (Tests).
    pub fn set_throttle(&self, t: Throttle) {
        *self.throttle.lock().unwrap_or_else(|e| e.into_inner()) = t;
    }

    /// Adresse der Anfrage.
    pub fn url(&self, term: &str, limit: u32, country: &str) -> String {
        format!(
            "{}?media=podcast&entity=podcast&term={}&limit={}&country={}",
            self.base,
            query_encode(term.trim()),
            limit.clamp(1, 200),
            query_encode(&country.trim().to_ascii_uppercase())
        )
    }
}

impl PodcastSource for ItunesSearch {
    fn name(&self) -> &str {
        "Apple Podcasts"
    }

    fn search(&self, term: &str, limit: u32, country: &str) -> Result<Vec<SearchHit>, String> {
        if term.trim().is_empty() {
            return Ok(Vec::new());
        }
        let url = self.url(term, limit, country);
        if let Some((t, hits)) = self
            .cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&url)
        {
            if t.elapsed() < CACHE_TTL {
                return Ok(hits.clone());
            }
        }
        // Drosseln: auf einen freien Platz warten
        loop {
            let mut th = self.throttle.lock().unwrap_or_else(|e| e.into_inner());
            let now = Instant::now();
            let w = th.wait_time(now);
            if w.is_zero() {
                th.record(now);
                break;
            }
            drop(th);
            std::thread::sleep(w.min(Duration::from_secs(1)));
        }
        let r = self
            .client
            .get(&url, &[("Accept", "application/json")])
            .map_err(|e| e.to_string())?;
        if r.status != 200 {
            return Err(format!("HTTP {} {}", r.status, r.reason));
        }
        let body = r.read_body(MAX_BODY).map_err(|e| e.to_string())?;
        let hits = parse_itunes(&body)?;
        self.cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(url, (Instant::now(), hits.clone()));
        Ok(hits)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_skip_without_feed() {
        let body = br#"{"resultCount":3,"results":[
            {"collectionName":"Pod A","artistName":"Autorin","primaryGenreName":"Wissen",
             "feedUrl":"http://127.0.0.1/a.xml","artworkUrl100":"http://127.0.0.1/a100.jpg",
             "artworkUrl600":"http://127.0.0.1/a600.jpg",
             "collectionViewUrl":"http://127.0.0.1/a"},
            {"trackName":"Pod B","feedUrl":"http://127.0.0.1/b.xml",
             "artworkUrl100":"http://127.0.0.1/b100.jpg"},
            {"collectionName":"Ohne Feed"}]}"#;
        let h = parse_itunes(body).unwrap();
        assert_eq!(h.len(), 2);
        assert_eq!(
            h[0],
            SearchHit {
                title: "Pod A".into(),
                author: "Autorin".into(),
                genre: "Wissen".into(),
                feed_url: "http://127.0.0.1/a.xml".into(),
                artwork: "http://127.0.0.1/a600.jpg".into(),
                page_url: "http://127.0.0.1/a".into(),
            }
        );
        assert_eq!(h[1].title, "Pod B");
        assert_eq!(h[1].artwork, "http://127.0.0.1/b100.jpg");
        assert!(parse_itunes(b"{}").is_err());
        assert!(parse_itunes(b"kein json").is_err());
    }

    #[test]
    fn encoding_country_url() {
        assert_eq!(query_encode("Ä b&c"), "%C3%84%20b%26c");
        assert_eq!(country_from_locale("de_DE.UTF-8"), "DE");
        assert_eq!(country_from_locale("en_GB@euro"), "GB");
        assert_eq!(country_from_locale("C"), "US");
        let s = ItunesSearch::with_base(Client::new(), "http://127.0.0.1:9/search");
        assert_eq!(
            s.url(" Rust & Co ", 25, "de"),
            "http://127.0.0.1:9/search?media=podcast&entity=podcast&term=Rust%20%26%20Co\
             &limit=25&country=DE"
        );
    }

    #[test]
    fn throttle_window() {
        let mut t = Throttle::new(2, Duration::from_secs(60));
        let t0 = Instant::now();
        assert!(t.wait_time(t0).is_zero());
        t.record(t0);
        t.record(t0 + Duration::from_secs(10));
        assert_eq!(
            t.wait_time(t0 + Duration::from_secs(20)),
            Duration::from_secs(40)
        );
        assert!(t.wait_time(t0 + Duration::from_secs(60)).is_zero());
    }
}
