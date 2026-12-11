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
