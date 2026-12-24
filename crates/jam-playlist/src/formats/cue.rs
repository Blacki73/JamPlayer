//! CUE-Sheets: jede `TRACK` wird ein Eintrag mit Abschnitt der referenzierten Datei.
//!
//! Abschnittsgrenzen: Beginn = `INDEX 01`, Ende = `INDEX 01` des nächsten Titels derselben Datei
//! (die Vorlaufpause `INDEX 00` gehört damit zum vorherigen Titel). Ob das Original die Pause so
//! zuordnet, ist [UNBESTÄTIGT].

use std::path::Path;
use std::time::Duration;

use super::resolve;
use crate::entry::{Entry, Location, Range};

/// Zeit im CUE-Format `mm:ss:ff` (75 Frames je Sekunde).
pub fn parse_time(s: &str) -> Option<Duration> {
    let mut it = s.trim().split(':');
    let m: u64 = it.next()?.parse().ok()?;
    let sec: u64 = it.next()?.parse().ok()?;
    let f: u64 = it.next()?.parse().ok()?;
    if it.next().is_some() || sec >= 60 || f >= 75 {
        return None;
    }
    // BUG-048: riesige Minutenzahlen liefen über – dann keine Zeit
    let frames = m
        .checked_mul(60)?
        .checked_add(sec)?
        .checked_mul(75)?
        .checked_add(f)?;
    Some(Duration::from_nanos(
        u64::try_from(u128::from(frames) * 1_000_000_000 / 75).ok()?,
    ))
}

/// Zerlegt eine Zeile in Wörter; Anführungszeichen fassen zusammen.
fn tokens(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut has = false;
    for c in line.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                has = true;
            }
            c if c.is_whitespace() && !quoted => {
                if has {
                    out.push(std::mem::take(&mut cur));
                    has = false;
                }
            }
            c => {
                cur.push(c);
                has = true;
            }
        }
    }
    if has {
        out.push(cur);
    }
    out
}

struct Track {
    number: u32,
    file: Option<Location>,
    title: Option<String>,
    performer: Option<String>,
    start: Option<Duration>,
    genre: Option<String>,
    date: Option<String>,
}

pub fn parse(text: &str, base: &Path) -> Vec<Entry> {
    let mut album = None;
    let mut album_artist = None;
    let mut genre = None;
    let mut date = None;
    let mut file: Option<Location> = None;
    let mut tracks: Vec<Track> = Vec::new();

    for line in text.lines() {
        let t = tokens(line);
        let Some(cmd) = t.first().map(|s| s.to_ascii_uppercase()) else {
            continue;
        };
        let arg = |i: usize| t.get(i).cloned().filter(|s| !s.is_empty());
        let in_track = tracks.last_mut();
        match cmd.as_str() {
            "FILE" => file = arg(1).and_then(|f| resolve(&f, base)),
            "TRACK" => tracks.push(Track {
                number: arg(1).and_then(|n| n.parse().ok()).unwrap_or(0),
                file: file.clone(),
                title: None,
                performer: None,
                start: None,
                genre: None,
                date: None,
            }),
            "TITLE" => match in_track {
                Some(tr) => tr.title = arg(1),
                None => album = arg(1),
            },
            "PERFORMER" => match in_track {
                Some(tr) => tr.performer = arg(1),
                None => album_artist = arg(1),
            },
            "INDEX" => {
                if let (Some(tr), Some("01")) = (in_track, t.get(1).map(String::as_str)) {
                    tr.start = arg(2).and_then(|s| parse_time(&s));
                }
            }
            "REM" => {
                let key = arg(1).map(|k| k.to_ascii_uppercase());
                let val = arg(2);
                match (key.as_deref(), in_track) {
                    (Some("GENRE"), Some(tr)) => tr.genre = val,
                    (Some("GENRE"), None) => genre = val,
                    (Some("DATE"), Some(tr)) => tr.date = val,
                    (Some("DATE"), None) => date = val,
                    _ => {}
                }
            }
            _ => {}
        }
    }

    let mut out = Vec::new();
    for (i, tr) in tracks.iter().enumerate() {
        let (Some(loc), Some(start)) = (&tr.file, tr.start) else {
            continue;
        };
        let end = tracks[i + 1..]
            .iter()
            .find(|n| n.start.is_some())
            .filter(|n| n.file.as_ref() == Some(loc))
            .and_then(|n| n.start);
        out.push(Entry {
            location: Some(loc.clone()),
            range: Some(Range { start, end }),
            title: tr.title.clone(),
            artist: tr.performer.clone().or_else(|| album_artist.clone()),
            album: album.clone(),
            genre: tr.genre.clone().or_else(|| genre.clone()),
            date: tr.date.clone().or_else(|| date.clone()),
            track_number: Some(tr.number),
            duration: end.map(|e| e.saturating_sub(start)),
            ..Default::default()
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHEET: &str = r#"REM GENRE "Art Rock"
REM DATE 1999
PERFORMER "Die Band"
TITLE "Das Album"
FILE "CD 1.flac" WAVE
  TRACK 01 AUDIO
    TITLE "Eins"
    INDEX 01 00:00:00
  TRACK 02 AUDIO
    TITLE "Zwei"
    PERFORMER "Gast"
    INDEX 00 03:58:50
    INDEX 01 04:00:37
  TRACK 03 AUDIO
    TITLE "Drei"
    INDEX 01 07:12:00
FILE "bonus.flac" WAVE
  TRACK 04 AUDIO
    TITLE "Bonus"
    INDEX 01 00:00:00
"#;

    #[test]
    fn time_format() {
        assert_eq!(
            parse_time("04:00:37"),
            Some(Duration::from_nanos(18_037 * 1_000_000_000 / 75))
        );
        assert_eq!(parse_time("00:01:75"), None);
        assert_eq!(parse_time("x"), None);
        assert_eq!(parse_time("99:59:74").unwrap().as_secs(), 99 * 60 + 59);
        // BUG-048 (H1-Fund `playlist`): riesige Minutenzahl lief über
        assert_eq!(parse_time("18446744073709551615:00:00"), None);
        assert_eq!(parse_time("307445734561825860:59:74"), None);
        let e = parse(
            "FILE \"a.wav\" WAVE\n TRACK 01 AUDIO\n INDEX 01 99999999999999999:00:00\n",
            Path::new("/m"),
        );
        assert!(e.len() <= 1);
    }

    #[test]
    fn tracks_and_ranges() {
        let e = parse(SHEET, Path::new("/cd"));
        assert_eq!(e.len(), 4);
        let file = Some(Location::File("/cd/CD 1.flac".into()));
        assert_eq!(e[0].location, file);
        assert_eq!(e[0].title.as_deref(), Some("Eins"));
        assert_eq!(e[0].artist.as_deref(), Some("Die Band"));
        assert_eq!(e[0].album.as_deref(), Some("Das Album"));
        assert_eq!(e[0].genre.as_deref(), Some("Art Rock"));
        assert_eq!(e[0].date.as_deref(), Some("1999"));
        assert_eq!(e[0].range.unwrap().start, Duration::ZERO);
        assert_eq!(e[0].range.unwrap().end, parse_time("04:00:37"));
        assert_eq!(e[1].artist.as_deref(), Some("Gast"));
        assert_eq!(e[1].track_number, Some(2));
        assert_eq!(
            e[2].range.unwrap().end,
            None,
            "letzter Titel der Datei läuft bis zum Ende"
        );
        assert_eq!(e[2].duration, None);
        assert_eq!(e[3].location, Some(Location::File("/cd/bonus.flac".into())));
        assert_eq!(
            e[1].duration,
            Some(parse_time("07:12:00").unwrap() - parse_time("04:00:37").unwrap())
        );
    }
}
