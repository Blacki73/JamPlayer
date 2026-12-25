//! ListenBrainz, API v1 (Y4): `POST /1/submit-listens` mit `playing_now`, `single` und
//! `import`, Anmeldung über das Nutzer-Token (`Authorization: Token …`), Prüfen mit
//! `GET /1/validate-token`.

use serde_json::{json, Map, Value};

use super::{env_or, ErrorKind, Listen, ScrobbleError, Track};
use crate::http::Client;

/// Basisadresse des Dienstes.
pub const DEFAULT_BASE: &str = "https://api.listenbrainz.org";
/// Umlenkung (Tests).
pub const ENV_BASE: &str = "JAMPLAYER_LISTENBRAINZ_URL";
/// Größte Zahl der Einträge je Anfrage (der Dienst erlaubt 1000).
pub const MAX_BATCH: usize = 50;

/// Basisadresse (Umgebung oder Vorgabe).
pub fn base() -> String {
    env_or(ENV_BASE, DEFAULT_BASE)
}

/// Ein Zugang.
#[derive(Clone)]
pub struct ListenBrainz {
    pub client: Client,
    pub base: String,
    pub token: String,
}

fn metadata(t: &Track) -> Value {
    let mut info = Map::new();
    if t.duration_secs > 0 {
        info.insert(
            "duration_ms".into(),
            json!(u64::from(t.duration_secs) * 1000),
        );
    }
    info.insert("media_player".into(), json!("JAM|Player"));
    info.insert("submission_client".into(), json!("JAM|Player"));
    info.insert(
        "submission_client_version".into(),
        json!(env!("CARGO_PKG_VERSION")),
    );
    let mut m = Map::new();
    m.insert("artist_name".into(), json!(t.artist.trim()));
    m.insert("track_name".into(), json!(t.title.trim()));
    if !t.album.trim().is_empty() {
        m.insert("release_name".into(), json!(t.album.trim()));
    }
    m.insert("additional_info".into(), Value::Object(info));
    Value::Object(m)
}

/// Rumpf einer Anfrage.
pub fn body(listen_type: &str, listens: &[(Option<i64>, &Track)]) -> Value {
    let payload: Vec<Value> = listens
        .iter()
        .map(|(at, t)| {
            let mut m = Map::new();
            if let Some(at) = at {
                m.insert("listened_at".into(), json!(at));
            }
            m.insert("track_metadata".into(), metadata(t));
            Value::Object(m)
        })
        .collect();
    json!({ "listen_type": listen_type, "payload": payload })
}

impl ListenBrainz {
    pub fn new(client: Client, base: String, token: String) -> Self {
        ListenBrainz {
            client,
            base: base.trim_end_matches('/').to_owned(),
            token,
        }
    }

    fn auth(&self) -> String {
        format!("Token {}", self.token.trim())
    }

    fn post(&self, body: &Value) -> Result<(), ScrobbleError> {
        if self.token.trim().is_empty() {
            return Err(ScrobbleError::new(ErrorKind::Auth, "kein Token"));
        }
        let data = body.to_string();
        let auth = self.auth();
        let r = self
            .client
            .send(
                "POST",
                &format!("{}/1/submit-listens", self.base),
                &[
                    ("Authorization", &auth),
                    ("Content-Type", "application/json"),
                    ("Accept", "application/json"),
                ],
                data.as_bytes(),
            )
            .map_err(ScrobbleError::net)?;
        let status = r.status;
        let text = r
            .read_body(1 << 20)
            .map(|b| String::from_utf8_lossy(&b).into_owned())
            .unwrap_or_default();
        let msg = || {
            serde_json::from_str::<Value>(&text)
                .ok()
                .and_then(|v| v.get("error").and_then(Value::as_str).map(str::to_owned))
                .unwrap_or_else(|| format!("HTTP {status}"))
        };
        match status {
            200..=299 => Ok(()),
            401 | 403 => Err(ScrobbleError::new(ErrorKind::Auth, msg())),
            400 | 413 => Err(ScrobbleError::new(ErrorKind::Invalid, msg())),
            _ => Err(ScrobbleError::new(ErrorKind::Network, msg())),
        }
    }

    /// „Spielt gerade“.
    pub fn now_playing(&self, t: &Track) -> Result<(), ScrobbleError> {
        self.post(&body("playing_now", &[(None, t)]))
    }

    /// Gehörte Titel (einer: `single`, mehrere: `import`; höchstens [`MAX_BATCH`]).
    pub fn submit(&self, listens: &[Listen]) -> Result<(), ScrobbleError> {
        if listens.is_empty() {
            return Ok(());
        }
        let items: Vec<(Option<i64>, &Track)> = listens
            .iter()
            .take(MAX_BATCH)
            .map(|l| (Some(l.listened_at), &l.track))
            .collect();
        let kind = if items.len() == 1 { "single" } else { "import" };
        self.post(&body(kind, &items))
    }

    /// Token prüfen; Ergebnis: Nutzername.
    pub fn validate(&self) -> Result<String, ScrobbleError> {
        let auth = self.auth();
        let r = self
            .client
            .send(
                "GET",
                &format!("{}/1/validate-token", self.base),
                &[("Authorization", &auth), ("Accept", "application/json")],
                &[],
            )
            .map_err(ScrobbleError::net)?;
        let status = r.status;
        let v: Value = r
            .read_body(1 << 20)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or(Value::Null);
        if status >= 500 || v.is_null() {
            return Err(ScrobbleError::new(
                ErrorKind::Network,
                format!("HTTP {status}"),
            ));
        }
        if v.get("valid").and_then(Value::as_bool) == Some(true) {
            Ok(v.get("user_name")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned())
        } else {
            Err(ScrobbleError::new(
                ErrorKind::Auth,
                v.get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("Token ungültig")
                    .to_owned(),
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn body_shapes() {
        let t = Track {
            artist: "Band".into(),
            title: "Lied".into(),
            album: String::new(),
            duration_secs: 61,
        };
        let now = body("playing_now", &[(None, &t)]);
        assert_eq!(now["listen_type"], "playing_now");
        assert!(now["payload"][0].get("listened_at").is_none());
        let md = &now["payload"][0]["track_metadata"];
        assert_eq!(md["artist_name"], "Band");
        assert_eq!(md["track_name"], "Lied");
        assert!(md.get("release_name").is_none());
        assert_eq!(md["additional_info"]["duration_ms"], 61000);
        assert_eq!(md["additional_info"]["submission_client"], "JAM|Player");
        let one = body("single", &[(Some(1_700_000_000), &t)]);
        assert_eq!(one["payload"][0]["listened_at"], 1_700_000_000);
    }
}
