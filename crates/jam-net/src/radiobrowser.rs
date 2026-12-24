//! Client für die öffentliche API von radio-browser.info (Y3b, Wunsch des Projektinhabers).
//!
//! **Serverwahl** (laut Doku des Dienstes): Adressen von [`DNS_NAME`] auflösen, je Adresse den
//! Namen rückwärts auflösen ([`crate::dns`]), Reihenfolge zufällig. Ergibt das keinen Namen,
//! liefert `/json/servers` (über den Sammelnamen) die Liste. Die Liste gilt für die Sitzung
//! (bis zum Ende des Programms); fällt ein Server aus, kommt der nächste dran und bleibt der
//! aktuelle. Tests und Fehlersuche lenken alles mit [`ENV_SERVERS`] (Basisadressen, durch
//! Komma getrennt) bzw. [`Discovery::Fixed`] auf eigene Server um.
//!
//! **User-Agent:** `JamPlayer/<Version>` (aus [`Client`]), sonst keine Angaben über den
//! Nutzer. Senderdaten werden nur abgefragt, nicht mitgeliefert.

use std::net::{IpAddr, SocketAddr, ToSocketAddrs};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use serde_json::Value;

use crate::http::Client;

/// Sammelname der API-Server.
pub const DNS_NAME: &str = "all.api.radio-browser.info";
/// Umgebungsvariable mit festen Basisadressen (Tests, Fehlersuche), z. B.
/// `http://127.0.0.1:8080,http://127.0.0.1:8081`.
pub const ENV_SERVERS: &str = "JAMPLAYER_RADIOBROWSER";
/// Zeitlimit je Verbindungsaufbau und Lesezugriff.
pub const TIMEOUT: Duration = Duration::from_secs(6);
/// Zeitlimit je Rückwärtsauflösung.
pub const DNS_TIMEOUT: Duration = Duration::from_secs(2);
/// Größte Antwort der API (Bytes).
pub const MAX_RESPONSE: usize = 8 << 20;
/// Einträge je Seite der Ergebnisliste.
pub const PAGE: u32 = 50;

/// Wie die Server gefunden werden.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Discovery {
    /// feste Basisadressen (ohne `/` am Ende), in dieser Reihenfolge
    Fixed(Vec<String>),
    /// DNS: Name, Namensserver (`None` = die des Systems) und Vorlage der Basisadresse
    /// (`{}` = Rechnername, Vorgabe `https://{}`)
    Dns {
        name: String,
        nameservers: Option<Vec<SocketAddr>>,
        base: String,
    },
}

impl Discovery {
    /// Serverwahl laut Doku des Dienstes.
    pub fn system() -> Discovery {
        Discovery::Dns {
            name: DNS_NAME.into(),
            nameservers: None,
            base: "https://{}".into(),
        }
    }

    /// [`ENV_SERVERS`], falls gesetzt, sonst [`Discovery::system`].
    pub fn from_env() -> Discovery {
        match std::env::var(ENV_SERVERS) {
            Ok(v) if !v.trim().is_empty() => Discovery::Fixed(
                v.split(',')
                    .map(|s| s.trim().trim_end_matches('/').to_owned())
                    .filter(|s| !s.is_empty())
                    .collect(),
            ),
            _ => Discovery::system(),
        }
    }
}

/// Fehler einer Abfrage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RbError {
    /// kein Server gefunden (Grund)
    NoServers(String),
    /// kein Server antwortet (letzter Fehler)
    Unreachable(String),
    /// Antwort nicht lesbar
    Format(String),
}

impl std::fmt::Display for RbError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RbError::NoServers(e) => write!(f, "kein Server gefunden: {e}"),
            RbError::Unreachable(e) => write!(f, "keine Verbindung: {e}"),
            RbError::Format(e) => write!(f, "ungültige Antwort: {e}"),
        }
    }
}

impl std::error::Error for RbError {}

/// Ein Sender.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Station {
    pub stationuuid: String,
    pub name: String,
    pub url: String,
    pub url_resolved: String,
    pub codec: String,
    /// kbit/s (0 = unbekannt)
    pub bitrate: u32,
    pub hls: bool,
    /// Adresse des Logos (leer = keins)
    pub favicon: String,
    /// durch Komma getrennt
    pub tags: String,
    pub countrycode: String,
    /// durch Komma getrennt
    pub language: String,
    pub votes: i64,
    pub clickcount: i64,
    pub lastcheckok: bool,
}

impl Station {
    /// Adresse zum Abspielen: `url_resolved`, sonst `url`.
    pub fn play_url(&self) -> &str {
        if self.url_resolved.trim().is_empty() {
            self.url.trim()
        } else {
            self.url_resolved.trim()
        }
    }

    /// Tags als Liste (ohne leere).
    pub fn tag_list(&self) -> Vec<&str> {
        self.tags
            .split(',')
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .collect()
    }

    fn from_json(v: &Value) -> Option<Station> {
        let s = |k: &str| text(v.get(k));
        let st = Station {
            stationuuid: s("stationuuid"),
            name: s("name").trim().to_owned(),
            url: s("url"),
            url_resolved: s("url_resolved"),
            codec: s("codec"),
            bitrate: number(v.get("bitrate")).clamp(0, 100_000) as u32,
            hls: number(v.get("hls")) != 0,
            favicon: s("favicon"),
            tags: s("tags"),
            countrycode: s("countrycode").to_ascii_uppercase(),
            language: s("language"),
            votes: number(v.get("votes")),
            clickcount: number(v.get("clickcount")),
            lastcheckok: number(v.get("lastcheckok")) != 0,
        };
        (!st.stationuuid.is_empty() && !st.play_url().is_empty()).then_some(st)
    }
}

/// Text eines Felds (Zahlen als Text, `null` = leer).
fn text(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => b.to_string(),
        _ => String::new(),
    }
}

/// Zahl eines Felds (auch als Text oder Wahrheitswert; sonst 0).
fn number(v: Option<&Value>) -> i64 {
    match v {
        Some(Value::Number(n)) => n
            .as_i64()
            .or_else(|| n.as_f64().map(|f| f as i64))
            .unwrap_or(0),
        Some(Value::String(s)) => match s.trim() {
            "true" => 1,
            "false" => 0,
            t => t.parse().unwrap_or(0),
        },
        Some(Value::Bool(b)) => i64::from(*b),
        _ => 0,
    }
}

/// Liste mit Senderzahl (Tags, Länder, Sprachen).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CategoryKind {
    Tags,
    Countries,
    Languages,
}

impl CategoryKind {
    fn path(self) -> &'static str {
        match self {
            CategoryKind::Tags => "/json/tags",
            CategoryKind::Countries => "/json/countries",
            CategoryKind::Languages => "/json/languages",
        }
    }
}

/// Eintrag einer Liste.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Category {
    pub name: String,
    pub stationcount: u32,
    /// Ländercode (`iso_3166_1`) bzw. Sprachcode (`iso_639`), soweit geliefert
    pub code: String,
}

/// Rangliste.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Top {
    /// meiste Abrufe (`topclick`)
    Click,
    /// meiste Stimmen (`topvote`)
    Vote,
}

/// Suche (`/json/stations/search`); leere Felder filtern nicht.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Query {
    /// Teil des Namens
    pub name: String,
    /// Tag (genau)
    pub tag: String,
    /// Land als Code (ISO 3166-1); hat Vorrang vor `country`
    pub countrycode: String,
    /// Land als Name (genau), wenn kein Code bekannt ist
    pub country: String,
    /// Sprache (genau)
    pub language: String,
    pub codec: String,
    /// Sortierung (`name`, `votes`, `clickcount`, `bitrate`, …)
    pub order: String,
    pub reverse: bool,
    pub offset: u32,
    pub limit: u32,
}

impl Default for Query {
    fn default() -> Self {
        Query {
            name: String::new(),
            tag: String::new(),
            countrycode: String::new(),
            country: String::new(),
            language: String::new(),
            codec: String::new(),
            order: "clickcount".into(),
            reverse: true,
            offset: 0,
            limit: PAGE,
        }
    }
}

impl Query {
    /// Pfad mit Abfrage.
    pub fn path(&self) -> String {
        let mut p = Vec::new();
        let mut add = |k: &str, v: &str| {
            if !v.trim().is_empty() {
                p.push(format!("{k}={}", encode(v.trim())));
            }
        };
        add("name", &self.name);
        if !self.tag.trim().is_empty() {
            add("tag", &self.tag);
            add("tagExact", "true");
        }
        if !self.countrycode.trim().is_empty() {
            add("countrycode", &self.countrycode);
        } else if !self.country.trim().is_empty() {
            add("country", &self.country);
            add("countryExact", "true");
        }
        if !self.language.trim().is_empty() {
            add("language", &self.language);
            add("languageExact", "true");
        }
        add("codec", &self.codec);
        add("order", &self.order);
        add("reverse", if self.reverse { "true" } else { "false" });
        add("offset", &self.offset.to_string());
        add("limit", &self.limit.to_string());
        add("hidebroken", "true");
        format!("/json/stations/search?{}", p.join("&"))
    }
}

/// Senderliste aus einer JSON-Antwort (Liste von Objekten; Einträge ohne Kennung entfallen).
pub fn stations_of(v: &Value) -> Result<Vec<Station>, RbError> {
    match v {
        Value::Array(a) => Ok(a.iter().filter_map(Station::from_json).collect()),
        _ => Err(RbError::Format("keine Liste".into())),
    }
}

/// Antwort-Bytes lesen (wie [`RadioBrowser::search`] nach dem Abruf; auch für H1-Fuzzing).
pub fn parse_stations(body: &[u8]) -> Result<Vec<Station>, RbError> {
    let v: Value =
        serde_json::from_slice(body).map_err(|e| RbError::Format(format!("JSON: {e}")))?;
    stations_of(&v)
}

/// Prozentkodierung für Abfrage und Pfad (alles außer `A–Z a–z 0–9 - _ . ~`).
pub fn encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Zufallszahlen für die Reihenfolge der Server (xorshift, Startwert aus der Uhr).
fn shuffle<T>(v: &mut [T]) {
    let mut x = (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0x9E37_79B9, |d| d.as_nanos() as u64)
        ^ (u64::from(std::process::id()) << 32))
        | 1;
    for i in (1..v.len()).rev() {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        v.swap(i, (x % (i as u64 + 1)) as usize);
    }
}

/// Der Client; eine Instanz je Programm (die Serverliste gilt für die Sitzung).
pub struct RadioBrowser {
    client: Client,
    discovery: Discovery,
    servers: Mutex<Option<Vec<String>>>,
    current: AtomicUsize,
}

impl RadioBrowser {
    /// Neu; `client` liefert User-Agent und TLS, das Zeitlimit wird [`TIMEOUT`].
    pub fn new(mut client: Client, discovery: Discovery) -> RadioBrowser {
        client.timeout = TIMEOUT;
        RadioBrowser {
            client,
            discovery,
            servers: Mutex::new(None),
            current: AtomicUsize::new(0),
        }
    }

    /// HTTP-Client (User-Agent, Zeitlimit), etwa für Logos.
    pub fn client(&self) -> &Client {
        &self.client
    }

    /// Serverliste (beim ersten Aufruf ermittelt, danach aus dem Speicher).
    pub fn servers(&self) -> Result<Vec<String>, RbError> {
        let mut g = self.servers.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(s) = g.as_ref() {
            return Ok(s.clone());
        }
        let s = self.discover()?;
        *g = Some(s.clone());
        Ok(s)
    }

    /// Aktueller Server (Basisadresse), soweit bekannt.
    pub fn current_server(&self) -> Option<String> {
        let g = self.servers.lock().unwrap_or_else(|e| e.into_inner());
        let s = g.as_ref()?;
        s.get(self.current.load(Ordering::Relaxed) % s.len().max(1))
            .cloned()
    }

    fn discover(&self) -> Result<Vec<String>, RbError> {
        let (name, ns, base) = match &self.discovery {
            Discovery::Fixed(v) if v.is_empty() => {
                return Err(RbError::NoServers("leere Liste".into()))
            }
            Discovery::Fixed(v) => return Ok(v.clone()),
            Discovery::Dns {
                name,
                nameservers,
                base,
            } => (name, nameservers, base),
        };
        let mk = |host: &str| base.replace("{}", host);
        let ns = ns.clone().unwrap_or_else(crate::dns::system_nameservers);
        // Y6 (Antwort 299): zuerst der SRV-Eintrag `_api._tcp.<name>`; der Port daraus bleibt
        // unbeachtet (die Basisadresse legt Schema und Port fest)
        let mut names: Vec<String> = Vec::new();
        if let Ok(recs) = crate::dns::srv(&format!("_api._tcp.{name}"), &ns, DNS_TIMEOUT) {
            for r in recs {
                let n = r.target.to_ascii_lowercase();
                if !names.contains(&n) {
                    names.push(n);
                }
            }
        }
        if !names.is_empty() {
            shuffle(&mut names);
            return Ok(names.iter().map(|n| mk(n)).collect());
        }
        let mut ips: Vec<IpAddr> = Vec::new();
        let mut why = String::new();
        match (name.as_str(), 443).to_socket_addrs() {
            Ok(a) => {
                for ip in a.map(|a| a.ip()) {
                    if !ips.contains(&ip) {
                        ips.push(ip);
                    }
                }
            }
            Err(e) => why = e.to_string(),
        }
        for ip in &ips {
            match crate::dns::reverse(*ip, &ns, DNS_TIMEOUT) {
                Ok(n) => {
                    for n in n {
                        let n = n.to_ascii_lowercase();
                        if !n.is_empty() && !names.contains(&n) {
                            names.push(n);
                        }
                    }
                }
                Err(e) => why = e.to_string(),
            }
        }
        if names.is_empty() && !ips.is_empty() {
            // Ersatz laut Doku: Liste über den Sammelnamen
            match self.fetch_json(&format!("{}/json/servers", mk(name))) {
                Ok(Value::Array(a)) => {
                    for e in a {
                        let n = text(e.get("name")).to_ascii_lowercase();
                        if !n.is_empty() && !names.contains(&n) {
                            names.push(n);
                        }
                    }
                }
                Ok(_) => why = "Serverliste ist keine Liste".into(),
                Err(e) => why = e,
            }
        }
        if names.is_empty() {
            return Err(RbError::NoServers(if why.is_empty() {
                format!("{name} ohne Adressen")
            } else {
                why
            }));
        }
        shuffle(&mut names);
        Ok(names.iter().map(|n| mk(n)).collect())
    }

    /// GET und JSON lesen (ein Server).
    fn fetch_json(&self, url: &str) -> Result<Value, String> {
        let r = self
            .client
            .get(url, &[("Accept", "application/json")])
            .map_err(|e| e.to_string())?;
        let body = r.read_body(MAX_RESPONSE).map_err(|e| e.to_string())?;
        serde_json::from_slice(&body).map_err(|e| format!("JSON: {e}"))
    }

    /// Abfrage `path` beim aktuellen Server, bei Fehler bei den nächsten.
    pub fn request(&self, path: &str) -> Result<Value, RbError> {
        let servers = self.servers()?;
        let n = servers.len();
        let start = self.current.load(Ordering::Relaxed);
        let mut last = String::new();
        for i in 0..n {
            let k = (start + i) % n;
            match self.fetch_json(&format!("{}{path}", servers[k])) {
                Ok(v) => {
                    self.current.store(k, Ordering::Relaxed);
                    return Ok(v);
                }
                Err(e) => last = format!("{}: {e}", servers[k]),
            }
        }
        Err(RbError::Unreachable(last))
    }

    fn stations(&self, path: &str) -> Result<Vec<Station>, RbError> {
        stations_of(&self.request(path)?)
    }

    /// Sender suchen.
    pub fn search(&self, q: &Query) -> Result<Vec<Station>, RbError> {
        self.stations(&q.path())
    }

    /// Rangliste „Beliebt“ bzw. „Bestbewertet“ ab `offset`.
    pub fn top(&self, top: Top, offset: u32, limit: u32) -> Result<Vec<Station>, RbError> {
        let p = match top {
            Top::Click => "topclick",
            Top::Vote => "topvote",
        };
        self.stations(&format!(
            "/json/stations/{p}?offset={offset}&limit={limit}&hidebroken=true"
        ))
    }

    /// Sender zu Kennungen (Favoriten).
    pub fn by_uuid(&self, uuids: &[String]) -> Result<Vec<Station>, RbError> {
        if uuids.is_empty() {
            return Ok(Vec::new());
        }
        let list: Vec<String> = uuids.iter().map(|u| encode(u)).collect();
        self.stations(&format!("/json/stations/byuuid?uuids={}", list.join(",")))
    }

    /// Liste (Tags, Länder, Sprachen), nach Senderzahl absteigend; `filter` = Teil des
    /// Namens (leer = alle).
    pub fn categories(
        &self,
        kind: CategoryKind,
        filter: &str,
        limit: u32,
    ) -> Result<Vec<Category>, RbError> {
        let f = filter.trim();
        let path = if f.is_empty() {
            kind.path().to_owned()
        } else {
            format!("{}/{}", kind.path(), encode(f))
        };
        let v = self.request(&format!(
            "{path}?order=stationcount&reverse=true&hidebroken=true&limit={limit}"
        ))?;
        let Value::Array(a) = v else {
            return Err(RbError::Format("keine Liste".into()));
        };
        let mut out: Vec<Category> = a
            .iter()
            .map(|e| Category {
                name: text(e.get("name")).trim().to_owned(),
                stationcount: number(e.get("stationcount")).clamp(0, u32::MAX.into()) as u32,
                code: text(e.get("iso_3166_1").or_else(|| e.get("iso_639"))),
            })
            .filter(|c| !c.name.is_empty())
            .collect();
        // laut Wunsch nach Senderzahl, auch wenn ein Server anders sortiert
        out.sort_by_key(|c| std::cmp::Reverse(c.stationcount));
        Ok(out)
    }

    /// Abruf für die Beliebtheitsstatistik melden (`/json/url/{stationuuid}`); `true`, wenn
    /// der Dienst ihn angenommen hat.
    pub fn count_click(&self, uuid: &str) -> Result<bool, RbError> {
        let v = self.request(&format!("/json/url/{}", encode(uuid)))?;
        Ok(number(v.get("ok")) != 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_station_and_query() {
        let v: Value = serde_json::from_str(
            r#"{"stationuuid":"u1","name":" Eigener Sender ","url":"http://h/a.pls",
            "url_resolved":"","codec":"MP3","bitrate":"128","hls":0,"favicon":"",
            "tags":"jazz, ,pop","countrycode":"de","language":"german","votes":5,
            "clickcount":7,"lastcheckok":1}"#,
        )
        .unwrap();
        let s = Station::from_json(&v).unwrap();
        assert_eq!(s.name, "Eigener Sender");
        assert_eq!(s.play_url(), "http://h/a.pls");
        assert_eq!(s.bitrate, 128);
        assert_eq!(s.countrycode, "DE");
        assert_eq!(s.tag_list(), ["jazz", "pop"]);
        assert!(s.lastcheckok && !s.hls);
        let none: Value = serde_json::from_str(r#"{"stationuuid":"u2"}"#).unwrap();
        assert!(Station::from_json(&none).is_none());
        let q = Query {
            name: "Rock & Roll".into(),
            tag: "rock".into(),
            country: "Germany".into(),
            language: "german".into(),
            offset: 50,
            ..Query::default()
        };
        assert_eq!(
            q.path(),
            "/json/stations/search?name=Rock%20%26%20Roll&tag=rock&tagExact=true\
             &country=Germany&countryExact=true&language=german&languageExact=true\
             &order=clickcount&reverse=true&offset=50&limit=50&hidebroken=true"
        );
    }

    #[test]
    fn shuffle_keeps_elements() {
        let mut v: Vec<u32> = (0..20).collect();
        shuffle(&mut v);
        v.sort_unstable();
        assert_eq!(v, (0..20).collect::<Vec<_>>());
    }
}
