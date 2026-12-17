//! Gehintete Vorschübe für das Textmaß (`skin-text.md` §5.1 v0.8): Vorschub der
//! Outline-Glyphe nach Ausführung der TrueType-Hinting-Programme bei ppem, auf ganze Pixel.
//! Umgesetzt mit `skrifa` (reines Rust, TrueType-Interpreter), Ziel „glatt, normal“ wie die in
//! der Spec genannte Referenz (Standard-Interpreter ohne Bitmaps).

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
) -> Option<Vec<Option<i32>>> {
    let font = FontRef::from_index(data, index).ok()?;
    let outlines = font.outline_glyphs();
    let options = HintingOptions {
        engine: Engine::Interpreter,
        target: Target::default(),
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
