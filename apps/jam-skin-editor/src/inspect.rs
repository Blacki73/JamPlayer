//! Inspektor: Eigenschaften und Ereignisse eines Elements mit Typ, Wert und Vorgabe aus der
//! Spec ([`crate::defaults`]), gruppiert nach Klasse und den gemeinsamen Gruppen; seit Z2 je
//! Zeile die Adresse des Werts ([`PropKey`]) und der passende Editor ([`EditKind`]).
//!
//! - Vorgabe: nur aus der Spec; sonst „unbekannt“ (nie geraten).
//! - Abweichung: nur bei gesetzter Eigenschaft mit vergleichbarer Vorgabe; `Name` und
//!   `ZOrder` werden nicht hervorgehoben (Rückfrage 333).
//! - Typ: aus dem Namen (Ereignis, Farbe, Schrift, Bild), sonst aus der Wertart des Katalogs
//!   (Rückfrage 340), sonst aus Vorgabe und Wert (Rückfrage 334).

use jam_skin_format::xml::Element;

use crate::catalog;
use crate::defaults::{class_for, group_of, Group, SpecClass, SpecProp};
use crate::edit::PropKey;

/// Vorgabe einer Zeile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Default {
    /// keine Angabe in der Spec
    Unknown,
    /// Wert aus der Spec (leer = „(leer)“); `comparable = false` bei zusammengesetzten Werten
    /// und Bildgrößen der Vorlage; `ocr` = in der Spec mit `[OCR?]` gekennzeichnet
    Known {
        text: String,
        comparable: bool,
        ocr: bool,
    },
}

/// Art eines Werts (abgeleitet).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Bool,
    Number,
    Enum,
    Color,
    Font,
    Image,
    List,
    Composite,
    Bindings,
    Event,
    Text,
}

impl Kind {
    /// Schlüssel der Sprachdatei.
    pub fn key(self) -> &'static str {
        match self {
            Kind::Bool => "type.bool",
            Kind::Number => "type.number",
            Kind::Enum => "type.enum",
            Kind::Color => "type.color",
            Kind::Font => "type.font",
            Kind::Image => "type.image",
            Kind::List => "type.list",
            Kind::Composite => "type.composite",
            Kind::Bindings => "type.bindings",
            Kind::Event => "type.event",
            Kind::Text => "type.text",
        }
    }
}

/// Welche Ressourcen ein Verweis-Editor anbietet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResKind {
    /// Bilder und Bildsätze
    Image,
    /// Skripte (Ereignisse)
    Script,
}

/// Editor einer Zeile (Z2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditKind {
    /// Ganzzahl (Wertebereich aus E0 unbekannt → frei, Rückfrage 341)
    Number,
    Bool,
    /// Aufzählung mit Werten aus Katalog/Spec
    Enum(Vec<String>),
    /// Farbe `AARRGGBB` mit Farbfeld
    Color,
    Text,
    /// Zahlenliste (Rechteck, Abstände, Punkt) mit Beschriftungen (Schlüssel der Sprachdatei)
    List(Vec<&'static str>),
    /// Schrift (Name, Größe, Stil, Farbe)
    Font,
    /// Verweis auf eine Ressource
    Resource(ResKind),
    /// Elementname (Umbenennen)
    Name,
    /// Bindung (Ziel, Quelle, Quell-Pin, Ausdruck, Textformat; Z5)
    Binding,
}

/// Eine Zeile des Inspektors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// Name (Unterzeilen mit Pfad, z. B. `Font.Height`)
    pub name: String,
    /// Einrückung (0 = Eigenschaft, 1… = Untereigenschaft)
    pub level: u8,
    pub kind: Kind,
    /// Wert im Skin; `None` = nicht gesetzt (es gilt die Vorgabe)
    pub value: Option<String>,
    pub default: Default,
    /// gesetzt und von der Vorgabe abweichend
    pub deviates: bool,
    /// Adresse des Werts (bearbeitbar), `None` = nur Anzeige
    pub key: Option<PropKey>,
    /// Editor
    pub edit: Option<EditKind>,
    /// „Auf Vorgabe zurücksetzen“ möglich (gesetzt und Vorgabe bekannt)
    pub resettable: bool,
}

/// Abschnitt des Inspektors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    /// Überschrift: Klassenname der Spec bzw. Schlüssel der Sprachdatei (`group.*`)
    pub title: String,
    pub rows: Vec<Row>,
}

/// Wert der Eigenschaft: `value`, sonst die Untereigenschaft `Value` (Farben).
fn plain_value(e: &Element) -> Option<String> {
    e.get_attr("value").map(str::to_owned).or_else(|| {
        e.children
            .iter()
            .find(|c| c.name == "property" && c.get_attr("name") == Some("Value"))
            .and_then(|c| c.get_attr("value"))
            .map(str::to_owned)
    })
}

fn is_hex8(s: &str) -> bool {
    s.len() == 8 && s.chars().all(|c| c.is_ascii_hexdigit())
}

/// Farbe als `AARRGGBB` (Dezimalwert des Skins, auch negativ als 32 Bit).
pub fn color_hex(v: &str) -> Option<String> {
    let v = v.trim();
    let n: i64 = v.parse().ok()?;
    if !(i64::from(i32::MIN)..=i64::from(u32::MAX)).contains(&n) {
        return None;
    }
    Some(format!("{:08X}", n as u32))
}

fn last_part(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}

/// Art allein aus dem Namen (Ereignis, Bindungen, Farbe, Schrift, Bild).
fn kind_by_name(name: &str) -> Option<Kind> {
    let last = last_part(name);
    let l = last.to_lowercase();
    if l.starts_with("on") && last.chars().nth(2).is_some_and(char::is_uppercase) {
        return Some(Kind::Event);
    }
    if l == "bindings" {
        return Some(Kind::Bindings);
    }
    if l.contains("color") && l != "colormode" && l != "allowcoloration" {
        return Some(Kind::Color);
    }
    if l.ends_with("font") {
        return Some(Kind::Font);
    }
    // Fonts.Normal, Fonts.Hot …: einzelne Schriften
    let parent = name
        .rsplit_once('.')
        .map(|(p, _)| last_part(p).to_lowercase());
    if parent.as_deref() == Some("fonts") {
        return Some(Kind::Font);
    }
    if l == "skin" || (l.starts_with("skin") && !l.starts_with("skinmode")) || l.contains("texture")
    {
        return Some(Kind::Image);
    }
    None
}

fn kind_by_value(default: Option<&str>, value: Option<&str>, nested: bool) -> Kind {
    let probe = default.filter(|d| !d.is_empty()).or(value).unwrap_or("");
    if probe.starts_with("(TASE") {
        return Kind::Composite;
    }
    if probe.eq_ignore_ascii_case("true") || probe.eq_ignore_ascii_case("false") {
        return Kind::Bool;
    }
    if !probe.is_empty()
        && probe
            .trim_start_matches('-')
            .chars()
            .all(|c| c.is_ascii_digit())
    {
        return Kind::Number;
    }
    if probe.starts_with('(')
        || (probe.contains(',') && probe.split(',').all(|p| p.trim().parse::<i64>().is_ok()))
    {
        return Kind::List;
    }
    let mut ch = probe.chars();
    let prefix: String = ch.by_ref().take_while(|c| c.is_ascii_lowercase()).collect();
    if (1..=4).contains(&prefix.len())
        && probe[prefix.len()..].starts_with(|c: char| c.is_ascii_uppercase())
    {
        return Kind::Enum;
    }
    if nested {
        return Kind::Composite;
    }
    Kind::Text
}

/// Art mit Katalog: Name, dann Wertart des Katalogs, dann Vorgabe/Wert.
fn classify(
    class: &str,
    path: &str,
    default: Option<&str>,
    value: Option<&str>,
    nested: bool,
) -> Kind {
    if let Some(k) = kind_by_name(path) {
        return k;
    }
    let by_value = kind_by_value(default, value, nested);
    if by_value == Kind::Composite {
        return by_value;
    }
    match catalog::prop(class, path).map(|p| p.kind) {
        // „text“ im Katalog ist schwächer als eine erkannte Aufzählung/Zahl/Bool
        Some("text") if by_value != Kind::Text => by_value,
        Some("int") => Kind::Number,
        Some("bool") => Kind::Bool,
        Some("enum") => Kind::Enum,
        Some("farbe?") => Kind::Color,
        Some("ressource") => Kind::Image,
        Some("text") => Kind::Text,
        Some(k) if k == "float" || k.starts_with("liste") => Kind::List,
        _ => by_value,
    }
}

/// Zahl der Werte einer Liste (Katalog `listeN`, `float` = 2, sonst aus Wert/Vorgabe).
fn list_len(class: &str, path: &str, default: Option<&str>, value: Option<&str>) -> usize {
    if let Some(k) = catalog::prop(class, path).map(|p| p.kind) {
        if let Some(n) = k.strip_prefix("liste").and_then(|n| n.parse().ok()) {
            return n;
        }
    }
    let probe = value.or(default).unwrap_or("");
    let n = probe
        .trim_matches(|c| c == '(' || c == ')')
        .split(',')
        .count();
    n.max(2)
}

/// Beschriftungen einer Liste.
pub fn list_labels(path: &str, n: usize) -> Vec<&'static str> {
    let l = last_part(path).to_lowercase();
    match n {
        4 => vec!["lbl.left", "lbl.top", "lbl.right", "lbl.bottom"],
        2 if l.contains("size") => vec!["lbl.width", "lbl.height"],
        2 => vec!["lbl.x", "lbl.y"],
        _ => (0..n).map(|_| "lbl.value").collect(),
    }
}

/// Editor zur Art.
fn editor(
    class: &str,
    path: &str,
    kind: Kind,
    default: Option<&str>,
    value: Option<&str>,
) -> Option<EditKind> {
    Some(match kind {
        Kind::Number => EditKind::Number,
        Kind::Bool => EditKind::Bool,
        Kind::Enum => {
            let mut v: Vec<String> = catalog::enum_values(class, path)
                .into_iter()
                .map(str::to_owned)
                .collect();
            // dazu Vorgaben derselben Eigenschaft in allen Klassen der Spec E0
            let last = path.rsplit('.').next().unwrap_or(path);
            let e0 = crate::defaults::CLASSES
                .iter()
                .flat_map(|c| c.props)
                .filter(|p| !p.ocr && p.name.eq_ignore_ascii_case(last))
                .map(|p| p.default);
            for x in [default, value].into_iter().flatten().chain(e0) {
                let x = x.trim();
                if kind_by_value(Some(x), None, false) == Kind::Enum
                    && !v.iter().any(|y| y.eq_ignore_ascii_case(x))
                {
                    v.push(x.to_owned());
                }
            }
            EditKind::Enum(v)
        }
        Kind::Color => EditKind::Color,
        Kind::Font => EditKind::Font,
        Kind::Image => EditKind::Resource(ResKind::Image),
        Kind::Event => EditKind::Resource(ResKind::Script),
        Kind::List => EditKind::List(list_labels(path, list_len(class, path, default, value))),
        Kind::Text => EditKind::Text,
        Kind::Composite | Kind::Bindings => return None,
    })
}

/// Vergleichbare Form eines Werts (ohne Klammern und Leerzeichen, klein; Farben hex).
fn norm(v: &str, kind: Kind) -> String {
    let t = v.trim();
    if kind == Kind::Color {
        if let Some(h) = color_hex(t) {
            return h.to_lowercase();
        }
    }
    t.trim_start_matches('(')
        .trim_end_matches(')')
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_lowercase()
}

/// Weicht `value` von der Vorgabe ab?
fn deviates(name: &str, value: &str, p: &SpecProp, kind: Kind) -> bool {
    if !p.comparable() || name.eq_ignore_ascii_case("Name") || name.eq_ignore_ascii_case("ZOrder") {
        return false;
    }
    if p.empty {
        return !value.trim().is_empty();
    }
    let d = norm(p.default, kind);
    // Farbe ohne gültige Hexvorgabe („None“): jede gesetzte Farbe weicht ab
    if kind == Kind::Color && !is_hex8(p.default) && !p.default.eq_ignore_ascii_case("none") {
        return false;
    }
    norm(value, kind) != d
}

/// Anzeige des Werts eines gesetzten `property`-Elements.
fn value_text(e: &Element, kind: Kind) -> String {
    if let Some(v) = plain_value(e) {
        if kind == Kind::Color {
            if let Some(h) = color_hex(&v) {
                return h;
            }
        }
        return v;
    }
    if kind == Kind::Font {
        let sub = |n: &str| {
            e.children
                .iter()
                .find(|c| c.name == "property" && c.get_attr("name") == Some(n))
                .and_then(plain_value)
        };
        let parts: Vec<String> = ["Name", "Height", "Style"]
            .iter()
            .filter_map(|n| sub(n))
            .chain(sub("Color").and_then(|c| color_hex(&c)))
            .collect();
        if !parts.is_empty() {
            return parts.join(", ");
        }
    }
    let attrs: Vec<String> = e
        .attributes
        .iter()
        .filter(|(k, _)| k != "name")
        .map(|(k, v)| format!("{k}={v}"))
        .collect();
    if !attrs.is_empty() {
        return attrs.join("; ");
    }
    if !e.children.is_empty() {
        return format!("({})", e.children.len());
    }
    String::new()
}

fn prop_name(e: &Element) -> Option<&str> {
    (e.name == "property").then(|| e.get_attr("name")).flatten()
}

fn child_prop<'a>(e: &'a Element, name: &str) -> Option<&'a Element> {
    e.children
        .iter()
        .find(|c| prop_name(c).is_some_and(|n| n.eq_ignore_ascii_case(name)))
}

fn is_event(name: &str) -> bool {
    kind_by_name(name) == Some(Kind::Event)
}

/// Spec-Klasse des Elements (`Orientation` entscheidet bei doppelten Abschnitten).
pub fn spec_class(class: &str, props: &[Element]) -> Option<&'static SpecClass> {
    let orientation = props
        .iter()
        .find(|e| prop_name(e) == Some("Orientation"))
        .and_then(|e| e.get_attr("value"));
    class_for(class, orientation)
}

/// Attribute von `PlaceInfo` (`skin-object-model.md` §5).
const PLACE_ATTRS: [&str; 3] = ["anchors", "margins", "Size"];

/// Zeilenbauer für ein Element.
struct Builder<'a> {
    class: &'a str,
}

impl Builder<'_> {
    /// Zeile für die Eigenschaft `path` (gesetzt: `e`) mit Spec-Eintrag `p`, dazu Unterzeilen.
    fn rows(
        &self,
        path: &str,
        level: u8,
        e: Option<&Element>,
        p: Option<&SpecProp>,
        out: &mut Vec<Row>,
    ) {
        let raw = e.and_then(plain_value);
        let nested = p.is_some_and(|p| p.nested) || e.is_some_and(|e| !e.children.is_empty());
        let dflt = p.filter(|p| !p.ocr).map(|p| p.default);
        let mut kind = classify(self.class, path, dflt, raw.as_deref(), nested);
        // Liste aus PlaceInfo-Attributen bzw. „Fonts“ (Behälter der Schriften)
        if last_part(path).eq_ignore_ascii_case("PlaceInfo")
            || (kind == Kind::Font && last_part(path).eq_ignore_ascii_case("Fonts"))
        {
            kind = Kind::Composite;
        }
        let value = e.map(|e| value_text(e, kind));
        let default = match p {
            Some(p) => Default::Known {
                text: p.default.to_owned(),
                comparable: p.comparable(),
                ocr: p.ocr,
            },
            None => Default::Unknown,
        };
        let dev = match (p, e) {
            (Some(p), Some(e)) => {
                let v = plain_value(e).unwrap_or_else(|| value_text(e, kind));
                deviates(path, &v, p, kind)
            }
            _ => false,
        };
        // Adresse: Farbe mit `Value`-Unterwert, sonst `value`
        let value_child = kind == Kind::Color
            && (e.is_some_and(|e| child_prop(e, "Value").is_some())
                || (e.is_none_or(|e| e.get_attr("value").is_none())
                    && catalog::prop(self.class, &format!("{path}.Value")).is_some()));
        let key = match kind {
            Kind::Composite => None,
            Kind::Bindings => Some(crate::edit::binding_key(None)),
            _ if value_child => Some(PropKey::value(&format!("{path}.Value"))),
            _ => Some(PropKey::value(path)),
        };
        let edit = if kind == Kind::Bindings {
            Some(EditKind::Binding)
        } else {
            key.as_ref()
                .and_then(|_| editor(self.class, path, kind, dflt, raw.as_deref()))
        };
        let resettable = e.is_some() && p.is_some_and(|p| !p.ocr) && key.is_some();
        out.push(Row {
            name: path.to_owned(),
            level,
            kind,
            value,
            default,
            deviates: dev,
            key,
            edit,
            resettable,
        });
        self.sub_rows(path, level + 1, e, kind, out);
    }

    /// Unterzeilen: `PlaceInfo`-Attribute, gesetzte Untereigenschaften, Katalog-Kinder (eine
    /// Ebene), Bindungen.
    fn sub_rows(&self, path: &str, level: u8, e: Option<&Element>, kind: Kind, out: &mut Vec<Row>) {
        if last_part(path).eq_ignore_ascii_case("PlaceInfo") {
            for a in PLACE_ATTRS {
                let v = e.and_then(|e| e.get_attr(a)).map(str::to_owned);
                let n = if a == "Size" { 2 } else { 4 };
                out.push(Row {
                    name: format!("{path}.{a}"),
                    level,
                    kind: Kind::List,
                    value: v.clone(),
                    default: Default::Unknown,
                    deviates: false,
                    key: Some(PropKey::attr(path, a)),
                    edit: Some(EditKind::List(list_labels(a, n))),
                    resettable: false,
                });
            }
            return;
        }
        if kind == Kind::Font {
            // Schrift: als Ganzes bearbeitet; gesetzte Teile nur zur Anzeige
            return;
        }
        let mut names: Vec<String> = Vec::new();
        if let Some(e) = e {
            for c in &e.children {
                if let Some(n) = prop_name(c) {
                    names.push(n.to_owned());
                }
            }
        }
        if kind == Kind::Composite {
            for c in catalog::children(self.class, path) {
                if !names.iter().any(|n| n.eq_ignore_ascii_case(c)) {
                    names.push(c.to_owned());
                }
            }
        }
        if kind == Kind::Color {
            // `Value` ist die Zeile selbst
            names.retain(|n| !n.eq_ignore_ascii_case("Value"));
        }
        for n in names {
            let c = e.and_then(|e| child_prop(e, &n));
            self.rows(&format!("{path}.{n}"), level, c, None, out);
        }
        if let Some(e) = e {
            for (i, c) in e.children.iter().filter(|c| c.name == "link").enumerate() {
                let a = |k: &str| c.get_attr(k).unwrap_or("");
                let mut v = format!("{}.{}", a("Source"), a("SourcePin"));
                for extra in ["Expression", "TextFormat"] {
                    if let Some(x) = c.get_attr(extra) {
                        v.push_str(&format!(" [{extra}: {x}]"));
                    }
                }
                out.push(Row {
                    name: format!("-> {}", a("TargetPin")),
                    level,
                    kind: Kind::Bindings,
                    value: Some(v),
                    default: Default::Unknown,
                    deviates: false,
                    key: Some(crate::edit::binding_key(Some(i))),
                    edit: Some(EditKind::Binding),
                    resettable: true,
                });
            }
        }
    }
}

/// Abschnitte für ein Element der Klasse `class` mit Namen `name` und den Eigenschaften
/// `props` (Kinder von `properties`).
pub fn sections(class: &str, name: Option<&str>, props: &[Element]) -> Vec<Section> {
    let spec = spec_class(class, props);
    let b = Builder { class };
    let find = |p: &SpecProp| {
        props
            .iter()
            .find(|e| prop_name(e).is_some_and(|n| p.matches(n)))
    };
    let mut out = Vec::new();
    let name_row = |default: Default| Row {
        name: "Name".into(),
        level: 0,
        kind: Kind::Text,
        value: name.map(str::to_owned),
        default,
        deviates: false,
        key: Some(PropKey {
            names: Vec::new(),
            attr: "name".into(),
        }),
        edit: Some(EditKind::Name),
        resettable: false,
    };
    if let Some(s) = spec {
        for (g, title) in [
            (Group::Class, s.class.to_owned()),
            (Group::Controls, "group.controls".to_owned()),
            (Group::All, "group.all".to_owned()),
        ] {
            let mut rows = Vec::new();
            for p in s.props.iter().filter(|p| group_of(s, p.name) == g) {
                if p.name.eq_ignore_ascii_case("Name") {
                    rows.push(name_row(Default::Known {
                        text: p.default.to_owned(),
                        comparable: false,
                        ocr: p.ocr,
                    }));
                    continue;
                }
                let e = find(p);
                let n = e.and_then(prop_name).unwrap_or(p.name);
                b.rows(n, 0, e, Some(p), &mut rows);
            }
            if !rows.is_empty() {
                out.push(Section { title, rows });
            }
        }
    }
    // im Skin gesetzt, aber nicht in der Spec der Klasse (ohne Ereignisse)
    let mut rows = Vec::new();
    if spec.is_none() {
        rows.push(name_row(Default::Unknown));
    }
    for e in props {
        let Some(n) = prop_name(e) else { continue };
        if is_event(n) || spec.is_some_and(|s| s.prop(n).is_some()) {
            continue;
        }
        b.rows(n, 0, Some(e), None, &mut rows);
    }
    if !rows.is_empty() {
        out.push(Section {
            title: if spec.is_some() {
                "group.other".into()
            } else {
                "group.unknown_class".into()
            },
            rows,
        });
    }
    // Ereignisse: aus der Spec und im Skin gesetzte `On…`
    let mut rows = Vec::new();
    let mut names: Vec<String> = spec
        .map(|s| s.events.iter().map(|e| (*e).to_owned()).collect())
        .unwrap_or_default();
    for e in props {
        if let Some(n) = prop_name(e).filter(|n| is_event(n)) {
            if !names.iter().any(|x| x.eq_ignore_ascii_case(n)) {
                names.push(n.to_owned());
            }
        }
    }
    for n in names {
        let e = props
            .iter()
            .find(|e| prop_name(e).is_some_and(|x| x.eq_ignore_ascii_case(&n)));
        rows.push(Row {
            key: Some(PropKey::value(&n)),
            name: n,
            level: 0,
            kind: Kind::Event,
            value: e.map(|e| value_text(e, Kind::Event)),
            default: Default::Unknown,
            deviates: false,
            edit: Some(EditKind::Resource(ResKind::Script)),
            resettable: false,
        });
    }
    if !rows.is_empty() {
        out.push(Section {
            title: "group.events".into(),
            rows,
        });
    }
    out
}

/// Eigenschaften eines Elements (Kinder von `properties`).
pub fn props_of(el: &Element) -> Vec<Element> {
    el.children
        .iter()
        .filter(|c| c.name == "properties")
        .flat_map(|p| p.children.iter().cloned())
        .collect()
}

#[cfg(test)]
mod tests;
