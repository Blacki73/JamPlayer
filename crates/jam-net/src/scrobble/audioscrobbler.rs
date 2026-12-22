//! Audioscrobbler-2.0-API (Y4) für Last.fm und Libre.fm.
//!
//! - **Signatur:** alle Parameter außer `format` und `callback` nach Namen sortiert, je Name
//!   und Wert (UTF-8) hintereinander, dann das Secret; davon MD5 als Hex-Text (`api_sig`).
//! - **Anmeldung (Desktop):** `auth.getToken` → der Nutzer gibt das Token im Browser frei
//!   (`<auth>?api_key=…&token=…`) → `auth.getSession` liefert Sitzungsschlüssel und Namen.
//! - **Melden:** `track.updateNowPlaying`; `track.scrobble` mit `artist[i]`, `track[i]`,
//!   `timestamp[i]`, `album[i]`, `duration[i]` für bis zu [`MAX_BATCH`] Titel.
//! - **Fehler:** Antwort `{"error": n, "message": …}`; 4, 9, 10, 13, 14, 15, 26 = Anmeldung,
//!   8, 11, 16, 29 = später erneut, sonst ungültig.
//!
//! Last.fm verlangt einen eigenen API-Schlüssel mit Secret (vom Nutzer eingetragen, nichts im
//! Repo). Für Libre.fm gilt ein fester Schlüssel von JamPlayer (Rückfrage 307).

use serde_json::Value;

use super::{env_or, ErrorKind, Listen, ScrobbleError, ServiceId, Track};
use crate::http::Client;
use crate::radiobrowser::encode;

/// Höchstzahl der Titel je `track.scrobble`.
pub const MAX_BATCH: usize = 50;

pub const LASTFM_BASE: &str = "https://ws.audioscrobbler.com/2.0/";
pub const LASTFM_AUTH: &str = "https://www.last.fm/api/auth/";
pub const LIBREFM_BASE: &str = "https://libre.fm/2.0/";
pub const LIBREFM_AUTH: &str = "https://libre.fm/api/auth/";
/// Schlüssel und Secret von JamPlayer für Libre.fm (Rückfrage 307; Libre.fm prüft keine
/// Registrierung, es reicht eine 32-stellige Kennung).
pub const LIBREFM_KEY: &str = "4a616d506c617965722d4c696272652d";
pub const LIBREFM_SECRET: &str = "4a616d506c617965722d536563726574";

/// Adressen eines Dienstes: (API, Freigabeseite); über `JAMPLAYER_LASTFM_URL`,
/// `JAMPLAYER_LASTFM_AUTH_URL`, `JAMPLAYER_LIBREFM_URL`, `JAMPLAYER_LIBREFM_AUTH_URL`
/// umlenkbar.
pub fn endpoints(id: ServiceId) -> (String, String) {
    match id {
        ServiceId::LibreFm => (
            env_or("JAMPLAYER_LIBREFM_URL", LIBREFM_BASE),
            env_or("JAMPLAYER_LIBREFM_AUTH_URL", LIBREFM_AUTH),
        ),
        _ => (
            env_or("JAMPLAYER_LASTFM_URL", LASTFM_BASE),
            env_or("JAMPLAYER_LASTFM_AUTH_URL", LASTFM_AUTH),
        ),
    }
}

/// Signatur zu `params` (siehe Moduldoku).
pub fn sign(params: &[(String, String)], secret: &str) -> String {
    let mut p: Vec<&(String, String)> = params
        .iter()
        .filter(|(k, _)| k != "format" && k != "callback")
        .collect();
    p.sort_by(|a, b| a.0.cmp(&b.0));
    let mut s = String::new();
    for (k, v) in p {
        s.push_str(k);
        s.push_str(v);
    }
    s.push_str(secret);
    crate::md5::hex(s.as_bytes())
}

/// Art eines API-Fehlercodes.
pub fn error_kind(code: i64) -> ErrorKind {
    match code {
        4 | 9 | 10 | 13 | 14 | 15 | 26 => ErrorKind::Auth,
        8 | 11 | 16 | 29 => ErrorKind::Network,
        _ => ErrorKind::Invalid,
    }
}

/// Ein Zugang.
#[derive(Clone)]
pub struct Audioscrobbler {
    pub client: Client,
    /// API-Adresse (endet auf `/`)
    pub base: String,
    /// Freigabeseite
    pub auth_page: String,
    pub key: String,
    pub secret: String,
    /// Sitzungsschlüssel (leer = nicht angemeldet)
    pub session: String,
}

impl Audioscrobbler {
    /// Zugang mit Schlüssel, Secret und Sitzung.
    pub fn new(client: Client, id: ServiceId, key: &str, secret: &str, session: &str) -> Self {
        let (base, auth_page) = endpoints(id);
        Audioscrobbler {
            client,
            base,
            auth_page,
            key: key.trim().to_owned(),
            secret: secret.trim().to_owned(),
            session: session.trim().to_owned(),
        }
    }

    /// Signierte Parameter samt `method`, `api_key`, (`sk`), `api_sig`, `format=json`.
    pub fn params(
        &self,
        method: &str,
        mut p: Vec<(String, String)>,
        sk: bool,
    ) -> Vec<(String, String)> {
        p.push(("method".into(), method.into()));
        p.push(("api_key".into(), self.key.clone()));
        if sk {
            p.push(("sk".into(), self.session.clone()));
        }
        let sig = sign(&p, &self.secret);
        p.push(("api_sig".into(), sig));
        p.push(("format".into(), "json".into()));
        p
    }

    fn call(
        &self,
        http: &str,
        method: &str,
        p: Vec<(String, String)>,
        sk: bool,
    ) -> Result<Value, ScrobbleError> {
        if self.key.is_empty() || self.secret.is_empty() {
            return Err(ScrobbleError::new(
                ErrorKind::Auth,
                "API-Schlüssel oder Secret fehlt",
            ));
        }
        if sk && self.session.is_empty() {
            return Err(ScrobbleError::new(ErrorKind::Auth, "nicht angemeldet"));
        }
        let form: Vec<String> = self
            .params(method, p, sk)
            .iter()
            .map(|(k, v)| format!("{}={}", encode(k), encode(v)))
            .collect();
        let form = form.join("&");
        let r = if http == "GET" {
            let sep = if self.base.contains('?') { '&' } else { '?' };
            self.client.send(
                "GET",
                &format!("{}{sep}{form}", self.base),
                &[("Accept", "application/json")],
                &[],
            )
        } else {
            self.client.send(
                "POST",
                &self.base,
                &[
                    (
                        "Content-Type",
                        "application/x-www-form-urlencoded; charset=utf-8",
                    ),
                    ("Accept", "application/json"),
                ],
                form.as_bytes(),
            )
        }
        .map_err(ScrobbleError::net)?;
        let status = r.status;
        let v: Option<Value> = r
            .read_body(1 << 20)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok());
        match v {
            Some(v) if v.get("error").is_some() => {
                let code = v["error"].as_i64().unwrap_or(0);
                let msg = v
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("Fehler")
                    .to_owned();
                Err(ScrobbleError::new(
                    error_kind(code),
                    format!("{code}: {msg}"),
                ))
            }
            Some(v) if (200..300).contains(&status) => Ok(v),
            _ if status >= 500 || status == 429 || (200..300).contains(&status) => Err(
                ScrobbleError::new(ErrorKind::Network, format!("HTTP {status}")),
            ),
            _ if status == 401 || status == 403 => Err(ScrobbleError::new(
                ErrorKind::Auth,
                format!("HTTP {status}"),
            )),
            _ => Err(ScrobbleError::new(
                ErrorKind::Invalid,
                format!("HTTP {status}"),
            )),
        }
    }

    /// Anmeldung, Schritt 1: Token holen.
    pub fn get_token(&self) -> Result<String, ScrobbleError> {
        let v = self.call("GET", "auth.getToken", Vec::new(), false)?;
        v.get("token")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| ScrobbleError::new(ErrorKind::Network, "Antwort ohne Token"))
    }

    /// Adresse der Freigabe im Browser.
    pub fn auth_url(&self, token: &str) -> String {
        let sep = if self.auth_page.contains('?') {
            '&'
        } else {
            '?'
        };
        format!(
            "{}{sep}api_key={}&token={}",
            self.auth_page,
            encode(&self.key),
            encode(token)
        )
    }

    /// Anmeldung, Schritt 2 (nach der Freigabe): (Sitzungsschlüssel, Nutzername).
    pub fn get_session(&self, token: &str) -> Result<(String, String), ScrobbleError> {
        let v = self.call(
            "GET",
            "auth.getSession",
            vec![("token".into(), token.to_owned())],
            false,
        )?;
        let s = &v["session"];
        match (s["key"].as_str(), s["name"].as_str()) {
            (Some(k), n) => Ok((k.to_owned(), n.unwrap_or_default().to_owned())),
            _ => Err(ScrobbleError::new(
                ErrorKind::Network,
                "Antwort ohne Sitzung",
            )),
        }
    }

    /// „Spielt gerade“.
    pub fn now_playing(&self, t: &Track) -> Result<(), ScrobbleError> {
        let mut p = vec![
            ("artist".to_owned(), t.artist.trim().to_owned()),
            ("track".to_owned(), t.title.trim().to_owned()),
        ];
        if !t.album.trim().is_empty() {
            p.push(("album".into(), t.album.trim().to_owned()));
        }
        if t.duration_secs > 0 {
            p.push(("duration".into(), t.duration_secs.to_string()));
        }
        self.call("POST", "track.updateNowPlaying", p, true)
            .map(|_| ())
    }

    /// Bis zu [`MAX_BATCH`] gehörte Titel; Ergebnis: (angenommen, ignoriert).
    pub fn scrobble(&self, listens: &[Listen]) -> Result<(u32, u32), ScrobbleError> {
        let mut p = Vec::new();
        for (i, l) in listens.iter().take(MAX_BATCH).enumerate() {
            let t = &l.track;
            p.push((format!("artist[{i}]"), t.artist.trim().to_owned()));
            p.push((format!("track[{i}]"), t.title.trim().to_owned()));
            p.push((format!("timestamp[{i}]"), l.listened_at.to_string()));
            if !t.album.trim().is_empty() {
                p.push((format!("album[{i}]"), t.album.trim().to_owned()));
            }
            if t.duration_secs > 0 {
                p.push((format!("duration[{i}]"), t.duration_secs.to_string()));
            }
        }
        let v = self.call("POST", "track.scrobble", p, true)?;
        let attr = &v["scrobbles"]["@attr"];
        let num = |k: &str| match &attr[k] {
            Value::Number(n) => n.as_u64().unwrap_or(0) as u32,
            Value::String(s) => s.parse().unwrap_or(0),
            _ => 0,
        };
        Ok((num("accepted"), num("ignored")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Signatur mit festen Werten (Soll-Werte mit einem unabhängigen MD5-Programm gerechnet:
    /// `md5("api_keyKEYmethodauth.getSessiontokenTOKSECRET")`).
    #[test]
    fn signature_fixed_values() {
        let p = vec![
            ("token".to_owned(), "TOK".to_owned()),
            ("method".to_owned(), "auth.getSession".to_owned()),
            ("api_key".to_owned(), "KEY".to_owned()),
            ("format".to_owned(), "json".to_owned()),
        ];
        assert_eq!(sign(&p, "SECRET"), "0bf279e021f3a81b4553dd7e76cf72ad");
        // Umlaute als UTF-8, Reihenfolge nach Bytes (artist[0] vor method)
        let p = vec![
            ("method".to_owned(), "track.scrobble".to_owned()),
            ("artist[0]".to_owned(), "Bänd".to_owned()),
        ];
        assert_eq!(sign(&p, "s"), "27002fdfdb70ff8d8c7c7b854fa1fa99");
    }

    #[test]
    fn error_kinds() {
        assert_eq!(error_kind(9), ErrorKind::Auth);
        assert_eq!(error_kind(14), ErrorKind::Auth);
        assert_eq!(error_kind(11), ErrorKind::Network);
        assert_eq!(error_kind(29), ErrorKind::Network);
        assert_eq!(error_kind(6), ErrorKind::Invalid);
    }
}
