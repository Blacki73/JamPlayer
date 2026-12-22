//! Einfache HTTP(S)-Adressen: Schema, Rechner, Port, Pfad (mit Abfrage).

use std::fmt;

/// Eine `http://`- oder `https://`-Adresse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Url {
    pub tls: bool,
    /// Rechnername oder IP (IPv6 ohne Klammern)
    pub host: String,
    pub port: u16,
    /// Pfad mit Abfrage, beginnt mit `/`
    pub path: String,
}

impl Url {
    /// Adresse lesen; andere Schemata und Angaben mit Benutzername werden abgelehnt.
    pub fn parse(s: &str) -> Result<Url, String> {
        let s = s.trim();
        let (tls, rest) = if let Some(r) = strip_ci(s, "http://") {
            (false, r)
        } else if let Some(r) = strip_ci(s, "https://") {
            (true, r)
        } else {
            return Err(format!("keine HTTP-Adresse: {s}"));
        };
        // Fragment gehört nicht zur Anfrage
        let rest = rest.split('#').next().unwrap_or("");
        let (auth, path) = match rest.find(['/', '?']) {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, "/"),
        };
        if auth.contains('@') {
            return Err("Adressen mit Benutzername werden nicht unterstützt".into());
        }
        let default = if tls { 443 } else { 80 };
        let (host, port) = if let Some(v6) = auth.strip_prefix('[') {
            let end = v6.find(']').ok_or("ungültige IPv6-Adresse")?;
            let port = match &v6[end + 1..] {
                "" => default,
                p => p
                    .strip_prefix(':')
                    .and_then(|p| p.parse().ok())
                    .ok_or("ungültiger Port")?,
            };
            (v6[..end].to_owned(), port)
        } else {
            match auth.rsplit_once(':') {
                Some((h, "")) => (h.to_owned(), default),
                Some((h, p)) => (h.to_owned(), p.parse().map_err(|_| "ungültiger Port")?),
                None => (auth.to_owned(), default),
            }
        };
        if host.is_empty() {
            return Err(format!("kein Rechner in {s}"));
        }
        let path = if path.starts_with('?') {
            format!("/{path}")
        } else {
            path.to_owned()
        };
        Ok(Url {
            tls,
            host,
            port,
            path,
        })
    }

    /// Ziel einer Weiterleitung (`Location`): absolut, ab Wurzel oder relativ zum Pfad.
    pub fn join(&self, loc: &str) -> Result<Url, String> {
        let loc = loc.trim();
        if loc.contains("://") {
            return Url::parse(loc);
        }
        if let Some(rest) = loc.strip_prefix("//") {
            let scheme = if self.tls { "https" } else { "http" };
            return Url::parse(&format!("{scheme}://{rest}"));
        }
        let path = if loc.starts_with('/') {
            loc.to_owned()
        } else {
            let base = self.path.split('?').next().unwrap_or("/");
            let dir = &base[..base.rfind('/').map_or(0, |i| i + 1)];
            format!("{}{loc}", if dir.is_empty() { "/" } else { dir })
        };
        Ok(Url {
            path,
            ..self.clone()
        })
    }

    /// `Host`-Kopfzeile (Port nur, wenn nicht Standard).
    pub fn host_header(&self) -> String {
        let h = if self.host.contains(':') {
            format!("[{}]", self.host)
        } else {
            self.host.clone()
        };
        if self.port == if self.tls { 443 } else { 80 } {
            h
        } else {
            format!("{h}:{}", self.port)
        }
    }

    /// Dateiendung des Pfads (klein, ohne Abfrage), z. B. `pls`.
    pub fn extension(&self) -> Option<String> {
        let p = self.path.split(['?', '#']).next()?;
        let name = p.rsplit('/').next()?;
        let (_, ext) = name.rsplit_once('.')?;
        Some(ext.to_ascii_lowercase()).filter(|e| !e.is_empty())
    }
}

impl fmt::Display for Url {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let scheme = if self.tls { "https" } else { "http" };
        write!(f, "{scheme}://{}{}", self.host_header(), self.path)
    }
}

fn strip_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    let head = s.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix)
        .then(|| &s[prefix.len()..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_join() {
        let u = Url::parse("http://127.0.0.1:8000/live/stream.mp3?x=1#f").unwrap();
        assert_eq!(
            (u.tls, u.host.as_str(), u.port, u.path.as_str()),
            (false, "127.0.0.1", 8000, "/live/stream.mp3?x=1")
        );
        assert_eq!(u.extension().as_deref(), Some("mp3"));
        assert_eq!(u.to_string(), "http://127.0.0.1:8000/live/stream.mp3?x=1");
        let h = Url::parse("HTTPS://radio.example").unwrap();
        assert_eq!((h.tls, h.port, h.path.as_str()), (true, 443, "/"));
        assert_eq!(h.host_header(), "radio.example");
        assert_eq!(
            u.join("other.pls").unwrap().to_string(),
            "http://127.0.0.1:8000/live/other.pls"
        );
        assert_eq!(u.join("/a").unwrap().path, "/a");
        assert_eq!(
            u.join("https://x:9/y").unwrap().to_string(),
            "https://x:9/y"
        );
        assert_eq!(u.join("//h/z").unwrap().to_string(), "http://h/z");
        let v6 = Url::parse("http://[::1]:8080?q").unwrap();
        assert_eq!(
            (v6.host.as_str(), v6.port, v6.path.as_str()),
            ("::1", 8080, "/?q")
        );
        assert_eq!(v6.host_header(), "[::1]:8080");
        assert!(Url::parse("ftp://x").is_err());
        assert!(Url::parse("http://u:p@x/").is_err());
        assert!(Url::parse("http:///x").is_err());
    }
}
