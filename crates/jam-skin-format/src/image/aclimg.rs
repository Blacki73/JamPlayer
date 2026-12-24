//! ACLIMG32 (Spec `skin-image-formats.md` §4).

use super::{
    pixel_bytes, ContentOffsets, Draw, DrawFlags, FrameColors, FrameValues, ImageFormat, Layout,
    Margins, Orientation, Pixels, RawChunk, SkinImage, StretchMode, TileArea, TileDirection,
};
use crate::bytes::{len_u32, Reader, WriteLe};
use crate::error::{Error, Result};
use crate::zlib::{deflate_zlib, inflate_zlib_sized, InflateError};

const KNOWN: [&[u8; 4]; 7] = [
    b"bits", b"bitz", b"draw", b"layt", b"fram", b"ifam", b"XDPI",
];

fn chunk_err(id: &[u8; 4], msg: impl Into<String>) -> Error {
    Error::invalid(
        format!("ACLIMG32-Chunk „{}“", String::from_utf8_lossy(id)),
        msg,
    )
}

pub(super) fn read(data: &[u8]) -> Result<SkinImage> {
    read_with(data, true)
}

/// Wie [`read`], `pixels` = `false`: Pixelchunks werden nur im Kopf gelesen (Format, Breite,
/// Höhe; `data` leer), nicht entpackt (H5b: Umwandeln braucht nur Kopfdaten).
pub(super) fn read_with(data: &[u8], pixels: bool) -> Result<SkinImage> {
    let mut r = Reader::new(data, "ACLIMG32");
    r.bytes(8)?;
    let version = r.u32()?;
    let count = r.u32()?;
    if count as usize > r.remaining() / 8 {
        return Err(Error::invalid(
            "ACLIMG32",
            format!("Chunkanzahl {count} passt nicht in {} Bytes", r.remaining()),
        ));
    }
    let mut img = SkinImage {
        source: ImageFormat::Aclimg32,
        version,
        pixels: None,
        layout: None,
        draw: None,
        fram: None,
        ifam: None,
        xdpi: None,
        legacy: None,
        extra_chunks: Vec::new(),
        chunk_order: Vec::new(),
    };
    for _ in 0..count {
        let id: [u8; 4] = r.array()?;
        let size = r.u32()? as usize;
        let body = r
            .bytes(size)
            .map_err(|e| e.within(&format!("Chunk „{}“", String::from_utf8_lossy(&id))))?;
        img.chunk_order.push(id);
        let handled = match &id {
            b"bits" | b"bitz" if img.pixels.is_none() => {
                img.pixels = Some(if pixels {
                    read_pixels(&id, body)?
                } else {
                    read_pixel_header(&id, body)?
                });
                true
            }
            b"layt" if img.layout.is_none() => {
                img.layout = Some(read_layout(body)?);
                true
            }
            b"draw" if img.draw.is_none() => {
                if body.len() != 5 {
                    return Err(chunk_err(&id, format!("Länge {} statt 5", body.len())));
                }
                img.draw = Some(Draw {
                    flags: DrawFlags(u32::from_le_bytes([body[0], body[1], body[2], body[3]])),
                    stretch: StretchMode::from_byte(body[4]),
                });
                true
            }
            b"fram" if img.fram.is_none() => {
                let mut c = Reader::new(body, "fram");
                let a = c.u8()?;
                let b = c.u32()?;
                img.fram = Some(FrameValues {
                    a,
                    b,
                    values: c.rest().to_vec(),
                });
                true
            }
            b"ifam" if img.ifam.is_none() => {
                let mut c = Reader::new(body, "ifam");
                let a = c.u8()?;
                let b = c.u32()?;
                if !c.remaining().is_multiple_of(8) {
                    return Err(chunk_err(&id, "Länge nicht 5 + 8·n"));
                }
                let mut entries = Vec::with_capacity(c.remaining() / 8);
                while !c.is_empty() {
                    entries.push((c.u32()?, c.u32()?));
                }
                img.ifam = Some(FrameColors { a, b, entries });
                true
            }
            b"XDPI" if img.xdpi.is_none() => {
                if body.len() != 2 {
                    return Err(chunk_err(&id, format!("Länge {} statt 2", body.len())));
                }
                img.xdpi = Some(u16::from_le_bytes([body[0], body[1]]));
                true
            }
            _ => false,
        };
        if !handled {
            img.extra_chunks.push(RawChunk {
                id,
                data: body.to_vec(),
            });
        }
    }
    if !r.is_empty() {
        return Err(Error::invalid(
            "ACLIMG32",
            format!("{} Bytes nach dem letzten Chunk", r.remaining()),
        ));
    }
    let n = img.layout.map_or(1, |l| l.frame_count) as usize;
    if let Some(f) = &img.fram {
        if f.values.len() != n {
            return Err(chunk_err(
                b"fram",
                format!("{} Werte, aber n = {n} Einzelbilder", f.values.len()),
            ));
        }
    }
    if let Some(f) = &img.ifam {
        if f.entries.len() != n {
            return Err(chunk_err(
                b"ifam",
                format!("{} Einträge, aber n = {n} Einzelbilder", f.entries.len()),
            ));
        }
    }
    Ok(img)
}

/// Kopf eines Pixelchunks ohne die Pixel (Größe geprüft wie beim vollen Lesen).
fn read_pixel_header(id: &[u8; 4], body: &[u8]) -> Result<Pixels> {
    let mut c = Reader::new(body, "Pixelchunk");
    let format = c.u32()?;
    let width = c.u32()?;
    let height = c.u32()?;
    pixel_bytes(width, height, "Pixelchunk")?;
    Ok(Pixels {
        format,
        width,
        height,
        data: Vec::new(),
        compressed: id == b"bitz",
    })
}

fn read_pixels(id: &[u8; 4], body: &[u8]) -> Result<Pixels> {
    let mut c = Reader::new(body, "Pixelchunk");
    let format = c.u32()?;
    let width = c.u32()?;
    let height = c.u32()?;
    let expected = pixel_bytes(width, height, "Pixelchunk")?;
    let compressed = id == b"bitz";
    let data = if compressed {
        let l = c.u32()? as usize;
        if l != c.remaining() {
            return Err(chunk_err(
                id,
                format!("Stromlänge L = {l}, aber {} Bytes vorhanden", c.remaining()),
            ));
        }
        let (d, used) = inflate_zlib_sized(c.rest(), expected).map_err(|e| match e {
            InflateError::TooLarge => chunk_err(id, "entpackt größer als Breite·Höhe·4"),
            e => chunk_err(id, e.to_string()),
        })?;
        if d.len() != expected {
            return Err(chunk_err(
                id,
                format!("entpackt {} statt {expected} Bytes", d.len()),
            ));
        }
        if used != l {
            return Err(chunk_err(id, "Bytes nach dem Ende des zlib-Stroms"));
        }
        d
    } else {
        // §4.1 v1.10: überzählige Bytes werden ignoriert (die ersten Breite·Höhe·4 gelten),
        // zu wenige verwerfen das Bild
        if c.remaining() < expected {
            return Err(chunk_err(
                id,
                format!(
                    "{} Pixelbytes statt Breite·Höhe·4 = {expected}",
                    c.remaining()
                ),
            ));
        }
        c.rest()[..expected].to_vec()
    };
    Ok(Pixels {
        format,
        width,
        height,
        data,
        compressed,
    })
}

fn read_layout(body: &[u8]) -> Result<Layout> {
    if body.len() != 54 {
        return Err(chunk_err(b"layt", format!("Länge {} statt 54", body.len())));
    }
    let mut c = Reader::new(body, "layt");
    let orientation = Orientation::from_byte(c.u8()?);
    let frame_count = c.u32()?;
    let margins = Margins {
        left: c.u32()?,
        top: c.u32()?,
        right: c.u32()?,
        bottom: c.u32()?,
    };
    let content_offsets = ContentOffsets {
        left: c.i32()?,
        top: c.i32()?,
        right: c.i32()?,
        bottom: c.i32()?,
    };
    let tile_direction = TileDirection::from_byte(c.u8()?);
    let tile_areas = [
        TileArea {
            position: c.i32()?,
            length: c.i32()?,
        },
        TileArea {
            position: c.i32()?,
            length: c.i32()?,
        },
    ];
    Ok(Layout {
        orientation,
        frame_count,
        margins,
        content_offsets,
        tile_direction,
        tile_areas,
    })
}

/// Inhalt eines typisierten Chunks (ohne Kennung/Größe); `None`, wenn im Modell nicht vorhanden.
fn typed_chunk(img: &SkinImage, slot: &[u8; 4]) -> Result<Option<([u8; 4], Vec<u8>)>> {
    let mut b = Vec::new();
    let id = match slot {
        b"bits" | b"bitz" => {
            let Some(p) = &img.pixels else {
                return Ok(None);
            };
            let expected = pixel_bytes(p.width, p.height, "ACLIMG32 schreiben")?;
            if p.data.len() != expected {
                return Err(Error::invalid(
                    "ACLIMG32 schreiben",
                    format!("{} Pixelbytes statt {expected}", p.data.len()),
                ));
            }
            b.put_u32(p.format);
            b.put_u32(p.width);
            b.put_u32(p.height);
            if p.compressed {
                let z = deflate_zlib(&p.data);
                b.put_u32(len_u32(z.len(), "bitz")?);
                b.extend_from_slice(&z);
                *b"bitz"
            } else {
                b.extend_from_slice(&p.data);
                *b"bits"
            }
        }
        b"layt" => {
            let Some(l) = &img.layout else {
                return Ok(None);
            };
            b.put_u8(l.orientation.to_byte());
            b.put_u32(l.frame_count);
            for v in [
                l.margins.left,
                l.margins.top,
                l.margins.right,
                l.margins.bottom,
            ] {
                b.put_u32(v);
            }
            let o = l.content_offsets;
            for v in [o.left, o.top, o.right, o.bottom] {
                b.put_i32(v);
            }
            b.put_u8(l.tile_direction.to_byte());
            for a in l.tile_areas {
                b.put_i32(a.position);
                b.put_i32(a.length);
            }
            *b"layt"
        }
        b"draw" => {
            let Some(d) = &img.draw else {
                return Ok(None);
            };
            b.put_u32(d.flags.0);
            b.put_u8(d.stretch.to_byte());
            *b"draw"
        }
        b"fram" => {
            let Some(f) = &img.fram else {
                return Ok(None);
            };
            b.put_u8(f.a);
            b.put_u32(f.b);
            b.extend_from_slice(&f.values);
            *b"fram"
        }
        b"ifam" => {
            let Some(f) = &img.ifam else {
                return Ok(None);
            };
            b.put_u8(f.a);
            b.put_u32(f.b);
            for &(x, y) in &f.entries {
                b.put_u32(x);
                b.put_u32(y);
            }
            *b"ifam"
        }
        b"XDPI" => {
            let Some(d) = img.xdpi else {
                return Ok(None);
            };
            b.put_u16(d);
            *b"XDPI"
        }
        _ => return Ok(None),
    };
    Ok(Some((id, b)))
}

/// Schreibt ein Bild als ACLIMG32.
///
/// Reihenfolge der Chunks: wie in [`SkinImage::chunk_order`] (verlustfreies Neuschreiben inkl.
/// unbekannter Chunks), sonst `bits|bitz draw layt fram ifam XDPI`, danach unbekannte Chunks.
/// Das Versionsfeld wird aus dem Modell übernommen (alte Formate: siehe
/// [`SkinImage::to_aclimg32`]).
pub fn write_aclimg32(img: &SkinImage) -> Result<Vec<u8>> {
    let mut chunks: Vec<([u8; 4], Vec<u8>)> = Vec::new();
    let mut done = [false; 6]; // Pixel, draw, layt, fram, ifam, XDPI
    let slot_index = |id: &[u8; 4]| -> Option<usize> {
        let i = KNOWN.iter().position(|k| *k == id)?;
        Some(if i == 0 { 0 } else { i - 1 })
    };
    let mut extra_used = vec![false; img.extra_chunks.len()];
    for id in &img.chunk_order {
        if let Some(s) = slot_index(id) {
            if !done[s] {
                done[s] = true;
                if let Some(c) = typed_chunk(img, id)? {
                    chunks.push(c);
                }
                continue;
            }
        }
        if let Some(i) = img
            .extra_chunks
            .iter()
            .enumerate()
            .position(|(i, c)| !extra_used[i] && c.id == *id)
        {
            extra_used[i] = true;
            chunks.push((img.extra_chunks[i].id, img.extra_chunks[i].data.clone()));
        }
    }
    for (s, id) in [b"bits", b"draw", b"layt", b"fram", b"ifam", b"XDPI"]
        .into_iter()
        .enumerate()
    {
        if !done[s] {
            if let Some(c) = typed_chunk(img, id)? {
                chunks.push(c);
            }
        }
    }
    for (i, c) in img.extra_chunks.iter().enumerate() {
        if !extra_used[i] {
            chunks.push((c.id, c.data.clone()));
        }
    }

    let mut out = Vec::new();
    out.extend_from_slice(b"ACLIMG32");
    out.put_u32(img.version);
    out.put_u32(len_u32(chunks.len(), "Chunkanzahl")?);
    for (id, body) in chunks {
        out.extend_from_slice(&id);
        out.put_u32(len_u32(body.len(), "Chunkgröße")?);
        out.extend_from_slice(&body);
    }
    Ok(out)
}
