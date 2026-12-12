//! Einfacher BMP-Leser für Vorschaubilder (Info-Block der Container).
//!
//! Unterstützt unkomprimierte 24- und 32-Bit-Bilder (Kompression 0 oder 3 bei 32 Bit), unten
//! oder oben beginnend. Abgeschnittene Pixeldaten sind erlaubt (Spec ACS3/ACS4 §4): fehlende
//! Pixel bleiben transparent (0). Maßgeblich ist die tatsächliche Datenlänge, nie `bfSize`.

use crate::bytes::Reader;
use crate::error::{Error, Result};

/// Dekodiertes BMP.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedBmp {
    /// Breite.
    pub width: u32,
    /// Höhe.
    pub height: u32,
    /// Bits pro Pixel der Quelle (24 oder 32).
    pub bits_per_pixel: u16,
    /// BGRA, Zeilen von oben. Bei 24 Bit ist Alpha 255; bei 32 Bit wie gespeichert.
    pub data: Vec<u8>,
    /// Anzahl vollständig vorhandener Zeilen (kleiner als `height`, wenn abgeschnitten).
    pub complete_rows: u32,
}

impl DecodedBmp {
    /// `true`, wenn Pixeldaten fehlten.
    pub fn is_truncated(&self) -> bool {
        self.complete_rows < self.height
    }
}

/// Dekodiert ein (evtl. abgeschnittenes) BMP.
pub fn decode_bmp(data: &[u8]) -> Result<DecodedBmp> {
    let mut r = Reader::new(data, "BMP");
    if r.bytes(2)? != b"BM" {
        return Err(Error::invalid("BMP", "Signatur „BM“ fehlt"));
    }
    let _bf_size = r.u32()?;
    r.bytes(4)?;
    let off = r.u32()? as usize;
    let header_size = r.u32()?;
    if header_size < 40 {
        return Err(Error::Unsupported(format!(
            "BMP-Infokopf mit {header_size} Bytes"
        )));
    }
    let w = r.i32()?;
    let h = r.i32()?;
    let _planes = r.u16()?;
    let bpp = r.u16()?;
    let compression = r.u32()?;
    let ok = matches!((bpp, compression), (24, 0) | (32, 0) | (32, 3));
    if !ok {
        return Err(Error::Unsupported(format!(
            "BMP mit {bpp} Bit/Kompression {compression}"
        )));
    }
    if w < 0 || h == i32::MIN {
        return Err(Error::invalid("BMP", "ungültige Abmessungen"));
    }
    let width = w as u32;
    let height = h.unsigned_abs();
    let top_down = h < 0;
    let bytes_pp = usize::from(bpp / 8);
    let stride = (width as usize * bytes_pp).div_ceil(4) * 4;
    let total = (width as u64) * (height as u64) * 4;
    // Schutz vor großen Allokationen aus ungeprüften Kopffeldern.
    let cap = (data.len() as u64).saturating_mul(2) + (1 << 20);
    if total > cap {
        return Err(Error::invalid(
            "BMP",
            format!("Abmessungen {width}×{height} passen nicht zur Dateigröße"),
        ));
    }
    let mut out = vec![0u8; total as usize];
    let pixels = data.get(off..).unwrap_or(&[]);
    let mut complete_rows = if width == 0 { height } else { 0 };
    let rows = if width == 0 { 0 } else { height as usize };
    for row in 0..rows {
        let src_row = row * stride;
        let dst_y = if top_down {
            row
        } else {
            height as usize - 1 - row
        };
        let avail = pixels.get(src_row..).unwrap_or(&[]);
        if avail.len() >= width as usize * bytes_pp {
            complete_rows += 1;
        }
        for x in 0..width as usize {
            let Some(p) = avail.get(x * bytes_pp..x * bytes_pp + bytes_pp) else {
                break;
            };
            let d = (dst_y * width as usize + x) * 4;
            out[d] = p[0];
            out[d + 1] = p[1];
            out[d + 2] = p[2];
            out[d + 3] = if bytes_pp == 4 { p[3] } else { 255 };
        }
    }
    Ok(DecodedBmp {
        width,
        height,
        bits_per_pixel: bpp,
        data: out,
        complete_rows,
    })
}
