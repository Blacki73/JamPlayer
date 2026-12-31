//! Umwandlung alter Skins (ACS3 Variante B, ACS4) in das ACS5-Modell.
//!
//! Grundlage: `docs/spec/skin-migration.md` v0.4. Umgesetzt sind §1 (Kompatibilitätsstufe), §2
//! (Namen ohne Endung, Typen, Sortierung, Verweise), §3 (Dokumente als Text-XML), §4.1–§4.7
//! (Regeln für Layout- und Schema-Dokumente, §4.8 Offsets → Bild, ohne die [UNBESTÄTIGT]-Teile) und §5 (Bilder nach
//! ACLIMG32). AIMP-eigene Ergänzungen und Vorgabewerte (§6) werden **nicht** eingefügt.
//!
//! Stufe 1: ACS3 Variante A nach `skin-legacy-aimp2.md` (Modul [`crate::legacy`]); ACS2 wird
//! abgelehnt ([`STAGE1_MESSAGE`], §7).

use std::collections::HashMap;

use crate::container::{
    compatibility_mode_of, fold_ci, sniff, strip_extension, ContainerFormat, DataFormat, Resource,
    ResourceIndex, ResourceKind, Skin,
};
use crate::error::{Error, Result, Warning};
use crate::image::{
    read_image, read_image_header, write_aclimg32, ContentOffsets, ImageFormat, LegacyHeader,
};
use crate::xml::{read_any, write_text_xml_fragment, Element};

/// Meldung für Skins der Stufe 1 (`skin-migration.md` §7).
pub const STAGE1_MESSAGE: &str = "Skin der AIMP2-Generation, noch nicht unterstützt";

/// Ergebnis der Umwandlung.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Migrated {
    /// Umgewandelter Skin (Format ACS5, `compatibility_mode` = Stufe der Quelle).
    pub skin: Skin,
    /// Nicht fatale Auffälligkeiten (z. B. nicht lesbare Dokumente, doppelte Namen).
    pub warnings: Vec<Warning>,
}

/// TColor `0x00BBGGRR` → ARGB `0xAARRGGBB` (`skin-migration.md` §4.5).
pub fn tcolor_to_argb(tcolor: u32, alpha: u8) -> u32 {
    let r = tcolor & 0xFF;
    let g = (tcolor >> 8) & 0xFF;
    let b = (tcolor >> 16) & 0xFF;
    (u32::from(alpha) << 24) | (r << 16) | (g << 8) | b
}

/// Liest einen Farbwert (vorzeichenlos oder vorzeichenbehaftet, modulo 2³²) und meldet, ob er als
/// `TColor` gilt (0 ≤ Wert < 2²⁴). `None` = keine Ganzzahl.
pub fn parse_color(value: &str) -> Option<(u32, bool)> {
    let v: i64 = value.trim().parse().ok()?;
    if !(-(1i64 << 31)..(1i64 << 32)).contains(&v) {
        return None;
    }
    Some((v as u32, (0..(1i64 << 24)).contains(&v)))
}

/// Delphi-Sonderwert `clNone` (§4.5, v0.3): wird zu 0 (ganz durchsichtig).
pub const CL_NONE: u32 = 0x1FFF_FFFF;

/// Wandelt einen `TColor`-Wert in ARGB um; ARGB-Werte und Nicht-Zahlen bleiben (`None`).
/// `clNone` → 0; andere Delphi-Sonderwerte (0x1F000000 … 0x1FFFFFFE) bleiben mit Warnung.
/// `signed` wählt die Schreibweise (§4.5).
fn convert_color(value: &str, alpha: u8, signed: bool, ctx: &mut Ctx<'_>) -> Option<String> {
    let (c, is_tcolor) = parse_color(value)?;
    if c == CL_NONE {
        return Some("0".to_owned());
    }
    if (0x1F00_0000..CL_NONE).contains(&c) {
        ctx.warn(format!(
            "Farbe {value}: Delphi-Sonderwert ohne Regel, unverändert übernommen"
        ));
        return None;
    }
    if !is_tcolor {
        return None;
    }
    let argb = tcolor_to_argb(c, alpha);
    Some(if signed {
        (argb as i32).to_string()
    } else {
        argb.to_string()
    })
}

/// Eigenschaften eines Bildes, die für die Regeln gebraucht werden.
#[derive(Debug, Clone, Copy)]
struct ImageInfo {
    frame_count: u32,
    legacy: Option<LegacyHeader>,
}

struct Ctx<'a> {
    stage: u8,
    skin: &'a Skin,
    /// Nachschlagetabelle der Quelle (H5b)
    index: ResourceIndex,
    /// Originalname (klein) → Bildinfo.
    images: HashMap<String, ImageInfo>,
    /// Originalname (klein) → Name ohne Endung, nur wo verschieden.
    refs: HashMap<String, String>,
    warnings: Vec<Warning>,
    resource: String,
    /// §4.8: Originalname des Bildes (klein) → Content Offsets (l, t, r, b) und Element.
    offsets: HashMap<String, ([i32; 4], String)>,
}

impl Ctx<'_> {
    fn image(&self, reference: &str) -> Option<ImageInfo> {
        let r = self
            .index
            .resolve(self.skin, Some(ResourceKind::Image), reference)?;
        self.images.get(&r.name.to_lowercase()).copied()
    }

    fn warn(&mut self, msg: impl Into<String>) {
        let w = Warning::new(Some(&self.resource), msg);
        self.warnings.push(w);
    }
}

/// Wandelt einen Skin der Stufe 2 oder 4 in das ACS5-Modell um (`skin-migration.md` §2–§5).
///
/// ACS5-Skins werden unverändert zurückgegeben. ACS3 Variante A (Stufe 1) wandelt
/// [`crate::legacy`] um; ACS2 ergibt
/// [`Error::Unsupported`] mit [`STAGE1_MESSAGE`].
pub fn migrate_skin(skin: &Skin) -> Result<Migrated> {
    let stage = match compatibility_mode_of(skin.format) {
        None => {
            return Ok(Migrated {
                skin: skin.clone(),
                warnings: Vec::new(),
            })
        }
        Some(1) if skin.format == ContainerFormat::Acs3A => {
            return crate::legacy::migrate_acs3a(skin)
        }
        Some(1) => return Err(Error::Unsupported(STAGE1_MESSAGE.into())),
        Some(s) => s,
    };
    let mut ctx = Ctx {
        stage,
        skin,
        index: ResourceIndex::new(skin),
        images: HashMap::new(),
        refs: HashMap::new(),
        warnings: Vec::new(),
        resource: String::new(),
        offsets: HashMap::new(),
    };
    for r in &skin.resources {
        let stem = strip_extension(&r.name);
        if stem != r.name {
            ctx.refs.insert(r.name.to_lowercase(), stem.to_owned());
        }
        if r.kind == ResourceKind::Image {
            // H5b: nur Kopfdaten (Einzelbilder, alter Kopf), Pixel bleiben gepackt
            if let Ok(img) = read_image_header(&r.data) {
                ctx.images.insert(
                    r.name.to_lowercase(),
                    ImageInfo {
                        frame_count: img.frame_count(),
                        legacy: img.legacy,
                    },
                );
            }
        }
    }
    // Dokumente lesen (Typ 3); nicht lesbare bleiben unverändert.
    let mut docs: Vec<Option<Vec<Element>>> = Vec::with_capacity(skin.resources.len());
    for r in &skin.resources {
        if r.kind != ResourceKind::Layout {
            docs.push(None);
            continue;
        }
        match read_any(&r.data) {
            Ok((_, doc)) => docs.push(Some(doc.roots)),
            Err(e) => {
                ctx.warnings.push(Warning::new(
                    Some(&r.name),
                    format!("Dokument nicht lesbar, unverändert übernommen: {e}"),
                ));
                docs.push(None);
            }
        }
    }

    // §4.8 (nur Stufe 2): Offsets der Elemente vor der Umwandlung einsammeln.
    if stage == 2 {
        for (r, doc) in skin.resources.iter().zip(&docs) {
            if let Some(roots) = doc {
                ctx.resource = r.name.clone();
                for root in roots {
                    collect_offsets(root, &mut ctx);
                }
            }
        }
    }

    let mut schema_seen = false;
    let mut out: Vec<Resource> = Vec::with_capacity(skin.resources.len());
    // (Art, Name ohne Groß-/Kleinschreibung) schon ausgegeben (H5b: statt Suche je Ressource)
    let mut seen: std::collections::HashSet<(ResourceKind, String)> =
        std::collections::HashSet::with_capacity(skin.resources.len());
    for (r, doc) in skin.resources.iter().zip(docs) {
        ctx.resource = r.name.clone();
        let kind = match r.kind {
            ResourceKind::Unclassified
                if sniff(&r.data) == DataFormat::Bmp || r.name.to_lowercase().ends_with(".bmp") =>
            {
                ResourceKind::Bitmap
            }
            k => k,
        };
        let name = strip_extension(&r.name).to_owned();
        let data = match (kind, doc) {
            (ResourceKind::Layout, Some(mut roots)) => {
                for root in &mut roots {
                    if root.name == "skin" {
                        schema_seen = true;
                        migrate_schema_root(root, &mut ctx);
                    }
                    walk(root, &mut ctx);
                }
                write_text_xml_fragment(&roots).into_bytes()
            }
            (ResourceKind::Image, _) => convert_image(r, &mut ctx),
            _ => r.data.clone(),
        };
        if !seen.insert((kind, fold_ci(&name))) {
            ctx.warn(format!(
                "Name „{name}“ nach Entfernen der Endung doppelt, Ressource weggelassen"
            ));
            continue;
        }
        out.push(Resource { kind, name, data });
    }
    if !schema_seen {
        ctx.resource.clear();
        ctx.warnings.push(Warning::new(
            None,
            "kein Schema-Dokument (Wurzel `skin`), CompatibilityMode nicht vermerkt",
        ));
    }
    // Nach Typ sortieren, innerhalb eines Typs Reihenfolge der Quelle (§2).
    out.sort_by_key(|r| r.kind.code().map_or(256, u16::from));
    Ok(Migrated {
        skin: Skin {
            format: ContainerFormat::Acs5,
            compatibility_mode: Some(stage),
            // Ursprungsformat durchreichen (BUG-005)
            source_format: Some(skin.source_format.unwrap_or(skin.format)),
            info: skin.info.clone(),
            resources: out,
        },
        warnings: ctx.warnings,
    })
}

/// ASEIMG32/MySknImg → ACLIMG32 (`skin-image-formats.md` §6); ACLIMG32 bleibt bytegleich,
/// außer es fehlt `ifam` (Antwort 569: die Umwandlung schreibt `ifam` wie die Referenz,
/// [`SkinImage::reference_ifam`]) oder §4.8 setzt Content Offsets.
fn convert_image(r: &Resource, ctx: &mut Ctx<'_>) -> Vec<u8> {
    match sniff(&r.data) {
        DataFormat::Aseimg32 => {}
        DataFormat::Aclimg32 => {
            let data = apply_offsets_aclimg(r, ctx);
            return with_reference_ifam(data);
        }
        // MySknImg gehört zu Stufe 1 (abgelehnt); die Abbildung in Spec §6 ist nur informativ.
        DataFormat::MySknImg => ctx.warn(
            "MySknImg in Stufe 2/4 unerwartet; Umwandlung nach der informativen Regel (Spec §6)",
        ),
        _ => return r.data.clone(),
    }
    let offsets = ctx.offsets.get(&r.name.to_lowercase()).map(|(o, _)| *o);
    let converted = read_image(&r.data).and_then(|img| {
        debug_assert!(img.source != ImageFormat::Aclimg32);
        let mut c = img.to_aclimg32();
        // Antwort 569: `ifam` wie die Referenz (`fram` bleibt, §5)
        c.ifam = Some(c.reference_ifam());
        if let (Some([left, top, right, bottom]), Some(l)) = (offsets, c.layout.as_mut()) {
            l.content_offsets = ContentOffsets {
                left,
                top,
                right,
                bottom,
            };
        }
        write_aclimg32(&c)
    });
    match converted {
        Ok(d) => d,
        Err(e) => {
            ctx.warn(format!(
                "Bild nicht umwandelbar, unverändert übernommen: {e}"
            ));
            r.data.clone()
        }
    }
}

/// Antwort 569: ACLIMG32 ohne `ifam` bekommt es wie von der Referenz; mit `ifam` bleibt es
/// unverändert (bytegleich).
fn with_reference_ifam(data: Vec<u8>) -> Vec<u8> {
    let Ok(mut img) = read_image(&data) else {
        return data;
    };
    if img.ifam.is_some() {
        return data;
    }
    img.ifam = Some(img.reference_ifam());
    write_aclimg32(&img).unwrap_or(data)
}

/// §4.8 für ein bereits vorhandenes ACLIMG32: B nur setzen, wenn es noch 0 ist; sonst Warnung.
/// Ohne Offsets bleibt das Bild bytegleich.
fn apply_offsets_aclimg(r: &Resource, ctx: &mut Ctx<'_>) -> Vec<u8> {
    let Some(([left, top, right, bottom], obj)) = ctx.offsets.get(&r.name.to_lowercase()).cloned()
    else {
        return r.data.clone();
    };
    let new = ContentOffsets {
        left,
        top,
        right,
        bottom,
    };
    let Ok(mut img) = read_image(&r.data) else {
        return r.data.clone();
    };
    let Some(l) = img.layout.as_mut() else {
        return r.data.clone();
    };
    if l.content_offsets == new {
        return r.data.clone();
    }
    if l.content_offsets != ContentOffsets::default() {
        ctx.warn(format!(
            "Content Offsets des Bildes schon gesetzt, Werte von „{obj}“ nicht übernommen"
        ));
        return r.data.clone();
    }
    l.content_offsets = new;
    write_aclimg32(&img).unwrap_or_else(|_| r.data.clone())
}

/// §4.8: `SkinThumbOffsets` an `ScrollBar`/`ScrollBarVertical` → Bild aus `SkinThumb`;
/// `ContentOffsets` an `CoverArtDisplay` → Bild aus `Skin`. Bei abweichenden Werten für dasselbe
/// Bild gilt das erste Element (Warnung).
fn collect_offsets(el: &Element, ctx: &mut Ctx<'_>) {
    if matches!(el.name.as_str(), "item" | "control") {
        let class = el.get_attr("class").unwrap_or_default();
        let pair = if is(class, "ScrollBar") || is(class, "ScrollBarVertical") {
            Some(("SkinThumbOffsets", "SkinThumb"))
        } else if is(class, "CoverArtDisplay") {
            Some(("ContentOffsets", "Skin"))
        } else {
            None
        };
        if let Some((offs_prop, img_prop)) = pair {
            let obj = el.get_attr("name").unwrap_or(class).to_owned();
            if let (Some(v), Some(img)) = (prop_value(el, offs_prop), prop_value(el, img_prop)) {
                let parsed: Vec<i32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                let target = ctx
                    .index
                    .resolve(ctx.skin, Some(ResourceKind::Image), img)
                    .map(|r| r.name.to_lowercase());
                match (<[i32; 4]>::try_from(parsed), target) {
                    (Ok(o), Some(t)) => match ctx.offsets.get(&t) {
                        None => {
                            ctx.offsets.insert(t, (o, obj));
                        }
                        Some((prev, first)) if *prev != o => {
                            let msg = format!(
                                "{offs_prop} von „{obj}“ weicht von „{first}“ ab; das erste Element gilt"
                            );
                            ctx.warn(msg);
                        }
                        Some(_) => {}
                    },
                    (Err(_), _) => ctx.warn(format!(
                        "{offs_prop} „{v}“ von „{obj}“ ist kein Wert l,t,r,b; ignoriert"
                    )),
                    (Ok(_), None) => {}
                }
            }
        }
    }
    for c in &el.children {
        collect_offsets(c, ctx);
    }
}

fn is(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

fn prop_name(el: &Element) -> Option<&str> {
    (el.name == "property")
        .then(|| el.get_attr("name"))
        .flatten()
}

fn set_attr(el: &mut Element, name: &str, value: impl Into<String>) {
    let value = value.into();
    match el.attributes.iter_mut().find(|(k, _)| k == name) {
        Some((_, v)) => *v = value,
        None => el.attributes.push((name.to_owned(), value)),
    }
}

fn add_attr_if_missing(el: &mut Element, name: &str, value: &str) {
    if el.get_attr(name).is_none() {
        el.attributes.push((name.to_owned(), value.to_owned()));
    }
}

fn rename_attr_value(el: &mut Element, attr: &str, new: &str) {
    if let Some((_, v)) = el.attributes.iter_mut().find(|(k, _)| k == attr) {
        *v = new.to_owned();
    }
}

fn new_prop(name: &str, value: &str) -> Element {
    Element::new("property")
        .attr("name", name)
        .attr("value", value)
}

/// Index des Unterelements `property` mit diesem Namen (ohne Groß-/Kleinschreibung).
fn find_prop(parent: &Element, name: &str) -> Option<usize> {
    parent
        .children
        .iter()
        .position(|c| prop_name(c).is_some_and(|n| is(n, name)))
}

/// `properties`-Kind eines Objekts (wird bei Bedarf vorn angelegt).
fn properties_mut(obj: &mut Element) -> &mut Element {
    let i = match obj.children.iter().position(|c| c.name == "properties") {
        Some(i) => i,
        None => {
            obj.children.insert(0, Element::new("properties"));
            0
        }
    };
    &mut obj.children[i]
}

fn properties(obj: &Element) -> Option<&Element> {
    obj.children.iter().find(|c| c.name == "properties")
}

fn prop_value<'a>(obj: &'a Element, name: &str) -> Option<&'a str> {
    let props = properties(obj)?;
    props.children[find_prop(props, name)?].get_attr("value")
}

fn has_prop(obj: &Element, name: &str) -> bool {
    properties(obj).is_some_and(|p| find_prop(p, name).is_some())
}

/// Benennt eine Eigenschaft um (falls vorhanden und das Ziel noch fehlt).
fn rename_prop(props: &mut Element, old: &str, new: &str) {
    if find_prop(props, new).is_some() {
        return;
    }
    if let Some(i) = find_prop(props, old) {
        set_attr(&mut props.children[i], "name", new);
    }
}

/// Wandelt den `value` einer Eigenschaft um (TColor → ARGB, vorzeichenbehaftet).
fn convert_prop_color(props: &mut Element, name: &str, ctx: &mut Ctx<'_>) {
    if let Some(i) = find_prop(props, name) {
        let p = &mut props.children[i];
        if let Some(v) = p
            .get_attr("value")
            .map(str::to_owned)
            .and_then(|v| convert_color(&v, 255, true, ctx))
        {
            set_attr(p, "value", v);
        }
    }
}

fn walk(el: &mut Element, ctx: &mut Ctx<'_>) {
    // Verweise ohne Endung (§2): nur Werte, die genau einem Ressourcennamen mit Endung entsprechen.
    for (k, v) in &mut el.attributes {
        if k == "name" || k == "class" {
            continue;
        }
        if let Some(s) = ctx.refs.get(&v.to_lowercase()) {
            *v = s.clone();
        }
    }
    if let Some(t) = &mut el.text {
        if let Some(s) = ctx.refs.get(&t.to_lowercase()) {
            *t = s.clone();
        }
    }
    if el.name == "localizations" {
        if let Some((_, v)) = el.attributes.iter_mut().find(|(k, _)| k == "default") {
            *v = strip_extension(v).to_owned();
        }
    }
    if el.name == "link" {
        migrate_link(el);
    }
    if let Some(name) = prop_name(el).map(str::to_owned) {
        if is(&name, "Shadow") {
            migrate_shadow(el, ctx);
        } else if is(&name, "Resources") {
            convert_prop_color(el, "BackgroundColor", ctx);
            if ctx.stage == 2 {
                rename_prop(el, "Skin", "Background");
                rename_prop(el, "SkinMarks", "ItemMarks");
                rename_prop(el, "SkinSwitches", "ItemSwitches");
            }
        }
    }
    // §4.7 v0.5: Stilgruppen der Listen-Elemente (`control link="MLTable"` u. a., auch mit Klasse)
    if matches!(el.name.as_str(), "item" | "control") {
        migrate_list_styles(el);
    }
    if matches!(el.name.as_str(), "item" | "control") && el.get_attr("class").is_some() {
        migrate_object(el, ctx);
    } else if el.name == "control"
        && el.get_attr("class").is_none()
        && el.get_attr("link").is_some_and(|l| is(l, "PlaylistSearch"))
    {
        migrate_quick_search(el, ctx);
    }
    for c in &mut el.children {
        walk(c, ctx);
    }
}

/// §4.6: Binding-Quelle `prvSleepTime` → `prvScheduler`; `SourcePin="Scrolling"` →
/// `"Viewport"` bei jeder Verknüpfung (v0.2).
fn migrate_link(el: &mut Element) {
    if el.get_attr("SourcePin").is_some_and(|p| is(p, "Scrolling")) {
        rename_attr_value(el, "SourcePin", "Viewport");
    }
    let Some(src) = el.get_attr("Source").map(str::to_owned) else {
        return;
    };
    let (head, tail) = match src.split_once('.') {
        Some((h, t)) => (h, Some(t)),
        None => (src.as_str(), None),
    };
    if is(head, "prvSleepTime") {
        let new = match tail {
            Some(t) => format!("prvScheduler.{t}"),
            None => "prvScheduler".to_owned(),
        };
        rename_attr_value(el, "Source", &new);
    }
}

/// §4.5: Font-`Shadow`: `Color` mit Alpha aus `ColorAlpha` (danach entfällt `ColorAlpha`),
/// vorzeichenlose Schreibweise.
fn migrate_shadow(shadow: &mut Element, ctx: &mut Ctx<'_>) {
    let last = |c: &Element, n: &str| {
        prop_name(c).is_some_and(|p| is(p.rsplit('.').next().unwrap_or(p), n))
    };
    let alpha_idx = shadow.children.iter().position(|c| last(c, "ColorAlpha"));
    let Some(color_idx) = shadow.children.iter().position(|c| last(c, "Color")) else {
        return;
    };
    let alpha = alpha_idx
        .and_then(|i| shadow.children[i].get_attr("value"))
        .and_then(|v| v.trim().parse::<u32>().ok())
        .map_or(255, |a| a.min(255) as u8);
    let color = &mut shadow.children[color_idx];
    if let Some(v) = color
        .get_attr("value")
        .map(str::to_owned)
        .and_then(|v| convert_color(&v, alpha, false, ctx))
    {
        set_attr(color, "value", v);
    }
    if let Some(i) = alpha_idx {
        shadow.children.remove(i);
    }
}

/// §4.1 (v0.3): `<control link="PlaylistSearch">` ohne Klasse → `SearchEdit` mit Namen
/// `QuickSearchEdit`; Link `Playlist/QuickSearch → Action` vor die vorhandenen Bindings
/// (Bindings bei Bedarf angelegt); `Color` nach §4.5 (vorzeichenbehaftet).
fn migrate_quick_search(el: &mut Element, ctx: &mut Ctx<'_>) {
    set_attr(el, "class", "SearchEdit");
    set_attr(el, "name", "QuickSearchEdit");
    let p = properties_mut(el);
    let i = match find_prop(p, "Bindings") {
        Some(i) => i,
        None => {
            p.children
                .push(Element::new("property").attr("name", "Bindings"));
            p.children.len() - 1
        }
    };
    p.children[i].children.insert(
        0,
        Element::new("link")
            .attr("Source", "Playlist")
            .attr("SourcePin", "QuickSearch")
            .attr("TargetPin", "Action"),
    );
    convert_prop_color(p, "Color", ctx);
}

const LAYOUT_CLASSES: [&str; 7] = [
    "LayoutContainer",
    "LayoutTexture",
    "LayoutItem",
    "LayoutTabbedGroup",
    "LayoutScrollView",
    "LayoutSplitView",
    "LayoutDockSite",
];

fn migrate_object(obj: &mut Element, ctx: &mut Ctx<'_>) {
    let class = obj.get_attr("class").unwrap_or_default().to_owned();
    let c = class.as_str();

    // §4.2 Schreibfehler `ClipChildrens`
    if has_prop(obj, "ClipChildrens") {
        rename_prop(properties_mut(obj), "ClipChildrens", "ClipChildren");
    }
    // §4.6 / §4.5 klassenbezogen
    if is(c, "SpectrumDisplay") && properties(obj).is_some() {
        let p = properties_mut(obj);
        rename_prop(p, "PeakSegmentation", "PeakColumnsSegmentation");
        // v0.2: `PopupMenu` entfällt nur bei Stufe 2.
        if ctx.stage == 2 {
            if let Some(i) = find_prop(p, "PopupMenu") {
                p.children.remove(i);
            }
        }
        convert_prop_color(p, "Color", ctx);
        convert_prop_color(p, "PeakColor", ctx);
    }
    if is(c, "EqualizerDisplay") && properties(obj).is_some() {
        let p = properties_mut(obj);
        convert_prop_color(p, "ColorCurve", ctx);
        convert_prop_color(p, "ColorPreamp", ctx);
    }
    if is(c, "LayoutDockSite") && has_prop(obj, "ControlName") {
        // v0.2: `<property name="AllowedForms" value="X" default="X"><form name="X"/></property>`
        let p = properties_mut(obj);
        rename_prop(p, "ControlName", "AllowedForms");
        if let Some(i) = find_prop(p, "AllowedForms") {
            let af = &mut p.children[i];
            if let Some(x) = af.get_attr("value").map(str::to_owned) {
                add_attr_if_missing(af, "default", &x);
                if !af.children.iter().any(|c| c.name == "form") {
                    af.children.push(Element::new("form").attr("name", x));
                }
            }
        }
    }
    // §4.3 FramesPerState (nur Stufe 2)
    if ctx.stage == 2 && (is(c, "Button") || is(c, "Switch")) && !has_prop(obj, "FramesPerState") {
        match prop_value(obj, "Skin").map(|s| (s.to_owned(), ctx.image(s))) {
            Some((
                _,
                Some(ImageInfo {
                    frame_count,
                    legacy: Some(h),
                }),
            )) => {
                let v = h.frames_per_state(frame_count).to_string();
                properties_mut(obj)
                    .children
                    .push(new_prop("FramesPerState", &v));
            }
            Some((s, None)) => ctx.warn(format!(
                "{c}: Bild „{s}“ nicht gefunden, FramesPerState nicht ergänzt"
            )),
            _ => {}
        }
    }
    // §4.4 Zusatzattribute an `Skin` (nur Stufe 2)
    if ctx.stage == 2 {
        let extra: &[(&str, &str)] = match prop_value(obj, "Skin").and_then(|s| ctx.image(s)) {
            Some(i) if is(c, "CoverArtDisplay") && i.frame_count == 3 => {
                &[("CoverFrame", "2"), ("MaskFrame", "3"), ("MaskMode", "1")]
            }
            Some(i) if (is(c, "RunningLine") || is(c, "VisualDisplay")) && i.frame_count == 2 => {
                &[("CoverFrame", "1")]
            }
            _ => &[],
        };
        if !extra.is_empty() {
            let p = properties_mut(obj);
            if let Some(i) = find_prop(p, "Skin") {
                for (k, v) in extra {
                    add_attr_if_missing(&mut p.children[i], k, v);
                }
            }
        }
    }
    // §4.1 Klassen
    let new_class = if is(c, "SliderHorizontal") || is(c, "SliderVertical") {
        Some(if has_player_state_link(obj) {
            "SeekBar"
        } else {
            "Slider"
        })
    } else if is(c, "ScrollBarHorizontal") || is(c, "ScrollBarVertical") {
        Some("ScrollBar")
    } else if is(c, "PlaylistTabs") {
        Some("TabControl")
    } else {
        None
    };
    if let Some(nc) = new_class {
        set_attr(obj, "class", nc);
        let lower = c.to_ascii_lowercase();
        let orientation = if lower.ends_with("horizontal") {
            Some("oHorizontal")
        } else if lower.ends_with("vertical") {
            Some("oVertical")
        } else {
            None
        };
        let p = properties_mut(obj);
        if let Some(o) = orientation {
            if find_prop(p, "Orientation").is_none() {
                p.children.push(new_prop("Orientation", o));
            }
        }
        if nc == "TabControl" {
            let i = match find_prop(p, "Bindings") {
                Some(i) => i,
                None => {
                    p.children
                        .push(Element::new("property").attr("name", "Bindings"));
                    p.children.len() - 1
                }
            };
            p.children[i].children.push(
                Element::new("link")
                    .attr("Source", "prvPlaylistManager")
                    .attr("SourcePin", "Action")
                    .attr("TargetPin", "Action"),
            );
        }
    }
    // §4.1 (v0.4): vorhandene Klasse `ScrollBar` ohne `Orientation` → senkrecht
    if new_class.is_none() && is(c, "ScrollBar") && !has_prop(obj, "Orientation") {
        properties_mut(obj)
            .children
            .push(new_prop("Orientation", "oVertical"));
    }
    // §4.2 ClipChildren
    if LAYOUT_CLASSES.iter().any(|l| is(c, l)) && !has_prop(obj, "ClipChildren") {
        properties_mut(obj)
            .children
            .push(new_prop("ClipChildren", "True"));
    }
}

/// Hat das Objekt eine Binding-Verknüpfung mit der Quelle `prvPlayerState` (§4.1)?
fn has_player_state_link(obj: &Element) -> bool {
    let Some(p) = properties(obj) else {
        return false;
    };
    let Some(i) = find_prop(p, "Bindings") else {
        return false;
    };
    p.children[i].children_named("link").any(|l| {
        l.get_attr("Source").is_some_and(|s| {
            let head = s.split('.').next().unwrap_or(s);
            is(head, "prvPlayerState")
        })
    })
}

/// §4.7 v0.5: Farben der alten Listen-Stilgruppe → neue Namen am Ende der neuen Gruppe.
const LIST_STYLE_COLORS: [(&str, &str); 5] = [
    ("BorderColor", "ColorBorder"),
    ("BackgroundColor", "ColorContent"),
    ("BackgroundColorDisabled", "ColorContentDisabled"),
    ("RowColorText", "ColorText"),
    ("RowColorDisabledText", "ColorTextDisabled"),
];

/// Hängt an `target` die Farben aus `src` unter neuen Namen an ([`LIST_STYLE_COLORS`]; Wert
/// bzw. `ID` und Kinder unverändert), soweit `target` sie noch nicht hat.
fn append_list_colors(target: &mut Element, src: &Element) {
    for (new, old) in LIST_STYLE_COLORS {
        if find_prop(target, new).is_some() {
            continue;
        }
        if let Some(i) = find_prop(src, old) {
            let mut e = src.children[i].clone();
            set_attr(&mut e, "name", new);
            target.children.push(e);
        }
    }
}

/// Benennt die Gruppe `name` in `_` um (bleibt ohne Wirkung stehen) und liefert ihren Inhalt.
fn retire_group(parent: &mut Element, name: &str) -> Option<Element> {
    let i = find_prop(parent, name)?;
    set_attr(&mut parent.children[i], "name", "_");
    Some(parent.children[i].clone())
}

/// §4.7 v0.5 (Listen-Elemente in Layout-Dokumenten, beobachtet an `MusicLibraryFrame` von
/// Deep Dark): Gibt es `StyleContent`, wird die alte `Style` zu `_`, `StyleContent` zu `Style`
/// und bekommt deren Farben unter neuen Namen. In `StyleFilterBox`: `StyleButton/TextColor*`
/// → `ColorText*`, `StyleTreeListBackground`/`StyleTreeListCheckBox` → `_`,
/// `StyleTreeListContent` → `StyleTreeList` mit den Farben des Hintergrunds (bzw. dessen
/// Farbgruppe) und `CheckMark` (Textur des Kästchens) [UNBESTÄTIGT, Rückfrage 503].
fn migrate_list_styles(obj: &mut Element) {
    let Some(pi) = obj.children.iter().position(|c| c.name == "properties") else {
        return;
    };
    let p = &mut obj.children[pi];
    if find_prop(p, "StyleContent").is_some() {
        let old = retire_group(p, "Style");
        if let Some(ci) = find_prop(p, "StyleContent") {
            let content = &mut p.children[ci];
            set_attr(content, "name", "Style");
            if let Some(old) = old {
                append_list_colors(content, &old);
            }
        }
    }
    let Some(fi) = find_prop(p, "StyleFilterBox") else {
        return;
    };
    let f = &mut p.children[fi];
    if let Some(i) = find_prop(f, "StyleButton") {
        let b = &mut f.children[i];
        for suffix in ["", "Hover", "Pressed", "Disabled"] {
            rename_prop(
                b,
                &format!("TextColor{suffix}"),
                &format!("ColorText{suffix}"),
            );
        }
    }
    if find_prop(f, "StyleTreeListContent").is_none() {
        return;
    }
    let bg = retire_group(f, "StyleTreeListBackground");
    let cb = retire_group(f, "StyleTreeListCheckBox");
    let Some(ti) = find_prop(f, "StyleTreeListContent") else {
        return;
    };
    let t = &mut f.children[ti];
    set_attr(t, "name", "StyleTreeList");
    if let Some(bg) = bg {
        // Farben direkt im Hintergrund, sonst in seiner ersten Gruppe mit Farben
        let has = |e: &Element| {
            LIST_STYLE_COLORS
                .iter()
                .any(|(_, o)| find_prop(e, o).is_some())
        };
        let src = if has(&bg) {
            Some(&bg)
        } else {
            bg.children.iter().find(|c| has(c))
        };
        if let Some(src) = src {
            append_list_colors(t, src);
        }
    }
    if let Some(cb) = cb {
        if find_prop(t, "CheckMark").is_none() {
            let tex = ["Texture", "Skin", "Image"]
                .iter()
                .find_map(|n| find_prop(&cb, n))
                .map(|i| cb.children[i].clone())
                .or_else(|| cb.get_attr("value").map(|_| cb.clone()));
            if let Some(mut m) = tex {
                set_attr(&mut m, "name", "CheckMark");
                t.children.push(m);
            }
        }
    }
}

/// §4.7: Wurzel des Schema-Dokuments, Menü- und Filter-Stil-Umbenennungen.
fn migrate_schema_root(root: &mut Element, ctx: &mut Ctx<'_>) {
    set_attr(root, "CompatibilityMode", ctx.stage.to_string());
    if ctx.stage == 2 {
        add_attr_if_missing(root, "AllowColoration", "1");
        add_attr_if_missing(root, "ID", "");
    }
    schema_renames(root);
    add_misc(root, ctx);
}

/// Einträge des Schema-Abschnitts `misc` (§4.7, v0.2): Name = Wert = Ressourcenname.
const MISC_ENTRIES: [&str; 3] = ["FloatArrow", "FloatArrowVert", "TrayIcons"];

/// §4.7 (v0.2): Fehlt `misc`, wird er am Ende von `properties` ergänzt, nur mit Einträgen, deren
/// Ressource im Skin vorhanden ist (ohne Endung, ohne Groß-/Kleinschreibung).
fn add_misc(root: &mut Element, ctx: &Ctx<'_>) {
    let entries: Vec<Element> = MISC_ENTRIES
        .iter()
        .filter(|n| ctx.index.resolve(ctx.skin, None, n).is_some())
        .map(|n| new_prop(n, n))
        .collect();
    if entries.is_empty() {
        return;
    }
    let props = properties_mut(root);
    let has_misc = props
        .children
        .iter()
        .any(|c| is(&c.name, "misc") || prop_name(c).is_some_and(|n| is(n, "misc")));
    if !has_misc {
        let mut misc = Element::new("misc");
        misc.children = entries;
        props.children.push(misc);
    }
}

fn schema_renames(el: &mut Element) {
    let is_menu = is(&el.name, "menu") || prop_name(el).is_some_and(|n| is(n, "menu"));
    if is_menu {
        rename_prop(el, "TextureScrollBar", "TextureListScrollBar");
        rename_prop(el, "TextureScrollBarThumb", "TextureListScrollBarThumb");
    }
    if prop_name(el).is_some_and(|n| is(n, "StyleFilterBox")) {
        if let Some(i) = find_prop(el, "StyleButton") {
            let b = &mut el.children[i];
            for suffix in ["", "Hover", "Pressed", "Disabled"] {
                rename_prop(
                    b,
                    &format!("TextColor{suffix}"),
                    &format!("ColorText{suffix}"),
                );
            }
        }
    }
    for c in &mut el.children {
        schema_renames(c);
    }
}
