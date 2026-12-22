//! Intelligente Playlists (W5, JamPlayer-Festlegung ohne Vorbild in der Spec, Rückfragen
//! 232 ff.): gespeicherte Abfragen über die Bibliothek.
//!
//! Eine [`SmartPlaylist`] hat Regeln ([`Rule`]: Feld, Vergleich, Wert), die alle oder von denen
//! eine zutreffen muss, eine Sortierung und eine Begrenzung (Anzahl oder Dauer). Ausgeblendete
//! Titel ([`SmartPlaylist::hidden`]) fehlen im Ergebnis. „Nicht indexierte“ Einträge (W3)
//! zählen nie.
//!
//! Gespeichert werden die Definitionen in `smart-playlists.json` neben `library.json`
//! ([`SmartStore`]).

use std::cmp::Ordering;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::db::Library;
use crate::model::{folder_of, Track};
use crate::query::SortKey;

/// Name der Datei neben `library.json`.
pub const SMART_FILE: &str = "smart-playlists.json";
/// Version des Dateiformats.
pub const SMART_VERSION: u32 = 1;

/// Feld einer Regel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Field {
    Artist,
    Album,
    Genre,
    Year,
    Rating,
    PlayCount,
    LastPlayed,
    Added,
    /// Dauer; Wert in Sekunden oder `m:ss` bzw. `h:mm:ss`
    Duration,
    /// Format (z. B. „FLAC“, „MP3“)
    Format,
    /// Ordner der Datei (ganzer Pfad)
    Folder,
}

impl Field {
    /// Alle Felder in der Reihenfolge der Auswahl.
    pub const ALL: [Field; 11] = [
        Field::Artist,
        Field::Album,
        Field::Genre,
        Field::Year,
        Field::Rating,
        Field::PlayCount,
        Field::LastPlayed,
        Field::Added,
        Field::Duration,
        Field::Format,
        Field::Folder,
    ];

    /// Ein Zeitpunkt (Datum, „innerhalb der letzten N Tage“)?
    pub fn is_time(self) -> bool {
        matches!(self, Field::LastPlayed | Field::Added)
    }

    /// Eine Zahl?
    pub fn is_number(self) -> bool {
        matches!(
            self,
            Field::Year | Field::Rating | Field::PlayCount | Field::Duration
        )
    }

    /// Vergleiche, die für dieses Feld angeboten werden.
    pub fn ops(self) -> &'static [Op] {
        if self.is_time() {
            &[Op::Within, Op::NotWithin, Op::Greater, Op::Less, Op::Is]
        } else if self.is_number() {
            &[Op::Is, Op::Greater, Op::Less]
        } else {
            &[Op::Contains, Op::Is]
        }
    }
}

/// Vergleich einer Regel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Op {
    /// enthält (Text, ohne Groß-/Kleinschreibung)
    Contains,
    /// ist gleich (Text ohne Groß-/Kleinschreibung, Zahl, Datum = derselbe Tag)
    Is,
    /// größer bzw. später als
    Greater,
    /// kleiner bzw. früher als
    Less,
    /// innerhalb der letzten N Tage (Wert = N)
    Within,
    /// nicht innerhalb der letzten N Tage (auch: nie)
    NotWithin,
}

/// Eine Regel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rule {
    pub field: Field,
    pub op: Op,
    pub value: String,
}

impl Rule {
    pub fn new(field: Field, op: Op, value: &str) -> Rule {
        Rule {
            field,
            op,
            value: value.to_owned(),
        }
    }
}

/// Sortierung.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Order {
    /// Interpret, Album, Titelnummer, Pfad
    Artist,
    /// Album, Titelnummer, Pfad
    Album,
    Title,
    Year,
    Rating,
    PlayCount,
    LastPlayed,
    Added,
    Duration,
    /// zufällig, aber fest je Playlist ([`SmartPlaylist::seed`])
    Random,
}

impl Order {
    pub const ALL: [Order; 10] = [
        Order::Artist,
        Order::Album,
        Order::Title,
        Order::Year,
        Order::Rating,
        Order::PlayCount,
        Order::LastPlayed,
        Order::Added,
        Order::Duration,
        Order::Random,
    ];

    fn keys(self) -> &'static [SortKey] {
        match self {
            Order::Artist => &[SortKey::Artist, SortKey::Album, SortKey::TrackNumber],
            Order::Album => &[SortKey::Album, SortKey::TrackNumber],
            Order::Title => &[SortKey::Title],
            Order::Year => &[SortKey::Year, SortKey::Artist, SortKey::Album],
            Order::Rating => &[SortKey::Rating],
            Order::PlayCount => &[SortKey::PlayCount],
            Order::LastPlayed => &[SortKey::LastPlayed],
            Order::Added => &[SortKey::Added],
            Order::Duration => &[SortKey::Duration],
            Order::Random => &[],
        }
    }
}

/// Begrenzung.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind", content = "value")]
pub enum Limit {
    #[default]
    None,
    /// höchstens so viele Titel
    Count(u32),
    /// höchstens so viele Minuten (die Titel, die ganz hineinpassen)
    Minutes(u32),
}

/// Eine intelligente Playlist.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SmartPlaylist {
    /// Kennung (in der Sitzung an der Playlist vermerkt)
    pub id: u64,
    pub name: String,
    /// alle Regeln (sonst: mindestens eine)
    pub match_all: bool,
    pub rules: Vec<Rule>,
    pub order: Order,
    pub descending: bool,
    pub limit: Limit,
    /// Startwert der zufälligen Reihenfolge
    pub seed: u64,
    /// ausgeblendete Titel
    pub hidden: Vec<PathBuf>,
}

impl Default for SmartPlaylist {
    fn default() -> Self {
        SmartPlaylist {
            id: 0,
            name: String::new(),
            match_all: true,
            rules: Vec::new(),
            order: Order::Artist,
            descending: false,
            limit: Limit::None,
            seed: 1,
            hidden: Vec::new(),
        }
    }
}

/// Vorgaben (Auftrag W5 Punkt 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    /// „5 Sterne“
    FiveStars,
    /// „Zuletzt hinzugefügt (30 Tage)“
    RecentlyAdded,
    /// „Nie gespielt“
    NeverPlayed,
    /// „Am häufigsten gespielt (50)“
    MostPlayed,
    /// „Zufällige 100“
    Random100,
}

impl Preset {
    pub const ALL: [Preset; 5] = [
        Preset::FiveStars,
        Preset::RecentlyAdded,
        Preset::NeverPlayed,
        Preset::MostPlayed,
        Preset::Random100,
    ];

    /// Definition mit Namen `name` (die Anzeige übersetzt ihn).
    pub fn build(self, name: &str, seed: u64) -> SmartPlaylist {
        let base = SmartPlaylist {
            name: name.to_owned(),
            seed,
            ..SmartPlaylist::default()
        };
        match self {
            Preset::FiveStars => SmartPlaylist {
                rules: vec![Rule::new(Field::Rating, Op::Is, "5")],
                ..base
            },
            Preset::RecentlyAdded => SmartPlaylist {
                rules: vec![Rule::new(Field::Added, Op::Within, "30")],
                order: Order::Added,
                descending: true,
                ..base
            },
            Preset::NeverPlayed => SmartPlaylist {
                rules: vec![Rule::new(Field::PlayCount, Op::Is, "0")],
                ..base
            },
            Preset::MostPlayed => SmartPlaylist {
                rules: vec![Rule::new(Field::PlayCount, Op::Greater, "0")],
                order: Order::PlayCount,
                descending: true,
                limit: Limit::Count(50),
                ..base
            },
            Preset::Random100 => SmartPlaylist {
                order: Order::Random,
                limit: Limit::Count(100),
                ..base
            },
        }
    }
}

/// Tage seit 1970-01-01 für ein Datum (H. Hinnant, „days_from_civil“).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Datum `JJJJ-MM-TT` (auch `JJJJ-MM` bzw. `JJJJ`) → Tag seit 1970 (UTC).
pub fn parse_day(s: &str) -> Option<i64> {
    let mut it = s.trim().split(['-', '.', '/']);
    let y: i64 = it.next()?.trim().parse().ok()?;
    let m: i64 = it.next().map_or(Ok(1), |v| v.trim().parse()).ok()?;
    let d: i64 = it.next().map_or(Ok(1), |v| v.trim().parse()).ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || it.next().is_some() {
        return None;
    }
    Some(days_from_civil(y, m, d))
}

/// Dauer `h:mm:ss`, `m:ss` oder Sekunden → Sekunden.
pub fn parse_duration(s: &str) -> Option<i64> {
    let mut total = 0i64;
    let parts: Vec<&str> = s.trim().split(':').collect();
    if parts.len() > 3 {
        return None;
    }
    for p in parts {
        total = total * 60 + p.trim().parse::<i64>().ok()?;
    }
    Some(total)
}

fn cmp_num(a: i64, op: Op, b: i64) -> bool {
    match op {
        Op::Is | Op::Contains => a == b,
        Op::Greater => a > b,
        Op::Less => a < b,
        Op::Within | Op::NotWithin => false,
    }
}

fn cmp_text(a: &str, op: Op, b: &str) -> bool {
    let (a, b) = (a.to_lowercase(), b.trim().to_lowercase());
    match op {
        Op::Contains => a.contains(&b),
        Op::Is => a.trim() == b,
        Op::Greater => a.as_str() > b.as_str(),
        Op::Less => a.as_str() < b.as_str(),
        Op::Within | Op::NotWithin => false,
    }
}

impl Rule {
    /// Trifft die Regel auf `t` zu? `now` in Unix-Sekunden. Ein nicht lesbarer Wert trifft
    /// nie zu.
    pub fn matches(&self, t: &Track, now: i64) -> bool {
        let v = self.value.trim();
        let num = |x: i64| v.parse::<i64>().is_ok_and(|b| cmp_num(x, self.op, b));
        match self.field {
            Field::Artist => cmp_text(&t.tags.artist, self.op, v),
            Field::Album => cmp_text(&t.tags.album, self.op, v),
            Field::Genre => cmp_text(&t.tags.genre, self.op, v),
            Field::Format => cmp_text(t.format.as_deref().unwrap_or(""), self.op, v),
            Field::Folder => cmp_text(&folder_of(&t.path), self.op, v),
            Field::Year => t.keys.year.parse::<i64>().is_ok_and(num),
            Field::Rating => num(i64::from(t.stats.rating)),
            Field::PlayCount => num(i64::from(t.stats.play_count)),
            Field::Duration => match (t.duration_ms, parse_duration(v)) {
                (Some(ms), Some(b)) => cmp_num(ms as i64 / 1000, self.op, b),
                _ => false,
            },
            Field::LastPlayed | Field::Added => {
                let at = if self.field == Field::Added {
                    Some(t.stats.added)
                } else {
                    t.stats.last_played
                };
                time_matches(at, self.op, v, now)
            }
        }
    }
}

/// Zeitpunkt `at` (Unix-Sekunden, `None` = nie) gegen den Wert: Tage bei
/// innerhalb/nicht innerhalb, sonst ein Datum (Tag, UTC).
fn time_matches(at: Option<i64>, op: Op, v: &str, now: i64) -> bool {
    match op {
        Op::Within | Op::NotWithin => {
            let Ok(days) = v.parse::<i64>() else {
                return false;
            };
            let inside = at.is_some_and(|a| a >= now - days * 86_400);
            inside == (op == Op::Within)
        }
        _ => {
            let (Some(a), Some(day)) = (at, parse_day(v)) else {
                return false;
            };
            cmp_num(a.div_euclid(86_400), op, day)
        }
    }
}

fn random_key(seed: u64, path: &Path) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    seed.hash(&mut h);
    path.hash(&mut h);
    h.finish()
}

impl SmartPlaylist {
    /// Trifft die Playlist auf `t` zu (ohne Ausblendung und Begrenzung)? Ohne Regeln: alle.
    pub fn accepts(&self, t: &Track, now: i64) -> bool {
        if t.unindexed {
            return false;
        }
        if self.rules.is_empty() {
            return true;
        }
        if self.match_all {
            self.rules.iter().all(|r| r.matches(t, now))
        } else {
            self.rules.iter().any(|r| r.matches(t, now))
        }
    }

    /// Titel der Playlist in ihrer Reihenfolge, begrenzt.
    pub fn evaluate<'a>(&self, lib: &'a Library, now: i64) -> Vec<&'a Track> {
        let mut v: Vec<&Track> = lib
            .tracks()
            .iter()
            .filter(|t| self.accepts(t, now) && !self.hidden.contains(&t.path))
            .collect();
        if self.order == Order::Random {
            v.sort_by_cached_key(|t| random_key(self.seed, &t.path));
        } else {
            let keys = self.order.keys();
            v.sort_by(|a, b| {
                for k in keys {
                    let o = crate::query::cmp_by(a, b, *k);
                    let o = if self.descending { o.reverse() } else { o };
                    if o != Ordering::Equal {
                        return o;
                    }
                }
                a.path.cmp(&b.path)
            });
        }
        match self.limit {
            Limit::None => {}
            Limit::Count(n) => v.truncate(n as usize),
            Limit::Minutes(m) => {
                let max = u64::from(m) * 60_000;
                let mut sum = 0u64;
                v.retain(|t| {
                    let d = t.duration_ms.unwrap_or(0);
                    if sum + d <= max {
                        sum += d;
                        true
                    } else {
                        false
                    }
                });
            }
        }
        v
    }

    /// Pfade der Playlist (siehe [`SmartPlaylist::evaluate`]).
    pub fn paths(&self, lib: &Library, now: i64) -> Vec<PathBuf> {
        self.evaluate(lib, now)
            .into_iter()
            .map(|t| t.path.clone())
            .collect()
    }
}

/// Alle Definitionen (Datei [`SMART_FILE`]).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SmartStore {
    pub version: u32,
    pub playlists: Vec<SmartPlaylist>,
}

impl SmartStore {
    /// Laden; fehlende Datei = leer. Fehler: Meldung, leerer Bestand (die Datei bleibt
    /// unangetastet, bis gespeichert wird).
    pub fn load(path: &Path) -> (SmartStore, Option<String>) {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return (SmartStore::default(), None)
            }
            Err(e) => {
                return (
                    SmartStore::default(),
                    Some(format!("{}: {e}", path.display())),
                )
            }
        };
        match serde_json::from_str::<SmartStore>(&text) {
            Ok(s) if s.version <= SMART_VERSION => (s, None),
            Ok(s) => (
                SmartStore::default(),
                Some(format!(
                    "{}: Version {} unbekannt",
                    path.display(),
                    s.version
                )),
            ),
            Err(e) => (
                SmartStore::default(),
                Some(format!("{}: {e}", path.display())),
            ),
        }
    }

    /// Speichern (atomar).
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let s = SmartStore {
            version: SMART_VERSION,
            playlists: self.playlists.clone(),
        };
        let text = serde_json::to_string_pretty(&s).map_err(std::io::Error::other)?;
        crate::db::write_atomic(path, &text)
    }

    /// Definition mit Kennung `id`.
    pub fn get(&self, id: u64) -> Option<&SmartPlaylist> {
        self.playlists.iter().find(|p| p.id == id)
    }

    pub fn get_mut(&mut self, id: u64) -> Option<&mut SmartPlaylist> {
        self.playlists.iter_mut().find(|p| p.id == id)
    }

    /// Neue Definition aufnehmen; vergibt die Kennung (größte + 1).
    pub fn add(&mut self, mut p: SmartPlaylist) -> u64 {
        let id = self.playlists.iter().map(|p| p.id).max().unwrap_or(0) + 1;
        p.id = id;
        self.playlists.push(p);
        id
    }

    /// Definition entfernen.
    pub fn remove(&mut self, id: u64) -> Option<SmartPlaylist> {
        let k = self.playlists.iter().position(|p| p.id == id)?;
        Some(self.playlists.remove(k))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Scanned, Tags};

    const DAY: i64 = 86_400;
    const NOW: i64 = 20_000 * DAY;

    fn add(lib: &mut Library, name: &str, artist: &str, genre: &str, secs: u64, added: i64) {
        let s = Scanned {
            path: PathBuf::from(format!("/m/{artist}/{name}.flac")),
            size: 1,
            mtime_ns: 1,
            fingerprint: 1,
            format: Some("FLAC".into()),
            duration_ms: Some(secs * 1000),
            tags: Tags {
                title: name.into(),
                artist: artist.into(),
                album: format!("{artist} Album").into(),
                genre: genre.into(),
                year: "2001-05-01".into(),
                ..Tags::default()
            },
            ..Scanned::default()
        };
        lib.apply_scanned(s, added);
    }

    fn lib() -> Library {
        let mut l = Library::new();
        add(&mut l, "A1", "Anna", "Jazz", 200, NOW - 2 * DAY);
        add(&mut l, "A2", "Anna", "Rock", 100, NOW - 40 * DAY);
        add(&mut l, "B1", "Bert", "Rock", 300, NOW - 10 * DAY);
        add(&mut l, "C1", "Cleo", "Pop", 400, NOW - 100 * DAY);
        let p = |n: &str, a: &str| PathBuf::from(format!("/m/{a}/{n}.flac"));
        l.set_rating(&p("A1", "Anna"), 5);
        l.set_rating(&p("C1", "Cleo"), 5);
        l.set_rating(&p("B1", "Bert"), 3);
        for _ in 0..3 {
            l.record_play(&p("B1", "Bert"), NOW - DAY);
        }
        l.record_play(&p("A2", "Anna"), NOW - 50 * DAY);
        l
    }

    fn names(v: &[&Track]) -> Vec<String> {
        v.iter().map(|t| t.tags.title.clone()).collect()
    }

    #[test]
    fn rules_text_number_time() {
        let l = lib();
        let one = |r: Rule| {
            let p = SmartPlaylist {
                rules: vec![r],
                ..SmartPlaylist::default()
            };
            names(&p.evaluate(&l, NOW))
        };
        assert_eq!(
            one(Rule::new(Field::Artist, Op::Contains, "NN")),
            ["A1", "A2"]
        );
        assert_eq!(one(Rule::new(Field::Genre, Op::Is, "rock")), ["A2", "B1"]);
        assert_eq!(one(Rule::new(Field::Rating, Op::Is, "5")), ["A1", "C1"]);
        assert_eq!(one(Rule::new(Field::Rating, Op::Less, "4")), ["A2", "B1"]);
        assert_eq!(one(Rule::new(Field::PlayCount, Op::Greater, "1")), ["B1"]);
        assert_eq!(one(Rule::new(Field::Added, Op::Within, "30")), ["A1", "B1"]);
        assert_eq!(one(Rule::new(Field::LastPlayed, Op::Within, "7")), ["B1"]);
        assert_eq!(
            one(Rule::new(Field::LastPlayed, Op::NotWithin, "7")),
            ["A1", "A2", "C1"]
        );
        assert_eq!(
            one(Rule::new(Field::Duration, Op::Greater, "4:59")),
            ["B1", "C1"]
        );
        assert_eq!(one(Rule::new(Field::Duration, Op::Less, "150")), ["A2"]);
        assert_eq!(one(Rule::new(Field::Year, Op::Is, "2001")).len(), 4);
        assert_eq!(one(Rule::new(Field::Format, Op::Is, "flac")).len(), 4);
        assert_eq!(
            one(Rule::new(Field::Folder, Op::Contains, "/m/bert")),
            ["B1"]
        );
        assert_eq!(
            one(Rule::new(Field::Added, Op::Greater, "2024-09-01")).len(),
            2
        );
        // unlesbarer Wert trifft nie
        assert!(one(Rule::new(Field::Rating, Op::Is, "viel")).is_empty());
    }

    #[test]
    fn all_or_any_sort_and_limits() {
        let l = lib();
        let rules = vec![
            Rule::new(Field::Artist, Op::Is, "Anna"),
            Rule::new(Field::Rating, Op::Is, "5"),
        ];
        let mut p = SmartPlaylist {
            rules,
            ..SmartPlaylist::default()
        };
        assert_eq!(names(&p.evaluate(&l, NOW)), ["A1"]);
        p.match_all = false;
        assert_eq!(names(&p.evaluate(&l, NOW)), ["A1", "A2", "C1"]);
        p.order = Order::Duration;
        p.descending = true;
        assert_eq!(names(&p.evaluate(&l, NOW)), ["C1", "A1", "A2"]);
        p.limit = Limit::Count(2);
        assert_eq!(names(&p.evaluate(&l, NOW)), ["C1", "A1"]);
        // Dauer: 400 s + 200 s = 10 min passen, 100 s nicht mehr
        p.limit = Limit::Minutes(10);
        assert_eq!(names(&p.evaluate(&l, NOW)), ["C1", "A1"]);
        p.limit = Limit::Minutes(12);
        assert_eq!(names(&p.evaluate(&l, NOW)), ["C1", "A1", "A2"]);
        // ausgeblendet
        p.hidden.push(PathBuf::from("/m/Anna/A1.flac"));
        assert_eq!(names(&p.evaluate(&l, NOW)), ["C1", "A2"]);
    }

    #[test]
    fn presets() {
        let l = lib();
        let ev = |p: Preset| names(&p.build("x", 7).evaluate(&l, NOW));
        assert_eq!(ev(Preset::FiveStars), ["A1", "C1"]);
        assert_eq!(ev(Preset::RecentlyAdded), ["A1", "B1"]);
        assert_eq!(ev(Preset::NeverPlayed), ["A1", "C1"]);
        assert_eq!(ev(Preset::MostPlayed), ["B1", "A2"]);
        let r = ev(Preset::Random100);
        assert_eq!(r.len(), 4);
        assert_eq!(r, ev(Preset::Random100), "fest je Startwert");
        let other = names(&Preset::Random100.build("x", 8).evaluate(&l, NOW));
        let mut a = r.clone();
        let mut b = other;
        a.sort();
        b.sort();
        assert_eq!(a, b);
    }

    #[test]
    fn store_save_load() {
        let dir = std::env::temp_dir().join(format!("jam-smart-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join(SMART_FILE);
        let (s, err) = SmartStore::load(&file);
        assert!(s.playlists.is_empty() && err.is_none());
        let mut s = SmartStore::default();
        let a = s.add(Preset::FiveStars.build("5 Sterne", 1));
        let mut p = Preset::MostPlayed.build("Oft", 2);
        p.limit = Limit::Minutes(90);
        p.hidden.push(PathBuf::from("/m/x.flac"));
        let b = s.add(p);
        assert_eq!((a, b), (1, 2));
        s.save(&file).unwrap();
        let (back, err) = SmartStore::load(&file);
        assert!(err.is_none());
        assert_eq!(back.playlists, s.playlists);
        assert_eq!(back.version, SMART_VERSION);
        std::fs::write(&file, "{kaputt").unwrap();
        let (bad, err) = SmartStore::load(&file);
        assert!(bad.playlists.is_empty() && err.is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parse_helpers() {
        assert_eq!(parse_day("1970-01-02"), Some(1));
        assert_eq!(parse_day("2000-03-01"), Some(11_017));
        assert_eq!(parse_day("2000"), Some(10_957));
        assert_eq!(parse_day("2000-13-01"), None);
        assert_eq!(parse_duration("1:02:03"), Some(3723));
        assert_eq!(parse_duration("4:05"), Some(245));
        assert_eq!(parse_duration("17"), Some(17));
        assert_eq!(parse_duration("x"), None);
    }
}
