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

/// Ränder B = „Content Offsets“ (Innenabstand für automatische Größe), mit Vorzeichen
/// (Spec §4.2, v1.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct ContentOffsets {
    /// links
    pub left: i32,
    /// oben
    pub top: i32,
    /// rechts
    pub right: i32,
    /// unten
    pub bottom: i32,
}

/// C = Kachelrichtung der „Tile Areas“ (Spec §4.2, v1.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TileDirection {
    /// 0 = horizontal.
    #[default]
    Horizontal,
    /// 1 = vertikal.
    Vertical,
    /// Anderer Wert (roh erhalten).
    Other(u8),
}

impl TileDirection {
    /// Aus dem Rohbyte.
    pub fn from_byte(b: u8) -> Self {
        match b {
            0 => TileDirection::Horizontal,
            1 => TileDirection::Vertical,
            o => TileDirection::Other(o),
        }
    }

    /// Rohbyte.
    pub fn to_byte(self) -> u8 {
        match self {
            TileDirection::Horizontal => 0,
            TileDirection::Vertical => 1,
            TileDirection::Other(o) => o,
        }
    }
}

/// Ein Bereich der „Tile Areas“: Position und Länge in Pixeln entlang der Kachelrichtung.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct TileArea {
    /// Position.
    pub position: i32,
    /// Länge.
    pub length: i32,
}

/// Anordnung (`layt`, bzw. Felder des festen Kopfs der alten Formate); Spec §4.2, v1.3.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Layout {
    /// Ausrichtung der Einzelbilder.
    pub orientation: Orientation,
    /// Anzahl Einzelbilder n.
    pub frame_count: u32,
    /// Ränder A = „Margins“ (links, oben, rechts, unten), 9-Slice-Grenzen.
    pub margins: Margins,
    /// Ränder B = „Content Offsets“ (links, oben, rechts, unten).
    pub content_offsets: ContentOffsets,
    /// C = Kachelrichtung der „Tile Areas“.
    pub tile_direction: TileDirection,
    /// D = zwei „Tile Areas“ (gelten nur, wenn [`DrawFlags::tile_areas`] gesetzt ist).
    pub tile_areas: [TileArea; 2],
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
        if data.as_chunks::<4>().0.iter().all(|p| p[3] == 255) {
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

/// Flags des `draw`-Chunks (Spec §4.3, v1.3). Unbekannte Bits bleiben erhalten.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct DrawFlags(pub u32);

impl DrawFlags {
    /// Bit 0 (Wert 1): fast immer gesetzt, Bedeutung [UNBESTÄTIGT].
    pub const BIT0: u32 = 1;
    /// Bit 1 (Wert 2): vom Editor gesetzt, sobald Margins eingetragen sind.
    pub const MARGINS: u32 = 2;
    /// Bit 2 (Wert 4): Size Mode „Tile Areas“.
    pub const TILE_AREAS: u32 = 4;

    /// Bit 0 gesetzt.
    pub fn bit0(self) -> bool {
        self.0 & Self::BIT0 != 0
    }

    /// Bit 1 gesetzt (Margins eingetragen). Ein Leser wertet die Margins **unabhängig** davon
    /// aus (Spec §4.3).
    pub fn margins_flag(self) -> bool {
        self.0 & Self::MARGINS != 0
    }

    /// Bit 2 gesetzt: es gelten die „Tile Areas“ (`layt` C/D), sonst die Margins.
    pub fn tile_areas(self) -> bool {
        self.0 & Self::TILE_AREAS != 0
    }
}

/// Streckmodus = Editor „Stretch Mode“ (Spec §4.3, v1.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum StretchMode {
    /// 0 = strecken.
    #[default]
    Stretch,
    /// 1 = kacheln.
    Tile,
    /// 2 = mittig, ohne Skalierung.
    Center,
    /// Anderer Wert (roh erhalten).
    Other(u8),
}

impl StretchMode {
    /// Aus dem Rohbyte.
    pub fn from_byte(b: u8) -> Self {
        match b {
            0 => StretchMode::Stretch,
            1 => StretchMode::Tile,
            2 => StretchMode::Center,
            o => StretchMode::Other(o),
        }
    }

    /// Rohbyte.
    pub fn to_byte(self) -> u8 {
        match self {
            StretchMode::Stretch => 0,
            StretchMode::Tile => 1,
            StretchMode::Center => 2,
            StretchMode::Other(o) => o,
        }
    }
}

/// Zeicheneinstellungen (`draw`: `u32 Flags; u8 Streckmodus`, Spec §4.3, v1.3).
///
/// Beim Neuschreiben eines gelesenen Bildes bleiben die Werte unverändert; die Schreiberregel
/// gilt nur für neu erzeugte Bilder ([`Draw::for_new_image`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Draw {
    /// Flags.
    pub flags: DrawFlags,
    /// Streckmodus.
    pub stretch: StretchMode,
}

impl Draw {
    /// Schreiberregel für neu erzeugte Bilder (Spec §4.3): Bit 0 setzen, Bit 1 bei Margins ≠ 0,
    /// Bit 2 bei „Tile Areas“; Streckmodus wie angegeben.
    ///
    /// Nur für neu erzeugte Bilder (Skin-Editor, Phase 9); bei Umwandlungen wird es nicht
    /// verwendet (`skin-migration.md` §7d, Rückfrage 29).
    pub fn for_new_image(margins: Margins, tile_areas: bool, stretch: StretchMode) -> Self {
        let mut f = DrawFlags::BIT0;
        if !margins.is_zero() {
            f |= DrawFlags::MARGINS;
        }
        if tile_areas {
            f |= DrawFlags::TILE_AREAS;
        }
        Draw {
            flags: DrawFlags(f),
            stretch,
        }
    }
}

impl Default for Draw {
    /// Flags 1 (Bit 0), Streckmodus „Stretch“.
    fn default() -> Self {
        Draw {
            flags: DrawFlags(DrawFlags::BIT0),
            stretch: StretchMode::Stretch,
        }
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

/// `ifam`: `u8 A, u32 n, n × (u32 X, u32 Y)` (`skin-migration.md` §5). Pro Einzelbild ein Code
/// (0 = durchsichtig/leer, 1 = teilweise durchsichtig, 2 = deckend) oder bei einfarbigen
/// Einzelbildern die Farbe als ARGB. Nur Hinweis; wird beim Neuschreiben bytegleich erhalten.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FrameColors {
    /// Feld A.
    pub a: u8,
    /// Feld n (Anzahl Einzelbilder, wie gespeichert).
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

/// Felder der alten Formate, deren Bedeutung (noch) nicht ganz geklärt ist (Spec §5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct LegacyHeader {
    /// Byte 16.
    pub byte16: u8,
    /// Byte 17 (vermutlich wie `fram` A).
    pub byte17: u8,
    /// Byte 22: bei 1 gibt Byte 23 die Anzahl der Zustandsbilder an (`skin-migration.md` §4.3);
    /// weitere Werte (0, 2) ohne geklärte Bedeutung.
    pub state_frames_flag: u8,
    /// Byte 23: Anzahl der Zustandsbilder, wenn Byte 22 = 1; danach folgen weitere Einzelbilder
    /// (vermutlich Blinkbilder, [UNBESTÄTIGT]).
    pub state_frames: u8,
    /// Byte 44: Streckmodus (Spec §5, v1.4). ASEIMG32 wie `draw` Byte 4; MySknImg mit anderer
    /// Abbildung (§6, nur Stufe 1, [UNBESTÄTIGT]).
    pub stretch_mode: StretchMode,
    /// Byte 61.
    pub byte61: u8,
}

impl LegacyHeader {
    /// Anzahl der Zustandsbilder m: Byte 23, wenn Byte 22 = 1, sonst n (`skin-migration.md` §4.3).
    pub fn state_image_count(&self, frame_count: u32) -> u32 {
        if self.state_frames_flag == 1 {
            u32::from(self.state_frames)
        } else {
            frame_count
        }
    }

    /// `FramesPerState` für Button/Switch nach `skin-migration.md` §4.3: 3, wenn m > 3,
    /// m durch 3 und nicht durch 4 teilbar ist, sonst 4 ([UNBESTÄTIGT als allgemeine Regel]).
    pub fn frames_per_state(&self, frame_count: u32) -> u32 {
        let m = self.state_image_count(frame_count);
        if m > 3 && m.is_multiple_of(3) && !m.is_multiple_of(4) {
            3
        } else {
            4
        }
    }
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

    /// Flags des `draw`-Chunks (Standard ohne `draw`: nur Bit 0).
    pub fn draw_flags(&self) -> DrawFlags {
        self.draw.unwrap_or_default().flags
    }

    /// `true`, wenn die „Tile Areas“ (`layt` C/D) statt der Margins gelten: `draw` Bit 2, oder
    /// (Spec §4.2 v1.6) ohne Bit 2, wenn alle Ränder A 0 sind und ein Bereich in D eine
    /// Länge > 0 hat.
    pub fn uses_tile_areas(&self) -> bool {
        if self.draw_flags().tile_areas() {
            return true;
        }
        self.layout
            .is_some_and(|l| l.margins.is_zero() && l.tile_areas.iter().any(|a| a.length > 0))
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

    /// Antwort 569 (`skin-migration.md` §5, `skin-image-formats.md` §4.5 v1.12): `ifam`, wie
    /// die Umwandlung der Referenz es schreibt – je Einzelbild X = Y = Farbe (ARGB ohne
    /// Vormultiplikation), wenn alle Pixel gleich sind, sonst X = Y = Code für die Deckkraft
    /// (0 = ganz durchsichtig, 1 = teilweise, 2 = deckend) [Code bei nicht einfarbigen
    /// Einzelbildern UNBESTÄTIGT]. Ohne Pixel: (0, 0).
    pub fn reference_ifam(&self) -> FrameColors {
        let n = self.frame_count().max(1);
        let entries = (0..n)
            .map(|k| {
                let (Some(px), Some(r)) = (self.pixels.as_ref(), self.frame_rect(k)) else {
                    return (0, 0);
                };
                let mut first = None;
                let mut uniform = true;
                let (mut any_clear, mut any_opaque, mut any_partial) = (false, false, false);
                for y in r.y..r.y + r.height {
                    for x in r.x..r.x + r.width {
                        let Some(p) = px.pixel(x, y) else { continue };
                        match first {
                            None => first = Some(p),
                            Some(f) if f != p => uniform = false,
                            _ => {}
                        }
                        match p[3] {
                            0 => any_clear = true,
                            255 => any_opaque = true,
                            _ => any_partial = true,
                        }
                    }
                }
                match first {
                    Some([b, g, r, a]) if uniform => {
                        let un = |c: u8| {
                            if a == 0 {
                                0
                            } else {
                                ((u32::from(c) * 255 + u32::from(a) / 2) / u32::from(a)).min(255)
                            }
                        };
                        let argb = (u32::from(a) << 24) | (un(r) << 16) | (un(g) << 8) | un(b);
                        (argb, argb)
                    }
                    _ => {
                        let code = if any_partial || (any_clear && any_opaque) {
                            1
                        } else if any_opaque {
                            2
                        } else {
                            0
                        };
                        (code, code)
                    }
                }
            })
            .collect();
        FrameColors {
            a: 0,
            b: n,
            entries,
        }
    }

    /// Die 9 Teilrechtecke des Einzelbilds `k` nach den Rändern A ([`nine_slice`]).
    pub fn frame_slices(&self, k: u32) -> Option<[Rect; 9]> {
        Some(nine_slice(self.frame_rect(k)?, self.margins()))
    }

    /// Umwandlung in ein ACLIMG32-Modell (Spec §6).
    ///
    /// Pixel unverändert (Format aus den Alphawerten neu bestimmt), `layt` aus den Kopfdaten
    /// (Content Offsets = 0 bei alten Formaten), `fram` übernommen bzw. aus Byte 17 und Werten 0
    /// (MySknImg), `XDPI` = 96, falls nicht vorhanden. `draw` nach Spec §6 v1.4: ASEIMG32 →
    /// (Flags 1, Streckmodus = Byte 44), Kachelrichtung C = 0; ein vorhandenes `draw` bleibt
    /// unverändert.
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
            draw: Some(self.converted_draw()),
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

    /// `draw` für die Umwandlung (Spec §6, v1.4): ein vorhandenes `draw` bleibt; ASEIMG32 →
    /// (Flags 1, Streckmodus = Byte 44); MySknImg (nur Stufe 1, informativ) → Byte 44 = 2 ergibt
    /// (1, 1), sonst (1, 0); ACLIMG32 ohne `draw` → (1, 0).
    fn converted_draw(&self) -> Draw {
        if let Some(d) = self.draw {
            return d;
        }
        let flags = DrawFlags(DrawFlags::BIT0);
        match (self.source, self.legacy) {
            (ImageFormat::Aseimg32, Some(h)) => Draw {
                flags,
                stretch: h.stretch_mode,
            },
            (ImageFormat::MySknImg, Some(h)) => Draw {
                flags,
                stretch: if h.stretch_mode.to_byte() == 2 {
                    StretchMode::Tile
                } else {
                    StretchMode::Stretch
                },
            },
            // Bei Umwandlungen nie die Schreiberregel (Rückfrage 29): (1, Stretch).
            _ => Draw::default(),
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

/// Nur die Kopfdaten eines Bildes (H5b): bei ACLIMG32 ohne Entpacken der Pixel (`pixels.data`
/// ist dann leer; Breite, Höhe, Einzelbilder, Ränder usw. sind gesetzt). ASEIMG32/MySknImg
/// werden voll gelesen (unkomprimiert, billig). Fehler in den Pixeldaten selbst (zlib) meldet
/// erst [`read_image`].
pub fn read_image_header(data: &[u8]) -> Result<SkinImage> {
    if data.starts_with(b"ACLIMG32") {
        aclimg::read_with(data, false)
    } else {
        read_image(data)
    }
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

/// H2: größte Fläche eines Skin-Bildes (Pixel, 64 Mpx = 256 MiB BGRA). Größere Angaben
/// sind Fehler, bevor entpackt oder Speicher angefordert wird.
pub const MAX_IMAGE_PIXELS: u64 = 1 << 26;

/// Pixelbytes für Breite×Höhe (Fehler bei Überlauf und über [`MAX_IMAGE_PIXELS`]).
pub(crate) fn pixel_bytes(width: u32, height: u32, context: &str) -> Result<usize> {
    (width as u64)
        .checked_mul(height as u64)
        .filter(|&p| p <= MAX_IMAGE_PIXELS)
        .and_then(|p| p.checked_mul(4))
        .and_then(|p| usize::try_from(p).ok())
        .ok_or_else(|| Error::invalid(context, format!("Bildgröße {width}×{height} zu groß")))
}
