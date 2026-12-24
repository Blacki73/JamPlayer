//! PNG lesen und schreiben (Crate `png`).

use crate::{decode_size_ok, Surface};

/// Fehler beim Lesen oder Schreiben einer PNG-Datei.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PngError(pub String);

impl std::fmt::Display for PngError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "PNG: {}", self.0)
    }
}

impl std::error::Error for PngError {}

/// Bild als RGBA ohne Vormultiplikation (8 Bit je Kanal).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RgbaImage {
    /// Breite.
    pub width: u32,
    /// Höhe.
    pub height: u32,
    /// RGBA-Daten, Zeilen von oben.
    pub data: Vec<u8>,
}

impl Surface {
    /// Kodiert den Puffer als PNG (RGBA, 8 Bit, ohne Vormultiplikation).
    pub fn to_png(&self) -> Result<Vec<u8>, PngError> {
        encode_png(self.width(), self.height(), &self.to_rgba())
    }
}

/// Kodiert RGBA-Daten als PNG.
pub fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, PngError> {
    if u64::from(width) * u64::from(height) * 4 != rgba.len() as u64 {
        return Err(PngError("Datenlänge passt nicht zur Größe".into()));
    }
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, width, height);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().map_err(|e| PngError(e.to_string()))?;
        w.write_image_data(rgba)
            .map_err(|e| PngError(e.to_string()))?;
        w.finish().map_err(|e| PngError(e.to_string()))?;
    }
    Ok(out)
}

/// Liest eine PNG-Datei als RGBA (8 Bit; Graustufen, Palette und 16 Bit werden umgewandelt).
pub fn decode_png(data: &[u8]) -> Result<RgbaImage, PngError> {
    let err = |e: png::DecodingError| PngError(e.to_string());
    let mut dec = png::Decoder::new(std::io::Cursor::new(data));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    // H2: Grenze vor dem Anfordern des Ausgabepuffers (Fläche) und für alle Puffer des Dekoders
    dec.set_limits(png::Limits { bytes: 1 << 29 });
    let mut reader = dec.read_info().map_err(err)?;
    let (w, h) = {
        let i = reader.info();
        (i.width, i.height)
    };
    if !decode_size_ok(w, h) {
        return Err(PngError(format!("Bild zu groß ({w}×{h})")));
    }
    let mut buf = vec![0; reader.output_buffer_size()];
    let frame = reader.next_frame(&mut buf).map_err(err)?;
    let buf = &buf[..frame.buffer_size()];
    let n = w as usize * h as usize;
    let mut rgba = Vec::with_capacity(n * 4);
    match frame.color_type {
        png::ColorType::Rgba => rgba.extend_from_slice(buf),
        png::ColorType::Rgb => {
            for p in buf.as_chunks::<3>().0 {
                rgba.extend_from_slice(&[p[0], p[1], p[2], 255]);
            }
        }
        png::ColorType::Grayscale => {
            for &g in buf {
                rgba.extend_from_slice(&[g, g, g, 255]);
            }
        }
        png::ColorType::GrayscaleAlpha => {
            for p in buf.as_chunks::<2>().0 {
                rgba.extend_from_slice(&[p[0], p[0], p[0], p[1]]);
            }
        }
        png::ColorType::Indexed => {
            return Err(PngError("Palette nicht umgewandelt".into()));
        }
    }
    if rgba.len() != n * 4 {
        return Err(PngError("unerwartete Datenlänge".into()));
    }
    Ok(RgbaImage {
        width: w,
        height: h,
        data: rgba,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn crc32(data: &[u8]) -> u32 {
        let mut c = 0xFFFF_FFFFu32;
        for &b in data {
            c ^= u32::from(b);
            for _ in 0..8 {
                c = if c & 1 != 0 {
                    0xEDB8_8320 ^ (c >> 1)
                } else {
                    c >> 1
                };
            }
        }
        !c
    }

    /// PNG aus einem kleinen Bild mit geänderter Größenangabe im Kopf (CRC neu berechnet).
    fn with_size(w: u32, h: u32) -> Vec<u8> {
        let mut b = encode_png(2, 2, &[7; 16]).unwrap();
        // Signatur 8, Länge 4, „IHDR“ 4, dann Breite/Höhe
        b[16..20].copy_from_slice(&w.to_be_bytes());
        b[20..24].copy_from_slice(&h.to_be_bytes());
        let crc = crc32(&b[12..29]);
        b[29..33].copy_from_slice(&crc.to_be_bytes());
        b
    }

    /// H2: Kopf mit 16384×16384 (1 GiB RGBA) wird abgelehnt, bevor Speicher angefordert wird.
    #[test]
    fn oversized_png_is_rejected() {
        assert!(decode_png(&with_size(2, 2)).is_ok());
        let e = decode_png(&with_size(16_384, 16_384)).unwrap_err();
        assert!(e.0.contains("zu groß"), "{}", e.0);
        assert!(decode_png(&with_size(u32::MAX >> 1, 3)).is_err());
        assert!(crate::decode_size_ok(8192, 8192) && !crate::decode_size_ok(8193, 8192));
    }
}
