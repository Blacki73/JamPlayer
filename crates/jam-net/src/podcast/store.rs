//! Podcasts in der gemeinsamen SQLite-Datenbank (H5d): ein Abo je Zeile in `pc_sub` (ohne
//! Folgen), eine Folge je Zeile in `pc_episode`, jeweils als JSON. Gespeichert werden nur
//! Zeilen, die sich seit dem letzten Lesen bzw. Speichern geändert haben (Vergleich über einen
//! Prüfwert je Zeile). Beim ersten Öffnen wird eine vorhandene `podcasts.json` übernommen; die
//! Datei bleibt liegen.

use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::Path;

use jam_store::rusqlite::{params, Connection};

use super::{Episode, Subscription};

/// Schlüssel in `meta`: Podcasts angelegt bzw. übernommen.
pub const META_CREATED: &str = "pc.created";

/// Stand der Zeilen in der Datenbank (Stelle, Prüfwert).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Saved {
    subs: HashMap<String, (usize, u64)>,
    episodes: HashMap<(String, String), (usize, u64)>,
}

fn digest(s: &str) -> u64 {
    let mut h = DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

/// Zeilen eines Abos: (Abo ohne Folgen, Folgen) als JSON.
fn rows(s: &Subscription) -> (String, Vec<(String, String)>) {
    let head = Subscription {
        episodes: Vec::new(),
        ..s.clone()
    };
    let eps = s
        .episodes
        .iter()
        .map(|e| (e.guid.clone(), serde_json::to_string(e).unwrap_or_default()))
        .collect();
    (serde_json::to_string(&head).unwrap_or_default(), eps)
}

/// Datenbank öffnen; beim ersten Mal `legacy` übernehmen. Liefert die Abos und den Stand.
pub fn load(db: &Path, legacy: Option<&Path>) -> jam_store::Result<(Vec<Subscription>, Saved)> {
    let c = jam_store::open(db)?;
    if jam_store::meta_get(&c, META_CREATED)?.is_none() {
        let old = legacy
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|t| serde_json::from_str::<super::StoreFile>(&t).ok());
        let how = match (&old, legacy) {
            (Some(_), Some(p)) => format!("übernommen aus {}", p.display()),
            _ => "neu".into(),
        };
        let subs = old.map(|o| o.subscriptions).unwrap_or_default();
        save(&c, &subs, &mut Saved::default())?;
        jam_store::meta_set(&c, META_CREATED, &how)?;
    }
    read(&c)
}

fn read(c: &Connection) -> jam_store::Result<(Vec<Subscription>, Saved)> {
    let mut saved = Saved::default();
    let mut subs: Vec<Subscription> = Vec::new();
    let mut st = c.prepare("SELECT url, data FROM pc_sub ORDER BY pos")?;
    let mut by_url: HashMap<String, usize> = HashMap::new();
    for row in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
        let (url, data) = row?;
        let Ok(s) = serde_json::from_str::<Subscription>(&data) else {
            continue;
        };
        saved.subs.insert(url.clone(), (subs.len(), digest(&data)));
        by_url.insert(url, subs.len());
        subs.push(s);
    }
    let mut st = c.prepare("SELECT url, guid, data FROM pc_episode ORDER BY url, pos")?;
    for row in st.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
        ))
    })? {
        let (url, guid, data) = row?;
        let Some(&k) = by_url.get(&url) else {
            continue;
        };
        let Ok(e) = serde_json::from_str::<Episode>(&data) else {
            continue;
        };
        let pos = subs[k].episodes.len();
        saved.episodes.insert((url, guid), (pos, digest(&data)));
        subs[k].episodes.push(e);
    }
    Ok((subs, saved))
}

/// Geänderte Zeilen schreiben (eine Transaktion), `saved` danach auf den neuen Stand.
pub fn save(c: &Connection, subs: &[Subscription], saved: &mut Saved) -> jam_store::Result<()> {
    let mut next = Saved::default();
    let tx = c.unchecked_transaction()?;
    {
        let mut put_sub =
            tx.prepare_cached("INSERT OR REPLACE INTO pc_sub(url, pos, data) VALUES (?1, ?2, ?3)")?;
        let mut put_ep = tx.prepare_cached(
            "INSERT OR REPLACE INTO pc_episode(url, guid, pos, data) VALUES (?1, ?2, ?3, ?4)",
        )?;
        for (k, s) in subs.iter().enumerate() {
            if next.subs.contains_key(&s.url) {
                continue;
            }
            let (head, eps) = rows(s);
            let d = digest(&head);
            if saved.subs.get(&s.url) != Some(&(k, d)) {
                put_sub.execute(params![s.url, k as i64, head])?;
            }
            next.subs.insert(s.url.clone(), (k, d));
            for (pos, (guid, data)) in eps.iter().enumerate() {
                let key = (s.url.clone(), guid.clone());
                if next.episodes.contains_key(&key) {
                    continue;
                }
                let d = digest(data);
                if saved.episodes.get(&key) != Some(&(pos, d)) {
                    put_ep.execute(params![s.url, guid, pos as i64, data])?;
                }
                next.episodes.insert(key, (pos, d));
            }
        }
        let mut del_sub = tx.prepare_cached("DELETE FROM pc_sub WHERE url = ?1")?;
        let mut del_eps = tx.prepare_cached("DELETE FROM pc_episode WHERE url = ?1")?;
        for url in saved.subs.keys().filter(|u| !next.subs.contains_key(*u)) {
            del_sub.execute([url])?;
            del_eps.execute([url])?;
        }
        let mut del_ep =
            tx.prepare_cached("DELETE FROM pc_episode WHERE url = ?1 AND guid = ?2")?;
        for (url, guid) in saved
            .episodes
            .keys()
            .filter(|k| !next.episodes.contains_key(*k) && next.subs.contains_key(&k.0))
        {
            del_ep.execute([url, guid])?;
        }
    }
    tx.commit()?;
    *saved = next;
    Ok(())
}

/// Zahl der Zeilen, die [`save`] schreiben würde (Tests).
pub fn changed_rows(subs: &[Subscription], saved: &Saved) -> usize {
    let mut n = 0;
    for (k, s) in subs.iter().enumerate() {
        let (head, eps) = rows(s);
        n += usize::from(saved.subs.get(&s.url) != Some(&(k, digest(&head))));
        for (pos, (guid, data)) in eps.iter().enumerate() {
            n += usize::from(
                saved.episodes.get(&(s.url.clone(), guid.clone())) != Some(&(pos, digest(data))),
            );
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::super::{Library, Status, STORE_FILE};
    use super::*;

    fn sub(url: &str, n: usize) -> Subscription {
        Subscription {
            url: url.into(),
            title: format!("Abo {url}"),
            folder: url.replace('/', "_"),
            episodes: (0..n)
                .map(|i| Episode {
                    guid: format!("{url}-{i}"),
                    title: format!("Folge {i}"),
                    url: format!("{url}/{i}.mp3"),
                    ..Episode::default()
                })
                .collect(),
            ..Subscription::default()
        }
    }

    /// H5d: `podcasts.json` wird beim ersten Laden übernommen (Datei bleibt), danach stehen
    /// die Abos in der Datenbank; geschrieben werden nur geänderte Zeilen; Abmelden und
    /// entfallene Folgen löschen ihre Zeilen.
    #[test]
    fn import_and_changed_rows() {
        let d = std::env::temp_dir().join(format!("jam-pcdb-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let old = super::super::StoreFile {
            version: 1,
            subscriptions: vec![sub("http://127.0.0.1/a", 3), sub("http://127.0.0.1/b", 2)],
        };
        std::fs::write(d.join(STORE_FILE), serde_json::to_vec(&old).unwrap()).unwrap();
        let mut lib = Library::load(Some(d.clone()));
        assert_eq!(lib.subs, old.subscriptions);
        assert!(lib.path.as_ref().unwrap().ends_with(jam_store::DB_FILE));
        assert!(d.join(STORE_FILE).exists(), "alte Datei bleibt");
        assert_eq!(lib.unsaved_rows(), 0);
        // Hörstand einer Folge
        lib.subs[0].episodes[1].position_ms = 4200;
        lib.subs[0].episodes[1].status = Status::Started;
        assert_eq!(lib.unsaved_rows(), 1);
        lib.save().unwrap();
        assert_eq!(lib.unsaved_rows(), 0);
        // abmelden, Folge entfällt, neues Abo
        lib.subs.remove(1);
        lib.subs[0].episodes.pop();
        lib.subs.push(sub("http://127.0.0.1/c", 1));
        lib.save().unwrap();
        let back = Library::load(Some(d.clone()));
        assert_eq!(back.subs, lib.subs);
        assert_eq!(back.subs[0].episodes[1].position_ms, 4200);
        // JSON nicht noch einmal übernommen
        std::fs::write(d.join(STORE_FILE), b"{\"subscriptions\":[]}").unwrap();
        assert_eq!(Library::load(Some(d.clone())).subs.len(), 2);
        let _ = std::fs::remove_dir_all(d);
    }
}
