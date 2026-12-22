//! Zugangsdaten fürs Scrobbling (Y4): eigene Datei `scrobble-credentials.json` neben
//! `settings.json`, nur für den Besitzer lesbar (Rechte 0600, auch beim Lesen nachgezogen).
//! Der Secret Service (D-Bus) wird nicht genutzt (Rückfrage 309).

use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;

use serde::{Deserialize, Serialize};

/// Name der Datei neben der Sitzungsdatei.
pub const CREDENTIALS_FILE: &str = "scrobble-credentials.json";

/// Zugangsdaten (leer = nicht gesetzt).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScrobbleCredentials {
    pub listenbrainz_token: String,
    /// Nutzername laut `validate-token`
    pub listenbrainz_user: String,
    /// Last.fm: API-Schlüssel und Secret des Nutzers
    pub lastfm_key: String,
    pub lastfm_secret: String,
    /// Sitzungsschlüssel nach der Anmeldung und Nutzername
    pub lastfm_session: String,
    pub lastfm_user: String,
    pub librefm_session: String,
    pub librefm_user: String,
}

impl ScrobbleCredentials {
    /// Aus der Datei (fehlt sie oder ist sie kaputt: leer); zu weite Rechte werden auf 0600
    /// gesetzt.
    pub fn load(path: &Path) -> Self {
        let Ok(text) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        if let Ok(m) = std::fs::metadata(path) {
            if m.permissions().mode() & 0o077 != 0 {
                let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
            }
        }
        serde_json::from_str(&text).unwrap_or_default()
    }

    /// Speichern mit Rechten 0600 (über eine Zwischendatei).
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d)?;
        }
        let tmp = path.with_extension("json.tmp");
        let _ = std::fs::remove_file(&tmp);
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&tmp)?;
        f.write_all(
            serde_json::to_string_pretty(self)
                .unwrap_or_default()
                .as_bytes(),
        )?;
        f.sync_all()?;
        drop(f);
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600))?;
        std::fs::rename(&tmp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_load_mode_0600() {
        let dir = std::env::temp_dir().join(format!("jam-cred-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let p = dir.join(CREDENTIALS_FILE);
        assert_eq!(
            ScrobbleCredentials::load(&p),
            ScrobbleCredentials::default()
        );
        let c = ScrobbleCredentials {
            listenbrainz_token: "tok".into(),
            lastfm_key: "k".into(),
            lastfm_secret: "s".into(),
            ..Default::default()
        };
        c.save(&p).unwrap();
        let mode = std::fs::metadata(&p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        assert_eq!(ScrobbleCredentials::load(&p), c);
        // zu weite Rechte werden beim Lesen eingeschränkt
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o644)).unwrap();
        ScrobbleCredentials::load(&p);
        let mode = std::fs::metadata(&p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
