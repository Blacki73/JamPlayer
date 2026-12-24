//! PLS (`[playlist]`, `FileN`/`TitleN`/`LengthN`).

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use super::{reference, resolve};
use crate::entry::Entry;

pub fn parse(text: &str, base: &Path) -> Vec<Entry> {
    let mut items: BTreeMap<u32, Entry> = BTreeMap::new();
    for line in text.lines() {
        let Some((key, value)) = line.trim().split_once('=') else {
            continue;
        };
        let key = key.trim().to_ascii_lowercase();
        let value = value.trim();
        let (field, num) =
            key.split_at(key.find(|c: char| c.is_ascii_digit()).unwrap_or(key.len()));
        let Ok(n) = num.parse::<u32>() else { continue };
        let e = items.entry(n).or_default();
        match field {
            "file" => e.location = resolve(value, base),
            "title" => e.title = Some(value.to_owned()).filter(|t| !t.is_empty()),
            "length" => {
                e.duration = value
                    .parse::<f64>()
                    .ok()
                    .filter(|s| *s >= 0.0)
                    // wie BUG-047 (M3U): „inf“/riesige Werte → keine Dauer
                    .and_then(|s| Duration::try_from_secs_f64(s).ok())
            }
            _ => {}
        }
    }
    items
        .into_values()
        .filter(|e| e.location.is_some())
        .collect()
}

pub fn render(entries: &[Entry], base: &Path) -> String {
    let mut s = String::from("[playlist]\n");
    let mut n = 0;
    for e in entries {
        let Some(loc) = &e.location else { continue };
        n += 1;
        s.push_str(&format!("File{n}={}\n", reference(loc, base)));
        if e.title.is_some() {
            s.push_str(&format!("Title{n}={}\n", super::title_text(e)));
        }
        let secs = e.duration.map_or(-1, |d| d.as_secs_f64().round() as i64);
        s.push_str(&format!("Length{n}={secs}\n"));
    }
    s.push_str(&format!("NumberOfEntries={n}\nVersion=2\n"));
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Location;

    /// Wie BUG-047 (bei der Durchsicht gefunden): `LengthN=inf` bzw. riesige Werte.
    #[test]
    fn huge_lengths_are_ignored() {
        let text = "[playlist]\nFile1=a.mp3\nLength1=inf\nFile2=b.mp3\nLength2=1e300\n";
        let e = parse(text, Path::new("/m"));
        assert_eq!(e.len(), 2);
        assert!(e.iter().all(|e| e.duration.is_none()));
    }

    #[test]
    fn parse_and_roundtrip() {
        let text = "[playlist]\nTitle2=Zwei\nFile2=b.ogg\nFile1=http://radio:8000/\nLength1=-1\nLength2=42\nNumberOfEntries=2\nVersion=2\n";
        let e = parse(text, Path::new("/m"));
        assert_eq!(e.len(), 2);
        assert_eq!(
            e[0].location,
            Some(Location::Url("http://radio:8000/".into()))
        );
        assert_eq!(e[0].duration, None);
        assert_eq!(e[1].location, Some(Location::File("/m/b.ogg".into())));
        assert_eq!(e[1].title.as_deref(), Some("Zwei"));
        assert_eq!(e[1].duration, Some(Duration::from_secs(42)));
        let out = render(&e, Path::new("/m"));
        let again = parse(&out, Path::new("/m"));
        assert_eq!(again[1], e[1]);
        assert_eq!(again[0].location, e[0].location);
        assert!(out.ends_with("NumberOfEntries=2\nVersion=2\n"));
    }
}
