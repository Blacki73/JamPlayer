//! XSPF (XML Shareable Playlist Format, Version 1).

use std::path::Path;
use std::time::Duration;

use quick_xml::escape::escape;
use quick_xml::events::Event;
use quick_xml::Reader;

use super::{percent_decode, percent_encode_path, resolve, Error};
use crate::entry::{Entry, Location};

pub fn parse(text: &str, base: &Path) -> Result<Vec<Entry>, Error> {
    let mut reader = Reader::from_str(text);
    let mut out = Vec::new();
    let mut path: Vec<String> = Vec::new();
    let mut current: Option<Entry> = None;
    let mut buf = String::new();
    loop {
        let ev = reader
            .read_event()
            .map_err(|e| Error::Parse(format!("XSPF: {e}")))?;
        match ev {
            Event::Start(s) => {
                let name = s.local_name().as_ref().to_owned();
                if name == "track" && path.last().map(String::as_str) == Some("trackList") {
                    current = Some(Entry::default());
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
                if let Some(e) = current.as_mut() {
                    let v = buf.trim();
                    match name.as_str() {
                        "location" if e.location.is_none() => {
                            // URI-Referenz: relative Verweise sind ebenfalls prozentkodiert
                            e.location = if v.contains("://") {
                                resolve(v, base)
                            } else {
                                resolve(&percent_decode(v), base)
                            }
                        }
                        "title" => e.title = Some(v.to_owned()).filter(|s| !s.is_empty()),
                        "creator" => e.artist = Some(v.to_owned()).filter(|s| !s.is_empty()),
                        "album" => e.album = Some(v.to_owned()).filter(|s| !s.is_empty()),
                        "trackNum" => e.track_number = v.parse().ok(),
                        "duration" => e.duration = v.parse::<u64>().ok().map(Duration::from_millis),
                        "track" => {
                            if let Some(e) = current.take() {
                                if e.location.is_some() {
                                    out.push(e);
                                }
                            }
                        }
                        _ => {}
                    }
                }
                buf.clear();
            }
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(out)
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
