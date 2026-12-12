//! Layout-, Schema- und Bildsatz-Beschreibungen: Text-XML (ACS3), `BXML` (ACS4), `SXML` (ACS5).
//!
//! Grundlage: `docs/spec/skin-binary-xml.md`. Alle drei Formen kodieren dasselbe
//! Datenmodell [`Element`].

mod binary;
mod imageset;
mod text;

pub use binary::{read_bxml, read_sxml, write_bxml, write_sxml, write_sxml_document};
pub use imageset::{ImageSet, ImageSetVariant};
pub use text::{read_text_xml, write_text_xml, write_text_xml_fragment};

use crate::error::{Error, Result, Warning};

/// Größte erlaubte Verschachtelungstiefe beim Lesen (Schutz vor Stapelüberlauf).
pub const MAX_DEPTH: usize = 256;

/// Element des gemeinsamen Datenmodells.
///
/// Reihenfolge von Attributen und Kindern bleibt erhalten. Ein leeres Attribut (`""`) und ein
/// fehlendes Attribut sind verschieden.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Element {
    /// Elementname.
    pub name: String,
    /// Text (optional; `Some("")` = leerer Text vorhanden).
    pub text: Option<String>,
    /// Attribute in Dateireihenfolge.
    pub attributes: Vec<(String, String)>,
    /// Kinder in Dateireihenfolge.
    pub children: Vec<Element>,
}

impl Element {
    /// Neues Element ohne Inhalt.
    pub fn new(name: impl Into<String>) -> Self {
        Element {
            name: name.into(),
            ..Element::default()
        }
    }

    /// Fügt ein Attribut hinzu (Builder).
    #[must_use]
    pub fn attr(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.attributes.push((name.into(), value.into()));
        self
    }

    /// Setzt den Text (Builder).
    #[must_use]
    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.text = Some(text.into());
        self
    }

    /// Fügt ein Kind hinzu (Builder).
    #[must_use]
    pub fn child(mut self, child: Element) -> Self {
        self.children.push(child);
        self
    }

    /// Wert eines Attributs (erster Treffer, Name exakt).
    pub fn get_attr(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    /// Kinder mit diesem Namen.
    pub fn children_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Element> + 'a {
        self.children.iter().filter(move |c| c.name == name)
    }

    /// Art-Byte (Bitmaske 1 = Attribute, 2 = Kinder, 4 = Text) für die Binärformen.
    pub fn kind_byte(&self) -> u8 {
        let mut k = 0;
        if !self.attributes.is_empty() {
            k |= 1;
        }
        if !self.children.is_empty() {
            k |= 2;
        }
        if self.text.is_some() {
            k |= 4;
        }
        k
    }
}

/// Gelesenes Dokument: Liste der Elemente oberster Ebene (Spec §4, v1.1) und Warnungen.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct XmlDocument {
    /// Elemente oberster Ebene (Text-XML mindestens eines; BXML/SXML normalerweise genau eines).
    pub roots: Vec<Element>,
    /// Warnungen (z. B. BXML/SXML mit w ≠ 1).
    pub warnings: Vec<Warning>,
}

impl XmlDocument {
    /// Erstes Element oberster Ebene (bei ACS3/ACS4/ACS5 die Wurzel).
    pub fn root(&self) -> Option<&Element> {
        self.roots.first()
    }

    /// Das einzige Element oberster Ebene; `None`, wenn es nicht genau eines gibt.
    pub fn single_root(&self) -> Option<&Element> {
        match self.roots.as_slice() {
            [r] => Some(r),
            _ => None,
        }
    }

    /// Übernimmt die Wurzel; Fehler, wenn es nicht genau ein Element oberster Ebene gibt.
    pub fn into_single_root(self) -> Result<Element> {
        let n = self.roots.len();
        let mut it = self.roots.into_iter();
        match (it.next(), n) {
            (Some(r), 1) => Ok(r),
            _ => Err(Error::invalid(
                "XML",
                format!("{n} Elemente oberster Ebene, genau 1 erwartet"),
            )),
        }
    }
}

/// Erkannte Kodierung eines XML-Dokuments.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum XmlEncoding {
    /// Text-XML (ACS3).
    Text,
    /// `BXML` (ACS4).
    Bxml,
    /// `SXML` (ACS5).
    Sxml,
}

/// Liest ein Dokument in beliebiger der drei Kodierungen (Erkennung an der Signatur).
pub fn read_any(data: &[u8]) -> Result<(XmlEncoding, XmlDocument)> {
    if data.starts_with(b"SXML") {
        Ok((XmlEncoding::Sxml, read_sxml(data)?))
    } else if data.starts_with(b"BXML") {
        Ok((XmlEncoding::Bxml, read_bxml(data)?))
    } else {
        let text = std::str::from_utf8(data)
            .map_err(|_| Error::invalid("Text-XML", "kein gültiges UTF-8"))?;
        Ok((XmlEncoding::Text, read_text_xml(text)?))
    }
}
