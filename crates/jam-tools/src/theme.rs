//! J2: Baukette für mitgelieferte Skins (`docs/spec/theme-jamdark.md` §1, PLAN 0.13.0 J2):
//! `themes/<name>/` (Text-XML + SVG) → `.jamps` mit Bildvarianten je dpi.
//!
//! Beschreibung `theme.xml` (eigene Festlegung, Rückfrage 518):
//!
//! ```xml
//! <theme name="JAM Dark" author="…" version="1.0" license="GPL-3.0-or-later"
//!        file="JAMDark.jamps" extensions="jam.LevelMeter" dpi="96,120,144,192">
//!   <description>…</description>
//!   <colors><color id="Accent1" value="#F5622D"/> …</colors>
//!   <preview svg="preview.svg"/>
//!   <layout name="Schema" file="Schema.xml"/>
//!   <font name="NotoSans-Regular" file="fonts/NotoSans-Regular.ttf"/>
//!   <image name="Btn.Play" svg="icons/play.svg" size="28,28"
//!          fg="Text2,Text,Accent1,Disabled" bg="none,Hover,Hover,none" margins="0,0,0,0"/>
//! </theme>
//! ```
//!
//! - **Farben:** In Layouts wird `${Id}` durch den ARGB-Wert als vorzeichenlose Dezimalzahl
//!   ersetzt, `${Id:i32}` vorzeichenbehaftet (Elementfarben im Attribut, `skin-resources.md`
//!   §3.2). In SVG-Dateien wird `${Id}` zur SVG-Farbe; `{fg}` und `{bg}` stehen für die
//!   Farben des Einzelbilds.
//! - **Bilder:** Je Eintrag in `fg`, `bg` bzw. `svg` (Kommaliste) ein Einzelbild nebeneinander
//!   (`orientation="vertical"`: untereinander). Bei weniger SVG-Dateien als Einzelbildern teilen
//!   sie sich die Einzelbilder gleichmäßig (zwei Dateien bei acht Einzelbildern: 0–3 und 4–7,
//!   etwa für Umschalter). Jedes SVG wird für jede dpi-Stufe mit dem Faktor dpi/96 auf
//!   `size`·Faktor (gerundet) gerastert; `stretch` = `stretch` | `tile` | `center`;
//!   `content="l,t,r,b"` setzt die Inhaltsabstände (`ContentOffsets`, W-4 0.14.2), umgerechnet
//!   wie die Ränder. Ressourcen `Name@dpi` (Typ Bild, `XDPI` gesetzt,
//!   Ränder umgerechnet) und ein Bildsatz `Name` (Typ 2) mit allen Varianten.
//! - **Layouts:** Text-XML → SXML (wie ACS5). **Schriften:** TrueType unverändert (Typ 4).
//! - **Vorschau:** `preview.svg` → BMP 120 × 90, 32 Bit (Info-Block).
//! - **Metadaten:** `JamFormat`, `JamExtensions` (Attribut `extensions`), `License`, `Version`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use jam_skin_format::image::{
    write_aclimg32, ContentOffsets, Draw, DrawFlags, ImageFormat, Layout, Margins, Orientation,
    Pixels, SkinImage, StretchMode,
};
use jam_skin_format::jamps::{META_EXTENSIONS, META_LICENSE, META_VERSION};
use jam_skin_format::xml::{
    read_text_xml, write_sxml_document, Element, ImageSet, ImageSetVariant,
};
use jam_skin_format::{write_jamps, Resource, ResourceKind, Skin, SkinInfo};
use resvg::{tiny_skia, usvg};

/// dpi-Stufen ohne Angabe (`theme-jamdark.md` §1).
pub const DEFAULT_DPI: [u32; 4] = [96, 120, 144, 192];
/// Größe des Vorschaubilds (`skin-container-acs5.md` §4).
pub const PREVIEW_SIZE: (u32, u32) = (120, 90);

/// Fehler der Baukette (Text mit Datei und Stelle).
pub type Result<T> = std::result::Result<T, String>;

/// Ergebnis des Bauens.
#[derive(Debug)]
pub struct Built {
    /// Der Skin (Format `.jamps`).
    pub skin: Skin,
    /// Dateiname aus `theme.xml` (`file`).
    pub file: String,
}

/// Farbe aus `#RRGGBB`, `#RRGGBBAA` oder einem Namen der Farbtabelle (ARGB); `none` = 0.
pub fn parse_color(v: &str, colors: &BTreeMap<String, u32>) -> Result<u32> {
    let v = v.trim();
    if v.eq_ignore_ascii_case("none") || v.is_empty() {
        return Ok(0);
    }
    if let Some(c) = colors.get(v) {
        return Ok(*c);
    }
    let hex = v
        .strip_prefix('#')
        .ok_or_else(|| format!("Farbe „{v}“ unbekannt"))?;
    let n = u32::from_str_radix(hex, 16).map_err(|_| format!("Farbe „{v}“ ungültig"))?;
    match hex.len() {
        6 => Ok(0xFF00_0000 | n),
        8 => Ok(n.rotate_right(8)),
        _ => Err(format!("Farbe „{v}“ ungültig")),
    }
}

/// ARGB → SVG-Farbe `#RRGGBBAA` (`none` bei Alpha 0).
fn svg_color(argb: u32) -> String {
    if argb >> 24 == 0 {
        "none".into()
    } else {
        format!("#{:06X}{:02X}", argb & 0xFF_FFFF, argb >> 24)
    }
}

/// `${Id}` bzw. `${Id:i32}` in `text` ersetzen (Layouts: ARGB als Zahl).
pub fn substitute(text: &str, colors: &BTreeMap<String, u32>) -> Result<String> {
    substitute_with(text, colors, |c, signed| {
        if signed {
            (c as i32).to_string()
        } else {
            c.to_string()
        }
    })
}

/// `${Id}` in SVG-Text durch die SVG-Farbe `#RRGGBBAA` ersetzen.
pub fn substitute_svg(text: &str, colors: &BTreeMap<String, u32>) -> Result<String> {
    substitute_with(text, colors, |c, _| svg_color(c))
}

fn substitute_with(
    text: &str,
    colors: &BTreeMap<String, u32>,
    fmt: impl Fn(u32, bool) -> String,
) -> Result<String> {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find("${") {
        out.push_str(&rest[..i]);
        let tail = &rest[i + 2..];
        let end = tail.find('}').ok_or_else(|| "„${“ ohne „}“".to_owned())?;
        let key = &tail[..end];
        let (name, signed) = match key.strip_suffix(":i32") {
            Some(n) => (n, true),
            None => (key, false),
        };
        let c = *colors
            .get(name)
            .ok_or_else(|| format!("Farbe „{name}“ nicht in theme.xml"))?;
        out.push_str(&fmt(c, signed));
        rest = &tail[end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

fn attr<'a>(e: &'a Element, name: &str) -> Result<&'a str> {
    e.get_attr(name)
        .ok_or_else(|| format!("<{}>: Attribut „{name}“ fehlt", e.name))
}

fn pair(v: &str) -> Result<(u32, u32)> {
    let p: Vec<u32> = v
        .split(',')
        .map(|x| x.trim().parse::<u32>())
        .collect::<std::result::Result<_, _>>()
        .map_err(|_| format!("„{v}“ ist kein Zahlenpaar"))?;
    match p[..] {
        [a, b] if a > 0 && b > 0 => Ok((a, b)),
        _ => Err(format!("„{v}“ ist kein Zahlenpaar > 0")),
    }
}

/// SVG mit Faktor `scale` auf `w`×`h` rastern; BGRA vormultipliziert.
pub fn rasterize(svg: &str, w: u32, h: u32, scale: f32) -> Result<Vec<u8>> {
    let tree = usvg::Tree::from_data(svg.as_bytes(), &usvg::Options::default())
        .map_err(|e| e.to_string())?;
    let mut pix = tiny_skia::Pixmap::new(w, h).ok_or("Bildgröße 0")?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pix.as_mut(),
    );
    // tiny-skia: RGBA vormultipliziert → BGRA vormultipliziert
    Ok(pix
        .data()
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| [p[2], p[1], p[0], p[3]])
        .collect())
}

/// Ein Bildeintrag aus `theme.xml`.
#[derive(Debug, Clone)]
struct ImageSpec {
    name: String,
    svg: Vec<PathBuf>,
    size: (u32, u32),
    fg: Vec<u32>,
    bg: Vec<u32>,
    margins: [u32; 4],
    /// Inhaltsabstände (W-4)
    content: [u32; 4],
    vertical: bool,
    stretch: StretchMode,
}

fn image_spec(e: &Element, dir: &Path, colors: &BTreeMap<String, u32>) -> Result<ImageSpec> {
    let name = attr(e, "name")?.to_owned();
    let ctx = |m: String| format!("Bild „{name}“: {m}");
    let list = |a: &str| -> Result<Vec<u32>> {
        match e.get_attr(a) {
            Some(v) => v
                .split(',')
                .map(|c| parse_color(c, colors))
                .collect::<Result<Vec<u32>>>()
                .map_err(ctx),
            None => Ok(Vec::new()),
        }
    };
    let mut fg = list("fg")?;
    let mut bg = list("bg")?;
    let svg: Vec<PathBuf> = attr(e, "svg")?
        .split(',')
        .map(|f| dir.join(f.trim()))
        .collect();
    let n = fg.len().max(bg.len()).max(svg.len()).max(1);
    if n % svg.len() != 0 {
        return Err(ctx(
            "Einzelbilder nicht durch die Zahl der SVG-Dateien teilbar".into(),
        ));
    }
    if fg.is_empty() {
        fg = vec![colors.get("Text").copied().unwrap_or(0xFFFF_FFFF)];
    }
    if bg.is_empty() {
        bg = vec![0];
    }
    if (fg.len() != 1 && fg.len() != n) || (bg.len() != 1 && bg.len() != n) {
        return Err(ctx("fg und bg brauchen gleich viele Einträge".into()));
    }
    fg.resize(n, fg[0]);
    bg.resize(n, bg[0]);
    let four = |a: &str| -> Result<[u32; 4]> {
        match e.get_attr(a) {
            Some(m) => {
                let v: Vec<u32> = m
                    .split(',')
                    .map(|x| x.trim().parse::<u32>())
                    .collect::<std::result::Result<_, _>>()
                    .map_err(|_| ctx(format!("Ränder „{m}“ ungültig")))?;
                <[u32; 4]>::try_from(v).map_err(|_| ctx(format!("Ränder „{m}“: vier Werte")))
            }
            None => Ok([0; 4]),
        }
    };
    let margins = four("margins")?;
    let content = four("content")?;
    let stretch = match e.get_attr("stretch").unwrap_or("stretch") {
        s if s.eq_ignore_ascii_case("tile") => StretchMode::Tile,
        s if s.eq_ignore_ascii_case("center") => StretchMode::Center,
        _ => StretchMode::Stretch,
    };
    Ok(ImageSpec {
        svg,
        size: pair(attr(e, "size")?).map_err(ctx)?,
        fg,
        bg,
        margins,
        content,
        vertical: e
            .get_attr("orientation")
            .is_some_and(|o| o.eq_ignore_ascii_case("vertical")),
        stretch,
        name,
    })
}

/// Bildressource einer dpi-Stufe aus einem Eintrag.
fn build_image(spec: &ImageSpec, svgs: &BTreeMap<PathBuf, String>, dpi: u32) -> Result<Resource> {
    let s = dpi as f32 / 96.0;
    let fw = ((spec.size.0 as f32 * s).round() as u32).max(1);
    let fh = ((spec.size.1 as f32 * s).round() as u32).max(1);
    let n = spec.fg.len() as u32;
    let (w, h) = if spec.vertical {
        (fw, fh * n)
    } else {
        (fw * n, fh)
    };
    let mut data = vec![0u8; (w * h * 4) as usize];
    for k in 0..n as usize {
        let file = &spec.svg[k * spec.svg.len() / n as usize];
        let text = svgs[file]
            .replace("{fg}", &svg_color(spec.fg[k]))
            .replace("{bg}", &svg_color(spec.bg[k]));
        let frame = rasterize(&text, fw, fh, s).map_err(|e| format!("{}: {e}", file.display()))?;
        let (ox, oy) = if spec.vertical {
            (0, fh * k as u32)
        } else {
            (fw * k as u32, 0)
        };
        for y in 0..fh {
            let src = (y * fw * 4) as usize;
            let dst = (((oy + y) * w + ox) * 4) as usize;
            data[dst..dst + (fw * 4) as usize]
                .copy_from_slice(&frame[src..src + (fw * 4) as usize]);
        }
    }
    let m = |v: u32| (v as f32 * s).round() as u32;
    let img = SkinImage {
        source: ImageFormat::Aclimg32,
        version: 1,
        pixels: Some(Pixels {
            format: Pixels::detect_format(&data),
            width: w,
            height: h,
            data,
            compressed: true,
        }),
        layout: Some(Layout {
            orientation: if spec.vertical {
                Orientation::Vertical
            } else {
                Orientation::Horizontal
            },
            frame_count: n,
            margins: Margins {
                left: m(spec.margins[0]),
                top: m(spec.margins[1]),
                right: m(spec.margins[2]),
                bottom: m(spec.margins[3]),
            },
            content_offsets: ContentOffsets {
                left: m(spec.content[0]) as i32,
                top: m(spec.content[1]) as i32,
                right: m(spec.content[2]) as i32,
                bottom: m(spec.content[3]) as i32,
            },
            ..Layout::default()
        }),
        draw: Some(Draw {
            // Bit 1 wie der Editor, sobald Ränder gesetzt sind
            flags: DrawFlags(if spec.margins == [0; 4] { 1 } else { 3 }),
            stretch: spec.stretch,
        }),
        fram: None,
        ifam: None,
        xdpi: Some(dpi as u16),
        legacy: None,
        extra_chunks: Vec::new(),
        chunk_order: Vec::new(),
    };
    Ok(Resource {
        kind: ResourceKind::Image,
        name: format!("{}@{dpi}", spec.name),
        data: write_aclimg32(&img).map_err(|e| e.to_string())?,
    })
}

/// Vorschau als BMP (40-Byte-Kopf, 32 Bit, unten beginnend, nicht vormultipliziert).
pub fn preview_bmp(bgra_premul: &[u8], w: u32, h: u32) -> Vec<u8> {
    let size = 14 + 40 + w * h * 4;
    let mut b = Vec::with_capacity(size as usize);
    b.extend_from_slice(b"BM");
    b.extend_from_slice(&size.to_le_bytes());
    b.extend_from_slice(&[0; 4]);
    b.extend_from_slice(&54u32.to_le_bytes());
    b.extend_from_slice(&40u32.to_le_bytes());
    b.extend_from_slice(&(w as i32).to_le_bytes());
    b.extend_from_slice(&(h as i32).to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&32u16.to_le_bytes());
    b.extend_from_slice(&[0; 4]);
    b.extend_from_slice(&(w * h * 4).to_le_bytes());
    b.extend_from_slice(&[0; 16]);
    for y in (0..h).rev() {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            let p = &bgra_premul[i..i + 4];
            let a = p[3] as u32;
            let un = |c: u8| {
                (c as u32 * 255 + a / 2)
                    .checked_div(a)
                    .map_or(0, |v| v.min(255) as u8)
            };
            b.extend_from_slice(&[un(p[0]), un(p[1]), un(p[2]), p[3]]);
        }
    }
    b
}

fn read(dir: &Path, file: &str) -> Result<Vec<u8>> {
    let p = dir.join(file);
    std::fs::read(&p).map_err(|e| format!("{}: {e}", p.display()))
}

fn read_text(dir: &Path, file: &str) -> Result<String> {
    String::from_utf8(read(dir, file)?).map_err(|_| format!("{file}: kein UTF-8"))
}

/// Baut den Skin aus dem Ordner `dir` (mit `theme.xml`).
pub fn build(dir: &Path) -> Result<Built> {
    let manifest = read_text(dir, "theme.xml")?;
    let doc = read_text_xml(&manifest).map_err(|e| format!("theme.xml: {e}"))?;
    let root = doc
        .roots
        .into_iter()
        .find(|e| e.name == "theme")
        .ok_or("theme.xml: Wurzel <theme> fehlt")?;
    let mut colors = BTreeMap::new();
    for c in root
        .children_named("colors")
        .flat_map(|c| c.children_named("color"))
    {
        let v = parse_color(attr(c, "value")?, &colors)?;
        colors.insert(attr(c, "id")?.to_owned(), v);
    }
    let dpis: Vec<u32> = match root.get_attr("dpi") {
        Some(v) => v
            .split(',')
            .map(|x| x.trim().parse::<u32>().map_err(|_| format!("dpi „{v}“")))
            .collect::<Result<_>>()?,
        None => DEFAULT_DPI.to_vec(),
    };
    let mut info = SkinInfo {
        name: attr(&root, "name")?.to_owned(),
        author: root.get_attr("author").unwrap_or_default().to_owned(),
        description: root
            .children_named("description")
            .next()
            .and_then(|d| d.text.clone())
            .unwrap_or_default()
            .trim()
            .lines()
            .map(str::trim)
            .collect::<Vec<_>>()
            .join("\r\n"),
        preview: None,
        meta: Vec::new(),
    };
    for (key, a) in [
        (META_EXTENSIONS, "extensions"),
        (META_LICENSE, "license"),
        (META_VERSION, "version"),
    ] {
        if let Some(v) = root.get_attr(a) {
            info.set_meta(key, v);
        }
    }
    if let Some(p) = root.children_named("preview").next() {
        let svg = substitute_svg(&read_text(dir, attr(p, "svg")?)?, &colors)?;
        let (w, h) = PREVIEW_SIZE;
        let px = rasterize(&svg, w, h, 1.0)?;
        info.preview = Some(preview_bmp(&px, w, h));
    }
    let mut skin = Skin::new(Some(info));
    skin.format = jam_skin_format::ContainerFormat::Jamps {
        version: jam_skin_format::jamps::JAMPS_VERSION,
    };
    for l in root.children_named("layout") {
        let name = attr(l, "name")?;
        let file = attr(l, "file")?;
        let text =
            substitute(&read_text(dir, file)?, &colors).map_err(|e| format!("{file}: {e}"))?;
        let d = read_text_xml(&text).map_err(|e| format!("{file}: {e}"))?;
        skin.resources.push(Resource {
            kind: ResourceKind::Layout,
            name: name.to_owned(),
            data: write_sxml_document(&d.roots).map_err(|e| format!("{file}: {e}"))?,
        });
    }
    for f in root.children_named("font") {
        skin.resources.push(Resource {
            kind: ResourceKind::Font,
            name: attr(f, "name")?.to_owned(),
            data: read(dir, attr(f, "file")?)?,
        });
    }
    let mut svgs: BTreeMap<PathBuf, String> = BTreeMap::new();
    for e in root.children_named("image") {
        let spec = image_spec(e, dir, &colors)?;
        for f in &spec.svg {
            if !svgs.contains_key(f) {
                let t =
                    std::fs::read_to_string(f).map_err(|err| format!("{}: {err}", f.display()))?;
                let t =
                    substitute_svg(&t, &colors).map_err(|err| format!("{}: {err}", f.display()))?;
                svgs.insert(f.clone(), t);
            }
        }
        let mut set = ImageSet::default();
        for &d in &dpis {
            let r = build_image(&spec, &svgs, d)?;
            set.variants.push(ImageSetVariant {
                dpi: d,
                image: r.name.clone(),
            });
            skin.resources.push(r);
        }
        skin.resources.push(Resource {
            kind: ResourceKind::ImageSet,
            name: spec.name.clone(),
            data: write_sxml_document(&[set.to_element()]).map_err(|e| e.to_string())?,
        });
    }
    Ok(Built {
        skin,
        file: root.get_attr("file").unwrap_or("theme.jamps").to_owned(),
    })
}

/// Baut und schreibt nach `out` (Ordner wird angelegt). Fester Schlüssel: gleiche Quellen
/// ergeben dieselbe Datei.
pub fn build_to(dir: &Path, out: &Path) -> Result<Built> {
    let b = build(dir)?;
    let key: [u8; 16] = *b"JAMPlayerThemes!";
    let data = write_jamps(&b.skin, &key).map_err(|e| e.to_string())?;
    if let Some(p) = out.parent() {
        std::fs::create_dir_all(p).map_err(|e| format!("{}: {e}", p.display()))?;
    }
    std::fs::write(out, data.data).map_err(|e| format!("{}: {e}", out.display()))?;
    Ok(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn colors() -> BTreeMap<String, u32> {
        BTreeMap::from([("Accent1".to_owned(), 0xFFF5_622D)])
    }

    #[test]
    fn colors_and_substitution() {
        let c = colors();
        assert_eq!(parse_color("#F5622D", &c).unwrap(), 0xFFF5_622D);
        assert_eq!(parse_color("#11223380", &c).unwrap(), 0x8011_2233);
        assert_eq!(parse_color("Accent1", &c).unwrap(), 0xFFF5_622D);
        assert_eq!(parse_color("none", &c).unwrap(), 0);
        assert!(parse_color("Gibtsnicht", &c).is_err());
        assert_eq!(
            substitute("a=${Accent1} b=${Accent1:i32}", &c).unwrap(),
            format!("a={} b={}", 0xFFF5_622Du32, 0xFFF5_622Du32 as i32)
        );
        assert!(substitute("${Fehlt}", &c).is_err());
        assert_eq!(
            substitute_svg("fill=\"${Accent1}\"", &c).unwrap(),
            "fill=\"#F5622DFF\""
        );
        assert_eq!(svg_color(0x80FF_0000), "#FF000080");
    }

    /// Kleines Thema im Testordner: zwei Einzelbilder je dpi, Bildsatz, Layout, Vorschau.
    #[test]
    fn builds_small_theme() {
        let d = std::env::temp_dir().join(format!("jam-theme-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(
            d.join("theme.xml"),
            r##"<theme name="Probe" author="Test" version="0.1" license="GPL-3.0-or-later"
                 file="Probe.jamps" extensions="jam.LevelMeter" dpi="96,192">
              <description>Zeile 1
                Zeile 2</description>
              <colors><color id="Accent1" value="#F5622D"/><color id="Text" value="#DADADA"/></colors>
              <preview svg="p.svg"/>
              <layout name="Schema" file="Schema.xml"/>
              <image name="Knopf" svg="k.svg" size="10,8" fg="Text,Accent1" margins="2,2,2,2"
                     content="0,3,0,2"/>
            </theme>"##,
        )
        .unwrap();
        std::fs::write(
            d.join("k.svg"),
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="8"><rect width="10" height="8" fill="{fg}"/></svg>"#,
        )
        .unwrap();
        std::fs::write(
            d.join("p.svg"),
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="120" height="90"><rect width="120" height="90" fill="#1B1B1E"/></svg>"##,
        )
        .unwrap();
        std::fs::write(
            d.join("Schema.xml"),
            r#"<skin><properties><misc><property name="C" value="${Accent1}"/></misc></properties></skin>"#,
        )
        .unwrap();
        let out = d.join("out/Probe.jamps");
        let b = build_to(&d, &out).unwrap();
        assert_eq!(b.file, "Probe.jamps");
        let l = jam_skin_format::read_skin(&std::fs::read(&out).unwrap()).unwrap();
        let info = l.skin.info.as_ref().unwrap();
        assert_eq!(info.description, "Zeile 1\r\nZeile 2");
        assert_eq!(info.meta("JamExtensions"), Some("jam.LevelMeter"));
        assert_eq!(info.meta("JamFormat"), Some("1"));
        let bmp = jam_skin_format::image::decode_bmp(info.preview.as_ref().unwrap()).unwrap();
        assert_eq!((bmp.width, bmp.height), (120, 90));
        let names: Vec<&str> = l.skin.resources.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, vec!["Schema", "Knopf@96", "Knopf@192", "Knopf"]);
        // Varianten: Größe, Einzelbilder, Ränder, Farbe je Einzelbild
        let img = |n: &str| {
            jam_skin_format::image::read_image(&l.skin.get(ResourceKind::Image, n).unwrap().data)
                .unwrap()
        };
        let a = img("Knopf@96");
        let px = a.pixels.as_ref().unwrap();
        assert_eq!((px.width, px.height), (20, 8));
        assert_eq!(px.pixel(2, 2), Some([0xDA, 0xDA, 0xDA, 255]));
        assert_eq!(px.pixel(12, 2), Some([0x2D, 0x62, 0xF5, 255]));
        let b2 = img("Knopf@192");
        let px2 = b2.pixels.as_ref().unwrap();
        assert_eq!((px2.width, px2.height), (40, 16));
        assert_eq!(b2.layout.unwrap().margins.left, 4);
        // W-4: Inhaltsabstände umgerechnet wie die Ränder
        assert_eq!(a.layout.unwrap().content_offsets.top, 3);
        assert_eq!(b2.layout.unwrap().content_offsets.top, 6);
        assert_eq!(b2.xdpi, Some(192));
        let (_, set) = jam_skin_format::xml::read_any(
            &l.skin.get(ResourceKind::ImageSet, "Knopf").unwrap().data,
        )
        .unwrap();
        let set = ImageSet::from_element(set.root().unwrap()).unwrap();
        assert_eq!(set.select(96).unwrap().image, "Knopf@96");
        assert_eq!(set.select(144).unwrap().image, "Knopf@192");
        let _ = std::fs::remove_dir_all(&d);
    }
}
