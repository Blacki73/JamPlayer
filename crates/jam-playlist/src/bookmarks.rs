//! Lesezeichen: Position in einem Titel merken.

use std::time::Duration;

use crate::entry::{Location, Range};

#[derive(Debug, Clone, PartialEq)]
pub struct Bookmark {
    pub name: String,
    pub location: Location,
    /// Abschnitt (CUE-Titel), in dem die Position liegt.
    pub range: Option<Range>,
    /// Position relativ zum Abschnittsbeginn.
    pub position: Duration,
    /// Art des Lesezeichens (W-3, 0.14.2).
    pub kind: BookmarkKind,
}

/// Art eines Lesezeichens: Datei, Podcast-Folge oder Radiosender (W-3, 0.14.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BookmarkKind {
    #[default]
    File,
    Podcast,
    Radio,
}

impl BookmarkKind {
    /// Kennwort für die Sitzungsdatei (`None` = Datei).
    pub fn key(self) -> Option<&'static str> {
        match self {
            BookmarkKind::File => None,
            BookmarkKind::Podcast => Some("podcast"),
            BookmarkKind::Radio => Some("radio"),
        }
    }

    /// Aus dem Kennwort der Sitzungsdatei; unbekannt bzw. fehlend: aus dem Ort (Adresse =
    /// Radio, sonst Datei).
    pub fn from_key(key: Option<&str>, location: &Location) -> Self {
        match key {
            Some("podcast") => BookmarkKind::Podcast,
            Some("radio") => BookmarkKind::Radio,
            _ if matches!(location, Location::Url(_)) => BookmarkKind::Radio,
            _ => BookmarkKind::File,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Bookmarks {
    items: Vec<Bookmark>,
}

impl Bookmarks {
    pub fn all(&self) -> &[Bookmark] {
        &self.items
    }

    pub fn add(&mut self, b: Bookmark) {
        self.items.push(b);
    }

    pub fn remove(&mut self, index: usize) -> Option<Bookmark> {
        (index < self.items.len()).then(|| self.items.remove(index))
    }

    /// Art setzen (W-3); `false`, wenn es `index` nicht gibt.
    pub fn set_kind(&mut self, index: usize, kind: BookmarkKind) -> bool {
        match self.items.get_mut(index) {
            Some(b) => {
                b.kind = kind;
                true
            }
            None => false,
        }
    }

    pub fn rename(&mut self, index: usize, name: impl Into<String>) -> bool {
        match self.items.get_mut(index) {
            Some(b) => {
                b.name = name.into();
                true
            }
            None => false,
        }
    }
}
