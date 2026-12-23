//! Vorgabewerte der Elementklassen aus `docs/spec/skin-editor-properties.md` (E0) als
//! Datentabelle im Code ([`CLASSES`], erzeugt in `defaults_table.rs`).
//!
//! Der Test `table_matches_spec` liest die Spec und vergleicht sie mit der Tabelle. Neu erzeugt
//! wird die Tabelle mit
//! `JAM_REGEN_DEFAULTS=1 cargo test -p jam-skin-editor table_matches_spec`, danach
//! `cargo fmt --all` (der Vergleich prüft Inhalt, nicht Formatierung).
//!
//! Regeln (Z1, Rückfrage 331): Eine Vorgabe gilt nur, wenn die Spec sie nennt; sonst heißt sie
//! „unbekannt“ und wird nie geraten. Werte mit `[OCR?]` sind gekennzeichnet und werden nicht
//! verglichen. Zusammengesetzte Vorgaben (`(TASE…)`) und Bildgrößen der Vorlage (`20x21`) sind
//! keine vergleichbaren Werte.

#[path = "defaults_table.rs"]
mod table;

pub use table::CLASSES;

/// Eine Klasse der Spec (Abschnitt `## TASE…`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpecClass {
    /// Klassenname im Original-Editor, z. B. `TASEButton`
    pub class: &'static str,
    /// Eigenschaften in Spec-Reihenfolge
    pub props: &'static [SpecProp],
    /// Ereignisse
    pub events: &'static [&'static str],
}

/// Eine Eigenschaft mit beobachteter Vorgabe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpecProp {
    /// Name (bei `truncated` der sichtbare Anfang ohne „...“)
    pub name: &'static str,
    /// Name in der Spec abgeschnitten (`[abgeschnitten]`)
    pub truncated: bool,
    /// Vorgabe wie in der Spec (ohne Backticks; leer bei „(leer)“)
    pub default: &'static str,
    /// Vorgabe „(leer)“
    pub empty: bool,
    /// Vorgabe mit `[OCR?]` gekennzeichnet
    pub ocr: bool,
    /// aufklappbar (Spalte „Unter“ ✓)
    pub nested: bool,
}

impl SpecProp {
    /// Passt der Eigenschaftsname `name` (ohne Beachtung der Groß-/Kleinschreibung; bei
    /// abgeschnittenem Namen als Anfang)?
    pub fn matches(&self, name: &str) -> bool {
        if self.truncated {
            name.len() >= self.name.len()
                && name
                    .get(..self.name.len())
                    .is_some_and(|p| p.eq_ignore_ascii_case(self.name))
        } else {
            name.eq_ignore_ascii_case(self.name)
        }
    }

    /// Ist die Vorgabe ein vergleichbarer Wert (nicht OCR-unsicher, nicht zusammengesetzt,
    /// keine Bildgröße der Vorlage)?
    pub fn comparable(&self) -> bool {
        !self.ocr && !is_composite(self.default) && !is_template_image(self.default)
    }
}

impl SpecClass {
    /// Eigenschaft nach Namen.
    pub fn prop(&self, name: &str) -> Option<&'static SpecProp> {
        self.props.iter().find(|p| p.matches(name))
    }

    /// Vorgabe von `Orientation`, falls genannt (unterscheidet doppelte Abschnitte).
    pub fn orientation(&self) -> Option<&'static str> {
        self.props
            .iter()
            .find(|p| p.name == "Orientation")
            .map(|p| p.default)
    }
}

/// `(TASE…)` bzw. `(…)` mit Text: zusammengesetzte Eigenschaft ohne einzelnen Wert.
pub fn is_composite(v: &str) -> bool {
    v.starts_with("(TASE") || (v.starts_with('(') && v.chars().any(char::is_alphabetic))
}

/// `20x21`: Größe des Bildes aus der Projektvorlage, kein Wert des Skins.
pub fn is_template_image(v: &str) -> bool {
    let Some((a, b)) = v.split_once('x') else {
        return false;
    };
    !a.is_empty()
        && !b.is_empty()
        && a.chars().all(|c| c.is_ascii_digit())
        && b.chars().all(|c| c.is_ascii_digit())
}

/// Klasse der Spec zur Engine-Klasse `class` (`Button` → `TASEButton`). Gibt es mehrere
/// Abschnitte (waagerecht/senkrecht), entscheidet `orientation` (Wert der Eigenschaft
/// `Orientation` des Elements); ohne Wert gilt der erste Abschnitt.
pub fn class_for(class: &str, orientation: Option<&str>) -> Option<&'static SpecClass> {
    if class.is_empty() {
        return None;
    }
    let want = format!("TASE{class}");
    let mut all = CLASSES
        .iter()
        .filter(|c| c.class.eq_ignore_ascii_case(&want))
        .peekable();
    let first = *all.peek()?;
    if let Some(o) = orientation {
        if let Some(c) = all.find(|c| c.orientation().is_some_and(|d| d.eq_ignore_ascii_case(o))) {
            return Some(c);
        }
    }
    Some(first)
}

/// Gruppen der Eigenschaften (Z1, Vorschlag Rückfrage 332): Die Spec nennt keine Basisklassen.
/// Abgeleitet aus der Tabelle: Eigenschaften, die alle Klassen haben, und solche, die alle
/// Steuerelemente (Klassen mit `PlaceInfo`) haben.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    /// nur diese Klasse
    Class,
    /// allen Steuerelementen gemeinsam
    Controls,
    /// allen Elementen gemeinsam
    All,
    /// im Skin gesetzt, aber nicht in der Spec der Klasse
    Other,
}

fn in_all(name: &str, filter: impl Fn(&SpecClass) -> bool) -> bool {
    let mut any = false;
    for c in CLASSES.iter().filter(|c| filter(c)) {
        any = true;
        if c.prop(name).is_none() {
            return false;
        }
    }
    any
}

/// Gruppe der Eigenschaft `name` in der Klasse `class`.
pub fn group_of(class: &SpecClass, name: &str) -> Group {
    if class.prop(name).is_none() {
        return Group::Other;
    }
    if in_all(name, |_| true) {
        Group::All
    } else if class.prop("PlaceInfo").is_some() && in_all(name, |c| c.prop("PlaceInfo").is_some()) {
        Group::Controls
    } else {
        Group::Class
    }
}

/// Spec lesen (nur für den Abgleich im Test und das Neuerzeugen).
#[cfg(test)]
pub mod spec {
    /// Eigenschaft aus der Spec (besitzende Werte).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Prop {
        pub name: String,
        pub truncated: bool,
        pub default: String,
        pub empty: bool,
        pub ocr: bool,
        pub nested: bool,
    }

    /// Klasse aus der Spec.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Class {
        pub class: String,
        pub props: Vec<Prop>,
        pub events: Vec<String>,
    }

    fn ticked(s: &str) -> Option<(&str, &str)> {
        let s = s.trim().strip_prefix('`')?;
        let end = s.find('`')?;
        Some((&s[..end], s[end + 1..].trim()))
    }

    /// Liest alle Abschnitte `## \`TASE…\`` mit Tabelle und `Ereignisse:`.
    pub fn parse(text: &str) -> Result<Vec<Class>, String> {
        let mut out: Vec<Class> = Vec::new();
        for (n, line) in text.lines().enumerate() {
            let err = |m: &str| format!("Zeile {}: {m}", n + 1);
            if let Some(h) = line.strip_prefix("## ") {
                if let Some((name, _)) = ticked(h).filter(|(c, _)| c.starts_with("TASE")) {
                    out.push(Class {
                        class: name.to_owned(),
                        props: Vec::new(),
                        events: Vec::new(),
                    });
                }
                continue;
            }
            let Some(cur) = out.last_mut() else {
                continue;
            };
            if let Some(ev) = line.strip_prefix("Ereignisse:") {
                cur.events = ev
                    .split(',')
                    .filter_map(|e| ticked(e).map(|(n, _)| n.to_owned()))
                    .collect();
                continue;
            }
            if !line.starts_with("| `") {
                continue;
            }
            let cells: Vec<&str> = line.trim().trim_matches('|').split('|').collect();
            if cells.len() != 3 {
                return Err(err("Tabellenzeile ohne drei Spalten"));
            }
            let (name, rest) = ticked(cells[0]).ok_or_else(|| err("Name ohne Backticks"))?;
            let truncated = rest.contains("[abgeschnitten]");
            let name = if truncated {
                name.trim_end_matches('.').trim()
            } else {
                name
            };
            let v = cells[1].trim();
            let (default, empty, ocr) = if v == "(leer)" {
                (String::new(), true, false)
            } else {
                let (d, rest) = ticked(v).ok_or_else(|| err("Vorgabe ohne Backticks"))?;
                (d.to_owned(), false, rest.contains("[OCR?]"))
            };
            cur.props.push(Prop {
                name: name.to_owned(),
                truncated,
                default,
                empty,
                ocr,
                nested: cells[2].contains('✓'),
            });
        }
        Ok(out)
    }

    fn lit(s: &str) -> String {
        format!("{s:?}")
    }

    /// Rust-Quelltext der Tabelle.
    pub fn render(classes: &[Class]) -> String {
        let mut s = String::from(
            "//! Erzeugt aus `docs/spec/skin-editor-properties.md` (siehe `defaults.rs`); nicht von\n\
             //! Hand ändern: `JAM_REGEN_DEFAULTS=1 cargo test -p jam-skin-editor table_matches_spec`.\n\n\
             use super::{SpecClass, SpecProp};\n\n\
             /// Klassen der Spec in Spec-Reihenfolge.\n\
             pub const CLASSES: &[SpecClass] = &[\n",
        );
        for c in classes {
            s.push_str(&format!(
                "    SpecClass {{\n        class: {},\n        props: &[\n",
                lit(&c.class)
            ));
            for p in &c.props {
                s.push_str(&format!(
                    "            SpecProp {{ name: {}, truncated: {}, default: {}, empty: {}, \
                     ocr: {}, nested: {} }},\n",
                    lit(&p.name),
                    p.truncated,
                    lit(&p.default),
                    p.empty,
                    p.ocr,
                    p.nested
                ));
            }
            let ev: Vec<String> = c.events.iter().map(|e| lit(e)).collect();
            s.push_str(&format!(
                "        ],\n        events: &[{}],\n    }},\n",
                ev.join(", ")
            ));
        }
        s.push_str("];\n");
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec_text() -> String {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/spec/skin-editor-properties.md");
        std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
    }

    /// Die Tabelle im Code entspricht der Spec (Z1). Mit `JAM_REGEN_DEFAULTS=1` wird sie neu
    /// geschrieben.
    #[test]
    fn table_matches_spec() {
        let parsed = spec::parse(&spec_text()).unwrap();
        if std::env::var_os("JAM_REGEN_DEFAULTS").is_some() {
            let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/defaults_table.rs");
            std::fs::write(&p, spec::render(&parsed)).unwrap();
            return;
        }
        assert!(parsed.len() >= 20, "{} Klassen", parsed.len());
        assert_eq!(parsed.len(), CLASSES.len(), "Zahl der Klassen");
        for (a, b) in parsed.iter().zip(CLASSES) {
            assert_eq!(a.class, b.class);
            assert_eq!(a.events, b.events, "{}", a.class);
            assert_eq!(a.props.len(), b.props.len(), "{}", a.class);
            for (p, q) in a.props.iter().zip(b.props) {
                let want = (
                    p.name.as_str(),
                    p.truncated,
                    p.default.as_str(),
                    p.empty,
                    p.ocr,
                    p.nested,
                );
                let got = (q.name, q.truncated, q.default, q.empty, q.ocr, q.nested);
                assert_eq!(want, got, "{}", a.class);
            }
        }
    }

    #[test]
    fn lookup_variants_and_groups() {
        let b = class_for("Button", None).unwrap();
        assert_eq!(b.class, "TASEButton");
        let fps = b.prop("framesperstate").unwrap();
        assert_eq!((fps.default, fps.comparable()), ("4", true));
        // OCR-unsicher, zusammengesetzt, Bildgröße der Vorlage: nicht vergleichbar
        assert!(b.prop("AutoSize").unwrap().ocr);
        assert!(!b.prop("PlaceInfo").unwrap().comparable());
        assert!(!b.prop("Skin").unwrap().comparable());
        assert!(b.prop("Caption").unwrap().empty);
        // waagerecht/senkrecht
        assert_eq!(
            class_for("ScrollBar", Some("oVertical"))
                .unwrap()
                .orientation(),
            Some("oVertical")
        );
        assert_eq!(
            class_for("ScrollBar", None).unwrap().orientation(),
            Some("oHorizontal")
        );
        // abgeschnittener Name passt als Anfang
        let s = class_for("Slider", None).unwrap();
        assert!(s.prop("SkinThumbCenterOffset").is_some_and(|p| p.truncated));
        // unbekannte Klasse
        assert!(class_for("MLTable", None).is_none());
        assert!(class_for("", None).is_none());
        // Gruppen
        assert_eq!(group_of(b, "Bindings"), Group::All);
        assert_eq!(group_of(b, "PlaceInfo"), Group::Controls);
        assert_eq!(group_of(b, "FramesPerState"), Group::Class);
        assert_eq!(group_of(b, "Erfunden"), Group::Other);
    }
}
