//! H4: Verlauf je Playlist für Rückgängig/Wiederholen (Rückfrage 422, `ui-menus.md` §5).
//!
//! Jede Änderung einer Playlist durch die Bedienung legt einen Schritt an: Hinzufügen und
//! Einfügen (auch aus der Zwischenablage), Entfernen (alle Arten: ausgewählte, fehlende,
//! doppelte, alle), Verschieben, Sortieren (auch umkehren, mischen), Umbenennen. Das Löschen
//! einer Playlist liegt als Schritt im Verlauf der danach angezeigten Playlist; Rückgängig
//! stellt sie mit ihrem eigenen Verlauf an ihrer alten Stelle wieder her.
//!
//! Gespeichert wird nur der Unterschied, nicht die ganze Playlist:
//! - **Einfügen/Entfernen:** die betroffenen Einträge mit ihrer Stelle; Kennungen bleiben, so
//!   dass Wiedergabe, Warteschlange und Lesezeichen nach Rückgängig und Wiederholen auf
//!   dieselben Einträge zeigen.
//! - **Reihenfolge** (Verschieben, Sortieren): die Kennungen in der Reihenfolge vorher
//!   (8 Byte je Eintrag).
//!
//! Grenzen: höchstens [`MAX_STEPS`] Schritte und etwa [`MAX_BYTES`] je Playlist; darüber
//! fallen die ältesten weg. Der Verlauf wird nicht gespeichert (nicht über einen Neustart).
//! Änderungen ohne Schritt (Abgleich intelligenter Playlists und der Playlist „Podcasts“,
//! Wiederherstellen beim Start) verwerfen den Verlauf, weil die Stellen der Schritte dann
//! nicht mehr stimmen.

use std::collections::HashMap;

use crate::entry::{Entry, EntryId, Location};
use crate::playlist::Playlist;

/// Höchstzahl der Schritte je Playlist (Rückgängig).
pub const MAX_STEPS: usize = 50;

/// Obergrenze des geschätzten Speichers der Schritte je Playlist (Rückgängig und
/// Wiederholen zusammen).
pub const MAX_BYTES: usize = 64 << 20;

/// Art einer Änderung (für Anzeige und Tests).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditKind {
    /// Hinzufügen, Einfügen, Einfügen aus der Zwischenablage
    Add,
    /// Entfernen (ausgewählte, fehlende, doppelte, alle)
    Remove,
    /// Verschieben (Ziehen)
    Move,
    /// Sortieren, Umkehren, Mischen
    Sort,
    /// Playlist umbenennen
    Rename,
    /// Playlist löschen
    DeletePlaylist,
}

/// Inhalt eines Schritts: was beim Anwenden zu tun ist.
#[derive(Debug, Clone)]
pub(crate) enum Change {
    /// Einträge an den Stellen `take` (im Zustand vorher, aufsteigend) herausnehmen, dann
    /// `put` an ihren Stellen (im Zustand nachher, aufsteigend) einsetzen.
    Splice {
        take: Vec<usize>,
        put: Vec<(usize, Entry)>,
    },
    /// Einträge in diese Reihenfolge bringen (gleiche Menge von Kennungen).
    Order(Vec<EntryId>),
    /// Name setzen.
    Rename(String),
    /// Gelöschte Playlist an Stelle `index` wieder einfügen (Schritt in der Playlist, die
    /// danach angezeigt wurde).
    Restore { list: Box<Playlist>, index: usize },
    /// Diese Playlist löschen (Wiederholen nach dem Wiederherstellen).
    DeleteSelf,
}

#[derive(Debug, Clone)]
pub(crate) struct Step {
    pub kind: EditKind,
    pub change: Change,
    bytes: usize,
}

impl Step {
    pub fn new(kind: EditKind, change: Change) -> Step {
        let bytes = change_bytes(&change);
        Step {
            kind,
            change,
            bytes,
        }
    }
}

fn opt(s: &Option<String>) -> usize {
    s.as_ref().map_or(0, String::capacity)
}

/// Geschätzter Speicher eines Eintrags.
pub(crate) fn entry_bytes(e: &Entry) -> usize {
    let loc = match &e.location {
        Some(Location::File(p)) => p.as_os_str().len(),
        Some(Location::Url(u)) => u.capacity(),
        None => 0,
    };
    std::mem::size_of::<Entry>()
        + loc
        + opt(&e.title)
        + opt(&e.artist)
        + opt(&e.album)
        + opt(&e.genre)
        + opt(&e.date)
        + opt(&e.album_artist)
        + opt(&e.composer)
        + opt(&e.publisher)
        + e.cue_sheet.as_ref().map_or(0, |p| p.as_os_str().len())
}

fn playlist_bytes(p: &Playlist) -> usize {
    p.entries().iter().map(entry_bytes).sum::<usize>() + p.history.bytes
}

fn change_bytes(c: &Change) -> usize {
    std::mem::size_of::<Step>()
        + match c {
            Change::Splice { take, put } => {
                take.len() * 8 + put.iter().map(|(_, e)| 8 + entry_bytes(e)).sum::<usize>()
            }
            Change::Order(ids) => ids.len() * 8,
            Change::Rename(n) => n.capacity(),
            Change::Restore { list, .. } => playlist_bytes(list),
            Change::DeleteSelf => 0,
        }
}

/// Verlauf einer Playlist.
#[derive(Debug, Clone, Default)]
pub struct History {
    undo: Vec<Step>,
    redo: Vec<Step>,
    bytes: usize,
}

impl History {
    /// Gibt es einen Schritt zum Rückgängigmachen?
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// Gibt es einen Schritt zum Wiederholen?
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Art des nächsten Rückgängig-Schritts.
    pub fn undo_kind(&self) -> Option<EditKind> {
        self.undo.last().map(|s| s.kind)
    }

    /// Art des nächsten Wiederholen-Schritts.
    pub fn redo_kind(&self) -> Option<EditKind> {
        self.redo.last().map(|s| s.kind)
    }

    /// Anzahl der Schritte (Rückgängig, Wiederholen).
    pub fn len(&self) -> (usize, usize) {
        (self.undo.len(), self.redo.len())
    }

    /// Geschätzter Speicher aller Schritte in Byte.
    pub fn bytes(&self) -> usize {
        self.bytes
    }

    pub fn clear(&mut self) {
        *self = History::default();
    }

    /// Neue Änderung: Wiederholen verfällt.
    pub(crate) fn record(&mut self, step: Step) {
        for s in self.redo.drain(..) {
            self.bytes -= s.bytes;
        }
        self.push_undo(step);
    }

    /// Schritt oben auf Rückgängig legen (ohne Wiederholen zu leeren) und die Grenzen
    /// einhalten.
    pub(crate) fn push_undo(&mut self, step: Step) {
        self.bytes += step.bytes;
        self.undo.push(step);
        self.trim();
    }

    pub(crate) fn push_redo(&mut self, step: Step) {
        self.bytes += step.bytes;
        self.redo.push(step);
        self.trim();
    }

    pub(crate) fn pop_undo(&mut self) -> Option<Step> {
        let s = self.undo.pop()?;
        self.bytes -= s.bytes;
        Some(s)
    }

    pub(crate) fn pop_redo(&mut self) -> Option<Step> {
        let s = self.redo.pop()?;
        self.bytes -= s.bytes;
        Some(s)
    }

    /// Älteste Schritte verwerfen: erst Rückgängig über [`MAX_STEPS`], dann nach Speicher
    /// (Rückgängig vor Wiederholen); der jüngste Schritt bleibt immer.
    fn trim(&mut self) {
        while self.undo.len() > MAX_STEPS {
            let s = self.undo.remove(0);
            self.bytes -= s.bytes;
        }
        while self.redo.len() > MAX_STEPS {
            let s = self.redo.remove(0);
            self.bytes -= s.bytes;
        }
        while self.bytes > MAX_BYTES && self.undo.len() + self.redo.len() > 1 {
            let s = if self.undo.len() > 1 || self.redo.is_empty() {
                self.undo.remove(0)
            } else {
                self.redo.remove(0)
            };
            self.bytes -= s.bytes;
        }
    }
}

/// Wendet `Splice` auf `entries` an; liefert das Ergebnis und den umgekehrten Schritt.
/// Laufzeit linear in der Länge der Playlist.
pub(crate) fn apply_splice(
    entries: Vec<Entry>,
    take: Vec<usize>,
    put: Vec<(usize, Entry)>,
) -> (Vec<Entry>, Change) {
    let n_after = entries.len() - take.len() + put.len();
    let mut taken: Vec<(usize, Entry)> = Vec::with_capacity(take.len());
    let mut rest: Vec<Entry> = Vec::with_capacity(entries.len() - take.len());
    let mut t = take.iter().peekable();
    for (i, e) in entries.into_iter().enumerate() {
        if t.peek() == Some(&&i) {
            t.next();
            taken.push((i, e));
        } else {
            rest.push(e);
        }
    }
    let put_at: Vec<usize> = put.iter().map(|(i, _)| *i).collect();
    let mut out: Vec<Entry> = Vec::with_capacity(n_after);
    let mut rest = rest.into_iter();
    let mut put = put.into_iter().peekable();
    while out.len() < n_after {
        if put.peek().is_some_and(|(i, _)| *i == out.len()) {
            let (_, e) = put.next().unwrap_or_default();
            out.push(e);
        } else if let Some(e) = rest.next() {
            out.push(e);
        } else if let Some((_, e)) = put.next() {
            // Stelle hinter dem Ende (sollte nicht vorkommen): anhängen
            out.push(e);
        } else {
            break;
        }
    }
    out.extend(rest);
    (
        out,
        Change::Splice {
            take: put_at,
            put: taken,
        },
    )
}

/// Bringt `entries` in die Reihenfolge `order`; liefert das Ergebnis und die bisherige
/// Reihenfolge. Einträge ohne Platz in `order` bleiben am Ende (sollte nicht vorkommen).
pub(crate) fn apply_order(entries: Vec<Entry>, order: &[EntryId]) -> (Vec<Entry>, Vec<EntryId>) {
    let before: Vec<EntryId> = entries.iter().map(|e| e.id).collect();
    let mut by_id: HashMap<EntryId, Entry> = entries.into_iter().map(|e| (e.id, e)).collect();
    let mut out: Vec<Entry> = Vec::with_capacity(by_id.len());
    for id in order {
        if let Some(e) = by_id.remove(id) {
            out.push(e);
        }
    }
    if !by_id.is_empty() {
        // Rest in der bisherigen Reihenfolge
        for id in &before {
            if let Some(e) = by_id.remove(id) {
                out.push(e);
            }
        }
    }
    (out, before)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(ids: &[u64]) -> Vec<Entry> {
        ids.iter()
            .map(|&i| Entry {
                id: EntryId(i),
                ..Default::default()
            })
            .collect()
    }

    fn ids(v: &[Entry]) -> Vec<u64> {
        v.iter().map(|e| e.id.0).collect()
    }

    #[test]
    fn splice_and_inverse() {
        let v = list(&[1, 2, 3, 4, 5]);
        // 2 und 4 heraus, 9 an Stelle 0 und 8 an Stelle 3 hinein
        let (v, inv) = apply_splice(
            v,
            vec![1, 3],
            vec![(0, list(&[9])[0].clone()), (3, list(&[8])[0].clone())],
        );
        assert_eq!(ids(&v), vec![9, 1, 3, 8, 5]);
        let Change::Splice { take, put } = inv else {
            panic!()
        };
        let (v, _) = apply_splice(v, take, put);
        assert_eq!(ids(&v), vec![1, 2, 3, 4, 5]);
    }

    #[test]
    fn order_and_inverse() {
        let v = list(&[1, 2, 3]);
        let (v, before) = apply_order(v, &[EntryId(3), EntryId(1), EntryId(2)]);
        assert_eq!(ids(&v), vec![3, 1, 2]);
        let (v, _) = apply_order(v, &before);
        assert_eq!(ids(&v), vec![1, 2, 3]);
    }

    #[test]
    fn limits_drop_oldest() {
        let mut h = History::default();
        for i in 0..(MAX_STEPS + 10) {
            h.record(Step::new(EditKind::Rename, Change::Rename(format!("n{i}"))));
        }
        assert_eq!(h.len(), (MAX_STEPS, 0));
        // nach Speicher: ein großer Schritt verdrängt die übrigen, bleibt selbst
        let big = Change::Order(vec![EntryId(1); MAX_BYTES / 8 + 1]);
        h.record(Step::new(EditKind::Sort, big));
        assert_eq!(h.len(), (1, 0));
        assert_eq!(h.undo_kind(), Some(EditKind::Sort));
        assert!(h.bytes() > MAX_BYTES);
        h.clear();
        assert_eq!((h.len(), h.bytes()), ((0, 0), 0));
    }
}
