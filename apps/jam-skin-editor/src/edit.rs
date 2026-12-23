//! Bearbeiten (Z2): Pfade zu Elementen im Layout, Eigenschaften setzen/zurücksetzen,
//! Strukturänderungen (anlegen, löschen, duplizieren, umbenennen, verschieben, Formulare) und
//! die Befehlsliste für Rückgängig/Wiederholen.
//!
//! Jeder Schritt ist eine Liste von Ressourcen-Änderungen ([`Change`]): Layout-Dokumente werden
//! nach jeder Änderung neu kodiert (in ihrer bisherigen Kodierung, neue Formulare als SXML);
//! Rückgängig setzt die vorigen Bytes wieder ein. Unveränderte Ressourcen bleiben bytegleich.

use jam_skin_format::xml::{
    read_any, write_bxml, write_sxml, write_text_xml, Element, XmlEncoding,
};
use jam_skin_format::{Resource, ResourceKind, Skin};

/// Ein Schritt im Pfad: Hintergrundobjekt (`item`) oder Steuerelement (`control`) mit Index
/// unter allen gleichartigen Kindern (über alle `items`- bzw. `controls`-Gruppen).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PathStep {
    pub item: bool,
    pub idx: usize,
}

/// Pfad vom Wurzelelement `layout` (leer = das Formular selbst).
pub type ElPath = Vec<PathStep>;

fn group(item: bool) -> (&'static str, &'static str) {
    if item {
        ("items", "item")
    } else {
        ("controls", "control")
    }
}

/// Kann `el` Kinder der Art `item` aufnehmen? (Wurzel und Hintergrundobjekte; Steuerelemente
/// nur Steuerelemente, `skin-object-model.md` §3.)
pub fn holds(el: &Element, item: bool) -> bool {
    !item || el.name == "item" || el.name == "layout"
}

/// Kinder einer Art in Dokumentreihenfolge.
pub fn kids(el: &Element, item: bool) -> Vec<&Element> {
    let (g, c) = group(item);
    el.children
        .iter()
        .filter(|x| x.name == g)
        .flat_map(|x| x.children.iter().filter(move |y| y.name == c))
        .collect()
}

/// (Gruppe, Position) des `idx`-ten Kinds.
fn locate(el: &Element, item: bool, idx: usize) -> Option<(usize, usize)> {
    let (g, c) = group(item);
    let mut n = 0;
    for (gi, x) in el.children.iter().enumerate().filter(|(_, x)| x.name == g) {
        for (ci, y) in x.children.iter().enumerate() {
            if y.name == c {
                if n == idx {
                    return Some((gi, ci));
                }
                n += 1;
            }
        }
    }
    None
}

fn kid_mut(el: &mut Element, item: bool, idx: usize) -> Option<&mut Element> {
    let (gi, ci) = locate(el, item, idx)?;
    Some(&mut el.children[gi].children[ci])
}

fn remove_kid(el: &mut Element, item: bool, idx: usize) -> Option<Element> {
    let (gi, ci) = locate(el, item, idx)?;
    Some(el.children[gi].children.remove(ci))
}

/// Kind an Position `idx` einfügen (am Ende bei `idx` ≥ Anzahl); legt die Gruppe an, wenn sie
/// fehlt (`items` vor `controls`).
fn insert_kid(el: &mut Element, item: bool, idx: usize, child: Element) {
    let (g, c) = group(item);
    if let Some((gi, ci)) = locate(el, item, idx) {
        el.children[gi].children.insert(ci, child);
        return;
    }
    // ans Ende der letzten Gruppe
    if let Some(gi) = el.children.iter().rposition(|x| x.name == g) {
        el.children[gi].children.push(child);
        return;
    }
    let grp = Element::new(g).child(child);
    let at = if item {
        el.children
            .iter()
            .position(|x| x.name == "controls")
            .unwrap_or(el.children.len())
    } else {
        el.children.len()
    };
    let _ = c;
    el.children.insert(at, grp);
}

/// Element am Pfad.
pub fn get<'a>(root: &'a Element, path: &[PathStep]) -> Option<&'a Element> {
    let mut el = root;
    for s in path {
        el = *kids(el, s.item).get(s.idx)?;
    }
    Some(el)
}

/// Element am Pfad (veränderbar).
pub fn get_mut<'a>(root: &'a mut Element, path: &[PathStep]) -> Option<&'a mut Element> {
    let mut el = root;
    for s in path {
        el = kid_mut(el, s.item, s.idx)?;
    }
    Some(el)
}

/// Alle Elemente in der Reihenfolge der Engine (Element, Hintergrund-Kinder, Steuerelemente),
/// ohne die Wurzel; mit Tiefe (1 = unter dem Formular).
pub fn walk(root: &Element) -> Vec<(ElPath, usize)> {
    fn rec(el: &Element, path: &mut ElPath, out: &mut Vec<(ElPath, usize)>) {
        for item in [true, false] {
            if item && !holds(el, true) {
                continue;
            }
            for (i, _) in kids(el, item).iter().enumerate() {
                path.push(PathStep { item, idx: i });
                out.push((path.clone(), path.len()));
                let child = get_child(el, item, i);
                rec(child, path, out);
                path.pop();
            }
        }
    }
    fn get_child(el: &Element, item: bool, i: usize) -> &Element {
        kids(el, item)[i]
    }
    let mut out = Vec::new();
    rec(root, &mut Vec::new(), &mut out);
    out
}

// ---------- Eigenschaften ----------

/// Adresse eines Werts: Kette von `property`-Namen und Attribut (`value`, bei `PlaceInfo`
/// z. B. `margins`). Leere Kette = Attribut am Element selbst (`name`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PropKey {
    pub names: Vec<String>,
    pub attr: String,
}

impl PropKey {
    /// `Font.Height` → Kette mit Attribut `value`.
    pub fn value(path: &str) -> PropKey {
        PropKey {
            names: path.split('.').map(str::to_owned).collect(),
            attr: "value".into(),
        }
    }

    /// Attribut `attr` der Eigenschaft `path`.
    pub fn attr(path: &str, attr: &str) -> PropKey {
        PropKey {
            names: path.split('.').map(str::to_owned).collect(),
            attr: attr.into(),
        }
    }

    /// Anzeige (`PlaceInfo.margins`, `Font.Height`).
    pub fn label(&self) -> String {
        let mut s = self.names.join(".");
        if self.attr != "value" {
            if !s.is_empty() {
                s.push('.');
            }
            s.push_str(&self.attr);
        }
        s
    }
}

fn is_prop(e: &Element, name: &str) -> bool {
    e.name == "property"
        && e.get_attr("name")
            .is_some_and(|n| n.eq_ignore_ascii_case(name))
}

/// `property`-Element zur Kette (ohne Attribut).
pub fn find_prop<'a>(el: &'a Element, names: &[String]) -> Option<&'a Element> {
    let (first, rest) = names.split_first()?;
    let props = el.children.iter().find(|c| c.name == "properties")?;
    let mut p = props.children.iter().find(|c| is_prop(c, first))?;
    for n in rest {
        p = p.children.iter().find(|c| is_prop(c, n))?;
    }
    Some(p)
}

/// Gesetzter Wert.
pub fn get_value(el: &Element, key: &PropKey) -> Option<String> {
    if key.names.is_empty() {
        return el.get_attr(&key.attr).map(str::to_owned);
    }
    find_prop(el, &key.names)?
        .get_attr(&key.attr)
        .map(str::to_owned)
}

fn set_attr(e: &mut Element, k: &str, v: &str) {
    match e.attributes.iter_mut().find(|(x, _)| x == k) {
        Some(a) => a.1 = v.to_owned(),
        None => e.attributes.push((k.to_owned(), v.to_owned())),
    }
}

fn remove_attr(e: &mut Element, k: &str) -> bool {
    let n = e.attributes.len();
    e.attributes.retain(|(x, _)| x != k);
    n != e.attributes.len()
}

/// Wert setzen (`Some`) oder entfernen (`None` = Vorgabe gilt). Beim Entfernen werden leer
/// gewordene `property`-Elemente (nur `name`, keine Kinder) mit entfernt.
pub fn set_value(el: &mut Element, key: &PropKey, v: Option<&str>) {
    if key.names.is_empty() {
        match v {
            Some(v) => set_attr(el, &key.attr, v),
            None => {
                remove_attr(el, &key.attr);
            }
        }
        return;
    }
    if v.is_none() && find_prop(el, &key.names).is_none() {
        return;
    }
    let pi = match el.children.iter().position(|c| c.name == "properties") {
        Some(i) => i,
        None => {
            // `properties` steht vor `items`/`controls`
            let at = el
                .children
                .iter()
                .position(|c| c.name == "items" || c.name == "controls")
                .unwrap_or(el.children.len());
            el.children.insert(at, Element::new("properties"));
            at
        }
    };
    fn rec(parent: &mut Element, names: &[String], attr: &str, v: Option<&str>) {
        let (first, rest) = names.split_first().expect("Kette nicht leer");
        let idx = match parent.children.iter().position(|c| is_prop(c, first)) {
            Some(i) => i,
            None => {
                parent
                    .children
                    .push(Element::new("property").attr("name", first.as_str()));
                parent.children.len() - 1
            }
        };
        let p = &mut parent.children[idx];
        if rest.is_empty() {
            match v {
                Some(v) => set_attr(p, attr, v),
                None => {
                    remove_attr(p, attr);
                }
            }
        } else {
            rec(p, rest, attr, v);
        }
        let p = &parent.children[idx];
        let empty = p.children.is_empty() && p.attributes.iter().all(|(k, _)| k == "name");
        if v.is_none() && empty {
            parent.children.remove(idx);
        }
    }
    rec(&mut el.children[pi], &key.names, &key.attr, v);
    if v.is_none() && el.children[pi].children.is_empty() {
        el.children.remove(pi);
    }
}

/// Attribute einer Bindung in der Reihenfolge der Editorfelder (`skin-binding-expressions.md`).
pub const BINDING_ATTRS: [&str; 5] = [
    "TargetPin",
    "Source",
    "SourcePin",
    "Expression",
    "TextFormat",
];

/// Adresse der Bindung Nr. `idx` (`None` = neue Bindung) im Inspektor (Z5).
pub fn binding_key(idx: Option<usize>) -> PropKey {
    PropKey {
        names: vec!["Bindings".into()],
        attr: idx.map_or_else(|| "#new".to_owned(), |i| format!("#{i}")),
    }
}

/// Bindungsadresse: `Some(None)` = neu, `Some(Some(i))` = Nr. `i`; `None` = keine Bindung.
pub fn binding_index(key: &PropKey) -> Option<Option<usize>> {
    if key.names.len() != 1 || !key.names[0].eq_ignore_ascii_case("Bindings") {
        return None;
    }
    let n = key.attr.strip_prefix('#')?;
    if n == "new" {
        return Some(None);
    }
    n.parse().ok().map(Some)
}

/// Bindung Nr. `idx` (`None` = neu anhängen) setzen oder (`values` = `None`) entfernen; leere
/// Felder entfallen. Liefert den Index der Bindung.
pub fn set_binding(
    el: &mut Element,
    idx: Option<usize>,
    values: Option<&[String]>,
) -> Option<usize> {
    if values.is_none() && find_prop(el, &["Bindings".to_owned()]).is_none() {
        return None;
    }
    // Eigenschaft sicherstellen (legt `properties`/`Bindings` an)
    set_value(el, &PropKey::attr("Bindings", "name"), Some("Bindings"));
    let pi = el.children.iter().position(|c| c.name == "properties")?;
    let props = &mut el.children[pi];
    let bi = props.children.iter().position(|c| is_prop(c, "Bindings"))?;
    let b = &mut props.children[bi];
    let links: Vec<usize> = b
        .children
        .iter()
        .enumerate()
        .filter(|(_, c)| c.name == "link")
        .map(|(i, _)| i)
        .collect();
    let result = match values {
        Some(v) => {
            let mut link = Element::new("link");
            for (a, x) in BINDING_ATTRS.iter().zip(v) {
                if !x.trim().is_empty() {
                    link = link.attr(*a, x.trim());
                }
            }
            match idx.and_then(|i| links.get(i)) {
                Some(&ci) => {
                    b.children[ci] = link;
                    idx
                }
                None => {
                    b.children.push(link);
                    Some(links.len())
                }
            }
        }
        None => {
            if let Some(&ci) = idx.and_then(|i| links.get(i)) {
                b.children.remove(ci);
            }
            None
        }
    };
    if b.children.is_empty() {
        props.children.remove(bi);
        if props.children.is_empty() {
            el.children.remove(pi);
        }
    }
    result
}

/// Ganze Eigenschaft entfernen (mit Untereigenschaften).
pub fn remove_prop(el: &mut Element, names: &[String]) {
    let Some((last, parents)) = names.split_last() else {
        return;
    };
    let Some(pi) = el.children.iter().position(|c| c.name == "properties") else {
        return;
    };
    let mut p = &mut el.children[pi];
    for n in parents {
        let Some(i) = p.children.iter().position(|c| is_prop(c, n)) else {
            return;
        };
        p = &mut p.children[i];
    }
    p.children.retain(|c| !is_prop(c, last));
}

// ---------- Namen ----------

/// Alle Elementnamen im Layout (klein).
pub fn names_in(root: &Element) -> Vec<String> {
    walk(root)
        .iter()
        .filter_map(|(p, _)| get(root, p)?.get_attr("name").map(str::to_lowercase))
        .collect()
}

/// Gültiger Elementname: Buchstabe oder `_` am Anfang, dann Buchstaben, Ziffern, `_`
/// (wie Bezeichner in Skripten und Bindings).
pub fn valid_name(n: &str) -> Result<(), &'static str> {
    let mut ch = n.chars();
    match ch.next() {
        None => Err("err.name_empty"),
        Some(c) if !(c.is_alphabetic() || c == '_') => Err("err.name_chars"),
        _ if !ch.all(|c| c.is_alphanumeric() || c == '_') => Err("err.name_chars"),
        _ => Ok(()),
    }
}

/// Freier Name nach dem Muster `Basis` + Zahl (Ziffern am Ende von `base` werden ersetzt).
pub fn unique_name(base: &str, taken: &[String]) -> String {
    let stem = base.trim_end_matches(|c: char| c.is_ascii_digit());
    let stem = if stem.is_empty() { "Element" } else { stem };
    if !taken.iter().any(|t| t.eq_ignore_ascii_case(base)) && !base.is_empty() {
        return base.to_owned();
    }
    (1..)
        .map(|n| format!("{stem}{n}"))
        .find(|c| !taken.iter().any(|t| t.eq_ignore_ascii_case(c)))
        .expect("unendlich viele Namen")
}

/// Bindungen auf den alten Namen nachziehen: `link Source="alt"` im Layout (Rückfrage 343).
/// Liefert die Zahl der geänderten Verweise.
pub fn rename_refs(root: &mut Element, old: &str, new: &str) -> usize {
    let mut n = 0;
    fn rec(e: &mut Element, old: &str, new: &str, n: &mut usize) {
        if e.name == "link" {
            for (k, v) in e.attributes.iter_mut() {
                if k == "Source" && v.eq_ignore_ascii_case(old) {
                    *v = new.to_owned();
                    *n += 1;
                }
            }
        }
        for c in &mut e.children {
            rec(c, old, new, n);
        }
    }
    rec(root, old, new, &mut n);
    n
}

// ---------- Struktur ----------

/// Wohin beim Verschieben.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Before,
    After,
    Into,
}

/// Neues Element der Klasse (Rückfrage 342): Hintergrundobjekte (`Layout…`) als `item` mit
/// `Alignment = laClient`, Steuerelemente als `control` mit `PlaceInfo` (links oben verankert,
/// Abstand 0, Größe 40 × 20). Alle übrigen Eigenschaften bleiben ungesetzt (Vorgaben).
pub fn new_element(class: &str, name: &str) -> Element {
    let item = is_item_class(class);
    let props = if item {
        Element::new("properties").child(
            Element::new("property")
                .attr("name", "Alignment")
                .attr("value", "laClient"),
        )
    } else {
        Element::new("properties").child(
            Element::new("property")
                .attr("name", "PlaceInfo")
                .attr("anchors", "1,1,0,0")
                .attr("margins", "0,0,0,0")
                .attr("Size", "40,20"),
        )
    };
    Element::new(if item { "item" } else { "control" })
        .attr("class", class)
        .attr("name", name)
        .child(props)
}

/// Hintergrundklasse (`Layout…`)?
pub fn is_item_class(class: &str) -> bool {
    class.starts_with("Layout")
}

/// Element einfügen: in `parent` (Pfad) an Position `idx` seiner Art. Liefert den neuen Pfad.
pub fn insert(root: &mut Element, parent: &[PathStep], idx: usize, el: Element) -> Option<ElPath> {
    let item = el.name == "item";
    let p = get_mut(root, parent)?;
    if !holds(p, item) {
        return None;
    }
    let n = kids(p, item).len();
    let idx = idx.min(n);
    insert_kid(p, item, idx, el);
    let mut path = parent.to_vec();
    path.push(PathStep { item, idx });
    Some(path)
}

/// Element entfernen.
pub fn remove(root: &mut Element, path: &[PathStep]) -> Option<Element> {
    let (last, parent) = path.split_last()?;
    remove_kid(get_mut(root, parent)?, last.item, last.idx)
}

/// Neue Namen für ein Element und alle Unterelemente (eindeutig im Layout).
pub fn rename_all_unique(el: &mut Element, taken: &mut Vec<String>) {
    if let Some(n) = el.get_attr("name").map(str::to_owned) {
        let u = unique_name(&n, taken);
        taken.push(u.to_lowercase());
        set_attr(el, "name", &u);
    }
    for c in &mut el.children {
        if matches!(c.name.as_str(), "items" | "controls") {
            for k in &mut c.children {
                rename_all_unique(k, taken);
            }
        }
    }
}

const MARK: &str = "__jam_mark";

fn find_marked(root: &Element) -> Option<ElPath> {
    if root.get_attr(MARK).is_some() {
        return Some(Vec::new());
    }
    walk(root)
        .into_iter()
        .map(|(p, _)| p)
        .find(|p| get(root, p).is_some_and(|e| e.get_attr(MARK).is_some()))
}

/// Element `from` verschieben: vor/hinter `target` oder als letztes Kind hinein. Liefert den
/// neuen Pfad oder `None`, wenn das Ziel unzulässig ist (eigener Unterbaum, falsche Art).
pub fn move_to(
    root: &mut Element,
    from: &[PathStep],
    target: &[PathStep],
    place: Place,
) -> Option<ElPath> {
    if from.is_empty() || target.starts_with(from) {
        return None;
    }
    if place != Place::Into && target.is_empty() {
        return None;
    }
    let item = from.last()?.item;
    // Ziel prüfen
    let tparent: &[PathStep] = match place {
        Place::Into => target,
        _ => &target[..target.len() - 1],
    };
    if !holds(get(root, tparent)?, item) {
        return None;
    }
    if place != Place::Into && target.last()?.item != item {
        // vor/hinter ein Element anderer Art: an Anfang bzw. Ende der eigenen Art
        let mut work = root.clone();
        set_attr(get_mut(&mut work, tparent)?, MARK, "1");
        let el = remove(&mut work, from)?;
        let pp = find_marked(&work)?;
        remove_attr(get_mut(&mut work, &pp)?, MARK);
        let n = kids(get(&work, &pp)?, item).len();
        let idx = if place == Place::Before { 0 } else { n };
        let path = insert(&mut work, &pp, idx, el)?;
        *root = work;
        return Some(path);
    }
    let mut work = root.clone();
    set_attr(get_mut(&mut work, target)?, MARK, "1");
    let el = remove(&mut work, from)?;
    let tp = find_marked(&work)?;
    remove_attr(get_mut(&mut work, &tp)?, MARK);
    let path = match place {
        Place::Into => {
            let n = kids(get(&work, &tp)?, item).len();
            insert(&mut work, &tp, n, el)?
        }
        Place::Before | Place::After => {
            let (last, parent) = tp.split_last()?;
            let idx = last.idx + usize::from(place == Place::After);
            insert(&mut work, parent, idx, el)?
        }
    };
    *root = work;
    Some(path)
}

/// Unter den Geschwistern gleicher Art nach oben (`-1`) bzw. unten (`+1`).
pub fn move_sibling(root: &mut Element, path: &[PathStep], delta: isize) -> Option<ElPath> {
    let (last, parent) = path.split_last()?;
    let n = kids(get(root, parent)?, last.item).len() as isize;
    let j = last.idx as isize + delta;
    if !(0..n).contains(&j) {
        return None;
    }
    let mut target = parent.to_vec();
    target.push(PathStep {
        item: last.item,
        idx: j as usize,
    });
    move_to(
        root,
        path,
        &target,
        if delta < 0 {
            Place::Before
        } else {
            Place::After
        },
    )
}

/// Ausrücken: hinter das Elternelement.
pub fn outdent(root: &mut Element, path: &[PathStep]) -> Option<ElPath> {
    if path.len() < 2 {
        return None;
    }
    let parent = &path[..path.len() - 1];
    if parent.last()?.item != path.last()?.item {
        // Steuerelement in einem Hintergrundobjekt: hinter das Objekt geht nur als `control`
        // des Großelternteils (immer erlaubt) – Platz: Ende der Steuerelemente
        let gp = &parent[..parent.len() - 1];
        return move_to(root, path, gp, Place::Into);
    }
    move_to(root, path, parent, Place::After)
}

/// Einrücken: als letztes Kind in das vorige Geschwister gleicher Art.
pub fn indent(root: &mut Element, path: &[PathStep]) -> Option<ElPath> {
    let (last, parent) = path.split_last()?;
    if last.idx == 0 {
        return None;
    }
    let mut prev = parent.to_vec();
    prev.push(PathStep {
        item: last.item,
        idx: last.idx - 1,
    });
    move_to(root, path, &prev, Place::Into)
}

// ---------- Dokumente ----------

/// Layout-Dokument lesen (Kodierung und Wurzel).
pub fn read_doc(data: &[u8]) -> Option<(XmlEncoding, Element)> {
    let (enc, doc) = read_any(data).ok()?;
    let root = doc.roots.into_iter().next()?;
    Some((enc, root))
}

/// Dokument in der Kodierung schreiben.
pub fn write_doc(enc: XmlEncoding, root: &Element) -> Result<Vec<u8>, String> {
    match enc {
        XmlEncoding::Sxml => write_sxml(root).map_err(|e| e.to_string()),
        XmlEncoding::Bxml => write_bxml(root).map_err(|e| e.to_string()),
        XmlEncoding::Text => Ok(write_text_xml(root).into_bytes()),
    }
}

/// Neues Formular (Rückfrage 344): ein `LayoutContainer` mit `Alignment = laClient` und
/// `SizeMinimal = 200,100`.
pub fn new_form_layout(container: &str) -> Element {
    Element::new("layout").child(
        Element::new("items").child(
            Element::new("item")
                .attr("class", "LayoutContainer")
                .attr("name", container)
                .child(
                    Element::new("properties")
                        .child(
                            Element::new("property")
                                .attr("name", "Alignment")
                                .attr("value", "laClient"),
                        )
                        .child(
                            Element::new("property")
                                .attr("name", "SizeMinimal")
                                .attr("value", "200,100"),
                        ),
                ),
        ),
    )
}

/// Index des Schemas (Layout mit Wurzel `skin`).
pub fn schema_index(skin: &Skin) -> Option<usize> {
    skin.resources.iter().position(|r| {
        r.kind == ResourceKind::Layout && read_doc(&r.data).is_some_and(|(_, e)| e.name == "skin")
    })
}

// ---------- Befehlsliste ----------

/// Änderung einer Ressource: `before = None` → eingefügt an `index`, `after = None` → entfernt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub index: usize,
    pub before: Option<Resource>,
    pub after: Option<Resource>,
}

/// Geänderter Skript-Quelltext (Z5): Schlüssel (Skriptname, klein), vorher/nachher; `None` =
/// kein eigener Text (Anzeige aus dem Syntaxbaum).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextChange {
    pub key: String,
    pub before: Option<String>,
    pub after: Option<String>,
}

/// Ein Schritt mit Beschriftung.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub label: String,
    pub changes: Vec<Change>,
    /// Quelltexte (Z5), mit den Ressourcen zurückgenommen und wiederholt
    pub texts: Vec<TextChange>,
    /// Zusammenfassen mit dem vorigen Schritt gleicher Kennung (Eingaben in dasselbe Feld)
    pub merge: Option<String>,
    id: u64,
}

impl Step {
    pub fn new(label: impl Into<String>, changes: Vec<Change>) -> Step {
        Step {
            label: label.into(),
            changes,
            texts: Vec::new(),
            merge: None,
            id: 0,
        }
    }

    /// Quelltext-Änderung anhängen.
    #[must_use]
    pub fn text(
        mut self,
        key: impl Into<String>,
        before: Option<String>,
        after: Option<String>,
    ) -> Step {
        self.texts.push(TextChange {
            key: key.into(),
            before,
            after,
        });
        self
    }

    #[must_use]
    pub fn merging(mut self, key: impl Into<String>) -> Step {
        self.merge = Some(key.into());
        self
    }
}

fn apply_changes(skin: &mut Skin, changes: &[Change], forward: bool) {
    let mut run = |c: &Change| {
        let (from, to) = if forward {
            (&c.before, &c.after)
        } else {
            (&c.after, &c.before)
        };
        match (from, to) {
            (None, Some(r)) => {
                let i = c.index.min(skin.resources.len());
                skin.resources.insert(i, r.clone());
            }
            (Some(_), None) => {
                if c.index < skin.resources.len() {
                    skin.resources.remove(c.index);
                }
            }
            (Some(_), Some(r)) => {
                if let Some(x) = skin.resources.get_mut(c.index) {
                    *x = r.clone();
                }
            }
            (None, None) => {}
        }
    };
    if forward {
        changes.iter().for_each(&mut run);
    } else {
        changes.iter().rev().for_each(&mut run);
    }
}

/// Unbegrenzte Befehlsliste.
#[derive(Debug, Default)]
pub struct History {
    undo: Vec<Step>,
    redo: Vec<Step>,
    next_id: u64,
    /// Kennung des obersten Schritts beim Speichern (0 = leer)
    saved: u64,
    /// Zusammenfassen beendet (Feld verlassen, anderer Befehl)
    sealed: bool,
    /// Skript-Quelltexte mit Kommentaren und eigener Formatierung (Z5); Schlüssel = Skriptname
    /// in Kleinbuchstaben
    texts: std::collections::BTreeMap<String, String>,
}

fn apply_texts(
    map: &mut std::collections::BTreeMap<String, String>,
    texts: &[TextChange],
    forward: bool,
) {
    let mut run = |t: &TextChange| {
        let to = if forward { &t.after } else { &t.before };
        match to {
            Some(s) => {
                map.insert(t.key.clone(), s.clone());
            }
            None => {
                map.remove(&t.key);
            }
        }
    };
    if forward {
        texts.iter().for_each(&mut run);
    } else {
        texts.iter().rev().for_each(&mut run);
    }
}

impl History {
    /// Schritt ausführen und eintragen; gleiche Kennung wie der oberste (nicht versiegelte)
    /// Schritt → zusammengefasst.
    pub fn push(&mut self, skin: &mut Skin, mut step: Step) {
        apply_changes(skin, &step.changes, true);
        apply_texts(&mut self.texts, &step.texts, true);
        self.redo.clear();
        if let (Some(k), Some(top), false) = (&step.merge, self.undo.last_mut(), self.sealed) {
            if top.merge.as_ref() == Some(k) && top.id != self.saved {
                for t in std::mem::take(&mut step.texts) {
                    match top.texts.iter_mut().find(|x| x.key == t.key) {
                        Some(x) => x.after = t.after,
                        None => top.texts.push(t),
                    }
                }
                for c in step.changes {
                    match top
                        .changes
                        .iter_mut()
                        .find(|t| t.index == c.index && t.after.is_some() && c.before.is_some())
                    {
                        Some(t) => t.after = c.after,
                        None => top.changes.push(c),
                    }
                }
                return;
            }
        }
        self.next_id += 1;
        step.id = self.next_id;
        self.undo.push(step);
        self.sealed = false;
    }

    /// Zusammenfassen beenden.
    pub fn seal(&mut self) {
        self.sealed = true;
    }

    /// Rückgängig; liefert die Beschriftung.
    pub fn undo(&mut self, skin: &mut Skin) -> Option<String> {
        let s = self.undo.pop()?;
        apply_changes(skin, &s.changes, false);
        apply_texts(&mut self.texts, &s.texts, false);
        let l = s.label.clone();
        self.redo.push(s);
        self.sealed = true;
        Some(l)
    }

    /// Obersten Schritt zurücknehmen und verwerfen (Abbrechen einer Eingabe; nicht
    /// wiederholbar).
    pub fn revert_top(&mut self, skin: &mut Skin) -> bool {
        let Some(s) = self.undo.pop() else {
            return false;
        };
        apply_changes(skin, &s.changes, false);
        apply_texts(&mut self.texts, &s.texts, false);
        self.sealed = true;
        true
    }

    /// Wiederholen; liefert die Beschriftung.
    pub fn redo(&mut self, skin: &mut Skin) -> Option<String> {
        let s = self.redo.pop()?;
        apply_changes(skin, &s.changes, true);
        apply_texts(&mut self.texts, &s.texts, true);
        let l = s.label.clone();
        self.undo.push(s);
        self.sealed = true;
        Some(l)
    }

    pub fn undo_label(&self) -> Option<&str> {
        self.undo.last().map(|s| s.label.as_str())
    }

    pub fn redo_label(&self) -> Option<&str> {
        self.redo.last().map(|s| s.label.as_str())
    }

    /// Oberster Schritt (für Abbrechen einer Eingabe).
    pub fn top(&self) -> Option<&Step> {
        self.undo.last()
    }

    pub fn undo_len(&self) -> usize {
        self.undo.len()
    }

    /// Gespeichert: aktueller Stand gilt als unverändert.
    pub fn mark_saved(&mut self) {
        self.saved = self.undo.last().map_or(0, |s| s.id);
        self.sealed = true;
    }

    /// Eigener Quelltext des Skripts `key` (Kleinbuchstaben), falls vorhanden.
    pub fn text(&self, key: &str) -> Option<&str> {
        self.texts.get(key).map(String::as_str)
    }

    /// Ungespeicherte Änderungen?
    pub fn dirty(&self) -> bool {
        self.undo.last().map_or(0, |s| s.id) != self.saved
    }
}

#[cfg(test)]
mod tests;
