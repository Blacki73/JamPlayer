//! Datensätze der Bibliothek: Titel mit Tags, technischen Daten, Cover-Verweis und Statistik.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Kennung eines Titels in der Bibliothek (bleibt über Änderungen der Datei gleich).
pub type TrackId = u64;

/// Pfade in JSON: als Text, wenn sie UTF-8 sind, sonst als Bytes (`{"bytes": [...]}`), damit
/// auch solche Dateinamen erhalten bleiben.
pub mod path_serde {
    use std::ffi::OsString;
    use std::os::unix::ffi::{OsStrExt, OsStringExt};
    use std::path::{Path, PathBuf};

    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[derive(Serialize, Deserialize)]
    #[serde(untagged)]
    enum Repr {
        Text(String),
        Bytes { bytes: Vec<u8> },
    }

    pub fn serialize<S: Serializer>(p: &Path, s: S) -> Result<S::Ok, S::Error> {
        match p.to_str() {
            Some(t) => Repr::Text(t.to_owned()),
            None => Repr::Bytes {
                bytes: p.as_os_str().as_bytes().to_vec(),
            },
        }
        .serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<PathBuf, D::Error> {
        Ok(match Repr::deserialize(d)? {
            Repr::Text(t) => PathBuf::from(t),
            Repr::Bytes { bytes } => PathBuf::from(OsString::from_vec(bytes)),
        })
    }
}

/// Tag-Felder (leer = nicht gesetzt).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tags {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub title: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub artist: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub album: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub album_artist: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub genre: String,
    /// Jahr bzw. Datum wie im Tag.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub year: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub track: Option<u32>,
}

/// Wo das Cover liegt.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cover {
    /// keins gefunden
    #[default]
    None,
    /// im Tag der Datei
    Embedded,
    /// Bilddatei im Ordner (`cover`, `folder`, `front`, `album`)
    File(#[serde(with = "path_serde")] PathBuf),
}

/// Statistik und Bewertung eines Titels.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stats {
    /// Aufgenommen in die Bibliothek (Unix-Sekunden).
    pub added: i64,
    /// Gezählte Wiedergaben (Regel: [`crate::stats::threshold`]).
    #[serde(skip_serializing_if = "is_zero_u32")]
    pub play_count: u32,
    /// Zuletzt gezählte Wiedergabe (Unix-Sekunden).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_played: Option<i64>,
    /// Bewertung 0–5 (0 = keine).
    #[serde(skip_serializing_if = "is_zero_u8")]
    pub rating: u8,
}

fn is_zero_u32(v: &u32) -> bool {
    *v == 0
}

fn is_zero_u8(v: &u8) -> bool {
    *v == 0
}

/// Ergebnis des Einlesens einer Datei (ohne Statistik); auch die Testschnittstelle, mit der
/// sich Einträge ohne Dateizugriff anlegen lassen.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scanned {
    pub path: PathBuf,
    pub size: u64,
    /// Änderungszeit in Nanosekunden seit 1970 (0 = unbekannt).
    pub mtime_ns: i64,
    /// Kennung des Inhalts (Größe, Anfang und Ende der Datei), siehe
    /// [`crate::scan::fingerprint`].
    pub fingerprint: u64,
    /// Formatname (`MP3`, `FLAC` …); `None` = nicht erkannt.
    pub format: Option<String>,
    pub duration_ms: Option<u64>,
    pub tags: Tags,
    pub cover: Cover,
    /// Bewertung aus dem Tag (0–5, 0 = keine); übernommen, solange die Bibliothek für den
    /// Titel noch keine hat (Antwort 221).
    pub rating: u8,
}

/// Ein Titel der Bibliothek.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Track {
    pub id: TrackId,
    #[serde(with = "path_serde")]
    pub path: PathBuf,
    pub size: u64,
    pub mtime_ns: i64,
    pub fingerprint: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    #[serde(default)]
    pub tags: Tags,
    #[serde(default)]
    pub cover: Cover,
    #[serde(default)]
    pub stats: Stats,
    /// „Nicht indexiert“ (W3): Datei außerhalb der Musikordner, nur wegen ihrer Bewertung
    /// gespeichert; erscheint nicht in Abfragen und Gruppen und bleibt beim Einlesen erhalten.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unindexed: bool,
    /// Kleingeschriebene Schlüssel für Suche, Sortierung und Gruppen (nicht gespeichert).
    #[serde(skip)]
    pub(crate) keys: Keys,
}

/// Vorberechnete Schlüssel (kleingeschrieben).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Keys {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_artist: String,
    pub genre: String,
    pub year: String,
    pub folder: String,
    /// Alles Durchsuchbare, durch Zeilenumbrüche getrennt.
    pub haystack: String,
}

/// Erste vier Ziffern eines Jahres- bzw. Datumstexts („2026-01-31“ → „2026“).
pub fn year_of(s: &str) -> String {
    let t = s.trim();
    let digits: String = t.chars().take_while(char::is_ascii_digit).collect();
    if digits.len() >= 4 {
        digits[..4].to_owned()
    } else {
        String::new()
    }
}

/// Ordner eines Titels als Text.
pub fn folder_of(path: &Path) -> String {
    path.parent()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default()
}

impl Track {
    /// Titel zur Anzeige: aus dem Tag, sonst der Dateiname ohne Endung.
    pub fn display_title(&self) -> String {
        if self.tags.title.trim().is_empty() {
            self.path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default()
        } else {
            self.tags.title.clone()
        }
    }

    /// Album-Interpret, sonst Interpret.
    pub fn album_artist_or_artist(&self) -> &str {
        if self.tags.album_artist.trim().is_empty() {
            &self.tags.artist
        } else {
            &self.tags.album_artist
        }
    }

    /// Schlüssel neu berechnen (nach Laden oder Ändern).
    pub(crate) fn rekey(&mut self) {
        let lc = |s: &str| s.trim().to_lowercase();
        let file = self
            .path
            .file_name()
            .map(|s| s.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let t = &self.tags;
        let mut k = Keys {
            title: lc(&self.display_title()),
            artist: lc(&t.artist),
            album: lc(&t.album),
            album_artist: lc(self.album_artist_or_artist()),
            genre: lc(&t.genre),
            year: year_of(&t.year),
            folder: folder_of(&self.path).to_lowercase(),
            haystack: String::new(),
        };
        k.haystack = [
            k.title.as_str(),
            &k.artist,
            &k.album,
            &lc(&t.album_artist),
            &k.genre,
            &k.year,
            &file,
        ]
        .join("\n");
        self.keys = k;
    }
}
