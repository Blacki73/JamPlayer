//! Playlist und Sammlung mehrerer Playlists.

use std::cmp::Ordering;
use std::collections::HashSet;
use std::fmt;
use std::path::Path;

use crate::entry::{Entry, EntryId};
use crate::undo::{apply_order, apply_splice, Change, EditKind, History, Step};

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
    /// R5: Datum (`Entry::date`, Text im Format `JJJJ-MM-TT…`; Podcasts: Veröffentlichung).
    /// Einträge ohne Datum stehen in beiden Richtungen am Ende.
    Date,
}

#[derive(Debug, Clone)]
pub struct Playlist {
    pub id: PlaylistId,
    pub name: String,
    /// Kennung der Definition, wenn dies eine intelligente Playlist ist (W5).
    pub smart: Option<u64>,
    /// BUG-106: Gruppen nach Album (aus den Tags) statt nach Ordner – gesetzt durch
    /// „Sortieren nach Album“, aufgehoben durch eine andere Sortierung bzw. Mischen.
    pub group_by_album: bool,
    locked: bool,
    entries: Vec<Entry>,
    next_entry: u64,
    /// H3: Stand des Inhalts; jede Änderung (auch der Angaben eines Eintrags) zählt hoch.
    revision: u64,
    /// H4: Rückgängig/Wiederholen.
    pub(crate) history: History,
}

/// Ergebnis von Rückgängig/Wiederholen (H4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Undone {
    /// Playlist, die danach angezeigt werden soll (bei einer wiederhergestellten die neue).
    pub playlist: PlaylistId,
    /// Art des Schritts.
    pub kind: EditKind,
    /// Einträge, die (wieder) eingefügt wurden (für Auswahl und Fokus).
    pub entries: Vec<EntryId>,
}

impl Playlist {
    pub fn new(id: PlaylistId, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            smart: None,
            group_by_album: false,
            locked: false,
            entries: Vec::new(),
            next_entry: 1,
            revision: 0,
            history: History::default(),
        }
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Stand des Inhalts (H3): ändert sich mit jeder Änderung der Einträge.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    fn touch(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }

    /// Verlauf für Rückgängig/Wiederholen (H4).
    pub fn history(&self) -> &History {
        &self.history
    }

    /// Verlauf verwerfen (z. B. nach dem Wiederherstellen beim Start).
    pub fn clear_history(&mut self) {
        self.history.clear();
    }

    /// Reihenfolge `before` (Kennungen) als Schritt ablegen, falls sie sich geändert hat.
    fn record_order(&mut self, kind: EditKind, before: Vec<EntryId>) {
        let changed = before.len() != self.entries.len()
            || before.iter().zip(&self.entries).any(|(a, e)| *a != e.id);
        if changed {
            self.touch();
            self.history.record(Step::new(kind, Change::Order(before)));
        }
    }

    fn ids(&self) -> Vec<EntryId> {
        self.entries.iter().map(|e| e.id).collect()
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
                self.touch();
                true
            }
            None => false,
        }
    }

    /// Angaben aller Einträge ändern (wie [`Playlist::update`], in einem Durchgang; H3:
    /// `update` je Kennung war bei 50 000 Einträgen quadratisch). `f` erhält Index und Eintrag.
    pub fn update_all(&mut self, mut f: impl FnMut(usize, &mut Entry)) {
        for (k, e) in self.entries.iter_mut().enumerate() {
            f(k, e);
        }
        self.touch();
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
        let n = new.len();
        self.entries.splice(index..index, new);
        if n > 0 {
            self.touch();
            let take = (index..index + n).collect();
            self.history.record(Step::new(
                EditKind::Add,
                Change::Splice {
                    take,
                    put: Vec::new(),
                },
            ));
        }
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
        // ohne Schritt: die Stellen im Verlauf stimmen nicht mehr (H4)
        self.history.clear();
        self.touch();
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
        self.history.clear();
        self.touch();
        true
    }

    /// Entfernt die angegebenen Einträge; gibt die Anzahl zurück.
    pub fn remove(&mut self, ids: &[EntryId]) -> Result<usize> {
        // H3: Menge statt Liste (50 000 aus 50 000 war quadratisch)
        let ids: HashSet<EntryId> = ids.iter().copied().collect();
        self.remove_where(|e| ids.contains(&e.id))
    }

    /// Entfernt alle Einträge, auf die `pred` zutrifft (z. B. fehlende Dateien).
    pub fn remove_where(&mut self, mut pred: impl FnMut(&Entry) -> bool) -> Result<usize> {
        self.check()?;
        let mut removed: Vec<(usize, Entry)> = Vec::new();
        let mut kept: Vec<Entry> = Vec::with_capacity(self.entries.len());
        for (k, e) in std::mem::take(&mut self.entries).into_iter().enumerate() {
            if pred(&e) {
                removed.push((k, e));
            } else {
                kept.push(e);
            }
        }
        self.entries = kept;
        let n = removed.len();
        if n > 0 {
            self.touch();
            self.history.record(Step::new(
                EditKind::Remove,
                Change::Splice {
                    take: Vec::new(),
                    put: removed,
                },
            ));
        }
        Ok(n)
    }

    pub fn clear(&mut self) -> Result<()> {
        self.remove_where(|_| true).map(|_| ())
    }

    /// Verschiebt die Einträge (in ihrer bisherigen Reihenfolge) vor den Eintrag, der vorher an
    /// Position `to` stand (`to` = Länge: ans Ende).
    pub fn move_entries(&mut self, ids: &[EntryId], to: usize) -> Result<()> {
        self.check()?;
        let before_ids = self.ids();
        let ids: HashSet<EntryId> = ids.iter().copied().collect();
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
        self.record_order(EditKind::Move, before_ids);
        Ok(())
    }

    /// Stabile Sortierung.
    pub fn sort(&mut self, key: SortKey, descending: bool) -> Result<()> {
        self.check()?;
        let before = self.ids();
        let dir = |o: Ordering| if descending { o.reverse() } else { o };
        // H3: Pfad/Dateiname einmal je Eintrag statt je Vergleich bilden
        let text_key = |e: &Entry| match key {
            SortKey::Path => Some(match &e.location {
                Some(crate::Location::File(p)) => p.to_string_lossy().into_owned(),
                Some(crate::Location::Url(u)) => u.clone(),
                None => String::new(),
            }),
            SortKey::FileName => Some(
                e.location
                    .as_ref()
                    .map(|l| l.display_name())
                    .unwrap_or_default(),
            ),
            _ => None,
        };
        if matches!(key, SortKey::Path | SortKey::FileName) {
            let keys: Vec<(String, std::time::Duration)> = self
                .entries
                .iter()
                .map(|e| {
                    (
                        text_key(e).unwrap_or_default(),
                        e.range.map(|r| r.start).unwrap_or_default(),
                    )
                })
                .collect();
            let mut idx: Vec<usize> = (0..keys.len()).collect();
            idx.sort_by(|&i, &j| {
                dir(natural_cmp(&keys[i].0, &keys[j].0).then(keys[i].1.cmp(&keys[j].1)))
            });
            let mut old: Vec<Option<Entry>> = std::mem::take(&mut self.entries)
                .into_iter()
                .map(Some)
                .collect();
            self.entries = idx.iter().filter_map(|&i| old[i].take()).collect();
        } else if key == SortKey::Date {
            // BUG-104: nach dem Zeitpunkt, nicht nach dem Text
            self.entries.sort_by(|a, b| match (&a.date, &b.date) {
                (Some(x), Some(y)) => dir(crate::date::date_cmp(x, y)),
                (Some(_), None) => Ordering::Less,
                (None, Some(_)) => Ordering::Greater,
                (None, None) => Ordering::Equal,
            });
        } else {
            self.entries.sort_by(|a, b| dir(compare(a, b, key)));
        }
        self.record_order(EditKind::Sort, before);
        Ok(())
    }

    pub fn reverse(&mut self) -> Result<()> {
        self.check()?;
        let before = self.ids();
        self.entries.reverse();
        self.record_order(EditKind::Sort, before);
        Ok(())
    }

    /// Ordnet zufällig an (`rand` liefert gleichverteilte Zahlen; Fisher-Yates).
    pub fn shuffle(&mut self, mut rand: impl FnMut() -> u64) -> Result<()> {
        self.check()?;
        let before = self.ids();
        for i in (1..self.entries.len()).rev() {
            let j = (rand() % (i as u64 + 1)) as usize;
            self.entries.swap(i, j);
        }
        self.record_order(EditKind::Sort, before);
        Ok(())
    }

    /// Entfernt doppelte Einträge (gleiche Quelle), der erste bleibt.
    pub fn remove_duplicates(&mut self) -> Result<usize> {
        // H3: Menge der Quellen statt Vergleich mit allen bisherigen (quadratisch)
        let mut seen: HashSet<(Option<crate::Location>, Option<crate::Range>)> = HashSet::new();
        self.remove_where(|e| !seen.insert((e.location.clone(), e.range)))
    }

    /// Schritt auf Inhalt oder Namen anwenden (H4). `Ok`: umgekehrter Schritt und die
    /// eingefügten Einträge; `Err`: nicht anwendbar (gesperrt), der Schritt unverändert.
    fn apply_step(&mut self, step: Step) -> std::result::Result<(Step, Vec<EntryId>), Step> {
        let kind = step.kind;
        match step.change {
            Change::Splice { take, put } => {
                if self.locked {
                    return Err(Step::new(kind, Change::Splice { take, put }));
                }
                let new: Vec<EntryId> = put.iter().map(|(_, e)| e.id).collect();
                let (entries, inv) = apply_splice(std::mem::take(&mut self.entries), take, put);
                self.entries = entries;
                self.touch();
                Ok((Step::new(kind, inv), new))
            }
            Change::Order(order) => {
                if self.locked {
                    return Err(Step::new(kind, Change::Order(order)));
                }
                let (entries, before) = apply_order(std::mem::take(&mut self.entries), &order);
                self.entries = entries;
                self.touch();
                Ok((Step::new(kind, Change::Order(before)), Vec::new()))
            }
            Change::Rename(name) => {
                let old = std::mem::replace(&mut self.name, name);
                Ok((Step::new(kind, Change::Rename(old)), Vec::new()))
            }
            other => Err(Step::new(kind, other)),
        }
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
        SortKey::Date => match (&a.date, &b.date) {
            (Some(x), Some(y)) => crate::date::date_cmp(x, y),
            _ => opt_cmp(&a.date, &b.date),
        },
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
        let p = self.get_mut(id)?;
        let name = name.into();
        if p.name != name {
            let old = std::mem::replace(&mut p.name, name);
            p.history
                .record(Step::new(EditKind::Rename, Change::Rename(old)));
        }
        Ok(())
    }

    /// Entfernt eine Playlist (auch gesperrte: die Sperre schützt den Inhalt, nicht die Karte –
    /// Verhalten des Originals [UNBESTÄTIGT]). Aktiv wird die Nachbarkarte. H4: Das Löschen
    /// liegt als Schritt im Verlauf der danach aktiven Playlist (Rückgängig stellt sie mit
    /// ihrem Verlauf wieder her); gibt es keine andere mehr, ist es nicht rückgängig zu machen.
    pub fn remove(&mut self, id: PlaylistId) -> Result<()> {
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
        let host = self.active.or_else(|| {
            self.lists
                .get(i.min(self.lists.len().saturating_sub(1)))
                .map(|p| p.id)
        });
        if let Some(h) = host.and_then(|h| self.lists.iter_mut().find(|p| p.id == h)) {
            h.history.record(Step::new(
                EditKind::DeletePlaylist,
                Change::Restore {
                    list: Box::new(p),
                    index: i,
                },
            ));
        }
        Ok(())
    }

    /// H4: Letzten Schritt der Playlist `id` zurücknehmen. `Ok(None)`: nichts zurückzunehmen;
    /// `Err(Locked)`: Inhalt gesperrt (der Schritt bleibt).
    pub fn undo(&mut self, id: PlaylistId) -> Result<Option<Undone>> {
        self.step(id, true)
    }

    /// H4: Zurückgenommenen Schritt der Playlist `id` wiederholen.
    pub fn redo(&mut self, id: PlaylistId) -> Result<Option<Undone>> {
        self.step(id, false)
    }

    fn step(&mut self, id: PlaylistId, undo: bool) -> Result<Option<Undone>> {
        let i = self
            .lists
            .iter()
            .position(|p| p.id == id)
            .ok_or(Error::UnknownPlaylist)?;
        // Schritt vom einen Stapel nehmen, die Umkehrung auf den anderen legen
        fn take(l: &mut Playlist, undo: bool) -> Option<Step> {
            if undo {
                l.history.pop_undo()
            } else {
                l.history.pop_redo()
            }
        }
        fn give(l: &mut Playlist, undo: bool, s: Step) {
            if undo {
                l.history.push_redo(s);
            } else {
                l.history.push_undo(s);
            }
        }
        fn keep(l: &mut Playlist, undo: bool, s: Step) {
            give(l, !undo, s);
        }
        let Some(step) = take(&mut self.lists[i], undo) else {
            return Ok(None);
        };
        let kind = step.kind;
        match step.change {
            Change::Restore {
                list: mut restored,
                index,
            } => {
                // gelöschte Playlist wieder einfügen; der Gegenschritt (erneut löschen) liegt
                // in ihrem eigenen Verlauf, sie ist danach die angezeigte
                let rid = restored.id;
                give(&mut restored, undo, Step::new(kind, Change::DeleteSelf));
                let at = index.min(self.lists.len());
                self.lists.insert(at, *restored);
                self.active = Some(rid);
                Ok(Some(Undone {
                    playlist: rid,
                    kind,
                    entries: Vec::new(),
                }))
            }
            Change::DeleteSelf => {
                if self.lists.len() < 2 {
                    keep(
                        &mut self.lists[i],
                        undo,
                        Step::new(kind, Change::DeleteSelf),
                    );
                    return Ok(None);
                }
                let p = self.lists.remove(i);
                let host = self.lists[i.min(self.lists.len() - 1)].id;
                self.active = Some(host);
                let restore = Step::new(
                    kind,
                    Change::Restore {
                        list: Box::new(p),
                        index: i,
                    },
                );
                let h = self.get_mut(host)?;
                give(h, undo, restore);
                Ok(Some(Undone {
                    playlist: host,
                    kind,
                    entries: Vec::new(),
                }))
            }
            change => {
                let list = &mut self.lists[i];
                match list.apply_step(Step::new(kind, change)) {
                    Ok((inv, entries)) => {
                        give(list, undo, inv);
                        Ok(Some(Undone {
                            playlist: id,
                            kind,
                            entries,
                        }))
                    }
                    Err(s) => {
                        keep(list, undo, s);
                        Err(Error::Locked)
                    }
                }
            }
        }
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
        copy.history = History::default();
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

    /// R5: nach Datum auf- und absteigend; ohne Datum immer am Ende, untereinander in der
    /// bisherigen Reihenfolge.
    #[test]
    fn sort_by_date() {
        let mut p = Playlist::new(PlaylistId(1), "Podcasts");
        let e = |n: &str, d: Option<&str>| Entry {
            date: d.map(str::to_owned),
            ..Entry::file(format!("/{n}"))
        };
        p.add([
            e("b", Some("2026-11-02 08:00")),
            e("x", None),
            e("a", Some("2026-10-30 12:00")),
            e("c", Some("2026-12-01 06:30")),
            e("y", None),
        ])
        .unwrap();
        let names = |p: &Playlist| -> Vec<String> {
            p.entries().iter().map(|e| e.display_name()).collect()
        };
        p.sort(SortKey::Date, true).unwrap();
        assert_eq!(names(&p), ["c", "b", "a", "x", "y"]);
        p.sort(SortKey::Date, false).unwrap();
        assert_eq!(names(&p), ["a", "b", "c", "x", "y"]);
    }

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

    // --- H4: Rückgängig/Wiederholen ---

    /// Inhalt als (Kennung, Name).
    fn snap(s: &PlaylistSet, id: PlaylistId) -> Vec<(EntryId, String)> {
        s.get(id)
            .unwrap()
            .entries()
            .iter()
            .map(|e| (e.id, e.display_name()))
            .collect()
    }

    fn set_with(names: &[&str]) -> (PlaylistSet, PlaylistId) {
        let mut s = PlaylistSet::new();
        let id = s.create("L");
        let l = s.get_mut(id).unwrap();
        l.add(names.iter().map(|n| Entry::file(format!("/m/{n}"))))
            .unwrap();
        l.clear_history();
        (s, id)
    }

    /// Änderung `f`, dann Rückgängig (= Zustand vorher, gleiche Kennungen), Wiederholen
    /// (= Zustand nachher), noch einmal Rückgängig; liefert die Art des Schritts.
    fn round_trip(names: &[&str], f: impl FnOnce(&mut Playlist)) -> EditKind {
        let (mut s, id) = set_with(names);
        let before = snap(&s, id);
        f(s.get_mut(id).unwrap());
        let after = snap(&s, id);
        assert_ne!(before, after, "keine Änderung");
        assert!(s.get(id).unwrap().history().can_undo());
        let u = s.undo(id).unwrap().unwrap();
        assert_eq!(snap(&s, id), before);
        assert!(s.get(id).unwrap().history().can_redo());
        let r = s.redo(id).unwrap().unwrap();
        assert_eq!(snap(&s, id), after);
        assert_eq!(u.kind, r.kind);
        s.undo(id).unwrap().unwrap();
        assert_eq!(snap(&s, id), before);
        assert_eq!(s.undo(id).unwrap(), None, "nur ein Schritt");
        u.kind
    }

    /// Jede Änderungsart ist ein Schritt, rückgängig und wiederholbar.
    #[test]
    fn undo_redo_every_kind() {
        let abc = ["a", "b", "c", "d"];
        assert_eq!(
            round_trip(&abc, |l| {
                l.add([Entry::file("/m/x")]).unwrap();
            }),
            EditKind::Add
        );
        assert_eq!(
            round_trip(&abc, |l| {
                l.insert(1, [Entry::file("/m/x"), Entry::file("/m/y")])
                    .unwrap();
            }),
            EditKind::Add
        );
        assert_eq!(
            round_trip(&abc, |l| {
                let ids = [l.entries()[0].id, l.entries()[2].id];
                l.remove(&ids).unwrap();
            }),
            EditKind::Remove
        );
        assert_eq!(
            round_trip(&abc, |l| {
                l.remove_where(|e| e.display_name() == "d").unwrap();
            }),
            EditKind::Remove
        );
        assert_eq!(round_trip(&abc, |l| l.clear().unwrap()), EditKind::Remove);
        assert_eq!(
            round_trip(&["a", "b", "a", "c", "b"], |l| {
                assert_eq!(l.remove_duplicates().unwrap(), 2);
            }),
            EditKind::Remove
        );
        assert_eq!(
            round_trip(&abc, |l| {
                let ids = [l.entries()[0].id, l.entries()[1].id];
                l.move_entries(&ids, 4).unwrap();
            }),
            EditKind::Move
        );
        assert_eq!(
            round_trip(&["c", "a", "d", "b"], |l| l
                .sort(SortKey::Path, false)
                .unwrap()),
            EditKind::Sort
        );
        assert_eq!(round_trip(&abc, |l| l.reverse().unwrap()), EditKind::Sort);
        let mut n = 7u64;
        assert_eq!(
            round_trip(&["a", "b", "c", "d", "e", "f", "g", "h"], |l| l
                .shuffle(|| {
                    n = n.wrapping_mul(6364136223846793005).wrapping_add(1);
                    n >> 33
                })
                .unwrap()),
            EditKind::Sort
        );
        // ohne Änderung kein Schritt
        let (mut s, id) = set_with(&["a", "b"]);
        let l = s.get_mut(id).unwrap();
        l.sort(SortKey::Path, false).unwrap();
        l.remove(&[EntryId(999)]).unwrap();
        l.move_entries(&[], 0).unwrap();
        assert!(!l.history().can_undo());
    }

    /// Umbenennen und Löschen einer Playlist (Schritt in der danach aktiven).
    #[test]
    fn undo_rename_and_delete_playlist() {
        let mut s = PlaylistSet::new();
        let a = s.create("A");
        let b = s.create("B");
        let c = s.create("C");
        s.get_mut(b).unwrap().add([Entry::file("/m/1")]).unwrap();
        s.rename(b, "Bravo").unwrap();
        assert_eq!(
            s.get(b).unwrap().history().undo_kind(),
            Some(EditKind::Rename)
        );
        s.undo(b).unwrap().unwrap();
        assert_eq!(s.get(b).unwrap().name, "B");
        s.redo(b).unwrap().unwrap();
        assert_eq!(s.get(b).unwrap().name, "Bravo");
        // Löschen der aktiven B: C wird aktiv, der Schritt liegt dort
        s.set_active(b).unwrap();
        s.remove(b).unwrap();
        assert_eq!(s.active(), Some(c));
        assert_eq!(
            s.get(c).unwrap().history().undo_kind(),
            Some(EditKind::DeletePlaylist)
        );
        let u = s.undo(c).unwrap().unwrap();
        assert_eq!(u.playlist, b);
        assert_eq!(s.active(), Some(b));
        let order: Vec<PlaylistId> = s.all().iter().map(|p| p.id).collect();
        assert_eq!(order, [a, b, c], "an alter Stelle");
        // mit Inhalt und eigenem Verlauf (Umbenennen, Hinzufügen)
        assert_eq!(s.get(b).unwrap().name, "Bravo");
        assert_eq!(s.get(b).unwrap().len(), 1);
        // Wiederholen (in B) löscht sie wieder, Rückgängig (in C) stellt sie wieder her
        assert_eq!(
            s.get(b).unwrap().history().redo_kind(),
            Some(EditKind::DeletePlaylist)
        );
        let r = s.redo(b).unwrap().unwrap();
        assert_eq!(r.playlist, c);
        assert!(s.get(b).is_none());
        s.undo(c).unwrap().unwrap();
        s.undo(b).unwrap().unwrap(); // Umbenennen
        assert_eq!(s.get(b).unwrap().name, "B");
        s.undo(b).unwrap().unwrap(); // Hinzufügen
        assert!(s.get(b).unwrap().is_empty());
        // letzte Playlist: Löschen ohne Schritt
        let mut t = PlaylistSet::new();
        let x = t.create("X");
        t.remove(x).unwrap();
        assert!(t.all().is_empty());
    }

    /// Folgen: mehrmals Rückgängig, Wiederholen, neue Änderung verwirft Wiederholen; Sperre.
    #[test]
    fn undo_sequences_and_lock() {
        let (mut s, id) = set_with(&["a", "b", "c"]);
        let s0 = snap(&s, id);
        s.get_mut(id).unwrap().reverse().unwrap();
        let s1 = snap(&s, id);
        s.get_mut(id).unwrap().add([Entry::file("/m/d")]).unwrap();
        let s2 = snap(&s, id);
        let first = s.get(id).unwrap().entries()[0].id;
        s.get_mut(id).unwrap().remove(&[first]).unwrap();
        let s3 = snap(&s, id);
        s.undo(id).unwrap();
        s.undo(id).unwrap();
        assert_eq!(snap(&s, id), s1);
        s.redo(id).unwrap();
        assert_eq!(snap(&s, id), s2);
        assert_eq!(s.get(id).unwrap().history().len(), (2, 1));
        // neue Änderung: Wiederholen verfällt
        s.get_mut(id).unwrap().sort(SortKey::Path, true).unwrap();
        assert!(!s.get(id).unwrap().history().can_redo());
        assert_eq!(s.redo(id).unwrap(), None);
        s.undo(id).unwrap();
        assert_eq!(snap(&s, id), s2);
        assert_ne!(snap(&s, id), s3);
        // gesperrt: kein Rückgängig, der Schritt bleibt
        s.get_mut(id).unwrap().set_locked(true);
        assert_eq!(s.undo(id), Err(Error::Locked));
        assert_eq!(snap(&s, id), s2);
        s.get_mut(id).unwrap().set_locked(false);
        s.undo(id).unwrap();
        s.undo(id).unwrap();
        assert_eq!(snap(&s, id), s0);
        // Abgleich ohne Schritt (intelligente Playlist) verwirft den Verlauf
        s.redo(id).unwrap();
        let l = s.get_mut(id).unwrap();
        assert!(l.sync_files(vec![Entry::file("/m/z")], None));
        assert_eq!(l.history().len(), (0, 0));
        // Kopie ohne Verlauf
        let l = s.get_mut(id).unwrap();
        l.add([Entry::file("/m/y")]).unwrap();
        let copy = s.duplicate(id, "Kopie").unwrap();
        assert!(!s.get(copy).unwrap().history().can_undo());
    }

    /// Grenze: höchstens `MAX_STEPS` Schritte, die ältesten fallen weg.
    #[test]
    fn undo_depth_is_limited() {
        let (mut s, id) = set_with(&[]);
        for k in 0..crate::undo::MAX_STEPS + 5 {
            s.get_mut(id)
                .unwrap()
                .add([Entry::file(format!("/m/{k}"))])
                .unwrap();
        }
        let mut n = 0;
        while s.undo(id).unwrap().is_some() {
            n += 1;
        }
        assert_eq!(n, crate::undo::MAX_STEPS);
        assert_eq!(s.get(id).unwrap().len(), 5, "die ersten fünf bleiben");
    }

    /// Große Playlist (H3/H4): 50 000 Einträge sortieren, entfernen, rückgängig und
    /// wiederholen in linearer Zeit; Speicher des Verlaufs je Schritt klein.
    #[test]
    fn undo_large_playlist_is_fast() {
        let n = 50_000;
        let names: Vec<String> = (0..n).map(|k| format!("{:05}", (k * 7919) % n)).collect();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let (mut s, id) = set_with(&refs);
        let before = snap(&s, id);
        let t = std::time::Instant::now();
        s.get_mut(id).unwrap().sort(SortKey::Path, false).unwrap();
        let sorted = snap(&s, id);
        // jede zweite entfernen (25 000 Kennungen)
        let ids: Vec<EntryId> = s
            .get(id)
            .unwrap()
            .entries()
            .iter()
            .step_by(2)
            .map(|e| e.id)
            .collect();
        assert_eq!(s.get_mut(id).unwrap().remove(&ids).unwrap(), n / 2);
        let dups = s.get_mut(id).unwrap().remove_duplicates().unwrap();
        assert_eq!(dups, 0);
        s.undo(id).unwrap().unwrap();
        assert_eq!(snap(&s, id), sorted);
        s.undo(id).unwrap().unwrap();
        assert_eq!(snap(&s, id), before);
        s.redo(id).unwrap().unwrap();
        s.redo(id).unwrap().unwrap();
        assert_eq!(s.get(id).unwrap().len(), n / 2);
        let el = t.elapsed();
        // Entwicklungsbau: großzügig; quadratisch wären es Minuten
        assert!(el < std::time::Duration::from_secs(20), "{el:?}");
        let bytes = s.get(id).unwrap().history().bytes();
        assert!(bytes < 32 << 20, "{bytes}");
    }
}
