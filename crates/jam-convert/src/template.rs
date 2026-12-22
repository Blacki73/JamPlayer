//! Zielnamen aus Vorlagen.
//!
//! Platzhalter (Groß-/Kleinschreibung egal): `%Artist%`, `%AlbumArtist%`, `%Album%`,
//! `%Title%`, `%TrackNumber%` (zweistellig), `%Year%`, `%Genre%`, `%FileName%` (Name der
//! Quelle ohne Endung), `%Station%` (Sender bei der Stream-Aufnahme, Y3). Unbekannte
//! Platzhalter bleiben stehen. `/` trennt Ordner.
//!
//! Regeln: Werte dürfen keine Ordner bilden (`/` darin wird ersetzt). In jedem Teil werden
//! Tabulator und Zeilenwechsel zu Leerzeichen, übrige Steuerzeichen und `\ / : * ? " < > |` durch `_` ersetzt (auch für Datenträger mit
//! FAT/exFAT), Leerraum zusammengefasst und Leerzeichen, `-`, `_` und `.` am Rand entfernt
//! (daher z. B. kein „ - Titel“ ohne Nummer, keine versteckten Dateien, kein `..`). Ein
//! leerer Ordnerteil wird zum Platzhalter für Unbekanntes, ein leerer Dateiname zum Namen der
//! Quelle. Jeder Teil höchstens [`MAX_PART`] Bytes.

use std::path::{Path, PathBuf};

/// Vorgabe-Vorlage.
pub const DEFAULT: &str = "%Artist%/%Album%/%TrackNumber% - %Title%";
/// Höchstlänge eines Namensteils in Bytes (ohne Endung und Zusatz).
pub const MAX_PART: usize = 200;

/// Werte für die Platzhalter.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Values {
    pub artist: String,
    pub album_artist: String,
    pub album: String,
    pub title: String,
    pub track: Option<u32>,
    pub year: String,
    pub genre: String,
    /// Name der Quelle ohne Endung
    pub file_name: String,
    /// Sender (Stream-Aufnahme, Y3)
    pub station: String,
}

impl Values {
    /// Aus Tags (`track` wie im Tag, z. B. „3/12“) und dem Pfad der Quelle.
    pub fn from_tags(t: &jam_tags::fileinfo::TagFields, source: &Path) -> Values {
        let digits: String = t
            .track
            .trim()
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        Values {
            artist: t.artist.trim().to_owned(),
            album_artist: t.album_artist.trim().to_owned(),
            album: t.album.trim().to_owned(),
            title: t.title.trim().to_owned(),
            track: digits.parse().ok(),
            year: t.year.trim().chars().take(4).collect(),
            genre: t.genre.trim().to_owned(),
            file_name: source
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default(),
            station: String::new(),
        }
    }

    fn get(&self, key: &str, unknown: &str) -> Option<String> {
        let or = |s: &str, alt: &str| {
            if s.is_empty() {
                alt.to_owned()
            } else {
                s.to_owned()
            }
        };
        Some(match key.to_ascii_lowercase().as_str() {
            "artist" => or(&self.artist, &or(&self.album_artist, unknown)),
            "albumartist" => or(&self.album_artist, &or(&self.artist, unknown)),
            "album" => or(&self.album, unknown),
            "title" => or(&self.title, &self.file_name),
            "tracknumber" => self.track.map(|n| format!("{n:02}")).unwrap_or_default(),
            "year" => self.year.clone(),
            "genre" => self.genre.clone(),
            "filename" => self.file_name.clone(),
            "station" => or(&self.station, unknown),
            _ => return None,
        })
    }
}

/// Zeichen, die in Namen ersetzt werden.
fn invalid(c: char) -> bool {
    c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
}

/// Einen Namensteil bereinigen (siehe Modulbeschreibung); kann leer werden.
pub fn clean_part(s: &str) -> String {
    let replaced: String = s
        .chars()
        .map(|c| {
            if c.is_whitespace() {
                ' '
            } else if invalid(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let joined = replaced.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = joined.trim_matches(|c: char| c == ' ' || c == '-' || c == '_' || c == '.');
    let mut out = trimmed.to_owned();
    if out.len() > MAX_PART {
        let mut end = MAX_PART;
        while !out.is_char_boundary(end) {
            end -= 1;
        }
        out.truncate(end);
        out = out.trim_end().to_owned();
    }
    out
}

/// Platzhalter in einem Teil der Vorlage ersetzen.
fn fill(part: &str, v: &Values, unknown: &str) -> String {
    let mut out = String::new();
    let mut rest = part;
    while let Some(a) = rest.find('%') {
        out.push_str(&rest[..a]);
        let after = &rest[a + 1..];
        match after.find('%') {
            Some(b) => match v.get(&after[..b], unknown) {
                // Werte bilden keine Ordner
                Some(val) => {
                    out.push_str(&val.replace('/', "_"));
                    rest = &after[b + 1..];
                }
                None => {
                    out.push('%');
                    rest = after;
                }
            },
            None => {
                out.push_str(&rest[a..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// Relativer Zielpfad (ohne Endung) für die Werte `v`. `unknown` steht für fehlende Angaben
/// (z. B. „Unbekannt“).
pub fn render(template: &str, v: &Values, unknown: &str) -> PathBuf {
    let parts: Vec<&str> = template
        .split('/')
        .filter(|p| !p.trim().is_empty())
        .collect();
    let mut out = PathBuf::new();
    let n = parts.len();
    for (k, p) in parts.iter().enumerate() {
        let mut s = clean_part(&fill(p, v, unknown));
        if s.is_empty() {
            s = if k + 1 == n {
                clean_part(&v.file_name)
            } else {
                clean_part(unknown)
            };
        }
        if s.is_empty() {
            s = "_".into();
        }
        out.push(s);
    }
    if n == 0 {
        let s = clean_part(&v.file_name);
        out.push(if s.is_empty() { "_".into() } else { s });
    }
    out
}

/// Freier Name: `base.ext`, sonst `base (2).ext`, `base (3).ext` … – `taken` sagt, ob ein Pfad
/// schon vergeben ist (vorhanden oder von einem anderen Auftrag reserviert).
pub fn unique(base: &Path, ext: &str, taken: &dyn Fn(&Path) -> bool) -> PathBuf {
    let name = base
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let dir = base.parent().unwrap_or(Path::new(""));
    let mut n = 1u32;
    loop {
        let file = if n == 1 {
            format!("{name}.{ext}")
        } else {
            format!("{name} ({n}).{ext}")
        };
        let p = dir.join(file);
        if !taken(&p) {
            return p;
        }
        n += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values() -> Values {
        Values {
            artist: "AC/DC".into(),
            album: "Live: Best?".into(),
            title: "Thunder  Struck".into(),
            track: Some(3),
            year: "1990".into(),
            file_name: "03 thunder".into(),
            ..Values::default()
        }
    }

    #[test]
    fn default_template() {
        assert_eq!(
            render(DEFAULT, &values(), "Unbekannt"),
            PathBuf::from("AC_DC/Live_ Best/03 - Thunder Struck")
        );
    }

    #[test]
    fn missing_values() {
        let v = Values {
            file_name: "aufnahme".into(),
            ..Values::default()
        };
        // ohne Nummer kein „ - “ vorn; Titel = Dateiname; Ordner „Unbekannt“
        assert_eq!(
            render(DEFAULT, &v, "Unbekannt"),
            PathBuf::from("Unbekannt/Unbekannt/aufnahme")
        );
        // Album-Interpret als Ersatz
        let v = Values {
            album_artist: "Diverse".into(),
            title: "x".into(),
            ..Values::default()
        };
        assert_eq!(
            render("%Artist%/%Genre%/%Title%", &v, "?"),
            PathBuf::from("Diverse/_/x")
        );
    }

    #[test]
    fn placeholders_and_cleanup() {
        let v = values();
        assert_eq!(
            render("%year% %ARTIST% – %title% %Unbekannt%", &v, "-"),
            PathBuf::from("1990 AC_DC – Thunder Struck %Unbekannt%")
        );
        assert_eq!(
            render("../.versteckt", &v, "U"),
            PathBuf::from("U/versteckt")
        );
        assert_eq!(render("", &v, "U"), PathBuf::from("03 thunder"));
        assert_eq!(
            render("/a//%Title%", &v, "U"),
            PathBuf::from("a/Thunder Struck")
        );
        assert_eq!(clean_part("  a\tb\nc\u{7}  "), "a b c");
        // Sender (Y3), sonst „unbekannt“
        let s = Values {
            station: "Radio 1/2".into(),
            ..values()
        };
        assert_eq!(
            render("%Station%/%Artist% - %Title%", &s, "U"),
            PathBuf::from("Radio 1_2/AC_DC - Thunder Struck")
        );
        assert_eq!(render("%Station%", &v, "U"), PathBuf::from("U"));
        assert_eq!(clean_part("100% "), "100%");
        let long = "ä".repeat(150);
        let c = clean_part(&long);
        assert!(c.len() <= MAX_PART && c.chars().all(|ch| ch == 'ä'));
    }

    #[test]
    fn tags_to_values() {
        let t = jam_tags::fileinfo::TagFields {
            title: " T ".into(),
            track: "7/12".into(),
            year: "2026-01-31".into(),
            ..Default::default()
        };
        let v = Values::from_tags(&t, Path::new("/m/q.flac"));
        assert_eq!(v.title, "T");
        assert_eq!(v.track, Some(7));
        assert_eq!(v.year, "2026");
        assert_eq!(v.file_name, "q");
    }

    #[test]
    fn unique_names() {
        let taken = |p: &Path| {
            let s = p.to_string_lossy();
            s == "/z/a.flac" || s == "/z/a (2).flac"
        };
        assert_eq!(
            unique(Path::new("/z/a"), "flac", &taken),
            PathBuf::from("/z/a (3).flac")
        );
        assert_eq!(
            unique(Path::new("/z/b"), "flac", &taken),
            PathBuf::from("/z/b.flac")
        );
    }
}
