//! Skins der AIMP2-Generation (Kompatibilitätsstufe 1), nur ACS3 Variante A.
//!
//! Grundlage: `docs/spec/skin-legacy-aimp2.md` v0.2 §§1–5 mit dem Anhang
//! `skin-legacy-aimp2-katalog.md`. Aus `main.ini`, den alten Layout-Dokumenten (`MainFrame` …)
//! und den MySknImg-Bildern entstehen die Formulare mit der Wurzel `<item class="Item">` und das
//! Schema mit `CompatibilityMode="1"`. Fenster- und Listenabschnitte (§7 offen) werden nicht
//! abgebildet; dafür gelten die JamPlayer-Vorgaben (`skin-migration.md` §6).
//!
//! Übergangslösungen (Rückfrage 127): Aufbau der alten Layout-Dokumente (Elemente mit den
//! Attributen `Class`, `Name`, `Align` …, Kinder als Unterelemente), `AllowedForms` aus dem
//! Attribut `ControlName`, Quelle `prvQFI` auch für Katalog-Verknüpfungen im Formular `QFI`.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::container::{eq_ci, sniff, strip_extension, ContainerFormat, DataFormat, Resource};
use crate::container::{ResourceKind, Skin};
use crate::error::{Result, Warning};
use crate::image::{read_image, write_aclimg32};
use crate::migrate::Migrated;
use crate::xml::{read_any, write_text_xml_fragment, Element};

// ------------------------------------------------------------------------------------ INI

/// `main.ini` (§1): Abschnitte und Schlüssel ohne Beachtung der Groß-/Kleinschreibung, in der
/// Reihenfolge der Datei.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ini {
    /// Abschnitte (Name, Schlüssel-Wert-Paare).
    pub sections: Vec<(String, Vec<(String, String)>)>,
}

impl Ini {
    /// Liest den Text einer INI-Datei. Zeilen ohne `=` außerhalb von Abschnittsköpfen und
    /// Kommentare (`;`) werden übergangen.
    pub fn parse(text: &str) -> Ini {
        let mut ini = Ini::default();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with(';') {
                continue;
            }
            if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                ini.sections.push((name.trim().to_owned(), Vec::new()));
                continue;
            }
            if let (Some((k, v)), Some(sec)) = (line.split_once('='), ini.sections.last_mut()) {
                sec.1.push((k.trim().to_owned(), v.trim().to_owned()));
            }
        }
        ini
    }

    /// Liest eine INI-Datei als UTF-16 LE (mit oder ohne BOM); ohne gerade Länge `None`.
    pub fn from_utf16le(data: &[u8]) -> Option<Ini> {
        let body = data.strip_prefix(&[0xFF, 0xFE]).unwrap_or(data);
        if !body.len().is_multiple_of(2) {
            return None;
        }
        let units: Vec<u16> = body
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        Some(Ini::parse(&String::from_utf16_lossy(&units)))
    }

    /// Schlüssel-Wert-Paare eines Abschnitts.
    pub fn section(&self, name: &str) -> Option<&[(String, String)]> {
        self.sections
            .iter()
            .find(|(n, _)| eq_ci(n, name))
            .map(|(_, v)| v.as_slice())
    }

    /// Wert eines Schlüssels.
    pub fn get(&self, section: &str, key: &str) -> Option<&str> {
        self.section(section)?
            .iter()
            .find(|(k, _)| eq_ci(k, key))
            .map(|(_, v)| v.as_str())
    }
}

// -------------------------------------------------------------------------------- Katalog

/// Eintrag des Objektkatalogs (Anhang `skin-legacy-aimp2-katalog.md`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ObjectDef {
    /// Klasse des Steuerelements.
    pub class: String,
    /// Verknüpfungen (`link`-Elemente), Kurzform `<link Source="ac…"/>` bleibt erhalten.
    pub links: Vec<Element>,
    /// Feste Eigenschaften (Name, Wert).
    pub props: Vec<(String, String)>,
}

const CATALOG_TEXT: &str = include_str!("../../../docs/spec/skin-legacy-aimp2-katalog.md");

/// Liest den Katalog: je Abschnitt `## \`Name\`` Klasse, die erste (häufigste) Zeile
/// `Bindings` und die festen Eigenschaften. `SkinThumb` kommt aus den Bildern (§5).
fn parse_catalog(text: &str) -> HashMap<String, ObjectDef> {
    let mut out: HashMap<String, ObjectDef> = HashMap::new();
    let mut current: Option<(String, ObjectDef, bool)> = None;
    let flush = |c: Option<(String, ObjectDef, bool)>, out: &mut HashMap<String, ObjectDef>| {
        if let Some((k, d, _)) = c {
            if !d.class.is_empty() {
                out.insert(k, d);
            }
        }
    };
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("## `") {
            flush(current.take(), &mut out);
            let name = rest.trim_end().trim_end_matches('`');
            current = Some((name.to_lowercase(), ObjectDef::default(), false));
            continue;
        }
        let Some((_, def, links_done)) = current.as_mut() else {
            continue;
        };
        if let Some(rest) = line.strip_prefix("- Klasse: `") {
            def.class = rest.trim_end().trim_end_matches('`').to_owned();
        } else if line.starts_with("- Bindings") {
            if *links_done {
                continue;
            }
            *links_done = true;
            for code in backticked(line) {
                if let Some(l) = parse_link(code) {
                    def.links.push(l);
                }
            }
        } else if let Some(rest) = line.strip_prefix("- `") {
            if let Some((prop, tail)) = rest.split_once("`: value=\"") {
                if let Some((value, _)) = tail.split_once('"') {
                    if !prop.eq_ignore_ascii_case("SkinThumb") {
                        def.props.push((prop.to_owned(), value.to_owned()));
                    }
                }
            }
        }
    }
    flush(current.take(), &mut out);
    out
}

/// Teile einer Zeile zwischen Backticks.
fn backticked(line: &str) -> Vec<&str> {
    line.split('`').skip(1).step_by(2).collect()
}

/// `<link A="x" B="y"/>` → Element `link` mit den Attributen.
fn parse_link(code: &str) -> Option<Element> {
    let body = code.trim().strip_prefix("<link")?.trim_end_matches("/>");
    let mut el = Element::new("link");
    let mut rest = body;
    while let Some((k, tail)) = rest.split_once("=\"") {
        let (v, after) = tail.split_once('"')?;
        el = el.attr(k.trim(), v);
        rest = after;
    }
    Some(el)
}

fn catalog() -> &'static HashMap<String, ObjectDef> {
    static CAT: OnceLock<HashMap<String, ObjectDef>> = OnceLock::new();
    CAT.get_or_init(|| parse_catalog(CATALOG_TEXT))
}

/// Katalogschlüssel eines Namens: klein, Ziffernfolge am Ende als `#` (§3.1).
fn catalog_key(name: &str) -> String {
    let lower = name.to_lowercase();
    let stem = lower.trim_end_matches(|c: char| c.is_ascii_digit());
    if stem.len() < lower.len() {
        format!("{stem}#")
    } else {
        lower
    }
}

/// Katalogeintrag zu einem Objektnamen (§3.1): erst der Name selbst, dann mit `#`.
pub fn catalog_lookup(name: &str) -> Option<&'static ObjectDef> {
    let cat = catalog();
    cat.get(&name.to_lowercase())
        .or_else(|| cat.get(&catalog_key(name)))
}

fn link(source: &str, pin: &str, target: &str) -> Element {
    Element::new("link")
        .attr("Source", source)
        .attr("SourcePin", pin)
        .attr("TargetPin", target)
}

/// Klasse und Verknüpfungen eines Objekts (§3): `AIMPSlider<N>`, `[CustomObjects]`, `[Clones]`,
/// Katalog. `form` ist das Formular (für `<Quelle>` in `QFI`). `None` = unbekannt.
pub fn object_def(name: &str, ini: &Ini, form: &str) -> Option<ObjectDef> {
    object_def_depth(name, ini, form, 0)
}

fn object_def_depth(name: &str, ini: &Ini, form: &str, depth: usize) -> Option<ObjectDef> {
    if depth > 8 {
        return None;
    }
    let qfi = eq_ci(form, "QFI");
    let source = if qfi { "prvQFI" } else { "prvPlayingFileInfo" };
    // §3.1: AIMPSlider<N> (N = 1…18)
    let lower = name.to_lowercase();
    if let Some(n) = lower
        .strip_prefix("aimpslider")
        .and_then(|d| d.parse::<u32>().ok())
        .filter(|n| (1..=18).contains(n))
    {
        return Some(ObjectDef {
            class: "Slider".into(),
            links: vec![link("prvEqualizer", &format!("Band{n}"), "Action")],
            props: vec![("Orientation".into(), "oVertical".into())],
        });
    }
    // §3.2: [CustomObjects]
    if let Some(code) = ini.get("CustomObjects", name) {
        return custom_object(code, name, ini, source);
    }
    // §3.3: [Clones] → Vorbild
    if let Some(model) = ini.get("Clones", name) {
        if !eq_ci(model, name) {
            if let Some(d) = object_def_depth(model, ini, form, depth + 1) {
                return Some(d);
            }
        }
    }
    let mut def = catalog_lookup(name)?.clone();
    // Formular QFI: Quelle prvQFI statt prvPlayingFileInfo (wie §3.2; Rückfrage 127)
    if qfi {
        for l in &mut def.links {
            for (k, v) in &mut l.attributes {
                if k == "Source" && eq_ci(v, "prvPlayingFileInfo") {
                    *v = "prvQFI".into();
                }
            }
        }
    }
    Some(def)
}

/// `[CustomObjects]`-Code (§3.2) → Klasse und Verknüpfungen.
fn custom_object(code: &str, name: &str, ini: &Ini, source: &str) -> Option<ObjectDef> {
    let (class_code, param) = match code.split_once(';') {
        Some((c, p)) => (c.trim(), Some(p.trim())),
        None => (code.trim(), None),
    };
    let flag = |k: &str| ini.get(name, k).is_some_and(|v| v.trim() == "1");
    let dv = |s: &str, p: &str| link(s, p, "DisplayValue");
    let (class, links) = match (class_code.to_ascii_lowercase().as_str(), param) {
        ("classnumlabel", Some("4")) => {
            let pin = if flag("Static") {
                "TrackDuration"
            } else if flag("Reverse") {
                "TrackPositionRemaining"
            } else {
                "TrackPosition"
            };
            ("TimeDisplay", vec![dv("prvPlayerState", pin)])
        }
        ("classnumlabel", Some("5")) => {
            ("DigitsDisplay", vec![dv("prvPlayingFileInfo", "BitRate")])
        }
        ("classnumlabel", Some("6")) => (
            "DigitsDisplay",
            vec![dv("prvPlayingFileInfo", "SampleRate")],
        ),
        ("classstatuslabel", Some("2")) => ("DigitsDisplay", vec![dv("prvPlayerState", "State")]),
        ("classstatuslabel", Some("3")) => {
            ("DigitsDisplay", vec![dv("prvPlayingFileInfo", "Source")])
        }
        ("classseekbar", _) => ("SeekBar", vec![link("prvPlayerState", "Action", "Action")]),
        ("classspectrum", _) => ("SpectrumDisplay", vec![dv("prvVisual", "DisplayValue")]),
        ("classlevelgauge", _) => {
            let pin = if flag("Source") { "LevelR" } else { "LevelL" };
            ("Gauge", vec![dv("prvVisual", pin)])
        }
        ("classcoverart", _) => ("CoverArtDisplay", vec![dv(source, "CoverArt")]),
        ("classrating", _) => (
            "Rating",
            vec![
                dv(source, "Mark"),
                link(source, "MarkAvailable", "Visibility"),
            ],
        ),
        ("classtextlabel", _) => ("TextDisplay", vec![dv(source, "FileInfo")]),
        ("classanimator", _) => ("Animator", vec![]),
        _ => return None,
    };
    Some(ObjectDef {
        class: class.into(),
        links,
        props: Vec::new(),
    })
}

// ----------------------------------------------------------------------------------- Lage

/// `PlaceInfo` für ACS3 A (§4): `PlaceAnchors`, `PlaceMargins`, `PlaceWidth`, `PlaceHeight`.
/// `None`, wenn der Abschnitt keine Lage hat.
pub fn place_acs3a(ini: &Ini, section: &str) -> Option<Element> {
    let anchors = ini.get(section, "PlaceAnchors")?;
    let margins = ini.get(section, "PlaceMargins").unwrap_or("0,0,0,0");
    let w = ini.get(section, "PlaceWidth").unwrap_or("0");
    let h = ini.get(section, "PlaceHeight").unwrap_or("0");
    Some(
        Element::new("property")
            .attr("name", "PlaceInfo")
            .attr("anchors", anchors.trim())
            .attr("margins", margins.trim())
            .attr("Size", format!("{},{}", w.trim(), h.trim())),
    )
}

/// Lage für ACS2 (§4): (anchors, margins, Size) aus `Bounds`, `ParentBounds` und `Align`.
/// `None` bei nicht lesbaren Werten oder unbekanntem `Align` (nur 0–3 belegt).
pub fn place_acs2(
    bounds: &str,
    parent_bounds: &str,
    align: &str,
) -> Option<(String, String, String)> {
    let list = |s: &str| -> Option<[i32; 4]> {
        let v: Vec<i32> = s
            .split(',')
            .map(|x| x.trim().parse().ok())
            .collect::<Option<_>>()?;
        v.try_into().ok()
    };
    let [l, t, r, b] = list(bounds)?;
    let [pl, pt, pr, pb] = list(parent_bounds)?;
    let (w, h) = (pr - pl, pb - pt);
    let anchors = match align.trim() {
        "0" => "1,1,0,0",
        "1" => "0,1,1,0",
        "2" => "1,1,1,0",
        "3" => "0,1,0,0",
        _ => return None,
    };
    Some((
        anchors.to_owned(),
        format!("{l},{t},{},{}", w - r, h - b),
        format!("{},{}", r - l, b - t),
    ))
}

// ----------------------------------------------------------------------------- Umwandlung

/// Altes Layout-Dokument → Formular (§2).
const FORMS: [(&str, &str); 7] = [
    ("MainFrame", "AIMPMainForm"),
    ("PlaylistFrame", "PlaylistFrame"),
    ("EqFrame", "EqualizerFrame"),
    ("QFI", "QFI"),
    ("DropWheel", "DropWheel"),
    ("TrayControl", "TrayControl"),
    ("TrayControlFlow", "TrayControlFlow"),
];

fn prop(name: &str, value: &str) -> Element {
    Element::new("property")
        .attr("name", name)
        .attr("value", value)
}

/// Attribut ohne Beachtung der Groß-/Kleinschreibung.
fn attr_ci<'a>(el: &'a Element, name: &str) -> Option<&'a str> {
    el.attributes
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.as_str())
}

struct Ctx<'a> {
    ini: &'a Ini,
    skin: &'a Skin,
    form: String,
    warnings: Vec<Warning>,
    /// Objekte, die in einen Container übernommen wurden (klein).
    placed: Vec<String>,
}

impl Ctx<'_> {
    fn warn(&mut self, msg: impl Into<String>) {
        let form = self.form.clone();
        self.warnings.push(Warning::new(Some(&form), msg));
    }

    fn has_image(&self, name: &str) -> bool {
        self.skin.resolve(Some(ResourceKind::Image), name).is_some()
    }

    /// Steuerelemente des Containers `container` nach `[Parents]`, aufsteigend nach `ZOrder`.
    fn controls_of(&mut self, container: &str) -> Vec<Element> {
        let ini = self.ini;
        let mut objs: Vec<(i64, usize, Element)> = Vec::new();
        let parents = ini.section("Parents").unwrap_or(&[]);
        for (k, (obj, parent)) in parents.iter().enumerate() {
            if !eq_ci(parent, container) {
                continue;
            }
            let Some(place) = place_acs3a(ini, obj) else {
                continue;
            };
            self.placed.push(obj.to_lowercase());
            let Some(def) = object_def(obj, ini, &self.form) else {
                self.warn(format!(
                    "Objekt „{obj}“: Name unbekannt, ohne Klasse übergangen"
                ));
                continue;
            };
            let z = ini
                .get(obj, "ZOrder")
                .and_then(|v| v.trim().parse().ok())
                .unwrap_or(0);
            objs.push((z, k, self.control(obj, def, place)));
        }
        objs.sort_by_key(|(z, k, _)| (*z, *k));
        objs.into_iter().map(|(_, _, e)| e).collect()
    }

    fn control(&self, obj: &str, def: ObjectDef, place: Element) -> Element {
        let mut p = Element::new("properties")
            .child(prop("Name", obj))
            .child(prop("Skin", obj))
            .child(place);
        if !def.links.is_empty() {
            let mut b = Element::new("property").attr("name", "Bindings");
            b.children = def.links;
            p = p.child(b);
        }
        for (k, v) in &def.props {
            p = p.child(prop(k, v));
        }
        // §5: `<Name>_thumb` → SkinThumb
        let thumb = format!("{obj}_thumb");
        if self.has_image(&thumb) {
            p = p.child(prop("SkinThumb", &thumb));
        }
        Element::new("control")
            .attr("class", def.class)
            .attr("name", obj)
            .child(p)
    }

    /// Altes Layout-Element → neues `item` (§2, Tabelle); Elemente ohne `Class` werden
    /// durchlaufen.
    fn transfer(&mut self, el: &Element, out: &mut Vec<Element>) {
        let Some(class) = attr_ci(el, "Class") else {
            for c in &el.children {
                self.transfer(c, out);
            }
            return;
        };
        let name = attr_ci(el, "Name").unwrap_or_default().to_owned();
        let mut props = Element::new("properties");
        let mut item = Element::new("item");
        let align = attr_ci(el, "Align").map(|a| format!("la{}", a.trim().to_lowercase()));
        let lc = class.to_ascii_lowercase();
        match lc.as_str() {
            "taimplayoutcontaineritem" => {
                item = item.attr("class", "Container").attr("name", &name);
                props.children.push(prop("Texture", &name));
                for (old, new) in [
                    ("ClipChildrens", "ClipChildren"),
                    ("AlignLevel", "AlignmentLevel"),
                    ("AllowResizeByWidth", "AllowResizeByWidth"),
                    ("AllowResizeByHeight", "AllowResizeByHeight"),
                ] {
                    if let Some(v) = attr_ci(el, old) {
                        props.children.push(prop(new, v));
                    }
                }
                if let Some(a) = &align {
                    props.children.push(prop("Alignment", a));
                }
            }
            "taimplayouttextureitem" => {
                item = item.attr("class", "Texture").attr("name", &name);
                props.children.push(prop("Texture", &name));
                if let Some(a) = &align {
                    props.children.push(prop("Alignment", a));
                }
            }
            "taimplayoutdocksiteitem" => {
                item = item
                    .attr("class", "DockSite")
                    .attr("name", format!("{name}Site"));
                if let Some(a) = &align {
                    props.children.push(prop("Alignment", a));
                }
                props.children.push(prop("ClipChildren", "True"));
                // `skin-migration.md` §4.6: AllowedForms mit `default` und Kindelement `form`
                if let Some(x) = attr_ci(el, "ControlName").or_else(|| attr_ci(el, "AllowedForms"))
                {
                    props.children.push(
                        prop("AllowedForms", x)
                            .attr("default", x)
                            .child(Element::new("form").attr("name", x)),
                    );
                }
            }
            _ => {
                self.warn(format!("Layout-Klasse „{class}“ unbekannt, übergangen"));
                return;
            }
        }
        // Kinder: Layout-Elemente, dann Steuerelemente aus [Parents]
        let mut items = Vec::new();
        for c in &el.children {
            self.transfer(c, &mut items);
        }
        let controls = self.controls_of(&name);
        item.children.push(props);
        if !items.is_empty() {
            let mut it = Element::new("items");
            it.children = items;
            item.children.push(it);
        }
        if !controls.is_empty() {
            let mut cs = Element::new("controls");
            cs.children = controls;
            item.children.push(cs);
        }
        out.push(item);
    }
}

/// Wandelt einen Skin der Stufe 1, ACS3 Variante A, um (`skin-legacy-aimp2.md` v0.2 §§1–5).
pub(crate) fn migrate_acs3a(skin: &Skin) -> Result<Migrated> {
    let mut warnings = Vec::new();
    let ini = skin
        .resources
        .iter()
        .find(|r| {
            r.kind == ResourceKind::Unclassified
                && (eq_ci(&r.name, "main.ini") || eq_ci(&r.name, "main"))
        })
        .and_then(|r| Ini::from_utf16le(&r.data))
        .unwrap_or_else(|| {
            warnings.push(Warning::new(Some("main.ini"), "fehlt oder nicht lesbar"));
            Ini::default()
        });
    let mut out: Vec<Resource> = Vec::new();
    let mut ctx = Ctx {
        ini: &ini,
        skin,
        form: String::new(),
        warnings: Vec::new(),
        placed: Vec::new(),
    };
    let mut forms: Vec<String> = Vec::new();
    for r in &skin.resources {
        let stem = strip_extension(&r.name);
        match r.kind {
            ResourceKind::Layout => {
                let Some((_, form)) = FORMS.iter().find(|(old, _)| eq_ci(old, stem)) else {
                    // `skin-migration.md` §7: z. B. `MainLayout` bleibt als Dokument erhalten
                    ctx.warnings.push(Warning::new(
                        Some(&r.name),
                        "altes Layout-Dokument ohne Formular, unverändert übernommen",
                    ));
                    out.push(Resource {
                        kind: ResourceKind::Layout,
                        name: stem.to_owned(),
                        data: r.data.clone(),
                    });
                    continue;
                };
                let roots = match read_any(&r.data) {
                    Ok((_, d)) => d.roots,
                    Err(e) => {
                        ctx.warnings
                            .push(Warning::new(Some(&r.name), format!("nicht lesbar: {e}")));
                        continue;
                    }
                };
                ctx.form = (*form).to_owned();
                let mut items = Vec::new();
                for root in &roots {
                    ctx.transfer(root, &mut items);
                }
                let mut it = Element::new("items");
                it.children = items;
                let root = Element::new("item")
                    .attr("class", "Item")
                    .child(Element::new("properties"))
                    .child(it);
                out.push(Resource {
                    kind: ResourceKind::Layout,
                    name: (*form).to_owned(),
                    data: write_text_xml_fragment(&[root]).into_bytes(),
                });
                forms.push((*form).to_owned());
            }
            ResourceKind::Image => {
                let data = match sniff(&r.data) {
                    DataFormat::MySknImg | DataFormat::Aseimg32 => {
                        match read_image(&r.data).and_then(|i| write_aclimg32(&i.to_aclimg32())) {
                            Ok(d) => d,
                            Err(e) => {
                                ctx.warnings.push(Warning::new(
                                    Some(&r.name),
                                    format!("Bild nicht umwandelbar, unverändert übernommen: {e}"),
                                ));
                                r.data.clone()
                            }
                        }
                    }
                    _ => r.data.clone(),
                };
                out.push(Resource {
                    kind: ResourceKind::Image,
                    name: stem.to_owned(),
                    data,
                });
            }
            ResourceKind::Unclassified if sniff(&r.data) == DataFormat::Bmp => out.push(Resource {
                kind: ResourceKind::Bitmap,
                name: stem.to_owned(),
                data: r.data.clone(),
            }),
            // `info.txt` → Typ 8 `info` (`skin-migration.md` §7)
            ResourceKind::Unclassified if eq_ci(&r.name, "info.txt") || eq_ci(&r.name, "info") => {
                out.push(Resource {
                    kind: ResourceKind::from_code(8),
                    name: "info".into(),
                    data: r.data.clone(),
                })
            }
            ResourceKind::Unclassified => {}
            _ => out.push(Resource {
                kind: r.kind,
                name: stem.to_owned(),
                data: r.data.clone(),
            }),
        }
    }
    // Objekte mit Lage, die in keinen Container kamen (§2: Zuordnung [UNBESTÄTIGT])
    for (name, _) in &ini.sections {
        if ini.get(name, "PlaceAnchors").is_some() && !ctx.placed.contains(&name.to_lowercase()) {
            let msg = match ini.get("Parents", name) {
                Some(p) => format!("Objekt „{name}“: Container „{p}“ nicht gefunden, übergangen"),
                None => format!("Objekt „{name}“ ohne Eintrag in [Parents], übergangen"),
            };
            ctx.warnings.push(Warning::new(None, msg));
        }
    }
    // Schema (§2)
    let mut fs = Element::new("forms");
    for f in &forms {
        fs.children.push(Element::new("form").attr("name", f));
    }
    let schema = Element::new("skin")
        .attr("CompatibilityMode", "1")
        .attr("AllowColoration", "1")
        .attr("ID", "")
        .child(fs);
    out.push(Resource {
        kind: ResourceKind::Layout,
        name: "Schema".into(),
        data: write_text_xml_fragment(&[schema]).into_bytes(),
    });
    out.sort_by_key(|r| r.kind.code().map_or(256, u16::from));
    warnings.extend(ctx.warnings);
    Ok(Migrated {
        skin: Skin {
            format: ContainerFormat::Acs5,
            compatibility_mode: Some(1),
            source_format: Some(skin.source_format.unwrap_or(skin.format)),
            info: skin.info.clone(),
            resources: out,
        },
        warnings,
    })
}
