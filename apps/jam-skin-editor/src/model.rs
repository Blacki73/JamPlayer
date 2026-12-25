//! Geöffneter Skin: Formulare mit Objektbaum (aus dem Layout-Dokument, zugeordnet zu den
//! Objekten der Engine), Vorschau im Ruhezustand wie `skin-render`, Ressourcen mit
//! Rückverweisen („wird verwendet von“).
//!
//! Gelesen wird mit den vorhandenen Lesern (`read_skin`), ältere Skins (ACS3 B, ACS4) werden
//! wie im Player nach `skin-migration.md` umgewandelt; Stufe 1 (ACS2, ACS3 A) wird mit Meldung
//! abgelehnt (Rückfrage 336). Nach einer Änderung (Z2) baut [`SkinModel::rebuild`] nur die
//! Formulare neu auf, deren Layout (oder das Schema) sich geändert hat.

use std::path::{Path, PathBuf};

use jam_render::Surface;
use jam_skin_engine::text::FontDb;
use jam_skin_engine::Form;
use jam_skin_format::migrate::migrate_skin;
use jam_skin_format::xml::{read_any, Element, XmlEncoding};

use crate::edit::{self, ElPath};
use jam_skin_format::{read_skin, strip_extension, ContainerFormat, Error, ResourceKind, Skin};

/// Ein Formular des Skins.
pub struct FormEntry {
    /// Name (Ressourcenname des Layouts)
    pub name: String,
    /// Index der Layout-Ressource in `Skin::resources`
    pub res: usize,
    /// Kodierung des Dokuments
    pub enc: XmlEncoding,
    /// Wurzel `layout` des Dokuments
    pub layout: Element,
    /// Bytes, aus denen Formular und Vorschau gebaut sind (Layout und Schema)
    /// Layout, Schema und Prüfsumme der übrigen Ressourcen (Bilder, Schriften …), aus denen
    /// das Formular gebaut wurde
    built_from: (Vec<u8>, Vec<u8>, u64),
    /// geladenes Formular (Layout in Anfangsgröße) oder Fehler
    pub form: Result<Form, String>,
    /// Ruhebild in Anfangsgröße (wie `skin-render`)
    pub preview: Option<Surface>,
    /// D5: Ruhebild bei der gewählten Skalierung der Vorschau (Prozent, Bild in Gerätepixeln)
    pub scaled: Option<(u16, Surface)>,
}

/// Fundstelle eines Verweises auf eine Ressource.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Use {
    /// Formular (`None` = Schema)
    pub form: Option<String>,
    /// Element (Name bzw. Klasse), `None` = Formular/Schema selbst
    pub element: Option<String>,
    /// Eigenschaft mit Pfad (`Font.Name`)
    pub property: String,
}

impl Use {
    /// Anzeige „Formular › Element › Eigenschaft“.
    pub fn label(&self, schema: &str) -> String {
        let mut parts = vec![self.form.clone().unwrap_or_else(|| schema.to_owned())];
        parts.extend(self.element.clone());
        parts.push(self.property.clone());
        parts.join(" › ")
    }
}

/// Eine Ressource mit Rückverweisen.
#[derive(Debug, Clone)]
pub struct ResEntry {
    /// Index in `Skin::resources`
    pub index: usize,
    pub name: String,
    pub kind: ResourceKind,
    /// Größe der entpackten Daten in Byte
    pub size: usize,
    /// Familienname einer Schrift (Typ 4)
    pub family: Option<String>,
    /// Fundstellen
    pub uses: Vec<Use>,
    /// Ungenutzt, aber möglicherweise von der Engine geladen (Grund), Rückfrage 352
    pub possibly: Option<String>,
}

/// Eintrag des Strukturbaums: Formular (`path = None`) oder Element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeEntry {
    /// Index in [`SkinModel::forms`]
    pub form: usize,
    /// Pfad im Layout (`None` = das Formular)
    pub path: Option<ElPath>,
    /// Index in `Form::nodes` (wenn die Engine das Formular laden konnte)
    pub node: Option<usize>,
    /// Tiefe (Formular 0)
    pub depth: usize,
    /// Elterneintrag (Index im Baum)
    pub parent: Option<usize>,
    /// hat Kinder
    pub has_children: bool,
    /// Name (Element ohne Namen: leer)
    pub name: String,
    /// Klasse (bzw. verknüpfte Liste, `Formular` für Formulare)
    pub class: String,
}

impl TreeEntry {
    /// Ist der Eintrag ein Formular?
    pub fn is_form(&self) -> bool {
        self.path.is_none()
    }

    /// Passt der Filter (Name oder Klasse enthält `f`, ohne Groß-/Kleinschreibung)?
    pub fn matches(&self, f: &str) -> bool {
        let f = f.to_lowercase();
        self.name.to_lowercase().contains(&f) || self.class.to_lowercase().contains(&f)
    }
}

/// Der geöffnete Skin.
pub struct SkinModel {
    pub path: PathBuf,
    /// Format der Datei (vor einer Umwandlung)
    pub format: ContainerFormat,
    /// Skin (bei älteren Formaten umgewandelt)
    pub skin: Skin,
    /// Hinweise beim Lesen und Umwandeln
    pub warnings: Vec<String>,
    pub forms: Vec<FormEntry>,
    pub tree: Vec<TreeEntry>,
    pub resources: Vec<ResEntry>,
    /// Neuer Skin ohne Datei (Z6): Speichern fragt nach dem Ort
    pub untitled: bool,
    /// BUG-111: Ressourcen-Verzeichnis des Schemas (`skin-resources.md` §1)
    pub directory: jam_skin_engine::resources::Resources,
}

/// BUG-111: Glied der Kette einer Bildeigenschaft: Element → Verzeichniseintrag(e) →
/// Bildressource → Bildsatz → DPI-Varianten (`skin-resources.md` §4.1, `skin-dpi.md`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChainStep {
    /// Verzeichniseintrag: ID, Klasse, Zusatzattribute (`Scalable=1` …)
    Entry {
        id: String,
        class: String,
        attrs: Vec<(String, String)>,
    },
    /// Bildressource (Index; `None` = Name ohne Ressource)
    Image { name: String, index: Option<usize> },
    /// Bildsatz (Index)
    ImageSet { name: String, index: usize },
    /// Variante eines Bildsatzes (dpi, Name, Index; `None` = fehlt)
    Variant {
        dpi: u32,
        name: String,
        index: Option<usize>,
    },
}

impl ChainStep {
    /// Ressource, zu der ein Klick springt (Verzeichniseintrag: seine Bildressource).
    pub fn target(&self) -> Option<usize> {
        match self {
            ChainStep::Entry { .. } => None,
            ChainStep::Image { index, .. } | ChainStep::Variant { index, .. } => *index,
            ChainStep::ImageSet { index, .. } => Some(*index),
        }
    }
}

/// Ruhebild eines Formulars wie `skin-render` (Anfangsgröße, Ruhezustand, mit Text).
pub fn rest_image(form: &mut Form) -> Option<Surface> {
    let size = form.initial_size();
    form.layout(size);
    let mut s = Surface::new(size.0.max(1), size.1.max(1))?;
    form.render(&mut s);
    Some(s)
}

/// D5: Ruhebild bei `pct` Prozent (`ui-scaling.md` §3) als Bild in Gerätepixeln.
pub fn rest_image_at(form: &mut Form, pct: u16) -> Option<Surface> {
    let size = form.initial_size();
    form.layout(size);
    let mut s = Surface::new_scaled(size.0.max(1), size.1.max(1), pct)?;
    form.render(&mut s);
    Some(s.flattened())
}

/// Prüfsumme aller Ressourcen außer den Layouts (Bilder, Schriften, Skripte …): ändert sich
/// eine davon (Z3: Import, Ersetzen, Umbenennen), werden alle Formulare neu gebaut.
fn others_hash(skin: &Skin) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for r in skin
        .resources
        .iter()
        .filter(|r| r.kind != ResourceKind::Layout)
    {
        format!("{:?}", r.kind).hash(&mut h);
        r.name.hash(&mut h);
        r.data.hash(&mut h);
    }
    h.finish()
}

fn eq_ci(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// Verweist der Wert `v` auf die Ressource `name` (genau, ohne Groß-/Kleinschreibung oder ohne
/// Dateiendung wie `Skin::resolve`)?
pub fn refers_to(v: &str, name: &str) -> bool {
    let v = v.trim();
    !v.is_empty() && (eq_ci(v, name) || eq_ci(strip_extension(v), strip_extension(name)))
}

/// Alle Eigenschaftswerte unter `e` mit Pfad: (Element-Name, Eigenschaftspfad, Wert).
/// Wurzelknoten der Engine für das `layout`-Element (steht für das Formular selbst).
fn is_layout_root(n: &jam_skin_engine::Node) -> bool {
    n.parent.is_none() && n.name.is_none() && n.class_or_link().eq_ignore_ascii_case("layout")
}

fn collect_values(
    e: &Element,
    element: Option<&str>,
    path: &str,
    out: &mut Vec<(Option<String>, String, String)>,
) {
    let owner = match e.name.as_str() {
        "item" | "control" | "provider" | "form" => e
            .get_attr("name")
            .or_else(|| e.get_attr("link"))
            .or_else(|| e.get_attr("class"))
            .map(str::to_owned),
        _ => None,
    };
    let element = owner.as_deref().or(element);
    let mut child_path = path.to_owned();
    if e.name == "property" {
        let name = e.get_attr("name").unwrap_or("?");
        child_path = if path.is_empty() {
            name.to_owned()
        } else {
            format!("{path}.{name}")
        };
        for (k, v) in &e.attributes {
            if k == "value" || k == "link" {
                out.push((element.map(str::to_owned), child_path.clone(), v.clone()));
            }
        }
    } else if owner.is_some() {
        child_path.clear();
    } else if !matches!(
        e.name.as_str(),
        "properties" | "items" | "controls" | "layout"
    ) && path.is_empty()
        && element.is_none()
    {
        // Gruppen des Schemas (`menu`, `hint` …) als Pfadanfang
        if e.name != "skin" && e.name != "forms" && e.name != "providers" {
            child_path = e.name.clone();
        }
    }
    for c in &e.children {
        collect_values(c, element, &child_path, out);
    }
}

impl SkinModel {
    /// Datei öffnen.
    pub fn open(path: &Path) -> Result<SkinModel, String> {
        let data = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::from_bytes(path, &data)
    }

    /// Aus Dateiinhalt (Pfad nur zur Anzeige).
    pub fn from_bytes(path: &Path, data: &[u8]) -> Result<SkinModel, String> {
        let name = path.display();
        let loaded = read_skin(data).map_err(|e| format!("{name}: {e}"))?;
        let format = loaded.skin.format;
        let mut warnings: Vec<String> = loaded.warnings.iter().map(|w| w.to_string()).collect();
        let skin = match migrate_skin(&loaded.skin) {
            Ok(m) => {
                warnings.extend(m.warnings.iter().map(|w| w.to_string()));
                m.skin
            }
            Err(Error::Unsupported(msg)) => return Err(format!("{name}: {msg}")),
            Err(e) => return Err(format!("{name}: {e}")),
        };
        let mut m = SkinModel {
            path: path.to_owned(),
            format,
            skin,
            warnings,
            forms: Vec::new(),
            tree: Vec::new(),
            resources: Vec::new(),
            untitled: false,
            directory: Default::default(),
        };
        m.rebuild();
        Ok(m)
    }

    /// Neuer Skin aus der eigenen Vorlage (Z6, [`crate::template`]); noch ohne Datei.
    pub fn new_skin(path: &Path) -> Result<SkinModel, String> {
        let s = crate::template::skin();
        let key: Vec<u8> = (0u8..16).collect();
        let data = jam_skin_format::write_acs5(&s, &key)
            .map_err(|e| e.to_string())?
            .data;
        let mut m = Self::from_bytes(path, &data)?;
        m.untitled = true;
        Ok(m)
    }

    /// Element eines Formulars nach Pfad.
    pub fn element_at(&self, form: usize, path: &[edit::PathStep]) -> Option<&Element> {
        edit::get(&self.forms.get(form)?.layout, path)
    }

    /// Formulare, Baum und Ressourcen nach einer Änderung von `skin` neu aufbauen; Formulare
    /// mit unverändertem Layout und Schema behalten Engine-Objekt und Vorschau.
    pub fn rebuild(&mut self) {
        let schema = edit::schema_index(&self.skin)
            .map(|i| self.skin.resources[i].data.clone())
            .unwrap_or_default();
        let others = others_hash(&self.skin);
        let mut old: Vec<FormEntry> = std::mem::take(&mut self.forms);
        let mut forms = Vec::new();
        for (res, r) in self.skin.resources.iter().enumerate() {
            if r.kind != ResourceKind::Layout {
                continue;
            }
            let Some((enc, layout)) = edit::read_doc(&r.data) else {
                continue;
            };
            if layout.name != "layout" {
                continue;
            }
            let key = (r.data.clone(), schema.clone(), others);
            if let Some(i) = old
                .iter()
                .position(|f| f.name == r.name && f.built_from == key)
            {
                let mut f = old.swap_remove(i);
                f.res = res;
                forms.push(f);
                continue;
            }
            let mut form = Form::load(&self.skin, &r.name).map_err(|e| e.to_string());
            let preview = form.as_mut().ok().and_then(rest_image);
            forms.push(FormEntry {
                name: r.name.clone(),
                res,
                enc,
                layout,
                built_from: key,
                form,
                preview,
                scaled: None,
            });
        }
        self.forms = forms;
        self.directory = edit::schema_index(&self.skin)
            .and_then(|i| edit::read_doc(&self.skin.resources[i].data))
            .map(|(_, root)| {
                jam_skin_engine::resources::Resources::from_schema(&root, &mut Vec::new())
            })
            .unwrap_or_default();
        self.tree = self.build_tree();
        self.resources = self.build_resources();
    }

    /// BUG-111: Ketten der Bildeigenschaften des Elements `element` im Formular `form`, die
    /// über das Ressourcen-Verzeichnis gehen (`link=`): (Eigenschaft, Glieder).
    pub fn texture_chains(&self, form: &str, element: &str) -> Vec<(String, Vec<ChainStep>)> {
        let Some(f) = self.forms.iter().find(|f| f.name == form) else {
            return Vec::new();
        };
        let mut v = Vec::new();
        collect_values(&f.layout, None, "", &mut v);
        v.into_iter()
            .filter(|(e, _, _)| e.as_deref() == Some(element))
            .filter_map(|(_, prop, val)| {
                let chain = self.chain_of(val.trim());
                (!chain.is_empty()).then_some((prop, chain))
            })
            .collect()
    }

    /// BUG-111: Kette ab der Verzeichnis-ID `id` (leer, wenn `id` kein Texturen-Eintrag ist).
    /// Zyklen enden wie in der Engine (`skin-resources.md` §2).
    pub fn chain_of(&self, id: &str) -> Vec<ChainStep> {
        use jam_skin_engine::resources::{ResourceClass, TextureRef};
        let mut out = Vec::new();
        let mut seen: Vec<String> = Vec::new();
        let mut image = None;
        let mut cur = Some(id.to_owned());
        while let Some(link) = cur.take() {
            if seen.contains(&link) {
                break;
            }
            let Some(e) = self
                .directory
                .get(&link)
                .filter(|e| e.class() == ResourceClass::Texture)
            else {
                break;
            };
            seen.push(link.clone());
            let t = TextureRef::parse(&e.resource);
            out.push(ChainStep::Entry {
                id: e.id.clone(),
                class: e.class_name.clone(),
                attrs: t.attrs.clone(),
            });
            // weiterer Eintrag vor eigenem Bild (wie `Resources::resolve_texture`)
            if t.value.is_some() {
                image = t.value.clone();
            }
            cur = t.link;
        }
        if out.is_empty() {
            return out;
        }
        // eine erreichbare Bildangabe: die des letzten Eintrags, der eine nennt
        let Some(name) = image else {
            return out;
        };
        let img = self.skin.resources.iter().position(|r| {
            matches!(r.kind, ResourceKind::Image | ResourceKind::Bitmap)
                && refers_to(&name, &r.name)
        });
        out.push(ChainStep::Image {
            name: img.map_or(name.clone(), |i| self.skin.resources[i].name.clone()),
            index: img,
        });
        let set = img
            .and_then(|i| crate::tex::image_set(&self.skin, i).map(|(si, _)| si))
            .or_else(|| {
                self.skin
                    .resources
                    .iter()
                    .position(|r| r.kind == ResourceKind::ImageSet && refers_to(&name, &r.name))
            });
        if let Some(si) = set {
            out.push(ChainStep::ImageSet {
                name: self.skin.resources[si].name.clone(),
                index: si,
            });
            let mut vars = jam_skin_format::xml::read_any(&self.skin.resources[si].data)
                .ok()
                .and_then(|(_, d)| d.into_single_root().ok())
                .and_then(|el| jam_skin_format::xml::ImageSet::from_element(&el).ok())
                .map(|s| s.variants)
                .unwrap_or_default();
            vars.sort_by_key(|v| v.dpi);
            for v in vars {
                let index = self.skin.resources.iter().position(|r| {
                    matches!(r.kind, ResourceKind::Image | ResourceKind::Bitmap)
                        && r.name.eq_ignore_ascii_case(v.image.trim())
                });
                out.push(ChainStep::Variant {
                    dpi: v.dpi,
                    name: v.image.trim().to_owned(),
                    index,
                });
            }
        }
        out
    }

    fn build_tree(&self) -> Vec<TreeEntry> {
        let mut out = Vec::new();
        for (fi, f) in self.forms.iter().enumerate() {
            let at = out.len();
            out.push(TreeEntry {
                form: fi,
                path: None,
                node: None,
                depth: 0,
                parent: None,
                has_children: false,
                name: f.name.clone(),
                class: "Form".into(),
            });
            // Engine-Objekte in derselben Reihenfolge (Wurzel `layout` = Objekt 0)
            let nodes = f.form.as_ref().ok().map(|x| x.nodes().len());
            let all = edit::walk(&f.layout);
            let mapped = nodes == Some(all.len() + 1);
            let mut stack: Vec<usize> = vec![at];
            for (k, (path, depth)) in all.into_iter().enumerate() {
                let el = edit::get(&f.layout, &path).expect("Pfad aus walk");
                stack.truncate(depth);
                let parent = *stack.last().expect("Formular unten");
                out[parent].has_children = true;
                let class = el
                    .get_attr("class")
                    .filter(|c| !c.is_empty())
                    .or_else(|| el.get_attr("link"))
                    .unwrap_or("")
                    .to_owned();
                stack.push(out.len());
                out.push(TreeEntry {
                    form: fi,
                    path: Some(path),
                    node: mapped.then_some(k + 1),
                    depth,
                    parent: Some(parent),
                    has_children: false,
                    name: el.get_attr("name").unwrap_or("").to_owned(),
                    class,
                });
            }
        }
        out
    }

    fn build_resources(&self) -> Vec<ResEntry> {
        // alle Werte aus Formularen und Schema
        let mut values: Vec<(Option<String>, Option<String>, String, String)> = Vec::new();
        for r in self
            .skin
            .resources
            .iter()
            .filter(|r| matches!(r.kind, ResourceKind::Layout | ResourceKind::ImageSet))
        {
            let Ok((_, doc)) = read_any(&r.data) else {
                continue;
            };
            let Some(root) = doc.roots.first() else {
                continue;
            };
            let form =
                (root.name == "layout" || r.kind == ResourceKind::ImageSet).then(|| r.name.clone());
            let mut v = Vec::new();
            collect_values(root, None, "", &mut v);
            values.extend(v.into_iter().map(|(e, p, val)| (form.clone(), e, p, val)));
        }
        let fonts = FontDb::from_skin(&self.skin);
        let forms: Vec<String> = self.forms.iter().map(|f| f.name.clone()).collect();
        // BUG-111: Verweise von Elementen über das Verzeichnis (Ressource → Verwendung)
        let mut chains: std::collections::HashMap<String, Vec<ChainStep>> =
            std::collections::HashMap::new();
        let mut via: Vec<(usize, Use)> = Vec::new();
        for (f, e, p, v) in &values {
            if !f.as_ref().is_some_and(|f| forms.contains(f)) || e.is_none() {
                continue;
            }
            let chain = chains
                .entry(v.trim().to_owned())
                .or_insert_with(|| self.chain_of(v.trim()));
            let Some(ChainStep::Entry { id, .. }) = chain.first() else {
                continue;
            };
            let property = format!("{p} → {id}");
            for t in chain.iter().filter_map(ChainStep::target) {
                let u = Use {
                    form: f.clone(),
                    element: e.clone(),
                    property: property.clone(),
                };
                if !via.iter().any(|(i, x)| *i == t && *x == u) {
                    via.push((t, u));
                }
            }
        }
        let literals = crate::res::script_literals(&self.skin);
        self.skin
            .resources
            .iter()
            .enumerate()
            .filter(|(_, r)| r.kind != ResourceKind::Layout)
            .map(|(index, r)| {
                let family = (r.kind == ResourceKind::Font)
                    .then(|| {
                        fonts
                            .embedded()
                            .iter()
                            .find(|f| f.origin == r.name)
                            .map(|f| f.family.clone())
                    })
                    .flatten();
                let uses: Vec<Use> = values
                    .iter()
                    .filter(|(_, _, prop, v)| {
                        refers_to(v, &r.name)
                            || family.as_deref().is_some_and(|fam| {
                                prop.to_lowercase().contains("font")
                                    && v.split(',').next().is_some_and(|n| eq_ci(n.trim(), fam))
                            })
                    })
                    .map(|(f, e, p, _)| Use {
                        form: f.clone(),
                        element: e.clone(),
                        property: p.clone(),
                    })
                    .chain(
                        via.iter()
                            .filter(|(i, _)| *i == index)
                            .map(|(_, u)| u.clone()),
                    )
                    .collect();
                let possibly = if uses.is_empty() {
                    crate::res::possibly_used(&self.skin, index, &forms, &literals)
                } else {
                    None
                };
                ResEntry {
                    index,
                    possibly,
                    name: r.name.clone(),
                    kind: r.kind,
                    size: r.data.len(),
                    family,
                    uses,
                }
            })
            .collect()
    }

    /// Bild einer Bildressource (Typ 1/5) als Surface (alle Einzelbilder).
    pub fn image_of(&self, res: &ResEntry) -> Option<Surface> {
        let r = self.skin.resources.get(res.index)?;
        match r.kind {
            ResourceKind::Image => {
                let img = jam_skin_format::image::read_image(&r.data).ok()?;
                let px = img.pixels?;
                Surface::from_data(px.width, px.height, px.data)
            }
            ResourceKind::Bitmap => {
                let b = jam_skin_format::image::decode_bmp(&r.data).ok()?;
                Surface::from_data(b.width, b.height, b.data)
            }
            _ => None,
        }
    }

    /// Text einer Skript- oder Sprachressource (Anfang), sonst `None`.
    pub fn text_of(&self, res: &ResEntry) -> Option<String> {
        let r = self.skin.resources.get(res.index)?;
        let d = &r.data;
        if d.starts_with(&[0xFF, 0xFE]) {
            let u: Vec<u16> = d[2..]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| u16::from_le_bytes(*c))
                .collect();
            return Some(String::from_utf16_lossy(&u));
        }
        let s = std::str::from_utf8(d).ok()?;
        (!s.chars().any(|c| c.is_control() && !c.is_whitespace())).then(|| s.to_owned())
    }

    /// Element unter (`x`, `y`) im Formular `fi` (Koordinaten des Ruhebilds): das tiefste
    /// sichtbare Objekt, bei gleicher Tiefe das spätere.
    pub fn node_at(&self, fi: usize, x: i32, y: i32) -> Option<usize> {
        let form = self.forms.get(fi)?.form.as_ref().ok()?;
        let nodes = form.nodes();
        let shown = |mut k: usize| loop {
            let n = &nodes[k];
            if !n.visible || n.rect.is_empty() {
                return false;
            }
            match n.parent {
                Some(p) => k = p,
                None => return true,
            }
        };
        (0..nodes.len())
            .filter(|&k| nodes[k].rect.contains(x, y) && shown(k))
            .max_by_key(|&k| (nodes[k].depth, k))
    }

    /// Baumeintrag zu (Formular, Engine-Objekt); Wurzel `layout` → Formular.
    pub fn entry_of(&self, fi: usize, node: Option<usize>) -> Option<usize> {
        let node = node.filter(|&k| {
            self.forms
                .get(fi)
                .and_then(|f| f.form.as_ref().ok())
                .is_none_or(|f| !is_layout_root(&f.nodes()[k]))
        });
        self.tree.iter().position(|e| {
            e.form == fi
                && match node {
                    None => e.is_form(),
                    Some(n) => e.node == Some(n),
                }
        })
    }

    /// Baumeintrag zu (Formularname, Pfad).
    pub fn entry_by_path(&self, form: &str, path: Option<&[edit::PathStep]>) -> Option<usize> {
        self.tree.iter().position(|e| {
            self.forms[e.form].name.eq_ignore_ascii_case(form) && e.path.as_deref() == path
        })
    }

    /// Element des Baumeintrags im Layout.
    pub fn element(&self, k: usize) -> Option<&Element> {
        let e = self.tree.get(k)?;
        let f = &self.forms[e.form];
        match &e.path {
            Some(p) => edit::get(&f.layout, p),
            None => Some(&f.layout),
        }
    }
}
