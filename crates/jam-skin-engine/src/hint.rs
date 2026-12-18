//! Gehintete Vorschübe für das Textmaß (`skin-text.md` §5.1 v0.8): Vorschub der
//! Outline-Glyphe nach Ausführung der TrueType-Hinting-Programme bei ppem, auf ganze Pixel.
//! Umgesetzt mit `skrifa` (reines Rust). Referenz ist FreeType 2.12 mit Standard-Ladeflags und
//! `FT_LOAD_NO_BITMAP` (Antwort 70): Die Engine wird wie dort gewählt (`AutoFallback`), d. h.
//! Schriften ohne Glyph-Instruktionen (z. B. Tahoma aus `fonts-wine`) laufen über den
//! Autohinter, Ziel „glatt, normal“. Nur so stimmen die Referenzwerte (Tahoma Bold ppem 10:
//! `:` = 3, ppem 9: `g` = 5); der reine Interpreter liefert dort den gerundeten linearen
//! Vorschub (4 bzw. 6). Je Glyphe auf ganze Pixel gerundet.

use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, Engine, HintingInstance, HintingOptions, OutlinePen, Target};
use skrifa::{FontRef, GlyphId, MetadataProvider};

struct NullPen;

impl OutlinePen for NullPen {
    fn move_to(&mut self, _: f32, _: f32) {}
    fn line_to(&mut self, _: f32, _: f32) {}
    fn quad_to(&mut self, _: f32, _: f32, _: f32, _: f32) {}
    fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32) {}
    fn close(&mut self) {}
}

/// Gehintete Vorschübe der Glyphen `gids` bei `ppem`; `None` für die ganze Schrift, wenn sie
/// sich nicht hinten lässt, bzw. je Glyphe, wenn diese nicht lesbar ist (dann gilt jeweils der
/// gerundete lineare Vorschub, Rückfrage 70 b).
pub(crate) fn hinted_advances(
    data: &[u8],
    index: u32,
    ppem: u32,
    gids: &[u16],
    mono: bool,
) -> Option<Vec<Option<i32>>> {
    let font = FontRef::from_index(data, index).ok()?;
    let outlines = font.outline_glyphs();
    // Schriften mit eigenen Instruktionen, die laut `gasp` einfarbig gezeichnet werden:
    // Interpreter mit Ziel „einfarbig“ (volles waagerechtes Hinting, `skin-text.md` §2.2 v0.16,
    // z. B. Liberation Sans ppem 11 `HHxgp|ÄW` = 52). Sonst, und ohne Instruktionen (Tahoma aus
    // `fonts-wine`, Autohinter), Ziel „glatt, normal“ wie bisher (Antwort 70)
    // [UNBESTÄTIGT, Rückfrage 113]
    let target = if mono && outlines.prefer_interpreter() {
        Target::Mono
    } else {
        Target::default()
    };
    let options = HintingOptions {
        engine: Engine::AutoFallback,
        target,
    };
    let instance = HintingInstance::new(
        &outlines,
        Size::new(ppem as f32),
        LocationRef::default(),
        options,
    )
    .ok()?;
    Some(
        gids.iter()
            .map(|&g| {
                let glyph = outlines.get(GlyphId::new(u32::from(g)))?;
                let m = glyph
                    .draw(DrawSettings::hinted(&instance, false), &mut NullPen)
                    .ok()?;
                Some(m.advance_width?.round() as i32)
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::hinted_advances;
    use skrifa::{FontRef, MetadataProvider};

    /// Gehintete Vorschübe je Zeichen (gid über `cmap`); `None`, wenn die Schrift fehlt.
    fn advances(path: &str, ppem: u32, text: &str) -> Option<Vec<i32>> {
        let Ok(data) = std::fs::read(path) else {
            eprintln!("übersprungen: {path} fehlt");
            return None;
        };
        let font = FontRef::new(&data).unwrap();
        let cmap = font.charmap();
        let gids: Vec<u16> = text
            .chars()
            .map(|c| cmap.map(c).unwrap().to_u32() as u16)
            .collect();
        let v = hinted_advances(&data, 0, ppem, &gids, false).unwrap();
        Some(v.into_iter().map(Option::unwrap).collect())
    }

    /// Referenzwerte aus Antwort 70 (FreeType 2.12, `FT_LOAD_NO_BITMAP`, Tahoma Bold) und
    /// `skin-text.md` §5.1 (Tahoma ppem 12: „i“ 3, „W“ 11).
    #[test]
    fn reference_advances_tahoma() {
        let bold = "/usr/share/wine/fonts/tahomabd.ttf";
        let chars = "0:HxgpAW|";
        if let Some(v) = advances(bold, 9, chars) {
            assert_eq!(v, [6, 3, 7, 5, 5, 6, 6, 9, 6], "ppem 9");
        }
        if let Some(v) = advances(bold, 10, chars) {
            assert_eq!(v, [6, 3, 8, 6, 6, 6, 7, 10, 6], "ppem 10");
        }
        // „00:00:00“ fett ppem 10 = 42, „HHxgp|AW“ = 57 bzw. 51 bei ppem 9
        if let Some(v) = advances(bold, 10, "00:00:00") {
            assert_eq!(v.iter().sum::<i32>(), 42);
        }
        if let Some(v) = advances(bold, 10, "HHxgp|AW") {
            assert_eq!(v.iter().sum::<i32>(), 57);
        }
        if let Some(v) = advances(bold, 9, "HHxgp|AW") {
            assert_eq!(v.iter().sum::<i32>(), 51);
        }
        if let Some(v) = advances("/usr/share/wine/fonts/tahoma.ttf", 12, "iW") {
            assert_eq!(v, [3, 11]);
        }
    }
}
