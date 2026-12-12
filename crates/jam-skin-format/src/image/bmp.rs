//! Windows-Bitmaps (BMP): Vorschaubilder im Info-Block und BMP-Ressourcen in ACS2/ACS3
//! (Spec `skin-image-formats.md` §7, v1.2).
//!
//! Unterstützt `BITMAPINFOHEADER` (und größere Köpfe) mit 1, 4 und 8 Bit (Farbtabelle) sowie 24
//! und 32 Bit, ohne Kompression (bei 32 Bit auch Kompression 3 mit Standardmasken), beide
//! Zeilenrichtungen und auf 4 Bytes aufgefüllte Zeilen. RLE und andere Varianten liefern
//! [`Error::Unsupported`]; das betrifft nur diese eine Ressource.
//!
//! Abgeschnittene Pixeldaten sind erlaubt (Spec ACS3/ACS4 §4): fehlende Pixel bleiben transparent
//! (0). Maßgeblich ist die tatsächliche Datenlänge, nie `bfSize`.

use crate::bytes::Reader;
use crate::error::{Error, Result};

/// Dekodiertes BMP im gemeinsamen Pixelformat (Spec §1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedBmp {
    /// Breite.
    pub width: u32,
    /// Höhe.
    pub height: u32,
    /// Bits pro Pixel der Quelle (1, 4, 8, 24 oder 32).
    pub bits_per_pixel: u16,
    /// BGRA mit vormultipliziertem Alpha, Zeilen von oben.
    ///
    /// Alpha-Regel (§7, [UNBESTÄTIGT]): 1–24 Bit sind deckend. Bei 32 Bit gilt das Bild als deckend,
    /// wenn Alpha überall 0 ist; sonst wird das (nicht vormultiplizierte) Alpha übernommen und die
    /// Farbkanäle werden vormultipliziert.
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

/// Vormultipliziert einen Farbkanal (gerundet).
fn premul(c: u8, a: u8) -> u8 {
    ((u16::from(c) * u16::from(a) + 127) / 255) as u8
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
    let _image_size = r.u32()?;
    let _xppm = r.i32()?;
    let _yppm = r.i32()?;
    let clr_used = r.u32()?;
    match (bpp, compression) {
        (1 | 4 | 8 | 24 | 32, 0) => {}
        (32, 3) => {
            // BI_BITFIELDS: nur die Standardmasken (BGRA-Reihenfolge) werden unterstützt.
            // Masken folgen dem 40-Byte-Kopf bzw. stehen bei größeren Köpfen an derselben Stelle.
            let masks = data.get(54..66);
            let ok = masks.is_some_and(|m| {
                m[0..4] == 0x00FF_0000u32.to_le_bytes()
                    && m[4..8] == 0x0000_FF00u32.to_le_bytes()
                    && m[8..12] == 0x0000_00FFu32.to_le_bytes()
            });
            if !ok {
                return Err(Error::Unsupported(
                    "BMP mit 32 Bit und abweichenden Farbmasken".into(),
                ));
            }
        }
        (b, 1 | 2) => {
            return Err(Error::Unsupported(format!(
                "BMP mit RLE-Kompression ({b} Bit)"
            )))
        }
        (b, c) => {
            return Err(Error::Unsupported(format!(
                "BMP mit {b} Bit/Kompression {c}"
            )))
        }
    }
    if w < 0 || h == i32::MIN {
        return Err(Error::invalid("BMP", "ungültige Abmessungen"));
    }
    let width = w as u32;
    let height = h.unsigned_abs();
    let top_down = h < 0;

    // Farbtabelle (B, G, R, reserviert) direkt nach dem Infokopf.
    let mut palette: Vec<[u8; 3]> = Vec::new();
    if bpp <= 8 {
        let max = 1usize << bpp;
        let count = if clr_used == 0 {
            max
        } else {
            (clr_used as usize).min(max)
        };
        let start = 14usize.saturating_add(header_size as usize);
        for i in 0..count {
            let p = start + i * 4;
            match data.get(p..p + 3) {
                Some(c) => palette.push([c[0], c[1], c[2]]),
                None => break,
            }
        }
    }

    let stride = ((width as u64) * u64::from(bpp)).div_ceil(32) * 4;
    let total = (width as u64) * (height as u64) * 4;
    // Schutz vor großen Allokationen aus ungeprüften Kopffeldern: das Ergebnis darf die
    // Pixeldaten höchstens um den Faktor 32 (1 Bit → 32 Bit) plus Reserve übersteigen.
    let cap = (data.len() as u64).saturating_mul(64) + (1 << 20);
    if total > cap {
        return Err(Error::invalid(
            "BMP",
            format!("Abmessungen {width}×{height} passen nicht zur Dateigröße"),
        ));
    }
    let stride = stride as usize;
    let row_bytes = ((width as usize) * usize::from(bpp)).div_ceil(8);
    let pixels = data.get(off..).unwrap_or(&[]);
    let rows = if width == 0 { 0 } else { height as usize };

    // Alpha-Regel für 32 Bit: alle vorhandenen Alphawerte 0 → deckend.
    let alpha_all_zero = bpp == 32 && {
        let mut all_zero = true;
        'outer: for row in 0..rows {
            let avail = pixels.get(row * stride..).unwrap_or(&[]);
            for x in 0..width as usize {
                match avail.get(x * 4 + 3) {
                    Some(0) => {}
                    Some(_) => {
                        all_zero = false;
                        break 'outer;
                    }
                    None => break,
                }
            }
        }
        all_zero
    };

    let mut out = vec![0u8; total as usize];
    let mut complete_rows = if width == 0 { height } else { 0 };
    for row in 0..rows {
        let dst_y = if top_down {
            row
        } else {
            height as usize - 1 - row
        };
        let avail = pixels.get(row * stride..).unwrap_or(&[]);
        if avail.len() >= row_bytes {
            complete_rows += 1;
        }
        for x in 0..width as usize {
            let bgra = match bpp {
                32 => {
                    let Some(p) = avail.get(x * 4..x * 4 + 4) else {
                        break;
                    };
                    if alpha_all_zero {
                        [p[0], p[1], p[2], 255]
                    } else {
                        let a = p[3];
                        [premul(p[0], a), premul(p[1], a), premul(p[2], a), a]
                    }
                }
                24 => {
                    let Some(p) = avail.get(x * 3..x * 3 + 3) else {
                        break;
                    };
                    [p[0], p[1], p[2], 255]
                }
                _ => {
                    let bits = usize::from(bpp);
                    let bit_pos = x * bits;
                    let Some(&byte) = avail.get(bit_pos / 8) else {
                        break;
                    };
                    let shift = 8 - bits - (bit_pos % 8);
                    let idx = usize::from((byte >> shift) & ((1u16 << bits) - 1) as u8);
                    // Index außerhalb der Farbtabelle: schwarz (deckend).
                    let c = palette.get(idx).copied().unwrap_or([0, 0, 0]);
                    [c[0], c[1], c[2], 255]
                }
            };
            let d = (dst_y * width as usize + x) * 4;
            out[d..d + 4].copy_from_slice(&bgra);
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
