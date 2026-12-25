//! OPML 2.0 für Podcast-Abos (Y5): Export und Import (`outline` mit `xmlUrl`, auch
//! verschachtelt in Ordnern).

use quick_xml::escape::escape;
use quick_xml::events::Event;
use quick_xml::{Reader, XmlVersion};

/// Ein Abo in der OPML-Datei.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outline {
    pub url: String,
    pub title: String,
}

/// OPML-Text mit den Abos.
pub fn export(items: &[Outline]) -> String {
    let mut s = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<opml version=\"2.0\">\n  <head>\n    \
         <title>JAM|Player – Podcasts</title>\n  </head>\n  <body>\n",
    );
    for o in items {
        let t = escape(o.title.as_str());
        s.push_str(&format!(
            "    <outline type=\"rss\" text=\"{t}\" title=\"{t}\" xmlUrl=\"{}\"/>\n",
            escape(o.url.as_str())
        ));
    }
    s.push_str("  </body>\n</opml>\n");
    s
}

/// Abos aus OPML lesen (Reihenfolge wie in der Datei, doppelte Adressen einmal).
pub fn import(bytes: &[u8]) -> Result<Vec<Outline>, String> {
    // H2: dieselbe Grenze wie für Feeds
    if bytes.len() > super::MAX_FEED {
        return Err(format!(
            "OPML: Datei größer als {} MiB",
            super::MAX_FEED >> 20
        ));
    }
    let text = super::feed::decode(bytes);
    let mut reader = Reader::from_str(&text);
    let mut out: Vec<Outline> = Vec::new();
    let mut root = false;
    loop {
        match reader.read_event().map_err(|e| format!("OPML: {e}"))? {
            Event::Start(s) | Event::Empty(s) => {
                let name = s.local_name().as_ref().to_owned();
                if !root {
                    if name != "opml" {
                        return Err(format!("keine OPML-Datei (Wurzel „{name}“)"));
                    }
                    root = true;
                }
                if name != "outline" {
                    continue;
                }
                let mut url = String::new();
                let mut title = String::new();
                let mut text_attr = String::new();
                for a in s.attributes().flatten() {
                    let v = a
                        .normalized_value(XmlVersion::Implicit1_0)
                        .map(|v| v.into_owned())
                        .unwrap_or_default();
                    match a.key.as_ref() {
                        "xmlUrl" | "xmlurl" | "url" => url = v.trim().to_owned(),
                        "title" => title = v,
                        "text" => text_attr = v,
                        _ => {}
                    }
                }
                let lower = url.to_ascii_lowercase();
                if !(lower.starts_with("http://") || lower.starts_with("https://")) {
                    continue;
                }
                if title.trim().is_empty() {
                    title = text_attr;
                }
                if !out.iter().any(|o| o.url == url) {
                    out.push(Outline {
                        url,
                        title: title.trim().to_owned(),
                    });
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if !root {
        return Err("leeres Dokument".into());
    }
    Ok(out)
}
