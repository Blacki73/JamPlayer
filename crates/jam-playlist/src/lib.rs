//! Playlists, Warteschlange, Lesezeichen und Playlist-Formate (M3U/M3U8, PLS, XSPF, CUE).
//!
//! Das AIMP-eigene Playlist-Format folgt, sobald eine Spec vorliegt (docs/spec).
#![forbid(unsafe_code)]

pub mod entry;
pub mod formats;
pub mod playlist;
pub mod text;

pub use entry::{Entry, EntryId, Location, Range};
pub use playlist::{Error, Playlist, PlaylistId, PlaylistSet, SortKey};
