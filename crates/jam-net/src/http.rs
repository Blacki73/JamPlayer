//! Kleiner HTTP-Client für Streams (Y1): GET über TCP oder TLS (rustls), höchstens fünf
//! Weiterleitungen, Antworten `HTTP/1.x` und Shoutcast-v1 `ICY 200 OK`.
//!
//! Angefragt wird mit HTTP/1.0 (`Connection: close`): Server schicken dann keine
//! `chunked`-Kodierung und schließen nach der Antwort; Icecast und Shoutcast verstehen das.
//! Schickt ein Server trotzdem `chunked`, wird es dekodiert.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use rustls::pki_types::{CertificateDer, ServerName};

use crate::url::Url;

/// Höchstzahl der Weiterleitungen.
pub const MAX_REDIRECTS: usize = 5;
/// Längster Antwortkopf.
const MAX_HEAD: usize = 64 * 1024;

/// Fehler einer Anfrage.
#[derive(Debug)]
pub enum HttpError {
    Url(String),
    Io(io::Error),
    Tls(String),
    /// Antwort ohne Erfolg (Status, Grund)
    Status(u16, String),
    TooManyRedirects,
    Protocol(String),
}

impl std::fmt::Display for HttpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HttpError::Url(e) => write!(f, "{e}"),
            HttpError::Io(e) => write!(f, "Verbindung: {e}"),
            HttpError::Tls(e) => write!(f, "TLS: {e}"),
            HttpError::Status(c, r) => write!(f, "HTTP {c} {r}"),
            HttpError::TooManyRedirects => {
                write!(f, "mehr als {MAX_REDIRECTS} Weiterleitungen")
            }
            HttpError::Protocol(e) => write!(f, "Antwort ungültig: {e}"),
        }
    }
}

impl std::error::Error for HttpError {}

impl From<io::Error> for HttpError {
    fn from(e: io::Error) -> Self {
        HttpError::Io(e)
    }
}

/// Lesbarer Datenstrom (TCP oder TLS).
trait Conn: Read + Write + Send + Sync {}
impl<T: Read + Write + Send + Sync> Conn for T {}

/// Rumpf einer Antwort.
pub struct Body(Box<dyn Read + Send + Sync>);

impl Read for Body {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.0.read(buf)
    }
}

/// Antwort (nach allen Weiterleitungen).
pub struct Response {
    pub status: u16,
    /// Text der Statuszeile nach dem Code
    pub reason: String,
    /// Shoutcast-v1-Antwort (`ICY 200 OK`)
    pub icy: bool,
    /// Adresse nach den Weiterleitungen
    pub url: Url,
    /// Kopfzeilen, Namen klein geschrieben
    pub headers: Vec<(String, String)>,
    pub body: Body,
}

impl Response {
    /// Wert der Kopfzeile `name` (ohne Groß-/Kleinschreibung).
    pub fn header(&self, name: &str) -> Option<&str> {
        let name = name.to_ascii_lowercase();
        self.headers
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, v)| v.as_str())
    }

    /// Rumpf ganz lesen (höchstens `limit` Bytes).
    pub fn read_body(mut self, limit: usize) -> Result<Vec<u8>, HttpError> {
        let mut out = Vec::new();
        (&mut self.body)
            .take(limit as u64 + 1)
            .read_to_end(&mut out)?;
        if out.len() > limit {
            return Err(HttpError::Protocol("Antwort zu groß".into()));
        }
        Ok(out)
    }
}

/// HTTP-Client mit eigener Zertifikatsliste.
#[derive(Clone)]
pub struct Client {
    tls: Arc<rustls::ClientConfig>,
    /// Zeitlimit für Verbindungsaufbau und einzelne Lesezugriffe
    pub timeout: Duration,
    pub user_agent: String,
}

impl Client {
    /// Client mit den Zertifikaten des Systems (`rustls-native-certs`).
    pub fn new() -> Client {
        Client::with_config(system_tls())
    }

    /// Client, der nur den Zertifikaten `roots` vertraut (Tests mit eigenem Server).
    pub fn with_roots(roots: Vec<CertificateDer<'static>>) -> Client {
        let mut store = rustls::RootCertStore::empty();
        for c in roots {
            let _ = store.add(c);
        }
        Client::with_config(Arc::new(config(store)))
    }

    fn with_config(tls: Arc<rustls::ClientConfig>) -> Client {
        Client {
            tls,
            timeout: Duration::from_secs(10),
            user_agent: format!("JamPlayer/{}", env!("CARGO_PKG_VERSION")),
        }
    }

    /// GET `url` mit zusätzlichen Kopfzeilen; folgt höchstens [`MAX_REDIRECTS`]
    /// Weiterleitungen. Status außerhalb 2xx ist ein Fehler.
    pub fn get(&self, url: &str, headers: &[(&str, &str)]) -> Result<Response, HttpError> {
        let mut u = Url::parse(url).map_err(HttpError::Url)?;
        for _ in 0..=MAX_REDIRECTS {
            let r = self.request(&u, headers)?;
            match r.status {
                301 | 302 | 303 | 307 | 308 => {
                    let loc = r
                        .header("location")
                        .ok_or_else(|| HttpError::Protocol("Weiterleitung ohne Ziel".into()))?;
                    u = u.join(loc).map_err(HttpError::Url)?;
                }
                200..=299 => return Ok(r),
                s => return Err(HttpError::Status(s, r.reason)),
            }
        }
        Err(HttpError::TooManyRedirects)
    }

    /// Anfrage mit Methode und Rumpf (Scrobbling, Y4), ohne Weiterleitung; die Antwort kommt
    /// mit jedem Status zurück (auch 4xx/5xx mit ihrem Rumpf).
    pub fn send(
        &self,
        method: &str,
        url: &str,
        headers: &[(&str, &str)],
        body: &[u8],
    ) -> Result<Response, HttpError> {
        let u = Url::parse(url).map_err(HttpError::Url)?;
        let body = (!body.is_empty() || method != "GET").then_some(body);
        self.request_with(method, &u, headers, body)
    }

    /// Eine Anfrage ohne Weiterleitung.
    fn request(&self, u: &Url, headers: &[(&str, &str)]) -> Result<Response, HttpError> {
        self.request_with("GET", u, headers, None)
    }

    fn request_with(
        &self,
        method: &str,
        u: &Url,
        headers: &[(&str, &str)],
        body: Option<&[u8]>,
    ) -> Result<Response, HttpError> {
        let addrs: Vec<_> = (u.host.as_str(), u.port).to_socket_addrs()?.collect();
        let mut last = io::Error::new(io::ErrorKind::NotFound, "Rechner nicht gefunden");
        let mut tcp = None;
        for a in addrs {
            match TcpStream::connect_timeout(&a, self.timeout) {
                Ok(s) => {
                    tcp = Some(s);
                    break;
                }
                Err(e) => last = e,
            }
        }
        let tcp = tcp.ok_or(last)?;
        tcp.set_read_timeout(Some(self.timeout))?;
        tcp.set_write_timeout(Some(self.timeout))?;
        let _ = tcp.set_nodelay(true);
        let mut conn: Box<dyn Conn> = if u.tls {
            let name =
                ServerName::try_from(u.host.clone()).map_err(|e| HttpError::Tls(e.to_string()))?;
            let c = rustls::ClientConnection::new(self.tls.clone(), name)
                .map_err(|e| HttpError::Tls(e.to_string()))?;
            Box::new(rustls::StreamOwned::new(c, tcp))
        } else {
            Box::new(tcp)
        };
        let mut req = format!(
            "{method} {} HTTP/1.0\r\nHost: {}\r\nUser-Agent: {}\r\nConnection: close\r\n",
            u.path,
            u.host_header(),
            self.user_agent
        );
        if !headers
            .iter()
            .any(|(k, _)| k.eq_ignore_ascii_case("accept"))
        {
            req.push_str("Accept: */*\r\n");
        }
        for (k, v) in headers {
            req.push_str(&format!("{k}: {v}\r\n"));
        }
        if let Some(b) = body {
            req.push_str(&format!("Content-Length: {}\r\n", b.len()));
        }
        req.push_str("\r\n");
        let mut data = req.into_bytes();
        if let Some(b) = body {
            data.extend_from_slice(b);
        }
        conn.write_all(&data).map_err(tls_or_io)?;
        conn.flush().map_err(tls_or_io)?;
        let mut rd = BufReader::new(conn);
        let status_line = read_line(&mut rd)?;
        let (icy, status) = parse_status(&status_line)?;
        let reason = status_line
            .splitn(3, char::is_whitespace)
            .nth(2)
            .unwrap_or("")
            .trim()
            .to_owned();
        let mut headers = Vec::new();
        let mut total = status_line.len();
        loop {
            let line = read_line(&mut rd)?;
            if line.is_empty() {
                break;
            }
            total += line.len();
            if total > MAX_HEAD {
                return Err(HttpError::Protocol("Kopf zu groß".into()));
            }
            if let Some((k, v)) = line.split_once(':') {
                headers.push((k.trim().to_ascii_lowercase(), v.trim().to_owned()));
            }
        }
        let find = |n: &str| headers.iter().find(|(k, _)| k == n).map(|(_, v)| v.clone());
        let chunked =
            find("transfer-encoding").is_some_and(|v| v.to_ascii_lowercase().contains("chunked"));
        let length = find("content-length").and_then(|v| v.parse::<u64>().ok());
        let body: Box<dyn Read + Send + Sync> = if chunked {
            Box::new(Chunked::new(rd))
        } else if let Some(n) = length {
            Box::new(rd.take(n))
        } else {
            Box::new(rd)
        };
        Ok(Response {
            status,
            reason,
            icy,
            url: u.clone(),
            headers,
            body: Body(Box::new(TlsEof(body))),
        })
    }
}

impl Default for Client {
    fn default() -> Self {
        Client::new()
    }
}

/// Rustls meldet einen Abbruch ohne `close_notify` als Fehler; viele Streaming-Server
/// schließen so. Am Rumpfende gilt er als normales Ende.
struct TlsEof(Box<dyn Read + Send + Sync>);

impl Read for TlsEof {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self.0.read(buf) {
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => Ok(0),
            r => r,
        }
    }
}

fn tls_or_io(e: io::Error) -> HttpError {
    match e.get_ref().map(|i| i.to_string()) {
        Some(m) if e.kind() == io::ErrorKind::InvalidData => HttpError::Tls(m),
        _ => HttpError::Io(e),
    }
}

/// Zeile ohne CRLF/LF; Ende der Verbindung vor dem Kopfende ist ein Fehler.
fn read_line(rd: &mut impl BufRead) -> Result<String, HttpError> {
    let mut v = Vec::new();
    let n = rd
        .take(MAX_HEAD as u64)
        .read_until(b'\n', &mut v)
        .map_err(tls_or_io)?;
    if n == 0 {
        return Err(HttpError::Protocol(
            "Verbindung vor dem Kopfende beendet".into(),
        ));
    }
    while v.last().is_some_and(|b| *b == b'\n' || *b == b'\r') {
        v.pop();
    }
    Ok(String::from_utf8_lossy(&v).into_owned())
}

/// `HTTP/1.1 200 OK` oder `ICY 200 OK` → (ICY?, Status).
fn parse_status(line: &str) -> Result<(bool, u16), HttpError> {
    let mut it = line.split_whitespace();
    let proto = it.next().unwrap_or("");
    let icy = proto.eq_ignore_ascii_case("ICY");
    if !icy && !proto.to_ascii_uppercase().starts_with("HTTP/") {
        return Err(HttpError::Protocol(format!("Statuszeile „{line}“")));
    }
    let code = it
        .next()
        .and_then(|c| c.parse().ok())
        .ok_or_else(|| HttpError::Protocol(format!("Statuszeile „{line}“")))?;
    Ok((icy, code))
}

/// `Transfer-Encoding: chunked`.
struct Chunked<R> {
    inner: R,
    left: u64,
    done: bool,
}

impl<R: BufRead> Chunked<R> {
    fn new(inner: R) -> Self {
        Chunked {
            inner,
            left: 0,
            done: false,
        }
    }
}

impl<R: BufRead> Read for Chunked<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.done || buf.is_empty() {
            return Ok(0);
        }
        if self.left == 0 {
            let mut line = String::new();
            self.inner.read_line(&mut line)?;
            let line = line.trim();
            if line.is_empty() {
                // CRLF nach dem vorigen Block
                let mut l2 = String::new();
                self.inner.read_line(&mut l2)?;
                return self.start(l2.trim(), buf);
            }
            return self.start(line, buf);
        }
        self.body(buf)
    }
}

impl<R: BufRead> Chunked<R> {
    fn start(&mut self, line: &str, buf: &mut [u8]) -> io::Result<usize> {
        let size = line.split(';').next().unwrap_or("").trim();
        let n = u64::from_str_radix(size, 16)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "chunked: Größe"))?;
        if n == 0 {
            self.done = true;
            return Ok(0);
        }
        self.left = n;
        self.body(buf)
    }

    fn body(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let max = buf.len().min(self.left as usize);
        let n = self.inner.read(&mut buf[..max])?;
        if n == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        self.left -= n as u64;
        Ok(n)
    }
}

/// TLS-Einstellungen mit dem Anbieter ring. rustls 0.23.49 markiert ihn als veraltet (kein
/// Post-Quanten-Schlüsseltausch); der Vorgabe-Anbieter aws-lc-rs bräuchte cmake und viel
/// C-Code. ring ist begründete Ausnahme (PLAN §6, Rückfrage 272).
#[allow(deprecated)]
fn config(store: rustls::RootCertStore) -> rustls::ClientConfig {
    rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .with_safe_default_protocol_versions()
        .expect("TLS-Versionen")
        .with_root_certificates(store)
        .with_no_client_auth()
}

/// TLS-Einstellungen mit den Zertifikaten des Systems (einmal geladen).
fn system_tls() -> Arc<rustls::ClientConfig> {
    static CFG: OnceLock<Arc<rustls::ClientConfig>> = OnceLock::new();
    CFG.get_or_init(|| {
        let mut store = rustls::RootCertStore::empty();
        let found = rustls_native_certs::load_native_certs();
        for c in found.certs {
            let _ = store.add(c);
        }
        if store.is_empty() {
            eprintln!("Netz: keine Systemzertifikate gefunden (Paket ca-certificates?)");
        }
        Arc::new(config(store))
    })
    .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_lines() {
        assert_eq!(parse_status("HTTP/1.1 200 OK").unwrap(), (false, 200));
        assert_eq!(parse_status("ICY 200 OK").unwrap(), (true, 200));
        assert_eq!(parse_status("HTTP/1.0 302 Found").unwrap(), (false, 302));
        assert!(parse_status("SPDY 200").is_err());
        assert!(parse_status("HTTP/1.1 abc").is_err());
    }

    #[test]
    fn chunked_body() {
        let raw = b"4\r\nWiki\r\n6;x=y\r\npedia \r\n0\r\n\r\n";
        let mut c = Chunked::new(&raw[..]);
        let mut s = String::new();
        c.read_to_string(&mut s).unwrap();
        assert_eq!(s, "Wikipedia ");
    }
}
