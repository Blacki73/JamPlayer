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
            let duration = secs.filter(|s| *s >= 0.0).map(Duration::from_secs_f64);
            let title = Some(title.trim().to_owned()).filter(|t| !t.is_empty());
            pending = Some((duration, title));
            continue;
        }
        if line.starts_with('#') {
            continue;
        }
        let Some(location) = resolve(line, base) else {
            continue;
        };
        let (duration, title) = pending.take().unwrap_or((None, None));
        out.push(Entry {
            location: Some(location),
            duration,
            title,
            ..Default::default()
        });
    }
    out
}

pub fn render(entries: &[Entry], base: &Path) -> String {
    let mut s = String::from("#EXTM3U\n");
    for e in entries {
        let Some(loc) = &e.location else { continue };
        if e.title.is_some() || e.duration.is_some() {
            let secs = e.duration.map_or(-1, |d| d.as_secs_f64().round() as i64);
            s.push_str(&format!("#EXTINF:{secs},{}\n", super::title_text(e)));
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
}
