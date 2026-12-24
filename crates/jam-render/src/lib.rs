//! 2D-Rendering ohne Fenster: PARGB-Bildpuffer, „source over“, Bilder in Rechtecke zeichnen
//! (Strecken, Kacheln, Zentrieren, 9-Slice, Tile Areas), Beschneiden, Einfärben (`ColorMode`),
//! PNG lesen und schreiben.
//!
//! Grundlage: `docs/spec/skin-layout.md` §4 und `docs/spec/skin-image-formats.md` §3/§4.
//! Mit dem Feature `window`: Fensterschicht ([`window`], winit + softbuffer, Testversion T1).
//! Eingabe folgt in T3 (docs/PLAN.md, Meilenstein Testversion).
//!
//! Pixel sind BGRA, vormultipliziert (PARGB), Zeilen von oben, ohne Auffüllung – dieselbe
//! Anordnung wie die Bildressourcen der Skins.
// Kein unsafe-Code außer dem einen begründeten Aufruf in `wl_parent` (V6, Rückfrage 217).
#![deny(unsafe_code)]
#![warn(missing_docs)]

mod compare;
pub mod dock;
mod draw;
#[cfg(feature = "window")]
pub mod icon;
mod png_io;
pub mod scale;
mod tint;
#[cfg(feature = "window")]
pub mod window;
#[cfg(feature = "window")]
mod wl_parent;

pub use compare::{compare, CompareResult};
pub use draw::{FillMode, ImageView, TileAreas};
pub use png_io::{decode_png, encode_png, PngError, RgbaImage};
pub use scale::{fit_rect, resample, ScaledImage};
pub use tint::{hsl_to_rgb, rgb_to_hsl, tint_pixels, TintMode};

/// Name dieses Crates, für Diagnosezwecke.
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

/// Achsenparalleles Rechteck in ganzen Pixeln (Breite/Höhe ≥ 0 bei gültigen Rechtecken).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Rect {
    /// linke Kante
    pub x: i32,
    /// obere Kante
    pub y: i32,
    /// Breite
    pub w: i32,
    /// Höhe
    pub h: i32,
}

impl Rect {
    /// Neues Rechteck.
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Rect { x, y, w, h }
    }

    /// Rechte Kante (exklusiv).
    pub fn right(&self) -> i32 {
        self.x.saturating_add(self.w)
    }

    /// Untere Kante (exklusiv).
    pub fn bottom(&self) -> i32 {
        self.y.saturating_add(self.h)
    }

    /// Leer (Breite oder Höhe ≤ 0)?
    pub fn is_empty(&self) -> bool {
        self.w <= 0 || self.h <= 0
    }

    /// Schnittmenge (leer, wenn disjunkt).
    pub fn intersect(&self, o: &Rect) -> Rect {
        let x = self.x.max(o.x);
        let y = self.y.max(o.y);
        let r = self.right().min(o.right());
        let b = self.bottom().min(o.bottom());
        Rect::new(x, y, (r - x).max(0), (b - y).max(0))
    }

    /// Enthält den Punkt?
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.right() && y < self.bottom()
    }
}

/// Vormultiplizierte Farbe (B, G, R, A).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Pargb(pub [u8; 4]);

impl Pargb {
    /// Aus nicht vormultipliziertem ARGB `0xAARRGGBB`.
    pub fn from_argb(argb: u32) -> Self {
        let a = (argb >> 24) as u8;
        let r = (argb >> 16) as u8;
        let g = (argb >> 8) as u8;
        let b = argb as u8;
        Pargb([premul(b, a), premul(g, a), premul(r, a), a])
    }
}

/// `c · a / 255`, gerundet.
pub fn premul(c: u8, a: u8) -> u8 {
    div255(u32::from(c) * u32::from(a))
}

/// Ganzzahlige Division durch 255 mit Rundung (für Werte bis 255·255).
fn div255(v: u32) -> u8 {
    ((v + 128 + ((v + 128) >> 8)) >> 8) as u8
}

/// „source over“ für einen Pixel (PARGB): `ziel = quelle + ziel · (255 − quelle.a) / 255`.
pub fn blend_over(dst: [u8; 4], src: [u8; 4]) -> [u8; 4] {
    let inv = 255 - u32::from(src[3]);
    if inv == 0 {
        return src;
    }
    let mut out = [0u8; 4];
    for i in 0..4 {
        out[i] = src[i].saturating_add(div255(u32::from(dst[i]) * inv));
    }
    out
}

/// Bildpuffer (BGRA, vormultipliziert).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Surface {
    width: u32,
    height: u32,
    data: Vec<u8>,
}

/// Größte erlaubte Fläche eines Bildpuffers (Pixel), Schutz vor übergroßen Anforderungen.
pub const MAX_PIXELS: u64 = 1 << 28;

/// H2: größte Fläche eines Bildes aus einer Datei (PNG, JPEG: Cover, Logos, Skin-Ressourcen):
/// 64 Mpx (z. B. 8192×8192, 256 MiB RGBA). Größere Angaben im Kopf werden abgelehnt, bevor
/// Speicher angefordert wird (ein kleines PNG/JPEG kann sonst Gigabytes verlangen).
pub const MAX_DECODE_PIXELS: u64 = 1 << 26;

/// Ist ein Bild `width`×`height` aus einer Datei zulässig ([`MAX_DECODE_PIXELS`])?
pub fn decode_size_ok(width: u32, height: u32) -> bool {
    u64::from(width) * u64::from(height) <= MAX_DECODE_PIXELS
}

impl Surface {
    /// Neuer, ganz durchsichtiger Puffer. `None`, wenn größer als [`MAX_PIXELS`].
    pub fn new(width: u32, height: u32) -> Option<Self> {
        let n = u64::from(width) * u64::from(height);
        if n > MAX_PIXELS {
            return None;
        }
        Some(Surface {
            width,
            height,
            data: vec![0; usize::try_from(n * 4).ok()?],
        })
    }

    /// Aus vorhandenen Daten (Länge muss Breite·Höhe·4 sein).
    pub fn from_data(width: u32, height: u32, data: Vec<u8>) -> Option<Self> {
        let n = u64::from(width) * u64::from(height) * 4;
        (n == data.len() as u64 && n / 4 <= MAX_PIXELS).then_some(Surface {
            width,
            height,
            data,
        })
    }

    /// Breite.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Höhe.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Rohdaten (BGRA, vormultipliziert).
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// Ganzer Puffer als Rechteck.
    pub fn bounds(&self) -> Rect {
        Rect::new(0, 0, self.width as i32, self.height as i32)
    }

    /// Pixel (BGRA, vormultipliziert); `None` außerhalb.
    pub fn pixel(&self, x: i32, y: i32) -> Option<[u8; 4]> {
        if !self.bounds().contains(x, y) {
            return None;
        }
        let i = (y as usize * self.width as usize + x as usize) * 4;
        let p = &self.data[i..i + 4];
        Some([p[0], p[1], p[2], p[3]])
    }

    /// Setzt einen Pixel ohne Mischung (außerhalb: nichts).
    pub fn set_pixel(&mut self, x: i32, y: i32, px: [u8; 4]) {
        if self.bounds().contains(x, y) {
            let i = (y as usize * self.width as usize + x as usize) * 4;
            self.data[i..i + 4].copy_from_slice(&px);
        }
    }

    /// Mischt einen Pixel „source over“, nur innerhalb von `clip` und des Puffers.
    pub fn blend_pixel(&mut self, x: i32, y: i32, src: [u8; 4], clip: &Rect) {
        if src[3] == 0 && src == [0; 4] {
            return;
        }
        if !clip.contains(x, y) || !self.bounds().contains(x, y) {
            return;
        }
        let i = (y as usize * self.width as usize + x as usize) * 4;
        let d = [
            self.data[i],
            self.data[i + 1],
            self.data[i + 2],
            self.data[i + 3],
        ];
        self.data[i..i + 4].copy_from_slice(&blend_over(d, src));
    }

    /// Füllt ein Rechteck mit einer Farbe („source over“), beschnitten auf `clip`.
    pub fn fill_rect(&mut self, rect: Rect, color: Pargb, clip: &Rect) {
        let r = rect.intersect(clip).intersect(&self.bounds());
        for y in r.y..r.bottom() {
            for x in r.x..r.right() {
                self.blend_pixel(x, y, color.0, clip);
            }
        }
    }

    /// Mit einer Farbe überschreiben (ohne Mischung).
    pub fn clear(&mut self, color: Pargb) {
        for p in self.data.as_chunks_mut::<4>().0 {
            p.copy_from_slice(&color.0);
        }
    }

    /// Rahmen für die Fensterschicht: je Pixel `0xAARRGGBB`, vormultipliziert, Zeilen von oben.
    /// Das ist das Format von softbuffer (untere 24 Bit RGB); das obere Byte ist Alpha für
    /// ARGB-Visuals (X11, Tiefe 32), die vormultiplizierte Werte erwarten. Pixelgleich zu
    /// [`Surface::data`], nur anders angeordnet.
    pub fn to_frame(&self) -> Vec<u32> {
        self.data
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| u32::from_le_bytes([p[0], p[1], p[2], p[3]]))
            .collect()
    }

    /// Daten als RGBA ohne Vormultiplikation (für PNG).
    pub fn to_rgba(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.data.len());
        for p in self.data.as_chunks::<4>().0 {
            let a = p[3];
            let un = |c: u8| -> u8 {
                if a == 0 {
                    0
                } else {
                    ((u32::from(c) * 255 + u32::from(a) / 2) / u32::from(a)).min(255) as u8
                }
            };
            out.extend_from_slice(&[un(p[2]), un(p[1]), un(p[0]), a]);
        }
        out
    }

    /// Aus RGBA ohne Vormultiplikation.
    pub fn from_rgba(width: u32, height: u32, rgba: &[u8]) -> Option<Self> {
        let mut data = Vec::with_capacity(rgba.len());
        for p in rgba.as_chunks::<4>().0 {
            let a = p[3];
            data.extend_from_slice(&[premul(p[2], a), premul(p[1], a), premul(p[0], a), a]);
        }
        Surface::from_data(width, height, data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_name_is_set() {
        assert_eq!(super::CRATE_NAME, "jam-render");
    }

    #[test]
    fn div255_exact() {
        for v in 0..=(255u32 * 255) {
            let want = ((v as f64) / 255.0).round() as u32;
            assert_eq!(u32::from(div255(v)), want, "{v}");
        }
    }
}
