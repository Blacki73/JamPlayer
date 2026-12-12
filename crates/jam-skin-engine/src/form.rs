//! Formular: Objektbaum, Layout (`skin-layout.md` §2/§3) und Zeichnen (§4).

use std::collections::HashMap;
use std::sync::Arc;

use jam_render::{FillMode, ImageView, Pargb, Rect, Surface, TileAreas};
use jam_skin_format::image::{read_image, SkinImage, StretchMode, TileDirection};
use jam_skin_format::xml::{read_any, Element, ImageSet};
use jam_skin_format::{ResourceKind, Skin};

use crate::props;
use crate::EngineError;

/// Art eines Objekts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NodeKind {
    /// Hintergrundobjekt (`item`), angeordnet nach `Alignment`.
    Background,
    /// Steuerelement (`control`), angeordnet nach `PlaceInfo`.
    Control,
}

/// `Alignment` eines Hintergrundobjekts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Alignment {
    /// `laTop` (Vorgabe, `skin-layout.md` §2.1).
    #[default]
    Top,
    /// `laBottom`
    Bottom,
    /// `laLeft`
    Left,
    /// `laRight`
    Right,
    /// `laClient`
    Client,
}

impl Alignment {
    fn parse(s: &str) -> Option<Self> {
        let s = s.trim();
        let eq = |t: &str| s.eq_ignore_ascii_case(t);
        Some(if eq("laTop") {
            Alignment::Top
        } else if eq("laBottom") {
            Alignment::Bottom
        } else if eq("laLeft") {
            Alignment::Left
        } else if eq("laRight") {
            Alignment::Right
        } else if eq("laClient") {
            Alignment::Client
        } else {
            return None;
        })
    }

    fn group(self) -> u8 {
        match self {
            Alignment::Top => 0,
            Alignment::Bottom => 1,
            Alignment::Left => 2,
            Alignment::Right => 3,
            Alignment::Client => 4,
        }
    }
}

/// `LayoutDirection`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum LayoutDirection {
    /// `ldDefault`
    #[default]
    Default,
    /// `ldHorizontal`: Client-Kinder nebeneinander.
    Horizontal,
    /// `ldVertical`: Client-Kinder untereinander.
    Vertical,
}

/// Layout-Eigenschaften eines Hintergrundobjekts (Vorgaben nach `skin-layout.md` §2.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BackgroundProps {
    /// `Alignment`
    pub alignment: Alignment,
    /// `AlignmentLevel`
    pub level: i32,
    /// `AlignmentMargins` (l, o, r, u)
    pub margins: [i32; 4],
    /// `AllowResizeByWidth`
    pub allow_width: bool,
    /// `AllowResizeByHeight`
    pub allow_height: bool,
    /// `AutoSize` in der Breite (`True` oder `csWidth`)
    pub auto_width: bool,
    /// `AutoSize` in der Höhe (`True` oder `csHeight`)
    pub auto_height: bool,
    /// `SizeMinimal` (B, H)
    pub size_min: Option<(i32, i32)>,
    /// `SizeMaximal` (B, H; 0 = unbegrenzt)
    pub size_max: Option<(i32, i32)>,
    /// `LayoutDirection`
    pub direction: LayoutDirection,
}

/// `PlaceInfo` eines Steuerelements (`skin-layout.md` §3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PlaceInfo {
    /// Anker L, O, R, U.
    pub anchors: [bool; 4],
    /// Ränder l, o, r, u.
    pub margins: [i32; 4],
    /// Größe B, H.
    pub size: (i32, i32),
}

impl PlaceInfo {
    /// Rechteck relativ zum Elternobjekt der Größe `parent` (W, H) nach der Tabelle in §3.
    pub fn place(&self, parent: (i32, i32)) -> Rect {
        let [al, at, ar, ab] = self.anchors;
        let [ml, mt, mr, mb] = self.margins;
        let (x, w) = axis(al, ar, ml, mr, self.size.0, parent.0);
        let (y, h) = axis(at, ab, mt, mb, self.size.1, parent.1);
        Rect::new(x, y, w, h)
    }
}

/// Eine Achse der PlaceInfo-Tabelle: (Position, Länge).
fn axis(a0: bool, a1: bool, m0: i32, m1: i32, len: i32, total: i32) -> (i32, i32) {
    let (p, l) = match (a0, a1) {
        (true, false) => (m0, len),
        (false, true) => (total - m1 - len, len),
        (true, true) => (m0, total - m0 - m1),
        (false, false) => (m0 + (total - (m0 + len + m1)).div_euclid(2), len),
    };
    (p, l.max(0))
}

/// Ein Objekt des Formulars mit berechnetem Rechteck.
#[derive(Debug, Clone)]
pub struct Node {
    /// Art.
    pub kind: NodeKind,
    /// Klasse (`class`; leer bei `control link=…` ohne Klasse).
    pub class: String,
    /// Name (`name`), falls vorhanden.
    pub name: Option<String>,
    /// Tiefe im Baum (Wurzel = 0).
    pub depth: usize,
    /// Elternobjekt (Index in [`Form::nodes`]).
    pub parent: Option<usize>,
    /// Hintergrund-Kinder (Indizes) in Dokumentreihenfolge.
    pub items: Vec<usize>,
    /// Steuerelemente (Indizes) in Dokumentreihenfolge.
    pub controls: Vec<usize>,
    /// Eigenschaften (`property`-Elemente).
    pub properties: Vec<Element>,
    /// Layout-Eigenschaften (nur Hintergrundobjekte).
    pub background: Option<BackgroundProps>,
    /// `PlaceInfo` (nur Steuerelemente).
    pub place: Option<PlaceInfo>,
    /// `ZOrder`
    pub zorder: Option<i32>,
    /// Sichtbar (`Visible`/`InitialVisible` ≠ False).
    pub visible: bool,
    /// `ClipChildren`
    pub clip_children: bool,
    /// Bildverweis (`Texture` bzw. `Skin`).
    pub image: Option<String>,
    /// Hintergrundfarbe (ARGB).
    pub color: Option<u32>,
    /// Einzelbild im Ruhezustand (`State` bei Hintergrundobjekten, sonst 0).
    pub frame: u32,
    /// Berechnetes Rechteck (absolut, in Pixeln).
    pub rect: Rect,
}

/// Ein Formular (Layout-Dokument) mit aufgelösten Bildern.
#[derive(Debug, Clone)]
pub struct Form {
    name: String,
    nodes: Vec<Node>,
    images: HashMap<String, Option<Arc<SkinImage>>>,
    warnings: Vec<String>,
}

/// Größte erlaubte Formulargröße je Richtung.
pub const MAX_FORM_SIZE: u32 = 16384;

impl Form {
    /// Lädt das Formular `name` (Layout-Dokument, Typ 3) aus einem Skin.
    pub fn load(skin: &Skin, name: &str) -> Result<Form, EngineError> {
        let res = skin
            .resolve(Some(ResourceKind::Layout), name)
            .ok_or_else(|| EngineError::NotFound(format!("Formular „{name}“")))?;
        let (_, doc) = read_any(&res.data).map_err(EngineError::Format)?;
        let mut form = Form {
            name: res.name.clone(),
            nodes: Vec::new(),
            images: HashMap::new(),
            warnings: doc.warnings.iter().map(|w| w.to_string()).collect(),
        };
        let layout = doc
            .roots
            .iter()
            .find(|e| e.name == "layout")
            .ok_or_else(|| EngineError::Invalid(format!("„{name}“ hat keine Wurzel `layout`")))?;
        let mut tops = layout
            .children_named("items")
            .flat_map(|i| i.children_named("item"));
        let root = tops
            .next()
            .ok_or_else(|| EngineError::Invalid(format!("„{name}“ hat kein `item`")))?;
        let extra = tops.count();
        if extra > 0 {
            form.warnings.push(format!(
                "{extra} weitere `item` oberster Ebene ignoriert (Wurzel = erstes `item`)"
            ));
        }
        if layout.children_named("controls").next().is_some() {
            form.warnings
                .push("`controls` direkt unter `layout` ignoriert".into());
        }
        form.build(root, None, 0, skin);
        Ok(form)
    }

    /// Name des Formulars (Ressourcenname).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Alle Objekte, Wurzel zuerst, in Baumreihenfolge (Vorordnung).
    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    /// Erstes Objekt mit diesem Namen.
    pub fn find(&self, name: &str) -> Option<&Node> {
        self.nodes.iter().find(|n| n.name.as_deref() == Some(name))
    }

    /// Hinweise beim Laden (z. B. nicht gefundene Bilder).
    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    fn build(&mut self, el: &Element, parent: Option<usize>, depth: usize, skin: &Skin) -> usize {
        let kind = if el.name == "item" {
            NodeKind::Background
        } else {
            NodeKind::Control
        };
        let props = props::properties(el);
        let class = el.get_attr("class").unwrap_or_default().to_owned();
        let name = el.get_attr("name").map(str::to_owned);
        let label = name.clone().unwrap_or_else(|| class.clone());
        let bool_prop = |n: &str| props::value(&props, n).and_then(props::parse_bool);
        let visible =
            bool_prop("Visible").unwrap_or(true) && bool_prop("InitialVisible").unwrap_or(true);
        let image_prop = match kind {
            NodeKind::Background => "Texture",
            NodeKind::Control => "Skin",
        };
        let image = props::value(&props, image_prop)
            .map(str::to_owned)
            .filter(|s| !s.trim().is_empty());
        let mut warnings = Vec::new();
        let background = (kind == NodeKind::Background).then(|| {
            let alignment = match props::value(&props, "Alignment") {
                None => Alignment::Top,
                Some(v) => Alignment::parse(v).unwrap_or_else(|| {
                    warnings.push(format!("„{label}“: unbekanntes Alignment „{v}“, laTop"));
                    Alignment::Top
                }),
            };
            let (auto_width, auto_height) = match props::value(&props, "AutoSize") {
                None => (false, false),
                Some(v) => match props::parse_bool(v) {
                    Some(b) => (b, b),
                    None => {
                        let has = |t: &str| v.split(',').any(|x| x.trim().eq_ignore_ascii_case(t));
                        (has("csWidth"), has("csHeight"))
                    }
                },
            };
            let pair = |n: &str| {
                props::value(&props, n)
                    .and_then(props::parse_list::<2>)
                    .map(|[a, b]| (a.max(0), b.max(0)))
            };
            let direction = match props::value(&props, "LayoutDirection").map(str::trim) {
                Some(v) if v.eq_ignore_ascii_case("ldHorizontal") => LayoutDirection::Horizontal,
                Some(v) if v.eq_ignore_ascii_case("ldVertical") => LayoutDirection::Vertical,
                _ => LayoutDirection::Default,
            };
            BackgroundProps {
                alignment,
                level: props::value(&props, "AlignmentLevel")
                    .and_then(props::parse_int)
                    .unwrap_or(0),
                margins: props::value(&props, "AlignmentMargins")
                    .and_then(props::parse_list::<4>)
                    .unwrap_or([0; 4]),
                allow_width: bool_prop("AllowResizeByWidth").unwrap_or(true),
                allow_height: bool_prop("AllowResizeByHeight").unwrap_or(true),
                auto_width,
                auto_height,
                size_min: pair("SizeMinimal"),
                size_max: pair("SizeMaximal"),
                direction,
            }
        });
        let place = (kind == NodeKind::Control).then(|| {
            let p = props::find(&props, "PlaceInfo");
            if p.is_none() {
                warnings.push(format!("„{label}“: ohne PlaceInfo"));
            }
            let get = |a: &str| p.and_then(|p| p.get_attr(a));
            PlaceInfo {
                anchors: get("anchors")
                    .and_then(props::parse_list::<4>)
                    .map(|a| a.map(|v| v != 0))
                    .unwrap_or([true, true, false, false]),
                margins: get("margins")
                    .and_then(props::parse_list::<4>)
                    .unwrap_or([0; 4]),
                size: get("Size")
                    .and_then(props::parse_list::<2>)
                    .map(|[w, h]| (w, h))
                    .unwrap_or((0, 0)),
            }
        });
        let frame = if kind == NodeKind::Background {
            props::value(&props, "State")
                .and_then(props::parse_int)
                .map_or(0, |v| v.max(0) as u32)
        } else {
            0
        };
        let node = Node {
            kind,
            class,
            name,
            depth,
            parent,
            items: Vec::new(),
            controls: Vec::new(),
            zorder: props::value(&props, "ZOrder").and_then(props::parse_int),
            visible,
            clip_children: bool_prop("ClipChildren").unwrap_or(false),
            color: props::color(&props, "Color"),
            image: image.clone(),
            frame,
            background,
            place,
            properties: props,
            rect: Rect::default(),
        };
        self.warnings.extend(warnings);
        if let Some(r) = &image {
            self.load_image(skin, r);
        }
        let idx = self.nodes.len();
        self.nodes.push(node);
        if kind == NodeKind::Background {
            for c in el
                .children_named("items")
                .flat_map(|i| i.children_named("item"))
            {
                let ci = self.build(c, Some(idx), depth + 1, skin);
                self.nodes[idx].items.push(ci);
            }
        }
        for c in el
            .children_named("controls")
            .flat_map(|i| i.children_named("control"))
        {
            let ci = self.build(c, Some(idx), depth + 1, skin);
            self.nodes[idx].controls.push(ci);
        }
        idx
    }

    /// Löst einen Bildverweis auf (`skin-layout.md` §5): Bildsatz gleichen Namens → Variante für
    /// 96 dpi, sonst das Bild selbst; Suche über `Skin::resolve`.
    fn load_image(&mut self, skin: &Skin, reference: &str) {
        let key = reference.to_lowercase();
        if self.images.contains_key(&key) {
            return;
        }
        let mut target = reference.to_owned();
        if let Some(set) = skin.resolve(Some(ResourceKind::ImageSet), reference) {
            let parsed = read_any(&set.data)
                .ok()
                .and_then(|(_, d)| d.into_single_root().ok())
                .and_then(|e| ImageSet::from_element(&e).ok());
            match parsed.as_ref().and_then(|s| s.select(96)) {
                Some(v) => target = v.image.clone(),
                None => self
                    .warnings
                    .push(format!("Bildsatz „{reference}“ nicht lesbar")),
            }
        }
        let img = match skin.resolve(Some(ResourceKind::Image), &target) {
            None => {
                self.warnings
                    .push(format!("Bild „{reference}“ nicht gefunden"));
                None
            }
            Some(r) => match read_image(&r.data) {
                Ok(i) => Some(Arc::new(i)),
                Err(e) => {
                    self.warnings
                        .push(format!("Bild „{reference}“ nicht lesbar: {e}"));
                    None
                }
            },
        };
        self.images.insert(key, img);
    }

    fn image_of(&self, i: usize) -> Option<&SkinImage> {
        let r = self.nodes[i].image.as_ref()?;
        self.images.get(&r.to_lowercase())?.as_deref()
    }

    /// Größe eines Einzelbilds des Bildes von Objekt `i`.
    fn image_size(&self, i: usize) -> (i32, i32) {
        self.image_of(i)
            .and_then(|img| img.frame_rect(0))
            .map_or((0, 0), |r| (r.width as i32, r.height as i32))
    }

    fn visible_items(&self, i: usize) -> Vec<usize> {
        self.nodes[i]
            .items
            .iter()
            .copied()
            .filter(|&c| self.nodes[c].visible)
            .collect()
    }

    /// Richtung, in der die Client-Kinder von `i` liegen (§2.1, `ldDefault`).
    fn client_direction(&self, i: usize) -> LayoutDirection {
        let n = &self.nodes[i];
        let bg = n.background.unwrap_or_default();
        match bg.direction {
            // Wurzel ohne Elternobjekt: untereinander [UNBESTÄTIGT, Rückfrage 30]
            LayoutDirection::Default if n.parent.is_none() => LayoutDirection::Vertical,
            LayoutDirection::Default => match (bg.alignment, n.parent) {
                (Alignment::Top | Alignment::Bottom, _) => LayoutDirection::Horizontal,
                (Alignment::Left | Alignment::Right, _) => LayoutDirection::Vertical,
                (Alignment::Client, Some(p)) => self.client_direction(p),
                (Alignment::Client, None) => LayoutDirection::Vertical,
            },
            d => d,
        }
    }

    /// Wunschgröße eines Hintergrundobjekts (§2.3).
    pub fn preferred_size(&self, i: usize) -> (i32, i32) {
        let n = &self.nodes[i];
        let bg = n.background.unwrap_or_default();
        let tex = self.image_size(i);
        let min = bg.size_min.unwrap_or((0, 0));
        let mut w = min.0.max(tex.0);
        let mut h = min.1.max(tex.1);
        if bg.auto_width || bg.auto_height {
            let (aw, ah) = self.children_size(i);
            if bg.auto_width {
                w = w.max(aw);
            }
            if bg.auto_height {
                h = h.max(ah);
            }
        }
        clamp_size((w, h), bg)
    }

    /// Platzbedarf der Hintergrund-Kinder (§2.3, [UNBESTÄTIGT]).
    fn children_size(&self, i: usize) -> (i32, i32) {
        let mut sum_tb_h = 0;
        let mut max_tb_w = 0;
        let mut sum_lr_w = 0;
        let mut max_lr_h = 0;
        let mut clients = Vec::new();
        for c in self.visible_items(i) {
            let bg = self.nodes[c].background.unwrap_or_default();
            let (w, h) = self.preferred_size(c);
            let [ml, mt, mr, mb] = bg.margins;
            let (w, h) = (w + ml + mr, h + mt + mb);
            match bg.alignment {
                Alignment::Top | Alignment::Bottom => {
                    sum_tb_h += h;
                    max_tb_w = max_tb_w.max(w);
                }
                Alignment::Left | Alignment::Right => {
                    sum_lr_w += w;
                    max_lr_h = max_lr_h.max(h);
                }
                Alignment::Client => clients.push((w, h)),
            }
        }
        let (cw, ch) = if self.client_direction(i) == LayoutDirection::Horizontal {
            (
                clients.iter().map(|c| c.0).sum(),
                clients.iter().map(|c| c.1).max().unwrap_or(0),
            )
        } else {
            (
                clients.iter().map(|c| c.0).max().unwrap_or(0),
                clients.iter().map(|c| c.1).sum(),
            )
        };
        (max_tb_w.max(sum_lr_w + cw), sum_tb_h + max_lr_h.max(ch))
    }

    /// Mindestgröße des Formulars = Wunschgröße der Wurzel (§2.3); ist sie in einer Richtung 0,
    /// gilt dort der Platzbedarf der Kinder.
    pub fn min_size(&self) -> (u32, u32) {
        let (mut w, mut h) = self.preferred_size(0);
        if w <= 0 || h <= 0 {
            let (cw, ch) = self.children_size(0);
            if w <= 0 {
                w = cw;
            }
            if h <= 0 {
                h = ch;
            }
        }
        (
            (w.max(1) as u32).min(MAX_FORM_SIZE),
            (h.max(1) as u32).min(MAX_FORM_SIZE),
        )
    }

    /// Berechnet alle Rechtecke für die Formulargröße `size` (Wurzel = (0, 0, B, H)).
    pub fn layout(&mut self, size: (u32, u32)) {
        let (w, h) = (
            size.0.min(MAX_FORM_SIZE) as i32,
            size.1.min(MAX_FORM_SIZE) as i32,
        );
        self.layout_node(0, Rect::new(0, 0, w, h));
    }

    fn layout_node(&mut self, i: usize, rect: Rect) {
        self.nodes[i].rect = rect;
        let mut items = self.visible_items(i);
        // Hintergrund-Kinder: Gruppe, dann AlignmentLevel, dann Dokumentreihenfolge
        items.sort_by_key(|&c| {
            let bg = self.nodes[c].background.unwrap_or_default();
            (bg.alignment.group(), bg.level)
        });
        let mut r = rect;
        let mut clients = Vec::new();
        let mut placed = Vec::new();
        for &c in &items {
            let bg = self.nodes[c].background.unwrap_or_default();
            let [ml, mt, mr, mb] = bg.margins;
            let avail = shrink(r, bg.margins);
            let (pw, ph) = self.preferred_size(c);
            let width = |full: i32| {
                if bg.allow_width {
                    clamp_dim(full, bg.size_min.map(|s| s.0), bg.size_max.map(|s| s.0))
                } else {
                    pw
                }
            };
            let height = |full: i32| {
                if bg.allow_height {
                    clamp_dim(full, bg.size_min.map(|s| s.1), bg.size_max.map(|s| s.1))
                } else {
                    ph
                }
            };
            let cr = match bg.alignment {
                Alignment::Top => {
                    let rc = Rect::new(avail.x, avail.y, width(avail.w), ph);
                    let used = ph + mt + mb;
                    r.y += used;
                    r.h = (r.h - used).max(0);
                    rc
                }
                Alignment::Bottom => {
                    let rc = Rect::new(avail.x, avail.bottom() - ph, width(avail.w), ph);
                    r.h = (r.h - (ph + mt + mb)).max(0);
                    rc
                }
                Alignment::Left => {
                    let rc = Rect::new(avail.x, avail.y, pw, height(avail.h));
                    let used = pw + ml + mr;
                    r.x += used;
                    r.w = (r.w - used).max(0);
                    rc
                }
                Alignment::Right => {
                    let rc = Rect::new(avail.right() - pw, avail.y, pw, height(avail.h));
                    r.w = (r.w - (pw + ml + mr)).max(0);
                    rc
                }
                Alignment::Client => {
                    clients.push(c);
                    continue;
                }
            };
            placed.push((c, cr));
        }
        // Client-Kinder teilen den Rest (§2.2 Schritt 3)
        if clients.len() == 1 {
            let c = clients[0];
            let bg = self.nodes[c].background.unwrap_or_default();
            let (pw, ph) = self.preferred_size(c);
            let a = shrink(r, bg.margins);
            let w = if bg.allow_width {
                clamp_dim(a.w, bg.size_min.map(|s| s.0), bg.size_max.map(|s| s.0))
            } else {
                pw
            };
            let h = if bg.allow_height {
                clamp_dim(a.h, bg.size_min.map(|s| s.1), bg.size_max.map(|s| s.1))
            } else {
                ph
            };
            placed.push((c, Rect::new(a.x, a.y, w, h)));
        } else if !clients.is_empty() {
            let horizontal = self.client_direction(i) == LayoutDirection::Horizontal;
            let infos: Vec<(usize, BackgroundProps, (i32, i32))> = clients
                .iter()
                .map(|&c| {
                    (
                        c,
                        self.nodes[c].background.unwrap_or_default(),
                        self.preferred_size(c),
                    )
                })
                .collect();
            let along = |bg: &BackgroundProps, p: (i32, i32)| {
                let [ml, mt, mr, mb] = bg.margins;
                if horizontal {
                    p.0 + ml + mr
                } else {
                    p.1 + mt + mb
                }
            };
            let total = if horizontal { r.w } else { r.h };
            let used: i32 = infos.iter().map(|(_, bg, p)| along(bg, *p)).sum();
            let growers: Vec<usize> = infos
                .iter()
                .enumerate()
                .filter(|(_, (_, bg, _))| {
                    if horizontal {
                        bg.allow_width
                    } else {
                        bg.allow_height
                    }
                })
                .map(|(k, _)| k)
                .collect();
            let rest = total - used;
            let mut extra = vec![0; infos.len()];
            if !growers.is_empty() {
                let k = growers.len() as i32;
                let (share, rem) = (rest.div_euclid(k), rest.rem_euclid(k));
                for (n, &g) in growers.iter().enumerate() {
                    extra[g] = share + i32::from((n as i32) < rem);
                }
            }
            let mut pos = if horizontal { r.x } else { r.y };
            for (k, (c, bg, p)) in infos.iter().enumerate() {
                let [ml, mt, mr, mb] = bg.margins;
                let len = (along(bg, *p) + extra[k]).max(0);
                let rc = if horizontal {
                    let w = (len - ml - mr).max(0);
                    let h = if bg.allow_height {
                        (r.h - mt - mb).max(0)
                    } else {
                        p.1
                    };
                    Rect::new(pos + ml, r.y + mt, w, h)
                } else {
                    let h = (len - mt - mb).max(0);
                    let w = if bg.allow_width {
                        (r.w - ml - mr).max(0)
                    } else {
                        p.0
                    };
                    Rect::new(r.x + ml, pos + mt, w, h)
                };
                pos += len;
                placed.push((*c, rc));
            }
        }
        for (c, rc) in placed {
            self.layout_node(c, rc);
        }
        self.layout_controls(i);
    }

    fn layout_controls(&mut self, i: usize) {
        let parent = self.nodes[i].rect;
        let controls = self.nodes[i].controls.clone();
        for c in controls {
            let p = self.nodes[c].place.unwrap_or_default();
            let rel = p.place((parent.w, parent.h));
            let rect = Rect::new(parent.x + rel.x, parent.y + rel.y, rel.w, rel.h);
            self.nodes[c].rect = rect;
            self.layout_controls(c);
        }
    }

    /// Zeichnet das Formular (Ruhezustand, Einzelbild 0) in den Puffer (§4). Text, Spektrum und
    /// andere dynamische Inhalte werden in Schritt 1 nicht gezeichnet.
    pub fn render(&self, surface: &mut Surface) {
        let clip = surface.bounds();
        self.render_node(0, surface, &clip);
    }

    fn render_node(&self, i: usize, s: &mut Surface, clip: &Rect) {
        let n = &self.nodes[i];
        if !n.visible || clip.is_empty() {
            return;
        }
        if let Some(c) = n.color {
            if c >> 24 != 0 {
                s.fill_rect(n.rect, Pargb::from_argb(c), clip);
            }
        }
        if let Some(img) = self.image_of(i) {
            draw_skin_image(s, img, n.frame, n.rect, clip);
        }
        let child_clip = if n.clip_children {
            clip.intersect(&n.rect)
        } else {
            *clip
        };
        for list in [&n.items, &n.controls] {
            let mut order: Vec<usize> = list.clone();
            order.sort_by_key(|&c| self.nodes[c].zorder.unwrap_or(0));
            for c in order {
                self.render_node(c, s, &child_clip);
            }
        }
    }
}

/// Zeichnet Einzelbild `frame` eines Skin-Bildes in `dst` (§4.2): Tile Areas bei `draw` Bit 2,
/// sonst 9-Slice bei Rändern A ≠ 0, sonst ganzes Einzelbild nach dem Streckmodus.
pub fn draw_skin_image(s: &mut Surface, img: &SkinImage, frame: u32, dst: Rect, clip: &Rect) {
    let Some(px) = &img.pixels else {
        return;
    };
    let Some(view) = ImageView::new(px.width, px.height, &px.data) else {
        return;
    };
    let k = if frame < img.frame_count() { frame } else { 0 };
    let Some(fr) = img.frame_rect(k) else {
        return;
    };
    let src = Rect::new(fr.x as i32, fr.y as i32, fr.width as i32, fr.height as i32);
    let mode = match img.draw.map(|d| d.stretch) {
        Some(StretchMode::Tile) => FillMode::Tile,
        Some(StretchMode::Center) => FillMode::Center,
        _ => FillMode::Stretch,
    };
    let m = img.margins();
    if img.uses_tile_areas() {
        let l = img.layout.unwrap_or_default();
        let areas = TileAreas {
            vertical: l.tile_direction == TileDirection::Vertical,
            areas: l.tile_areas.map(|a| (a.position, a.length)),
        };
        s.draw_tile_areas(&view, src, &areas, dst, mode, clip);
    } else if !m.is_zero() {
        let margins = [m.left, m.top, m.right, m.bottom].map(|v| v.min(i32::MAX as u32) as i32);
        s.draw_nine_slice(&view, src, margins, dst, mode, clip);
    } else {
        s.draw_image(&view, src, dst, mode, clip);
    }
}

fn shrink(r: Rect, m: [i32; 4]) -> Rect {
    let [l, t, rr, b] = m;
    Rect::new(
        r.x + l,
        r.y + t,
        (r.w - l - rr).max(0),
        (r.h - t - b).max(0),
    )
}

/// Begrenzt auf Minimum und Maximum (0 = unbegrenzt); das Minimum gewinnt.
fn clamp_dim(v: i32, min: Option<i32>, max: Option<i32>) -> i32 {
    let mut v = v.max(0);
    if let Some(mx) = max.filter(|&m| m > 0) {
        v = v.min(mx);
    }
    if let Some(mn) = min {
        v = v.max(mn);
    }
    v
}

fn clamp_size(s: (i32, i32), bg: BackgroundProps) -> (i32, i32) {
    let mx = bg.size_max.unwrap_or((0, 0));
    let w = if mx.0 > 0 { s.0.min(mx.0) } else { s.0 };
    let h = if mx.1 > 0 { s.1.min(mx.1) } else { s.1 };
    (w.max(0), h.max(0))
}
