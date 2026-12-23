//! Geöffneter Skin (Z1, schreibgeschützt): Formulare mit Objektbaum aus der Engine, Vorschau im
//! Ruhezustand wie `skin-render`, Ressourcen mit Rückverweisen („wird verwendet von“).
//!
//! Gelesen wird mit den vorhandenen Lesern (`read_skin`), ältere Skins (ACS3 B, ACS4) werden
//! wie im Player nach `skin-migration.md` umgewandelt; Stufe 1 (ACS2, ACS3 A) wird mit Meldung
//! abgelehnt (Rückfrage 336). Nichts wird verändert oder gespeichert.

use std::path::{Path, PathBuf};

use jam_render::Surface;
use jam_skin_engine::text::FontDb;
use jam_skin_engine::Form;
use jam_skin_format::migrate::migrate_skin;
use jam_skin_format::xml::{read_any, Element};
use jam_skin_format::{read_skin, strip_extension, ContainerFormat, Error, ResourceKind, Skin};

/// Ein Formular des Skins.
pub struct FormEntry {
    /// Name (Ressourcenname des Layouts)
    pub name: String,
    /// geladenes Formular (Layout in Anfangsgröße) oder Fehler
    pub form: Result<Form, String>,
    /// Ruhebild in Anfangsgröße (wie `skin-render`)
    pub preview: Option<Surface>,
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
}

/// Eintrag des Strukturbaums: Formular (`node = None`) oder Element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeEntry {
    /// Index in [`SkinModel::forms`]
    pub form: usize,
    /// Index in `Form::nodes`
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
}

/// Ruhebild eines Formulars wie `skin-render` (Anfangsgröße, Ruhezustand, mit Text).
pub fn rest_image(form: &mut Form) -> Option<Surface> {
    let size = form.initial_size();
    form.layout(size);
    let mut s = Surface::new(size.0.max(1), size.1.max(1))?;
    form.render(&mut s);
    Some(s)
}

fn root_name(data: &[u8]) -> Option<String> {
    let (_, doc) = read_any(data).ok()?;
    doc.roots.first().map(|r| r.name.clone())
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
        let mut forms = Vec::new();
        for r in skin
            .resources
            .iter()
            .filter(|r| r.kind == ResourceKind::Layout)
        {
            if root_name(&r.data).as_deref() != Some("layout") {
                continue;
            }
            let mut form = Form::load(&skin, &r.name).map_err(|e| e.to_string());
            let preview = form.as_mut().ok().and_then(rest_image);
            forms.push(FormEntry {
                name: r.name.clone(),
                form,
                preview,
            });
        }
        let mut m = SkinModel {
            path: path.to_owned(),
            format,
            skin,
            warnings,
            forms,
            tree: Vec::new(),
            resources: Vec::new(),
        };
        m.tree = m.build_tree();
        m.resources = m.build_resources();
        Ok(m)
    }

    fn build_tree(&self) -> Vec<TreeEntry> {
        let mut out = Vec::new();
        for (fi, f) in self.forms.iter().enumerate() {
            let at = out.len();
            out.push(TreeEntry {
                form: fi,
                node: None,
                depth: 0,
                parent: None,
                has_children: false,
                name: f.name.clone(),
                class: "Form".into(),
            });
            let Ok(form) = &f.form else {
                continue;
            };
            let nodes = form.nodes();
            fn visit(
                nodes: &[jam_skin_engine::Node],
                fi: usize,
                k: usize,
                parent: usize,
                depth: usize,
                out: &mut Vec<TreeEntry>,
            ) {
                let n = &nodes[k];
                let me = out.len();
                out.push(TreeEntry {
                    form: fi,
                    node: Some(k),
                    depth,
                    parent: Some(parent),
                    has_children: !n.items.is_empty() || !n.controls.is_empty(),
                    name: n.name.clone().unwrap_or_default(),
                    class: n.class_or_link().to_owned(),
                });
                for &c in n.items.iter().chain(&n.controls) {
                    visit(nodes, fi, c, me, depth + 1, out);
                }
            }
            let roots: Vec<usize> = (0..nodes.len())
                .filter(|&k| nodes[k].parent.is_none())
                .collect();
            // Wurzel `layout` der Engine ist das Formular selbst: ihre Kinder direkt darunter
            let tops: Vec<usize> = roots
                .iter()
                .flat_map(|&k| {
                    if is_layout_root(&nodes[k]) {
                        nodes[k]
                            .items
                            .iter()
                            .chain(&nodes[k].controls)
                            .copied()
                            .collect()
                    } else {
                        vec![k]
                    }
                })
                .collect();
            out[at].has_children = !tops.is_empty();
            for k in tops {
                visit(nodes, fi, k, at, 1, &mut out);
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
            .filter(|r| r.kind == ResourceKind::Layout)
        {
            let Ok((_, doc)) = read_any(&r.data) else {
                continue;
            };
            let Some(root) = doc.roots.first() else {
                continue;
            };
            let form = (root.name == "layout").then(|| r.name.clone());
            let mut v = Vec::new();
            collect_values(root, None, "", &mut v);
            values.extend(v.into_iter().map(|(e, p, val)| (form.clone(), e, p, val)));
        }
        let fonts = FontDb::from_skin(&self.skin);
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
                let uses = values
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
                    .collect();
                ResEntry {
                    index,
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

    /// Baumeintrag zu (Formular, Element).
    pub fn entry_of(&self, fi: usize, node: Option<usize>) -> Option<usize> {
        // Wurzel `layout` → Eintrag des Formulars
        let node = node.filter(|&k| {
            self.forms
                .get(fi)
                .and_then(|f| f.form.as_ref().ok())
                .is_none_or(|f| !is_layout_root(&f.nodes()[k]))
        });
        self.tree
            .iter()
            .position(|e| e.form == fi && e.node == node)
    }
}
