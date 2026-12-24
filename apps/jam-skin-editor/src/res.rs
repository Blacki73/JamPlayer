//! Ressourcen-Repository (Z3): Dateien importieren und exportieren, eindeutige Namen,
//! Nutzungsanalyse („möglicherweise genutzt“) und Verweise beim Umbenennen nachziehen.
//!
//! Formate nach `skin-container-acs5.md` (Typen 1/4/7) und `skin-image-formats.md` §4:
//! Bilder (PNG, JPEG, BMP, ACLIMG32) werden als `ACLIMG32` gespeichert (PARGB, `bitz`, `draw`
//! Flags 1 „Stretch“, `layt` ein Einzelbild, `XDPI` 96); Schriften nur mit TrueType-Umrissen
//! (Signatur `00 01 00 00` bzw. `true`); Skripte als `FSXMLBIN` oder seit Z5 als Quelltext
//! (`.pas`, `.script`, UTF-8), der mit dem eigenen Parser übersetzt wird; der Text
//! (mit Kommentaren) bleibt im Verlauf. Rückfragen 348–351, 362.

use jam_render::Surface;
use jam_skin_format::image::{
    decode_bmp, read_image, write_aclimg32, Draw, ImageFormat, Layout, Margins, Orientation,
    Pixels, SkinImage, StretchMode,
};
use jam_skin_format::script::{read_fsxml, Node};
use jam_skin_format::xml::{read_any, write_text_xml, Element};
use jam_skin_format::{Resource, ResourceKind, Skin};

use crate::edit::{self, Change};
use crate::i18n::{tr, trf};
use crate::model::refers_to;

/// Ergebnis eines Imports: Art, vorgeschlagener Name (Dateiname ohne Endung), Daten.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Imported {
    pub kind: ResourceKind,
    pub name: String,
    pub data: Vec<u8>,
    /// Quelltext eines übersetzten Skripts (Z5)
    pub source: Option<String>,
}

/// Gruppe für eindeutige Namen: Bilder aller Arten teilen einen Namensraum, weil Verweise im
/// Layout keinen Typ nennen (Rückfrage 349).
pub fn name_group(k: ResourceKind) -> u8 {
    match k {
        ResourceKind::Image | ResourceKind::ImageSet | ResourceKind::Bitmap => 1,
        ResourceKind::Font => 4,
        ResourceKind::Script => 7,
        ResourceKind::Layout => 3,
        ResourceKind::Language => 6,
        ResourceKind::Unknown(t) => 100u8.saturating_add(t),
        ResourceKind::Unclassified => 99,
    }
}

/// Index einer Ressource derselben Namensgruppe mit diesem Namen (ohne Groß-/Kleinschreibung),
/// außer `except`.
pub fn name_taken(
    skin: &Skin,
    kind: ResourceKind,
    name: &str,
    except: Option<usize>,
) -> Option<usize> {
    let g = name_group(kind);
    skin.resources.iter().enumerate().position(|(i, r)| {
        Some(i) != except && name_group(r.kind) == g && r.name.eq_ignore_ascii_case(name)
    })
}

/// Freier Name: `base`, sonst `base2`, `base3` … (Zahl am Ende wird weitergezählt).
pub fn unique_name(skin: &Skin, kind: ResourceKind, base: &str, extra: &[String]) -> String {
    let taken = |n: &str| {
        name_taken(skin, kind, n, None).is_some() || extra.iter().any(|e| e.eq_ignore_ascii_case(n))
    };
    let base = if base.trim().is_empty() {
        "Resource"
    } else {
        base.trim()
    };
    if !taken(base) {
        return base.to_owned();
    }
    let stem = base.trim_end_matches(|c: char| c.is_ascii_digit());
    let stem = if stem.is_empty() { base } else { stem };
    (2..)
        .map(|k| format!("{stem}{k}"))
        .find(|n| !taken(n))
        .expect("freier Name")
}

/// Prüft einen Ressourcennamen (nicht leer, keine Pfad- und Steuerzeichen).
pub fn valid_res_name(n: &str) -> Result<(), String> {
    if n.trim().is_empty() {
        return Err(tr("err.name_empty").to_owned());
    }
    if n.chars().any(|c| {
        c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
    }) {
        return Err(tr("err.res_name_chars").to_owned());
    }
    Ok(())
}

/// Dateiname → vorgeschlagener Ressourcenname (ohne Endung).
pub fn name_from_file(file: &str) -> String {
    match file.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem.to_owned(),
        _ => file.to_owned(),
    }
}

/// Bilddatei (PNG, JPEG, BMP) als PARGB-Fläche lesen.
pub fn decode_image(data: &[u8]) -> Result<Surface, String> {
    let fail = |e: String| trf("err.image", &[("error", &e)]);
    if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        let img = jam_render::decode_png(data).map_err(|e| fail(e.to_string()))?;
        return Surface::from_rgba(img.width, img.height, &img.data)
            .ok_or_else(|| fail(tr("err.too_big").into()));
    }
    if data.starts_with(&[0xFF, 0xD8, 0xFF]) {
        let mut dec = jpeg_decoder::Decoder::new(std::io::Cursor::new(data));
        // H2: Abmessungen prüfen, bevor der Dekoder Speicher anfordert
        dec.read_info().map_err(|e| fail(e.to_string()))?;
        let i = dec.info().ok_or_else(|| fail("JPEG".into()))?;
        if !jam_render::decode_size_ok(u32::from(i.width), u32::from(i.height)) {
            return Err(fail(tr("err.too_big").into()));
        }
        let px = dec.decode().map_err(|e| fail(e.to_string()))?;
        let info = dec.info().ok_or_else(|| fail("JPEG".into()))?;
        let (w, h) = (u32::from(info.width), u32::from(info.height));
        let rgba: Vec<u8> = match info.pixel_format {
            jpeg_decoder::PixelFormat::RGB24 => px
                .as_chunks::<3>()
                .0
                .iter()
                .flat_map(|p| [p[0], p[1], p[2], 255])
                .collect(),
            jpeg_decoder::PixelFormat::L8 => px.iter().flat_map(|&v| [v, v, v, 255]).collect(),
            jpeg_decoder::PixelFormat::L16 => px
                .as_chunks::<2>()
                .0
                .iter()
                .flat_map(|p| [p[0], p[0], p[0], 255])
                .collect(),
            jpeg_decoder::PixelFormat::CMYK32 => px
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(|p| {
                    // Adobe-CMYK (invertiert gespeichert): Kanal · K / 255
                    let k = u16::from(p[3]);
                    let f = |c: u8| ((u16::from(c) * k + 127) / 255) as u8;
                    [f(p[0]), f(p[1]), f(p[2]), 255]
                })
                .collect(),
        };
        if rgba.len() as u64 != u64::from(w) * u64::from(h) * 4 {
            return Err(fail("JPEG".into()));
        }
        return Surface::from_rgba(w, h, &rgba).ok_or_else(|| fail(tr("err.too_big").into()));
    }
    if data.starts_with(b"BM") {
        let b = decode_bmp(data).map_err(|e| fail(e.to_string()))?;
        return Surface::from_data(b.width, b.height, b.data)
            .ok_or_else(|| fail(tr("err.too_big").into()));
    }
    Err(tr("err.unknown_format").to_owned())
}

/// PARGB-Fläche als `ACLIMG32` (neues Bild: ein Einzelbild, Stretch, 96 dpi, komprimiert).
pub fn image_resource(s: &Surface) -> Result<Vec<u8>, String> {
    let data = s.data().to_vec();
    let img = SkinImage {
        source: ImageFormat::Aclimg32,
        version: 1,
        pixels: Some(Pixels {
            format: Pixels::detect_format(&data),
            width: s.width(),
            height: s.height(),
            data,
            compressed: true,
        }),
        layout: Some(Layout {
            orientation: Orientation::Horizontal,
            frame_count: 1,
            ..Layout::default()
        }),
        draw: Some(Draw::for_new_image(
            Margins::default(),
            false,
            StretchMode::Stretch,
        )),
        fram: None,
        ifam: None,
        xdpi: Some(96),
        legacy: None,
        extra_chunks: Vec::new(),
        chunk_order: Vec::new(),
    };
    write_aclimg32(&img).map_err(|e| e.to_string())
}

/// Datei importieren: Art aus dem Inhalt (Signatur), Name aus dem Dateinamen.
pub fn import_bytes(file: &str, data: &[u8]) -> Result<Imported, String> {
    let name = name_from_file(file);
    let mut source = None;
    let (kind, data) = if data.starts_with(b"ACLIMG32") {
        read_image(data).map_err(|e| trf("err.image", &[("error", &e.to_string())]))?;
        (ResourceKind::Image, data.to_vec())
    } else if data.starts_with(b"\x89PNG")
        || data.starts_with(&[0xFF, 0xD8, 0xFF])
        || data.starts_with(b"BM")
    {
        let s = decode_image(data)?;
        (ResourceKind::Image, image_resource(&s)?)
    } else if data.starts_with(&[0, 1, 0, 0]) || data.starts_with(b"true") {
        let ok = ttf_parser::Face::parse(data, 0).is_ok();
        if !ok {
            return Err(tr("err.font").to_owned());
        }
        (ResourceKind::Font, data.to_vec())
    } else if data.starts_with(b"OTTO") {
        return Err(tr("err.font_cff").to_owned());
    } else if data.starts_with(b"ttcf") {
        return Err(tr("err.font_collection").to_owned());
    } else if data.starts_with(b"FSXMLBIN") {
        read_fsxml(data).map_err(|e| trf("err.script", &[("error", &e.to_string())]))?;
        (ResourceKind::Script, data.to_vec())
    } else if let Some(text) = script_text(file, data) {
        let bin = jam_skin_format::script::source::compile_fsxml(&text).map_err(|e| {
            trf(
                "err.script_compile",
                &[
                    ("line", &e.line.to_string()),
                    ("column", &e.column.to_string()),
                    ("error", &e.message),
                ],
            )
        })?;
        source = Some(text);
        (ResourceKind::Script, bin)
    } else {
        return Err(tr("err.unknown_format").to_owned());
    };
    valid_res_name(&name)?;
    Ok(Imported {
        kind,
        name,
        data,
        source,
    })
}

/// Skript-Quelltext: UTF-8 (BOM erlaubt) mit Endung `.pas` oder `.script`.
fn script_text(file: &str, data: &[u8]) -> Option<String> {
    let lower = file.to_lowercase();
    if ![".pas", ".script"].iter().any(|e| lower.ends_with(e)) {
        return None;
    }
    let data = data.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(data);
    std::str::from_utf8(data)
        .ok()
        .map(|s| s.replace("\r\n", "\n"))
}

/// Kann `new` den Inhalt einer Ressource der Art `old` ersetzen?
pub fn replace_compatible(old: ResourceKind, new: ResourceKind) -> bool {
    name_group(old) == name_group(new) && old != ResourceKind::ImageSet
}

/// Dateiendung beim Export (`png`: Bilder als PNG).
pub fn export_extension(kind: ResourceKind, png: bool) -> &'static str {
    match kind {
        ResourceKind::Image | ResourceKind::Bitmap if png => "png",
        ResourceKind::Image => "img",
        ResourceKind::Bitmap => "bmp",
        ResourceKind::Font => "ttf",
        ResourceKind::Script => "script",
        ResourceKind::Language => "lng",
        ResourceKind::ImageSet | ResourceKind::Layout => "xml",
        _ => "bin",
    }
}

/// Dateiname für den Export (Pfadzeichen ersetzt, Endung angehängt, falls sie fehlt).
pub fn export_file_name(r: &Resource, png: bool) -> String {
    let ext = export_extension(r.kind, png);
    let safe: String = r
        .name
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '_'
            } else {
                c
            }
        })
        .collect();
    let safe = if safe.trim().is_empty() {
        "resource".to_owned()
    } else {
        safe
    };
    if safe.to_lowercase().ends_with(&format!(".{ext}")) {
        safe
    } else {
        format!("{safe}.{ext}")
    }
}

/// Bild einer Ressource als PARGB-Fläche (alle Einzelbilder).
pub fn resource_surface(r: &Resource) -> Option<Surface> {
    match r.kind {
        ResourceKind::Image => {
            let px = read_image(&r.data).ok()?.pixels?;
            Surface::from_data(px.width, px.height, px.data)
        }
        ResourceKind::Bitmap => {
            let b = decode_bmp(&r.data).ok()?;
            Surface::from_data(b.width, b.height, b.data)
        }
        _ => None,
    }
}

/// Inhalt für den Export: Bilder als PNG (ohne Vormultiplikation) oder unverändert; Layouts und
/// Bildbeschreibungen als Text-XML; alles andere unverändert.
pub fn export_bytes(r: &Resource, png: bool) -> Result<Vec<u8>, String> {
    match r.kind {
        ResourceKind::Image | ResourceKind::Bitmap if png => {
            let s = resource_surface(r).ok_or_else(|| tr("err.no_pixels").to_owned())?;
            jam_render::encode_png(s.width(), s.height(), &s.to_rgba()).map_err(|e| e.to_string())
        }
        ResourceKind::ImageSet | ResourceKind::Layout => {
            let (_, doc) = read_any(&r.data).map_err(|e| e.to_string())?;
            let root = doc
                .roots
                .first()
                .ok_or_else(|| tr("err.no_pixels").to_owned())?;
            Ok(write_text_xml(root).into_bytes())
        }
        _ => Ok(r.data.clone()),
    }
}

/// Pascal-Zeichenkettenliteral (`'It''s'`, auch mit `#13`-Zeichen) → Text.
pub fn pascal_literal(text: &str) -> Option<String> {
    let mut out = String::new();
    let mut rest = text.trim();
    if rest.is_empty() {
        return None;
    }
    while !rest.is_empty() {
        if let Some(r) = rest.strip_prefix('\'') {
            let mut end = None;
            let b: Vec<char> = r.chars().collect();
            let mut i = 0;
            while i < b.len() {
                if b[i] == '\'' {
                    if b.get(i + 1) == Some(&'\'') {
                        out.push('\'');
                        i += 2;
                        continue;
                    }
                    end = Some(i);
                    break;
                }
                out.push(b[i]);
                i += 1;
            }
            let end = end?;
            rest = &r[b[..=end].iter().map(|c| c.len_utf8()).sum::<usize>()..];
        } else {
            let r = rest.strip_prefix('#')?;
            let n = r.find(|c: char| !c.is_ascii_digit()).unwrap_or(r.len());
            out.push(char::from_u32(r[..n].parse().ok()?)?);
            rest = &r[n..];
        }
    }
    Some(out)
}

/// Zeichenkettenliterale aller Skripte (Knoten `string`).
pub fn script_literals(skin: &Skin) -> Vec<String> {
    fn walk(n: &Node, out: &mut Vec<String>) {
        if n.name == "string" {
            if let Some(v) = n.text().and_then(pascal_literal) {
                if !out.contains(&v) {
                    out.push(v);
                }
            }
        }
        for c in &n.children {
            walk(c, out);
        }
    }
    let mut out = Vec::new();
    for r in skin
        .resources
        .iter()
        .filter(|r| r.kind == ResourceKind::Script)
    {
        if let Ok(root) = read_fsxml(&r.data) {
            walk(&root, &mut out);
        }
    }
    out
}

/// DPI-Endungen der Bildnamen (`skin-container-acs5.md`, Namen `*.Skin-120` …).
pub const DPI_SUFFIXES: [&str; 3] = ["-120", "-144", "-192"];

/// Grund, warum eine ungenutzte Ressource trotzdem genutzt sein kann (Rückfrage 352):
/// Sprachdateien lädt die Engine immer; ein Skript mit dem Namen eines Formulars ist dessen
/// Formularskript; DPI-Varianten `Name-120/-144/-192` gehören zu `Name`; Bild und
/// Bildbeschreibung gleichen Namens gehören zusammen; Skripte können Namen als Text nennen;
/// Namen der Form `Skin.Fonts.*` sind Ressourcen-IDs (`skin-object-model.md` §3), die über
/// das Ressourcen-Repository angesprochen werden können (Antwort zu Rückfrage 352).
pub fn possibly_used(
    skin: &Skin,
    index: usize,
    forms: &[String],
    literals: &[String],
) -> Option<String> {
    let r = skin.resources.get(index)?;
    let lname = r.name.to_lowercase();
    match r.kind {
        ResourceKind::Language => return Some(tr("why.language").to_owned()),
        ResourceKind::Script if forms.iter().any(|f| f.eq_ignore_ascii_case(&r.name)) => {
            return Some(tr("why.form_script").to_owned())
        }
        ResourceKind::Unknown(_) | ResourceKind::Unclassified => {
            return Some(tr("why.unknown").to_owned())
        }
        _ => {}
    }
    if lname.starts_with("skin.fonts.") {
        return Some(tr("why.resource_id").to_owned());
    }
    if name_group(r.kind) == 1 {
        for s in DPI_SUFFIXES {
            if let Some(base) = lname.strip_suffix(s) {
                if let Some(o) = skin
                    .resources
                    .iter()
                    .find(|o| name_group(o.kind) == 1 && o.name.to_lowercase() == base)
                {
                    return Some(trf("why.dpi", &[("base", &o.name)]));
                }
            }
        }
        let pair = skin.resources.iter().enumerate().any(|(i, o)| {
            i != index
                && name_group(o.kind) == 1
                && o.kind != r.kind
                && o.name.eq_ignore_ascii_case(&r.name)
        });
        if pair {
            return Some(tr("why.pair").to_owned());
        }
    }
    literals
        .iter()
        .map(|l| l.trim())
        .find(|l| {
            l.chars().count() >= 3
                && (lname.contains(&l.to_lowercase()) || l.to_lowercase().contains(&lname))
        })
        .map(|l| trf("why.script", &[("text", l)]))
}

/// Eine geänderte Stelle beim Umbenennen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    /// Dokument (Formular- bzw. Ressourcenname)
    pub doc: String,
    /// Element (Name, Verweis oder Klasse), falls bekannt
    pub element: Option<String>,
    /// Eigenschaftspfad
    pub property: String,
}

impl Place {
    pub fn label(&self) -> String {
        match &self.element {
            Some(e) => format!("{} / {} / {}", self.doc, e, self.property),
            None => format!("{} / {}", self.doc, self.property),
        }
    }
}

/// Verweise in einem Dokument ändern: Attribute `value`/`link` von `property`-Elementen, die
/// auf `old` zeigen (wie die Rückverweise), werden zu `new`.
fn rename_in(
    e: &mut Element,
    owner: Option<&str>,
    path: &str,
    old: &str,
    new: &str,
    doc: &str,
    out: &mut Vec<Place>,
) {
    let own = match e.name.as_str() {
        "item" | "control" | "provider" | "form" => e
            .get_attr("name")
            .or_else(|| e.get_attr("link"))
            .or_else(|| e.get_attr("class"))
            .map(str::to_owned),
        _ => None,
    };
    let owner_s = own.or_else(|| owner.map(str::to_owned));
    let mut child_path = path.to_owned();
    if e.name == "property" {
        let name = e.get_attr("name").unwrap_or("?").to_owned();
        child_path = if path.is_empty() {
            name
        } else {
            format!("{path}.{name}")
        };
        for (k, v) in e.attributes.iter_mut() {
            if (k == "value" || k == "link") && refers_to(v, old) {
                *v = new.to_owned();
                out.push(Place {
                    doc: doc.to_owned(),
                    element: owner_s.clone(),
                    property: child_path.clone(),
                });
            }
        }
    } else if matches!(e.name.as_str(), "item" | "control" | "provider" | "form") {
        child_path.clear();
    } else if path.is_empty()
        && owner_s.is_none()
        && !matches!(
            e.name.as_str(),
            "properties" | "items" | "controls" | "layout" | "skin" | "forms" | "providers"
        )
    {
        // Gruppen des Schemas (`misc`, `menu` …) als Pfadanfang, wie die Rückverweise
        child_path = e.name.clone();
    }
    for c in e.children.iter_mut() {
        rename_in(c, owner_s.as_deref(), &child_path, old, new, doc, out);
    }
}

/// Umbenennen von Ressource `index` in `new` mit Verweis-Korrektur in allen Layouts,
/// Bildbeschreibungen und im Schema. Schriften werden über den Familiennamen verwiesen
/// (keine Änderung). Ergebnis: Änderungen und geänderte Stellen.
pub fn rename(skin: &Skin, index: usize, new: &str) -> Result<(Vec<Change>, Vec<Place>), String> {
    valid_res_name(new)?;
    let r = skin.resources.get(index).ok_or("")?;
    if let Some(i) = name_taken(skin, r.kind, new, Some(index)) {
        if i != index {
            return Err(trf("err.name_taken", &[("name", new)]));
        }
    }
    let old = r.name.clone();
    let mut changes = vec![Change {
        index,
        before: Some(r.clone()),
        after: Some(Resource {
            name: new.to_owned(),
            ..r.clone()
        }),
    }];
    let mut places = Vec::new();
    if matches!(
        r.kind,
        ResourceKind::Font | ResourceKind::Layout | ResourceKind::Language
    ) {
        return Ok((changes, places));
    }
    for (i, d) in skin.resources.iter().enumerate() {
        if !matches!(d.kind, ResourceKind::Layout | ResourceKind::ImageSet) || i == index {
            continue;
        }
        let Some((enc, mut root)) = edit::read_doc(&d.data) else {
            continue;
        };
        let before = places.len();
        rename_in(&mut root, None, "", &old, new, &d.name, &mut places);
        if places.len() > before {
            let data = edit::write_doc(enc, &root)?;
            changes.push(Change {
                index: i,
                before: Some(d.clone()),
                after: Some(Resource { data, ..d.clone() }),
            });
        }
    }
    Ok((changes, places))
}

/// Stellen, die nur gemeldet werden: Skripte, deren Text den alten Namen nennt, und ein
/// Formularskript, das seinen Namen verliert.
pub fn rename_notes(skin: &Skin, index: usize, forms: &[String]) -> Vec<String> {
    let Some(r) = skin.resources.get(index) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if r.kind == ResourceKind::Font {
        out.push(tr("note.font_family").to_owned());
    }
    if r.kind == ResourceKind::Script && forms.iter().any(|f| f.eq_ignore_ascii_case(&r.name)) {
        out.push(trf("note.form_script", &[("name", &r.name)]));
    }
    let lname = r.name.to_lowercase();
    for s in skin
        .resources
        .iter()
        .filter(|s| s.kind == ResourceKind::Script)
    {
        let Ok(root) = read_fsxml(&s.data) else {
            continue;
        };
        let mut lits = Vec::new();
        collect_lits(&root, &mut lits);
        if lits.iter().any(|l| l.to_lowercase().contains(&lname)) {
            out.push(trf(
                "note.script",
                &[("script", &s.name), ("name", &r.name)],
            ));
        }
    }
    out
}

fn collect_lits(n: &Node, out: &mut Vec<String>) {
    if n.name == "string" {
        if let Some(v) = n.text().and_then(pascal_literal) {
            out.push(v);
        }
    }
    for c in &n.children {
        collect_lits(c, out);
    }
}

/// Änderungen zum Löschen der Ressourcen `indices` (absteigend, damit die Indizes stimmen).
pub fn delete_changes(skin: &Skin, indices: &[usize]) -> Vec<Change> {
    let mut v: Vec<usize> = indices
        .iter()
        .copied()
        .filter(|&i| i < skin.resources.len())
        .collect();
    v.sort_unstable();
    v.dedup();
    v.into_iter()
        .rev()
        .map(|i| Change {
            index: i,
            before: Some(skin.resources[i].clone()),
            after: None,
        })
        .collect()
}

#[cfg(test)]
pub mod testdata;
#[cfg(test)]
mod tests;
