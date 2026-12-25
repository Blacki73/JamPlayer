//! Lesezeichen anlegen, benennen und entfernen (BUG-033, 0.14.2: BUG-100–102, W-3).
//!
//! - **Name:** Podcast-Folge „Folgentitel – Podcast“ (aus den Abos bzw. dem Eintrag der
//!   Playlist „Podcasts“), Radiosender der Titel des Eintrags (Sendername), sonst wie bisher
//!   der Anzeigename des Titels.
//! - **Art:** Datei, Podcast oder Radio; gespeichert in der Sitzung.
//! - **Entfernen:** im Lesezeichen-Menü (Untermenü „Lesezeichen entfernen“) und im Reiter
//!   „Lesezeichen“ der Bibliothek (Entf, Kontextmenü, mit Nachfrage) [UNBESTÄTIGT,
//!   Rückfrage 541].
//! - **Ältere Lesezeichen** mit dem letzten Teil der Adresse als Namen bekommen beim Laden
//!   den Namen wie oben, wenn die Angaben dafür vorhanden sind.

use std::path::{Path, PathBuf};

use jam_playlist::{BookmarkKind, Location};

use super::pcctl::PODCAST_PLAYLIST;
use super::FormWindow;

/// Name einer Podcast-Folge im Lesezeichen.
fn episode_name(title: &str, podcast: &str) -> String {
    match (title.trim(), podcast.trim()) {
        (t, "") => t.to_owned(),
        ("", p) => p.to_owned(),
        (t, p) => format!("{t} – {p}"),
    }
}

/// Ort als Pfad (Adressen wie bei der Wiedergabe als Pfad mit der Adresse).
fn location_path(loc: &Location) -> PathBuf {
    match loc {
        Location::File(p) => p.clone(),
        Location::Url(u) => PathBuf::from(u),
    }
}

/// Name, den ältere Versionen für Adressen vergaben (letzter Teil der Adresse bzw. die ganze).
fn is_address_name(name: &str, loc: &Location) -> bool {
    let p = location_path(loc);
    let last = p.file_name().map(|n| n.to_string_lossy().into_owned());
    let stem = Path::new(last.as_deref().unwrap_or_default())
        .file_stem()
        .map(|n| n.to_string_lossy().into_owned());
    name == p.to_string_lossy() || Some(name) == last.as_deref() || Some(name) == stem.as_deref()
}

/// Kennzeichen der Art (W-3): im Lesezeichen-Menü rechts, in der Bibliothek Spalte „Labels“.
pub fn kind_label(kind: BookmarkKind) -> &'static str {
    match kind {
        BookmarkKind::File => crate::i18n::tr("bookmark.kind.file"),
        BookmarkKind::Podcast => crate::i18n::tr("bookmark.kind.podcast"),
        BookmarkKind::Radio => crate::i18n::tr("bookmark.kind.radio"),
    }
}

impl FormWindow {
    /// Name und Art eines Lesezeichens auf `loc`, soweit bekannt: Podcast-Folge (Abo bzw.
    /// Playlist „Podcasts“) oder Radiosender (Adresse mit Titel im Eintrag).
    pub(super) fn bookmark_label(&self, loc: &Location) -> Option<(String, BookmarkKind)> {
        if let Some(lib) = self.pc.lib.as_ref() {
            if let Some((k, g)) = lib.locate(&location_path(loc)) {
                let s = &lib.subs[k];
                if let Some(e) = s.episodes.iter().find(|e| e.guid == g) {
                    return Some((episode_name(&e.title, s.name()), BookmarkKind::Podcast));
                }
            }
        }
        let s = &self.live.as_ref()?.session;
        let mut found = None;
        for list in s.playlists.all() {
            let Some(e) = list
                .entries()
                .iter()
                .find(|e| e.location.as_ref() == Some(loc))
            else {
                continue;
            };
            let title = e.title.as_deref().unwrap_or_default();
            if list.name == PODCAST_PLAYLIST && list.smart.is_none() {
                let podcast = e.album.as_deref().unwrap_or_default();
                if !title.trim().is_empty() || !podcast.trim().is_empty() {
                    return Some((episode_name(title, podcast), BookmarkKind::Podcast));
                }
            }
            if found.is_none() && matches!(loc, Location::Url(_)) && !title.trim().is_empty() {
                found = Some((title.trim().to_owned(), BookmarkKind::Radio));
            }
        }
        found
    }

    /// „Lesezeichen hinzufügen“: an der Stelle des hörbaren Titels, mit Name und Art.
    pub(super) fn add_bookmark_here(&mut self) -> bool {
        let loc = self.live.as_ref().and_then(|l| {
            let (item, _) = l.session.now_playing()?;
            l.session
                .playlists
                .get(item.playlist)?
                .get(item.entry)?
                .location
                .clone()
        });
        let label = loc.as_ref().and_then(|l| self.bookmark_label(l));
        let Some(live) = self.live.as_mut() else {
            return false;
        };
        match label {
            Some((name, kind)) => live.session.add_bookmark_as(Some(name), Some(kind)),
            None => live.session.add_bookmark(None),
        }
    }

    /// Lesezeichen mit den Nummern `indices` entfernen; Zahl der entfernten (BUG-102).
    pub fn remove_bookmarks(&mut self, indices: &[usize]) -> usize {
        let Some(live) = self.live.as_mut() else {
            return 0;
        };
        let mut v = indices.to_vec();
        v.sort_unstable();
        v.dedup();
        let n = v
            .iter()
            .rev()
            .filter(|&&k| live.session.bookmarks.remove(k).is_some())
            .count();
        if n > 0 {
            self.forms.ml.invalidate();
            self.update();
        }
        n
    }

    /// Lesezeichen `indices` als Einträge an die angezeigte Playlist anhängen (Bibliothek,
    /// „Zur Playlist hinzufügen“); Zahl der neuen Einträge.
    pub(super) fn append_bookmarks(&mut self, indices: &[usize]) -> usize {
        let Some(live) = self.live.as_mut() else {
            return 0;
        };
        let s = &mut live.session;
        let entries: Vec<jam_playlist::Entry> = indices
            .iter()
            .filter_map(|&k| s.bookmarks.all().get(k))
            .map(|b| jam_playlist::Entry {
                location: Some(b.location.clone()),
                range: b.range,
                title: Some(b.name.clone()),
                ..Default::default()
            })
            .collect();
        let n = super::append_entries(s, entries);
        if n > 0 {
            s.refresh();
            self.update();
        }
        n
    }

    /// Ältere Lesezeichen mit Adressnamen (BUG-100/101) bzw. ohne gespeicherte Art: Name
    /// und Art aus den vorhandenen Angaben. `true` bei Änderung.
    pub(super) fn improve_bookmarks(&mut self) -> bool {
        let Some(live) = self.live.as_ref() else {
            return false;
        };
        let fixes: Vec<(usize, Option<String>, BookmarkKind)> = live
            .session
            .bookmarks
            .all()
            .iter()
            .enumerate()
            .filter_map(|(k, b)| {
                let (name, kind) = self.bookmark_label(&b.location)?;
                let rename = is_address_name(&b.name, &b.location) && name != b.name;
                (rename || kind != b.kind).then(|| (k, rename.then_some(name), kind))
            })
            .collect();
        if fixes.is_empty() {
            return false;
        }
        let Some(live) = self.live.as_mut() else {
            return false;
        };
        for (k, name, kind) in fixes {
            if let Some(name) = name {
                live.session.bookmarks.rename(k, name);
            }
            live.session.bookmarks.set_kind(k, kind);
        }
        self.forms.ml.invalidate();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn address_names_and_episode_names() {
        let url = Location::Url("http://127.0.0.1:9/regc-90s-mp3-192-2459421".into());
        assert!(is_address_name("regc-90s-mp3-192-2459421", &url));
        assert!(!is_address_name("Sender 90s", &url));
        let mp3 = Location::Url("http://127.0.0.1:9/feed/folge-12.mp3?x=1".into());
        assert!(is_address_name("folge-12.mp3?x=1", &mp3));
        let file = Location::File("/m/lied.flac".into());
        assert!(is_address_name("lied", &file));
        assert!(is_address_name("lied.flac", &file));
        assert_eq!(
            episode_name("Folge 12", "Mein Podcast"),
            "Folge 12 – Mein Podcast"
        );
        assert_eq!(episode_name("Folge 12", " "), "Folge 12");
    }

    /// BUG-100/101: ältere Lesezeichen mit dem letzten Teil der Adresse als Namen bekommen
    /// beim Laden Sendernamen bzw. „Folge – Podcast“ und ihre Art; eigene Namen bleiben.
    #[test]
    fn loading_improves_address_named_bookmarks() {
        use jam_playlist::{Bookmark, Entry};
        let radio = "http://127.0.0.1:9/regc-90s90srnb-mp3-192-2459421";
        let folge = "http://127.0.0.1:9/feed/folge-3.mp3";
        let other = "http://127.0.0.1:9/live/x";
        let (player, _pipe) = jam_audio::Player::offline(jam_core::AudioSpec::new(8000, 1));
        let mut s = jam_session::Session::new(player, 1);
        let d = s.playlists.create("Default");
        let p = s.playlists.create(PODCAST_PLAYLIST);
        let entry = |u: &str, t: &str, a: Option<&str>| Entry {
            location: Some(Location::Url(u.into())),
            title: Some(t.into()),
            album: a.map(Into::into),
            ..Default::default()
        };
        s.playlists
            .get_mut(d)
            .unwrap()
            .add([
                entry(radio, "Sender 90s R&B", None),
                entry(other, "Live", None),
            ])
            .unwrap();
        s.playlists
            .get_mut(p)
            .unwrap()
            .add([entry(folge, "Folge 3", Some("Mein Podcast"))])
            .unwrap();
        for (name, u) in [
            ("regc-90s90srnb-mp3-192-2459421", radio),
            ("folge-3.mp3", folge),
            ("Mein Name", other),
        ] {
            s.bookmarks.add(Bookmark {
                name: name.into(),
                location: Location::Url(u.into()),
                range: None,
                position: std::time::Duration::from_secs(5),
                kind: BookmarkKind::from_key(None, &Location::Url(u.into())),
            });
        }
        let (skin, _) = crate::skinwin::load_skin(&crate::testskin::acs5()).unwrap();
        let mut win = FormWindow::load(&skin, crate::skinwin::MAIN_FORM, "t".into()).unwrap();
        win.attach(s);
        let all: Vec<(String, BookmarkKind)> = win
            .live
            .as_ref()
            .unwrap()
            .session
            .bookmarks
            .all()
            .iter()
            .map(|b| (b.name.clone(), b.kind))
            .collect();
        assert_eq!(
            all,
            [
                ("Sender 90s R&B".to_owned(), BookmarkKind::Radio),
                ("Folge 3 – Mein Podcast".to_owned(), BookmarkKind::Podcast),
                ("Mein Name".to_owned(), BookmarkKind::Radio),
            ]
        );
        // Name und Art für neue Lesezeichen aus denselben Angaben
        assert_eq!(
            win.bookmark_label(&Location::Url(folge.into())),
            Some(("Folge 3 – Mein Podcast".to_owned(), BookmarkKind::Podcast))
        );
    }
}
