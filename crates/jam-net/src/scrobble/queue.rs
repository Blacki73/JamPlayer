//! Warteschlange der Scrobbles (Y4): je Dienst und gehörtem Titel ein Eintrag, gespeichert in
//! `$XDG_DATA_HOME/jamplayer/scrobble-queue.json` (sonst `~/.local/share/…`). Geschrieben wird
//! über eine Zwischendatei mit anschließendem Umbenennen. Mehr als [`MAX_ENTRIES`] Einträge
//! verdrängen die ältesten.

use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use super::{Listen, ServiceId, Track};

/// Name der Datei.
pub const FILE_NAME: &str = "scrobble-queue.json";
/// Höchstzahl der Einträge.
pub const MAX_ENTRIES: usize = 10_000;

/// Standardort.
pub fn default_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share"))
        })?;
    Some(base.join("jamplayer").join(FILE_NAME))
}

/// Ein Eintrag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub id: u64,
    pub service: ServiceId,
    pub listen: Listen,
}

/// Die Warteschlange.
#[derive(Debug, Default)]
pub struct Queue {
    path: Option<PathBuf>,
    entries: Vec<Entry>,
    next: u64,
}

impl Queue {
    /// Aus der Datei (fehlt sie oder ist sie kaputt: leer); `None` = nur im Speicher.
    pub fn load(path: Option<PathBuf>) -> Queue {
        let mut q = Queue {
            path,
            entries: Vec::new(),
            next: 1,
        };
        let Some(text) = q
            .path
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok())
        else {
            return q;
        };
        let Ok(v) = serde_json::from_str::<Value>(&text) else {
            return q;
        };
        for e in v["entries"].as_array().into_iter().flatten() {
            let Some(service) = e["service"].as_str().and_then(ServiceId::from_key) else {
                continue;
            };
            let s = |k: &str| e[k].as_str().unwrap_or_default().to_owned();
            let listen = Listen {
                track: Track {
                    artist: s("artist"),
                    title: s("title"),
                    album: s("album"),
                    duration_secs: e["duration"].as_u64().unwrap_or(0) as u32,
                },
                listened_at: e["listened_at"].as_i64().unwrap_or(0),
            };
            if !listen.track.valid() {
                continue;
            }
            let id = q.next;
            q.next += 1;
            q.entries.push(Entry {
                id,
                service,
                listen,
            });
        }
        q
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Einträge eines Dienstes.
    pub fn count(&self, s: ServiceId) -> usize {
        self.entries.iter().filter(|e| e.service == s).count()
    }

    /// Anhängen (nicht gespeichert).
    pub fn push(&mut self, service: ServiceId, listen: Listen) {
        let id = self.next;
        self.next += 1;
        self.entries.push(Entry {
            id,
            service,
            listen,
        });
        if self.entries.len() > MAX_ENTRIES {
            let n = self.entries.len() - MAX_ENTRIES;
            self.entries.drain(..n);
        }
    }

    /// Die ältesten `n` Einträge eines Dienstes.
    pub fn batch(&self, s: ServiceId, n: usize) -> Vec<Entry> {
        self.entries
            .iter()
            .filter(|e| e.service == s)
            .take(n)
            .cloned()
            .collect()
    }

    /// Einträge entfernen.
    pub fn remove(&mut self, ids: &[u64]) {
        self.entries.retain(|e| !ids.contains(&e.id));
    }

    /// Alle Einträge eines Dienstes entfernen.
    pub fn clear(&mut self, s: ServiceId) {
        self.entries.retain(|e| e.service != s);
    }

    /// Speichern (ohne Datei: nichts).
    pub fn save(&self) -> std::io::Result<()> {
        let Some(p) = &self.path else {
            return Ok(());
        };
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d)?;
        }
        let entries: Vec<Value> = self
            .entries
            .iter()
            .map(|e| {
                let t = &e.listen.track;
                json!({
                    "service": e.service.key(),
                    "artist": t.artist,
                    "title": t.title,
                    "album": t.album,
                    "duration": t.duration_secs,
                    "listened_at": e.listen.listened_at,
                })
            })
            .collect();
        let text = serde_json::to_string_pretty(&json!({ "version": 1, "entries": entries }))
            .unwrap_or_default();
        let tmp = p.with_extension("json.tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listen(k: i64) -> Listen {
        Listen {
            track: Track {
                artist: "Band".into(),
                title: format!("Lied {k}"),
                album: "Platte".into(),
                duration_secs: 200,
            },
            listened_at: 1_700_000_000 + k,
        }
    }

    #[test]
    fn save_load_batch_remove() {
        let dir = std::env::temp_dir().join(format!("jam-sq-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let p = dir.join("a").join(FILE_NAME);
        let mut q = Queue::load(Some(p.clone()));
        assert!(q.is_empty());
        for k in 0..5 {
            q.push(ServiceId::LastFm, listen(k));
        }
        q.push(ServiceId::ListenBrainz, listen(9));
        q.save().unwrap();
        let mut r = Queue::load(Some(p.clone()));
        assert_eq!(r.len(), 6);
        assert_eq!(r.count(ServiceId::LastFm), 5);
        let b = r.batch(ServiceId::LastFm, 3);
        assert_eq!(b.len(), 3);
        assert_eq!(b[0].listen, listen(0));
        r.remove(&b.iter().map(|e| e.id).collect::<Vec<_>>());
        assert_eq!(r.batch(ServiceId::LastFm, 9)[0].listen, listen(3));
        r.clear(ServiceId::LastFm);
        assert_eq!(r.len(), 1);
        // kaputte Datei: leer
        std::fs::write(&p, "{kaputt").unwrap();
        assert!(Queue::load(Some(p)).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
