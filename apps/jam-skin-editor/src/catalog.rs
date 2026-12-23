//! Katalog der Elementklassen aus `docs/spec/skin-object-model-katalog.md` Abschnitt A (Z2) als
//! Datentabelle im Code ([`CATALOG`], erzeugt in `catalog_table.rs`): je Klasse die
//! beobachteten Eigenschaften mit überwiegender Wertart und Aufzählungswerten. Daraus kommen die
//! Werte der Aufzählungs-Editoren und die Wertart (Rückfrage 340).
//!
//! Der Test `catalog_matches_spec` liest die Spec und vergleicht. Neu erzeugen mit
//! `JAM_REGEN_CATALOG=1 cargo test -p jam-skin-editor catalog_matches_spec`, danach
//! `cargo fmt --all`.

#[path = "catalog_table.rs"]
mod table;

pub use table::CATALOG;

/// Eine Klasse des Katalogs (`### \`Klasse\``).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CatClass {
    /// Klassenname im Skin (ohne `TASE`), `<form>` für Formulareigenschaften
    pub class: &'static str,
    pub props: &'static [CatProp],
}

/// Eine beobachtete Eigenschaft.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CatProp {
    /// Pfad (`Fonts.Normal.Color`)
    pub path: &'static str,
    /// überwiegende Wertart (`int`, `bool`, `enum`, `farbe?`, `ressource`, `text`, `float`,
    /// `liste4` …; leer ohne Wert)
    pub kind: &'static str,
    /// beobachtete Aufzählungswerte
    pub enums: &'static [&'static str],
    /// zusammengesetzt (`<property>`)
    pub nested: bool,
}

/// Klasse nach Namen (ohne Groß-/Kleinschreibung).
pub fn class(name: &str) -> Option<&'static CatClass> {
    CATALOG.iter().find(|c| c.class.eq_ignore_ascii_case(name))
}

/// Eigenschaft `path` der Klasse.
pub fn prop(class_name: &str, path: &str) -> Option<&'static CatProp> {
    class(class_name)?
        .props
        .iter()
        .find(|p| p.path.eq_ignore_ascii_case(path))
}

/// Aufzählungswerte für `path`: zuerst die der Klasse, dann die gleichnamiger Eigenschaften
/// anderer Klassen (gleicher letzter Namensteil), ohne Doppelte.
pub fn enum_values(class_name: &str, path: &str) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    let mut add = |vals: &[&'static str]| {
        for v in vals {
            if !out.iter().any(|x| x.eq_ignore_ascii_case(v)) {
                out.push(v);
            }
        }
    };
    if let Some(p) = prop(class_name, path) {
        add(p.enums);
    }
    let last = path.rsplit('.').next().unwrap_or(path);
    for c in CATALOG {
        for p in c.props {
            if p.path
                .rsplit('.')
                .next()
                .unwrap_or(p.path)
                .eq_ignore_ascii_case(last)
            {
                add(p.enums);
            }
        }
    }
    out
}

/// Unmittelbare Untereigenschaften von `path` in der Klasse (`Fonts` → `Normal`, `Hot` …).
pub fn children(class_name: &str, path: &str) -> Vec<&'static str> {
    let Some(c) = class(class_name) else {
        return Vec::new();
    };
    let prefix = format!("{}.", path.to_lowercase());
    let mut out: Vec<&'static str> = Vec::new();
    for p in c.props {
        if p.path.to_lowercase().starts_with(&prefix) {
            let rest = &p.path[prefix.len()..];
            if !rest.contains('.') && !out.iter().any(|x| x.eq_ignore_ascii_case(rest)) {
                out.push(rest);
            }
        }
    }
    out
}

/// Lesen der Spec (für den Abgleich und das Erzeugen der Tabelle).
#[cfg(test)]
pub mod spec {
    /// Eigenschaft wie in der Spec.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Prop {
        pub path: String,
        pub kind: String,
        pub enums: Vec<String>,
        pub nested: bool,
    }

    /// Klasse wie in der Spec.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Class {
        pub class: String,
        pub props: Vec<Prop>,
    }

    fn ticks(s: &str) -> Vec<String> {
        s.split('`')
            .enumerate()
            .filter(|(i, _)| i % 2 == 1)
            .map(|(_, t)| t.to_owned())
            .collect()
    }

    /// Liest Abschnitt A (bis `## B.`).
    pub fn parse(text: &str) -> Result<Vec<Class>, String> {
        let mut out: Vec<Class> = Vec::new();
        let mut in_a = false;
        for (n, line) in text.lines().enumerate() {
            if line.starts_with("## A.") {
                in_a = true;
                continue;
            }
            if line.starts_with("## ") && in_a {
                break;
            }
            if !in_a {
                continue;
            }
            if let Some(h) = line.strip_prefix("### ") {
                let name = ticks(h)
                    .into_iter()
                    .next()
                    .ok_or(format!("Zeile {}", n + 1))?;
                out.push(Class {
                    class: name,
                    props: Vec::new(),
                });
                continue;
            }
            if !line.starts_with("| `") {
                continue;
            }
            let Some(cur) = out.last_mut() else { continue };
            let cells: Vec<&str> = line.trim().trim_matches('|').split('|').collect();
            if cells.len() != 5 {
                return Err(format!("Zeile {}: fünf Spalten erwartet", n + 1));
            }
            let path = ticks(cells[0]).into_iter().next().unwrap_or_default();
            let kind = cells[2]
                .split(',')
                .next()
                .and_then(|k| k.split_whitespace().next())
                .unwrap_or("")
                .to_owned();
            cur.props.push(Prop {
                path,
                kind,
                enums: ticks(cells[4]),
                nested: cells[3].contains("<property>"),
            });
        }
        Ok(out)
    }

    /// Rust-Quelltext der Tabelle.
    pub fn render(classes: &[Class]) -> String {
        let lit = |s: &str| format!("{s:?}");
        let mut s = String::from(
            "//! Erzeugt aus `docs/spec/skin-object-model-katalog.md` (siehe `catalog.rs`); nicht \
             von\n//! Hand ändern: `JAM_REGEN_CATALOG=1 cargo test -p jam-skin-editor \
             catalog_matches_spec`.\n\n\
             use super::{CatClass, CatProp};\n\n\
             /// Klassen des Katalogs in Spec-Reihenfolge.\n\
             pub const CATALOG: &[CatClass] = &[\n",
        );
        for c in classes {
            s.push_str(&format!(
                "    CatClass {{\n        class: {},\n        props: &[\n",
                lit(&c.class)
            ));
            for p in &c.props {
                let e: Vec<String> = p.enums.iter().map(|x| lit(x)).collect();
                s.push_str(&format!(
                    "            CatProp {{ path: {}, kind: {}, enums: &[{}], nested: {} }},\n",
                    lit(&p.path),
                    lit(&p.kind),
                    e.join(", "),
                    p.nested
                ));
            }
            s.push_str("        ],\n    },\n");
        }
        s.push_str("];\n");
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Die Tabelle im Code entspricht dem Katalog (Z2).
    #[test]
    fn catalog_matches_spec() {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/spec/skin-object-model-katalog.md");
        let text = std::fs::read_to_string(&p).unwrap();
        let parsed = spec::parse(&text).unwrap();
        if std::env::var_os("JAM_REGEN_CATALOG").is_some() {
            let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/catalog_table.rs");
            std::fs::write(&out, spec::render(&parsed)).unwrap();
            return;
        }
        assert!(parsed.len() >= 40, "{} Klassen", parsed.len());
        assert_eq!(parsed.len(), CATALOG.len());
        for (a, b) in parsed.iter().zip(CATALOG) {
            assert_eq!(a.class, b.class);
            assert_eq!(a.props.len(), b.props.len(), "{}", a.class);
            for (p, q) in a.props.iter().zip(b.props) {
                let e: Vec<&str> = p.enums.iter().map(String::as_str).collect();
                assert_eq!(
                    (p.path.as_str(), p.kind.as_str(), e.as_slice(), p.nested),
                    (q.path, q.kind, q.enums, q.nested),
                    "{}",
                    a.class
                );
            }
        }
    }

    #[test]
    fn lookups() {
        let a = enum_values("LayoutContainer", "Alignment");
        assert!(
            a.starts_with(&["laClient", "laBottom", "laLeft", "laRight"]),
            "{a:?}"
        );
        assert_eq!(prop("Button", "Fonts.Normal.Quality").unwrap().kind, "enum");
        let f = children("Button", "Fonts");
        assert!(f.contains(&"Normal") && f.contains(&"Hot"), "{f:?}");
        assert!(class("<form>").is_some());
    }
}
