//! ASEIMG32 und MySknImg (Spec `skin-image-formats.md` §5): fester 70-Byte-Kopf.

use super::{
    pixel_bytes, ContentOffsets, FrameValues, ImageFormat, Layout, LegacyHeader, Margins,
    Orientation, Pixels, SkinImage, StretchMode, TileArea, TileDirection,
};
use crate::bytes::Reader;
use crate::error::{Error, Result, Warning};

pub(super) fn read(
    data: &[u8],
    format: ImageFormat,
    warnings: &mut Vec<Warning>,
) -> Result<SkinImage> {
    let ctx = match format {
        ImageFormat::Aseimg32 => "ASEIMG32",
        _ => "MySknImg",
    };
    let mut r = Reader::new(data, "Bildkopf");
    r.bytes(8)?;
    let version = r.u32()?;
    let p = r.u32()? as usize;
    let byte16 = r.u8()?;
    let byte17 = r.u8()?;
    let n = r.u16()?;
    r.bytes(2)?;
    let byte22 = r.u8()?;
    let byte23 = r.u8()?;
    r.bytes(3)?;
    let orientation = Orientation::from_byte(r.u8()?);
    let margins = Margins {
        left: r.u32()?,
        top: r.u32()?,
        right: r.u32()?,
        bottom: r.u32()?,
    };
    // Byte 44 = Streckmodus (Spec v1.4), nicht Kachelrichtung C.
    let stretch_mode = StretchMode::from_byte(r.u8()?);
    let tile_areas = [
        TileArea {
            position: r.i32()?,
            length: r.i32()?,
        },
        TileArea {
            position: r.i32()?,
            length: r.i32()?,
        },
    ];
    let byte61 = r.u8()?;
    let width = r.u32()?;
    let height = r.u32()?;
    let expected = pixel_bytes(width, height, ctx)?;
    if p != expected {
        return Err(Error::invalid(
            ctx,
            format!("Pixelbytes P = {p} ≠ Breite·Höhe·4 = {expected}"),
        ));
    }
    let pixels = r.bytes(p).map_err(|e| e.within(ctx))?.to_vec();
    let values = match format {
        ImageFormat::Aseimg32 => r.bytes(n as usize).map_err(|e| e.within(ctx))?.to_vec(),
        _ => vec![0; n as usize],
    };
    // Überzählige Bytes: mit Warnung ignorieren (Spec §5, v1.1).
    if !r.is_empty() {
        warnings.push(Warning::new(
            None,
            format!(
                "{ctx}: {} überzählige Bytes am Ende ignoriert",
                r.remaining()
            ),
        ));
    }
    Ok(SkinImage {
        source: format,
        version,
        pixels: Some(Pixels {
            format: Pixels::detect_format(&pixels),
            width,
            height,
            data: pixels,
            compressed: false,
        }),
        layout: Some(Layout {
            orientation,
            frame_count: u32::from(n),
            margins,
            content_offsets: ContentOffsets::default(),
            // Die alten Formate haben keine Kachelrichtung; C = 0 (Spec §6, v1.4).
            tile_direction: TileDirection::Horizontal,
            tile_areas,
        }),
        draw: None,
        fram: Some(FrameValues {
            a: byte17,
            b: 0,
            values,
        }),
        ifam: None,
        xdpi: None,
        legacy: Some(LegacyHeader {
            byte16,
            byte17,
            state_frames_flag: byte22,
            state_frames: byte23,
            stretch_mode,
            byte61,
        }),
        extra_chunks: Vec::new(),
        chunk_order: Vec::new(),
    })
}
