//! `skin-library.md` §3d (2026-12-26): Farben der Liste im Spaltenfilter – Gruppe
//! `StyleFilterBox` › `StyleTreeList` der Bibliothekstabelle (`MLTable`). JamPlayer verwendet
//! sie für die Listen und Felder des Filterdialogs (§3c); fehlen sie, gelten dessen eigene
//! Farben.

use jam_skin_format::xml::Element;

use super::Form;
use crate::resources::ColorRef;

/// Farben aus `MLTable` › `StyleFilterBox` › `StyleTreeList` (jeweils nur, wenn gesetzt und
/// mit Alpha > 0).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FilterBoxColors {
    /// `BackgroundColor`
    pub background: Option<u32>,
    /// `BorderColor`
    pub border: Option<u32>,
    /// `RowColor1`, `RowColor2` (Zeilen im Wechsel)
    pub rows: [Option<u32>; 2],
    /// `RowColorHovered`
    pub hover: Option<u32>,
    /// `RowColorHoveredText`
    pub hover_text: Option<u32>,
    /// `RowColorSelectedText`
    pub selected_text: Option<u32>,
    /// `RowColorText` (Schrift)
    pub text: Option<u32>,
}

impl FilterBoxColors {
    /// Keine Farbe gesetzt?
    pub fn is_empty(&self) -> bool {
        *self == FilterBoxColors::default()
    }
}

fn find<'a>(list: &'a [Element], name: &str) -> Option<&'a Element> {
    list.iter().find(|p| {
        p.name == "property"
            && p.get_attr("name")
                .is_some_and(|n| n.eq_ignore_ascii_case(name))
    })
}

impl Form {
    /// Farben der Filterliste der ersten Bibliothekstabelle (`link` = `MLTable`) dieses
    /// Formulars oder eines eingebetteten bzw. abgedockten; `None` ohne Tabelle oder ohne
    /// gesetzte Farbe.
    pub fn filter_box_colors(&self) -> Option<FilterBoxColors> {
        let own = self.nodes.iter().find_map(|n| {
            if !n.link.as_deref()?.eq_ignore_ascii_case("MLTable") {
                return None;
            }
            let group = find(&n.properties, "StyleFilterBox")?;
            let tree = find(&group.children, "StyleTreeList")?;
            let color = |name: &str| {
                let e = find(&tree.children, name)?;
                let c = ColorRef::parse_property(e, &mut Vec::new())?;
                self.resources.resolve_color(&c)
            };
            let visible = |name: &str| color(name).filter(|c| c >> 24 != 0);
            // Alpha 0 (`Skin.Color.None`) gilt als nicht gesetzt
            let c = FilterBoxColors {
                background: visible("BackgroundColor"),
                border: visible("BorderColor"),
                rows: [visible("RowColor1"), visible("RowColor2")],
                hover: visible("RowColorHovered"),
                hover_text: visible("RowColorHoveredText"),
                selected_text: visible("RowColorSelectedText"),
                text: visible("RowColorText"),
            };
            (!c.is_empty()).then_some(c)
        });
        own.or_else(|| {
            self.docked
                .iter()
                .chain(&self.undocked)
                .find_map(|d| d.form.filter_box_colors())
        })
    }
}
