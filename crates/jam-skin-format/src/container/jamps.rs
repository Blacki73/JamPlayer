//! J1: eigenes Skinformat `.jamps` (Spec `jamps-format.md` v0.2).
//!
//! Aufbau wie ACS5 ([`super::acs5`]), mit Signatur „JAMS“, eigener Formatversion und einem
//! zusätzlichen Metadatenfeld im Info-Block (Schlüssel `JamFormat`, `JamExtensions`, `License`,
//! `Version`; Ablage [Festlegung JamPlayer, Rückfrage 516]). Erweiterungen tragen den Präfix
//! `jam.` in Element-Klassen und Ressourcennamen (§3).

use super::{ContainerFormat, LoadedSkin, Resource, ResourceKind, Skin, SkinInfo};
use crate::error::{Error, Result};
use crate::xml::{read_any, write_sxml_document, Element, XmlEncoding};

/// Signatur von `.jamps` (§2).
pub const JAMPS_SIGNATURE: &[u8; 4] = b"JAMS";
/// Formatversion, die JamPlayer schreibt (§2).
pub const JAMPS_VERSION: u32 = 1;
/// Präfix der Erweiterungen in Klassen und Ressourcennamen (§3).
pub const EXTENSION_PREFIX: &str = "jam.";
/// Erweiterungen, die diese Fassung kennt (§3.1).
pub const KNOWN_EXTENSIONS: &[&str] = &["jam.LevelMeter"];

/// Metadatenschlüssel: Formatversion (§4).
pub const META_FORMAT: &str = "JamFormat";
/// Metadatenschlüssel: Liste der Erweiterungen (§3).
pub const META_EXTENSIONS: &str = "JamExtensions";
/// Metadatenschlüssel: SPDX-Lizenzkennung (§4).
pub const META_LICENSE: &str = "License";
/// Metadatenschlüssel: Version des Skins (§4).
pub const META_VERSION: &str = "Version";

/// Eine Erweiterung aus `JamExtensions`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Extension {
    /// Name mit Präfix (`jam.LevelMeter`).
    pub name: String,
    /// `:required` – ohne Kenntnis der Erweiterung ist die Datei abzulehnen.
    pub required: bool,
}

impl Extension {
    /// Kennt diese Fassung die Erweiterung?
    pub fn known(&self) -> bool {
        is_known_extension(&self.name)
    }
}

/// Kennt diese Fassung die Erweiterung `name`?
pub fn is_known_extension(name: &str) -> bool {
    KNOWN_EXTENSIONS
        .iter()
        .any(|k| k.eq_ignore_ascii_case(name.trim()))
}

/// Ist `name` (Klasse bzw. Ressourcenname) der einer Erweiterung (Präfix `jam.`)?
pub fn is_extension_name(name: &str) -> bool {
    name.get(..EXTENSION_PREFIX.len())
        .is_some_and(|p| p.eq_ignore_ascii_case(EXTENSION_PREFIX))
}

/// Wertet `JamExtensions` aus: `Name[:required]`, durch Kommas getrennt; leere Teile entfallen.
pub fn parse_extensions(list: &str) -> Vec<Extension> {
    list.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| match s.rsplit_once(':') {
            Some((n, flag)) if flag.trim().eq_ignore_ascii_case("required") => Extension {
                name: n.trim().to_owned(),
                required: true,
            },
            _ => Extension {
                name: s.to_owned(),
                required: false,
            },
        })
        .collect()
}

/// Schreibt die Liste wieder als `JamExtensions`-Wert.
pub fn format_extensions(list: &[Extension]) -> String {
    list.iter()
        .map(|e| {
            if e.required {
                format!("{}:required", e.name)
            } else {
                e.name.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(",")
}

impl SkinInfo {
    /// Metadatenwert zu `key` (ohne Groß-/Kleinschreibung).
    pub fn meta(&self, key: &str) -> Option<&str> {
        self.meta
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.as_str())
    }

    /// Setzt bzw. ersetzt einen Metadatenwert; leerer Wert entfernt den Schlüssel.
    pub fn set_meta(&mut self, key: &str, value: &str) {
        self.meta.retain(|(k, _)| !k.eq_ignore_ascii_case(key));
        if !value.is_empty() {
            self.meta.push((key.to_owned(), value.to_owned()));
        }
    }

    /// Erweiterungen aus `JamExtensions`.
    pub fn extensions(&self) -> Vec<Extension> {
        self.meta(META_EXTENSIONS)
            .map(parse_extensions)
            .unwrap_or_default()
    }
}

/// Metadaten als Text (`Schlüssel=Wert`, Zeilenende CR LF).
pub(super) fn meta_to_text(meta: &[(String, String)]) -> String {
    meta.iter()
        .map(|(k, v)| format!("{k}={}", v.replace(['\r', '\n'], " ")))
        .collect::<Vec<_>>()
        .join("\r\n")
}

/// Metadaten aus dem Text; Zeilen ohne `=` entfallen.
pub(super) fn meta_from_text(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.trim().to_owned(), v.trim().to_owned()))
        .filter(|(k, _)| !k.is_empty())
        .collect()
}

/// Meldung bei einer unbekannten erforderlichen Erweiterung (§2).
pub fn newer_version_message(ext: &str) -> String {
    format!("Dieser Skin braucht eine neuere JamPlayer-Version (Erweiterung „{ext}“).")
}

/// Prüft die Erweiterungen eines gelesenen `.jamps` (§2, §3): unbekannte erforderliche →
/// Fehler.
pub(super) fn check_extensions(loaded: &LoadedSkin) -> Result<()> {
    let Some(info) = &loaded.skin.info else {
        return Ok(());
    };
    match info
        .extensions()
        .into_iter()
        .find(|e| e.required && !e.known())
    {
        Some(e) => Err(Error::Unsupported(newer_version_message(&e.name))),
        None => Ok(()),
    }
}

/// Unbekannte optionale Erweiterungen eines Skins (Hinweis im Skin-Bericht, §3).
pub fn unknown_optional_extensions(skin: &Skin) -> Vec<String> {
    skin.info
        .as_ref()
        .map(|i| {
            i.extensions()
                .into_iter()
                .filter(|e| !e.required && !e.known())
                .map(|e| e.name)
                .collect()
        })
        .unwrap_or_default()
}

/// Was der Export nach ACS5 entfernt hat (§5).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Stripped {
    /// Entfernte Elemente als „Formular: Name (Klasse)“.
    pub elements: Vec<String>,
    /// Entfernte Ressourcen (Namen).
    pub resources: Vec<String>,
}

impl Stripped {
    /// Nichts entfernt?
    pub fn is_empty(&self) -> bool {
        self.elements.is_empty() && self.resources.is_empty()
    }
}

/// Ergebnis von [`strip_for_acs5`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Acs5Export {
    /// Exportierbarer Skin (Format ACS5, ohne `jam.`-Elemente, ohne Metadaten) und was entfiel.
    Ready(Box<Skin>, Stripped),
    /// Erforderliche Erweiterungen: kein Export; betroffene Elemente bzw. Erweiterungen.
    Blocked(Vec<String>),
}

fn element_label(form: &str, e: &Element) -> String {
    let name = e.get_attr("name").unwrap_or("(ohne Namen)");
    let class = e.get_attr("class").unwrap_or("");
    format!("{form}: {name} ({class})")
}

fn is_ext_element(e: &Element) -> bool {
    matches!(e.name.as_str(), "item" | "control")
        && e.get_attr("class").is_some_and(is_extension_name)
}

/// Entfernt alle `item`/`control` mit Klasse `jam.*` (samt Kindern) aus `e`; sammelt Labels.
fn strip_element(form: &str, e: &mut Element, out: &mut Vec<String>) {
    let mut kept = Vec::with_capacity(e.children.len());
    for mut c in std::mem::take(&mut e.children) {
        if is_ext_element(&c) {
            out.push(element_label(form, &c));
        } else {
            strip_element(form, &mut c, out);
            kept.push(c);
        }
    }
    e.children = kept;
}

/// Labels aller `jam.*`-Elemente in `e`.
fn collect_elements(form: &str, e: &Element, out: &mut Vec<String>) {
    for c in &e.children {
        if is_ext_element(c) {
            out.push(element_label(form, c));
        }
        collect_elements(form, c, out);
    }
}

/// `jam.*`-Elemente aller Formulare („Formular: Name (Klasse)“).
pub fn extension_elements(skin: &Skin) -> Vec<String> {
    let mut list = Vec::new();
    for r in skin
        .resources
        .iter()
        .filter(|r| r.kind == ResourceKind::Layout)
    {
        if let Ok((_, doc)) = read_any(&r.data) {
            for root in &doc.roots {
                collect_elements(&r.name, root, &mut list);
            }
        }
    }
    list
}

/// `.jamps` → streng ACS5-kompatibler Skin (§1, §5): entfernt Elemente und Ressourcen
/// optionaler Erweiterungen und die Metadaten. Mit erforderlichen Erweiterungen kein Export.
pub fn strip_for_acs5(skin: &Skin) -> Result<Acs5Export> {
    let required: Vec<Extension> = skin
        .info
        .as_ref()
        .map(|i| i.extensions().into_iter().filter(|e| e.required).collect())
        .unwrap_or_default();
    if !required.is_empty() {
        let mut list = extension_elements(skin);
        if list.is_empty() {
            list = required.iter().map(|e| e.name.clone()).collect();
        }
        return Ok(Acs5Export::Blocked(list));
    }
    let mut out = skin.clone();
    let mut stripped = Stripped::default();
    let mut resources: Vec<Resource> = Vec::with_capacity(out.resources.len());
    for mut r in std::mem::take(&mut out.resources) {
        if is_extension_name(&r.name) {
            stripped.resources.push(r.name.clone());
            continue;
        }
        if r.kind == ResourceKind::Layout {
            if let Ok((enc, mut doc)) = read_any(&r.data) {
                let n = stripped.elements.len();
                for root in &mut doc.roots {
                    strip_element(&r.name, root, &mut stripped.elements);
                }
                if stripped.elements.len() != n {
                    // geändert: neu kodieren (Text bleibt Text, sonst SXML wie der ACS5-Schreiber)
                    r.data = match enc {
                        XmlEncoding::Text => {
                            crate::xml::write_text_xml_fragment(&doc.roots).into_bytes()
                        }
                        _ => write_sxml_document(&doc.roots)?,
                    };
                }
            }
        }
        resources.push(r);
    }
    out.resources = resources;
    out.format = ContainerFormat::Acs5;
    if let Some(i) = &mut out.info {
        i.meta.clear();
    }
    Ok(Acs5Export::Ready(Box::new(out), stripped))
}
