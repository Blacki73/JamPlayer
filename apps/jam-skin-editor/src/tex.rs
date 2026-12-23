//! Textur-Editor (Z4): Einstellungen einer Bildressource (ACLIMG32, `skin-image-formats.md`
//! §2–§4) lesen und als Änderungen des Verlaufs schreiben, DPI-Varianten über Bildsätze
//! (`skin-binary-xml.md` §6), Vorschau mit der Zeichenroutine der Engine.
//!
//! Alles hier ist reine Rechnung auf dem Skin; das Fenster steht in `app/texedit.rs`.

use jam_render::{Rect, Surface};
use jam_skin_format::image::{
    read_image, write_aclimg32, ContentOffsets, Draw, DrawFlags, Margins, Orientation, SkinImage,
    StretchMode, TileArea, TileDirection,
};
use jam_skin_format::xml::{read_any, Element, ImageSet, ImageSetVariant, XmlEncoding};
use jam_skin_format::{Resource, ResourceKind, Skin};

use crate::edit::{self, Change};
use crate::i18n::{tr, trf};
use crate::res;

/// Auflösungen der Varianten (`skin-image-formats.md` §4.6).
pub const DPIS: [u32; 4] = [96, 120, 144, 192];

/// Größenmodus (`draw` Bit 2, §4.3/§4.7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SizeMode {
    Margins,
    TileAreas,
}

/// Einstellungen einer Textur, wie der Editor sie zeigt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TexSettings {
    pub width: u32,
    pub height: u32,
    pub frames: u32,
    pub orientation: Orientation,
    pub stretch: StretchMode,
    pub size_mode: SizeMode,
    pub margins: Margins,
    pub offsets: ContentOffsets,
    pub tile_direction: TileDirection,
    pub tile_areas: [TileArea; 2],
    pub xdpi: u16,
}

impl TexSettings {
    pub fn of(img: &SkinImage) -> TexSettings {
        let l = img.layout.unwrap_or_default();
        TexSettings {
            width: img.width(),
            height: img.height(),
            frames: img.frame_count(),
            orientation: img.orientation(),
            stretch: img.draw.unwrap_or_default().stretch,
            size_mode: if img.uses_tile_areas() {
                SizeMode::TileAreas
            } else {
                SizeMode::Margins
            },
            margins: l.margins,
            offsets: l.content_offsets,
            tile_direction: l.tile_direction,
            tile_areas: l.tile_areas,
            xdpi: img.xdpi.unwrap_or(96),
        }
    }

    /// Einstellungen eines neu angelegten Bilds (Schreibregel; Vorgabe im Inspektor).
    pub fn new_image() -> TexSettings {
        TexSettings {
            width: 0,
            height: 0,
            frames: 1,
            orientation: Orientation::Horizontal,
            stretch: StretchMode::Stretch,
            size_mode: SizeMode::Margins,
            margins: Margins::default(),
            offsets: ContentOffsets::default(),
            tile_direction: TileDirection::Horizontal,
            tile_areas: [TileArea::default(); 2],
            xdpi: 96,
        }
    }

    /// Größe eines Einzelbilds (§2: ⌊Größe/n⌋).
    pub fn frame_size(&self) -> (u32, u32) {
        let n = self.frames.max(1);
        match self.orientation {
            Orientation::Vertical => (self.width, self.height / n),
            _ => (self.width / n, self.height),
        }
    }
}

/// Eine einstellbare Größe der Textur (Zeile im Inspektor).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Frames,
    Orientation,
    Stretch,
    SizeMode,
    Margins,
    Offsets,
    TileDirection,
    TileAreas,
}

impl Field {
    pub const ALL: [Field; 8] = [
        Field::Frames,
        Field::Orientation,
        Field::Stretch,
        Field::SizeMode,
        Field::Margins,
        Field::Offsets,
        Field::TileDirection,
        Field::TileAreas,
    ];

    /// Name der Zeile (auch Schlüssel des Editors).
    pub fn name(self) -> &'static str {
        match self {
            Field::Frames => "Frames.Count",
            Field::Orientation => "Frames.Order",
            Field::Stretch => "StretchMode",
            Field::SizeMode => "SizeMode",
            Field::Margins => "Margins",
            Field::Offsets => "ContentOffsets",
            Field::TileDirection => "TileAreas.Direction",
            Field::TileAreas => "TileAreas.Areas",
        }
    }

    pub fn from_name(n: &str) -> Option<Field> {
        Field::ALL.into_iter().find(|f| f.name() == n)
    }

    /// Auswahlwerte (Aufzählungen), sonst leer.
    pub fn options(self) -> &'static [&'static str] {
        match self {
            Field::Orientation => &["Horizontal", "Vertical"],
            Field::Stretch => &["Stretch", "Tile", "Center"],
            Field::SizeMode => &["Margins", "TileAreas"],
            Field::TileDirection => &["Horizontal", "Vertical"],
            _ => &[],
        }
    }

    /// Beschriftungen der Felder einer Zahlenliste.
    pub fn labels(self) -> Vec<&'static str> {
        match self {
            Field::Margins | Field::Offsets => {
                vec!["lbl.left", "lbl.top", "lbl.right", "lbl.bottom"]
            }
            Field::TileAreas => vec!["lbl.pos1", "lbl.len1", "lbl.pos2", "lbl.len2"],
            _ => Vec::new(),
        }
    }

    /// Wert als Text (wie im Editor).
    pub fn value(self, s: &TexSettings) -> String {
        let ori = |o: Orientation| {
            if o == Orientation::Vertical {
                "Vertical"
            } else {
                "Horizontal"
            }
        };
        match self {
            Field::Frames => s.frames.to_string(),
            Field::Orientation => ori(s.orientation).into(),
            Field::Stretch => match s.stretch {
                StretchMode::Tile => "Tile",
                StretchMode::Center => "Center",
                _ => "Stretch",
            }
            .into(),
            Field::SizeMode => match s.size_mode {
                SizeMode::Margins => "Margins",
                SizeMode::TileAreas => "TileAreas",
            }
            .into(),
            Field::Margins => {
                let m = s.margins;
                format!("{},{},{},{}", m.left, m.top, m.right, m.bottom)
            }
            Field::Offsets => {
                let o = s.offsets;
                format!("{},{},{},{}", o.left, o.top, o.right, o.bottom)
            }
            Field::TileDirection => match s.tile_direction {
                TileDirection::Vertical => "Vertical",
                _ => "Horizontal",
            }
            .into(),
            Field::TileAreas => {
                let a = s.tile_areas;
                format!(
                    "{},{},{},{}",
                    a[0].position, a[0].length, a[1].position, a[1].length
                )
            }
        }
    }
}

fn ints(v: &str, n: usize) -> Result<Vec<i64>, String> {
    let out: Vec<i64> = v
        .split(',')
        .map(|p| p.trim().parse::<i64>())
        .collect::<Result<_, _>>()
        .map_err(|_| tr("err.tex_numbers").to_owned())?;
    if out.len() != n {
        return Err(tr("err.tex_numbers").to_owned());
    }
    Ok(out)
}

/// Neue Einstellung prüfen und anwenden (Grenzen wie der Editor des Originals, §4.7:
/// links + rechts ≤ Breite, oben + unten ≤ Höhe des Einzelbilds).
pub fn apply(s: &TexSettings, f: Field, v: &str) -> Result<TexSettings, String> {
    let mut t = s.clone();
    match f {
        Field::Frames => {
            let n: u32 = v
                .trim()
                .parse()
                .ok()
                .filter(|&n| n >= 1)
                .ok_or_else(|| tr("err.tex_frames").to_owned())?;
            let extent = if s.orientation == Orientation::Vertical {
                s.height
            } else {
                s.width
            };
            if n > extent.max(1) {
                return Err(trf(
                    "err.tex_frames_max",
                    &[("n", &extent.max(1).to_string())],
                ));
            }
            t.frames = n;
        }
        Field::Orientation | Field::TileDirection | Field::Stretch | Field::SizeMode => {
            let k = f
                .options()
                .iter()
                .position(|o| o.eq_ignore_ascii_case(v.trim()))
                .ok_or_else(|| tr("err.choice").to_owned())?;
            match f {
                Field::Orientation => {
                    t.orientation = if k == 1 {
                        Orientation::Vertical
                    } else {
                        Orientation::Horizontal
                    }
                }
                Field::TileDirection => {
                    t.tile_direction = if k == 1 {
                        TileDirection::Vertical
                    } else {
                        TileDirection::Horizontal
                    }
                }
                Field::Stretch => {
                    t.stretch = [StretchMode::Stretch, StretchMode::Tile, StretchMode::Center][k]
                }
                _ => {
                    t.size_mode = if k == 1 {
                        SizeMode::TileAreas
                    } else {
                        SizeMode::Margins
                    }
                }
            }
        }
        Field::Margins => {
            let n = ints(v, 4)?;
            if n.iter().any(|&x| x < 0 || x > u32::MAX as i64) {
                return Err(tr("err.tex_negative").to_owned());
            }
            t.margins = Margins {
                left: n[0] as u32,
                top: n[1] as u32,
                right: n[2] as u32,
                bottom: n[3] as u32,
            };
        }
        Field::Offsets => {
            let n = ints(v, 4)?;
            if n.iter()
                .any(|&x| x < i32::MIN as i64 || x > i32::MAX as i64)
            {
                return Err(tr("err.tex_numbers").to_owned());
            }
            t.offsets = ContentOffsets {
                left: n[0] as i32,
                top: n[1] as i32,
                right: n[2] as i32,
                bottom: n[3] as i32,
            };
        }
        Field::TileAreas => {
            let n = ints(v, 4)?;
            if n.iter().any(|&x| x < 0 || x > i32::MAX as i64) {
                return Err(tr("err.tex_negative").to_owned());
            }
            t.tile_areas = [
                TileArea {
                    position: n[0] as i32,
                    length: n[1] as i32,
                },
                TileArea {
                    position: n[2] as i32,
                    length: n[3] as i32,
                },
            ];
        }
    }
    check(&t)?;
    Ok(t)
}

/// Grenzen der Ränder und Kachelbereiche bezogen auf ein Einzelbild.
pub fn check(t: &TexSettings) -> Result<(), String> {
    let (fw, fh) = t.frame_size();
    let m = t.margins;
    if u64::from(m.left) + u64::from(m.right) > u64::from(fw)
        || u64::from(m.top) + u64::from(m.bottom) > u64::from(fh)
    {
        return Err(trf(
            "err.tex_margins",
            &[("w", &fw.to_string()), ("h", &fh.to_string())],
        ));
    }
    let extent = if t.tile_direction == TileDirection::Vertical {
        fh
    } else {
        fw
    };
    for a in t.tile_areas {
        if i64::from(a.position) + i64::from(a.length) > i64::from(extent) {
            return Err(trf("err.tex_area", &[("n", &extent.to_string())]));
        }
    }
    Ok(())
}

/// Einstellungen in das Bild schreiben. `draw` nach der Schreiberregel (§4.3: Bit 0, Bit 1 bei
/// Rändern, Bit 2 bei Tile Areas); `fram`/`ifam` passen sich der Anzahl der Einzelbilder an
/// (neue Werte 0 bzw. die Farbe eines einfarbigen Einzelbilds, Rückfrage 358).
pub fn write_settings(img: &SkinImage, t: &TexSettings) -> SkinImage {
    let mut out = img.clone();
    let mut l = img.layout.unwrap_or_default();
    l.frame_count = t.frames.max(1);
    l.orientation = t.orientation;
    l.margins = t.margins;
    l.content_offsets = t.offsets;
    l.tile_direction = t.tile_direction;
    l.tile_areas = t.tile_areas;
    out.layout = Some(l);
    let tile = t.size_mode == SizeMode::TileAreas;
    let mut d = Draw::for_new_image(t.margins, tile, t.stretch);
    // Bits außer 0–2 des Originals bleiben erhalten
    if let Some(old) = img.draw {
        d.flags = DrawFlags(d.flags.0 | (old.flags.0 & !7));
    }
    out.draw = Some(d);
    let n = l.frame_count as usize;
    let old_n = img.frame_count() as usize;
    if n != old_n {
        if let Some(f) = &mut out.fram {
            f.values.resize(n, 0);
            f.b = f.b.min(n as u32 - 1);
        }
        let colors: Vec<u32> = (0..n as u32)
            .map(|k| uniform_frame(&out, k).unwrap_or(0))
            .collect();
        if let Some(c) = &mut out.ifam {
            c.entries.truncate(n);
            while c.entries.len() < n {
                let col = colors[c.entries.len()];
                c.entries.push((col, col));
            }
            c.b = c.b.min(n as u32 - 1);
        }
    }
    if img.xdpi.is_none() {
        out.xdpi = Some(t.xdpi);
    }
    out
}

/// ARGB-Farbe, wenn Einzelbild `k` einfarbig ist (§4.5 v1.5).
pub fn uniform_frame(img: &SkinImage, k: u32) -> Option<u32> {
    let px = img.pixels.as_ref()?;
    let r = img.frame_rect(k)?;
    if r.width == 0 || r.height == 0 {
        return None;
    }
    let first = px.pixel(r.x, r.y)?;
    for y in r.y..r.y + r.height {
        for x in r.x..r.x + r.width {
            if px.pixel(x, y)? != first {
                return None;
            }
        }
    }
    Some(unpremul(first))
}

/// Vormultipliziertes BGRA → ARGB `0xAARRGGBB`.
pub fn unpremul(p: [u8; 4]) -> u32 {
    let a = u32::from(p[3]);
    let un = |c: u8| {
        (u32::from(c) * 255 + a / 2)
            .checked_div(a)
            .map_or(0, |v| v.min(255))
    };
    (a << 24) | (un(p[2]) << 16) | (un(p[1]) << 8) | un(p[0])
}

/// Bild der Ressource `idx` (Typ 1).
pub fn image_at(skin: &Skin, idx: usize) -> Result<SkinImage, String> {
    let r = skin.resources.get(idx).ok_or("")?;
    if r.kind != ResourceKind::Image {
        return Err(tr("err.tex_kind").to_owned());
    }
    read_image(&r.data).map_err(|e| trf("err.image", &[("error", &e.to_string())]))
}

/// Änderung der Ressource `idx` auf das Bild `img`.
pub fn image_change(skin: &Skin, idx: usize, img: &SkinImage) -> Result<Change, String> {
    let old = skin.resources.get(idx).ok_or("")?.clone();
    let data = write_aclimg32(img).map_err(|e| e.to_string())?;
    Ok(Change {
        index: idx,
        before: Some(old.clone()),
        after: Some(Resource { data, ..old }),
    })
}

/// Einstellung `f` der Textur `idx` ändern. Anzahl, Reihenfolge und Streckmodus gelten für alle
/// DPI-Varianten des Bildsatzes, Ränder, Content Offsets und Kachelbereiche nur für die
/// bearbeitete Variante (`skin-image-formats.md` §4.2; Rückfrage 357). Keine Änderung → leer.
pub fn set_field(skin: &Skin, idx: usize, f: Field, v: &str) -> Result<Vec<Change>, String> {
    let img = image_at(skin, idx)?;
    let s = TexSettings::of(&img);
    let t = apply(&s, f, v)?;
    if t == s {
        return Ok(Vec::new());
    }
    let mut out = vec![image_change(skin, idx, &write_settings(&img, &t))?];
    if matches!(f, Field::Frames | Field::Orientation | Field::Stretch) {
        for v in variants(skin, idx) {
            let Some(vi) = v.index.filter(|&i| i != idx) else {
                continue;
            };
            let Ok(other) = image_at(skin, vi) else {
                continue;
            };
            let os = TexSettings::of(&other);
            let mut ot = os.clone();
            ot.frames = t.frames;
            ot.orientation = t.orientation;
            ot.stretch = t.stretch;
            if ot != os {
                // Ränder einer anderen Variante, die nicht mehr passen, werden gekürzt
                let (fw, fh) = ot.frame_size();
                let m = &mut ot.margins;
                if m.left + m.right > fw {
                    m.right = fw.saturating_sub(m.left.min(fw));
                    m.left = m.left.min(fw);
                }
                if m.top + m.bottom > fh {
                    m.bottom = fh.saturating_sub(m.top.min(fh));
                    m.top = m.top.min(fh);
                }
                out.push(image_change(skin, vi, &write_settings(&other, &ot))?);
            }
        }
    }
    Ok(out)
}

// ---------- DPI-Varianten ----------

/// Eine DPI-Variante: Auflösung, Name, Index der Bildressource (falls vorhanden).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Variant {
    pub dpi: u32,
    pub name: String,
    pub index: Option<usize>,
}

fn find(skin: &Skin, kind: ResourceKind, name: &str) -> Option<usize> {
    skin.resources
        .iter()
        .position(|r| r.kind == kind && r.name.eq_ignore_ascii_case(name))
}

/// Grundname (96 dpi) eines Bildnamens: ohne Endung `-120/-144/-192`, falls vorhanden.
pub fn base_name(name: &str) -> &str {
    for s in res::DPI_SUFFIXES {
        if name.len() > s.len() && name[name.len() - s.len()..].eq_ignore_ascii_case(s) {
            return &name[..name.len() - s.len()];
        }
    }
    name
}

/// Name der Variante für `dpi` (96 = Grundname).
pub fn variant_name(base: &str, dpi: u32) -> String {
    if dpi == 96 {
        base.to_owned()
    } else {
        format!("{base}-{dpi}")
    }
}

/// Bildsatz (Index, ausgewertet) zum Bild `idx`: gleichnamig mit dem Grundnamen oder einer, der
/// das Bild nennt.
pub fn image_set(skin: &Skin, idx: usize) -> Option<(usize, ImageSet)> {
    let name = &skin.resources.get(idx)?.name;
    let parse = |i: usize| -> Option<ImageSet> {
        let (_, d) = read_any(&skin.resources[i].data).ok()?;
        ImageSet::from_element(&d.into_single_root().ok()?).ok()
    };
    if let Some(i) = find(skin, ResourceKind::ImageSet, base_name(name)) {
        if let Some(s) = parse(i) {
            return Some((i, s));
        }
    }
    skin.resources
        .iter()
        .enumerate()
        .filter(|(_, r)| r.kind == ResourceKind::ImageSet)
        .find_map(|(i, _)| {
            let s = parse(i)?;
            s.variants
                .iter()
                .any(|v| v.image.eq_ignore_ascii_case(name))
                .then_some((i, s))
        })
}

/// Alle vier Varianten der Textur `idx` (nach Bildsatz, sonst nach Namensendung); fehlende mit
/// `index = None`.
pub fn variants(skin: &Skin, idx: usize) -> Vec<Variant> {
    let Some(r) = skin.resources.get(idx) else {
        return Vec::new();
    };
    let set = image_set(skin, idx);
    let base = match &set {
        Some((si, _)) => skin.resources[*si].name.clone(),
        None => base_name(&r.name).to_owned(),
    };
    DPIS.iter()
        .map(|&dpi| {
            let name = set
                .as_ref()
                .and_then(|(_, s)| s.variants.iter().find(|v| v.dpi == dpi))
                .map_or_else(|| variant_name(&base, dpi), |v| v.image.clone());
            let index = find(skin, ResourceKind::Image, &name);
            Variant { dpi, name, index }
        })
        .collect()
}

/// Fehlende Varianten (ohne Bildressource).
pub fn missing(skin: &Skin, idx: usize) -> Vec<u32> {
    variants(skin, idx)
        .into_iter()
        .filter(|v| v.index.is_none())
        .map(|v| v.dpi)
        .collect()
}

/// Wert mit Faktor `num/den` skaliert (gerundet).
fn scale(v: i64, num: u32, den: u32) -> i64 {
    (v * i64::from(num) + i64::from(den) / 2).div_euclid(i64::from(den.max(1)))
}

/// Variante `dpi` aus einer Bilddatei importieren: neues Bild (bzw. neuer Inhalt der
/// vorhandenen Variante) mit `XDPI` = dpi; Anzahl, Reihenfolge, Streck- und Größenmodus von der
/// bearbeiteten Textur, Ränder, Content Offsets und Kachelbereiche mit dpi/XDPI skaliert
/// (Rückfrage 359). Der Bildsatz wird angelegt bzw. ergänzt (aufsteigend nach dpi).
pub fn import_variant(
    skin: &Skin,
    idx: usize,
    dpi: u32,
    file: &str,
    data: &[u8],
) -> Result<(Vec<Change>, String), String> {
    let src = image_at(skin, idx)?;
    let s = TexSettings::of(&src);
    let item = res::import_bytes(file, data)?;
    if item.kind != ResourceKind::Image {
        return Err(tr("err.tex_kind").to_owned());
    }
    let img = read_image(&item.data).map_err(|e| e.to_string())?;
    let (num, den) = (dpi, u32::from(s.xdpi.max(1)));
    let sc = |v: u32| scale(i64::from(v), num, den).max(0) as u32;
    let sci = |v: i32| scale(i64::from(v), num, den) as i32;
    let mut t = TexSettings::of(&img);
    t.frames = s.frames;
    t.orientation = s.orientation;
    t.stretch = s.stretch;
    t.size_mode = s.size_mode;
    t.margins = Margins {
        left: sc(s.margins.left),
        top: sc(s.margins.top),
        right: sc(s.margins.right),
        bottom: sc(s.margins.bottom),
    };
    t.offsets = ContentOffsets {
        left: sci(s.offsets.left),
        top: sci(s.offsets.top),
        right: sci(s.offsets.right),
        bottom: sci(s.offsets.bottom),
    };
    t.tile_direction = s.tile_direction;
    t.tile_areas = s.tile_areas.map(|a| TileArea {
        position: sci(a.position),
        length: sci(a.length),
    });
    t.xdpi = dpi as u16;
    let extent = if t.orientation == Orientation::Vertical {
        t.height
    } else {
        t.width
    };
    if t.frames > extent.max(1) {
        return Err(trf(
            "err.tex_frames_max",
            &[("n", &extent.max(1).to_string())],
        ));
    }
    check(&t).map_err(|e| trf("err.tex_variant", &[("error", &e)]))?;
    let mut new = write_settings(&img, &t);
    new.xdpi = Some(dpi as u16);
    let data = write_aclimg32(&new).map_err(|e| e.to_string())?;
    let vars = variants(skin, idx);
    let base = vars
        .iter()
        .find(|v| v.dpi == 96)
        .map(|v| v.name.clone())
        .unwrap_or_else(|| base_name(&skin.resources[idx].name).to_owned());
    let name = vars
        .iter()
        .find(|v| v.dpi == dpi)
        .map(|v| v.name.clone())
        .unwrap_or_else(|| variant_name(&base, dpi));
    let mut changes = Vec::new();
    let mut len = skin.resources.len();
    match find(skin, ResourceKind::Image, &name) {
        Some(i) => {
            let old = skin.resources[i].clone();
            changes.push(Change {
                index: i,
                before: Some(old.clone()),
                after: Some(Resource { data, ..old }),
            });
        }
        None => {
            changes.push(Change {
                index: len,
                before: None,
                after: Some(Resource {
                    kind: ResourceKind::Image,
                    name: name.clone(),
                    data,
                }),
            });
            len += 1;
        }
    }
    // Bildsatz (nur nötig, wenn es mehr als die Grundvariante gibt)
    if dpi != 96 {
        let (set_idx, mut set) = match image_set(skin, idx) {
            Some((i, s)) => (Some(i), s),
            None => (
                None,
                ImageSet {
                    variants: vars
                        .iter()
                        .filter(|v| v.index.is_some())
                        .map(|v| ImageSetVariant {
                            dpi: v.dpi,
                            image: v.name.clone(),
                        })
                        .collect(),
                },
            ),
        };
        set.variants.retain(|v| v.dpi != dpi);
        set.variants.push(ImageSetVariant {
            dpi,
            image: name.clone(),
        });
        set.variants.sort_by_key(|v| v.dpi);
        let el: Element = set.to_element();
        let data = edit::write_doc(XmlEncoding::Sxml, &el)?;
        match set_idx {
            Some(i) => {
                let old = skin.resources[i].clone();
                changes.push(Change {
                    index: i,
                    before: Some(old.clone()),
                    after: Some(Resource { data, ..old }),
                });
            }
            None => changes.push(Change {
                index: len,
                before: None,
                after: Some(Resource {
                    kind: ResourceKind::ImageSet,
                    name: base.clone(),
                    data,
                }),
            }),
        }
    }
    Ok((changes, name))
}

// ---------- Vorschau ----------

/// Einzelbild `frame` in `w`×`h` mit der Zeichenroutine der Engine (über dem Schachbrett, wenn
/// `checker`).
pub fn render(img: &SkinImage, frame: u32, w: u32, h: u32, checker: bool) -> Option<Surface> {
    let mut s = Surface::new(w.max(1), h.max(1))?;
    let all = s.bounds();
    if checker {
        crate::ui::fill_checker(&mut s, all, (0, 0));
    }
    jam_skin_engine::draw_skin_image(
        &mut s,
        img,
        frame,
        Rect::new(0, 0, w as i32, h as i32),
        &all,
    );
    Some(s)
}

/// Pixel (x, y) des Bilds als ARGB (ohne Vormultiplikation).
pub fn pixel_argb(img: &SkinImage, x: u32, y: u32) -> Option<u32> {
    Some(unpremul(img.pixels.as_ref()?.pixel(x, y)?))
}

/// Bildwechsel einer Animation: `AnimationInterval` eines `Animator`, der das Bild nutzt
/// (`skin-script-runtime.md`: ohne Angabe keine Animation), sonst `None`.
pub fn animation_interval(skin: &Skin, name: &str) -> Option<u32> {
    let base = base_name(name);
    let mut found = None;
    for r in skin
        .resources
        .iter()
        .filter(|r| r.kind == ResourceKind::Layout)
    {
        let Some(doc) = edit::read_doc(&r.data) else {
            continue;
        };
        walk_animators(&doc.1, base, &mut found);
        if found.is_some() {
            break;
        }
    }
    found
}

fn walk_animators(e: &Element, base: &str, found: &mut Option<u32>) {
    if found.is_some() {
        return;
    }
    if e.name == "control" {
        let class = e.get_attr("class").or(e.get_attr("link")).unwrap_or("");
        if class.eq_ignore_ascii_case("Animator") || class.eq_ignore_ascii_case("TASEAnimator") {
            let prop = |n: &str| {
                e.children
                    .iter()
                    .filter(|c| c.name == "properties")
                    .flat_map(|p| p.children.iter())
                    .chain(e.children.iter())
                    .find(|c| {
                        c.name == "property"
                            && c.get_attr("name")
                                .is_some_and(|x| x.eq_ignore_ascii_case(n))
                    })
                    .and_then(|c| c.get_attr("value"))
            };
            let uses = prop("Skin").is_some_and(|v| base_name(v.trim()).eq_ignore_ascii_case(base));
            if uses {
                if let Some(i) =
                    prop("AnimationInterval").and_then(|v| v.trim().parse::<u32>().ok())
                {
                    *found = Some(i.max(1));
                    return;
                }
            }
        }
    }
    for c in &e.children {
        walk_animators(c, base, found);
    }
}

#[cfg(test)]
mod tests;
