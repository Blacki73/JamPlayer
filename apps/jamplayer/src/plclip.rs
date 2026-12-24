//! Titel zwischen Playlists kopieren und verschieben (F6a, BUG-032).
//!
//! - Strg+C / Strg+X: gewählte Einträge in eine eigene Ablage (mit allen Angaben, auch
//!   Abschnitte von CUE-Dateien) und als Dateiliste (`text/uri-list`, RFC 2483) in die
//!   Zwischenablage des Desktops; Strg+X entfernt sie danach (in intelligenten Playlists:
//!   ausblenden).
//! - Strg+V: fügt die Einträge in der angezeigten Playlist nach dem fokussierten Eintrag ein,
//!   ohne Fokus am Ende (Antwort 413). Liegt in der Zwischenablage des
//!   Desktops inzwischen etwas anderes, gelten dessen Dateien bzw. Adressen (eine je Zeile,
//!   `file://`-Adressen oder Pfade) [UNBESTÄTIGT, Rückfrage 413].
//! - Ziehen auf eine Registerkarte (`prvPlaylistManager.Action`): verschieben, mit Strg
//!   kopieren.
//!
//! In intelligente Playlists wird nichts eingefügt (sie füllen sich selbst, W5).

use std::path::PathBuf;

use jam_playlist::{Entry, Location, PlaylistId};
use jam_render::window::Reaction;

use super::{shown_playlist, Command, FormWindow};

/// Eigene Ablage: Einträge und der Text, der dazu in die Zwischenablage ging.
#[derive(Debug, Clone, Default)]
pub struct PlClip {
    pub entries: Vec<Entry>,
    pub text: String,
}

/// Zeilen einer `text/uri-list` bzw. Pfadliste als Dateien bzw. Adressen; Kommentare (`#`)
/// und leere Zeilen fallen weg.
pub fn parse_uri_list(text: &str) -> Vec<PathBuf> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| {
            if let Some(rest) = l.strip_prefix("file://") {
                // `file:///pfad` bzw. `file://localhost/pfad`
                let path = rest.strip_prefix("localhost").unwrap_or(rest);
                path.starts_with('/')
                    .then(|| PathBuf::from(percent_decode(path)))
            } else if l.starts_with('/') || l.contains("://") {
                Some(PathBuf::from(l))
            } else {
                None
            }
        })
        .collect()
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            let hex = |c: u8| char::from(c).to_digit(16);
            if let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2])) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `text/uri-list` der Einträge (Dateien als `file://`, Adressen unverändert).
pub fn uri_list(entries: &[Entry]) -> String {
    entries
        .iter()
        .filter_map(|e| match e.location.as_ref()? {
            Location::File(p) => Some(jam_desktop::file_url(p)),
            Location::Url(u) => Some(u.clone()),
        })
        .map(|l| format!("{l}\r\n"))
        .collect()
}

impl FormWindow {
    /// Gewählte Einträge der angezeigten Playlist (0-basiert, aufsteigend).
    fn selected_entries(&self) -> Vec<usize> {
        self.list_form()
            .key_playlist_ui()
            .map(|u| u.selected_items())
            .unwrap_or_default()
    }

    /// Einträge `ks` der Playlist `pid`.
    fn entries_of(&self, pid: PlaylistId, ks: &[usize]) -> Vec<Entry> {
        let Some(list) = self
            .live
            .as_ref()
            .and_then(|l| l.session.playlists.get(pid))
        else {
            return Vec::new();
        };
        ks.iter()
            .filter_map(|&k| list.entries().get(k).cloned())
            .collect()
    }

    /// Strg+C bzw. Strg+X (`cut`): gewählte Einträge in die Ablage. Liefert, ob etwas
    /// kopiert wurde.
    pub fn pl_copy(&mut self, cut: bool) -> Reaction {
        let mut r = Reaction::default();
        let ks = self.selected_entries();
        let Some(pid) = self.live.as_ref().and_then(|l| shown_playlist(&l.session)) else {
            return r;
        };
        let entries = self.entries_of(pid, &ks);
        if entries.is_empty() {
            return r;
        }
        let text = uri_list(&entries);
        if !self.search_clip.local_only {
            jam_desktop::clipboard::copy_typed(&text, "text/uri-list");
        }
        self.pl_clip = PlClip { entries, text };
        if cut {
            self.commands.push(Command::RemoveEntries(ks));
            self.run_commands(&mut r);
            r.redraw |= self.update();
        }
        r
    }

    /// Strg+V: Einträge der Ablage (bzw. Dateien aus der Zwischenablage des Desktops) an die
    /// angezeigte Playlist anhängen.
    pub fn pl_paste(&mut self) -> Reaction {
        let mut r = Reaction::default();
        let desktop = if self.search_clip.local_only {
            None
        } else {
            jam_desktop::clipboard::paste()
        };
        let own = desktop
            .as_deref()
            .is_none_or(|t| t.trim().is_empty() || t == self.pl_clip.text);
        if own && !self.pl_clip.entries.is_empty() {
            let Some(pid) = self.live.as_ref().and_then(|l| shown_playlist(&l.session)) else {
                return r;
            };
            let at = self
                .list_form()
                .key_playlist_ui()
                .and_then(|u| u.focused_item())
                .map(|k| k + 1);
            r.redraw = self.pl_insert(pid, at, self.pl_clip.entries.clone());
        } else if let Some(t) = desktop {
            let paths = parse_uri_list(&t);
            if !paths.is_empty() {
                r.redraw = self.add_paths(&paths) > 0;
            }
        }
        r
    }

    /// Einträge in Playlist `pid` an Position `at` einfügen (`None` = am Ende; nicht in
    /// intelligente). Liefert, ob etwas hinzukam.
    fn pl_insert(&mut self, pid: PlaylistId, at: Option<usize>, entries: Vec<Entry>) -> bool {
        let Some(live) = self.live.as_mut() else {
            return false;
        };
        let s = &mut live.session;
        if s.playlists.get(pid).is_some_and(|p| p.smart.is_some()) {
            eprintln!("{}", crate::i18n::tr("smart.locked"));
            return false;
        }
        let Ok(list) = s.playlists.get_mut(pid) else {
            return false;
        };
        let at = at.unwrap_or(list.entries().len());
        let ok = list.insert(at, entries).is_ok_and(|ids| !ids.is_empty());
        s.refresh();
        self.update();
        ok
    }

    /// Einträge `ks` der angezeigten Playlist auf Registerkarte `tab` gezogen: dorthin
    /// verschieben bzw. kopieren (`copy`). Liefert, ob sich etwas änderte.
    pub fn pl_drop_on_tab(&mut self, tab: usize, ks: &[usize], copy: bool) -> Reaction {
        let mut r = Reaction::default();
        let Some(live) = self.live.as_ref() else {
            return r;
        };
        let s = &live.session;
        let (Some(from), Some(to)) = (shown_playlist(s), s.playlists.all().get(tab).map(|p| p.id))
        else {
            return r;
        };
        if from == to {
            return r;
        }
        let entries = self.entries_of(from, ks);
        if entries.is_empty() || !self.pl_insert(to, None, entries) {
            return r;
        }
        r.redraw = true;
        if !copy {
            self.commands.push(Command::RemoveEntries(ks.to_vec()));
            self.run_commands(&mut r);
            r.redraw |= self.update();
        }
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uri_lists() {
        let e = [
            Entry::file("/musik/a b/1 – Eins.flac"),
            Entry {
                location: Some(Location::Url("http://127.0.0.1:8000/strom".into())),
                ..Default::default()
            },
        ];
        let t = uri_list(&e);
        assert!(t.starts_with("file:///musik/a%20b/"), "{t}");
        assert!(t.ends_with("http://127.0.0.1:8000/strom\r\n"), "{t}");
        assert_eq!(
            parse_uri_list(&format!("# Kommentar\r\n{t}\r\n/tmp/x.mp3\nkein pfad")),
            [
                PathBuf::from("/musik/a b/1 – Eins.flac"),
                PathBuf::from("http://127.0.0.1:8000/strom"),
                PathBuf::from("/tmp/x.mp3"),
            ]
        );
        assert_eq!(
            parse_uri_list("file://localhost/a%C3%A4"),
            [PathBuf::from("/aä")]
        );
    }
}
