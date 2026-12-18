//! Eingebettete 1-Bit-Bitmaps aus den Tabellen `EBLC`/`EBDT` (`skin-text.md` §6 v0.5).
//!
//! Eigener kleiner Leser: `ttf-parser` liest `EBDT` zwar, liefert aber keinen Vorschub aus dem
//! Strike und wählt den nächstliegenden statt des genau passenden Strikes. Gelesen werden
//! Indexformate 1–5 und Bildformate 1, 2, 5, 6, 7 (Bittiefe 1); zusammengesetzte Bilder
//! (Formate 8, 9) gelten als fehlend.

use ttf_parser::{Face, Tag};

/// Ein Zeichen aus dem Strike.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BitGlyph {
    /// Breite und Höhe der Bitmap.
    pub w: i32,
    pub h: i32,
    /// Abstand vom Stift zur linken Kante.
    pub bearing_x: i32,
    /// Abstand von der Grundlinie zur Oberkante (nach oben positiv).
    pub bearing_y: i32,
    /// Vorschub in Pixeln.
    pub advance: i32,
    /// Gesetzte Pixel, zeilenweise (Länge w·h).
    pub bits: Vec<bool>,
}

/// Ein Strike der Bittiefe 1 mit genau dieser Pixelgröße.
pub(crate) struct Strike<'a> {
    eblc: &'a [u8],
    ebdt: &'a [u8],
    array: usize,
    count: usize,
}

fn rd<const N: usize>(d: &[u8], o: usize) -> Option<[u8; N]> {
    d.get(o..o.checked_add(N)?)?.try_into().ok()
}
fn u8_(d: &[u8], o: usize) -> Option<u8> {
    d.get(o).copied()
}
fn i8_(d: &[u8], o: usize) -> Option<i32> {
    d.get(o).map(|&b| i32::from(b as i8))
}
fn u16_(d: &[u8], o: usize) -> Option<u16> {
    rd::<2>(d, o).map(u16::from_be_bytes)
}
fn u32_(d: &[u8], o: usize) -> Option<usize> {
    rd::<4>(d, o).map(|b| u32::from_be_bytes(b) as usize)
}

/// Glyphmetriken (Höhe, Breite, bearingX, bearingY, Vorschub); klein (5 Bytes) und groß
/// (8 Bytes) beginnen gleich.
fn metrics(d: &[u8], o: usize) -> Option<(i32, i32, i32, i32, i32)> {
    Some((
        i32::from(u8_(d, o)?),
        i32::from(u8_(d, o + 1)?),
        i8_(d, o + 2)?,
        i8_(d, o + 3)?,
        i32::from(u8_(d, o + 4)?),
    ))
}

impl<'a> Strike<'a> {
    /// Strike mit ppemY = `ppem` und Bittiefe 1, sonst `None`.
    pub fn find(face: &Face<'a>, ppem: u16) -> Option<Strike<'a>> {
        let raw = face.raw_face();
        let eblc = raw.table(Tag::from_bytes(b"EBLC"))?;
        let ebdt = raw.table(Tag::from_bytes(b"EBDT"))?;
        let n = u32_(eblc, 4)?;
        (0..n.min(1024)).find_map(|k| {
            let o = 8 + 48 * k;
            (u16::from(u8_(eblc, o + 45)?) == ppem && u8_(eblc, o + 46)? == 1).then_some(())?;
            Some(Strike {
                eblc,
                ebdt,
                array: u32_(eblc, o)?,
                count: u32_(eblc, o + 8)?,
            })
        })
    }

    /// Zeichen `gid`; `None`, wenn es im Strike fehlt oder nicht lesbar ist.
    pub fn glyph(&self, gid: u16) -> Option<BitGlyph> {
        let d = self.eblc;
        for i in 0..self.count.min(65536) {
            let e = self.array + 8 * i;
            let (first, last) = (u16_(d, e)?, u16_(d, e + 2)?);
            if !(first..=last).contains(&gid) {
                continue;
            }
            let sub = self.array + u32_(d, e + 4)?;
            let (index_format, image_format) = (u16_(d, sub)?, u16_(d, sub + 2)?);
            let image = u32_(d, sub + 4)?;
            let h = sub + 8;
            let idx = usize::from(gid - first);
            // (Lage in EBDT, Länge, Metriken aus EBLC)
            let (off, len, eblc_metrics) = match index_format {
                1 => {
                    let (a, b) = (u32_(d, h + 4 * idx)?, u32_(d, h + 4 * idx + 4)?);
                    (image + a, b.checked_sub(a)?, None)
                }
                2 => {
                    let size = u32_(d, h)?;
                    (image + idx * size, size, Some(metrics(d, h + 4)?))
                }
                3 => {
                    let a = usize::from(u16_(d, h + 2 * idx)?);
                    let b = usize::from(u16_(d, h + 2 * idx + 2)?);
                    (image + a, b.checked_sub(a)?, None)
                }
                4 => {
                    let num = u32_(d, h)?;
                    let j = (0..num).find(|&j| u16_(d, h + 4 + 4 * j) == Some(gid))?;
                    let a = usize::from(u16_(d, h + 4 + 4 * j + 2)?);
                    let b = usize::from(u16_(d, h + 4 + 4 * (j + 1) + 2)?);
                    (image + a, b.checked_sub(a)?, None)
                }
                5 => {
                    let size = u32_(d, h)?;
                    let num = u32_(d, h + 12)?;
                    let j = (0..num).find(|&j| u16_(d, h + 16 + 2 * j) == Some(gid))?;
                    (image + j * size, size, Some(metrics(d, h + 4)?))
                }
                _ => return None,
            };
            if len == 0 {
                return None;
            }
            let data = self.ebdt.get(off..off.checked_add(len)?)?;
            let (m, rest, byte_aligned) = match image_format {
                1 => (metrics(data, 0)?, &data[5..], true),
                2 => (metrics(data, 0)?, &data[5..], false),
                5 => (eblc_metrics?, data, false),
                6 => (metrics(data, 0)?, data.get(8..)?, true),
                7 => (metrics(data, 0)?, data.get(8..)?, false),
                _ => return None,
            };
            return decode(m, rest, byte_aligned);
        }
        None
    }
}

fn decode(m: (i32, i32, i32, i32, i32), data: &[u8], byte_aligned: bool) -> Option<BitGlyph> {
    let (h, w, bearing_x, bearing_y, advance) = m;
    let stride = (w as usize).div_ceil(8);
    let mut bits = Vec::with_capacity((w * h) as usize);
    for y in 0..h as usize {
        for x in 0..w as usize {
            let n = if byte_aligned {
                y * stride * 8 + x
            } else {
                y * w as usize + x
            };
            bits.push(data.get(n / 8)? & (0x80 >> (n % 8)) != 0);
        }
    }
    Some(BitGlyph {
        w,
        h,
        bearing_x,
        bearing_y,
        advance,
        bits,
    })
}
