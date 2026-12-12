//! Bildsatz `imageSet` (Spec §6): DPI-Varianten einer Bildressource.

use super::Element;
use crate::container::{ResourceKind, Skin};
use crate::error::{Error, Result, Warning};

/// Eine DPI-Variante.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageSetVariant {
    /// Auflösung (96, 120, 144, 192 …).
    pub dpi: u32,
    /// Name der Bildressource.
    pub image: String,
}

/// Ausgewerteter Bildsatz.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ImageSet {
    /// Varianten in Dokumentreihenfolge.
    pub variants: Vec<ImageSetVariant>,
}

impl ImageSet {
    /// Wertet ein `imageSet`-Element aus. Kinder mit anderem Namen als `image` sind ein Fehler.
    pub fn from_element(el: &Element) -> Result<Self> {
        if el.name != "imageSet" {
            return Err(Error::invalid(
                "imageSet",
                format!("Wurzel „{}“ statt „imageSet“", el.name),
            ));
        }
        let mut variants = Vec::new();
        for (i, c) in el.children.iter().enumerate() {
            let ctx = format!("imageSet, Kind {i}");
            if c.name != "image" {
                return Err(Error::invalid(
                    ctx,
                    format!("Element „{}“ statt „image“", c.name),
                ));
            }
            let dpi = c
                .get_attr("dpi")
                .ok_or_else(|| Error::invalid(&ctx, "Attribut „dpi“ fehlt"))?;
            let dpi = dpi
                .trim()
                .parse::<u32>()
                .map_err(|_| Error::invalid(&ctx, format!("dpi „{dpi}“ ist keine Zahl")))?;
            let image = c
                .text
                .clone()
                .ok_or_else(|| Error::invalid(&ctx, "Bildname (Text) fehlt"))?;
            variants.push(ImageSetVariant { dpi, image });
        }
        Ok(ImageSet { variants })
    }

    /// Wandelt zurück in ein Element.
    pub fn to_element(&self) -> Element {
        let mut el = Element::new("imageSet");
        for v in &self.variants {
            el.children.push(
                Element::new("image")
                    .attr("dpi", v.dpi.to_string())
                    .with_text(v.image.clone()),
            );
        }
        el
    }

    /// Auswahl für eine Ziel-Auflösung nach dem Vorschlag der Spec ([UNBESTÄTIGT]):
    /// kleinste Variante mit dpi ≥ Ziel, sonst die größte.
    pub fn select(&self, target_dpi: u32) -> Option<&ImageSetVariant> {
        self.variants
            .iter()
            .filter(|v| v.dpi >= target_dpi)
            .min_by_key(|v| v.dpi)
            .or_else(|| self.variants.iter().max_by_key(|v| v.dpi))
    }

    /// Prüft, ob alle Bildressourcen im Skin existieren (ACS5: Typ 1 mit diesem Namen;
    /// ältere Container: auch `<Name>.img`). Fehlende Ziele werden als Warnung gemeldet.
    pub fn check(&self, skin: &Skin, set_name: &str) -> Vec<Warning> {
        let mut out = Vec::new();
        for v in &self.variants {
            let found = skin.get(ResourceKind::Image, &v.image).is_some()
                || skin
                    .get(ResourceKind::Image, &format!("{}.img", v.image))
                    .is_some();
            if !found {
                out.push(Warning::new(
                    Some(set_name),
                    format!(
                        "Bildsatz verweist auf fehlende Bildressource „{}“ ({} dpi)",
                        v.image, v.dpi
                    ),
                ));
            }
        }
        out
    }
}
