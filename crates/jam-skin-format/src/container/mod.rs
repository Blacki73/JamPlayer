//! Skin-Container: Erkennen, Lesen (ACS2, ACS3 A/B, ACS4, ACS5, `.jamps`) und Schreiben (ACS5,
//! `.jamps`).
//!
//! Grundlage: `docs/spec/skin-container-acs5.md` und `docs/spec/skin-container-acs3-acs4.md`.
//! Alle Varianten werden in das einheitliche Modell [`Skin`] überführt.

mod acs2;
mod acs3;
mod acs5;
pub mod jamps;
mod roundtrip;

pub use acs5::{
    random_key, write_acs5, write_acs5_with_random_key, write_jamps, Acs5Output, ACS5_KEY_LEN,
};
pub use roundtrip::{compare_content, roundtrip, RoundTripReport};

use crate::error::{Error, Result, Warning};

/// Containerformat einer Skin-Datei.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ContainerFormat {
    /// `ACS5` (Ressourcen einzeln komprimiert, Typfeld je Ressource).
    Acs5,
    /// J1: eigenes Format `.jamps` (Signatur `JAMS`, Aufbau wie ACS5, `jamps-format.md`).
    Jamps {
        /// Formatversion aus dem Kopf (1).
        version: u32,
    },
    /// `ACS4` (Solid-Kompression mit Größenfeld).
    Acs4,
    /// `ACS3` Variante A (V = 2, ohne Info-Block).
    Acs3A,
    /// `ACS3` Variante B (V = 6, mit Info-Block).
    Acs3B,
    /// `ACSP` (ACS2) mit Versionsbyte 2 oder 3.
    Acs2 {
        /// Versionsbyte (2 oder 3).
        version: u8,
    },
}

impl std::fmt::Display for ContainerFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ContainerFormat::Acs5 => f.write_str("ACS5"),
            ContainerFormat::Jamps { version } => write!(f, "JAMPS (Version {version})"),
            ContainerFormat::Acs4 => f.write_str("ACS4"),
            ContainerFormat::Acs3A => f.write_str("ACS3 (Variante A)"),
            ContainerFormat::Acs3B => f.write_str("ACS3 (Variante B)"),
            ContainerFormat::Acs2 { version } => write!(f, "ACS2 (Version {version})"),
        }
    }
}

/// Art einer Ressource.
///
/// Bei ACS5 entspricht sie dem Typbyte (Spec ACS5 §5). Ältere Container haben kein Typfeld;
/// dort wird die Art aus Namensendung und Datenanfang abgeleitet ([`classify`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ResourceKind {
    /// Typ 1: Bild/Textur (`ACLIMG32`; in älteren Containern auch `ASEIMG32`, `MySknImg`).
    Image,
    /// Typ 2: Bildbeschreibung (`imageSet`).
    ImageSet,
    /// Typ 3: Formular-/Layout-Beschreibung (SXML/BXML/Text-XML).
    Layout,
    /// Typ 4: Schrift (TrueType).
    Font,
    /// Typ 5: Windows-Bitmap (BMP), z. B. aus umgewandelten ACS3-Skins (`skin-migration.md` §2).
    Bitmap,
    /// Typ 6: Sprachdatei (UTF-16LE mit BOM).
    Language,
    /// Typ 7: Skript (`FSXMLBIN`).
    Script,
    /// Unbekanntes ACS5-Typbyte (wird für verlustfreies Neuschreiben erhalten).
    Unknown(u8),
    /// Ältere Container: kein ACS5-Typ (z. B. `.ini`, `.txt`, `.bmp`); wird beim Schreiben als ACS5
    /// mit Warnung weggelassen.
    Unclassified,
}

impl ResourceKind {
    /// Art zu einem ACS5-Typbyte.
    pub fn from_code(code: u8) -> Self {
        match code {
            1 => ResourceKind::Image,
            2 => ResourceKind::ImageSet,
            3 => ResourceKind::Layout,
            4 => ResourceKind::Font,
            5 => ResourceKind::Bitmap,
            6 => ResourceKind::Language,
            7 => ResourceKind::Script,
            c => ResourceKind::Unknown(c),
        }
    }

    /// ACS5-Typbyte dieser Art; `None` für [`ResourceKind::Unclassified`].
    pub fn code(self) -> Option<u8> {
        match self {
            ResourceKind::Image => Some(1),
            ResourceKind::ImageSet => Some(2),
            ResourceKind::Layout => Some(3),
            ResourceKind::Font => Some(4),
            ResourceKind::Bitmap => Some(5),
            ResourceKind::Language => Some(6),
            ResourceKind::Script => Some(7),
            ResourceKind::Unknown(c) => Some(c),
            ResourceKind::Unclassified => None,
        }
    }

    /// Kurzname für Ausgaben.
    pub fn label(self) -> String {
        match self {
            ResourceKind::Image => "Bild".into(),
            ResourceKind::ImageSet => "Bildsatz".into(),
            ResourceKind::Layout => "Layout".into(),
            ResourceKind::Font => "Schrift".into(),
            ResourceKind::Bitmap => "BMP".into(),
            ResourceKind::Language => "Sprache".into(),
            ResourceKind::Script => "Skript".into(),
            ResourceKind::Unknown(c) => format!("Typ {c}"),
            ResourceKind::Unclassified => "sonstig".into(),
        }
    }
}

/// Erkanntes Datenformat einer Ressource anhand ihres Anfangs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DataFormat {
    /// `ACLIMG32`
    Aclimg32,
    /// `ASEIMG32`
    Aseimg32,
    /// `MySknImg`
    MySknImg,
    /// BMP-Datei (`BM`)
    Bmp,
    /// `SXML`
    Sxml,
    /// `BXML`
    Bxml,
    /// Text-XML (`<` nach optionalem BOM/Leerraum)
    TextXml,
    /// `FSXMLBIN`
    FsxmlBin,
    /// TrueType (`00 01 00 00`)
    TrueType,
    /// UTF-16LE-Text mit BOM (`FF FE`)
    Utf16Text,
    /// Nicht erkannt
    Unknown,
}

/// Bestimmt das Datenformat anhand der ersten Bytes.
pub fn sniff(data: &[u8]) -> DataFormat {
    let starts = |p: &[u8]| data.starts_with(p);
    if starts(b"ACLIMG32") {
        DataFormat::Aclimg32
    } else if starts(b"ASEIMG32") {
        DataFormat::Aseimg32
    } else if starts(b"MySknImg") {
        DataFormat::MySknImg
    } else if starts(b"SXML") {
        DataFormat::Sxml
    } else if starts(b"BXML") {
        DataFormat::Bxml
    } else if starts(b"FSXMLBIN") {
        DataFormat::FsxmlBin
    } else if starts(b"BM") {
        DataFormat::Bmp
    } else if starts(&[0, 1, 0, 0]) {
        DataFormat::TrueType
    } else if starts(&[0xFF, 0xFE]) {
        DataFormat::Utf16Text
    } else {
        let s = data.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(data);
        let first = s.iter().find(|b| !b.is_ascii_whitespace());
        if first == Some(&b'<') {
            DataFormat::TextXml
        } else {
            DataFormat::Unknown
        }
    }
}

/// Leitet die Art einer Ressource ohne Typfeld (ACS2/ACS3/ACS4) aus Name und Daten ab.
///
/// Verbindlich ist die Endungstabelle der Spec (`skin-container-acs3-acs4.md` §6, v1.1; Endung
/// ohne Beachtung der Groß-/Kleinschreibung): `.myimg`/`.img` → Bild, `.imgset` → Bildsatz,
/// `.xml` → Layout, `.ttf` → Schrift, `.lng` → Sprache, `.script` → Skript; `.ini`, `.txt` und
/// `.bmp` haben keinen ACS5-Typ ([`ResourceKind::Unclassified`]). Andere Endungen werden nach dem
/// Datenanfang eingeordnet (BMP-Daten ebenfalls ohne ACS5-Typ).
pub fn classify(name: &str, data: &[u8]) -> ResourceKind {
    let lower = name.to_lowercase();
    let ext = lower.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
    match ext {
        "myimg" | "img" => return ResourceKind::Image,
        "imgset" => return ResourceKind::ImageSet,
        "xml" => return ResourceKind::Layout,
        "ttf" => return ResourceKind::Font,
        "lng" => return ResourceKind::Language,
        "script" => return ResourceKind::Script,
        "ini" | "txt" | "bmp" => return ResourceKind::Unclassified,
        _ => {}
    }
    match sniff(data) {
        DataFormat::Aclimg32 | DataFormat::Aseimg32 | DataFormat::MySknImg => ResourceKind::Image,
        DataFormat::Sxml | DataFormat::Bxml | DataFormat::TextXml => ResourceKind::Layout,
        DataFormat::FsxmlBin => ResourceKind::Script,
        DataFormat::TrueType => ResourceKind::Font,
        DataFormat::Bmp | DataFormat::Utf16Text | DataFormat::Unknown => ResourceKind::Unclassified,
    }
}

/// Info-Block eines Skins (Name, Autor, Beschreibung, Vorschaubild).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SkinInfo {
    /// Name des Skins.
    pub name: String,
    /// Autor.
    pub author: String,
    /// Beschreibung (mehrzeilig, Zeilenende CR LF).
    pub description: String,
    /// Vorschaubild als BMP-Rohdaten, evtl. abgeschnitten (dekodieren mit
    /// [`crate::image::decode_bmp`]).
    pub preview: Option<Vec<u8>>,
    /// J1: Metadaten von `.jamps` (`JamFormat`, `JamExtensions`, `License`, `Version`; siehe
    /// [`jamps`]). ACS5 kennt sie nicht: leer gelesen, nie geschrieben.
    pub meta: Vec<(String, String)>,
}

/// Eine Ressource: Art, Name und entpackte Rohdaten.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resource {
    /// Art (bei ACS5 das Typbyte).
    pub kind: ResourceKind,
    /// Name, unverändert gespeichert.
    pub name: String,
    /// Entpackte Daten.
    pub data: Vec<u8>,
}

impl Resource {
    /// Erkanntes Datenformat (anhand des Datenanfangs).
    pub fn data_format(&self) -> DataFormat {
        sniff(&self.data)
    }
}

/// Einheitliches Modell eines Skins aus beliebigem Container.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skin {
    /// Herkunftsformat.
    pub format: ContainerFormat,
    /// Kompatibilitätsstufe (`skin-migration.md` §1): 1 = ACS2/ACS3 A, 2 = ACS3 B, 4 = ACS4;
    /// bei ACS5 aus dem Attribut `CompatibilityMode` des Schema-Dokuments, `None` = nativ.
    pub compatibility_mode: Option<u8>,
    /// Ursprüngliches Containerformat vor einer Umwandlung mit `migrate_skin` (z. B. ACS3 B
    /// bei einem umgewandelten ACS3-Skin); `None`, wenn nicht umgewandelt. Wird nicht in
    /// Dateien geschrieben (BUG-005).
    pub source_format: Option<ContainerFormat>,
    /// Info-Block, falls vorhanden.
    pub info: Option<SkinInfo>,
    /// Ressourcen in Dateireihenfolge.
    pub resources: Vec<Resource>,
}

impl Skin {
    /// Neuer, leerer ACS5-Skin.
    pub fn new(info: Option<SkinInfo>) -> Self {
        Skin {
            format: ContainerFormat::Acs5,
            compatibility_mode: None,
            source_format: None,
            info,
            resources: Vec::new(),
        }
    }

    /// Ressource nach (Art, Name); Name ohne Beachtung der Groß-/Kleinschreibung.
    /// Bei mehreren Treffern gewinnt der erste.
    pub fn get(&self, kind: ResourceKind, name: &str) -> Option<&Resource> {
        self.resources
            .iter()
            .find(|r| r.kind == kind && r.name == name)
            .or_else(|| {
                self.resources
                    .iter()
                    .find(|r| r.kind == kind && eq_ci(&r.name, name))
            })
    }

    /// Alle Ressourcen mit diesem Namen (ohne Beachtung der Groß-/Kleinschreibung), gleich welcher Art.
    pub fn find_by_name<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Resource> + 'a {
        self.resources.iter().filter(move |r| eq_ci(&r.name, name))
    }

    /// Löst einen Verweis auf eine Ressource auf (`skin-migration.md` §2, Vorschlag): zuerst
    /// exakt, dann ohne Groß-/Kleinschreibung, dann beide Seiten ohne Dateiendung
    /// ([`strip_extension`]). `kind = None` = beliebige Art.
    pub fn resolve(&self, kind: Option<ResourceKind>, reference: &str) -> Option<&Resource> {
        let ok = |r: &&Resource| kind.is_none_or(|k| r.kind == k);
        let reference_stem = strip_extension(reference);
        self.resources
            .iter()
            .filter(ok)
            .find(|r| r.name == reference)
            .or_else(|| {
                self.resources
                    .iter()
                    .filter(ok)
                    .find(|r| eq_ci(&r.name, reference))
            })
            .or_else(|| {
                self.resources
                    .iter()
                    .filter(ok)
                    .find(|r| eq_ci(strip_extension(&r.name), reference_stem))
            })
    }

    /// Erste Ressource mit diesem Namen (exakter Treffer bevorzugt).
    pub fn get_by_name<'a>(&'a self, name: &'a str) -> Option<&'a Resource> {
        self.resources
            .iter()
            .find(|r| r.name == name)
            .or_else(|| self.find_by_name(name).next())
    }
}

/// Dateiendungen, die beim Umwandeln aus Ressourcennamen entfernt werden
/// (`skin-migration.md` §2).
pub const STRIPPED_EXTENSIONS: [&str; 8] = [
    "xml", "img", "myimg", "imgset", "script", "lng", "ttf", "bmp",
];

/// Name ohne Dateiendung aus [`STRIPPED_EXTENSIONS`] (Groß-/Kleinschreibung der Endung egal);
/// andere Namen bleiben unverändert. `X.Skin.img` → `X.Skin`.
pub fn strip_extension(name: &str) -> &str {
    match name.rsplit_once('.') {
        Some((stem, ext))
            if !stem.is_empty()
                && STRIPPED_EXTENSIONS
                    .iter()
                    .any(|e| e.eq_ignore_ascii_case(ext)) =>
        {
            stem
        }
        _ => name,
    }
}

/// Kompatibilitätsstufe eines Ausgangsformats (`skin-migration.md` §1); `None` bei ACS5.
pub fn compatibility_mode_of(format: ContainerFormat) -> Option<u8> {
    match format {
        ContainerFormat::Acs2 { .. } | ContainerFormat::Acs3A => Some(1),
        ContainerFormat::Acs3B => Some(2),
        ContainerFormat::Acs4 => Some(4),
        ContainerFormat::Acs5 | ContainerFormat::Jamps { .. } => None,
    }
}

/// Liest `CompatibilityMode` aus dem Schema-Dokument (Typ 3, Wurzel `skin`); `None`, wenn es
/// fehlt oder nicht lesbar ist.
pub(crate) fn schema_compatibility_mode(resources: &[Resource]) -> Option<u8> {
    resources
        .iter()
        .filter(|r| r.kind == ResourceKind::Layout)
        .filter_map(|r| crate::xml::read_any(&r.data).ok())
        .find_map(|(_, doc)| {
            let root = doc.roots.into_iter().find(|e| e.name == "skin")?;
            Some(
                root.get_attr("CompatibilityMode")?
                    .trim()
                    .parse::<u8>()
                    .ok(),
            )
        })
        .flatten()
}

/// Vergleich ohne Beachtung der Groß-/Kleinschreibung (Unicode-Kleinschreibung).
/// Schlüssel für Vergleiche ohne Groß-/Kleinschreibung (gleich [`eq_ci`]).
pub fn fold_ci(s: &str) -> String {
    s.chars().flat_map(char::to_lowercase).collect()
}

/// Nachschlagetabelle für [`Skin::resolve`] und [`Skin::get`] (H5b): gleiche Ergebnisse, aber
/// ohne die Ressourcen bei jedem Verweis ganz zu durchsuchen (große ACS4-Skins haben tausende
/// Einträge und Verweise). Gilt für den Stand des Skins beim Bauen.
#[derive(Debug, Clone, Default)]
pub struct ResourceIndex {
    exact: std::collections::HashMap<String, Vec<usize>>,
    folded: std::collections::HashMap<String, Vec<usize>>,
    stem: std::collections::HashMap<String, Vec<usize>>,
}

impl ResourceIndex {
    /// Tabelle für den jetzigen Stand von `skin`.
    pub fn new(skin: &Skin) -> ResourceIndex {
        let mut ix = ResourceIndex::default();
        for (i, r) in skin.resources.iter().enumerate() {
            ix.exact.entry(r.name.clone()).or_default().push(i);
            ix.folded.entry(fold_ci(&r.name)).or_default().push(i);
            ix.stem
                .entry(fold_ci(strip_extension(&r.name)))
                .or_default()
                .push(i);
        }
        ix
    }

    fn first<'a>(
        skin: &'a Skin,
        list: Option<&Vec<usize>>,
        kind: Option<ResourceKind>,
    ) -> Option<&'a Resource> {
        list?
            .iter()
            .map(|&i| &skin.resources[i])
            .find(|r| kind.is_none_or(|k| r.kind == k))
    }

    /// Wie [`Skin::resolve`].
    pub fn resolve<'a>(
        &self,
        skin: &'a Skin,
        kind: Option<ResourceKind>,
        reference: &str,
    ) -> Option<&'a Resource> {
        Self::first(skin, self.exact.get(reference), kind)
            .or_else(|| Self::first(skin, self.folded.get(&fold_ci(reference)), kind))
            .or_else(|| {
                Self::first(
                    skin,
                    self.stem.get(&fold_ci(strip_extension(reference))),
                    kind,
                )
            })
    }

    /// Wie [`Skin::get`].
    pub fn get<'a>(&self, skin: &'a Skin, kind: ResourceKind, name: &str) -> Option<&'a Resource> {
        Self::first(skin, self.exact.get(name), Some(kind))
            .or_else(|| Self::first(skin, self.folded.get(&fold_ci(name)), Some(kind)))
    }
}

pub(crate) fn eq_ci(a: &str, b: &str) -> bool {
    a.chars()
        .flat_map(char::to_lowercase)
        .eq(b.chars().flat_map(char::to_lowercase))
}

/// Ergebnis des Lesens: Skin plus gesammelte Warnungen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadedSkin {
    /// Der gelesene Skin.
    pub skin: Skin,
    /// Nicht fatale Auffälligkeiten (z. B. übersprungene Ressourcen).
    pub warnings: Vec<Warning>,
}

/// Erkennt das Containerformat am Dateikopf; `None`, wenn nicht unterstützt.
pub fn detect_format(data: &[u8]) -> Option<ContainerFormat> {
    let sig = data.get(0..4)?;
    let v = data.get(4).copied();
    match (sig, v) {
        (b"ACS5", _) => Some(ContainerFormat::Acs5),
        (b"JAMS", _) => {
            let v = data.get(5..9)?;
            Some(ContainerFormat::Jamps {
                version: u32::from_le_bytes([v[0], v[1], v[2], v[3]]),
            })
        }
        (b"ACS4", Some(0)) => Some(ContainerFormat::Acs4),
        (b"ACS3", Some(2)) => Some(ContainerFormat::Acs3A),
        (b"ACS3", Some(6)) => Some(ContainerFormat::Acs3B),
        (b"ACSP", Some(v @ (2 | 3))) => Some(ContainerFormat::Acs2 { version: v }),
        _ => None,
    }
}

/// Liest eine Skin-Datei beliebigen unterstützten Formats.
pub fn read_skin(data: &[u8]) -> Result<LoadedSkin> {
    match detect_format(data) {
        Some(ContainerFormat::Acs5) => acs5::read(data),
        // J1: nach Signatur, nicht nach Endung; unbekannte erforderliche Erweiterung → abgelehnt
        Some(ContainerFormat::Jamps { .. }) => {
            let loaded = acs5::read_jamps(data)?;
            jamps::check_extensions(&loaded)?;
            Ok(loaded)
        }
        Some(f @ (ContainerFormat::Acs4 | ContainerFormat::Acs3A | ContainerFormat::Acs3B)) => {
            acs3::read(data, f)
        }
        Some(ContainerFormat::Acs2 { version }) => acs2::read(data, version),
        None => {
            let sig: Vec<String> = data.iter().take(5).map(|b| format!("{b:02X}")).collect();
            Err(Error::Unsupported(format!(
                "unbekannte Signatur/Variante ({})",
                sig.join(" ")
            )))
        }
    }
}

/// Parst den gemeinsamen Info-Block (ACS3 B, ACS4, ACS5).
pub(crate) fn parse_info(block: &[u8]) -> Result<SkinInfo> {
    let mut r = crate::bytes::Reader::new(block, "Info-Block");
    let name = r.str16()?;
    let author = r.str16()?;
    let description = r.str16()?;
    let preview = if r.is_empty() {
        None
    } else {
        match r.u8()? {
            0 => None,
            _ => Some(r.rest().to_vec()),
        }
    };
    Ok(SkinInfo {
        name,
        author,
        description,
        preview,
        meta: Vec::new(),
    })
}
