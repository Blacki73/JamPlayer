//! Wiedergabereihenfolge: Modi, Warteschlange, Verlauf.
//!
//! Der nächste Titel kann vorab abgefragt werden ([`Navigator::peek`]), damit die Engine ihn für
//! den lückenlosen Übergang rechtzeitig öffnet; [`Navigator::advance`] liefert danach denselben.

use std::collections::VecDeque;

use crate::entry::EntryId;
use crate::playlist::{PlaylistId, PlaylistSet};

/// Verweis auf einen Eintrag in einer Playlist.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ItemRef {
    pub playlist: PlaylistId,
    pub entry: EntryId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Repeat {
    #[default]
    Off,
    /// Aktuellen Titel wiederholen (nur beim automatischen Wechsel).
    Track,
    /// Playlist wiederholen.
    Playlist,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PlayMode {
    pub repeat: Repeat,
    /// Zufällige Reihenfolge: jede Runde spielt jeden Titel genau einmal.
    pub shuffle: bool,
}

/// Wie weitergeschaltet wird.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Advance {
    /// Titel ist zu Ende (beachtet „Titel wiederholen“ und „nach diesem Titel anhalten“).
    Auto,
    /// Benutzer drückt „Weiter“.
    Skip,
}

const HISTORY_MAX: usize = 1000;

#[derive(Debug)]
pub struct Navigator {
    mode: PlayMode,
    current: Option<ItemRef>,
    /// Letzte bekannte Position des aktuellen Titels (falls er entfernt wurde).
    current_index: usize,
    queue: VecDeque<ItemRef>,
    history: Vec<ItemRef>,
    /// Noch nicht gespielte Einträge der laufenden Zufallsrunde.
    bag: Vec<EntryId>,
    bag_playlist: Option<PlaylistId>,
    planned: Option<(Advance, Option<ItemRef>)>,
    rng: u64,
    /// Nach dem aktuellen Titel anhalten (einmalig).
    pub stop_after_current: bool,
    /// Nach der Warteschlange anhalten.
    pub stop_after_queue: bool,
    queue_was_used: bool,
}

impl Navigator {
    pub fn new(seed: u64) -> Self {
        Self {
            mode: PlayMode::default(),
            current: None,
            current_index: 0,
            queue: VecDeque::new(),
            history: Vec::new(),
            bag: Vec::new(),
            bag_playlist: None,
            planned: None,
            rng: seed | 1,
            stop_after_current: false,
            stop_after_queue: false,
            queue_was_used: false,
        }
    }

    pub fn mode(&self) -> PlayMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: PlayMode) {
        if mode.shuffle != self.mode.shuffle {
            self.bag.clear();
            self.bag_playlist = None;
        }
        self.mode = mode;
        self.invalidate();
    }

    pub fn current(&self) -> Option<ItemRef> {
        self.current
    }

    /// Vorab berechneten nächsten Titel verwerfen (nach Änderungen an Playlist oder Modus).
    pub fn invalidate(&mut self) {
        self.planned = None;
    }

    // ---- Warteschlange ----

    pub fn queue(&self) -> impl Iterator<Item = &ItemRef> {
        self.queue.iter()
    }

    pub fn enqueue(&mut self, item: ItemRef) {
        self.queue.push_back(item);
        self.invalidate();
    }

    /// Aus der Warteschlange nehmen; liefert, ob der Eintrag enthalten war.
    pub fn dequeue(&mut self, item: ItemRef) -> bool {
        let before = self.queue.len();
        self.queue.retain(|q| *q != item);
        self.invalidate();
        before != self.queue.len()
    }

    /// Position (1-basiert) in der Warteschlange.
    pub fn queue_position(&self, item: ItemRef) -> Option<usize> {
        self.queue.iter().position(|q| *q == item).map(|i| i + 1)
    }

    pub fn clear_queue(&mut self) {
        self.queue.clear();
        self.invalidate();
    }

    /// Alle Verweise auf die Playlist `id` vergessen (sie wurde gelöscht, X2): Warteschlange,
    /// Verlauf, Zufallsrunde und – wenn er darin lag – den aktuellen Titel.
    pub fn forget_playlist(&mut self, id: PlaylistId) {
        self.queue.retain(|q| q.playlist != id);
        self.history.retain(|h| h.playlist != id);
        if self.bag_playlist == Some(id) {
            self.bag.clear();
            self.bag_playlist = None;
        }
        if self.current.is_some_and(|c| c.playlist == id) {
            self.current = None;
            self.current_index = 0;
        }
        self.invalidate();
    }

    // ---- Navigation ----

    /// Die Wiedergabe ist zu Ende (oder wurde gestoppt): einmalige Haltepunkte zurücksetzen.
    pub fn finished(&mut self) {
        self.stop_after_current = false;
        self.queue_was_used = false;
        self.invalidate();
    }

    /// Benutzer wählt einen Titel direkt.
    pub fn select(&mut self, item: ItemRef, set: &PlaylistSet) {
        self.queue_was_used = false;
        self.set_current(item, set);
        self.bag.retain(|e| *e != item.entry);
        self.invalidate();
    }

    /// Aktuellen Titel setzen, ohne den Verlauf zu ändern (Abgleich mit der Engine).
    pub fn resync(&mut self, item: ItemRef, set: &PlaylistSet) {
        self.current = Some(item);
        if let Some(i) = set.get(item.playlist).and_then(|p| p.index_of(item.entry)) {
            self.current_index = i;
        }
        self.bag.retain(|e| *e != item.entry);
        self.invalidate();
    }

    /// Welcher Titel als nächster käme (ohne weiterzuschalten).
    pub fn peek(&mut self, how: Advance, set: &PlaylistSet) -> Option<ItemRef> {
        if let Some((h, item)) = self.planned {
            if h == how && item.is_none_or(|i| exists(set, i)) {
                return item;
            }
        }
        let item = self.compute(how, set);
        self.planned = Some((how, item));
        item
    }

    /// Schaltet weiter und liefert den neuen aktuellen Titel (`None` = Ende).
    pub fn advance(&mut self, how: Advance, set: &PlaylistSet) -> Option<ItemRef> {
        let item = self.peek(how, set);
        self.planned = None;
        let item = item?;
        if self.queue.front() == Some(&item) {
            self.queue.pop_front();
            self.queue_was_used = true;
        } else {
            self.bag.retain(|e| *e != item.entry);
        }
        self.set_current(item, set);
        Some(item)
    }

    /// Vorheriger Titel: im Zufallsmodus aus dem Verlauf, sonst der vorige Eintrag. S9
    /// (BUG-067): deaktivierte Einträge werden wie beim Weiterschalten übersprungen.
    pub fn previous(&mut self, set: &PlaylistSet) -> Option<ItemRef> {
        self.invalidate();
        let enabled = |item: ItemRef| {
            set.get(item.playlist)
                .and_then(|p| p.get(item.entry))
                .is_some_and(|e| !e.disabled)
        };
        let item = if self.mode.shuffle {
            loop {
                let h = self.history.pop()?;
                if Some(h) != self.current && enabled(h) {
                    break h;
                }
            }
        } else {
            let cur = self.current?;
            let list = set.get(cur.playlist)?;
            if list.is_empty() {
                return None;
            }
            let entries = list.entries();
            let n = entries.len();
            let i = list
                .index_of(cur.entry)
                .unwrap_or(self.current_index)
                .min(n);
            // Kandidaten rückwärts ab dem vorigen; mit „Playlist wiederholen“ ringsum
            let wrap = self.mode.repeat == Repeat::Playlist;
            let steps = if wrap { n } else { i };
            let prev = (1..=steps)
                .map(|k| (i + n - k) % n)
                .find(|&p| !entries[p].disabled && entries[p].id != cur.entry)?;
            ItemRef {
                playlist: cur.playlist,
                entry: entries[prev].id,
            }
        };
        self.current = Some(item);
        if let Some(i) = set.get(item.playlist).and_then(|p| p.index_of(item.entry)) {
            self.current_index = i;
        }
        Some(item)
    }

    fn set_current(&mut self, item: ItemRef, set: &PlaylistSet) {
        if let Some(c) = self.current {
            if c != item {
                self.history.push(c);
                if self.history.len() > HISTORY_MAX {
                    self.history.remove(0);
                }
            }
        }
        self.current = Some(item);
        if let Some(i) = set.get(item.playlist).and_then(|p| p.index_of(item.entry)) {
            self.current_index = i;
        }
    }

    fn compute(&mut self, how: Advance, set: &PlaylistSet) -> Option<ItemRef> {
        if how == Advance::Auto && self.stop_after_current {
            return None;
        }
        if how == Advance::Auto && self.mode.repeat == Repeat::Track {
            if let Some(c) = self.current.filter(|c| exists(set, *c)) {
                return Some(c);
            }
        }
        // Warteschlange hat Vorrang (verschwundene Einträge überspringen)
        self.queue.retain(|q| exists(set, *q));
        if let Some(q) = self.queue.front() {
            return Some(*q);
        }
        if self.queue_was_used && self.stop_after_queue && how == Advance::Auto {
            return None;
        }
        let playlist = self.current.map(|c| c.playlist).or_else(|| set.active())?;
        let list = set.get(playlist)?;
        if list.is_empty() {
            return None;
        }
        let entry = if self.mode.shuffle {
            self.shuffle_pick(playlist, set)?
        } else {
            let next = match self.current {
                None => 0,
                Some(c) if c.playlist != playlist => 0,
                Some(c) => match list.index_of(c.entry) {
                    Some(i) => i + 1,
                    // aktueller Eintrag entfernt: der Nachfolger rückt an seine Stelle
                    None => self.current_index,
                },
            };
            // H5c: deaktivierte Einträge überspringen (`playlist-aimppl.md` §4.2)
            let entries = list.entries();
            let n = entries.len();
            let wrap = self.mode.repeat == Repeat::Playlist;
            let steps = if wrap { n } else { n.saturating_sub(next) };
            (0..steps)
                .map(|k| (next + k) % n)
                .find(|&i| !entries[i].disabled)
                .map(|i| entries[i].id)?
        };
        Some(ItemRef { playlist, entry })
    }

    fn shuffle_pick(&mut self, playlist: PlaylistId, set: &PlaylistSet) -> Option<EntryId> {
        let list = set.get(playlist)?;
        self.bag.retain(|e| list.get(*e).is_some());
        if self.bag_playlist != Some(playlist) {
            self.refill(playlist, set);
        } else if self.bag.is_empty() {
            if self.mode.repeat != Repeat::Playlist {
                return None;
            }
            self.refill(playlist, set);
        }
        if self.bag.is_empty() {
            // nur ein Eintrag (der aktuelle)
            return (self.mode.repeat == Repeat::Playlist)
                .then(|| self.current.map(|c| c.entry))
                .flatten();
        }
        let i = (self.next_rand() % self.bag.len() as u64) as usize;
        Some(self.bag[i])
    }

    fn refill(&mut self, playlist: PlaylistId, set: &PlaylistSet) {
        let cur = self.current.map(|c| c.entry);
        self.bag = set
            .get(playlist)
            .map(|p| {
                p.entries()
                    .iter()
                    .filter(|e| !e.disabled)
                    .map(|e| e.id)
                    .filter(|e| Some(*e) != cur)
                    .collect()
            })
            .unwrap_or_default();
        self.bag_playlist = Some(playlist);
    }

    fn next_rand(&mut self) -> u64 {
        // xorshift64*
        self.rng ^= self.rng >> 12;
        self.rng ^= self.rng << 25;
        self.rng ^= self.rng >> 27;
        self.rng.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
}

fn exists(set: &PlaylistSet, item: ItemRef) -> bool {
    set.get(item.playlist)
        .is_some_and(|p| p.get(item.entry).is_some())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Entry;

    fn setup(n: usize) -> (PlaylistSet, PlaylistId, Vec<ItemRef>) {
        let mut set = PlaylistSet::new();
        let p = set.create("P");
        let ids = set
            .get_mut(p)
            .unwrap()
            .add((0..n).map(|i| Entry::file(format!("/m/{i}.flac"))))
            .unwrap();
        let items = ids
            .into_iter()
            .map(|entry| ItemRef { playlist: p, entry })
            .collect();
        (set, p, items)
    }

    fn run(nav: &mut Navigator, set: &PlaylistSet, how: Advance, n: usize) -> Vec<Option<ItemRef>> {
        (0..n).map(|_| nav.advance(how, set)).collect()
    }

    /// X2: gelöschte Playlist – keine Verweise mehr in Warteschlange und aktuellem Titel.
    /// H5c: deaktivierte Einträge werden beim Weiterschalten übersprungen (der Reihe nach,
    /// mit Wiederholung, zufällig); alle deaktiviert → Ende.
    #[test]
    fn previous_skips_disabled_entries() {
        // S9 (BUG-067): A, B (deaktiviert), C – von C zurück zu A; mit Wiederholen ringsum
        let mut set = PlaylistSet::new();
        let pid = set.create("P");
        let ids = set
            .get_mut(pid)
            .unwrap()
            .add(["a", "b", "c"].map(Entry::file))
            .unwrap();
        set.get_mut(pid)
            .unwrap()
            .update(ids[1], |e| e.disabled = true);
        let at = |entry| ItemRef {
            playlist: pid,
            entry,
        };
        let mut nav = Navigator::new(1);
        nav.select(at(ids[2]), &set);
        assert_eq!(nav.previous(&set), Some(at(ids[0])));
        assert_eq!(nav.previous(&set), None, "am Anfang ohne Wiederholen");
        nav.set_mode(PlayMode {
            repeat: Repeat::Playlist,
            ..nav.mode()
        });
        assert_eq!(nav.previous(&set), Some(at(ids[2])), "ringsum");
        // Zufallsverlauf: deaktivierte überspringen
        let mut nav = Navigator::new(1);
        nav.set_mode(PlayMode {
            shuffle: true,
            ..nav.mode()
        });
        set.get_mut(pid)
            .unwrap()
            .update(ids[1], |e| e.disabled = false);
        for k in [0, 1, 2] {
            nav.select(at(ids[k]), &set);
        }
        set.get_mut(pid)
            .unwrap()
            .update(ids[1], |e| e.disabled = true);
        assert_eq!(nav.previous(&set), Some(at(ids[0])));
    }

    #[test]
    fn disabled_entries_are_skipped() {
        let (mut set, pid, items) = setup(4);
        for k in [1usize, 3] {
            let id = items[k].entry;
            set.get_mut(pid).unwrap().update(id, |e| e.disabled = true);
        }
        let mut nav = Navigator::new(1);
        let got = run(&mut nav, &set, Advance::Auto, 3);
        assert_eq!(got, vec![Some(items[0]), Some(items[2]), None]);
        let mut nav = Navigator::new(1);
        nav.set_mode(PlayMode {
            repeat: Repeat::Playlist,
            shuffle: false,
        });
        let got = run(&mut nav, &set, Advance::Skip, 4);
        assert_eq!(
            got,
            vec![
                Some(items[0]),
                Some(items[2]),
                Some(items[0]),
                Some(items[2])
            ]
        );
        let mut nav = Navigator::new(7);
        nav.set_mode(PlayMode {
            repeat: Repeat::Off,
            shuffle: true,
        });
        let got = run(&mut nav, &set, Advance::Auto, 3);
        assert!(got[..2]
            .iter()
            .all(|i| matches!(i, Some(x) if *x == items[0] || *x == items[2])));
        assert_eq!(got[2], None);
        for e in [items[0], items[2]] {
            set.get_mut(pid)
                .unwrap()
                .update(e.entry, |x| x.disabled = true);
        }
        let mut nav = Navigator::new(1);
        assert_eq!(nav.advance(Advance::Auto, &set), None);
    }

    #[test]
    fn forget_deleted_playlist() {
        let (mut set, p, it) = setup(3);
        let q = set.create("Q");
        let qe = set
            .get_mut(q)
            .unwrap()
            .add([Entry::file("/q.flac")])
            .unwrap()[0];
        let other = ItemRef {
            playlist: q,
            entry: qe,
        };
        let mut nav = Navigator::new(1);
        nav.select(it[1], &set);
        nav.enqueue(it[2]);
        nav.enqueue(other);
        nav.forget_playlist(p);
        assert_eq!(nav.current(), None);
        assert_eq!(nav.queue().copied().collect::<Vec<_>>(), [other]);
        set.remove(p).unwrap();
        assert_eq!(nav.advance(Advance::Auto, &set), Some(other));
    }

    #[test]
    fn sequential_and_repeat() {
        let (set, _, it) = setup(3);
        let mut nav = Navigator::new(1);
        assert_eq!(
            run(&mut nav, &set, Advance::Auto, 4),
            vec![Some(it[0]), Some(it[1]), Some(it[2]), None]
        );
        nav.select(it[1], &set);
        nav.set_mode(PlayMode {
            repeat: Repeat::Track,
            shuffle: false,
        });
        assert_eq!(nav.advance(Advance::Auto, &set), Some(it[1]));
        assert_eq!(
            nav.advance(Advance::Skip, &set),
            Some(it[2]),
            "Weiter ignoriert Titel-Wdh."
        );
        nav.set_mode(PlayMode {
            repeat: Repeat::Playlist,
            shuffle: false,
        });
        assert_eq!(nav.advance(Advance::Auto, &set), Some(it[0]));
        assert_eq!(
            nav.previous(&set),
            Some(it[2]),
            "Zurück am Anfang springt ans Ende"
        );
    }

    #[test]
    fn peek_matches_advance() {
        let (set, _, _) = setup(20);
        let mut nav = Navigator::new(99);
        nav.set_mode(PlayMode {
            repeat: Repeat::Playlist,
            shuffle: true,
        });
        for _ in 0..50 {
            let p = nav.peek(Advance::Auto, &set);
            let p2 = nav.peek(Advance::Auto, &set);
            assert_eq!(p, p2);
            assert_eq!(nav.advance(Advance::Auto, &set), p);
        }
    }

    #[test]
    fn shuffle_rounds_play_each_once() {
        let (set, _, it) = setup(10);
        let mut nav = Navigator::new(7);
        nav.set_mode(PlayMode {
            repeat: Repeat::Off,
            shuffle: true,
        });
        let got: Vec<ItemRef> = run(&mut nav, &set, Advance::Auto, 11)
            .into_iter()
            .flatten()
            .collect();
        assert_eq!(got.len(), 10, "ohne Wiederholung endet die Runde");
        let mut sorted: Vec<u64> = got.iter().map(|i| i.entry.0).collect();
        sorted.sort();
        assert_eq!(sorted, it.iter().map(|i| i.entry.0).collect::<Vec<_>>());
        assert_ne!(got, it, "Reihenfolge ist gemischt");
        // Zurück folgt dem Verlauf
        assert_eq!(nav.previous(&set), Some(got[8]));
        assert_eq!(nav.previous(&set), Some(got[7]));
    }

    #[test]
    fn queue_has_priority_and_can_stop() {
        let (set, _, it) = setup(5);
        let mut nav = Navigator::new(1);
        nav.advance(Advance::Auto, &set);
        nav.enqueue(it[3]);
        nav.enqueue(it[1]);
        assert_eq!(nav.queue_position(it[1]), Some(2));
        assert_eq!(nav.advance(Advance::Auto, &set), Some(it[3]));
        assert_eq!(nav.advance(Advance::Auto, &set), Some(it[1]));
        assert_eq!(
            nav.advance(Advance::Auto, &set),
            Some(it[2]),
            "danach ab dem Queue-Titel weiter"
        );
        nav.stop_after_queue = true;
        nav.enqueue(it[0]);
        assert_eq!(nav.advance(Advance::Auto, &set), Some(it[0]));
        assert_eq!(nav.peek(Advance::Auto, &set), None, "auch vorab: anhalten");
        assert_eq!(nav.advance(Advance::Auto, &set), None);
        nav.finished();
        assert_eq!(
            nav.advance(Advance::Auto, &set),
            Some(it[1]),
            "nach Ende normal weiter"
        );
        nav.stop_after_current = true;
        nav.invalidate();
        assert_eq!(nav.peek(Advance::Auto, &set), None);
        assert_eq!(
            nav.advance(Advance::Skip, &set),
            Some(it[2]),
            "Weiter ist nicht betroffen"
        );
        nav.finished();
        assert!(!nav.stop_after_current, "einmalig");
    }

    #[test]
    fn removed_current_continues_at_same_place() {
        let (mut set, p, it) = setup(4);
        let mut nav = Navigator::new(1);
        nav.select(it[1], &set);
        set.get_mut(p).unwrap().remove(&[it[1].entry]).unwrap();
        nav.invalidate();
        assert_eq!(nav.advance(Advance::Auto, &set), Some(it[2]));
        // geplanter Titel verschwindet → neu berechnen
        let planned = nav.peek(Advance::Auto, &set).unwrap();
        set.get_mut(p).unwrap().remove(&[planned.entry]).unwrap();
        assert_eq!(nav.peek(Advance::Auto, &set), None, "Ende der Liste");
    }
}
