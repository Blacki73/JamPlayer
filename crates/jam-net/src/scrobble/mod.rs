//! Scrobbling (Y4): gehörte Titel an ListenBrainz (API v1) sowie Last.fm und Libre.fm
//! (Audioscrobbler-2.0-API) melden.
//!
//! - [`rules`]: wann ein Titel als gehört gilt (Hörzeit statt Position).
//! - [`listenbrainz`], [`audioscrobbler`]: die Dienste.
//! - [`queue`]: Warteschlange auf der Platte (übersteht Programmende und fehlendes Netz).
//! - [`worker`]: [`Scrobbler`] sendet im Hintergrund mit Wartezeiten bei Fehlern.
//!
//! Basisadressen lassen sich für Tests über Umgebungsvariablen auf eigene Attrappen lenken
//! (`JAMPLAYER_LISTENBRAINZ_URL`, `JAMPLAYER_LASTFM_URL`, `JAMPLAYER_LIBREFM_URL` und die
//! zugehörigen `…_AUTH_URL`).

pub mod audioscrobbler;
pub mod listenbrainz;
pub mod queue;
pub mod rules;
pub mod worker;

pub use worker::{Scrobbler, ServiceConfig, ServiceStatus};

/// Ein Titel, wie er gemeldet wird.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Track {
    pub artist: String,
    pub title: String,
    /// leer = unbekannt
    pub album: String,
    /// Sekunden, 0 = unbekannt (Radio)
    pub duration_secs: u32,
}

impl Track {
    /// Meldbar: Interpret und Titel vorhanden.
    pub fn valid(&self) -> bool {
        !self.artist.trim().is_empty() && !self.title.trim().is_empty()
    }
}

/// Ein gehörter Titel mit Startzeit (Unix-Sekunden).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Listen {
    pub track: Track,
    pub listened_at: i64,
}

/// Ein Dienst.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ServiceId {
    ListenBrainz,
    LastFm,
    LibreFm,
}

impl ServiceId {
    pub const ALL: [ServiceId; 3] = [
        ServiceId::ListenBrainz,
        ServiceId::LastFm,
        ServiceId::LibreFm,
    ];

    /// Kennung in Dateien.
    pub fn key(self) -> &'static str {
        match self {
            ServiceId::ListenBrainz => "listenbrainz",
            ServiceId::LastFm => "lastfm",
            ServiceId::LibreFm => "librefm",
        }
    }

    /// Name für die Anzeige.
    pub fn name(self) -> &'static str {
        match self {
            ServiceId::ListenBrainz => "ListenBrainz",
            ServiceId::LastFm => "Last.fm",
            ServiceId::LibreFm => "Libre.fm",
        }
    }

    pub fn from_key(k: &str) -> Option<ServiceId> {
        ServiceId::ALL.into_iter().find(|s| s.key() == k)
    }
}

/// Art eines Fehlers (bestimmt, was mit den Einträgen geschieht).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    /// Netz, Zeitüberschreitung, Server überlastet, Ratenbegrenzung: später erneut
    Network,
    /// Anmeldung ungültig (Token, Sitzung, Schlüssel): anhalten bis zur neuen Anmeldung
    Auth,
    /// Eintrag abgelehnt: verwerfen
    Invalid,
}

/// Fehler beim Senden.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScrobbleError {
    pub kind: ErrorKind,
    pub message: String,
}

impl ScrobbleError {
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        ScrobbleError {
            kind,
            message: message.into(),
        }
    }

    pub(crate) fn net(e: impl std::fmt::Display) -> Self {
        ScrobbleError::new(ErrorKind::Network, e.to_string())
    }
}

impl std::fmt::Display for ScrobbleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ScrobbleError {}

/// Wert einer Umgebungsvariablen (ohne `/` am Ende), sonst `default`.
pub(crate) fn env_or(var: &str, default: &str) -> String {
    match std::env::var(var) {
        Ok(v) if !v.trim().is_empty() => v.trim().to_owned(),
        _ => default.to_owned(),
    }
}

/// Unix-Zeit jetzt (Sekunden).
pub fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}
