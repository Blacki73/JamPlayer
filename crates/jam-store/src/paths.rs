//! Ablageorte (H5d, Entscheidung des Projektinhabers 2026-12-24).
//!
//! - [`config_dir`]: `$XDG_CONFIG_HOME/jamplayer` (nur absolut), sonst `~/.config/jamplayer` –
//!   Datenbank, `settings.json`, `smart-playlists.json`, `scrobble-queue.json`,
//!   `scrobble-credentials.json`, Skin-Einstellungen, installierte Skins (`skins/`).
//! - [`legacy_dir`]: `$XDG_DATA_HOME/jamplayer`, sonst `~/.local/share/jamplayer` – bisheriger
//!   Ort; bleibt für heruntergeladene Podcast-Folgen und als zweiter Skin-Ordner.
//! - [`adopt_legacy`]: Dateien vom bisherigen Ort einmalig kopieren (Original bleibt).
//!   Bibliothek und Podcasts liest die Datenbank beim ersten Start selbst ein.

use std::path::{Path, PathBuf};

/// Unterordner beider Orte.
pub const APP: &str = "jamplayer";
/// Skin-Ordner (unter beiden Orten).
pub const SKINS: &str = "skins";

/// Dateien, die vom bisherigen Ort übernommen werden: (bisher, neu).
pub const LEGACY_FILES: &[(&str, &str)] = &[
    ("scrobble-queue.json", "scrobble-queue.json"),
    ("library/smart-playlists.json", "smart-playlists.json"),
];

fn base(var: &str, fallback: &str) -> Option<PathBuf> {
    base_from(std::env::var_os(var), std::env::var_os("HOME"), fallback)
}

/// Basisordner aus dem Wert einer XDG-Variable (nur absolut, nicht leer) bzw. `$HOME/fallback`.
pub fn base_from(
    xdg: Option<std::ffi::OsString>,
    home: Option<std::ffi::OsString>,
    fallback: &str,
) -> Option<PathBuf> {
    xdg.filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            home.filter(|v| !v.is_empty())
                .map(|h| PathBuf::from(h).join(fallback))
        })
        .map(|b| b.join(APP))
}

/// Konfigurationsordner (Datenbank, Einstellungen, Zustand).
pub fn config_dir() -> Option<PathBuf> {
    base("XDG_CONFIG_HOME", ".config")
}

/// Bisheriger Datenordner (Podcast-Folgen; Quelle der Übernahme).
pub fn legacy_dir() -> Option<PathBuf> {
    base("XDG_DATA_HOME", ".local/share")
}

/// Datenbankdatei am Standardort.
pub fn db_file() -> Option<PathBuf> {
    config_dir().map(|d| d.join(crate::DB_FILE))
}

/// Skin-Ordner in der Reihenfolge des Vorrangs: `~/.config/jamplayer/skins`, dann der
/// bisherige `~/.local/share/jamplayer/skins` (bei gleichem Namen gewinnt der erste).
pub fn skin_dirs() -> Vec<PathBuf> {
    [config_dir(), legacy_dir()]
        .into_iter()
        .flatten()
        .map(|d| d.join(SKINS))
        .collect()
}

/// J3: Ordner der mitgelieferten Skins (`theme-jamdark.md` §6, `jamps-format.md` §5): im
/// AppImage `$APPDIR/usr/share/jamplayer/skins` (nur absolut), dann `jamplayer/skins` unter
/// jedem Eintrag von `$XDG_DATA_DIRS` (ohne Angabe `/usr/local/share:/usr/share`).
pub fn bundled_skin_dirs() -> Vec<PathBuf> {
    bundled_skin_dirs_from(
        std::env::var_os("APPDIR"),
        std::env::var_os("XDG_DATA_DIRS"),
    )
}

/// Wie [`bundled_skin_dirs`] aus den Werten der Variablen (für Tests).
pub fn bundled_skin_dirs_from(
    appdir: Option<std::ffi::OsString>,
    data_dirs: Option<std::ffi::OsString>,
) -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Some(a) = appdir.map(PathBuf::from).filter(|p| p.is_absolute()) {
        v.push(a.join("usr/share").join(APP).join(SKINS));
    }
    let dirs = data_dirs
        .filter(|d| !d.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    for d in std::env::split_paths(&dirs).filter(|p| p.is_absolute()) {
        let p = d.join(APP).join(SKINS);
        if !v.contains(&p) {
            v.push(p);
        }
    }
    v
}

/// Ziel für „Skin installieren“.
pub fn install_skin_dir() -> Option<PathBuf> {
    config_dir().map(|d| d.join(SKINS))
}

/// `from` nach `to` kopieren, wenn `to` fehlt und `from` da ist (Original bleibt). Liefert, ob
/// kopiert wurde.
pub fn adopt(from: &Path, to: &Path) -> std::io::Result<bool> {
    if to.exists() || !from.is_file() {
        return Ok(false);
    }
    if let Some(d) = to.parent() {
        std::fs::create_dir_all(d)?;
    }
    // erst unter anderem Namen, dann umbenennen: nie halb übernommen
    let mut tmp = to.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    std::fs::copy(from, &tmp)?;
    std::fs::rename(&tmp, to)?;
    Ok(true)
}

/// [`LEGACY_FILES`] von `legacy` nach `config` übernehmen; liefert die übernommenen Ziele.
/// Fehler werden gemeldet, nicht abgebrochen.
pub fn adopt_files(legacy: &Path, config: &Path) -> Vec<PathBuf> {
    let mut done = Vec::new();
    for (old, new) in LEGACY_FILES {
        let (from, to) = (legacy.join(old), config.join(new));
        match adopt(&from, &to) {
            Ok(true) => done.push(to),
            Ok(false) => {}
            Err(e) => eprintln!("{} nicht übernommen: {e}", from.display()),
        }
    }
    done
}

/// Übernahme am Standardort (beim Start).
pub fn adopt_legacy() -> Vec<PathBuf> {
    match (legacy_dir(), config_dir()) {
        (Some(l), Some(c)) if l != c => adopt_files(&l, &c),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bases_and_adoption() {
        let h = Some("/home/u".into());
        assert_eq!(
            base_from(None, h.clone(), ".config"),
            Some(PathBuf::from("/home/u/.config/jamplayer"))
        );
        assert_eq!(
            base_from(Some("rel".into()), h.clone(), ".config"),
            Some(PathBuf::from("/home/u/.config/jamplayer"))
        );
        assert_eq!(
            base_from(Some("/x".into()), h, ".config"),
            Some(PathBuf::from("/x/jamplayer"))
        );
        assert_eq!(base_from(Some("".into()), None, ".config"), None);
        let d = std::env::temp_dir().join(format!("jam-paths-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (old, new) = (d.join("share"), d.join("config"));
        std::fs::create_dir_all(old.join("library")).unwrap();
        std::fs::write(old.join("scrobble-queue.json"), "q").unwrap();
        std::fs::write(old.join("library/smart-playlists.json"), "s").unwrap();
        let done = adopt_files(&old, &new);
        assert_eq!(done.len(), 2);
        assert_eq!(
            std::fs::read_to_string(new.join("smart-playlists.json")).unwrap(),
            "s"
        );
        assert!(old.join("scrobble-queue.json").exists(), "Original bleibt");
        // vorhandenes Ziel wird nicht überschrieben
        std::fs::write(new.join("scrobble-queue.json"), "neu").unwrap();
        assert!(adopt_files(&old, &new).is_empty());
        assert_eq!(
            std::fs::read_to_string(new.join("scrobble-queue.json")).unwrap(),
            "neu"
        );
        let _ = std::fs::remove_dir_all(d);
    }
}
