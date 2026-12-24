//! Podcasts (Y5, JamPlayer-Festlegung; Rückfragen 313 ff.).
//!
//! - [`feed`]: RSS 2.0 (mit iTunes-Namensraum) und Atom lesen.
//! - [`opml`]: Abos als OPML exportieren und importieren.
//! - Hier: Abos mit Folgen und Hörstand ([`Library`], H5d: gespeichert in der gemeinsamen
//!   Datenbank `$XDG_CONFIG_HOME/jamplayer/jamplayer.db` ([`store`]), beim ersten Start aus
//!   `$XDG_DATA_HOME/jamplayer/podcasts.json` übernommen), Abruf mit `ETag`/`Last-Modified`
//!   ([`fetch`]), Zusammenführen ([`Subscription::merge`]), Herunterladen über eine
//!   `.part`-Datei ([`download`]) nach `$XDG_DATA_HOME/jamplayer/podcasts/<Abo>/` und
//!   Aufräumen gehörter Folgen ([`Library::cleanup`]; nur eigene Dateien im Podcast-Ordner).

pub mod feed;
pub mod opml;
pub mod search;
pub mod store;

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};

use crate::http::{Client, HttpError};

pub use feed::{Feed, FeedEpisode};

/// Größter Feed (Bytes).
pub const MAX_FEED: usize = 16 * 1024 * 1024;
/// Ab diesem Anteil der Länge gilt eine Folge als gehört.
pub const PLAYED_FRACTION: f64 = 0.95;
/// Name der Datei mit den Abos.
pub const STORE_FILE: &str = "podcasts.json";
/// Ordner der geladenen Folgen.
pub const DIR_NAME: &str = "podcasts";
/// Umlenkung des Datenordners für Tests (sonst `$XDG_DATA_HOME/jamplayer`).
pub fn data_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
    Some(base.join("jamplayer"))
}

/// Hörstand einer Folge.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    #[default]
    New,
    Started,
    Played,
}

/// Eine Folge mit Hörstand.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Episode {
    pub guid: String,
    pub title: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub link: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
    pub published: Option<i64>,
    pub duration_secs: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub episode: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub season: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub explicit: Option<bool>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub image: String,
    pub url: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub mime: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub length: Option<u64>,
    pub status: Status,
    /// gemerkte Wiedergabeposition (ms)
    pub position_ms: u64,
    /// geladene Datei im Ordner des Abos (Name), leer = nicht geladen
    #[serde(skip_serializing_if = "String::is_empty")]
    pub file: String,
    /// Zeitpunkt „gehört“ (Unix-Sekunden, 0 = nie)
    pub played_at: i64,
    /// zuerst gesehen (Unix-Sekunden)
    pub added: i64,
}

impl Episode {
    fn from_feed(f: &FeedEpisode, now: i64) -> Episode {
        let mut e = Episode {
            added: now,
            ..Episode::default()
        };
        e.update(f);
        e
    }

    /// Angaben aus dem Feed übernehmen (Hörstand bleibt).
    fn update(&mut self, f: &FeedEpisode) {
        self.guid = f.guid.clone();
        self.title = f.title.clone();
        self.link = f.link.clone();
        self.description = f.description.clone();
        self.published = f.published;
        self.duration_secs = f.duration_secs.or(self.duration_secs);
        self.episode = f.episode;
        self.season = f.season;
        self.explicit = f.explicit;
        self.image = f.image.clone();
        self.url = f.url.clone();
        self.mime = f.mime.clone();
        self.length = f.length;
    }

    /// Position merken; ab 95 % der Länge (`duration`, sonst die Angabe im Feed) gehört.
    /// `true` = jetzt gehört.
    pub fn set_position(&mut self, pos_ms: u64, duration_ms: Option<u64>, now: i64) -> bool {
        let dur = duration_ms
            .filter(|&d| d > 0)
            .or_else(|| self.duration_secs.map(|s| u64::from(s) * 1000));
        if dur.is_some_and(|d| pos_ms as f64 >= d as f64 * PLAYED_FRACTION) {
            self.mark_played(true, now);
            return true;
        }
        self.position_ms = pos_ms;
        if pos_ms > 0 && self.status == Status::New {
            self.status = Status::Started;
        }
        false
    }

    /// Von Hand bzw. am Ende: gehört (Position zurück auf 0) oder wieder ungehört.
    pub fn mark_played(&mut self, played: bool, now: i64) {
        self.position_ms = 0;
        if played {
            self.status = Status::Played;
            self.played_at = now;
        } else {
            self.status = Status::New;
            self.played_at = 0;
        }
    }

    /// Dateiname für das Laden: Datum, Titel und Endung (aus Adresse bzw. MIME-Typ).
    pub fn file_name(&self) -> String {
        let ext = crate::url::Url::parse(&self.url)
            .ok()
            .and_then(|u| u.extension())
            .filter(|e| e.len() <= 4 && e.chars().all(|c| c.is_ascii_alphanumeric()))
            .unwrap_or_else(|| {
                match self.mime.as_str() {
                    "audio/mp4" | "audio/x-m4a" | "audio/m4a" => "m4a",
                    "audio/ogg" | "application/ogg" => "ogg",
                    "audio/opus" => "opus",
                    "audio/flac" => "flac",
                    _ => "mp3",
                }
                .to_owned()
            });
        let date = self
            .published
            .and_then(|t| chrono::DateTime::from_timestamp(t, 0))
            .map(|d| d.format("%Y-%m-%d ").to_string())
            .unwrap_or_default();
        let mut name = sanitize(&format!("{date}{}", self.title), 80);
        if name.is_empty() {
            name = format!(
                "folge-{}",
                &crate::md5::hex(&crate::md5::digest(self.guid.as_bytes()))[..8]
            );
        }
        format!("{name}.{}", ext.to_ascii_lowercase())
    }
}

/// Ein Abo.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Subscription {
    /// Adresse des Feeds
    pub url: String,
    pub title: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub link: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub author: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub image: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub etag: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub last_modified: String,
    /// letzter Abruf (Unix-Sekunden)
    pub checked: i64,
    /// letzter Fehler beim Abruf
    #[serde(skip_serializing_if = "String::is_empty")]
    pub error: String,
    /// Ordner der geladenen Folgen (Name unter `podcasts/`)
    pub folder: String,
    /// Folgen, neueste zuerst
    pub episodes: Vec<Episode>,
}

impl Subscription {
    pub fn new(url: &str) -> Subscription {
        Subscription {
            url: url.trim().to_owned(),
            ..Subscription::default()
        }
    }

    /// Anzeigename (Titel, sonst Adresse).
    pub fn name(&self) -> &str {
        if self.title.trim().is_empty() {
            &self.url
        } else {
            &self.title
        }
    }

    /// Zahl der neuen Folgen.
    pub fn new_count(&self) -> usize {
        self.episodes
            .iter()
            .filter(|e| e.status == Status::New)
            .count()
    }

    /// Feed übernehmen; liefert die neu hinzugekommenen Folgen (Kennungen). Folgen, die
    /// nicht mehr im Feed stehen, bleiben, wenn sie geladen oder angefangen sind.
    pub fn merge(&mut self, f: &Feed, now: i64) -> Vec<String> {
        if !f.title.trim().is_empty() {
            self.title = f.title.clone();
        }
        self.link = f.link.clone();
        self.description = f.description.clone();
        self.author = f.author.clone();
        if !f.image.is_empty() {
            self.image = f.image.clone();
        }
        let mut old = std::mem::take(&mut self.episodes);
        let mut added = Vec::new();
        let mut list: Vec<Episode> = Vec::new();
        for fe in &f.episodes {
            if list.iter().any(|e| e.guid == fe.guid) {
                continue;
            }
            let pos = old
                .iter()
                .position(|e| e.guid == fe.guid || (!fe.url.is_empty() && e.url == fe.url));
            match pos {
                Some(k) => {
                    let mut e = old.remove(k);
                    e.update(fe);
                    list.push(e);
                }
                None => {
                    let e = Episode::from_feed(fe, now);
                    added.push(e.guid.clone());
                    list.push(e);
                }
            }
        }
        list.extend(
            old.into_iter()
                .filter(|e| !e.file.is_empty() || e.status == Status::Started),
        );
        list.sort_by_key(|e| std::cmp::Reverse(e.published.unwrap_or(e.added)));
        self.episodes = list;
        self.checked = now;
        self.error.clear();
        added
    }

    /// Folge mit Kennung `guid`.
    pub fn episode_mut(&mut self, guid: &str) -> Option<&mut Episode> {
        self.episodes.iter_mut().find(|e| e.guid == guid)
    }
}

/// Alle Abos samt Speicherort.
#[derive(Debug, Clone, Default)]
pub struct Library {
    pub subs: Vec<Subscription>,
    /// Datenbank (H5d; bzw. eine `.json`-Datei) – `None` = nur im Speicher
    pub path: Option<PathBuf>,
    /// Ordner der geladenen Folgen
    pub root: PathBuf,
    /// Stand der Zeilen in der Datenbank (nur Änderungen schreiben)
    #[doc(hidden)]
    pub saved: std::sync::Arc<std::sync::Mutex<store::Saved>>,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct StoreFile {
    version: u32,
    subscriptions: Vec<Subscription>,
}

impl Library {
    /// Am Standardort laden (H5d: Datenbank im Konfigurationsordner, Folgen weiter unter
    /// `$XDG_DATA_HOME/jamplayer/podcasts/`) bzw. unter `dir` (Tests: Datenbank, alte Datei und
    /// Folgen dort). Beim ersten Mal wird `podcasts.json` übernommen; fehlt alles: leer.
    pub fn load(dir: Option<PathBuf>) -> Library {
        let (db, legacy, root) = match dir {
            Some(d) => (
                Some(d.join(jam_store::DB_FILE)),
                Some(d.join(STORE_FILE)),
                d.join(DIR_NAME),
            ),
            None => {
                let data = data_dir();
                (
                    jam_store::paths::db_file(),
                    data.as_ref().map(|d| d.join(STORE_FILE)),
                    data.map(|d| d.join(DIR_NAME))
                        .unwrap_or_else(|| std::env::temp_dir().join("jamplayer-podcasts")),
                )
            }
        };
        Self::open(db, legacy.as_deref(), root)
    }

    /// Aus der Datenbank `db` (beim ersten Mal `legacy` übernehmen); Folgen unter `root`.
    /// Fehler (z. B. Datenbank einer neueren Version): Meldung, nur im Speicher.
    pub fn open(db: Option<PathBuf>, legacy: Option<&Path>, root: PathBuf) -> Library {
        let Some(db) = db else {
            return Library {
                root,
                ..Library::default()
            };
        };
        match store::load(&db, legacy) {
            Ok((subs, saved)) => Library {
                subs,
                path: Some(db),
                root,
                saved: std::sync::Arc::new(std::sync::Mutex::new(saved)),
            },
            Err(e) => {
                eprintln!("Podcasts nicht geladen ({}): {e}", db.display());
                Library {
                    root,
                    ..Library::default()
                }
            }
        }
    }

    /// Zahl der Zeilen, die das nächste Speichern schreibt (Tests, H5d).
    pub fn unsaved_rows(&self) -> usize {
        let saved = self.saved.lock().unwrap_or_else(|e| e.into_inner());
        store::changed_rows(&self.subs, &saved)
    }

    /// Speichern: Datenbank – nur geänderte Zeilen (H5d); `.json` – Zwischendatei, dann
    /// umbenennen.
    pub fn save(&self) -> std::io::Result<()> {
        let Some(p) = &self.path else {
            return Ok(());
        };
        if jam_store::is_db(p) {
            let c = jam_store::open(p).map_err(std::io::Error::other)?;
            let mut saved = self.saved.lock().unwrap_or_else(|e| e.into_inner());
            return store::save(&c, &self.subs, &mut saved).map_err(std::io::Error::other);
        }
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d)?;
        }
        let tmp = p.with_extension("json.tmp");
        let data = StoreFile {
            version: 1,
            subscriptions: self.subs.clone(),
        };
        std::fs::write(&tmp, serde_json::to_vec_pretty(&data).unwrap_or_default())?;
        std::fs::rename(&tmp, p)
    }

    /// Abo hinzufügen (Ordnername eindeutig); `false`, wenn die Adresse schon abonniert ist.
    pub fn subscribe(&mut self, url: &str, title: &str) -> bool {
        let url = url.trim();
        if url.is_empty() || self.find(url).is_some() {
            return false;
        }
        let mut s = Subscription::new(url);
        s.title = title.trim().to_owned();
        self.subs.push(s);
        true
    }

    /// Nummer des Abos mit Adresse `url`.
    pub fn find(&self, url: &str) -> Option<usize> {
        self.subs.iter().position(|s| s.url == url.trim())
    }

    /// Ordner des Abos `k` (vergibt beim ersten Mal einen eindeutigen Namen).
    pub fn folder(&mut self, k: usize) -> Option<PathBuf> {
        if self.subs.get(k)?.folder.is_empty() {
            let base = {
                let s = &self.subs[k];
                let n = sanitize(s.name(), 60);
                if n.is_empty() || n.contains("://") {
                    format!(
                        "podcast-{}",
                        &crate::md5::hex(&crate::md5::digest(s.url.as_bytes()))[..8]
                    )
                } else {
                    n
                }
            };
            let mut name = base.clone();
            let mut n = 2;
            while self.subs.iter().any(|s| s.folder == name) {
                name = format!("{base} ({n})");
                n += 1;
            }
            self.subs[k].folder = name;
        }
        Some(self.root.join(&self.subs[k].folder))
    }

    /// Geladene Datei einer Folge (nur wenn sie im Ordner des Abos liegt und existiert).
    pub fn file_of(&self, k: usize, guid: &str) -> Option<PathBuf> {
        let s = self.subs.get(k)?;
        let e = s.episodes.iter().find(|e| e.guid == guid)?;
        if e.file.is_empty() || s.folder.is_empty() {
            return None;
        }
        let p = self.root.join(&s.folder).join(&e.file);
        p.is_file().then_some(p)
    }

    /// Abo und Folge zu einer abgespielten Adresse bzw. Datei.
    pub fn locate(&self, path: &Path) -> Option<(usize, String)> {
        let text = path.to_string_lossy();
        for (k, s) in self.subs.iter().enumerate() {
            for e in &s.episodes {
                if e.url == text {
                    return Some((k, e.guid.clone()));
                }
                if !e.file.is_empty()
                    && !s.folder.is_empty()
                    && self.root.join(&s.folder).join(&e.file) == path
                {
                    return Some((k, e.guid.clone()));
                }
            }
        }
        None
    }

    /// Abo entfernen samt seiner geladenen Dateien (nur die eigenen); der Ordner wird
    /// gelöscht, wenn er danach leer ist.
    pub fn unsubscribe(&mut self, k: usize) -> Option<Subscription> {
        if k >= self.subs.len() {
            return None;
        }
        let s = self.subs.remove(k);
        if !s.folder.is_empty() {
            let dir = self.root.join(&s.folder);
            for e in &s.episodes {
                if !e.file.is_empty() {
                    let _ = remove_own(&self.root, &dir.join(&e.file));
                }
            }
            let _ = std::fs::remove_dir(&dir);
        }
        Some(s)
    }

    /// Geladene Datei einer Folge löschen.
    pub fn delete_file(&mut self, k: usize, guid: &str) -> bool {
        let Some(p) = self.file_of(k, guid) else {
            return false;
        };
        let ok = remove_own(&self.root, &p);
        if let Some(e) = self.subs[k].episode_mut(guid) {
            e.file.clear();
        }
        ok
    }

    /// Gehörte, geladene Folgen löschen, die seit mindestens `days` Tagen gehört sind
    /// (0 = nie). Gelöscht werden nur Dateien, die als geladen eingetragen sind und im
    /// Podcast-Ordner liegen. Liefert die gelöschten Dateien.
    pub fn cleanup(&mut self, days: u32, now: i64) -> Vec<PathBuf> {
        let mut gone = Vec::new();
        if days == 0 {
            return gone;
        }
        let limit = i64::from(days) * 86_400;
        let root = self.root.clone();
        for s in &mut self.subs {
            if s.folder.is_empty() {
                continue;
            }
            let dir = root.join(&s.folder);
            for e in &mut s.episodes {
                if e.file.is_empty()
                    || e.status != Status::Played
                    || e.played_at == 0
                    || now - e.played_at < limit
                {
                    continue;
                }
                let p = dir.join(&e.file);
                if remove_own(&root, &p) {
                    gone.push(p);
                }
                e.file.clear();
            }
        }
        gone
    }

    /// OPML der Abos.
    pub fn export_opml(&self) -> String {
        let items: Vec<opml::Outline> = self
            .subs
            .iter()
            .map(|s| opml::Outline {
                url: s.url.clone(),
                title: s.name().to_owned(),
            })
            .collect();
        opml::export(&items)
    }

    /// Abos aus OPML hinzufügen; liefert die Zahl der neuen.
    pub fn import_opml(&mut self, bytes: &[u8]) -> Result<usize, String> {
        let items = opml::import(bytes)?;
        Ok(items
            .iter()
            .filter(|o| self.subscribe(&o.url, &o.title))
            .count())
    }
}

/// Datei löschen, aber nur innerhalb von `root` (kein Weg hinaus über `..` oder Links).
fn remove_own(root: &Path, p: &Path) -> bool {
    let (Ok(r), Ok(c)) = (std::fs::canonicalize(root), std::fs::canonicalize(p)) else {
        return false;
    };
    if !c.starts_with(&r) || c == r || !c.is_file() {
        return false;
    }
    std::fs::remove_file(&c).is_ok()
}

/// Name für Datei bzw. Ordner: Buchstaben, Ziffern, Leerzeichen und `-_.()`, andere
/// Zeichen als `_`; ohne Punkt am Anfang, höchstens `max` Zeichen.
pub fn sanitize(s: &str, max: usize) -> String {
    let t: String = s
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || " -_.()".contains(c) {
                c
            } else {
                '_'
            }
        })
        .take(max)
        .collect();
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    t.trim_matches(|c: char| c == '.' || c == ' ' || c == '_')
        .to_owned()
}

/// Ergebnis eines Abrufs.
#[derive(Debug)]
pub enum Fetched {
    /// unverändert (304)
    NotModified,
    Feed {
        feed: Feed,
        etag: String,
        last_modified: String,
    },
}

/// Feed abrufen; mit `etag`/`last_modified` als `If-None-Match`/`If-Modified-Since`.
pub fn fetch(
    client: &Client,
    url: &str,
    etag: &str,
    last_modified: &str,
) -> Result<Fetched, String> {
    let mut headers: Vec<(&str, &str)> = vec![(
        "Accept",
        "application/rss+xml, application/atom+xml, application/xml;q=0.9, text/xml;q=0.9, */*;q=0.5",
    )];
    if !etag.is_empty() {
        headers.push(("If-None-Match", etag));
    }
    if !last_modified.is_empty() {
        headers.push(("If-Modified-Since", last_modified));
    }
    let r = match client.get(url, &headers) {
        Ok(r) => r,
        Err(HttpError::Status(304, _)) => return Ok(Fetched::NotModified),
        Err(e) => return Err(e.to_string()),
    };
    let etag = r.header("etag").unwrap_or("").to_owned();
    let last_modified = r.header("last-modified").unwrap_or("").to_owned();
    let base = r.url.to_string();
    let bytes = r.read_body(MAX_FEED).map_err(|e| e.to_string())?;
    let feed = feed::parse(&bytes, &base)?;
    Ok(Fetched::Feed {
        feed,
        etag,
        last_modified,
    })
}

/// Datei `url` nach `dest` laden: erst nach `dest.part` (eine vorhandene wird mit einer
/// Range-Anfrage fortgesetzt), am Ende umbenannt. `progress(geladen, gesamt)`; `cancel`
/// bricht ab und löscht die `.part`-Datei.
pub fn download(
    client: &Client,
    url: &str,
    dest: &Path,
    progress: &mut dyn FnMut(u64, Option<u64>),
    cancel: &AtomicBool,
) -> Result<(), String> {
    if let Some(d) = dest.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let part = part_path(dest);
    let have = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    let range = format!("bytes={have}-");
    let headers: Vec<(&str, &str)> = if have > 0 {
        vec![("Range", range.as_str())]
    } else {
        Vec::new()
    };
    let r = match client.get(url, &headers) {
        Ok(r) => r,
        // schon vollständig
        Err(HttpError::Status(416, _)) if have > 0 => {
            std::fs::rename(&part, dest).map_err(|e| e.to_string())?;
            return Ok(());
        }
        Err(e) => return Err(e.to_string()),
    };
    let resume = have > 0 && r.status == 206;
    let mut done = if resume { have } else { 0 };
    let total = r
        .header("content-length")
        .and_then(|v| v.parse::<u64>().ok())
        .map(|n| n + done);
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .append(resume)
        .truncate(!resume)
        .open(&part)
        .map_err(|e| e.to_string())?;
    let mut body = r.body;
    let mut buf = vec![0u8; 64 * 1024];
    progress(done, total);
    loop {
        if cancel.load(Ordering::Relaxed) {
            drop(f);
            let _ = std::fs::remove_file(&part);
            return Err("abgebrochen".into());
        }
        let n = body.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        f.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        done += n as u64;
        progress(done, total);
    }
    f.sync_all().map_err(|e| e.to_string())?;
    drop(f);
    if total.is_some_and(|t| done < t) {
        return Err(format!(
            "unvollständig ({done} von {} Bytes)",
            total.unwrap_or(0)
        ));
    }
    std::fs::rename(&part, dest).map_err(|e| e.to_string())
}

/// `.part`-Datei zu `dest`.
pub fn part_path(dest: &Path) -> PathBuf {
    let mut s = dest.as_os_str().to_owned();
    s.push(".part");
    PathBuf::from(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fe(guid: &str, t: i64) -> FeedEpisode {
        FeedEpisode {
            guid: guid.into(),
            title: format!("Folge {guid}"),
            url: format!("http://127.0.0.1:9/{guid}.mp3"),
            published: Some(t),
            duration_secs: Some(100),
            ..FeedEpisode::default()
        }
    }

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("jam-pod-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn merge_keeps_state_and_counts_new() {
        let mut s = Subscription::new("http://127.0.0.1:9/f.xml");
        let mut f = Feed {
            title: "Probe".into(),
            episodes: vec![fe("b", 200), fe("a", 100)],
            ..Feed::default()
        };
        assert_eq!(s.merge(&f, 1000), vec!["b".to_owned(), "a".to_owned()]);
        assert_eq!(s.new_count(), 2);
        s.episode_mut("a").unwrap().set_position(30_000, None, 1001);
        assert_eq!(s.episode_mut("a").unwrap().status, Status::Started);
        // neue Folge; „a“ fällt aus dem Feed, bleibt aber (angefangen); „b“ nicht mehr da
        f.episodes = vec![fe("c", 300), fe("a", 100)];
        f.episodes[1].title = "Neu benannt".into();
        assert_eq!(s.merge(&f, 2000), vec!["c".to_owned()]);
        let guids: Vec<&str> = s.episodes.iter().map(|e| e.guid.as_str()).collect();
        assert_eq!(guids, ["c", "a"]);
        let a = s.episode_mut("a").unwrap();
        assert_eq!(a.title, "Neu benannt");
        assert_eq!(a.position_ms, 30_000);
        f.episodes = vec![fe("c", 300)];
        s.merge(&f, 3000);
        assert_eq!(s.episodes.len(), 2, "angefangene Folge bleibt");
        assert_eq!(s.title, "Probe");
    }

    #[test]
    fn positions_played_and_file_names() {
        let mut e = Episode::from_feed(&fe("x", 1_796_083_200), 0);
        assert!(!e.set_position(50_000, Some(100_000), 5));
        assert_eq!((e.status, e.position_ms), (Status::Started, 50_000));
        assert!(e.set_position(95_000, Some(100_000), 6));
        assert_eq!(
            (e.status, e.position_ms, e.played_at),
            (Status::Played, 0, 6)
        );
        e.mark_played(false, 7);
        assert_eq!((e.status, e.played_at), (Status::New, 0));
        // Länge aus dem Feed (100 s)
        assert!(e.set_position(96_000, None, 8));
        assert_eq!(e.file_name(), "2026-12-01 Folge x.mp3");
        e.title = "../../etc/passwd".into();
        e.url = "http://h/dl?id=3".into();
        e.mime = "audio/x-m4a".into();
        assert_eq!(e.file_name(), "2026-12-01 .._.._etc_passwd.m4a");
        assert_eq!(sanitize("  .versteckt/ Name: ", 60), "versteckt_ Name");
    }

    #[test]
    fn library_save_load_folders_cleanup_and_opml() {
        let d = tmp("lib");
        let mut lib = Library::load(Some(d.clone()));
        assert!(lib.subs.is_empty());
        assert!(lib.subscribe("http://127.0.0.1:9/f.xml", ""));
        assert!(!lib.subscribe("http://127.0.0.1:9/f.xml", "doppelt"));
        assert!(lib.subscribe("http://127.0.0.1:9/g.xml", "Zweiter <&> Podcast"));
        lib.subs[0].merge(
            &Feed {
                title: "Erster".into(),
                episodes: vec![fe("a", 100), fe("b", 50)],
                ..Feed::default()
            },
            10,
        );
        let dir = lib.folder(0).unwrap();
        assert_eq!(dir, d.join("podcasts").join("Erster"));
        lib.subs[1].title = "Erster".into();
        assert_eq!(
            lib.folder(1).unwrap(),
            d.join("podcasts").join("Erster (2)")
        );
        lib.subs[1].title = "Zweiter <&> Podcast".into();
        // geladene Datei, gehört vor 3 Tagen; fremde Datei im selben Ordner
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.mp3"), b"x").unwrap();
        std::fs::write(dir.join("fremd.mp3"), b"y").unwrap();
        {
            let e = lib.subs[0].episode_mut("a").unwrap();
            e.file = "a.mp3".into();
            e.mark_played(true, 1_000_000);
            let b = lib.subs[0].episode_mut("b").unwrap();
            // Weg aus dem Ordner hinaus wird nie gelöscht
            b.file = "../../draussen.mp3".into();
            b.mark_played(true, 1_000_000);
        }
        std::fs::write(d.join("draussen.mp3"), b"z").unwrap();
        assert_eq!(lib.file_of(0, "a"), Some(dir.join("a.mp3")));
        assert_eq!(lib.locate(&dir.join("a.mp3")), Some((0, "a".to_owned())));
        assert_eq!(
            lib.locate(Path::new("http://127.0.0.1:9/b.mp3")),
            Some((0, "b".to_owned()))
        );
        lib.save().unwrap();
        let mut lib2 = Library::load(Some(d.clone()));
        assert_eq!(lib2.subs, lib.subs);
        assert!(lib2.cleanup(0, 2_000_000).is_empty(), "0 = nie");
        assert!(lib2.cleanup(5, 1_000_000 + 3 * 86_400).is_empty());
        let gone = lib2.cleanup(2, 1_000_000 + 3 * 86_400);
        assert_eq!(gone, vec![dir.join("a.mp3")]);
        assert!(!dir.join("a.mp3").exists());
        assert!(dir.join("fremd.mp3").exists());
        assert!(d.join("draussen.mp3").exists());
        assert!(lib2.subs[0].episodes.iter().all(|e| e.file.is_empty()));
        // OPML hin und zurück
        let text = lib2.export_opml();
        assert!(text.contains("Zweiter &lt;&amp;&gt; Podcast"), "{text}");
        let mut lib3 = Library::load(Some(tmp("lib3")));
        assert_eq!(lib3.import_opml(text.as_bytes()).unwrap(), 2);
        assert_eq!(lib3.subs[1].title, "Zweiter <&> Podcast");
        assert_eq!(lib3.subs[0].url, "http://127.0.0.1:9/f.xml");
        assert_eq!(lib3.import_opml(text.as_bytes()).unwrap(), 0);
        let nested = br#"<opml version="1.0"><body><outline text="Ordner">
            <outline text="Innen" xmlUrl="https://127.0.0.1/i.xml"/>
            <outline text="ohne Adresse"/></outline></body></opml>"#;
        assert_eq!(lib3.import_opml(nested).unwrap(), 1);
        assert_eq!(lib3.subs[2].title, "Innen");
        assert!(lib3.import_opml(b"<html/>").is_err());
        // Abo entfernen löscht nur eigene Dateien
        assert!(lib2.unsubscribe(0).is_some());
        assert!(dir.join("fremd.mp3").exists());
    }
}
