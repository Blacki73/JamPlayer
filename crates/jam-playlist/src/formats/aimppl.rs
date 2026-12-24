//! Playlist-Datei `.aimppl4` lesen (X6, `playlist-aimppl.md` v0.2). Schreiben ist nicht
//! verlangt.
//!
//! - Abschnitte `#-----NAME-----#`; aus `SUMMARY` gelten `Name`, `PlaybackCursor` und
//!   `Shuffled`, aus `SETTINGS` `Flags` (§2, §2a; nur gemerkt), aus `CONTENT` die Einträge
//!   (§3); Gruppenköpfe (`-…` aufgeklappt, `+…` zugeklappt), `PREIMAGE` (Regeln einer
//!   intelligenten Playlist) und unbekannte Abschnitte entfallen. Kodierung über
//!   [`crate::text::decode`] (UTF-16 LE mit BOM, UTF-8).
//! - Felder eines Eintrags durch `|`: 1 Pfad, 2–11 Titel, Interpret, Album, Album-Interpret,
//!   Genre, Jahr, Titelnummer, CD-Nummer, Komponist, Verlag, 15 Dauer in ms, 21 Texter,
//!   22 Stimmung – als Vorgabe-Metadaten (§4.2b); Feld 18 = `0` → deaktiviert (§4.2). Feld 19
//!   (Lage in der Wiedergabereihenfolge) entfällt: JamPlayer mischt selbst [UNBESTÄTIGT,
//!   Rückfrage 469]. Fehlende Felder sind leer, überzählige entfallen, Nicht-Zahlen gelten
//!   als 0 (= keine Angabe).
//! - Pfade (§4.1, [`map_path`]): Laufwerk `Z:` ist die Wurzel (Wine). Liegt die Datei unter
//!   dem gleichen relativen Teil neben der Playlist (ein Ordner des Pfads heißt wie der Ordner
//!   der Playlist, der Rest liegt dort), gilt dieser Pfad. Sonst bleibt der umgesetzte Pfad
//!   (`X:\a\b` → `/a/b`) – bei einem anderen Laufwerk als `Z:` ein nicht verfügbarer Eintrag.

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::entry::{Entry, Location};

/// Gelesene `.aimppl4`-Playlist.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Parsed {
    /// `Name=` aus `SUMMARY`
    pub name: Option<String>,
    /// `PlaybackCursor` (Index), wenn ≥ 0 und gültig
    pub cursor: Option<usize>,
    pub entries: Vec<Entry>,
    /// `Flags` aus `SETTINGS` (Bits §2a); JamPlayer hat keine Ansichtseinstellungen je
    /// Playlist, die Bits werden nur gemerkt (v0.2)
    pub flags: Option<u32>,
    /// `Shuffled=1`
    pub shuffled: bool,
}

/// Name einer Abschnitts-Kopfzeile `#-----NAME-----#`.
fn section(line: &str) -> Option<&str> {
    let inner = line.strip_prefix("#-----")?.strip_suffix("-----#")?;
    Some(inner.trim_matches('-'))
}

/// Text als `.aimppl4` deuten; `base` ist der Ordner der Datei.
pub fn parse(text: &str, base: &Path) -> Parsed {
    let mut out = Parsed::default();
    let mut current = String::new();
    let mut cursor: Option<i64> = None;
    for raw in text.lines() {
        let line = raw.trim_end_matches('\r');
        if line.trim().is_empty() {
            continue;
        }
        if let Some(name) = section(line.trim()) {
            current = name.to_ascii_uppercase();
            continue;
        }
        match current.as_str() {
            "SUMMARY" | "SETTINGS" => {
                let Some((k, v)) = line.split_once('=') else {
                    continue;
                };
                match k.trim() {
                    "Name" if current == "SUMMARY" => {
                        let v = v.trim();
                        if !v.is_empty() {
                            out.name = Some(v.to_owned());
                        }
                    }
                    "PlaybackCursor" => cursor = v.trim().parse().ok(),
                    "Flags" => out.flags = v.trim().parse().ok(),
                    "Shuffled" => out.shuffled = v.trim() == "1",
                    _ => {}
                }
            }
            "CONTENT" => {
                // Gruppenkopf (`-` auf-, `+` zugeklappt): JamPlayer gruppiert selbst
                if line.starts_with('-') || line.starts_with('+') {
                    continue;
                }
                if let Some(e) = entry(line, base) {
                    out.entries.push(e);
                }
            }
            _ => {}
        }
    }
    out.cursor = cursor
        .and_then(|c| usize::try_from(c).ok())
        .filter(|&c| c < out.entries.len());
    out
}

/// Ein Eintrag aus einer Zeile von `CONTENT`; `None` ohne Pfad.
fn entry(line: &str, base: &Path) -> Option<Entry> {
    let f: Vec<&str> = line.split('|').collect();
    let field = |n: usize| f.get(n - 1).map(|s| s.trim()).unwrap_or("");
    let text = |n: usize| Some(field(n).to_owned()).filter(|s| !s.is_empty());
    let num = |n: usize| field(n).parse::<u64>().ok().filter(|&v| v > 0);
    let path = field(1);
    if path.is_empty() {
        return None;
    }
    // Radio-Einträge (Y1): Adresse unverändert
    let location = if super::is_url(path) && !path.to_ascii_lowercase().starts_with("file://") {
        Location::Url(path.to_owned())
    } else {
        Location::File(map_path(path, base))
    };
    Some(Entry {
        location: Some(location),
        title: text(2),
        artist: text(3),
        album: text(4),
        album_artist: text(5),
        genre: text(6),
        date: text(7),
        track_number: num(8).and_then(|v| u32::try_from(v).ok()),
        disc_number: num(9).and_then(|v| u32::try_from(v).ok()),
        composer: text(10),
        publisher: text(11),
        duration: num(15).map(Duration::from_millis),
        lyricist: text(21),
        mood: text(22),
        // Wiedergabe-Schalter 0 = beim Weiterschalten überspringen (fehlt: aktiv)
        disabled: field(18) == "0",
        ..Default::default()
    })
}

/// Windows-Pfad aus der Playlist in einen Pfad dieses Rechners umsetzen (§4.1); `base` ist
/// der Ordner der Playlist.
pub fn map_path(win: &str, base: &Path) -> PathBuf {
    let b = win.as_bytes();
    let drive = (b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':')
        .then(|| b[0].to_ascii_uppercase());
    let rest = if drive.is_some() { &win[2..] } else { win };
    let rest = rest.replace('\\', "/");
    let parts: Vec<&str> = rest.split('/').filter(|s| !s.is_empty()).collect();
    let absolute = drive.is_some() || rest.starts_with('/');
    if !absolute {
        // relativ zur Playlist
        return parts.iter().fold(base.to_path_buf(), |p, s| p.join(s));
    }
    let converted: PathBuf = parts.iter().fold(PathBuf::from("/"), |p, s| p.join(s));
    if drive == Some(b'Z') && converted.exists() {
        return converted;
    }
    // gleicher relativer Teil neben der Playlist (letztes Vorkommen des Ordnernamens zuerst)
    if let Some(dir) = base.file_name().and_then(|n| n.to_str()) {
        for k in (0..parts.len().saturating_sub(1)).rev() {
            if parts[k] == dir {
                let p = parts[k + 1..]
                    .iter()
                    .fold(base.to_path_buf(), |p, s| p.join(s));
                if p.exists() {
                    return p;
                }
            }
        }
    }
    converted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn radio_entry_is_url() {
        let t = "#-----CONTENT-----#\r\nhttp://127.0.0.1:8000/live|Sender||||||||||||||0|\r\n";
        let p = parse(t, Path::new("/tmp"));
        assert_eq!(
            p.entries[0].location,
            Some(Location::Url("http://127.0.0.1:8000/live".into()))
        );
        assert_eq!(p.entries[0].title.as_deref(), Some("Sender"));
    }

    #[test]
    fn sections_and_fields() {
        let t = "#-----SUMMARY-----#\r\nID={X}\r\nName=Meine Liste\r\nPlaybackCursor=1\r\n\r\n\
                 #-----SETTINGS-----#\r\nFlags=2047\r\nName=falsch\r\n\r\n#-----CONTENT-----#\r\n\
                 -Z:\\musik\r\n\
                 Z:\\musik\\a.wav|Titel|Int|Alb|AInt|Gen|2026|7|2|Komp|Verl|1411|2|44100|95000|1|0|1|0||||16||WAV||\r\n\
                 Z:\\musik\\b.wav|||||||x|||||||abc\r\n";
        let p = parse(t, Path::new("/tmp/nirgends"));
        assert_eq!(p.name.as_deref(), Some("Meine Liste"));
        assert_eq!(p.cursor, Some(1));
        assert_eq!(p.entries.len(), 2);
        let a = &p.entries[0];
        assert_eq!(a.location, Some(Location::File("/musik/a.wav".into())));
        assert_eq!(a.title.as_deref(), Some("Titel"));
        assert_eq!(a.artist.as_deref(), Some("Int"));
        assert_eq!(a.album.as_deref(), Some("Alb"));
        assert_eq!(a.album_artist.as_deref(), Some("AInt"));
        assert_eq!(a.genre.as_deref(), Some("Gen"));
        assert_eq!(a.date.as_deref(), Some("2026"));
        assert_eq!(a.track_number, Some(7));
        assert_eq!(a.disc_number, Some(2));
        assert_eq!(a.composer.as_deref(), Some("Komp"));
        assert_eq!(a.publisher.as_deref(), Some("Verl"));
        assert_eq!(a.duration, Some(Duration::from_millis(95_000)));
        // Nicht-Zahlen → keine Angabe, leere Felder → None
        let b = &p.entries[1];
        assert_eq!(
            (b.title.as_ref(), b.track_number, b.duration),
            (None, None, None)
        );
    }

    #[test]
    fn cursor_and_short_lines() {
        let t =
            "#-----SUMMARY-----#\nPlaybackCursor=-1\n#-----CONTENT-----#\nC:\\a.mp3|T|I\n|leer\n";
        let p = parse(t, Path::new("/x"));
        assert_eq!(p.cursor, None);
        assert_eq!(p.name, None);
        assert_eq!(p.entries.len(), 1, "Zeile ohne Pfad entfällt");
        assert_eq!(p.entries[0].artist.as_deref(), Some("I"));
        // Cursor außerhalb
        let p = parse(
            "#-----SUMMARY-----#\nPlaybackCursor=5\n#-----CONTENT-----#\nC:\\a|\n",
            Path::new("/x"),
        );
        assert_eq!(p.cursor, None);
        // unbekannter Abschnitt wird übersprungen
        let p = parse(
            "#-----FOO-----#\nC:\\x|y\n#-----CONTENT-----#\nC:\\a|b\n",
            Path::new("/x"),
        );
        assert_eq!(p.entries.len(), 1);
    }

    #[test]
    fn paths() {
        let d = std::env::temp_dir().join(format!("jam-aimppl-{}", std::process::id()));
        let lists = d.join("Listen");
        std::fs::create_dir_all(lists.join("Album")).unwrap();
        std::fs::write(lists.join("Album/x.wav"), b"").unwrap();
        // Z: = Wurzel, vorhanden
        let z = format!("Z:{}", lists.join("Album/x.wav").display()).replace('/', "\\");
        assert_eq!(map_path(&z, Path::new("/egal")), lists.join("Album/x.wav"));
        // anderes Laufwerk, gleicher relativer Teil neben der Playlist
        assert_eq!(
            map_path("D:\\Daten\\Listen\\Album\\x.wav", &lists),
            lists.join("Album/x.wav")
        );
        // sonst umgesetzt (nicht verfügbar)
        assert_eq!(
            map_path("D:\\Daten\\Andere\\y.wav", &lists),
            PathBuf::from("/Daten/Andere/y.wav")
        );
        assert_eq!(map_path("Album\\x.wav", &lists), lists.join("Album/x.wav"));
        let _ = std::fs::remove_dir_all(&d);
    }
}
