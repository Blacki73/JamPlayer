//! Kopieren, Ausschneiden, Einfügen und Klonen (Z6).
//!
//! Eine Ablage ([`Clip`]) enthält Elemente samt Unterbaum (mit Bindungen) und die Ressourcen,
//! auf die sie verweisen (Bilder und Bildbeschreibungen mit ihren Bildern, Schriften, Skripte
//! der Ereignisse). In die Zwischenablage geht sie als Text-XML mit der Wurzel
//! `jamskin-clipboard` (Inhaltsart [`MIME`], Rückfrage 369), Ressourcen hexadezimal.
//!
//! Beim Einfügen ([`prepare`]) werden
//! - Elementnamen eindeutig gemacht (Namen gelten im ganzen Skin, `skin-layout.md` §7.9) und
//!   Verweise **innerhalb** des eingefügten Teilbaums nachgezogen (Bindungen `Source`, in
//!   mitkopierten Skripten `FindObject('…')` und Bezeichner); Verweise nach außen bleiben;
//! - fehlende Ressourcen mitkopiert; gleichnamige mit gleichem Inhalt wiederverwendet; bei
//!   anderem Inhalt umbenannt und die Verweise der eingefügten Elemente nachgezogen;
//! - Skripte, die auf umbenannte Elemente verweisen, als Kopie unter neuem Namen angelegt
//!   (sonst würde der Handler der Kopie die Originale steuern).

use jam_skin_engine::text::FontDb;
use jam_skin_format::xml::{read_any, write_text_xml, Element};
use jam_skin_format::{Resource, ResourceKind, Skin};

use crate::edit;
use crate::model::refers_to;

/// Inhaltsart der Ablage.
pub const MIME: &str = "application/x-jamplayer-skin-elements";
/// Wurzel des Ablagetexts.
const ROOT: &str = "jamskin-clipboard";

/// Inhalt der Ablage.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Clip {
    /// Formular, aus dem kopiert wurde
    pub form: String,
    /// Elemente (`item`/`control`) mit Unterbaum; beim Klonen das ganze `layout`
    pub elements: Vec<Element>,
    /// Ressourcen, auf die die Elemente verweisen
    pub resources: Vec<Resource>,
}

/// Alle Elementnamen des Skins (alle Formulare, klein).
pub fn skin_names(skin: &Skin) -> Vec<String> {
    let mut out = Vec::new();
    for r in skin
        .resources
        .iter()
        .filter(|r| r.kind == ResourceKind::Layout)
    {
        if let Some((_, root)) = edit::read_doc(&r.data) {
            if root.name == "layout" {
                out.extend(edit::names_in(&root));
            }
        }
    }
    out
}

/// Namen im Teilbaum (Element selbst und alle `item`/`control` darunter).
fn names_under(e: &Element, out: &mut Vec<String>) {
    if matches!(e.name.as_str(), "item" | "control") {
        if let Some(n) = e.get_attr("name").filter(|n| !n.is_empty()) {
            out.push(n.to_owned());
        }
    }
    for c in &e.children {
        names_under(c, out);
    }
}

/// Werte aller Eigenschaften im Teilbaum (Attribut `value`).
fn values_under(e: &Element, out: &mut Vec<String>) {
    if e.name == "property" {
        if let Some(v) = e.get_attr("value") {
            out.push(v.to_owned());
        }
    }
    for c in &e.children {
        values_under(c, out);
    }
}

/// Alle Attributwerte eines Dokuments (für Bildbeschreibungen).
fn all_values(e: &Element, out: &mut Vec<String>) {
    out.extend(e.attributes.iter().map(|(_, v)| v.clone()));
    for c in &e.children {
        all_values(c, out);
    }
}

fn copyable(k: ResourceKind) -> bool {
    matches!(
        k,
        ResourceKind::Image
            | ResourceKind::ImageSet
            | ResourceKind::Bitmap
            | ResourceKind::Font
            | ResourceKind::Script
    )
}

/// Ressourcen, auf die die Elemente verweisen (in Skin-Reihenfolge, ohne Doppelte):
/// Eigenschaftswerte gleich einem Ressourcennamen, Schriften über den Familiennamen,
/// Bildbeschreibungen mit den Bildern, die sie nennen.
pub fn referenced(skin: &Skin, elements: &[Element]) -> Vec<usize> {
    let mut values = Vec::new();
    for e in elements {
        values_under(e, &mut values);
    }
    let fonts = FontDb::from_skin(skin);
    let mut out: Vec<usize> = Vec::new();
    let add = |i: usize, out: &mut Vec<usize>| {
        if !out.contains(&i) {
            out.push(i);
        }
    };
    for (i, r) in skin.resources.iter().enumerate() {
        if !copyable(r.kind) {
            continue;
        }
        let hit = values.iter().any(|v| refers_to(v, &r.name))
            || (r.kind == ResourceKind::Font
                && fonts
                    .embedded()
                    .iter()
                    .filter(|f| f.origin == r.name)
                    .any(|f| {
                        values.iter().any(|v| {
                            v.split(',')
                                .next()
                                .is_some_and(|n| n.trim().eq_ignore_ascii_case(&f.family))
                        })
                    }));
        if hit {
            add(i, &mut out);
        }
    }
    // Bilder der Bildbeschreibungen
    let sets: Vec<usize> = out
        .iter()
        .copied()
        .filter(|&i| skin.resources[i].kind == ResourceKind::ImageSet)
        .collect();
    for s in sets {
        let mut vals = Vec::new();
        if let Ok((_, doc)) = read_any(&skin.resources[s].data) {
            for root in &doc.roots {
                all_values(root, &mut vals);
            }
        }
        for (i, r) in skin.resources.iter().enumerate() {
            if matches!(r.kind, ResourceKind::Image | ResourceKind::Bitmap)
                && vals.iter().any(|v| refers_to(v, &r.name))
            {
                add(i, &mut out);
            }
        }
    }
    out.sort_unstable();
    out
}

/// Ablage aus Elementen des Formulars `form`.
pub fn collect(skin: &Skin, form: &str, elements: Vec<Element>) -> Clip {
    let resources = referenced(skin, &elements)
        .into_iter()
        .map(|i| skin.resources[i].clone())
        .collect();
    Clip {
        form: form.to_owned(),
        elements,
        resources,
    }
}

fn hex(data: &[u8]) -> String {
    let mut s = String::with_capacity(data.len() * 2);
    for b in data {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    let s = s.trim();
    if !s.len().is_multiple_of(2) {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok())
        .collect()
}

/// Ablage als Text (Text-XML).
pub fn to_text(c: &Clip) -> String {
    let mut root = Element::new(ROOT)
        .attr("version", "1")
        .attr("mime", MIME)
        .attr("form", c.form.as_str());
    let mut els = Element::new("elements");
    els.children = c.elements.clone();
    root.children.push(els);
    let mut res = Element::new("resources");
    for r in &c.resources {
        res.children.push(
            Element::new("resource")
                .attr("type", r.kind.code().unwrap_or(0).to_string())
                .attr("name", r.name.as_str())
                .attr("data", hex(&r.data)),
        );
    }
    root.children.push(res);
    write_text_xml(&root)
}

/// Ablage aus Text; `None`, wenn es keine Ablage des Skin-Editors ist.
pub fn from_text(s: &str) -> Option<Clip> {
    let (_, doc) = read_any(s.trim_start_matches('\u{FEFF}').as_bytes()).ok()?;
    let root = doc.roots.into_iter().find(|r| r.name == ROOT)?;
    let mut c = Clip {
        form: root.get_attr("form").unwrap_or("").to_owned(),
        ..Clip::default()
    };
    for g in &root.children {
        match g.name.as_str() {
            "elements" => c.elements = g.children.clone(),
            "resources" => {
                for r in g.children.iter().filter(|r| r.name == "resource") {
                    let code: u8 = r.get_attr("type")?.parse().ok()?;
                    c.resources.push(Resource {
                        kind: ResourceKind::from_code(code),
                        name: r.get_attr("name")?.to_owned(),
                        data: unhex(r.get_attr("data").unwrap_or(""))?,
                    });
                }
            }
            _ => {}
        }
    }
    (!c.elements.is_empty()).then_some(c)
}

/// Ergebnis der Vorbereitung zum Einfügen.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Prepared {
    /// Elemente mit eindeutigen Namen und nachgezogenen Verweisen
    pub elements: Vec<Element>,
    /// neu anzulegende Ressourcen
    pub resources: Vec<Resource>,
    /// umbenannte Elemente (alt, neu)
    pub renamed: Vec<(String, String)>,
    /// umbenannte bzw. kopierte Ressourcen (alt, neu)
    pub renamed_resources: Vec<(String, String)>,
}

/// Namen (Attribut `name` an `item`/`control`) nach `map` ändern.
fn rename_elements(e: &mut Element, map: &[(String, String)]) {
    if matches!(e.name.as_str(), "item" | "control") {
        for (k, v) in e.attributes.iter_mut() {
            if k == "name" {
                if let Some((_, n)) = map.iter().find(|(o, _)| o.eq_ignore_ascii_case(v)) {
                    *v = n.clone();
                }
            }
        }
    }
    for c in &mut e.children {
        rename_elements(c, map);
    }
}

/// Eigenschaftswerte, die auf `old` verweisen, auf `new` ändern (Ressourcen-Verweise).
fn rename_values(e: &mut Element, old: &str, new: &str) {
    if e.name == "property" {
        for (k, v) in e.attributes.iter_mut() {
            if k == "value" && refers_to(v, old) {
                *v = new.to_owned();
            }
        }
    }
    for c in &mut e.children {
        rename_values(c, old, new);
    }
}

/// Bildbeschreibung: Verweise auf das Bild `old` in `new` ändern.
fn rename_in_imageset(data: &[u8], old: &str, new: &str) -> Option<Vec<u8>> {
    let (enc, mut root) = edit::read_doc(data)?;
    fn rec(e: &mut Element, old: &str, new: &str) {
        for (_, v) in e.attributes.iter_mut() {
            if refers_to(v, old) {
                *v = new.to_owned();
            }
        }
        for c in &mut e.children {
            rec(c, old, new);
        }
    }
    rec(&mut root, old, new);
    edit::write_doc(enc, &root).ok()
}

/// Ablage für das Einfügen in `skin` vorbereiten. `copy_scripts`: Skripte immer als Kopie
/// (Formular klonen).
pub fn prepare(skin: &Skin, clip: &Clip, copy_scripts: bool) -> Prepared {
    // 1. Elementnamen eindeutig (gegen den ganzen Skin und die übrigen Namen der Ablage)
    let mut own = Vec::new();
    for e in &clip.elements {
        names_under(e, &mut own);
    }
    let existing = skin_names(skin);
    let mut taken: Vec<String> = existing.clone();
    taken.extend(own.iter().map(|n| n.to_lowercase()));
    let mut map: Vec<(String, String)> = Vec::new();
    for n in &own {
        if existing.iter().any(|t| t.eq_ignore_ascii_case(n)) {
            let new = edit::unique_name(n, &taken);
            taken.push(new.to_lowercase());
            map.push((n.clone(), new));
        }
    }
    let mut elements = clip.elements.clone();
    for e in &mut elements {
        rename_elements(e, &map);
        for (o, n) in &map {
            edit::rename_refs(e, o, n);
        }
    }
    // 2. Ressourcen
    let mut out = Prepared {
        renamed: map.clone(),
        ..Prepared::default()
    };
    let mut added: Vec<String> = Vec::new();
    let mut pending: Vec<Resource> = Vec::new();
    for r in &clip.resources {
        let mut data = r.data.clone();
        let mut force = false;
        if r.kind == ResourceKind::Script {
            if let Some(d) = crate::script::rename_names_in_data(&data, &map) {
                data = d;
                force = true;
            }
            force |= copy_scripts;
        }
        let same = crate::res::name_taken(skin, r.kind, &r.name, None).map(|i| &skin.resources[i]);
        match same {
            Some(x) if !force && x.kind == r.kind && x.data == data => {}
            None if !force && !added.iter().any(|a| a.eq_ignore_ascii_case(&r.name)) => {
                added.push(r.name.clone());
                pending.push(Resource { data, ..r.clone() });
            }
            _ => {
                let new = crate::res::unique_name(skin, r.kind, &r.name, &added);
                added.push(new.clone());
                for e in &mut elements {
                    rename_values(e, &r.name, &new);
                }
                out.renamed_resources.push((r.name.clone(), new.clone()));
                pending.push(Resource {
                    kind: r.kind,
                    name: new,
                    data,
                });
            }
        }
    }
    // umbenannte Bilder auch in mitkopierten Bildbeschreibungen
    for (old, new) in &out.renamed_resources {
        for p in pending
            .iter_mut()
            .filter(|p| p.kind == ResourceKind::ImageSet)
        {
            if let Some(d) = rename_in_imageset(&p.data, old, new) {
                p.data = d;
            }
        }
    }
    out.elements = elements;
    out.resources = pending;
    out
}

#[cfg(test)]
mod tests;
