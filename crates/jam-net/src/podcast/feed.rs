//! Podcast-Feeds lesen (Y5): RSS 2.0 mit iTunes-Namensraum und Atom 1.0.
//!
//! Zeichensatz: BOM, sonst die Angabe in der XML-Deklaration (`encoding="…"`), sonst UTF-8
//! (ungültige Bytes als Windows-1252). Adressen werden gegen die Feed-Adresse aufgelöst
//! (relative Verweise). Einträge ohne abspielbare Datei (`enclosure`) werden übergangen.
//! Beschreibungen kommen als Klartext ([`plain_text`]: HTML entfernt).

use encoding_rs::Encoding;
use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};

use crate::url::Url;

/// Ein gelesener Feed.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Feed {
    pub title: String,
    /// Webseite
    pub link: String,
    pub description: String,
    pub author: String,
    /// Bild (absolut)
    pub image: String,
    pub episodes: Vec<FeedEpisode>,
}

/// Eine Folge im Feed.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FeedEpisode {
    /// Kennung (`guid` bzw. `id`, sonst die Adresse der Datei)
    pub guid: String,
    pub title: String,
    pub link: String,
    /// Klartext
    pub description: String,
    /// Veröffentlichung (Unix-Sekunden)
    pub published: Option<i64>,
    pub duration_secs: Option<u32>,
    pub episode: Option<u32>,
    pub season: Option<u32>,
    /// `itunes:explicit`
    pub explicit: Option<bool>,
    pub image: String,
    /// Datei (absolut)
    pub url: String,
    pub mime: String,
    pub length: Option<u64>,
}

/// Text in einen String dekodieren (BOM, XML-Deklaration, UTF-8, Windows-1252).
pub fn decode(bytes: &[u8]) -> String {
    if Encoding::for_bom(bytes).is_none() {
        let head = &bytes[..bytes.len().min(256)];
        let head = String::from_utf8_lossy(head);
        if let Some(enc) = declared_encoding(&head) {
            if enc != encoding_rs::UTF_8 {
                return enc.decode_without_bom_handling(bytes).0.into_owned();
            }
        }
    }
    jam_playlist::text::decode(bytes, jam_playlist::text::DEFAULT_FALLBACK)
}

fn declared_encoding(head: &str) -> Option<&'static Encoding> {
    let decl = head.strip_prefix("<?xml")?;
    let decl = &decl[..decl.find("?>")?];
    let i = decl.find("encoding")?;
    let rest = decl[i + 8..].trim_start().strip_prefix('=')?.trim_start();
    let q = rest.chars().next()?;
    if q != '"' && q != '\'' {
        return None;
    }
    let v = &rest[1..];
    let label = &v[..v.find(q)?];
    Encoding::for_label(label.trim().as_bytes())
}

/// Feed aus `bytes` lesen; `base` ist die Adresse des Feeds (für relative Verweise).
pub fn parse(bytes: &[u8], base: &str) -> Result<Feed, String> {
    let text = decode(bytes);
    let mut p = Parser {
        base: Url::parse(base).ok(),
        ..Parser::default()
    };
    let mut reader = Reader::from_str(&text);
    loop {
        let ev = reader
            .read_event()
            .map_err(|e| format!("XML: {e} (Stelle {})", reader.buffer_position()))?;
        match ev {
            Event::Start(s) => {
                p.start(&s)?;
                p.path.push(qname(&s));
                p.buf.clear();
            }
            Event::Empty(s) => {
                p.start(&s)?;
                p.end(&qname(&s), "");
            }
            Event::Text(t) => {
                let v = t.xml10_content();
                p.buf.push_str(&v);
            }
            Event::CData(t) => p.buf.push_str(&t),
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
                match c {
                    Some(c) => p.buf.push(c),
                    // HTML-Entität (z. B. `&nbsp;`) bleibt für plain_text
                    None => {
                        p.buf.push('&');
                        p.buf.push_str(&name);
                        p.buf.push(';');
                    }
                }
            }
            Event::End(_) => {
                let name = p.path.pop().unwrap_or_default();
                let v = std::mem::take(&mut p.buf);
                p.end(&name, &v);
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if !p.root_seen {
        return Err("leeres Dokument".into());
    }
    if p.feed.description.is_empty() {
        p.feed.description = plain_text(&p.feed_summary);
    }
    Ok(p.feed)
}

#[derive(Default)]
struct Parser {
    base: Option<Url>,
    feed: Feed,
    atom: bool,
    root_seen: bool,
    path: Vec<String>,
    buf: String,
    ep: Option<FeedEpisode>,
    summary: String,
    content: String,
    feed_summary: String,
}

impl Parser {
    fn abs(&self, s: &str) -> String {
        let s = s.trim();
        if s.is_empty() {
            return String::new();
        }
        match &self.base {
            Some(b) => b
                .join(s)
                .map(|u| u.to_string())
                .unwrap_or_else(|_| s.to_owned()),
            None => s.to_owned(),
        }
    }

    fn is_entry(&self, l: &str) -> bool {
        if self.atom {
            l == "entry"
        } else {
            l == "item"
        }
    }

    fn start(&mut self, s: &BytesStart) -> Result<(), String> {
        let name = qname(s);
        let l = local(&name).to_owned();
        if !self.root_seen {
            self.root_seen = true;
            match l.as_str() {
                "rss" | "RDF" => {}
                "feed" => self.atom = true,
                other => return Err(format!("kein Feed (Wurzel „{other}“)")),
            }
            return Ok(());
        }
        if self.is_entry(&l) {
            self.ep = Some(FeedEpisode::default());
            self.summary.clear();
            self.content.clear();
            return Ok(());
        }
        let atom = self.atom;
        let href = self.abs(&attr(s, "href"));
        let url = self.abs(&attr(s, "url"));
        if let Some(e) = self.ep.as_mut() {
            match name.as_str() {
                "enclosure" if e.url.is_empty() => {
                    e.url = url;
                    e.mime = attr(s, "type");
                    e.length = attr(s, "length").trim().parse().ok().filter(|&n| n > 0);
                }
                "itunes:image" => e.image = href,
                "media:content" if e.url.is_empty() => {
                    let t = attr(s, "type");
                    if t.starts_with("audio/") || t.starts_with("video/") {
                        e.url = url;
                        e.mime = t;
                    }
                }
                _ if atom && l == "link" => {
                    let rel = attr(s, "rel");
                    if rel == "enclosure" && e.url.is_empty() {
                        e.url = href;
                        e.mime = attr(s, "type");
                        e.length = attr(s, "length").trim().parse().ok().filter(|&n| n > 0);
                    } else if (rel.is_empty() || rel == "alternate") && e.link.is_empty() {
                        e.link = href;
                    }
                }
                _ => {}
            }
        } else {
            match name.as_str() {
                "itunes:image" if self.feed.image.is_empty() => {
                    self.feed.image = self.abs(&attr(s, "href"))
                }
                _ if atom && l == "link" => {
                    let rel = attr(s, "rel");
                    if (rel.is_empty() || rel == "alternate") && self.feed.link.is_empty() {
                        self.feed.link = self.abs(&attr(s, "href"));
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn end(&mut self, name: &str, value: &str) {
        let l = local(name);
        let v = value.trim();
        if self.is_entry(l) {
            if let Some(mut e) = self.ep.take() {
                if e.description.is_empty() {
                    let src = if self.content.trim().is_empty() {
                        &self.summary
                    } else {
                        &self.content
                    };
                    e.description = plain_text(src);
                }
                if e.guid.is_empty() {
                    e.guid = e.url.clone();
                }
                e.title = plain_text(&e.title);
                // ohne Datei kein Eintrag
                if !e.url.is_empty() {
                    self.feed.episodes.push(e);
                }
            }
            return;
        }
        let atom = self.atom;
        let link = (!atom && name == "link").then(|| self.abs(v));
        if let Some(e) = self.ep.as_mut() {
            match name {
                "title" if e.title.is_empty() => e.title = v.to_owned(),
                "itunes:title" if !v.is_empty() => e.title = v.to_owned(),
                "link" if e.link.is_empty() => {
                    if let Some(l) = link {
                        e.link = l;
                    }
                }
                "guid" | "id" if !v.is_empty() => e.guid = v.to_owned(),
                "pubDate" | "published" | "dc:date" => {
                    if let Some(t) = parse_date(v) {
                        e.published = Some(t);
                    }
                }
                "updated" if e.published.is_none() => e.published = parse_date(v),
                "itunes:duration" => e.duration_secs = parse_duration(v),
                "itunes:episode" => e.episode = v.parse().ok(),
                "itunes:season" => e.season = v.parse().ok(),
                "itunes:explicit" => e.explicit = parse_explicit(v),
                "description" | "summary" | "itunes:summary" if self.summary.trim().is_empty() => {
                    self.summary = value.to_owned()
                }
                "content:encoded" | "content" => self.content = value.to_owned(),
                _ => {}
            }
            return;
        }
        let parent = self
            .path
            .last()
            .map(|p| local(p).to_owned())
            .unwrap_or_default();
        match name {
            "title" if parent == "image" => {}
            "url" if parent == "image" && self.feed.image.is_empty() => {
                self.feed.image = self.abs(v)
            }
            "title" if self.feed.title.is_empty() => self.feed.title = plain_text(v),
            "link" if !atom && self.feed.link.is_empty() => self.feed.link = self.abs(v),
            "icon" | "logo" if atom && self.feed.image.is_empty() => self.feed.image = self.abs(v),
            "description" | "subtitle" | "itunes:summary"
                if self.feed_summary.trim().is_empty() =>
            {
                self.feed_summary = value.to_owned()
            }
            "itunes:author" | "name" if self.feed.author.is_empty() => {
                self.feed.author = v.to_owned()
            }
            _ => {}
        }
    }
}

fn qname(s: &BytesStart) -> String {
    s.name().as_ref().to_owned()
}

fn local(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

fn attr(s: &BytesStart, key: &str) -> String {
    s.attributes()
        .flatten()
        .find(|a| a.key.as_ref() == key)
        .map(|a| {
            a.normalized_value(XmlVersion::Implicit1_0)
                .map(|v| v.into_owned())
                .unwrap_or_else(|_| a.value.to_string())
        })
        .unwrap_or_default()
}

/// Datum nach RFC 822/2822 (RSS) oder RFC 3339 (Atom) als Unix-Sekunden.
pub fn parse_date(s: &str) -> Option<i64> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    if let Ok(d) = chrono::DateTime::parse_from_rfc3339(s) {
        return Some(d.timestamp());
    }
    if let Ok(d) = chrono::DateTime::parse_from_rfc2822(s) {
        return Some(d.timestamp());
    }
    // ohne Wochentag bzw. mit falschem Wochentag
    let rest = s.split_once(',').map_or(s, |(_, r)| r.trim());
    if let Ok(d) = chrono::DateTime::parse_from_rfc2822(rest) {
        return Some(d.timestamp());
    }
    // nur Datum (JJJJ-MM-TT)
    if let Some(t) = s
        .get(..10)
        .and_then(|d| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").ok())
        .and_then(|d| d.and_hms_opt(0, 0, 0))
    {
        return Some(t.and_utc().timestamp());
    }
    // BUG-104: weitere Formen (Zonen wie `CET`, ausgeschriebene Monate, ohne Sekunden)
    jam_playlist::date::date_key(s)
}

/// `itunes:duration`: Sekunden, `MM:SS` oder `HH:MM:SS`.
pub fn parse_duration(s: &str) -> Option<u32> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    let mut total = 0u32;
    let parts: Vec<&str> = s.split(':').collect();
    if parts.len() > 3 {
        return None;
    }
    for p in &parts {
        // Bruchteile von Sekunden weglassen
        let p = p.split('.').next().unwrap_or("");
        let n: u32 = p.trim().parse().ok()?;
        total = total.checked_mul(60)?.checked_add(n)?;
    }
    (total > 0).then_some(total)
}

fn parse_explicit(s: &str) -> Option<bool> {
    match s.trim().to_ascii_lowercase().as_str() {
        "yes" | "true" | "explicit" => Some(true),
        "no" | "false" | "clean" => Some(false),
        _ => None,
    }
}

/// HTML in Klartext: Tags entfernt (Absätze und Zeilenumbrüche als neue Zeile, Listen mit
/// „• “), `script`/`style` samt Inhalt weg, Entitäten aufgelöst, Leerraum zusammengefasst.
pub fn plain_text(html: &str) -> String {
    let mut out = String::new();
    let mut rest = html;
    while let Some(i) = rest.find('<') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        let tagish = after
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '/' || c == '!');
        let Some(j) = after.find('>').filter(|_| tagish) else {
            // kein Tag: `<` bleibt
            out.push('<');
            rest = after;
            continue;
        };
        let tag = after[..j].trim().to_ascii_lowercase();
        let tname: String = tag
            .trim_start_matches('/')
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric())
            .collect();
        rest = &after[j + 1..];
        if (tname == "script" || tname == "style") && !tag.starts_with('/') {
            let close = format!("</{tname}");
            let lower = rest.to_ascii_lowercase();
            rest = match lower.find(&close) {
                Some(k) => {
                    let r = &rest[k..];
                    r.find('>').map_or("", |e| &r[e + 1..])
                }
                None => "",
            };
            continue;
        }
        match tname.as_str() {
            "br" | "p" | "div" | "tr" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "ul" | "ol"
            | "blockquote" => out.push('\n'),
            "li" if !tag.starts_with('/') => out.push_str("\n• "),
            "td" | "th" => out.push(' '),
            _ => {}
        }
    }
    out.push_str(rest);
    let decoded = decode_entities(&out);
    let mut lines: Vec<String> = Vec::new();
    for line in decoded.lines() {
        let l = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if l.is_empty() {
            if lines.last().is_some_and(|p| !p.is_empty()) {
                lines.push(String::new());
            }
        } else {
            lines.push(l);
        }
    }
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    lines.join("\n")
}

fn decode_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        let end = after.find(';').filter(|&k| {
            k <= 10
                && after[..k]
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '#')
        });
        let Some(k) = end else {
            out.push('&');
            rest = after;
            continue;
        };
        let name = &after[..k];
        let c = match name {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            "ndash" => Some('–'),
            "mdash" => Some('—'),
            "hellip" => Some('…'),
            "laquo" => Some('«'),
            "raquo" => Some('»'),
            "auml" => Some('ä'),
            "ouml" => Some('ö'),
            "uuml" => Some('ü'),
            "Auml" => Some('Ä'),
            "Ouml" => Some('Ö'),
            "Uuml" => Some('Ü'),
            "szlig" => Some('ß'),
            "eacute" => Some('é'),
            "copy" => Some('©'),
            n if n.starts_with("#x") || n.starts_with("#X") => u32::from_str_radix(&n[2..], 16)
                .ok()
                .and_then(char::from_u32),
            n if n.starts_with('#') => n[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        };
        match c {
            Some(c) => out.push(c),
            None => {
                out.push('&');
                out.push_str(name);
                out.push(';');
            }
        }
        rest = &after[k + 1..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const RSS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd"
     xmlns:content="http://purl.org/rss/1.0/modules/content/">
<channel>
  <title>Eigene &amp; Probe</title>
  <link>https://example.invalid/</link>
  <description><![CDATA[<p>Ein <b>Test</b>-Podcast</p>]]></description>
  <itunes:author>Team</itunes:author>
  <itunes:image href="bilder/cover.png"/>
  <item>
    <title>Folge 2</title>
    <guid isPermaLink="false">ep-2</guid>
    <pubDate>Tue, 01 Dec 2026 10:00:00 +0100</pubDate>
    <enclosure url="/media/ep2.mp3" length="12345" type="audio/mpeg"/>
    <itunes:duration>1:02:03</itunes:duration>
    <itunes:episode>2</itunes:episode>
    <itunes:season>1</itunes:season>
    <itunes:explicit>no</itunes:explicit>
    <content:encoded><![CDATA[<p>Erster&nbsp;Absatz</p><ul><li>Punkt</li></ul><script>x()</script>]]></content:encoded>
    <description>kurz</description>
  </item>
  <item>
    <title>Ohne Datei</title>
    <guid>kaputt</guid>
  </item>
  <item>
    <title>Folge 1</title>
    <pubDate>Mon, 30 Nov 2026 08:00:00 GMT</pubDate>
    <enclosure url="ep1.mp3" type="audio/mpeg"/>
    <itunes:duration>754</itunes:duration>
    <description>&lt;i&gt;Kursiv&lt;/i&gt; &amp;amp; mehr</description>
  </item>
</channel>
</rss>"#;

    #[test]
    fn rss_with_itunes_relative_urls_and_broken_entries() {
        let f = parse(RSS.as_bytes(), "http://127.0.0.1:9/feeds/feed.xml").unwrap();
        assert_eq!(f.title, "Eigene & Probe");
        assert_eq!(f.description, "Ein Test-Podcast");
        assert_eq!(f.author, "Team");
        assert_eq!(f.image, "http://127.0.0.1:9/feeds/bilder/cover.png");
        assert_eq!(f.episodes.len(), 2, "Eintrag ohne Datei übergangen");
        let e = &f.episodes[0];
        assert_eq!(e.guid, "ep-2");
        assert_eq!(e.url, "http://127.0.0.1:9/media/ep2.mp3");
        assert_eq!(e.length, Some(12345));
        assert_eq!(e.duration_secs, Some(3723));
        assert_eq!(
            (e.episode, e.season, e.explicit),
            (Some(2), Some(1), Some(false))
        );
        assert_eq!(e.published, Some(1_796_115_600));
        assert_eq!(e.description, "Erster Absatz\n\n• Punkt");
        let e = &f.episodes[1];
        assert_eq!(e.guid, "http://127.0.0.1:9/feeds/ep1.mp3");
        assert_eq!(e.duration_secs, Some(754));
        assert_eq!(e.description, "Kursiv &amp; mehr".replace("&amp;", "&"));
        assert_eq!(e.published, Some(1_796_025_600));
    }

    #[test]
    fn atom_and_charsets() {
        let atom = r#"<?xml version="1.0" encoding="utf-8"?>
<feed xmlns="http://www.w3.org/2005/Atom">
  <title>Atom-Probe</title>
  <link rel="alternate" href="https://example.invalid/atom"/>
  <logo>logo.png</logo>
  <entry>
    <title type="html">Teil &lt;eins&gt;</title>
    <id>urn:a:1</id>
    <updated>2026-12-01T12:00:00Z</updated>
    <link rel="enclosure" href="a1.ogg" type="audio/ogg" length="99"/>
    <summary type="html">&lt;p&gt;Hallo&lt;/p&gt;</summary>
  </entry>
</feed>"#;
        let f = parse(atom.as_bytes(), "https://127.0.0.1/x/atom.xml").unwrap();
        assert_eq!(f.title, "Atom-Probe");
        assert_eq!(f.image, "https://127.0.0.1/x/logo.png");
        assert_eq!(f.link, "https://example.invalid/atom");
        let e = &f.episodes[0];
        assert_eq!(e.title, "Teil");
        assert_eq!(e.url, "https://127.0.0.1/x/a1.ogg");
        assert_eq!(e.mime, "audio/ogg");
        assert_eq!(e.description, "Hallo");
        assert_eq!(e.published, Some(1_796_126_400));
        // ISO-8859-1 laut Deklaration
        let mut latin =
            b"<?xml version='1.0' encoding='ISO-8859-1'?><rss><channel><title>Gr".to_vec();
        latin.extend_from_slice(&[0xFC, 0xDF, 0x65]);
        latin.extend_from_slice(b"</title><item><title>\xC4</title><enclosure url='http://h/a.mp3'/></item></channel></rss>");
        let f = parse(&latin, "http://h/f").unwrap();
        assert_eq!(f.title, "Grüße");
        assert_eq!(f.episodes[0].title, "Ä");
        // UTF-16 mit BOM
        let mut u16 = vec![0xFF, 0xFE];
        for c in "<rss><channel><title>ü</title></channel></rss>".encode_utf16() {
            u16.extend_from_slice(&c.to_le_bytes());
        }
        assert_eq!(parse(&u16, "http://h/f").unwrap().title, "ü");
        // kein Feed bzw. kaputtes XML
        assert!(parse(b"<html><body/></html>", "http://h/").is_err());
        assert!(parse(b"<rss><channel><title>x</channel>", "http://h/").is_err());
    }

    #[test]
    fn durations_dates_and_plain_text() {
        assert_eq!(parse_duration("90"), Some(90));
        assert_eq!(parse_duration("01:30"), Some(90));
        assert_eq!(parse_duration("1:00:00.5"), Some(3600));
        assert_eq!(parse_duration("x"), None);
        assert_eq!(parse_date("2026-12-01"), Some(1_796_083_200));
        assert_eq!(
            parse_date("Wed, 01 Dec 2026 00:00:00 +0000"),
            Some(1_796_083_200)
        );
        assert_eq!(parse_date("unsinn"), None);
        // BUG-104: Zonennamen und ausgeschriebene Monate
        assert_eq!(
            parse_date("Tuesday, 1 December 2026 01:00:00 CET"),
            Some(1_796_083_200)
        );
        assert_eq!(
            parse_date("Tue, 01 Dec 2026 02:00 CEST"),
            Some(1_796_083_200)
        );
        assert_eq!(
            plain_text("a<br/>b <style>p{}</style>c &#x263A; &#9731; &unbekannt;"),
            "a\nb c ☺ ☃ &unbekannt;"
        );
        assert_eq!(plain_text("1 < 2 und 3 > 2"), "1 < 2 und 3 > 2");
    }
}
