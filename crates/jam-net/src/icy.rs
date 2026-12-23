//! ICY-Metadaten (Icecast/Shoutcast): mit `Icy-MetaData: 1` angefragt, schickt der Server
//! nach je `icy-metaint` Bytes Audiodaten einen Metadatenblock: ein Längenbyte L, dann
//! L × 16 Bytes Text wie `StreamTitle='Interpret - Titel';StreamUrl='';`, mit NUL aufgefüllt.

use std::io::{self, Read};

/// Inhalt eines Metadatenblocks.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IcyMeta {
    /// `StreamTitle`
    pub title: Option<String>,
    /// `StreamUrl`
    pub url: Option<String>,
}

/// Block lesen (Text bis zum ersten NUL; UTF-8, sonst Latin-1).
pub fn parse_meta(block: &[u8]) -> IcyMeta {
    let end = block.iter().position(|&b| b == 0).unwrap_or(block.len());
    let text = decode(&block[..end]);
    IcyMeta {
        title: field(&text, "StreamTitle"),
        url: field(&text, "StreamUrl"),
    }
}

/// Wert von `key='…';`. Der Wert darf `'` und `;` enthalten; er endet am ersten `';`, auf
/// das ein weiterer Schlüssel oder das Ende folgt.
fn field(text: &str, key: &str) -> Option<String> {
    let start = text.find(&format!("{key}='"))? + key.len() + 2;
    let rest = &text[start..];
    let mut end = None;
    for (i, _) in rest.match_indices("';") {
        let after = rest[i + 2..].trim_start();
        let next_key = after.is_empty()
            || after
                .split_once("='")
                .is_some_and(|(k, _)| !k.is_empty() && k.chars().all(char::is_alphanumeric));
        if next_key {
            end = Some(i);
            break;
        }
    }
    let v = match end {
        Some(i) => &rest[..i],
        // ohne Abschluss: bis zum letzten `'`
        None => rest.strip_suffix('\'').unwrap_or(rest),
    };
    Some(v.trim().to_owned())
}

fn decode(b: &[u8]) -> String {
    match std::str::from_utf8(b) {
        Ok(s) => s.to_owned(),
        Err(_) => b.iter().map(|&c| char::from(c)).collect(),
    }
}

/// `StreamTitle` in Interpret und Titel teilen (am ersten „ - “); ohne Trenner nur Titel.
pub fn split_title(s: &str) -> (Option<String>, Option<String>) {
    let s = s.trim();
    if s.is_empty() {
        return (None, None);
    }
    match s.split_once(" - ") {
        Some((a, t)) if !a.trim().is_empty() => (
            Some(a.trim().to_owned()),
            Some(t.trim().to_owned()).filter(|t| !t.is_empty()),
        ),
        _ => (None, Some(s.to_owned())),
    }
}

/// Liest Nutzdaten und trennt die Metadaten heraus; jeder Block geht an `on_meta`. Der Zustand
/// übersteht kurze Lesezugriffe und Fehler des inneren Lesers (Metadaten über Blockgrenzen).
pub struct IcyReader<R> {
    inner: R,
    metaint: usize,
    /// Nutzbytes bis zum nächsten Block
    until_meta: usize,
    /// Länge des laufenden Blocks (Bytes) und schon gelesener Teil
    meta: Option<(usize, Vec<u8>)>,
    on_meta: Box<dyn FnMut(IcyMeta) + Send + Sync>,
}

impl<R: Read> IcyReader<R> {
    /// `metaint` = 0: keine Metadaten (alles Nutzdaten).
    pub fn new(inner: R, metaint: usize, on_meta: Box<dyn FnMut(IcyMeta) + Send + Sync>) -> Self {
        IcyReader {
            inner,
            metaint,
            until_meta: metaint,
            meta: None,
            on_meta,
        }
    }

    /// Metadaten vollständig lesen; `Ok(false)` am Ende des Stroms.
    fn read_meta(&mut self) -> io::Result<bool> {
        loop {
            match self.meta.as_mut() {
                None => {
                    let mut l = [0u8; 1];
                    if self.inner.read(&mut l)? == 0 {
                        return Ok(false);
                    }
                    let len = usize::from(l[0]) * 16;
                    if len == 0 {
                        self.until_meta = self.metaint;
                        return Ok(true);
                    }
                    self.meta = Some((len, Vec::with_capacity(len)));
                }
                Some((len, got)) => {
                    let mut tmp = [0u8; 256];
                    let want = (*len - got.len()).min(tmp.len());
                    let n = self.inner.read(&mut tmp[..want])?;
                    if n == 0 {
                        return Ok(false);
                    }
                    got.extend_from_slice(&tmp[..n]);
                    if got.len() == *len {
                        let (_, block) = self.meta.take().expect("gesetzt");
                        (self.on_meta)(parse_meta(&block));
                        self.until_meta = self.metaint;
                        return Ok(true);
                    }
                }
            }
        }
    }
}

impl<R: Read> Read for IcyReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        if self.metaint == 0 {
            return self.inner.read(buf);
        }
        if self.until_meta == 0 && !self.read_meta()? {
            return Ok(0);
        }
        let max = buf.len().min(self.until_meta);
        let n = self.inner.read(&mut buf[..max])?;
        self.until_meta -= n;
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    /// Block wie vom Server: Längenbyte, Text, NUL-Auffüllung.
    pub(crate) fn block(text: &str) -> Vec<u8> {
        let n = text.len().div_ceil(16);
        let mut v = vec![n as u8];
        v.extend_from_slice(text.as_bytes());
        v.resize(1 + n * 16, 0);
        v
    }

    /// Gibt höchstens `step` Bytes je Aufruf zurück.
    struct Trickle<'a> {
        data: &'a [u8],
        step: usize,
    }

    impl Read for Trickle<'_> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let n = buf.len().min(self.step).min(self.data.len());
            buf[..n].copy_from_slice(&self.data[..n]);
            self.data = &self.data[n..];
            Ok(n)
        }
    }

    #[test]
    fn titles() {
        let m = parse_meta(b"StreamTitle='Band - Lied';StreamUrl='http://x/';\0\0\0");
        assert_eq!(m.title.as_deref(), Some("Band - Lied"));
        assert_eq!(m.url.as_deref(), Some("http://x/"));
        // Apostroph und Semikolon im Titel
        let m = parse_meta(b"StreamTitle='Rock'n'Roll; live - Don't stop';StreamUrl='';");
        assert_eq!(m.title.as_deref(), Some("Rock'n'Roll; live - Don't stop"));
        assert_eq!(m.url.as_deref(), Some(""));
        // Latin-1, ohne Abschluss
        let m = parse_meta(b"StreamTitle='Gr\xfc\xdfe - \xc4rger'");
        assert_eq!(m.title.as_deref(), Some("Grüße - Ärger"));
        assert_eq!(parse_meta(b"\0\0").title, None);
        assert_eq!(
            split_title("A - B - C"),
            (Some("A".into()), Some("B - C".into()))
        );
        assert_eq!(split_title("Nur Titel"), (None, Some("Nur Titel".into())));
        assert_eq!(split_title(" - Titel"), (None, Some("- Titel".into())));
        assert_eq!(split_title("  "), (None, None));
    }

    #[test]
    fn reader_strips_blocks_across_chunk_boundaries() {
        let metaint = 10;
        let mut raw = Vec::new();
        let mut audio = Vec::new();
        for k in 0..4u8 {
            let chunk: Vec<u8> = (0..metaint as u8).map(|i| k * 16 + i).collect();
            raw.extend_from_slice(&chunk);
            audio.extend_from_slice(&chunk);
            match k {
                1 => raw.push(0), // leerer Block
                _ => raw.extend(block(&format!("StreamTitle='Interpret {k} - Titel {k}';"))),
            }
        }
        raw.extend_from_slice(&[0xAA; 3]);
        audio.extend_from_slice(&[0xAA; 3]);
        for step in [1, 3, 7, 64] {
            let seen = Arc::new(Mutex::new(Vec::new()));
            let s2 = seen.clone();
            let mut r = IcyReader::new(
                Trickle { data: &raw, step },
                metaint,
                Box::new(move |m| s2.lock().unwrap().push(m.title.unwrap_or_default())),
            );
            let mut out = Vec::new();
            r.read_to_end(&mut out).unwrap();
            assert_eq!(out, audio, "Schritt {step}");
            assert_eq!(
                *seen.lock().unwrap(),
                [
                    "Interpret 0 - Titel 0",
                    "Interpret 2 - Titel 2",
                    "Interpret 3 - Titel 3"
                ],
                "Schritt {step}"
            );
        }
        // ohne metaint: unverändert
        let mut r = IcyReader::new(&raw[..], 0, Box::new(|_| {}));
        let mut out = Vec::new();
        r.read_to_end(&mut out).unwrap();
        assert_eq!(out, raw);
    }
}
