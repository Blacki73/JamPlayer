//! Bildressourcen: `ACLIMG32` (ACS4/ACS5), `ASEIMG32` (ACS3 B), `MySknImg` (ACS3 A), BMP-Vorschau.
//!
//! Grundlage: `docs/spec/skin-image-formats.md`. Alle Formate werden in das gemeinsame Modell
//! [`SkinImage`] gelesen: Pixel BGRA mit vormultipliziertem Alpha, Zeilen von oben nach unten.

mod aclimg;
mod bmp;
mod legacy;

pub use aclimg::write_aclimg32;
pub use bmp::{decode_bmp, DecodedBmp};

use crate::error::{Error, Result, Warning};

/// Herkunftsformat eines Bildes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImageFormat {
    /// `ACLIMG32` (Chunkformat)
    Aclimg32,
    /// `ASEIMG32` (fester Kopf + Bildtabelle)
    Aseimg32,
    /// `MySknImg` (fester Kopf)
    MySknImg,
}

/// Anordnung der Einzelbilder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Orientation {
    /// 0 = nebeneinander.
    #[default]
    Horizontal,
    /// 1 = untereinander.
    Vertical,
    /// Anderer, nicht spezifizierter Wert; für Rechtecke wie [`Orientation::Horizontal`] behandelt.
    Other(u8),
}

impl Orientation {
    /// Aus dem Rohbyte.
    pub fn from_byte(b: u8) -> Self {
        match b {
            0 => Orientation::Horizontal,
            1 => Orientation::Vertical,
            o => Orientation::Other(o),
        }
    }

    /// Rohbyte.
    pub fn to_byte(self) -> u8 {
        match self {
            Orientation::Horizontal => 0,
            Orientation::Vertical => 1,
            Orientation::Other(o) => o,
        }
    }
}

/// Ränder A (9-Slice), in Pixeln bezogen auf ein Einzelbild.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Margins {
    /// links
    pub left: u32,
    /// oben
    pub top: u32,
    /// rechts
    pub right: u32,
    /// unten
    pub bottom: u32,
}

impl Margins {
    /// Alle Ränder 0 (Einzelbild wird als Ganzes gezeichnet).
    pub fn is_zero(&self) -> bool {
        *self == Margins::default()
    }
}

/// Achsenparalleles Rechteck in Pixeln.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Rect {
    /// linke Kante
    pub x: u32,
    /// obere Kante
    pub y: u32,
    /// Breite
    pub width: u32,
    /// Höhe
    pub height: u32,
}

/// Anordnung (`layt`, bzw. Felder des festen Kopfs der alten Formate).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Layout {
    /// Ausrichtung der Einzelbilder.
    pub orientation: Orientation,
    /// Anzahl Einzelbilder n.
    pub frame_count: u32,
    /// Ränder A (links, oben, rechts, unten).
    pub margins: Margins,
    /// Ränder B (Bedeutung [UNBESTÄTIGT], vermutlich Innenabstand).
    pub margins_b: [i32; 4],
    /// Kennzeichen C (Bedeutung [UNBESTÄTIGT]).
    pub flag_c: u8,
    /// Rechteck D (Bedeutung [UNBESTÄTIGT]).
    pub rect_d: [i32; 4],
}

/// Pixeldaten (`bits`/`bitz` bzw. Pixel der alten Formate).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Pixels {
    /// Format: 2 = deckend (alle Alpha 255), 3 = mit Transparenz.
    pub format: u32,
    /// Breite in Pixeln.
    pub width: u32,
    /// Höhe in Pixeln.
    pub height: u32,
    /// BGRA, vormultipliziert, Zeilen von oben, ohne Auffüllung (Länge = Breite·Höhe·4).
    pub data: Vec<u8>,
    /// Beim Schreiben komprimieren (`bitz`) statt `bits`.
    pub compressed: bool,
}

impl Pixels {
    /// Pixelformat aus den Alphawerten bestimmen: 2, wenn alle Alpha 255, sonst 3.
    pub fn detect_format(data: &[u8]) -> u32 {
        if data.chunks_exact(4).all(|p| p[3] == 255) {
            2
        } else {
            3
        }
    }

    /// BGRA-Wert eines Pixels (`None` außerhalb).
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let i = (y as usize * self.width as usize + x as usize) * 4;
        let p = self.data.get(i..i + 4)?;
        Some([p[0], p[1], p[2], p[3]])
    }
}

/// Zeicheneinstellungen (`draw`; Bedeutung [UNBESTÄTIGT], Modus 1 = Strecken).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Draw {
    /// Modus (Füllart).
    pub mode: u32,
    /// Option.
    pub option: u8,
}

impl Default for Draw {
    fn default() -> Self {
        Draw { mode: 1, option: 0 }
    }
}

/// `fram`: ein Wert pro Einzelbild (Bedeutung [UNBESTÄTIGT]).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FrameValues {
    /// Feld A.
    pub a: u8,
    /// Feld B.
    pub b: u32,
    /// n Werte.
    pub values: Vec<u8>,
}

/// `ifam`: zwei 32-Bit-Werte pro Einzelbild (Codes oder ARGB-Farben, [UNBESTÄTIGT]).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FrameColors {
    /// Feld A.
    pub a: u8,
    /// Feld B.
    pub b: u32,
    /// n Paare (X, Y).
    pub entries: Vec<(u32, u32)>,
}

impl FrameColors {
    /// Deutung eines Werts: ≤ 4 als Code, sonst als ARGB-Farbe ([UNBESTÄTIGT]).
    pub fn is_code(value: u32) -> bool {
        value <= 4
    }
}

/// Unbekannter Chunk (wird beim Schreiben erhalten).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawChunk {
    /// Vier-Byte-Kennung.
    pub id: [u8; 4],
    /// Inhalt.
    pub data: Vec<u8>,
}

/// Felder der alten Formate ohne geklärte Bedeutung (Spec §5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct LegacyHeader {
    /// Byte 16.
    pub byte16: u8,
    /// Byte 17 (vermutlich wie `fram` A).
    pub byte17: u8,
    /// Byte 22.
    pub byte22: u8,
    /// Byte 23.
    pub byte23: u8,
    /// Byte 61.
    pub byte61: u8,
}

/// Gemeinsames Bildmodell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkinImage {
    /// Herkunftsformat.
    pub source: ImageFormat,
    /// Versionsfeld (in allen Proben 1).
    pub version: u32,
    /// Pixel; `None`, wenn das Bild keinen Pixelchunk hat.
    pub pixels: Option<Pixels>,
    /// Anordnung; `None`, wenn kein `layt` vorhanden ist (dann n = 1, keine Ränder).
    pub layout: Option<Layout>,
    /// `draw`
    pub draw: Option<Draw>,
    /// `fram`
    pub fram: Option<FrameValues>,
    /// `ifam`
    pub ifam: Option<FrameColors>,
    /// `XDPI`: Auflösung, für die das Bild gezeichnet wurde.
    pub xdpi: Option<u16>,
    /// Nur alte Formate: ungeklärte Kopfbytes.
    pub legacy: Option<LegacyHeader>,
    /// Unbekannte (oder doppelte) Chunks.
    pub extra_chunks: Vec<RawChunk>,
    /// Kennungen aller Chunks in Dateireihenfolge (für verlustfreies Neuschreiben); leer = Standardreihenfolge.
    pub chunk_order: Vec<[u8; 4]>,
}

impl SkinImage {
    /// Breite (0 ohne Pixel).
    pub fn width(&self) -> u32 {
        self.pixels.as_ref().map_or(0, |p| p.width)
    }

    /// Höhe (0 ohne Pixel).
    pub fn height(&self) -> u32 {
        self.pixels.as_ref().map_or(0, |p| p.height)
    }

    /// Anzahl Einzelbilder (mindestens 1).
    pub fn frame_count(&self) -> u32 {
        self.layout.map_or(1, |l| l.frame_count.max(1))
    }

    /// Ausrichtung der Einzelbilder.
    pub fn orientation(&self) -> Orientation {
        self.layout
            .map_or(Orientation::Horizontal, |l| l.orientation)
    }

    /// Ränder A.
    pub fn margins(&self) -> Margins {
        self.layout.map_or(Margins::default(), |l| l.margins)
    }

    /// Rechteck des Einzelbilds `k` (0-basiert), `None` für k ≥ n.
    ///
    /// Einzelbildgröße = ⌊Größe/n⌋; Restpixel am Ende bleiben ungenutzt (Spec §2).
    pub fn frame_rect(&self, k: u32) -> Option<Rect> {
        frame_rect(
            self.width(),
            self.height(),
            self.frame_count(),
            self.orientation(),
            k,
        )
    }

    /// Die 9 Teilrechtecke des Einzelbilds `k` nach den Rändern A ([`nine_slice`]).
    pub fn frame_slices(&self, k: u32) -> Option<[Rect; 9]> {
        Some(nine_slice(self.frame_rect(k)?, self.margins()))
    }

    /// Umwandlung in ein ACLIMG32-Modell (Spec §6).
    ///
    /// Pixel unverändert (Format aus den Alphawerten neu bestimmt), `layt` aus den Kopfdaten
    /// (Ränder B = 0 bei alten Formaten), `fram` übernommen bzw. aus Byte 17 und Werten 0
    /// (MySknImg), `XDPI` = 96 und `draw` = (1, 0), falls nicht vorhanden.
    pub fn to_aclimg32(&self) -> SkinImage {
        let pixels = self.pixels.as_ref().map(|p| Pixels {
            format: Pixels::detect_format(&p.data),
            width: p.width,
            height: p.height,
            data: p.data.clone(),
            compressed: false,
        });
        let layout = Some(self.layout.unwrap_or(Layout {
            frame_count: 1,
            ..Layout::default()
        }));
        // Die alten Formate liefern `fram` bereits beim Lesen (Spec §6).
        SkinImage {
            source: ImageFormat::Aclimg32,
            version: 1,
            pixels,
            layout,
            draw: Some(self.draw.unwrap_or_default()),
            fram: self.fram.clone(),
            ifam: self.ifam.clone(),
            xdpi: Some(self.xdpi.unwrap_or(96)),
            legacy: None,
            extra_chunks: if self.source == ImageFormat::Aclimg32 {
                self.extra_chunks.clone()
            } else {
                Vec::new()
            },
            chunk_order: if self.source == ImageFormat::Aclimg32 {
                self.chunk_order.clone()
            } else {
                Vec::new()
            },
        }
    }
}

/// Rechteck des Einzelbilds `k` in einem Bild `width`×`height` mit `n` Einzelbildern.
pub fn frame_rect(
    width: u32,
    height: u32,
    n: u32,
    orientation: Orientation,
    k: u32,
) -> Option<Rect> {
    let n = n.max(1);
    if k >= n {
        return None;
    }
    Some(match orientation {
        Orientation::Vertical => {
            let h = height / n;
            Rect {
                x: 0,
                y: k * h,
                width,
                height: h,
            }
        }
        Orientation::Horizontal | Orientation::Other(_) => {
            let w = width / n;
            Rect {
                x: k * w,
                y: 0,
                width: w,
                height,
            }
        }
    })
}

/// Teilt `r` nach Rändern in 9 Felder, Reihenfolge zeilenweise:
/// oben-links, oben, oben-rechts, links, Mitte, rechts, unten-links, unten, unten-rechts.
///
/// Ränder, die zusammen größer als das Rechteck sind, werden begrenzt (links/oben haben Vorrang);
/// Felder können dadurch die Breite oder Höhe 0 haben.
pub fn nine_slice(r: Rect, m: Margins) -> [Rect; 9] {
    let l = m.left.min(r.width);
    let rr = m.right.min(r.width - l);
    let t = m.top.min(r.height);
    let b = m.bottom.min(r.height - t);
    let cw = r.width - l - rr;
    let ch = r.height - t - b;
    let xs = [(r.x, l), (r.x + l, cw), (r.x + l + cw, rr)];
    let ys = [(r.y, t), (r.y + t, ch), (r.y + t + ch, b)];
    let mut out = [Rect::default(); 9];
    for (row, &(y, h)) in ys.iter().enumerate() {
        for (col, &(x, w)) in xs.iter().enumerate() {
            out[row * 3 + col] = Rect {
                x,
                y,
                width: w,
                height: h,
            };
        }
    }
    out
}

/// Liest ein Bild in einem der drei Formate (anhand der Signatur); Warnungen werden verworfen.
/// Siehe [`read_image_with_warnings`].
pub fn read_image(data: &[u8]) -> Result<SkinImage> {
    read_image_with_warnings(data).map(|(img, _)| img)
}

/// Liest ein Bild und liefert zusätzlich Warnungen (Spec §5, v1.1): überzählige Bytes bei
/// ASEIMG32/MySknImg, Ausrichtung ∉ {0, 1} (behandelt wie „nebeneinander“), n = 0 (behandelt
/// wie n = 1).
pub fn read_image_with_warnings(data: &[u8]) -> Result<(SkinImage, Vec<Warning>)> {
    let mut warnings = Vec::new();
    let img = if data.starts_with(b"ACLIMG32") {
        aclimg::read(data)?
    } else if data.starts_with(b"ASEIMG32") {
        legacy::read(data, ImageFormat::Aseimg32, &mut warnings)?
    } else if data.starts_with(b"MySknImg") {
        legacy::read(data, ImageFormat::MySknImg, &mut warnings)?
    } else {
        return Err(Error::Unsupported("unbekanntes Bildformat".into()));
    };
    if let Some(l) = img.layout {
        if let Orientation::Other(o) = l.orientation {
            warnings.push(Warning::new(
                None,
                format!("Ausrichtung {o} unbekannt, behandelt wie „nebeneinander“"),
            ));
        }
        if l.frame_count == 0 {
            warnings.push(Warning::new(
                None,
                "Anzahl Einzelbilder n = 0, behandelt wie n = 1",
            ));
        }
    }
    Ok((img, warnings))
}

/// Pixelbytes für Breite×Höhe (Fehler bei Überlauf).
pub(crate) fn pixel_bytes(width: u32, height: u32, context: &str) -> Result<usize> {
    (width as u64)
        .checked_mul(height as u64)
        .and_then(|p| p.checked_mul(4))
        .and_then(|p| usize::try_from(p).ok())
        .ok_or_else(|| {
            Error::invalid(
                context,
                format!("Bildgröße {width}×{height} zu groß (Überlauf)"),
            )
        })
}
