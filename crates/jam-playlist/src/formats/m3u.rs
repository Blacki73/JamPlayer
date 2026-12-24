//! M3U / M3U8 (einfach und erweitert mit `#EXTINF`).

use std::path::Path;
use std::time::Duration;

use super::{reference, resolve};
use crate::entry::Entry;

pub fn parse(text: &str, base: &Path) -> Vec<Entry> {
    let mut out = Vec::new();
    let mut pending: Option<(Option<Duration>, Option<String>)> = None;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(info) = line.strip_prefix("#EXTINF:") {
            let (dur, title) = info.split_once(',').unwrap_or((info, ""));
            // Attribute (z. B. tvg-…) nach der Dauer ignorieren
            let secs = dur
                .split_whitespace()
                .next()
                .and_then(|d| d.parse::<f64>().ok());
            // BUG-047: „inf“ und riesige Zahlen ließen `from_secs_f64` in Panik geraten
            let duration = secs
                .filter(|s| *s >= 0.0)
                .and_then(|s| Duration::try_from_secs_f64(s).ok());
            let title = Some(title.trim().to_owned()).filter(|t| !t.is_empty());
            pending = Some((duration, title));
            // „Interpret - Titel“ (X2): getrennt übernommen, bis die Tags gelesen sind
            continue;
        }
        if line.starts_with('#') {
            continue;
        }
        let Some(location) = resolve(line, base) else {
            continue;
        };
        let (duration, title) = pending.take().unwrap_or((None, None));
        let (artist, title) = split_artist(title);
        out.push(Entry {
            location: Some(location),
            duration,
            title,
            artist,
            ..Default::default()
        });
    }
    out
}

/// Text nach `#EXTINF:sek,` in Interpret und Titel trennen („Interpret - Titel“, erstes
/// „ - “); ohne Trenner nur Titel.
fn split_artist(text: Option<String>) -> (Option<String>, Option<String>) {
    let Some(t) = text else {
        return (None, None);
    };
    match t.split_once(" - ") {
        Some((a, b)) if !a.trim().is_empty() && !b.trim().is_empty() => {
            (Some(a.trim().to_owned()), Some(b.trim().to_owned()))
        }
        _ => (None, Some(t)),
    }
}

/// Text für `#EXTINF`: „Interpret - Titel“ bzw. nur Titel.
fn extinf_text(e: &Entry) -> String {
    match (&e.artist, &e.title) {
        (Some(a), Some(t)) => format!("{a} - {t}"),
        (_, Some(t)) => t.clone(),
        (Some(a), None) => a.clone(),
        _ => String::new(),
    }
}

pub fn render(entries: &[Entry], base: &Path) -> String {
    let mut s = String::from("#EXTM3U\n");
    for e in entries {
        let Some(loc) = &e.location else { continue };
        if e.title.is_some() || e.artist.is_some() || e.duration.is_some() {
            let secs = e.duration.map_or(-1, |d| d.as_secs_f64().round() as i64);
            s.push_str(&format!("#EXTINF:{secs},{}\n", extinf_text(e)));
        }
        s.push_str(&reference(loc, base));
        s.push('\n');
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Location;

    /// BUG-047 (H1-Fund `playlist`): `#EXTINF:` mit „inf“ oder einer riesigen Zahl ließ
    /// `Duration::from_secs_f64` in Panik geraten. Jetzt ohne Dauer.
    #[test]
    fn huge_durations_are_ignored() {
        let text = format!(
            "#EXTINF:{},A\n/a.mp3\n#EXTINF:inf,B\n/b.mp3\n#EXTINF:1e300,C\n/c.mp3\n",
            "1".repeat(80)
        );
        let e = parse(&text, Path::new("/m"));
        assert_eq!(e.len(), 3);
        assert!(e.iter().all(|e| e.duration.is_none()));
    }

    #[test]
    fn parse_and_roundtrip() {
        let text = "#EXTM3U\r\n#EXTINF:123,Artist – Song\r\nsub/a.flac\r\n\r\n# Kommentar\r\nhttp://x/s\r\n#EXTINF:-1 tvg-id=\"x\",Radio\r\n/abs/b.mp3\r\n";
        let e = parse(text, Path::new("/m"));
        assert_eq!(e.len(), 3);
        assert_eq!(e[0].location, Some(Location::File("/m/sub/a.flac".into())));
        assert_eq!(e[0].duration, Some(Duration::from_secs(123)));
        assert_eq!(e[0].title.as_deref(), Some("Artist – Song"));
        assert_eq!(e[1].location, Some(Location::Url("http://x/s".into())));
        assert_eq!(e[1].title, None);
        assert_eq!(e[2].duration, None);
        assert_eq!(e[2].title.as_deref(), Some("Radio"));

        let out = render(&e, Path::new("/m"));
        assert!(out.contains("#EXTINF:123,Artist – Song\nsub/a.flac\n"));
        assert!(out.contains("#EXTINF:-1,Radio\n/abs/b.mp3\n"));
        let again = parse(&out, Path::new("/m"));
        assert_eq!(again, e);
    }

    /// X2: `#EXTINF:sek,Interpret - Titel` wird getrennt gelesen und so geschrieben.
    #[test]
    fn extinf_artist_title() {
        let e = parse(
            "#EXTM3U\n#EXTINF:61,Die Ärzte - Schrei nach Liebe\n/m/a.mp3\n#EXTINF:5, - x\n/m/b.mp3\n",
            Path::new("/m"),
        );
        assert_eq!(e[0].artist.as_deref(), Some("Die Ärzte"));
        assert_eq!(e[0].title.as_deref(), Some("Schrei nach Liebe"));
        assert_eq!(e[1].artist, None);
        assert_eq!(e[1].title.as_deref(), Some("- x"));
        let out = render(&e, Path::new("/m"));
        assert!(
            out.contains("#EXTINF:61,Die Ärzte - Schrei nach Liebe\na.mp3\n"),
            "{out}"
        );
        assert_eq!(parse(&out, Path::new("/m")), e);
    }
}
