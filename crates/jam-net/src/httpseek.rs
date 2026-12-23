//! Spulbare HTTP-Quelle (Y5, Podcasts): eine Datei auf einem HTTP-Server, gelesen über
//! Range-Anfragen (`Range: bytes=N-`).
//!
//! Die erste Antwort (ohne Range) wird weitergelesen; erst ein Sprung öffnet eine neue
//! Verbindung ab der Zielstelle. Kurze Sprünge nach vorn (bis [`SKIP_LIMIT`]) werden durch
//! Weiterlesen erledigt. Kann der Server keine Bereiche (Antwort 200 statt 206), liest die
//! Quelle von vorn bis zur Zielstelle (langsam, aber richtig).

use std::io::{self, Read, Seek, SeekFrom};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use jam_audio::SeekSource;

use crate::http::{Body, Client, HttpError, Response};

/// Sprünge nach vorn bis zu dieser Länge werden weitergelesen statt neu angefragt.
pub const SKIP_LIMIT: u64 = 256 * 1024;

/// Spulbare Quelle über HTTP.
pub struct HttpSeek {
    client: Client,
    /// Adresse nach den Weiterleitungen
    url: String,
    len: Option<u64>,
    /// Server kann Bereiche (`Accept-Ranges: bytes` bzw. 206)
    pub ranges: bool,
    pos: u64,
    body: Option<Body>,
    body_pos: u64,
    closed: Arc<AtomicBool>,
    /// Anzahl der Anfragen (Tests)
    pub requests: u32,
}

impl HttpSeek {
    /// Aus der ersten Antwort (Status 200, Rumpf ab Byte 0).
    pub fn from_response(client: Client, r: Response) -> HttpSeek {
        let len = r.header("content-length").and_then(|v| v.parse().ok());
        let ranges = r
            .header("accept-ranges")
            .is_some_and(|v| v.to_ascii_lowercase().contains("bytes"));
        HttpSeek {
            client,
            url: r.url.to_string(),
            len,
            ranges,
            pos: 0,
            body: Some(r.body),
            body_pos: 0,
            closed: Arc::new(AtomicBool::new(false)),
            requests: 1,
        }
    }

    /// `url` öffnen.
    pub fn open(client: Client, url: &str) -> Result<HttpSeek, HttpError> {
        let r = client.get(url, &[])?;
        Ok(HttpSeek::from_response(client, r))
    }

    /// Schalter zum Beenden (ein laufendes `read` endet danach mit einem Fehler).
    pub fn closer(&self) -> Arc<AtomicBool> {
        self.closed.clone()
    }

    fn reopen(&mut self, at: u64) -> io::Result<()> {
        self.body = None;
        let range = format!("bytes={at}-");
        let headers: Vec<(&str, &str)> = if at > 0 {
            vec![("Range", range.as_str())]
        } else {
            Vec::new()
        };
        self.requests += 1;
        let r = self
            .client
            .get(&self.url, &headers)
            .map_err(|e| io::Error::other(e.to_string()))?;
        if r.status == 206 {
            self.ranges = true;
            // Gesamtlänge aus `Content-Range: bytes a-b/N`
            if self.len.is_none() {
                self.len = r
                    .header("content-range")
                    .and_then(|v| v.rsplit('/').next()?.trim().parse().ok());
            }
            self.body = Some(r.body);
            self.body_pos = at;
        } else {
            // ganzer Rumpf: bis zur Zielstelle überlesen
            self.ranges = false;
            self.body = Some(r.body);
            self.body_pos = 0;
            self.skip_to(at)?;
        }
        Ok(())
    }

    fn skip_to(&mut self, at: u64) -> io::Result<()> {
        let mut buf = [0u8; 16 * 1024];
        while self.body_pos < at {
            let n = (at - self.body_pos).min(buf.len() as u64) as usize;
            let Some(b) = self.body.as_mut() else {
                return Ok(());
            };
            let got = b.read(&mut buf[..n])?;
            if got == 0 {
                return Ok(());
            }
            self.body_pos += got as u64;
        }
        Ok(())
    }
}

impl Read for HttpSeek {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.closed.load(Ordering::Relaxed) {
            return Err(io::Error::other("geschlossen"));
        }
        if buf.is_empty() || self.len.is_some_and(|l| self.pos >= l) {
            return Ok(0);
        }
        let near = self.body.is_some()
            && self.pos >= self.body_pos
            && self.pos - self.body_pos <= SKIP_LIMIT;
        if !near {
            self.reopen(self.pos)?;
        } else if self.pos > self.body_pos {
            self.skip_to(self.pos)?;
        }
        let Some(b) = self.body.as_mut() else {
            return Ok(0);
        };
        let n = b.read(buf)?;
        self.body_pos += n as u64;
        self.pos = self.body_pos;
        Ok(n)
    }
}

impl Seek for HttpSeek {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        let p = match pos {
            SeekFrom::Start(p) => Some(p),
            SeekFrom::Current(d) => self.pos.checked_add_signed(d),
            SeekFrom::End(d) => self
                .len
                .ok_or_else(|| io::Error::other("Länge unbekannt"))?
                .checked_add_signed(d),
        }
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "vor dem Anfang"))?;
        self.pos = p;
        Ok(p)
    }
}

impl SeekSource for HttpSeek {
    fn byte_len(&self) -> Option<u64> {
        self.len
    }
}

/// Ist die Antwort eine Datei (keine Live-Sendung): Status 200, Länge bekannt, keine
/// ICY-Kopfzeilen?
pub fn is_file_response(r: &Response) -> bool {
    r.status == 200
        && !r.icy
        && r.header("content-length")
            .and_then(|v| v.parse::<u64>().ok())
            .is_some_and(|n| n > 0)
        && !r
            .headers
            .iter()
            .any(|(k, _)| k.starts_with("icy-") || k == "ice-audio-info")
}
