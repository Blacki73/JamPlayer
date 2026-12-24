//! Playlist und Sammlung mehrerer Playlists.

use std::cmp::Ordering;
use std::fmt;
use std::path::Path;

use crate::entry::{Entry, EntryId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PlaylistId(pub u64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Die Playlist ist gesperrt und darf nicht verändert werden.
    Locked,
    UnknownPlaylist,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Locked => f.write_str("Playlist ist gesperrt"),
            Error::UnknownPlaylist => f.write_str("Playlist nicht gefunden"),
        }
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

/// Sortierschlüssel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortKey {
    Title,
    Artist,
    /// Album, darin Titelnummer.
    Album,
    Duration,
    /// Vollständiger Pfad bzw. URL (natürliche Sortierung).
    Path,
    FileName,
}

#[derive(Debug, Clone)]
pub struct Playlist {
    pub id: PlaylistId,
    pub name: String,
    /// Kennung der Definition, wenn dies eine intelligente Playlist ist (W5).
    pub smart: Option<u64>,
    locked: bool,
    entries: Vec<Entry>,
    next_entry: u64,
}

impl Playlist {
    pub fn new(id: PlaylistId, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            smart: None,
            locked: false,
            entries: Vec::new(),
            next_entry: 1,
        }
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn is_locked(&self) -> bool {
        self.locked
    }

    pub fn set_locked(&mut self, locked: bool) {
        self.locked = locked;
    }

    pub fn get(&self, id: EntryId) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == id)
    }

    pub fn index_of(&self, id: EntryId) -> Option<usize> {
        self.entries.iter().position(|e| e.id == id)
    }

    /// Metadaten eines Eintrags aktualisieren (auch bei gesperrter Playlist erlaubt, da die
    /// Reihenfolge und der Inhalt gleich bleiben).
    pub fn update(&mut self, id: EntryId, f: impl FnOnce(&mut Entry)) -> bool {
        match self.entries.iter_mut().find(|e| e.id == id) {
            Some(e) => {
                f(e);
                true
            }
            None => false,
        }
    }

    fn check(&self) -> Result<()> {
        if self.locked {
            Err(Error::Locked)
        } else {
            Ok(())
        }
    }

    /// Hängt Einträge an; gibt deren neue Kennungen zurück.
    pub fn add(&mut self, entries: impl IntoIterator<Item = Entry>) -> Result<Vec<EntryId>> {
        let at = self.entries.len();
        self.insert(at, entries)
    }

    /// Fügt Einträge an Position `index` ein (wird auf die Länge begrenzt).
    pub fn insert(
        &mut self,
        index: usize,
        entries: impl IntoIterator<Item = Entry>,
    ) -> Result<Vec<EntryId>> {
        self.check()?;
        let index = index.min(self.entries.len());
        let mut ids = Vec::new();
        let new: Vec<Entry> = entries
            .into_iter()
            .map(|mut e| {
                e.id = EntryId(self.next_entry);
                self.next_entry += 1;
                ids.push(e.id);
                e
            })
            .collect();
        self.entries.splice(index..index, new);
        Ok(ids)
    }

    /// Inhalt auf die Dateien in `wanted` abgleichen, auch wenn die Playlist gesperrt ist
    /// (intelligente Playlists, W5). Einträge derselben Datei behalten ihre Kennung (die
    /// Angaben kommen aus `wanted`), neue bekommen eine neue; die übrigen entfallen, außer
    /// `keep` (der laufende Titel), der an seiner bisherigen Stelle (höchstens am Ende)
    /// bleibt. Liefert, ob sich etwas geändert hat.
    pub fn sync_files(&mut self, wanted: Vec<Entry>, keep: Option<EntryId>) -> bool {
        use std::collections::HashMap;
        let path_of = |e: &Entry| {
            e.location
                .as_ref()
                .and_then(|l| l.as_path())
                .map(Path::to_path_buf)
        };
        let mut old: HashMap<std::path::PathBuf, EntryId> = HashMap::new();
        for e in &self.entries {
            if let Some(p) = path_of(e) {
                old.entry(p).or_insert(e.id);
            }
        }
        let mut out: Vec<Entry> = Vec::with_capacity(wanted.len() + 1);
        for mut e in wanted {
            let reuse = path_of(&e).and_then(|p| old.remove(&p));
            e.id = match reuse {
                Some(id) => id,
                None => {
                    let id = EntryId(self.next_entry);
                    self.next_entry += 1;
                    id
                }
            };
            out.push(e);
        }
        if let Some(k) = keep {
            if !out.iter().any(|e| e.id == k) {
                if let Some(at) = self.index_of(k) {
                    let e = self.entries[at].clone();
                    out.insert(at.min(out.len()), e);
                }
            }
        }
        if out == self.entries {
            return false;
        }
        self.entries = out;
        true
    }

    /// Inhalt durch `wanted` ersetzen (Playlist „Podcasts“, F6c): Einträge mit einer Kennung
    /// ≠ 0, die in der Playlist vorkommt, behalten sie; die übrigen bekommen eine neue.
    /// `keep` (der laufende Titel) bleibt an seiner bisherigen Stelle (höchstens am Ende).
    /// Liefert, ob sich etwas geändert hat.
    pub fn replace_keeping(&mut self, wanted: Vec<Entry>, keep: Option<EntryId>) -> bool {
        let mut out: Vec<Entry> = Vec::with_capacity(wanted.len() + 1);
        for mut e in wanted {
            let known = e.id != EntryId(0)
                && self.index_of(e.id).is_some()
                && !out.iter().any(|o| o.id == e.id);
            if !known {
                e.id = EntryId(self.next_entry);
                self.next_entry += 1;
            }
            out.push(e);
        }
        if let Some(k) = keep {
            if !out.iter().any(|e| e.id == k) {
                if let Some(at) = self.index_of(k) {
                    let e = self.entries[at].clone();
                    out.insert(at.min(out.len()), e);
                }
            }
        }
        if out == self.entries {
            return false;
        }
        self.entries = out;
        true
    }

    /// Entfernt die angegebenen Einträge; gibt die Anzahl zurück.
    pub fn remove(&mut self, ids: &[EntryId]) -> Result<usize> {
        self.remove_where(|e| ids.contains(&e.id))
    }

    /// Entfernt alle Einträge, auf die `pred` zutrifft (z. B. fehlende Dateien).
    pub fn remove_where(&mut self, mut pred: impl FnMut(&Entry) -> bool) -> Result<usize> {
        self.check()?;
        let before = self.entries.len();
        self.entries.retain(|e| !pred(e));
        Ok(before - self.entries.len())
    }

    pub fn clear(&mut self) -> Result<()> {
        self.check()?;
        self.entries.clear();
        Ok(())
    }

    /// Verschiebt die Einträge (in ihrer bisherigen Reihenfolge) vor den Eintrag, der vorher an
    /// Position `to` stand (`to` = Länge: ans Ende).
    pub fn move_entries(&mut self, ids: &[EntryId], to: usize) -> Result<()> {
        self.check()?;
        let to = to.min(self.entries.len());
        let before = self.entries[..to]
            .iter()
            .filter(|e| ids.contains(&e.id))
            .count();
        let (moved, rest): (Vec<Entry>, Vec<Entry>) = std::mem::take(&mut self.entries)
            .into_iter()
            .partition(|e| ids.contains(&e.id));
        self.entries = rest;
        let at = to - before;
        self.entries.splice(at..at, moved);
        Ok(())
    }

    /// Stabile Sortierung.
    pub fn sort(&mut self, key: SortKey, descending: bool) -> Result<()> {
        self.check()?;
        self.entries.sort_by(|a, b| {
            let o = compare(a, b, key);
            if descending {
                o.reverse()
            } else {
                o
            }
        });
        Ok(())
    }

    pub fn reverse(&mut self) -> Result<()> {
        self.check()?;
        self.entries.reverse();
        Ok(())
    }

    /// Ordnet zufällig an (`rand` liefert gleichverteilte Zahlen; Fisher-Yates).
    pub fn shuffle(&mut self, mut rand: impl FnMut() -> u64) -> Result<()> {
        self.check()?;
        for i in (1..self.entries.len()).rev() {
            let j = (rand() % (i as u64 + 1)) as usize;
            self.entries.swap(i, j);
        }
        Ok(())
    }

    /// Entfernt doppelte Einträge (gleiche Quelle), der erste bleibt.
    pub fn remove_duplicates(&mut self) -> Result<usize> {
        self.check()?;
        let before = self.entries.len();
        let mut seen: Vec<Entry> = Vec::with_capacity(before);
        for e in std::mem::take(&mut self.entries) {
            if !seen.iter().any(|s| s.same_source(&e)) {
                seen.push(e);
            }
        }
        self.entries = seen;
        Ok(before - self.entries.len())
    }

    /// Einträge, die alle Wörter der Suchanfrage enthalten (ohne Groß-/Kleinschreibung) in Titel,
    /// Interpret, Album, Genre oder Dateiname.
    pub fn search(&self, query: &str) -> Vec<EntryId> {
        let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        if words.is_empty() {
            return Vec::new();
        }
        self.entries
            .iter()
            .filter(|e| {
                let hay = haystack(e);
                words.iter().all(|w| hay.contains(w.as_str()))
            })
            .map(|e| e.id)
            .collect()
    }

    /// Gesamtdauer der Einträge mit bekannter Dauer.
    pub fn total_duration(&self) -> std::time::Duration {
        self.entries.iter().filter_map(|e| e.duration).sum()
    }
}

fn haystack(e: &Entry) -> String {
    let mut s = String::new();
    for part in [&e.title, &e.artist, &e.album, &e.genre]
        .into_iter()
        .flatten()
    {
        s.push_str(part);
        s.push('\n');
    }
    if let Some(l) = &e.location {
        s.push_str(&l.display_name());
    }
    s.to_lowercase()
}

fn opt_cmp(a: &Option<String>, b: &Option<String>) -> Ordering {
    match (a, b) {
        (Some(a), Some(b)) => natural_cmp(a, b),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

fn compare(a: &Entry, b: &Entry, key: SortKey) -> Ordering {
    let path = |e: &Entry| match &e.location {
        Some(crate::Location::File(p)) => p.to_string_lossy().into_owned(),
        Some(crate::Location::Url(u)) => u.clone(),
        None => String::new(),
    };
    let start = |e: &Entry| e.range.map(|r| r.start).unwrap_or_default();
    match key {
        SortKey::Title => opt_cmp(&a.title, &b.title),
        SortKey::Artist => opt_cmp(&a.artist, &b.artist),
        SortKey::Album => opt_cmp(&a.album, &b.album).then(
            a.track_number
                .unwrap_or(u32::MAX)
                .cmp(&b.track_number.unwrap_or(u32::MAX)),
        ),
        SortKey::Duration => a.duration.cmp(&b.duration),
        SortKey::Path => natural_cmp(&path(a), &path(b)).then(start(a).cmp(&start(b))),
        SortKey::FileName => natural_cmp(
            &a.location
                .as_ref()
                .map(|l| l.display_name())
                .unwrap_or_default(),
            &b.location
                .as_ref()
                .map(|l| l.display_name())
                .unwrap_or_default(),
        )
        .then(start(a).cmp(&start(b))),
    }
}

/// Natürliche Sortierung: Zahlenfolgen nach Wert, sonst ohne Groß-/Kleinschreibung.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let mut x = a.chars().peekable();
    let mut y = b.chars().peekable();
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return a.cmp(b),
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(c), Some(d)) if c.is_ascii_digit() && d.is_ascii_digit() => {
                let mut n = String::new();
                while let Some(c) = x.next_if(char::is_ascii_digit) {
                    n.push(c);
                }
                let mut m = String::new();
                while let Some(d) = y.next_if(char::is_ascii_digit) {
                    m.push(d);
                }
                let (n, m) = (n.trim_start_matches('0'), m.trim_start_matches('0'));
                let o = n.len().cmp(&m.len()).then_with(|| n.cmp(m));
                if o != Ordering::Equal {
                    return o;
                }
            }
            (Some(c), Some(d)) => {
                let o = c.to_lowercase().cmp(d.to_lowercase());
                if o != Ordering::Equal {
                    return o;
                }
                x.next();
                y.next();
            }
        }
    }
}

/// Mehrere Playlists (Registerkarten) mit aktiver Playlist.
#[derive(Debug, Default)]
pub struct PlaylistSet {
    lists: Vec<Playlist>,
    active: Option<PlaylistId>,
    next_id: u64,
}

impl PlaylistSet {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn create(&mut self, name: impl Into<String>) -> PlaylistId {
        self.next_id += 1;
        let id = PlaylistId(self.next_id);
        self.lists.push(Playlist::new(id, name));
        if self.active.is_none() {
            self.active = Some(id);
        }
        id
    }

    pub fn all(&self) -> &[Playlist] {
        &self.lists
    }

    pub fn get(&self, id: PlaylistId) -> Option<&Playlist> {
        self.lists.iter().find(|p| p.id == id)
    }

    pub fn get_mut(&mut self, id: PlaylistId) -> Result<&mut Playlist> {
        self.lists
            .iter_mut()
            .find(|p| p.id == id)
            .ok_or(Error::UnknownPlaylist)
    }

    pub fn active(&self) -> Option<PlaylistId> {
        self.active
    }

    pub fn set_active(&mut self, id: PlaylistId) -> Result<()> {
        self.get(id).ok_or(Error::UnknownPlaylist)?;
        self.active = Some(id);
        Ok(())
    }

    pub fn rename(&mut self, id: PlaylistId, name: impl Into<String>) -> Result<()> {
        self.get_mut(id)?.name = name.into();
        Ok(())
    }

    /// Entfernt eine Playlist (auch gesperrte: die Sperre schützt den Inhalt, nicht die Karte –
    /// Verhalten des Originals [UNBESTÄTIGT]). Aktiv wird die Nachbarkarte.
    pub fn remove(&mut self, id: PlaylistId) -> Result<Playlist> {
        let i = self
            .lists
            .iter()
            .position(|p| p.id == id)
            .ok_or(Error::UnknownPlaylist)?;
        let p = self.lists.remove(i);
        if self.active == Some(id) {
            self.active = self
                .lists
                .get(i.min(self.lists.len().saturating_sub(1)))
                .map(|p| p.id);
        }
        Ok(p)
    }

    /// Kopie mit neuer Kennung, direkt hinter dem Original.
    pub fn duplicate(&mut self, id: PlaylistId, name: impl Into<String>) -> Result<PlaylistId> {
        let i = self
            .lists
            .iter()
            .position(|p| p.id == id)
            .ok_or(Error::UnknownPlaylist)?;
        self.next_id += 1;
        let mut copy = self.lists[i].clone();
        copy.id = PlaylistId(self.next_id);
        copy.name = name.into();
        copy.locked = false;
        copy.smart = None;
        let new = copy.id;
        self.lists.insert(i + 1, copy);
        Ok(new)
    }

    /// Verschiebt eine Karte an Position `to`.
    pub fn move_playlist(&mut self, id: PlaylistId, to: usize) -> Result<()> {
        let i = self
            .lists
            .iter()
            .position(|p| p.id == id)
            .ok_or(Error::UnknownPlaylist)?;
        let p = self.lists.remove(i);
        self.lists.insert(to.min(self.lists.len()), p);
        Ok(())
    }

    /// Suche über alle Playlists.
    pub fn search_all(&self, query: &str) -> Vec<(PlaylistId, EntryId)> {
        self.lists
            .iter()
            .flat_map(|p| p.search(query).into_iter().map(move |e| (p.id, e)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    /// W5: Abgleich einer gesperrten Playlist mit Dateien; Kennungen bleiben, der laufende
    /// Eintrag bleibt an seiner Stelle.
    #[test]
    fn sync_files_keeps_ids_and_current() {
        use super::*;
        let mut p = Playlist::new(PlaylistId(1), "Klug");
        p.add([Entry::file("/a"), Entry::file("/b"), Entry::file("/c")])
            .unwrap();
        p.set_locked(true);
        let id = |p: &Playlist, k: usize| p.entries()[k].id;
        let (a, b, c) = (id(&p, 0), id(&p, 1), id(&p, 2));
        let want = |v: &[&str]| v.iter().map(|s| Entry::file(*s)).collect::<Vec<_>>();
        assert!(!p.sync_files(want(&["/a", "/b", "/c"]), None));
        assert!(p.sync_files(want(&["/c", "/d", "/a"]), Some(b)));
        let paths: Vec<String> = p.entries().iter().map(|e| e.display_name()).collect();
        assert_eq!(paths, ["c", "b", "d", "a"]);
        assert_eq!((id(&p, 0), id(&p, 1), id(&p, 3)), (c, b, a));
        assert!(p.is_locked());
        // ohne `keep` fällt b weg
        assert!(p.sync_files(want(&["/c", "/d", "/a"]), None));
        assert_eq!(p.len(), 3);
        assert!(p.remove(&[c]).is_err(), "weiter gesperrt");
    }

    use super::*;
    use crate::Location;
    use std::time::Duration;

    fn entry(title: &str, artist: &str, path: &str) -> Entry {
        Entry {
            title: Some(title.into()),
            artist: Some(artist.into()),
            location: Some(Location::File(path.into())),
            ..Default::default()
        }
    }

    fn titles(p: &Playlist) -> Vec<&str> {
        p.entries()
            .iter()
            .map(|e| e.title.as_deref().unwrap_or(""))
            .collect()
    }

    fn sample() -> Playlist {
        let mut p = Playlist::new(PlaylistId(1), "Test");
        p.add([
            entry("Track 10", "Beta", "/m/10.flac"),
            entry("track 2", "alpha", "/m/2.flac"),
            entry("Track 1", "Gamma", "/m/1.flac"),
        ])
        .unwrap();
        p
    }

    #[test]
    fn add_insert_remove_ids() {
        let mut p = sample();
        let ids: Vec<EntryId> = p.entries().iter().map(|e| e.id).collect();
        assert_eq!(ids, vec![EntryId(1), EntryId(2), EntryId(3)]);
        let new = p.insert(1, [entry("X", "Y", "/x")]).unwrap();
        assert_eq!(new, vec![EntryId(4)]);
        assert_eq!(titles(&p), ["Track 10", "X", "track 2", "Track 1"]);
        assert_eq!(p.remove(&[EntryId(1), EntryId(3)]).unwrap(), 2);
        assert_eq!(titles(&p), ["X", "track 2"]);
    }

    #[test]
    fn natural_sort_and_keys() {
        let mut p = sample();
        p.sort(SortKey::Title, false).unwrap();
        assert_eq!(titles(&p), ["Track 1", "track 2", "Track 10"]);
        p.sort(SortKey::Artist, true).unwrap();
        assert_eq!(titles(&p), ["Track 1", "Track 10", "track 2"]);
        p.sort(SortKey::FileName, false).unwrap();
        assert_eq!(titles(&p), ["Track 1", "track 2", "Track 10"]);
        assert_eq!(natural_cmp("a007b", "a7c"), Ordering::Less);
    }

    #[test]
    fn move_entries_keeps_relative_order() {
        let mut p = Playlist::new(PlaylistId(1), "M");
        p.add(["a", "b", "c", "d", "e"].map(|t| entry(t, "", t)))
            .unwrap();
        // b und d vor e
        p.move_entries(&[EntryId(2), EntryId(4)], 4).unwrap();
        assert_eq!(titles(&p), ["a", "c", "b", "d", "e"]);
        // e und a an den Anfang
        p.move_entries(&[EntryId(5), EntryId(1)], 0).unwrap();
        assert_eq!(titles(&p), ["a", "e", "c", "b", "d"]);
        p.move_entries(&[EntryId(1)], 99).unwrap();
        assert_eq!(titles(&p), ["e", "c", "b", "d", "a"]);
    }

    #[test]
    fn lock_blocks_changes_but_not_metadata() {
        let mut p = sample();
        p.set_locked(true);
        assert_eq!(p.add([entry("n", "n", "/n")]), Err(Error::Locked));
        assert_eq!(p.sort(SortKey::Title, false), Err(Error::Locked));
        assert_eq!(p.remove(&[EntryId(1)]), Err(Error::Locked));
        assert!(p.update(EntryId(1), |e| e.duration = Some(Duration::from_secs(3))));
        assert_eq!(p.total_duration(), Duration::from_secs(3));
    }

    #[test]
    fn search_duplicates_shuffle() {
        let mut p = sample();
        assert_eq!(p.search("track ALPHA"), vec![EntryId(2)]);
        assert_eq!(p.search("10.flac"), vec![EntryId(1)]);
        assert!(p.search("  ").is_empty());
        p.add([entry("dup", "", "/m/2.flac")]).unwrap();
        assert_eq!(p.remove_duplicates().unwrap(), 1);
        let mut seed = 12345u64;
        p.shuffle(|| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            seed >> 33
        })
        .unwrap();
        let mut ids: Vec<u64> = p.entries().iter().map(|e| e.id.0).collect();
        ids.sort();
        assert_eq!(ids, vec![1, 2, 3]);
    }

    #[test]
    fn playlist_set() {
        let mut s = PlaylistSet::new();
        let a = s.create("A");
        let b = s.create("B");
        assert_eq!(s.active(), Some(a));
        s.get_mut(a)
            .unwrap()
            .add([entry("Song", "X", "/s")])
            .unwrap();
        s.get_mut(b)
            .unwrap()
            .add([entry("Other song", "Y", "/o")])
            .unwrap();
        assert_eq!(s.search_all("song").len(), 2);
        let c = s.duplicate(a, "A2").unwrap();
        assert_eq!(s.get(c).unwrap().len(), 1);
        assert_eq!(
            s.all().iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
            ["A", "A2", "B"]
        );
        s.remove(a).unwrap();
        assert_eq!(s.active(), Some(c));
        s.move_playlist(b, 0).unwrap();
        assert_eq!(s.all()[0].id, b);
        assert_eq!(s.set_active(PlaylistId(99)), Err(Error::UnknownPlaylist));
    }

    /// F6c: Ersetzen mit bekannten Kennungen (Playlist „Podcasts“).
    #[test]
    fn replace_keeping_ids() {
        let mut p = Playlist::new(PlaylistId(1), "Podcasts");
        p.add([Entry::url("http://a"), Entry::url("http://b")])
            .unwrap();
        let (a, b) = (p.entries()[0].id, p.entries()[1].id);
        let with = |id: EntryId, u: &str| Entry {
            id,
            ..Entry::url(u)
        };
        assert!(!p.replace_keeping(vec![with(a, "http://a"), with(b, "http://b")], None));
        // a gehört (fällt weg), c neu; b läuft und bleibt
        assert!(p.replace_keeping(vec![with(EntryId(0), "http://c")], Some(b)));
        let names: Vec<String> = p.entries().iter().map(|e| e.display_name()).collect();
        assert_eq!(names, ["http://c", "http://b"]);
        assert_eq!(p.entries()[1].id, b);
        assert!(p.entries()[0].id != a && p.entries()[0].id != b);
        // unbekannte Kennung: neue
        assert!(p.replace_keeping(vec![with(EntryId(99), "http://d")], None));
        assert!(p.entries()[0].id != EntryId(99));
    }
}
