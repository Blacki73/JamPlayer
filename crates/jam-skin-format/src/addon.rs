//! Add-on-Pakete `.aimppack` (`docs/spec/addon-package.md` v0.1, H5c): ZIP-Archive, die genau
//! eine Skin-Datei im Wurzelverzeichnis enthalten; Plugin-, Kodierer- und Symbolsatz-Pakete
//! werden erkannt, aber nicht installiert.
//!
//! Eigener kleiner ZIP-Leser nach der öffentlichen ZIP-Formatbeschreibung (PKWARE APPNOTE):
//! Endsatz des zentralen Verzeichnisses, zentrale Einträge, lokale Köpfe; Verfahren 0
//! (gespeichert) und 8 (Deflate, über `miniz_oxide`), CRC-32 geprüft. Kein ZIP64, keine
//! Verschlüsselung (→ kein gültiges Paket).
//!
//! Schutz (§2.2): Einträge mit `..`, absoluten Pfaden (auch Laufwerk `X:`) oder als
//! Verknüpfung (Unix-Modus `S_IFLNK`) lehnen das ganze Paket ab; entpackt wird nur die
//! Skin-Datei, höchstens [`crate::MAX_UNPACKED`] Byte.

use std::fmt;

/// Art eines Add-on-Pakets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Addon {
    /// Genau eine Skin-Datei im Wurzelverzeichnis: Dateiname und Inhalt; `limited` bei
    /// `.acs3`/`.acs2` (eingeschränkte Unterstützung, Entscheidung 2026-12-24).
    Skin {
        /// Dateiname im Archiv (ohne Ordner)
        name: String,
        /// Inhalt der Skin-Datei
        data: Vec<u8>,
        /// ACS3/ACS2: nur eingeschränkt unterstützt
        limited: bool,
    },
    /// Plugin (Ordner), externer Kodierer (`enc_*.xml`) oder Symbolsatz (Windows-Bibliothek im
    /// Wurzelverzeichnis): wird nicht installiert.
    Plugin,
}

/// Warum ein Paket nicht verwendbar ist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AddonError {
    /// Kein ZIP, leer, mehrere Dateien im Wurzelverzeichnis o. Ä. („Kein gültiges Add-on-Paket“).
    Invalid(String),
    /// Eintrag mit unsicherem Pfad (`..`, absolut, Verknüpfung): abgelehnt.
    Unsafe(String),
}

impl fmt::Display for AddonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AddonError::Invalid(s) => write!(f, "kein gültiges Add-on-Paket: {s}"),
            AddonError::Unsafe(s) => write!(f, "unsicherer Pfad im Paket: „{s}“"),
        }
    }
}

impl std::error::Error for AddonError {}

/// Endungen von Skin-Dateien; die letzten beiden nur eingeschränkt unterstützt.
const SKIN_EXT: &[&str] = &["acs5", "acs4", "acs3", "acs2"];

/// Eintrag des zentralen Verzeichnisses.
#[derive(Debug, Clone)]
struct ZipEntry {
    name: String,
    method: u16,
    flags: u16,
    crc: u32,
    csize: usize,
    usize: usize,
    offset: usize,
    symlink: bool,
}

fn u16_at(d: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(d.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?))
}

fn invalid(s: &str) -> AddonError {
    AddonError::Invalid(s.to_owned())
}

/// Zentrales Verzeichnis lesen.
fn entries(d: &[u8]) -> Result<Vec<ZipEntry>, AddonError> {
    // Endsatz: Signatur 50 4B 05 06, 22 Byte plus Kommentar (höchstens 65535)
    let min = d.len().saturating_sub(22 + 65535);
    let eocd = (min..=d.len().saturating_sub(22))
        .rev()
        .find(|&i| d[i..].starts_with(&[0x50, 0x4B, 0x05, 0x06]))
        .ok_or_else(|| invalid("kein ZIP-Archiv"))?;
    let count = u16_at(d, eocd + 10).ok_or_else(|| invalid("Endsatz"))? as usize;
    let size = u32_at(d, eocd + 12).ok_or_else(|| invalid("Endsatz"))? as usize;
    let start = u32_at(d, eocd + 16).ok_or_else(|| invalid("Endsatz"))? as usize;
    if count == 0xFFFF || start == 0xFFFF_FFFF || start.checked_add(size).is_none_or(|e| e > eocd) {
        return Err(invalid("ZIP64 oder beschädigtes Verzeichnis"));
    }
    let mut out = Vec::with_capacity(count.min(4096));
    let mut p = start;
    for _ in 0..count {
        if u32_at(d, p) != Some(0x0201_4B50) {
            return Err(invalid("beschädigtes Verzeichnis"));
        }
        let field = |o: usize| u16_at(d, p + o).ok_or_else(|| invalid("Verzeichnis"));
        let field32 = |o: usize| u32_at(d, p + o).ok_or_else(|| invalid("Verzeichnis"));
        let made_by = field(4)?;
        let flags = field(8)?;
        let method = field(10)?;
        let crc = field32(16)?;
        let csize = field32(20)? as usize;
        let usize = field32(24)? as usize;
        let (nlen, xlen, clen) = (
            field(28)? as usize,
            field(30)? as usize,
            field(32)? as usize,
        );
        let attr = field32(38)?;
        let offset = field32(42)? as usize;
        let raw = d
            .get(p + 46..p + 46 + nlen)
            .ok_or_else(|| invalid("Verzeichnis"))?;
        // Bit 11: Name in UTF-8; sonst CP437 – Nicht-ASCII verlustbehaftet
        let name = if flags & 0x800 != 0 {
            String::from_utf8_lossy(raw).into_owned()
        } else {
            raw.iter()
                .map(|&b| if b < 0x80 { b as char } else { '_' })
                .collect()
        };
        // Unix (Erzeuger 3): Modus in den oberen 16 Bit der externen Attribute
        let symlink = made_by >> 8 == 3 && (attr >> 16) & 0o170_000 == 0o120_000;
        out.push(ZipEntry {
            name,
            method,
            flags,
            crc,
            csize,
            usize,
            offset,
            symlink,
        });
        p += 46 + nlen + xlen + clen;
    }
    Ok(out)
}

/// Ist der Name eines Eintrags sicher (kein `..`, nicht absolut)?
fn safe_name(name: &str) -> bool {
    let n = name.replace('\\', "/");
    let b = n.as_bytes();
    let drive = b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':';
    !(n.starts_with('/') || drive || n.split('/').any(|c| c == ".."))
}

/// Daten eines Eintrags entpacken (höchstens `limit` Byte) und prüfen.
fn extract(d: &[u8], e: &ZipEntry, limit: usize) -> Result<Vec<u8>, AddonError> {
    if e.flags & 1 != 0 {
        return Err(invalid("verschlüsselter Eintrag"));
    }
    if e.usize > limit {
        return Err(invalid("Datei zu groß"));
    }
    let h = e.offset;
    if u32_at(d, h) != Some(0x0403_4B50) {
        return Err(invalid("beschädigter Eintrag"));
    }
    let nlen = u16_at(d, h + 26).ok_or_else(|| invalid("Eintrag"))? as usize;
    let xlen = u16_at(d, h + 28).ok_or_else(|| invalid("Eintrag"))? as usize;
    let start = h + 30 + nlen + xlen;
    let raw = d
        .get(start..start.saturating_add(e.csize))
        .ok_or_else(|| invalid("Eintrag über das Dateiende"))?;
    let data = match e.method {
        0 => raw.to_vec(),
        8 => miniz_oxide::inflate::decompress_to_vec_with_limit(raw, limit)
            .map_err(|_| invalid("Deflate-Daten beschädigt oder zu groß"))?,
        m => return Err(invalid(&format!("Verfahren {m} nicht unterstützt"))),
    };
    if data.len() != e.usize || crc32(&data) != e.crc {
        return Err(invalid("Prüfsumme falsch"));
    }
    Ok(data)
}

/// CRC-32 (ZIP, Polynom 0xEDB88320).
pub fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, t) in table.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
        *t = c;
    }
    let mut c = !0u32;
    for &b in data {
        c = table[((c ^ u32::from(b)) & 0xFF) as usize] ^ (c >> 8);
    }
    !c
}

/// Deutet ein Add-on-Paket (§1, §2).
pub fn inspect(data: &[u8]) -> Result<Addon, AddonError> {
    let all = entries(data)?;
    if let Some(e) = all.iter().find(|e| !safe_name(&e.name) || e.symlink) {
        return Err(AddonError::Unsafe(e.name.clone()));
    }
    let norm = |e: &ZipEntry| e.name.replace('\\', "/");
    let files: Vec<&ZipEntry> = all.iter().filter(|e| !norm(e).ends_with('/')).collect();
    let root: Vec<&ZipEntry> = files
        .iter()
        .copied()
        .filter(|e| !norm(e).contains('/'))
        .collect();
    let ext = |e: &ZipEntry| {
        norm(e)
            .rsplit_once('.')
            .map(|(_, x)| x.to_ascii_lowercase())
            .unwrap_or_default()
    };
    if files.is_empty() {
        return Err(invalid("leer"));
    }
    // Plugin: Dateien in einem Ordner (auch Kodierer `enc_*.xml`); Symbolsatz: Bibliothek in
    // der Wurzel
    if root.is_empty() || (root.len() == 1 && ext(root[0]) == "dll") {
        return Ok(Addon::Plugin);
    }
    if root.len() != 1 || files.len() != 1 {
        return Err(invalid("nicht genau eine Datei im Wurzelverzeichnis"));
    }
    let e = root[0];
    let x = ext(e);
    let Some(k) = SKIN_EXT.iter().position(|s| *s == x) else {
        return Err(invalid("keine Skin-Datei"));
    };
    let data = extract(data, e, crate::MAX_UNPACKED)?;
    Ok(Addon::Skin {
        name: norm(e),
        data,
        limited: k >= 2,
    })
}

/// Kleiner ZIP-Schreiber für Tests (Verfahren 0 bzw. 8): (Name, Inhalt, Deflate).
#[doc(hidden)]
pub fn write_zip(files: &[(&str, &[u8], bool)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data, deflate) in files {
        let packed = if *deflate {
            miniz_oxide::deflate::compress_to_vec(data, 6)
        } else {
            data.to_vec()
        };
        let method: u16 = if *deflate { 8 } else { 0 };
        let crc = crc32(data);
        let offset = out.len() as u32;
        let head = |sig: u32, central: bool| {
            let mut h = Vec::new();
            h.extend_from_slice(&sig.to_le_bytes());
            if central {
                h.extend_from_slice(&0x031Eu16.to_le_bytes()); // Unix, 3.0
            }
            h.extend_from_slice(&20u16.to_le_bytes());
            h.extend_from_slice(&0x800u16.to_le_bytes());
            h.extend_from_slice(&method.to_le_bytes());
            h.extend_from_slice(&[0; 4]); // Zeit, Datum
            h.extend_from_slice(&crc.to_le_bytes());
            h.extend_from_slice(&(packed.len() as u32).to_le_bytes());
            h.extend_from_slice(&(data.len() as u32).to_le_bytes());
            h.extend_from_slice(&(name.len() as u16).to_le_bytes());
            h.extend_from_slice(&0u16.to_le_bytes());
            if central {
                h.extend_from_slice(&0u16.to_le_bytes()); // Kommentar
                h.extend_from_slice(&0u16.to_le_bytes()); // Datenträger
                h.extend_from_slice(&0u16.to_le_bytes()); // interne Attribute
                let mode: u32 = if name.ends_with('/') {
                    0o040_755
                } else {
                    0o100_644
                };
                h.extend_from_slice(&(mode << 16).to_le_bytes());
                h.extend_from_slice(&offset.to_le_bytes());
            }
            h.extend_from_slice(name.as_bytes());
            h
        };
        out.extend(head(0x0403_4B50, false));
        out.extend_from_slice(&packed);
        central.extend(head(0x0201_4B50, true));
    }
    let start = out.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4B50u32.to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(central.len() as u32).to_le_bytes());
    out.extend_from_slice(&start.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc_known_value() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    /// Testfall 1: genau eine `.acs5` in der Wurzel → installierbar (gespeichert und Deflate).
    #[test]
    fn single_skin() {
        let skin = vec![7u8; 5000];
        for deflate in [false, true] {
            let z = write_zip(&[("Test.acs5", &skin, deflate)]);
            assert_eq!(
                inspect(&z),
                Ok(Addon::Skin {
                    name: "Test.acs5".into(),
                    data: skin.clone(),
                    limited: false
                })
            );
        }
        let z = write_zip(&[("Alt.acs3", b"x", false)]);
        assert!(matches!(inspect(&z), Ok(Addon::Skin { limited: true, .. })));
    }

    /// Testfall 2: Ordner mit Bibliothek → Plugin; Kodierer und Symbolsatz ebenso.
    #[test]
    fn plugins() {
        for files in [
            vec![
                ("plug/", &b""[..]),
                ("plug/plug.dll", b"MZ"),
                ("plug/x64/plug.dll", b"MZ"),
            ],
            vec![("plug\\plug.dll", b"MZ")],
            vec![("enc/enc_test.xml", b"<x/>")],
            vec![("icons.dll", b"MZ")],
        ] {
            let f: Vec<(&str, &[u8], bool)> = files.iter().map(|(n, d)| (*n, *d, false)).collect();
            assert_eq!(inspect(&write_zip(&f)), Ok(Addon::Plugin), "{files:?}");
        }
    }

    /// Testfall 3: zwei Skins in der Wurzel; leer; kein ZIP; keine Skin-Datei.
    #[test]
    fn invalid_packages() {
        let two = write_zip(&[("a.acs5", b"1", false), ("b.acs5", b"2", false)]);
        assert!(matches!(inspect(&two), Err(AddonError::Invalid(_))));
        assert!(matches!(
            inspect(&write_zip(&[])),
            Err(AddonError::Invalid(_))
        ));
        assert!(matches!(inspect(b"kein zip"), Err(AddonError::Invalid(_))));
        let txt = write_zip(&[("liesmich.txt", b"x", false)]);
        assert!(matches!(inspect(&txt), Err(AddonError::Invalid(_))));
        // Skin mit Beigabe in einem Ordner: nicht genau eine Datei
        let extra = write_zip(&[("a.acs5", b"1", false), ("doc/x.txt", b"2", false)]);
        assert!(matches!(inspect(&extra), Err(AddonError::Invalid(_))));
        // beschädigte Prüfsumme
        let mut z = write_zip(&[("a.acs5", b"abc", false)]);
        let p = z.windows(3).position(|w| w == b"abc").unwrap();
        z[p] = b'X';
        assert!(matches!(inspect(&z), Err(AddonError::Invalid(_))));
    }

    /// Testfall 4: `..`, absolute Pfade und Laufwerke → abgelehnt.
    #[test]
    fn unsafe_paths() {
        for n in [
            "../x.acs5",
            "a/../../x.acs5",
            "/etc/x.acs5",
            "C:\\x.acs5",
            "..\\x.acs5",
        ] {
            let z = write_zip(&[(n, b"x", false)]);
            assert_eq!(inspect(&z), Err(AddonError::Unsafe(n.into())), "{n}");
        }
    }

    /// Verknüpfung (Unix-Modus `S_IFLNK`) → abgelehnt.
    #[test]
    fn symlink_rejected() {
        let mut z = write_zip(&[("x.acs5", b"/etc/passwd", false)]);
        // externe Attribute des zentralen Eintrags: Modus 0o120777
        let c = z
            .windows(4)
            .position(|w| w == [0x50, 0x4B, 0x01, 0x02])
            .unwrap();
        z[c + 38..c + 42].copy_from_slice(&(0o120_777u32 << 16).to_le_bytes());
        assert_eq!(inspect(&z), Err(AddonError::Unsafe("x.acs5".into())));
    }
}
