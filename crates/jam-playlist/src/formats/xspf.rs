//! XSPF (XML Shareable Playlist Format, Version 1).
//!
//! H5c: AIMP-Erweiterungen beim Lesen (`playlist-xspf-aimp.md` v0.1). Maßgeblich ist das
//! Attribut `application` von `<extension>` (Namensraum der Elemente: `aimp`):
//! - `…/summary/0` an `<playlist>`: `prop` `Name` (Playlist-Name, falls kein `<title>`
//!   [UNBESTÄTIGT, Vorschlag der Spec]) und `PlaybackCursor`;
//! - `…/track/0` an `<track>`: `clipStart`/`clipFinish` (Sekunden, nur als Paar) → Abschnitt
//!   der Datei, `state` 10 → deaktiviert; übrige Angaben (`bits`, `size`, `fileURI` …) entfallen;
//! - `…/settings/0`, `…/group/0`, `…/preimage/0` und fremde Erweiterungen: übersprungen (ihr
//!   Inhalt, etwa `title` einer Gruppe, gilt nicht für den Eintrag).

use std::path::Path;
use std::time::Duration;

use quick_xml::escape::escape;
use quick_xml::events::Event;
use quick_xml::{Reader, XmlVersion};

use super::aimppl::Parsed;
use super::{percent_decode, percent_encode_path, resolve, Error};
use crate::entry::{Entry, Location, Range};

/// `application` der AIMP-Erweiterungen (§1).
const AIMP_SUMMARY: &str = "http://www.aimp.ru/playlist/summary/0";
const AIMP_TRACK: &str = "http://www.aimp.ru/playlist/track/0";

pub fn parse(text: &str, base: &Path) -> Result<Vec<Entry>, Error> {
    parse_list(text, base).map(|p| p.entries)
}

/// Wie [`parse`], dazu Name (`<title>`, sonst AIMP-Zusammenfassung) und markierter Eintrag.
pub fn parse_list(text: &str, base: &Path) -> Result<Parsed, Error> {
    let mut reader = Reader::from_str(text);
    let mut out = Parsed::default();
    let mut path: Vec<String> = Vec::new();
    let mut current: Option<Entry> = None;
    let mut buf = String::new();
    // offene `<extension>`: (Tiefe in `path`, `application`)
    let mut ext: Option<(usize, String)> = None;
    let mut prop: Option<String> = None;
    let (mut clip_start, mut clip_finish): (Option<f64>, Option<f64>) = (None, None);
    let (mut title, mut summary_name, mut cursor): (Option<String>, Option<String>, Option<i64>) =
        (None, None, None);
    loop {
        let ev = reader
            .read_event()
            .map_err(|e| Error::Parse(format!("XSPF: {e}")))?;
        match ev {
            Event::Start(s) => {
                let name = s.local_name().as_ref().to_owned();
                if name == "track" && path.last().map(String::as_str) == Some("trackList") {
                    current = Some(Entry::default());
                    clip_start = None;
                    clip_finish = None;
                }
                let attr = |key: &str| {
                    s.attributes()
                        .flatten()
                        .find(|a| a.key.local_name().as_ref() == key)
                        .and_then(|a| {
                            a.normalized_value(XmlVersion::Implicit1_0)
                                .ok()
                                .map(|v| v.into_owned())
                        })
                };
                if name == "extension" && ext.is_none() {
                    ext = Some((path.len(), attr("application").unwrap_or_default()));
                }
                if name == "prop" {
                    prop = attr("name");
                }
                path.push(name);
                buf.clear();
            }
            Event::Text(t) => buf.push_str(&t.xml10_content()),
            Event::CData(t) => buf.push_str(&t),
            Event::GeneralRef(r) => {
                let name = r.to_string();
                let c = match name.as_str() {
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "amp" => Some('&'),
                    "apos" => Some('\''),
                    "quot" => Some('"'),
                    _ => r.resolve_char_ref().ok().flatten(),
                };
                if let Some(c) = c {
                    buf.push(c);
                }
            }
            Event::End(_) => {
                let name = path.pop().unwrap_or_default();
                let v = buf.trim().to_owned();
                let app = ext.as_ref().map(|(_, a)| a.as_str());
                match app {
                    // Inhalt einer Erweiterung
                    Some(a) if name != "extension" => {
                        if a == AIMP_SUMMARY && name == "prop" {
                            match prop.take().as_deref() {
                                Some("Name") if !v.is_empty() => summary_name = Some(v.clone()),
                                Some("PlaybackCursor") => cursor = v.parse().ok(),
                                _ => {}
                            }
                        }
                        if let (true, Some(e)) = (a == AIMP_TRACK, current.as_mut()) {
                            match name.as_str() {
                                "clipStart" => clip_start = v.replace(',', ".").parse().ok(),
                                "clipFinish" => clip_finish = v.replace(',', ".").parse().ok(),
                                "state" => e.disabled = v.parse::<i64>().ok() == Some(10),
                                _ => {}
                            }
                        }
                    }
                    _ => {
                        if name == "extension" {
                            ext = ext.filter(|(d, _)| *d != path.len());
                        } else if name == "title" && current.is_none() && path.len() == 1 {
                            title = Some(v.clone()).filter(|s| !s.is_empty());
                        }
                        if let Some(e) = current.as_mut() {
                            match name.as_str() {
                                "location" if e.location.is_none() => {
                                    // URI-Referenz: relative Verweise sind ebenfalls
                                    // prozentkodiert
                                    e.location = if v.contains("://") {
                                        resolve(&v, base)
                                    } else {
                                        resolve(&percent_decode(&v), base)
                                    }
                                }
                                "title" => e.title = Some(v.clone()).filter(|s| !s.is_empty()),
                                "creator" => e.artist = Some(v.clone()).filter(|s| !s.is_empty()),
                                "album" => e.album = Some(v.clone()).filter(|s| !s.is_empty()),
                                "trackNum" => e.track_number = v.parse().ok(),
                                "duration" => {
                                    e.duration = v.parse::<u64>().ok().map(Duration::from_millis)
                                }
                                "track" => {
                                    if let Some(mut e) = current.take() {
                                        apply_clip(&mut e, clip_start, clip_finish);
                                        if e.location.is_some() {
                                            out.entries.push(e);
                                        }
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
                buf.clear();
            }
            Event::Eof => break,
            _ => {}
        }
    }
    out.name = title.or(summary_name);
    out.cursor = cursor
        .and_then(|c| usize::try_from(c).ok())
        .filter(|&c| c < out.entries.len());
    Ok(out)
}

/// `clipStart`/`clipFinish` (Sekunden) als Abschnitt der Datei; nur als Paar mit
/// Ende nach dem Anfang, sonst die ganze Datei (§4, Testfall 5).
fn apply_clip(e: &mut Entry, start: Option<f64>, finish: Option<f64>) {
    let (Some(s), Some(f)) = (start, finish) else {
        return;
    };
    if !(s.is_finite() && f.is_finite() && s >= 0.0 && f > s) {
        return;
    }
    let (s, f) = (Duration::from_secs_f64(s), Duration::from_secs_f64(f));
    e.range = Some(Range {
        start: s,
        end: Some(f),
    });
    e.duration = Some(f - s);
}

pub fn render(entries: &[Entry], base: &Path) -> String {
    let mut s = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<playlist version=\"1\" xmlns=\"http://xspf.org/ns/0/\">\n  <trackList>\n",
    );
    for e in entries {
        let Some(loc) = &e.location else { continue };
        let location = match loc {
            Location::Url(u) => u.clone(),
            // X2: immer eine absolute `file://`-URI (prozentkodiert); relative Pfade gelten
            // vom Ordner der Playlist aus
            Location::File(p) if p.is_absolute() => percent_encode_path(p),
            Location::File(p) => percent_encode_path(&base.join(p)),
        };
        s.push_str("    <track>\n");
        let mut field = |tag: &str, v: &str| {
            s.push_str(&format!("      <{tag}>{}</{tag}>\n", escape(v)));
        };
        field("location", &location);
        if let Some(v) = &e.title {
            field("title", v);
        }
        if let Some(v) = &e.artist {
            field("creator", v);
        }
        if let Some(v) = &e.album {
            field("album", v);
        }
        if let Some(n) = e.track_number {
            field("trackNum", &n.to_string());
        }
        if let Some(d) = e.duration {
            field("duration", &d.as_millis().to_string());
        }
        s.push_str("    </track>\n");
    }
    s.push_str("  </trackList>\n</playlist>\n");
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_roundtrip() {
        let text = r#"<?xml version="1.0" encoding="UTF-8"?>
<playlist version="1" xmlns="http://xspf.org/ns/0/">
  <title>Liste</title>
  <trackList>
    <track>
      <location>file:///music/R%26B/a%20b.flac</location>
      <title>Rock &amp; Roll &#x263A;</title>
      <creator><![CDATA[A<B]]></creator>
      <album>Alb</album>
      <trackNum>3</trackNum>
      <duration>61500</duration>
    </track>
    <track><title>ohne Ort</title></track>
    <track><location>rel/c.ogg</location></track>
  </trackList>
</playlist>"#;
        let e = parse(text, Path::new("/m")).unwrap();
        assert_eq!(e.len(), 2);
        assert_eq!(
            e[0].location,
            Some(Location::File("/music/R&B/a b.flac".into()))
        );
        assert_eq!(e[0].title.as_deref(), Some("Rock & Roll ☺"));
        assert_eq!(e[0].artist.as_deref(), Some("A<B"));
        assert_eq!(e[0].track_number, Some(3));
        assert_eq!(e[0].duration, Some(Duration::from_millis(61_500)));
        assert_eq!(e[1].location, Some(Location::File("/m/rel/c.ogg".into())));

        let out = render(&e, Path::new("/m"));
        assert!(out.contains("<location>file:///m/rel/c.ogg</location>"));
        assert!(out.contains("<location>file:///music/R%26B/a%20b.flac</location>"));
        assert_eq!(parse(&out, Path::new("/m")).unwrap(), e);
        // anderer Ort der Playlist: gleiche Einträge
        assert_eq!(parse(&out, Path::new("/anders")).unwrap(), e);
    }

    #[test]
    fn broken_xml_is_an_error() {
        assert!(parse("<playlist><trackList><track></playlist>", Path::new("/")).is_err());
    }
}
