//! Inspektor (Z1): Eigenschaften und Ereignisse eines Elements mit Typ, Wert und Vorgabe aus
//! der Spec ([`crate::defaults`]), gruppiert nach Klasse und den gemeinsamen Gruppen.
//!
//! - Vorgabe: nur aus der Spec; sonst „unbekannt“ (nie geraten).
//! - Abweichung: nur bei gesetzter Eigenschaft mit vergleichbarer Vorgabe; `Name` und
//!   `ZOrder` vergibt der Original-Editor je Element, sie werden nicht hervorgehoben
//!   (Rückfrage 333).
//! - Typ: abgeleitet aus Vorgabe, Name und Wert (die Spec nennt keine Typen; Rückfrage 334).

use jam_skin_format::xml::Element;

use crate::defaults::{class_for, group_of, Group, SpecClass, SpecProp};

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

/// Art aus Name, Vorgabe, Wert und Aufbau.
pub fn kind_of(name: &str, default: Option<&str>, value: Option<&str>, nested: bool) -> Kind {
    let lname = name.to_lowercase();
    if lname.starts_with("on") && name.chars().nth(2).is_some_and(char::is_uppercase) {
        return Kind::Event;
    }
    if lname == "bindings" {
        return Kind::Bindings;
    }
    if lname.contains("color") {
        return Kind::Color;
    }
    if lname.contains("font") && !lname.contains("fonts") {
        return Kind::Font;
    }
    let probe = default.filter(|d| !d.is_empty()).or(value).unwrap_or("");
    if lname == "skin" || lname.starts_with("skin") || lname.contains("texture") {
        return Kind::Image;
    }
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

/// Unterzeilen eines zusammengesetzten Werts.
fn sub_rows(e: &Element, path: &str, level: u8, out: &mut Vec<Row>) {
    for c in &e.children {
        match c.name.as_str() {
            "property" => {
                let n = c.get_attr("name").unwrap_or("?");
                let name = format!("{path}.{n}");
                let kind = kind_of(n, None, c.get_attr("value"), !c.children.is_empty());
                out.push(Row {
                    name: name.clone(),
                    level,
                    kind,
                    value: Some(value_text(c, kind)),
                    default: Default::Unknown,
                    deviates: false,
                });
                sub_rows(c, &name, level + 1, out);
            }
            "link" => {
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
                });
            }
            _ => {}
        }
    }
}

fn prop_name(e: &Element) -> Option<&str> {
    (e.name == "property").then(|| e.get_attr("name")).flatten()
}

fn is_event(name: &str) -> bool {
    kind_of(name, None, None, false) == Kind::Event
}

/// Spec-Klasse des Elements (`Orientation` entscheidet bei doppelten Abschnitten).
pub fn spec_class(class: &str, props: &[Element]) -> Option<&'static SpecClass> {
    let orientation = props
        .iter()
        .find(|e| prop_name(e) == Some("Orientation"))
        .and_then(|e| e.get_attr("value"));
    class_for(class, orientation)
}

/// Abschnitte für ein Element der Klasse `class` mit den Eigenschaften `props`.
pub fn sections(class: &str, props: &[Element]) -> Vec<Section> {
    let spec = spec_class(class, props);
    let find = |p: &SpecProp| {
        props
            .iter()
            .find(|e| prop_name(e).is_some_and(|n| p.matches(n)))
    };
    let mut out = Vec::new();
    let row_for = |name: &str, e: Option<&Element>, p: Option<&SpecProp>, rows: &mut Vec<Row>| {
        let raw = e.and_then(plain_value);
        let nested = p.is_some_and(|p| p.nested) || e.is_some_and(|e| !e.children.is_empty());
        let kind = kind_of(
            name,
            p.filter(|p| !p.ocr).map(|p| p.default),
            raw.as_deref(),
            nested,
        );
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
                deviates(name, &v, p, kind)
            }
            _ => false,
        };
        rows.push(Row {
            name: name.to_owned(),
            level: 0,
            kind,
            value,
            default,
            deviates: dev,
        });
        if let Some(e) = e {
            sub_rows(e, name, 1, rows);
        }
    };
    if let Some(s) = spec {
        for (g, title) in [
            (Group::Class, s.class.to_owned()),
            (Group::Controls, "group.controls".to_owned()),
            (Group::All, "group.all".to_owned()),
        ] {
            let mut rows = Vec::new();
            for p in s.props.iter().filter(|p| group_of(s, p.name) == g) {
                let e = find(p);
                let name = e.and_then(prop_name).unwrap_or(p.name);
                row_for(name, e, Some(p), &mut rows);
            }
            if !rows.is_empty() {
                out.push(Section { title, rows });
            }
        }
    }
    // im Skin gesetzt, aber nicht in der Spec der Klasse (ohne Ereignisse)
    let mut rows = Vec::new();
    for e in props {
        let Some(n) = prop_name(e) else { continue };
        if is_event(n) || spec.is_some_and(|s| s.prop(n).is_some()) {
            continue;
        }
        row_for(n, Some(e), None, &mut rows);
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
            name: n,
            level: 0,
            kind: Kind::Event,
            value: e.map(|e| value_text(e, Kind::Event)),
            default: Default::Unknown,
            deviates: false,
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

#[cfg(test)]
mod tests {
    use super::*;

    fn prop(n: &str, v: &str) -> Element {
        Element::new("property").attr("name", n).attr("value", v)
    }

    fn row<'a>(s: &'a [Section], name: &str) -> &'a Row {
        s.iter()
            .flat_map(|x| &x.rows)
            .find(|r| r.name == name)
            .unwrap_or_else(|| panic!("Zeile {name}"))
    }

    /// Werte, Vorgaben, Abweichungen und Gruppen eines Knopfs.
    #[test]
    fn button_values_and_defaults() {
        let props = vec![
            Element::new("property")
                .attr("name", "PlaceInfo")
                .attr("anchors", "1,1,0,0")
                .attr("margins", "3,4,0,0")
                .attr("Size", "20,20"),
            prop("Skin", "Play"),
            prop("FramesPerState", "3"),
            prop("BlendingModeOpacity", "255"),
            prop("Hint", "Spielen"),
            prop("AllowFading", "true"),
            prop("Erfunden", "1"),
            prop("OnClick", "Klick"),
            Element::new("property").attr("name", "Bindings").child(
                Element::new("link")
                    .attr("Source", "acPlayerPlayPause")
                    .attr("SourcePin", "Action")
                    .attr("TargetPin", "Action"),
            ),
        ];
        let s = sections("Button", &props);
        assert_eq!(s[0].title, "TASEButton");
        let titles: Vec<&str> = s.iter().map(|x| x.title.as_str()).collect();
        assert!(titles.contains(&"group.controls"), "{titles:?}");
        assert!(titles.contains(&"group.other") && titles.contains(&"group.events"));
        // abweichend: 3 statt 4
        let f = row(&s, "FramesPerState");
        assert_eq!(f.value.as_deref(), Some("3"));
        assert!(f.deviates);
        assert_eq!(f.kind, Kind::Number);
        // gleich der Vorgabe (auch Groß-/Kleinschreibung bei Bool)
        assert!(!row(&s, "BlendingModeOpacity").deviates);
        assert!(!row(&s, "AllowFading").deviates);
        assert_eq!(row(&s, "AllowFading").kind, Kind::Bool);
        // Vorgabe „(leer)“
        assert!(row(&s, "Hint").deviates);
        // nicht gesetzt: Vorgabe gilt
        let c = row(&s, "Caption");
        assert_eq!(c.value, None);
        assert!(!c.deviates);
        // OCR-unsicher gekennzeichnet, nicht verglichen
        let a = row(&s, "AutoSize");
        assert!(matches!(a.default, Default::Known { ocr: true, .. }));
        // Bildgröße der Vorlage: nicht vergleichbar
        let sk = row(&s, "Skin");
        assert!(!sk.deviates);
        assert_eq!(sk.kind, Kind::Image);
        assert!(matches!(
            sk.default,
            Default::Known {
                comparable: false,
                ..
            }
        ));
        // PlaceInfo mit Attributen
        assert_eq!(
            row(&s, "PlaceInfo").value.as_deref(),
            Some("anchors=1,1,0,0; margins=3,4,0,0; Size=20,20")
        );
        // nicht in der Spec: unbekannt
        assert_eq!(row(&s, "Erfunden").default, Default::Unknown);
        // Ereignis mit Wert, Bindung als Unterzeile
        assert_eq!(row(&s, "OnClick").value.as_deref(), Some("Klick"));
        assert_eq!(row(&s, "OnMouseUp").value, None);
        assert_eq!(
            row(&s, "-> Action").value.as_deref(),
            Some("acPlayerPlayPause.Action")
        );
        // Name/ZOrder nie hervorgehoben
        let s = sections("Button", &[prop("Name", "Play"), prop("ZOrder", "7")]);
        assert!(!row(&s, "Name").deviates && !row(&s, "ZOrder").deviates);
    }

    /// Farben (Dezimalwert des Skins ↔ Hex der Spec), unbekannte Klassen, Varianten.
    #[test]
    fn colors_unknown_class_and_variants() {
        assert_eq!(color_hex("-657931").as_deref(), Some("FFF5F5F5"));
        assert_eq!(color_hex("4294967295").as_deref(), Some("FFFFFFFF"));
        // SearchEdit: SelectionTextColor = FFFFFFFF
        let s = sections("SearchEdit", &[prop("SelectionTextColor", "4294967295")]);
        let r = row(&s, "SelectionTextColor");
        assert_eq!(r.value.as_deref(), Some("FFFFFFFF"));
        assert!(!r.deviates);
        let s = sections("SearchEdit", &[prop("SelectionTextColor", "-16777216")]);
        assert!(row(&s, "SelectionTextColor").deviates);
        // Farbe mit Vorgabe „None“: gesetzt weicht ab
        let s = sections("Panel", &[]);
        assert!(s.iter().any(|x| x.title == "TASEPanel"));
        let s = sections(
            "Slider",
            &[Element::new("property")
                .attr("name", "Color")
                .child(prop("Value", "-1"))],
        );
        let r = row(&s, "Color");
        assert_eq!(r.value.as_deref(), Some("FFFFFFFF"));
        assert!(r.deviates);
        assert_eq!(row(&s, "Color.Value").level, 1);
        // unbekannte Klasse: alles unbekannt
        let s = sections("MLTable", &[prop("RowHeight", "20")]);
        assert_eq!(s[0].title, "group.unknown_class");
        assert_eq!(row(&s, "RowHeight").default, Default::Unknown);
        // senkrechte Bildlaufleiste: eigener Abschnitt der Spec
        let s = sections("ScrollBar", &[prop("Orientation", "oVertical")]);
        let o = row(&s, "Orientation");
        assert!(!o.deviates);
        assert_eq!(o.kind, Kind::Enum);
    }
}
