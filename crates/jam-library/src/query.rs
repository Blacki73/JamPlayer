//! Abfragen für die Musikbibliothek (W2) und intelligente Playlists (W5): Gruppen, Suche ohne
//! Groß-/Kleinschreibung, Filter und Sortierung. Alles läuft im Speicher über vorberechnete
//! kleingeschriebene Schlüssel.

use std::cmp::Ordering;
use std::collections::HashMap;

use crate::db::Library;
use crate::model::Track;

/// Gruppierung.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GroupBy {
    /// Interpret (Tag `artist`)
    Artist,
    /// Album-Interpret, sonst Interpret
    AlbumArtist,
    Album,
    Genre,
    /// Jahr (erste vier Ziffern des Datums)
    Year,
    /// Ordner der Datei
    Folder,
}

/// Eine Gruppe: Schlüssel (kleingeschrieben, leer = ohne Angabe), Anzeige, Umfang.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub key: String,
    /// Text wie im ersten gefundenen Tag (leer = ohne Angabe)
    pub label: String,
    pub count: usize,
    pub duration_ms: u64,
}

/// Sortierschlüssel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortKey {
    Title,
    Artist,
    Album,
    AlbumArtist,
    Genre,
    Year,
    TrackNumber,
    Duration,
    Path,
    Added,
    LastPlayed,
    PlayCount,
    Rating,
}

/// Sortierung nach `key`, absteigend wenn `descending`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sort {
    pub key: SortKey,
    pub descending: bool,
}

impl Sort {
    pub fn asc(key: SortKey) -> Sort {
        Sort {
            key,
            descending: false,
        }
    }

    pub fn desc(key: SortKey) -> Sort {
        Sort {
            key,
            descending: true,
        }
    }
}

/// Filter; leere bzw. `None`-Felder schränken nicht ein. Zeiten in Unix-Sekunden.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filter {
    /// Suchtext: alle Wörter müssen in Titel, Interpret, Album, Album-Interpret, Genre, Jahr
    /// oder Dateiname vorkommen (Groß-/Kleinschreibung egal).
    pub text: String,
    /// Nur Titel in diesen Gruppen (Schlüssel wie in [`Group::key`]).
    pub within: Vec<(GroupBy, String)>,
    pub min_rating: Option<u8>,
    pub max_rating: Option<u8>,
    pub added_since: Option<i64>,
    pub added_before: Option<i64>,
    pub min_plays: Option<u32>,
    pub max_plays: Option<u32>,
    /// zuletzt gespielt ab
    pub played_since: Option<i64>,
    /// seit diesem Zeitpunkt nicht gespielt (auch nie gespielt)
    pub not_played_since: Option<i64>,
}

fn group_key(t: &Track, by: GroupBy) -> &str {
    let k = &t.keys;
    match by {
        GroupBy::Artist => &k.artist,
        GroupBy::AlbumArtist => &k.album_artist,
        GroupBy::Album => &k.album,
        GroupBy::Genre => &k.genre,
        GroupBy::Year => &k.year,
        GroupBy::Folder => &k.folder,
    }
}

fn group_label(t: &Track, by: GroupBy) -> String {
    let s = match by {
        GroupBy::Artist => t.tags.artist.clone(),
        GroupBy::AlbumArtist => t.album_artist_or_artist().to_owned(),
        GroupBy::Album => t.tags.album.clone(),
        GroupBy::Genre => t.tags.genre.clone(),
        GroupBy::Year => t.keys.year.clone(),
        GroupBy::Folder => crate::model::folder_of(&t.path),
    };
    s.trim().to_owned()
}

impl Filter {
    /// Nur Suchtext.
    pub fn text(s: &str) -> Filter {
        Filter {
            text: s.to_owned(),
            ..Filter::default()
        }
    }

    /// Trifft der Filter auf `t` zu? `terms`: kleingeschriebene Suchwörter.
    fn matches(&self, t: &Track, terms: &[String]) -> bool {
        let s = &t.stats;
        let within = self.within.iter().all(|(by, key)| group_key(t, *by) == key);
        !t.unindexed
            && within
            && self.min_rating.is_none_or(|r| s.rating >= r)
            && self.max_rating.is_none_or(|r| s.rating <= r)
            && self.added_since.is_none_or(|a| s.added >= a)
            && self.added_before.is_none_or(|a| s.added < a)
            && self.min_plays.is_none_or(|n| s.play_count >= n)
            && self.max_plays.is_none_or(|n| s.play_count <= n)
            && self
                .played_since
                .is_none_or(|p| s.last_played.is_some_and(|l| l >= p))
            && self
                .not_played_since
                .is_none_or(|p| s.last_played.is_none_or(|l| l < p))
            && terms.iter().all(|w| t.keys.haystack.contains(w.as_str()))
    }

    fn terms(&self) -> Vec<String> {
        self.text
            .to_lowercase()
            .split_whitespace()
            .map(str::to_owned)
            .collect()
    }
}

pub(crate) fn cmp_by(a: &Track, b: &Track, key: SortKey) -> Ordering {
    let (x, y) = (&a.keys, &b.keys);
    match key {
        SortKey::Title => x.title.cmp(&y.title),
        SortKey::Artist => x.artist.cmp(&y.artist),
        SortKey::Album => x.album.cmp(&y.album),
        SortKey::AlbumArtist => x.album_artist.cmp(&y.album_artist),
        SortKey::Genre => x.genre.cmp(&y.genre),
        SortKey::Year => x.year.cmp(&y.year),
        SortKey::TrackNumber => a.tags.track.cmp(&b.tags.track),
        SortKey::Duration => a.duration_ms.cmp(&b.duration_ms),
        SortKey::Path => a.path.cmp(&b.path),
        SortKey::Added => a.stats.added.cmp(&b.stats.added),
        SortKey::LastPlayed => a.stats.last_played.cmp(&b.stats.last_played),
        SortKey::PlayCount => a.stats.play_count.cmp(&b.stats.play_count),
        SortKey::Rating => a.stats.rating.cmp(&b.stats.rating),
    }
}

impl Library {
    /// Titel, die `filter` erfüllen, sortiert nach `sort` (danach nach Pfad).
    pub fn query(&self, filter: &Filter, sort: &[Sort]) -> Vec<&Track> {
        let terms = filter.terms();
        let mut v: Vec<&Track> = self
            .tracks()
            .iter()
            .filter(|t| filter.matches(t, &terms))
            .collect();
        v.sort_by(|a, b| {
            for s in sort {
                let o = cmp_by(a, b, s.key);
                let o = if s.descending { o.reverse() } else { o };
                if o != Ordering::Equal {
                    return o;
                }
            }
            a.path.cmp(&b.path)
        });
        v
    }

    /// Gruppen nach `by` unter den Titeln, die `filter` erfüllen; nach Schlüssel sortiert,
    /// Titel ohne Angabe (leerer Schlüssel) zuletzt.
    pub fn groups(&self, by: GroupBy, filter: &Filter) -> Vec<Group> {
        let terms = filter.terms();
        let mut map: HashMap<&str, Group> = HashMap::new();
        for t in self.tracks().iter().filter(|t| filter.matches(t, &terms)) {
            let key = group_key(t, by);
            let g = map.entry(key).or_insert_with(|| Group {
                key: key.to_owned(),
                label: group_label(t, by),
                count: 0,
                duration_ms: 0,
            });
            g.count += 1;
            g.duration_ms += t.duration_ms.unwrap_or(0);
        }
        let mut v: Vec<Group> = map.into_values().collect();
        v.sort_by(|a, b| {
            a.key
                .is_empty()
                .cmp(&b.key.is_empty())
                .then_with(|| a.key.cmp(&b.key))
        });
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Scanned, Tags};
    use std::path::{Path, PathBuf};

    fn add(lib: &mut Library, path: &str, artist: &str, album: &str, year: &str, n: u32) {
        lib.apply_scanned(
            Scanned {
                path: PathBuf::from(path),
                size: 1,
                mtime_ns: 1,
                fingerprint: lib.len() as u64,
                format: None,
                duration_ms: Some(1000 * u64::from(n)),
                tags: Tags {
                    title: format!("Lied {n}"),
                    artist: artist.into(),
                    album: album.into(),
                    genre: "Rock".into(),
                    year: year.into(),
                    track: Some(n),
                    ..Tags::default()
                },
                cover: Default::default(),
                rating: 0,
            },
            i64::from(n) * 10,
        );
    }

    fn lib() -> Library {
        let mut l = Library::new();
        add(&mut l, "/m/abba/1.mp3", "ABBA", "Gold", "1992-09-21", 2);
        add(&mut l, "/m/abba/2.mp3", "Abba", "Gold", "1992", 1);
        add(
            &mut l,
            "/m/beatles/1.mp3",
            "The Beatles",
            "Abbey Road",
            "1969",
            3,
        );
        add(&mut l, "/m/x/Ünbekannt.mp3", "", "", "", 4);
        l
    }

    fn paths(v: &[&Track]) -> Vec<String> {
        v.iter().map(|t| t.path.display().to_string()).collect()
    }

    #[test]
    fn groups_ignore_case_and_put_unknown_last() {
        let l = lib();
        let g = l.groups(GroupBy::Artist, &Filter::default());
        let keys: Vec<(&str, usize)> = g.iter().map(|g| (g.key.as_str(), g.count)).collect();
        assert_eq!(keys, [("abba", 2), ("the beatles", 1), ("", 1)]);
        assert_eq!(g[0].label, "ABBA");
        assert_eq!(g[0].duration_ms, 3000);
        let years: Vec<String> = l
            .groups(GroupBy::Year, &Filter::default())
            .into_iter()
            .map(|g| g.key)
            .collect();
        assert_eq!(years, ["1969", "1992", ""]);
        let folders = l.groups(GroupBy::Folder, &Filter::default());
        assert_eq!(folders.len(), 3);
        assert_eq!(folders[0].label, "/m/abba");
        // Unterbaum: Alben eines Interpreten
        let f = Filter {
            within: vec![(GroupBy::Artist, "abba".into())],
            ..Filter::default()
        };
        let albums = l.groups(GroupBy::Album, &f);
        assert_eq!(albums.len(), 1);
        assert_eq!((albums[0].label.as_str(), albums[0].count), ("Gold", 2));
        assert_eq!(l.groups(GroupBy::Genre, &Filter::default())[0].count, 4);
    }

    #[test]
    fn search_filter_sort() {
        let mut l = lib();
        // Wörter in beliebigen Feldern, ohne Groß-/Kleinschreibung, auch Dateiname
        assert_eq!(l.query(&Filter::text("abba GOLD"), &[]).len(), 2);
        assert_eq!(l.query(&Filter::text("abbey"), &[]).len(), 1);
        assert_eq!(l.query(&Filter::text("ünbekannt"), &[]).len(), 1);
        assert_eq!(l.query(&Filter::text("abba 1969"), &[]).len(), 0);
        // Sortierung: Album, dann Titelnummer
        let v = l.query(
            &Filter::default(),
            &[Sort::asc(SortKey::Album), Sort::asc(SortKey::TrackNumber)],
        );
        assert_eq!(
            paths(&v),
            [
                "/m/x/Ünbekannt.mp3",
                "/m/beatles/1.mp3",
                "/m/abba/2.mp3",
                "/m/abba/1.mp3"
            ]
        );
        let v = l.query(&Filter::default(), &[Sort::desc(SortKey::Duration)]);
        assert_eq!(v[0].path, Path::new("/m/x/Ünbekannt.mp3"));
        // Bewertung, Wiedergaben, hinzugefügt
        l.set_rating(Path::new("/m/abba/1.mp3"), 5);
        l.set_rating(Path::new("/m/beatles/1.mp3"), 3);
        l.record_play(Path::new("/m/beatles/1.mp3"), 1000);
        l.record_play(Path::new("/m/beatles/1.mp3"), 2000);
        let f = |f: Filter| paths(&l.query(&f, &[Sort::asc(SortKey::Path)]));
        assert_eq!(
            f(Filter {
                min_rating: Some(5),
                ..Filter::default()
            }),
            ["/m/abba/1.mp3"]
        );
        assert_eq!(
            f(Filter {
                min_rating: Some(1),
                max_rating: Some(4),
                ..Filter::default()
            }),
            ["/m/beatles/1.mp3"]
        );
        assert_eq!(
            f(Filter {
                max_plays: Some(0),
                ..Filter::default()
            })
            .len(),
            3
        );
        assert_eq!(
            f(Filter {
                played_since: Some(1500),
                ..Filter::default()
            }),
            ["/m/beatles/1.mp3"]
        );
        assert_eq!(
            f(Filter {
                not_played_since: Some(1500),
                ..Filter::default()
            })
            .len(),
            3
        );
        assert_eq!(
            f(Filter {
                added_since: Some(30),
                ..Filter::default()
            }),
            ["/m/beatles/1.mp3", "/m/x/Ünbekannt.mp3"]
        );
        let top = l.query(&Filter::default(), &[Sort::desc(SortKey::PlayCount)]);
        assert_eq!(top[0].stats.play_count, 2);
    }
}
