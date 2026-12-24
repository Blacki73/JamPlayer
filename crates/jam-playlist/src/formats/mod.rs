//! Playlist-Formate lesen und schreiben.

pub mod aimppl;
pub mod cue;
pub mod m3u;
pub mod pls;
pub mod xspf;

use std::path::{Component, Path, PathBuf};

use encoding_rs::Encoding;

use crate::entry::{Entry, Location};
use crate::text;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// M3U (Vorgabe-Kodierung bei fehlendem BOM/ungültigem UTF-8: Fallback).
    M3u,
    /// M3U8 (immer UTF-8).
    M3u8,
    Pls,
    Xspf,
    Cue,
    /// `.aimppl4` (nur lesen, X6)
    Aimppl4,
}

impl Format {
    pub fn from_path(path: &Path) -> Option<Self> {
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        Some(match ext.as_str() {
            "m3u" => Format::M3u,
            "m3u8" => Format::M3u8,
            "pls" => Format::Pls,
            "xspf" => Format::Xspf,
            "cue" => Format::Cue,
            "aimppl4" => Format::Aimppl4,
            _ => return None,
        })
    }

    /// Lässt sich dieses Format schreiben? (CUE und `.aimppl4` werden nur gelesen.)
    pub fn writable(self) -> bool {
        !matches!(self, Format::Cue | Format::Aimppl4)
    }
}

#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    UnknownFormat,
    NotWritable,
    Parse(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Io(e) => write!(f, "{e}"),
            Error::UnknownFormat => f.write_str("unbekanntes Playlist-Format"),
            Error::NotWritable => f.write_str("Format kann nicht geschrieben werden"),
            Error::Parse(m) => write!(f, "Formatfehler: {m}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

/// H2: größte Playlist-Datei (64 MiB, weit über einer Liste mit 100 000 Einträgen).
pub const MAX_FILE: u64 = 64 << 20;

/// Datei lesen, höchstens [`MAX_FILE`] Bytes (größere sind ein Fehler).
fn read_limited(path: &Path) -> Result<Vec<u8>, Error> {
    use std::io::Read;
    let mut b = Vec::new();
    std::fs::File::open(path)?
        .take(MAX_FILE + 1)
        .read_to_end(&mut b)?;
    if b.len() as u64 > MAX_FILE {
        return Err(Error::Parse(format!(
            "Datei größer als {} MiB",
            MAX_FILE >> 20
        )));
    }
    Ok(b)
}

/// Liest eine Playlist-Datei mit Name und markiertem Eintrag, soweit das Format sie kennt
/// (`.aimppl4`: `Name`, `PlaybackCursor`; X6; XSPF: `<title>`, AIMP-Zusammenfassung; H5c).
/// Andere Formate: nur die Einträge.
pub fn read_list(path: &Path, fallback: &'static Encoding) -> Result<aimppl::Parsed, Error> {
    if Format::from_path(path) == Some(Format::Aimppl4) {
        let text = text::decode(&read_limited(path)?, fallback);
        let base = path.parent().unwrap_or(Path::new(""));
        return Ok(aimppl::parse(&text, base));
    }
    // H5c: XSPF mit Name (`<title>` bzw. AIMP-Zusammenfassung) und markiertem Eintrag
    if Format::from_path(path) == Some(Format::Xspf) {
        let text = text::decode(&read_limited(path)?, fallback);
        let base = path.parent().unwrap_or(Path::new(""));
        return xspf::parse_list(&text, base);
    }
    Ok(aimppl::Parsed {
        entries: read(path, fallback)?,
        ..Default::default()
    })
}

/// Liest eine Playlist-Datei. Relative Pfade beziehen sich auf ihren Ordner.
pub fn read(path: &Path, fallback: &'static Encoding) -> Result<Vec<Entry>, Error> {
    let format = Format::from_path(path).ok_or(Error::UnknownFormat)?;
    let bytes = read_limited(path)?;
    let text = if format == Format::M3u8 {
        text::decode(&bytes, encoding_rs::UTF_8)
    } else {
        text::decode(&bytes, fallback)
    };
    let base = path.parent().unwrap_or(Path::new(""));
    let mut entries = parse(format, &text, base)?;
    if format == Format::Cue {
        for e in &mut entries {
            e.cue_sheet = Some(path.to_path_buf());
        }
        return Ok(entries);
    }
    // Verweise auf CUE-Sheets durch deren Titel ersetzen (eine Ebene, keine Rekursion)
    let mut out = Vec::with_capacity(entries.len());
    for e in entries {
        let cue = e
            .location
            .as_ref()
            .and_then(Location::as_path)
            .filter(|p| Format::from_path(p) == Some(Format::Cue))
            .map(Path::to_path_buf);
        match cue {
            Some(cue) => match read(&cue, fallback) {
                Ok(tracks) => out.extend(tracks),
                // fehlendes Sheet als Eintrag behalten (wird beim Abspielen gemeldet)
                Err(_) => out.push(e),
            },
            None => out.push(e),
        }
    }
    Ok(out)
}

pub fn parse(format: Format, text: &str, base: &Path) -> Result<Vec<Entry>, Error> {
    match format {
        Format::M3u | Format::M3u8 => Ok(m3u::parse(text, base)),
        Format::Pls => Ok(pls::parse(text, base)),
        Format::Xspf => xspf::parse(text, base),
        Format::Cue => Ok(cue::parse(text, base)),
        Format::Aimppl4 => Ok(aimppl::parse(text, base).entries),
    }
}

/// Schreibt eine Playlist (UTF-8). Dateien unterhalb des Playlist-Ordners werden relativ
/// gespeichert, Abschnitte (CUE-Titel) ohne Abschnittsangabe – Formate ohne diese Möglichkeit
/// verweisen dann auf die ganze Datei.
pub fn write(path: &Path, entries: &[Entry]) -> Result<(), Error> {
    let format = Format::from_path(path).ok_or(Error::UnknownFormat)?;
    let base = path.parent().unwrap_or(Path::new(""));
    let text = render(format, entries, base)?;
    std::fs::write(path, text)?;
    Ok(())
}

pub fn render(format: Format, entries: &[Entry], base: &Path) -> Result<String, Error> {
    let entries = &collapse_cue(entries);
    Ok(match format {
        Format::M3u | Format::M3u8 => m3u::render(entries, base),
        Format::Pls => pls::render(entries, base),
        Format::Xspf => xspf::render(entries, base),
        Format::Cue | Format::Aimppl4 => return Err(Error::NotWritable),
    })
}

/// Formate ohne Abschnitte: aufeinanderfolgende Titel desselben CUE-Sheets werden zu einem
/// Verweis auf das Sheet. Abschnitte ohne bekanntes Sheet verweisen auf die ganze Datei.
fn collapse_cue(entries: &[Entry]) -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::with_capacity(entries.len());
    let mut last_sheet: Option<&Path> = None;
    for e in entries {
        match (&e.range, &e.cue_sheet) {
            (Some(_), Some(sheet)) => {
                if last_sheet != Some(sheet.as_path()) {
                    out.push(Entry::file(sheet.clone()));
                }
                last_sheet = Some(sheet);
            }
            _ => {
                out.push(e.clone());
                last_sheet = None;
            }
        }
    }
    out
}

/// Deutet einen Verweis aus einer Playlist: URL, `file://`-URL, absoluter oder relativer Pfad
/// (Windows-Trennzeichen werden bei relativen Pfaden umgewandelt).
pub fn resolve(reference: &str, base: &Path) -> Option<Location> {
    let r = reference.trim();
    if r.is_empty() {
        return None;
    }
    if let Some(rest) = strip_prefix_ci(r, "file://") {
        // file:///pfad oder file://localhost/pfad
        let rest = rest.strip_prefix("localhost").unwrap_or(rest);
        return Some(Location::File(PathBuf::from(percent_decode(rest))));
    }
    if is_url(r) {
        return Some(Location::Url(r.to_owned()));
    }
    let is_windows_abs =
        r.len() >= 3 && r.as_bytes()[1] == b':' && matches!(r.as_bytes()[2], b'\\' | b'/')
            || r.starts_with("\\\\");
    if is_windows_abs {
        return Some(Location::File(PathBuf::from(r)));
    }
    let p = PathBuf::from(r.replace('\\', "/"));
    Some(Location::File(if p.is_absolute() {
        p
    } else {
        normalize(&base.join(p))
    }))
}

fn strip_prefix_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    s.get(..prefix.len())
        .filter(|head| head.eq_ignore_ascii_case(prefix))
        .map(|_| &s[prefix.len()..])
}

pub(crate) fn is_url(s: &str) -> bool {
    match s.find("://") {
        Some(i) if i > 0 => s[..i]
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')),
        _ => false,
    }
}

/// Entfernt `.` und `..` rein lexikalisch.
fn normalize(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            other => out.push(other),
        }
    }
    out
}

/// Pfad für das Schreiben: relativ, wenn unterhalb von `base`, sonst absolut; URLs unverändert.
pub(crate) fn reference(loc: &Location, base: &Path) -> String {
    match loc {
        Location::Url(u) => u.clone(),
        Location::File(p) => match p.strip_prefix(base) {
            Ok(rel) if !base.as_os_str().is_empty() => rel.to_string_lossy().into_owned(),
            _ => p.to_string_lossy().into_owned(),
        },
    }
}

/// Titeltext für Formate ohne eigenes Interpretenfeld: „Interpret – Titel“ oder nur Titel.
pub(crate) fn title_text(e: &Entry) -> String {
    match (&e.artist, &e.title) {
        (Some(a), Some(t)) => format!("{a} – {t}"),
        (_, Some(t)) => t.clone(),
        _ => String::new(),
    }
}

pub(crate) fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            let hex = |c: u8| (c as char).to_digit(16);
            if let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2])) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub(crate) fn percent_encode_path(p: &Path) -> String {
    let mut out = String::from("file://");
    for &c in p.to_string_lossy().as_bytes() {
        if c.is_ascii_alphanumeric() || b"/-_.~".contains(&c) {
            out.push(c as char);
        } else {
            out.push_str(&format!("%{c:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// H2: Playlist-Datei über `MAX_FILE` ist ein Fehler (dünn belegte Datei, kein Platz nötig).
    #[test]
    fn oversized_file_is_rejected() {
        let dir = std::env::temp_dir().join(format!("jam-pl-big-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("gross.m3u");
        let f = std::fs::File::create(&p).unwrap();
        f.set_len(MAX_FILE + 1).unwrap();
        drop(f);
        assert!(matches!(read(&p, encoding_rs::UTF_8), Err(Error::Parse(_))));
        std::fs::write(&p, "#EXTM3U\n/a.mp3\n").unwrap();
        assert_eq!(read(&p, encoding_rs::UTF_8).unwrap().len(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn resolves_references() {
        let base = Path::new("/music/lists");
        let f = |s| resolve(s, base);
        assert_eq!(
            f("a.flac"),
            Some(Location::File("/music/lists/a.flac".into()))
        );
        assert_eq!(
            f("..\\Album\\b.mp3"),
            Some(Location::File("/music/Album/b.mp3".into()))
        );
        assert_eq!(f("/abs/c.ogg"), Some(Location::File("/abs/c.ogg".into())));
        assert_eq!(
            f("file:///x/Gr%C3%BC%C3%9Fe%20d.flac"),
            Some(Location::File("/x/Grüße d.flac".into()))
        );
        assert_eq!(
            f("http://radio/stream"),
            Some(Location::Url("http://radio/stream".into()))
        );
        assert_eq!(
            f("C:\\Music\\x.mp3"),
            Some(Location::File("C:\\Music\\x.mp3".into()))
        );
        assert_eq!(f("   "), None);
        assert_eq!(
            f("Привет.mp3"),
            Some(Location::File("/music/lists/Привет.mp3".into()))
        );
        assert_eq!(percent_decode("a%ü%4"), "a%ü%4");
        assert_eq!(percent_decode("%41%zz%"), "A%zz%");
        assert_eq!(
            percent_encode_path(Path::new("/x/Grüße d.flac")),
            "file:///x/Gr%C3%BC%C3%9Fe%20d.flac"
        );
    }
}
