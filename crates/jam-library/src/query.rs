//! Abfragen für die Musikbibliothek (W2) und intelligente Playlists (W5): Gruppen, Suche ohne
//! Groß-/Kleinschreibung, Filter und Sortierung. Alles läuft im Speicher über vorberechnete,
//! geteilte kleingeschriebene Schlüssel; Titel und Dateiname werden direkt ohne
//! Groß-/Kleinschreibung verglichen (X1, mit schneller ASCII-Abkürzung).

use std::cmp::Ordering;
use std::collections::HashMap;

use crate::db::Library;
use crate::intern::{bytes_contain, bytes_contain_ci, cmp_ci, contains_ci, Sym};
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
    /// Nur Dateien unterhalb dieses Ordners (Musikordner, X6)
    pub under: Option<std::path::PathBuf>,
}

fn group_key(t: &Track, by: GroupBy) -> &Sym {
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
    let s: String = match by {
        GroupBy::Artist => t.tags.artist.to_string(),
        GroupBy::AlbumArtist => t.album_artist_or_artist().to_owned(),
        GroupBy::Album => t.tags.album.to_string(),
        GroupBy::Genre => t.tags.genre.to_string(),
        GroupBy::Year => t.keys.year.to_string(),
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
    fn matches(&self, t: &Track, terms: &[Term]) -> bool {
        let s = &t.stats;
        let within = self.within.iter().all(|(by, key)| group_key(t, *by) == key);
        !t.unindexed
            && within
            && self.under.as_ref().is_none_or(|u| t.path.starts_with(u))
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
            && terms.iter().all(|w| search_hit(t, w))
    }

    fn terms(&self) -> Vec<Term> {
        self.text
            .to_lowercase()
            .split_whitespace()
            .map(|w| Term {
                ascii: w.is_ascii(),
                // ohne Buchstaben: Groß-/Kleinschreibung spielt keine Rolle
                exact: !w.chars().any(char::is_alphabetic),
                w: w.to_owned(),
            })
            .collect()
    }
}

/// Ein kleingeschriebenes Suchwort mit vorab bestimmten Eigenschaften.
struct Term {
    w: String,
    ascii: bool,
    exact: bool,
}

impl Term {
    /// Kommt das Wort in `hay` vor (ohne Groß-/Kleinschreibung)?
    fn in_str(&self, hay: &str) -> bool {
        if self.exact {
            bytes_contain(hay.as_bytes(), self.w.as_bytes())
        } else {
            contains_ci(hay, &self.w)
        }
    }

    /// Kommt das Wort im kleingeschriebenen Schlüssel `key` vor?
    fn in_key(&self, key: &str) -> bool {
        bytes_contain(key.as_bytes(), self.w.as_bytes())
    }

    /// Wie [`Term::in_str`] für Bytes (Dateinamen), ASCII ohne Umwandlung.
    fn in_bytes(&self, hay: &[u8]) -> bool {
        if self.ascii {
            if bytes_contain_ci(hay, self.w.as_bytes()) {
                return true;
            }
            if self.exact || hay.is_ascii() {
                return false;
            }
        }
        contains_ci(&String::from_utf8_lossy(hay), &self.w)
    }
}

/// Kommt das kleingeschriebene Wort `w` in Titel, Interpret, Album, Album-Interpret, Genre,
/// Jahr oder Dateiname vor?
fn search_hit(t: &Track, term: &Term) -> bool {
    let k = &t.keys;
    let title = if t.tags.title.trim().is_empty() {
        // ohne Titel-Tag: Dateiname ohne Endung, ist im Dateinamen enthalten
        ""
    } else {
        t.tags.title.as_str()
    };
    term.in_str(title)
        || term.in_key(&k.artist)
        || term.in_key(&k.album)
        || term.in_key(&k.genre)
        || term.in_key(&k.year)
        || term.in_str(t.tags.album_artist.trim())
        || file_name_contains(t, term)
}

/// Dateiname enthält `w` (ohne Groß-/Kleinschreibung); ASCII direkt auf den Bytes.
fn file_name_contains(t: &Track, term: &Term) -> bool {
    // Linux-Pfade: der Name steht hinter dem letzten „/“ (schneller als `Path::file_name`)
    let all = t.path.as_os_str().as_encoded_bytes();
    let bytes = all.rsplit(|&c| c == b'/').next().unwrap_or(all);
    term.in_bytes(bytes)
}

pub(crate) fn cmp_by(a: &Track, b: &Track, key: SortKey) -> Ordering {
    let (x, y) = (&a.keys, &b.keys);
    match key {
        SortKey::Title => cmp_ci(&a.display_title_ref(), &b.display_title_ref()),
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
    /// Titel, die `filter` erfüllen, in der Reihenfolge von [`Library::tracks`]. H5d: mit
    /// Suchindex nur die Kandidaten des Index (und ungespeicherte Titel), geprüft wie sonst.
    fn filtered<'a>(&'a self, filter: &Filter, terms: &[Term]) -> Vec<&'a Track> {
        let all = self.tracks();
        match self.search_candidates(terms) {
            Some(k) => k
                .into_iter()
                .map(|k| &all[k])
                .filter(|t| filter.matches(t, terms))
                .collect(),
            None => all.iter().filter(|t| filter.matches(t, terms)).collect(),
        }
    }

    /// Stellen der Titel, die die Suchwörter enthalten können (sortiert); `None` = alle prüfen.
    fn search_candidates(&self, terms: &[Term]) -> Option<Vec<usize>> {
        let index = self.index.as_ref()?;
        if terms.is_empty() || self.changes.is_all() {
            return None;
        }
        let words: Vec<&str> = terms.iter().map(|t| t.w.as_str()).collect();
        // mehr Treffer als 0,5 %: die Prüfung im Speicher ist schneller als der Index
        // (gemessen in `bench_d_storage`: bei 1 % schon langsamer), also früh aufgeben
        let ids = index.candidates(&words, (self.tracks().len() / 200).max(200))?;
        let mut k: Vec<usize> = ids
            .into_iter()
            .chain(self.unsaved_ids())
            .filter_map(|id| self.position_of(id))
            .collect();
        k.sort_unstable();
        k.dedup();
        Some(k)
    }

    /// Titel, die `filter` erfüllen, sortiert nach `sort` (danach nach Pfad).
    pub fn query(&self, filter: &Filter, sort: &[Sort]) -> Vec<&Track> {
        let terms = filter.terms();
        let mut v: Vec<&Track> = self.filtered(filter, &terms);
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
        let mut map: HashMap<&str, usize> = HashMap::new();
        let mut v: Vec<Group> = Vec::new();
        // H5e: Titel einer Gruppe stehen meist hintereinander (ein Ordner, ein Album), und
        // gleiche Schlüssel sind dieselbe geteilte Zeichenkette – dann ohne Nachschlagen
        // (200 000 Titel, Ordner: gemessen 40 → 9 ms)
        let mut last: Option<(&Sym, usize)> = None;
        for t in self.filtered(filter, &terms) {
            let key = group_key(t, by);
            let k = match last {
                Some((l, k)) if Sym::ptr_eq(l, key) => k,
                _ => *map.entry(key.as_str()).or_insert_with(|| {
                    v.push(Group {
                        key: key.to_string(),
                        label: group_label(t, by),
                        count: 0,
                        duration_ms: 0,
                    });
                    v.len() - 1
                }),
            };
            last = Some((key, k));
            let g = &mut v[k];
            g.count += 1;
            g.duration_ms += t.duration_ms.unwrap_or(0);
        }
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

    /// X1: Suche ohne vorberechneten Suchtext findet dasselbe wie der frühere Weg
    /// (alles kleingeschrieben verbunden, darin gesucht), auch mit Umlauten, Ziffern, ohne
    /// Titel-Tag und mit Großbuchstaben im Dateinamen.
    #[test]
    fn direct_search_equals_lowercased_haystack() {
        let mut l = lib();
        add(
            &mut l,
            "/m/ö/ÄRZTE – Live 1988.FLAC",
            "Die Ärzte",
            "Überall",
            "1988",
            5,
        );
        l.apply_scanned(
            Scanned {
                path: PathBuf::from("/m/ohne/Ohne Titel 42.ogg"),
                size: 1,
                mtime_ns: 1,
                fingerprint: 99,
                format: None,
                duration_ms: None,
                tags: Tags {
                    album_artist: "Straße Band".into(),
                    ..Tags::default()
                },
                cover: Default::default(),
                rating: 0,
            },
            1,
        );
        let old = |t: &Track| {
            let file = t.path.file_name().unwrap().to_string_lossy().to_lowercase();
            let tg = &t.tags;
            [
                t.display_title().to_lowercase(),
                tg.artist.to_lowercase(),
                tg.album.to_lowercase(),
                tg.album_artist.to_lowercase(),
                tg.genre.to_lowercase(),
                crate::model::year_of(&tg.year),
                file,
            ]
            .join("\n")
        };
        for q in [
            "ärzte",
            "ÄRZTE",
            "live 1988",
            ".flac",
            "flac",
            "überall",
            "STRASSE",
            "straße",
            "ohne titel",
            "42",
            "4",
            "lied 2",
            "rock",
            "1992",
            "abba gold",
            "m/",
            "e",
            "xyz",
            "ü",
            "titel 42.ogg",
            "ROAD",
        ] {
            let terms: Vec<String> = q
                .to_lowercase()
                .split_whitespace()
                .map(str::to_owned)
                .collect();
            let mut want: Vec<String> = l
                .tracks()
                .iter()
                .filter(|t| terms.iter().all(|w| old(t).contains(w.as_str())))
                .map(|t| t.path.display().to_string())
                .collect();
            want.sort();
            let got = paths(&l.query(&Filter::text(q), &[Sort::asc(SortKey::Path)]));
            assert_eq!(got, want, "Suche {q:?}");
        }
        // Sortierung nach Titel ohne Groß-/Kleinschreibung, ohne Tag nach Dateiname
        let v = l.query(&Filter::default(), &[Sort::asc(SortKey::Title)]);
        let titles: Vec<String> = v.iter().map(|t| t.display_title()).collect();
        let mut sorted = titles.clone();
        sorted.sort_by_key(|s| s.trim().to_lowercase());
        assert_eq!(titles, sorted);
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
