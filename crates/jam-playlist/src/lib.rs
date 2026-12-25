//! Playlists, Warteschlange, Lesezeichen und Playlist-Formate (M3U/M3U8, PLS, XSPF, CUE).
//!
//! Das AIMP-eigene Playlist-Format folgt, sobald eine Spec vorliegt (docs/spec).
#![forbid(unsafe_code)]

pub mod bookmarks;
pub mod date;
pub mod entry;
pub mod formats;
pub mod order;
pub mod playlist;
pub mod text;
pub mod undo;

pub use bookmarks::{Bookmark, BookmarkKind, Bookmarks};
pub use entry::{Entry, EntryId, Location, Range};
pub use order::{Advance, ItemRef, Navigator, PlayMode, Repeat};
pub use playlist::{Error, Playlist, PlaylistId, PlaylistSet, SortKey, Undone};
pub use undo::EditKind;
