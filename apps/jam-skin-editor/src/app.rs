//! Fenster des Inspektors (Z1): links Strukturbaum bzw. Ressourcen mit Filter, in der Mitte die
//! Vorschau (Ruhebild des gewählten Formulars mit Rahmen um das gewählte Element bzw. das Bild
//! der gewählten Ressource), rechts Inspektor bzw. Ressourcen-Details mit Rückverweisen.
//!
//! Bedienung: Text tippen filtert die Liste (Name oder Klasse), Rücktaste löscht, Escape leert
//! den Filter; ↑/↓, Bild ↑/↓, Pos1/Ende wählen; ←/→ klappen zu/auf (bzw. zum Elternteil/ersten
//! Kind), Eingabe klappt um; Tab wechselt zwischen Struktur und Ressourcen; Strg+O öffnet,
//! Strg+Q beendet. Klick in die Vorschau wählt das Element im Baum. Nichts wird gespeichert.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Duration;

use jam_desktop::chooser::{self, Choice, ChooseKind};
use jam_render::dock::{self, EdgeHit, Insets};
use jam_render::window::{Key, KeyModifiers, PointerButton, PointerEvent, Reaction, WindowContent};
use jam_render::{Rect, Surface};
use jam_skin_engine::menu::MenuLook;
use jam_skin_engine::text::HAlign;

use crate::i18n::{tr, trf};
use crate::inspect::{self, Default as Dflt, Section};
use crate::model::SkinModel;
use crate::ui::{self, Palette};

/// Anfangsgröße des Fensters.
pub const SIZE: (u32, u32) = (1100, 720);
/// Mindestgröße.
pub const MIN_SIZE: (u32, u32) = (760, 480);
/// Kopfzeile (Titel, Schließen)
pub const HEAD_H: i32 = 30;
/// Werkzeugleiste
pub const TOOL_H: i32 = 32;
/// Statuszeile
pub const STATUS_H: i32 = 22;
/// Breite der linken Spalte
pub const LEFT_W: i32 = 300;
/// Breite der rechten Spalte
pub const RIGHT_W: i32 = 420;
/// Zeilenhöhe der Listen
pub const ROW_H: i32 = 18;
/// Einrückung je Ebene im Baum
pub const INDENT: i32 = 14;

/// Linke Spalte: Struktur oder Ressourcen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Tree,
    Resources,
}

/// Flächen des Fensters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Areas {
    pub close: Rect,
    pub open: Rect,
    pub tab_tree: Rect,
    pub tab_res: Rect,
    pub filter: Rect,
    pub list: Rect,
    pub preview: Rect,
    pub right: Rect,
    pub status: Rect,
}

impl Areas {
    /// Flächen für die Fenstergröße.
    pub fn of(size: (u32, u32)) -> Areas {
        let (w, h) = (size.0 as i32, size.1 as i32);
        let top = HEAD_H + TOOL_H;
        let body_h = (h - top - STATUS_H).max(0);
        let left = Rect::new(0, top, LEFT_W, body_h);
        let tabw = (LEFT_W - 16) / 2;
        Areas {
            close: Rect::new(w - HEAD_H, 0, HEAD_H, HEAD_H),
            open: Rect::new(8, HEAD_H + 5, 120, 22),
            tab_tree: Rect::new(6, top + 4, tabw, 22),
            tab_res: Rect::new(10 + tabw, top + 4, tabw, 22),
            filter: Rect::new(6, top + 30, LEFT_W - 12, 22),
            list: Rect::new(6, top + 58, LEFT_W - 12, (left.h - 62).max(0)),
            preview: Rect::new(
                LEFT_W + 6,
                top + 6,
                (w - LEFT_W - RIGHT_W - 12).max(0),
                (body_h - 12).max(0),
            ),
            right: Rect::new(w - RIGHT_W, top, RIGHT_W, body_h),
            status: Rect::new(0, h - STATUS_H, w, STATUS_H),
        }
    }
}

/// Spalten des Inspektors (x-Anfang relativ zur rechten Spalte, Breite).
fn insp_cols(right: Rect) -> [(i32, i32); 4] {
    let x0 = right.x + 8;
    let w = right.w - 16;
    let a = w * 31 / 100;
    let b = w * 18 / 100;
    let c = w * 28 / 100;
    [
        (x0, a),
        (x0 + a, b),
        (x0 + a + b, c),
        (x0 + a + b + c, w - a - b - c),
    ]
}

/// Inhalt des Inspektors als Zeilen zum Zeichnen.
#[derive(Debug, Clone, PartialEq)]
pub enum InspLine {
    /// Überschrift (Klasse/Gruppe bzw. Element)
    Title(String),
    /// Eigenschaft
    Prop(inspect::Row),
    /// Freier Text (Formularangaben, Ressourcen)
    Text(String, String),
}

/// Der Editor (schreibgeschützt).
pub struct Editor {
    pub model: Option<SkinModel>,
    /// Meldung (z. B. Fehler beim Öffnen)
    pub message: Option<String>,
    pub tab: Tab,
    pub tree_filter: String,
    pub res_filter: String,
    /// aufgeklappte Baumeinträge
    pub expanded: HashSet<usize>,
    /// gewählter Baumeintrag
    pub selected: Option<usize>,
    pub tree_scroll: usize,
    /// gewählte Ressource (Index in `SkinModel::resources`)
    pub res_selected: Option<usize>,
    pub res_scroll: usize,
    pub insp_scroll: usize,
    /// Bildlauf der Vorschau (x, y)
    pub preview_scroll: (i32, i32),
    look: MenuLook,
    palette: Palette,
    mods: KeyModifiers,
    chooser: Option<Receiver<Choice>>,
    size: (u32, u32),
    /// Testzugang: Zustand nach jedem Zeichnen in diese Datei
    state_file: Option<PathBuf>,
}

impl Editor {
    /// Leerer Editor.
    pub fn new() -> Editor {
        let (look, palette) = ui::look();
        Editor {
            model: None,
            message: None,
            tab: Tab::Tree,
            tree_filter: String::new(),
            res_filter: String::new(),
            expanded: HashSet::new(),
            selected: None,
            tree_scroll: 0,
            res_selected: None,
            res_scroll: 0,
            insp_scroll: 0,
            preview_scroll: (0, 0),
            look,
            palette,
            mods: KeyModifiers::default(),
            chooser: None,
            size: SIZE,
            state_file: std::env::var_os("JAM_SKIN_EDITOR_STATE").map(PathBuf::from),
        }
    }

    /// Skin öffnen; Fehler als Meldung.
    pub fn open(&mut self, path: &Path) {
        match SkinModel::open(path) {
            Ok(m) => self.set_model(m),
            Err(e) => self.message = Some(e),
        }
    }

    /// Geöffneten Skin übernehmen: erstes Formular gewählt und aufgeklappt.
    pub fn set_model(&mut self, m: SkinModel) {
        self.expanded.clear();
        for (k, e) in m.tree.iter().enumerate() {
            if e.depth == 0 && e.form == 0 {
                self.expanded.insert(k);
            }
        }
        self.selected = (!m.tree.is_empty()).then_some(0);
        self.res_selected = (!m.resources.is_empty()).then_some(0);
        self.message = None;
        self.tree_filter.clear();
        self.res_filter.clear();
        self.tree_scroll = 0;
        self.res_scroll = 0;
        self.insp_scroll = 0;
        self.preview_scroll = (0, 0);
        self.model = Some(m);
    }

    // ---------- Listen ----------

    /// Sichtbare Baumeinträge: ohne Filter unter aufgeklappten Eltern; mit Filter die
    /// Treffer und ihre Vorfahren.
    pub fn visible_tree(&self) -> Vec<usize> {
        let Some(m) = &self.model else {
            return Vec::new();
        };
        let f = self.tree_filter.trim();
        if f.is_empty() {
            let mut out = Vec::new();
            for (k, e) in m.tree.iter().enumerate() {
                let mut p = e.parent;
                let mut shown = true;
                while let Some(q) = p {
                    if !self.expanded.contains(&q) {
                        shown = false;
                        break;
                    }
                    p = m.tree[q].parent;
                }
                if shown {
                    out.push(k);
                }
            }
            return out;
        }
        let mut keep = vec![false; m.tree.len()];
        for (k, e) in m.tree.iter().enumerate() {
            if e.matches(f) {
                let mut p = Some(k);
                while let Some(q) = p {
                    keep[q] = true;
                    p = m.tree[q].parent;
                }
            }
        }
        (0..m.tree.len()).filter(|&k| keep[k]).collect()
    }

    /// Sichtbare Ressourcen (Filter auf Name und Art).
    pub fn visible_resources(&self) -> Vec<usize> {
        let Some(m) = &self.model else {
            return Vec::new();
        };
        let f = self.res_filter.trim().to_lowercase();
        (0..m.resources.len())
            .filter(|&k| {
                let r = &m.resources[k];
                f.is_empty()
                    || r.name.to_lowercase().contains(&f)
                    || kind_label(r.kind).to_lowercase().contains(&f)
            })
            .collect()
    }

    fn list_rows(&self) -> usize {
        (Areas::of(self.size).list.h / ROW_H).max(1) as usize
    }

    fn filter_mut(&mut self) -> &mut String {
        match self.tab {
            Tab::Tree => &mut self.tree_filter,
            Tab::Resources => &mut self.res_filter,
        }
    }

    /// Filter geändert: Auswahl auf den ersten Treffer, wenn die bisherige nicht mehr sichtbar ist.
    fn filter_changed(&mut self) {
        match self.tab {
            Tab::Tree => {
                let v = self.visible_tree();
                let f = self.tree_filter.trim().to_owned();
                let m = self.model.as_ref();
                let first_hit = v
                    .iter()
                    .copied()
                    .find(|&k| f.is_empty() || m.is_some_and(|m| m.tree[k].matches(&f)));
                if self.selected.is_none_or(|s| !v.contains(&s))
                    || (!f.is_empty()
                        && self
                            .selected
                            .is_some_and(|s| m.is_some_and(|m| !m.tree[s].matches(&f))))
                {
                    self.select_entry(first_hit);
                }
                self.tree_scroll = 0;
                self.reveal_selected();
            }
            Tab::Resources => {
                let v = self.visible_resources();
                if self.res_selected.is_none_or(|s| !v.contains(&s)) {
                    self.res_selected = v.first().copied();
                }
                self.res_scroll = 0;
            }
        }
    }

    fn select_entry(&mut self, k: Option<usize>) {
        if self.selected != k {
            self.insp_scroll = 0;
            let form_changed = match (&self.model, self.selected, k) {
                (Some(m), Some(a), Some(b)) => m.tree[a].form != m.tree[b].form,
                _ => true,
            };
            if form_changed {
                self.preview_scroll = (0, 0);
            }
        }
        self.selected = k;
    }

    /// Gewählten Eintrag in den sichtbaren Bereich rollen.
    fn reveal_selected(&mut self) {
        let rows = self.list_rows();
        match self.tab {
            Tab::Tree => {
                let v = self.visible_tree();
                if let Some(i) = self.selected.and_then(|s| v.iter().position(|&x| x == s)) {
                    if i < self.tree_scroll {
                        self.tree_scroll = i;
                    } else if i >= self.tree_scroll + rows {
                        self.tree_scroll = i + 1 - rows;
                    }
                }
            }
            Tab::Resources => {
                let v = self.visible_resources();
                if let Some(i) = self
                    .res_selected
                    .and_then(|s| v.iter().position(|&x| x == s))
                {
                    if i < self.res_scroll {
                        self.res_scroll = i;
                    } else if i >= self.res_scroll + rows {
                        self.res_scroll = i + 1 - rows;
                    }
                }
            }
        }
    }

    /// Element `node` im Formular `form` wählen (aus der Vorschau): Vorfahren aufklappen, bei
    /// verdeckendem Filter den Filter leeren.
    pub fn select_node(&mut self, form: usize, node: Option<usize>) -> bool {
        let Some(k) = self.model.as_ref().and_then(|m| m.entry_of(form, node)) else {
            return false;
        };
        if let Some(m) = &self.model {
            let mut p = m.tree[k].parent;
            while let Some(q) = p {
                self.expanded.insert(q);
                p = m.tree[q].parent;
            }
        }
        self.tab = Tab::Tree;
        self.select_entry(Some(k));
        if !self.visible_tree().contains(&k) {
            self.tree_filter.clear();
        }
        self.reveal_selected();
        true
    }

    /// Gewähltes Formular (der gewählte Eintrag gehört dazu).
    pub fn current_form(&self) -> Option<usize> {
        let m = self.model.as_ref()?;
        Some(self.selected.map_or(0, |s| m.tree[s].form)).filter(|&f| f < m.forms.len())
    }

    fn move_selection(&mut self, delta: isize, absolute: Option<bool>) {
        let (v, cur) = match self.tab {
            Tab::Tree => (self.visible_tree(), self.selected),
            Tab::Resources => (self.visible_resources(), self.res_selected),
        };
        if v.is_empty() {
            return;
        }
        let i = cur.and_then(|c| v.iter().position(|&x| x == c));
        let n = v.len() as isize;
        let j = match absolute {
            Some(true) => 0,
            Some(false) => n - 1,
            None => match i {
                Some(i) => (i as isize + delta).clamp(0, n - 1),
                None => 0,
            },
        } as usize;
        match self.tab {
            Tab::Tree => self.select_entry(Some(v[j])),
            Tab::Resources => self.res_selected = Some(v[j]),
        }
        self.reveal_selected();
    }

    fn toggle(&mut self, k: usize) {
        if !self.expanded.remove(&k) {
            self.expanded.insert(k);
        }
    }

    fn left_right(&mut self, right: bool) {
        let Some(k) = self.selected else { return };
        let Some(m) = &self.model else { return };
        let e = &m.tree[k];
        let filtering = !self.tree_filter.trim().is_empty();
        if right {
            if e.has_children && !self.expanded.contains(&k) && !filtering {
                self.expanded.insert(k);
            } else if e.has_children {
                let first = self
                    .visible_tree()
                    .into_iter()
                    .find(|&x| m.tree[x].parent == Some(k));
                if first.is_some() {
                    self.select_entry(first);
                }
            }
        } else if e.has_children && self.expanded.contains(&k) && !filtering {
            self.expanded.remove(&k);
        } else if let Some(p) = e.parent {
            self.select_entry(Some(p));
        }
        self.reveal_selected();
    }

    // ---------- Inspektor ----------

    /// Zeilen der rechten Spalte für die aktuelle Auswahl.
    pub fn inspector_lines(&self) -> Vec<InspLine> {
        let Some(m) = &self.model else {
            return Vec::new();
        };
        let mut out = Vec::new();
        match self.tab {
            Tab::Tree => {
                let Some(k) = self.selected else { return out };
                let e = &m.tree[k];
                let f = &m.forms[e.form];
                match e.node {
                    None => {
                        out.push(InspLine::Title(trf("insp.form", &[("name", &f.name)])));
                        match &f.form {
                            Ok(form) => {
                                let (iw, ih) = form.initial_size();
                                let (mw, mh) = form.min_size();
                                let (xw, xh) = form.max_size();
                                let side = |v: Option<u32>| {
                                    v.map_or_else(|| tr("insp.free").to_owned(), |v| v.to_string())
                                };
                                out.push(InspLine::Text(
                                    tr("insp.size_initial").into(),
                                    format!("{iw} × {ih}"),
                                ));
                                out.push(InspLine::Text(
                                    tr("insp.size_min").into(),
                                    format!("{mw} × {mh}"),
                                ));
                                out.push(InspLine::Text(
                                    tr("insp.size_max").into(),
                                    format!("{} × {}", side(xw), side(xh)),
                                ));
                                out.push(InspLine::Text(
                                    tr("insp.elements").into(),
                                    form.nodes().len().to_string(),
                                ));
                                for w in form.warnings() {
                                    out.push(InspLine::Text(tr("insp.warning").into(), w.clone()));
                                }
                            }
                            Err(err) => {
                                out.push(InspLine::Text(tr("insp.error").into(), err.clone()));
                            }
                        }
                    }
                    Some(n) => {
                        let Ok(form) = &f.form else { return out };
                        let node = &form.nodes()[n];
                        let spec = inspect::spec_class(&node.class, &node.properties);
                        let head = format!(
                            "{} — {}{}",
                            node.name.as_deref().unwrap_or("–"),
                            node.class_or_link(),
                            spec.map(|s| format!(" ({})", s.class)).unwrap_or_default()
                        );
                        out.push(InspLine::Title(head));
                        let r = node.rect;
                        out.push(InspLine::Text(
                            tr("insp.rect").into(),
                            format!("{}, {} · {} × {}", r.x, r.y, r.w, r.h),
                        ));
                        if spec.is_none() {
                            out.push(InspLine::Text(
                                tr("insp.spec").into(),
                                tr("insp.no_spec").into(),
                            ));
                        }
                        for s in inspect::sections(&node.class, &node.properties) {
                            out.push(InspLine::Title(section_title(&s)));
                            out.extend(s.rows.into_iter().map(InspLine::Prop));
                        }
                    }
                }
            }
            Tab::Resources => {
                let Some(r) = self.res_selected.and_then(|k| m.resources.get(k)) else {
                    return out;
                };
                out.push(InspLine::Title(r.name.clone()));
                out.push(InspLine::Text(
                    tr("res.kind").into(),
                    kind_label(r.kind).into(),
                ));
                out.push(InspLine::Text(
                    tr("res.size").into(),
                    trf("res.bytes", &[("n", &r.size.to_string())]),
                ));
                if let Some(img) = m.image_of(r) {
                    out.push(InspLine::Text(
                        tr("res.pixels").into(),
                        format!("{} × {}", img.width(), img.height()),
                    ));
                }
                if let Some(f) = &r.family {
                    out.push(InspLine::Text(tr("res.family").into(), f.clone()));
                }
                out.push(InspLine::Title(trf(
                    "res.used_by",
                    &[("n", &r.uses.len().to_string())],
                )));
                if r.uses.is_empty() {
                    out.push(InspLine::Text(String::new(), tr("res.unused").into()));
                }
                for u in &r.uses {
                    out.push(InspLine::Text(String::new(), u.label(tr("res.schema"))));
                }
            }
        }
        out
    }

    // ---------- Zeichnen ----------

    fn draw_head(&self, s: &mut Surface, a: &Areas) {
        let c = &self.palette;
        let w = s.width() as i32;
        ui::fill(s, Rect::new(0, 0, w, HEAD_H), c.head);
        ui::draw_text(
            s,
            &self.look,
            &ui::style(&self.look, true),
            &self.title(),
            Rect::new(10, 0, w - 50, HEAD_H),
        );
        let mut st = ui::style(&self.look, true);
        st.halign = HAlign::Center;
        ui::draw_text(s, &self.look, &st, "×", a.close);
        ui::fill(s, Rect::new(0, HEAD_H + TOOL_H - 1, w, 1), c.line);
        ui::button(s, &self.look, c, a.open, tr("tool.open"), false);
        if let Some(m) = &self.model {
            let info = trf(
                "tool.info",
                &[
                    ("format", &m.format.to_string()),
                    ("forms", &m.forms.len().to_string()),
                    ("res", &m.resources.len().to_string()),
                ],
            );
            ui::draw_colored(
                s,
                &self.look,
                &info,
                Rect::new(a.open.right() + 12, HEAD_H, w - a.open.right() - 20, TOOL_H),
                c.dim,
                false,
            );
        }
    }

    fn draw_left(&self, s: &mut Surface, a: &Areas) {
        let c = &self.palette;
        let look = &self.look;
        ui::button(
            s,
            look,
            c,
            a.tab_tree,
            tr("tab.tree"),
            self.tab == Tab::Tree,
        );
        ui::button(
            s,
            look,
            c,
            a.tab_res,
            tr("tab.resources"),
            self.tab == Tab::Resources,
        );
        ui::field_box(s, c, a.filter, true);
        let f = match self.tab {
            Tab::Tree => &self.tree_filter,
            Tab::Resources => &self.res_filter,
        };
        let inner = Rect::new(a.filter.x + 5, a.filter.y, a.filter.w - 10, a.filter.h);
        if f.is_empty() {
            ui::draw_colored(s, look, tr("filter.hint"), inner, c.dim, false);
        } else {
            let st = ui::style(look, false);
            ui::draw_text(s, look, &st, f, inner);
            let x = inner.x + ui::measure(look, &st, f) + 1;
            ui::fill(s, Rect::new(x, inner.y + 4, 1, inner.h - 8), c.fg);
        }
        ui::field_box(s, c, a.list, false);
        let Some(m) = &self.model else { return };
        let rows = self.list_rows();
        match self.tab {
            Tab::Tree => {
                let v = self.visible_tree();
                let filt = self.tree_filter.trim();
                for (i, &k) in v.iter().skip(self.tree_scroll).take(rows).enumerate() {
                    let e = &m.tree[k];
                    let y = a.list.y + 1 + i as i32 * ROW_H;
                    let row = Rect::new(a.list.x + 1, y, a.list.w - 2, ROW_H);
                    if self.selected == Some(k) {
                        ui::fill(s, row, c.select);
                    }
                    let x = row.x + 4 + e.depth as i32 * INDENT;
                    if e.has_children {
                        let open = !filt.is_empty() || self.expanded.contains(&k);
                        let mut st = ui::style(look, false);
                        st.halign = HAlign::Center;
                        ui::draw_text(
                            s,
                            look,
                            &st,
                            if open { "−" } else { "+" },
                            Rect::new(x, y, 12, ROW_H),
                        );
                    }
                    let label = if e.node.is_none() {
                        e.name.clone()
                    } else if e.name.is_empty() {
                        format!("({})", e.class)
                    } else {
                        format!("{} ({})", e.name, e.class)
                    };
                    let hit = !filt.is_empty() && e.matches(filt);
                    let st = ui::style(look, e.node.is_none() || hit);
                    let tr_ = Rect::new(x + 14, y, row.right() - x - 16, ROW_H);
                    let shown = ui::ellipsize(look, &st, &label, tr_.w);
                    ui::draw_text(s, look, &st, &shown, tr_);
                }
            }
            Tab::Resources => {
                let v = self.visible_resources();
                for (i, &k) in v.iter().skip(self.res_scroll).take(rows).enumerate() {
                    let r = &m.resources[k];
                    let y = a.list.y + 1 + i as i32 * ROW_H;
                    let row = Rect::new(a.list.x + 1, y, a.list.w - 2, ROW_H);
                    if self.res_selected == Some(k) {
                        ui::fill(s, row, c.select);
                    }
                    let st = ui::style(look, false);
                    let kind = kind_label(r.kind);
                    let kw = ui::measure(look, &st, kind);
                    let name = ui::ellipsize(look, &st, &r.name, row.w - kw - 20);
                    ui::draw_text(
                        s,
                        look,
                        &st,
                        &name,
                        Rect::new(row.x + 4, y, row.w - kw - 12, ROW_H),
                    );
                    ui::draw_colored(
                        s,
                        look,
                        kind,
                        Rect::new(row.right() - kw - 6, y, kw + 4, ROW_H),
                        c.dim,
                        false,
                    );
                }
            }
        }
    }

    /// Ursprung des Ruhebilds im Fenster.
    pub fn preview_origin(&self) -> (i32, i32) {
        let a = Areas::of(self.size);
        (
            a.preview.x - self.preview_scroll.0,
            a.preview.y - self.preview_scroll.1,
        )
    }

    fn draw_preview(&self, s: &mut Surface, a: &Areas) {
        let c = &self.palette;
        ui::outline(
            s,
            Rect::new(
                a.preview.x - 1,
                a.preview.y - 1,
                a.preview.w + 2,
                a.preview.h + 2,
            ),
            c.border,
        );
        let Some(m) = &self.model else {
            ui::fill(s, a.preview, c.field);
            let msg = self.message.as_deref().unwrap_or(tr("preview.empty"));
            ui::draw_colored(
                s,
                &self.look,
                msg,
                Rect::new(a.preview.x + 10, a.preview.y + 10, a.preview.w - 20, 24),
                if self.message.is_some() {
                    c.error
                } else {
                    c.dim
                },
                false,
            );
            return;
        };
        match self.tab {
            Tab::Tree => {
                let Some(fi) = self.current_form() else {
                    return;
                };
                let origin = self.preview_origin();
                ui::fill_checker(s, a.preview, origin);
                match &m.forms[fi].preview {
                    Some(img) => {
                        ui::blit(s, img, origin, a.preview);
                        if let Some(r) = self.selected_rect() {
                            let r = Rect::new(r.x + origin.0, r.y + origin.1, r.w, r.h);
                            for (k, col) in [(1, c.frame), (2, 0xFFFF_FFFF)] {
                                ui::outline_clipped(
                                    s,
                                    Rect::new(r.x - k, r.y - k, r.w + 2 * k, r.h + 2 * k),
                                    col,
                                    a.preview,
                                );
                            }
                        }
                    }
                    None => {
                        let err = match &m.forms[fi].form {
                            Err(e) => e.clone(),
                            Ok(_) => tr("preview.none").to_owned(),
                        };
                        ui::draw_colored(
                            s,
                            &self.look,
                            &err,
                            Rect::new(a.preview.x + 10, a.preview.y + 10, a.preview.w - 20, 24),
                            c.error,
                            false,
                        );
                    }
                }
            }
            Tab::Resources => {
                ui::fill(s, a.preview, c.field);
                let Some(r) = self.res_selected.and_then(|k| m.resources.get(k)) else {
                    return;
                };
                if let Some(img) = m.image_of(r) {
                    let inner = Rect::new(
                        a.preview.x + 10,
                        a.preview.y + 10,
                        a.preview.w - 20,
                        a.preview.h - 20,
                    );
                    let fit = jam_render::fit_rect(img.width(), img.height(), inner);
                    let fit = if img.width() as i32 <= inner.w && img.height() as i32 <= inner.h {
                        // nicht vergrößern über 4fach
                        let k = (inner.w / img.width().max(1) as i32)
                            .min(inner.h / img.height().max(1) as i32)
                            .clamp(1, 4);
                        let (w, h) = (img.width() as i32 * k, img.height() as i32 * k);
                        Rect::new(
                            inner.x + (inner.w - w) / 2,
                            inner.y + (inner.h - h) / 2,
                            w,
                            h,
                        )
                    } else {
                        fit
                    };
                    ui::fill_checker(s, fit, (fit.x, fit.y));
                    ui::blit_fit(s, &img, fit, 4);
                    ui::outline(
                        s,
                        Rect::new(fit.x - 1, fit.y - 1, fit.w + 2, fit.h + 2),
                        c.border,
                    );
                } else if r.kind == jam_skin_format::ResourceKind::Font {
                    self.draw_font_sample(s, a.preview, r);
                } else if let Some(t) = m.text_of(r) {
                    let st = ui::style(&self.look, false);
                    for (i, line) in t
                        .lines()
                        .take(((a.preview.h - 20) / ROW_H).max(0) as usize)
                        .enumerate()
                    {
                        let y = a.preview.y + 10 + i as i32 * ROW_H;
                        let line = ui::ellipsize(&self.look, &st, line, a.preview.w - 20);
                        ui::draw_text(
                            s,
                            &self.look,
                            &st,
                            &line,
                            Rect::new(a.preview.x + 10, y, a.preview.w - 20, ROW_H),
                        );
                    }
                } else {
                    ui::draw_colored(
                        s,
                        &self.look,
                        tr("res.no_preview"),
                        Rect::new(a.preview.x + 10, a.preview.y + 10, a.preview.w - 20, 24),
                        c.dim,
                        false,
                    );
                }
            }
        }
    }

    fn draw_font_sample(&self, s: &mut Surface, area: Rect, r: &crate::model::ResEntry) {
        let Some(m) = &self.model else { return };
        let fonts = std::sync::Arc::new(jam_skin_engine::text::FontDb::from_skin(&m.skin));
        let mut look = self.look.clone();
        look.fonts = fonts;
        let Some(fam) = &r.family else {
            ui::draw_colored(
                s,
                &self.look,
                tr("res.no_preview"),
                Rect::new(area.x + 10, area.y + 10, area.w - 20, 24),
                self.palette.dim,
                false,
            );
            return;
        };
        for (i, h) in [-12, -18, -28].into_iter().enumerate() {
            let mut st = ui::style(&look, false);
            st.family = fam.clone();
            st.height = h;
            st.embedded_fonts = true;
            let y = area.y + 10 + [0, 24, 54][i];
            ui::draw_text(
                s,
                &look,
                &st,
                tr("res.font_sample"),
                Rect::new(area.x + 10, y, area.w - 20, 40),
            );
        }
    }

    /// Rechteck des gewählten Elements im Ruhebild.
    pub fn selected_rect(&self) -> Option<Rect> {
        let m = self.model.as_ref()?;
        let e = &m.tree[self.selected?];
        let n = e.node?;
        let form = m.forms[e.form].form.as_ref().ok()?;
        Some(form.nodes()[n].rect)
    }

    fn insp_rows_visible(&self, a: &Areas) -> usize {
        ((a.right.h - 30) / ROW_H).max(1) as usize
    }

    fn draw_right(&self, s: &mut Surface, a: &Areas) {
        let c = &self.palette;
        let look = &self.look;
        ui::fill(s, Rect::new(a.right.x, a.right.y, 1, a.right.h), c.line);
        let cols = insp_cols(a.right);
        let head_y = a.right.y + 4;
        if self.tab == Tab::Tree {
            for (i, key) in ["col.name", "col.type", "col.value", "col.default"]
                .iter()
                .enumerate()
            {
                ui::draw_colored(
                    s,
                    look,
                    tr(key),
                    Rect::new(cols[i].0, head_y, cols[i].1 - 4, ROW_H),
                    c.dim,
                    true,
                );
            }
        }
        ui::fill(
            s,
            Rect::new(a.right.x + 8, head_y + ROW_H + 2, a.right.w - 16, 1),
            c.line,
        );
        let lines = self.inspector_lines();
        let n = self.insp_rows_visible(a);
        let clip = Rect::new(
            a.right.x + 1,
            head_y + ROW_H + 4,
            a.right.w - 2,
            a.right.h - ROW_H - 8,
        );
        for (i, line) in lines.iter().skip(self.insp_scroll).take(n).enumerate() {
            let y = clip.y + i as i32 * ROW_H;
            match line {
                InspLine::Title(t) => {
                    ui::fill(s, Rect::new(a.right.x + 4, y, a.right.w - 8, ROW_H), c.head);
                    let st = ui::style(look, true);
                    let t = ui::ellipsize(look, &st, t, a.right.w - 20);
                    ui::draw_text(
                        s,
                        look,
                        &st,
                        &t,
                        Rect::new(cols[0].0, y, a.right.w - 16, ROW_H),
                    );
                }
                InspLine::Text(k, v) => {
                    ui::draw_colored(
                        s,
                        look,
                        k,
                        Rect::new(cols[0].0, y, cols[0].1 - 4, ROW_H),
                        c.dim,
                        false,
                    );
                    let x = if k.is_empty() {
                        cols[0].0 + 8
                    } else {
                        cols[1].0
                    };
                    let st = ui::style(look, false);
                    let w = a.right.right() - 8 - x;
                    let v = ui::ellipsize(look, &st, v, w);
                    ui::draw_text(s, look, &st, &v, Rect::new(x, y, w, ROW_H));
                }
                InspLine::Prop(r) => {
                    if r.deviates {
                        ui::fill(
                            s,
                            Rect::new(a.right.x + 4, y, a.right.w - 8, ROW_H),
                            c.changed,
                        );
                    }
                    let st = ui::style(look, r.deviates);
                    let indent = i32::from(r.level) * 10;
                    let cell = |s: &mut Surface, i: usize, txt: &str, color: u32, off: i32| {
                        let w = cols[i].1 - 6 - off;
                        let mut st = st.clone();
                        st.color = color;
                        let t = ui::ellipsize(look, &st, txt, w);
                        ui::draw_text(s, look, &st, &t, Rect::new(cols[i].0 + off, y, w, ROW_H));
                    };
                    let shown = if r.level > 0 {
                        r.name.rsplit_once('.').map_or(r.name.as_str(), |(_, b)| b)
                    } else {
                        &r.name
                    };
                    cell(s, 0, shown, c.fg, indent);
                    cell(s, 1, tr(r.kind.key()), c.dim, 0);
                    match &r.value {
                        Some(v) => cell(s, 2, v, c.fg, 0),
                        None => cell(s, 2, tr("value.unset"), c.dim, 0),
                    }
                    let (dtext, dcol) = default_text(&r.default);
                    let dcol = if dcol { c.fg } else { c.dim };
                    cell(s, 3, &dtext, dcol, 0);
                }
            }
        }
        if lines.len() > n {
            // Bildlaufanzeige
            let track = Rect::new(a.right.right() - 5, clip.y, 3, clip.h);
            let th = (track.h as usize * n / lines.len()).max(12) as i32;
            let max = lines.len() - n;
            let ty =
                track.y + ((track.h - th) as usize * self.insp_scroll.min(max) / max.max(1)) as i32;
            ui::fill(s, Rect::new(track.x, ty, track.w, th), c.border);
        }
    }

    fn draw_status(&self, s: &mut Surface, a: &Areas) {
        let c = &self.palette;
        ui::fill(s, a.status, c.head);
        let (txt, col) = if let Some(msg) = &self.message {
            (msg.clone(), c.error)
        } else if let Some(m) = &self.model {
            let elements: usize = m.tree.iter().filter(|e| e.node.is_some()).count();
            let mut t = trf(
                "status.loaded",
                &[
                    ("file", &m.path.display().to_string()),
                    ("forms", &m.forms.len().to_string()),
                    ("elements", &elements.to_string()),
                    ("res", &m.resources.len().to_string()),
                ],
            );
            if !m.warnings.is_empty() {
                t.push_str(" · ");
                t.push_str(&trf(
                    "status.warnings",
                    &[("n", &m.warnings.len().to_string())],
                ));
            }
            (t, c.fg)
        } else {
            (tr("status.empty").to_owned(), c.dim)
        };
        ui::draw_colored(
            s,
            &self.look,
            &txt,
            Rect::new(8, a.status.y, a.status.w - 16, STATUS_H),
            col,
            false,
        );
    }

    /// Fensterbild.
    pub fn draw(&self, size: (u32, u32)) -> Option<Surface> {
        let mut s = Surface::new(size.0.max(1), size.1.max(1))?;
        let a = Areas::of(size);
        let all = s.bounds();
        ui::fill(&mut s, all, self.palette.bg);
        self.draw_head(&mut s, &a);
        self.draw_left(&mut s, &a);
        self.draw_preview(&mut s, &a);
        self.draw_right(&mut s, &a);
        self.draw_status(&mut s, &a);
        ui::outline(&mut s, all, self.palette.border);
        Some(s)
    }

    // ---------- Bedienung ----------

    fn start_chooser(&mut self) {
        if self.chooser.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let title = tr("chooser.title").to_owned();
        std::thread::spawn(move || {
            let _ = tx.send(chooser::choose(ChooseKind::Files, &title));
        });
        self.chooser = Some(rx);
    }

    /// Mausereignis (Fenstergröße aus dem letzten Zeichnen).
    pub fn pointer_event(&mut self, ev: PointerEvent) -> Reaction {
        let a = Areas::of(self.size);
        let redraw = Reaction {
            redraw: true,
            ..Reaction::default()
        };
        match ev {
            PointerEvent::Pressed(x, y, PointerButton::Left) => {
                if a.close.contains(x, y) {
                    return Reaction {
                        close: true,
                        ..Reaction::default()
                    };
                }
                if y < HEAD_H {
                    return Reaction {
                        start_drag: true,
                        ..Reaction::default()
                    };
                }
                if a.open.contains(x, y) {
                    self.start_chooser();
                    return redraw;
                }
                if a.tab_tree.contains(x, y) {
                    self.tab = Tab::Tree;
                    return redraw;
                }
                if a.tab_res.contains(x, y) {
                    self.tab = Tab::Resources;
                    return redraw;
                }
                if a.list.contains(x, y) {
                    let i = ((y - a.list.y - 1) / ROW_H).max(0) as usize;
                    match self.tab {
                        Tab::Tree => {
                            let v = self.visible_tree();
                            if let Some(&k) = v.get(self.tree_scroll + i) {
                                let depth = self.model.as_ref().map_or(0, |m| m.tree[k].depth);
                                let ex = a.list.x + 5 + depth as i32 * INDENT;
                                let has =
                                    self.model.as_ref().is_some_and(|m| m.tree[k].has_children);
                                if has
                                    && (ex..ex + 14).contains(&x)
                                    && self.tree_filter.trim().is_empty()
                                {
                                    self.toggle(k);
                                }
                                self.select_entry(Some(k));
                            }
                        }
                        Tab::Resources => {
                            let v = self.visible_resources();
                            if let Some(&k) = v.get(self.res_scroll + i) {
                                self.res_selected = Some(k);
                            }
                        }
                    }
                    return redraw;
                }
                if a.preview.contains(x, y) && self.tab == Tab::Tree {
                    let (ox, oy) = self.preview_origin();
                    if let Some(fi) = self.current_form() {
                        let node = self
                            .model
                            .as_ref()
                            .and_then(|m| m.node_at(fi, x - ox, y - oy));
                        self.select_node(fi, node);
                        return redraw;
                    }
                }
                Reaction::default()
            }
            PointerEvent::DoubleClicked(x, y) if a.list.contains(x, y) && self.tab == Tab::Tree => {
                if let Some(k) = self.selected {
                    if self.tree_filter.trim().is_empty() {
                        self.toggle(k);
                    }
                }
                redraw
            }
            PointerEvent::Wheel(x, y, d) => {
                let steps = if d > 0.0 { -3isize } else { 3 };
                if a.list.contains(x, y) {
                    let (len, scroll) = match self.tab {
                        Tab::Tree => (self.visible_tree().len(), &mut self.tree_scroll),
                        Tab::Resources => (self.visible_resources().len(), &mut self.res_scroll),
                    };
                    let rows = (a.list.h / ROW_H).max(1) as usize;
                    let max = len.saturating_sub(rows);
                    *scroll = (*scroll as isize + steps).clamp(0, max as isize) as usize;
                    return redraw;
                }
                if a.right.contains(x, y) {
                    let max = self
                        .inspector_lines()
                        .len()
                        .saturating_sub(self.insp_rows_visible(&a));
                    self.insp_scroll =
                        (self.insp_scroll as isize + steps).clamp(0, max as isize) as usize;
                    return redraw;
                }
                if a.preview.contains(x, y) && self.tab == Tab::Tree {
                    let img = self
                        .current_form()
                        .and_then(|f| self.model.as_ref()?.forms[f].preview.as_ref())
                        .map(|p| (p.width() as i32, p.height() as i32));
                    if let Some((w, h)) = img {
                        let px = steps as i32 * 20;
                        let (sx, sy) = &mut self.preview_scroll;
                        if self.mods.shift {
                            *sx = (*sx + px).clamp(0, (w - a.preview.w).max(0));
                        } else {
                            *sy = (*sy + px).clamp(0, (h - a.preview.h).max(0));
                        }
                        return redraw;
                    }
                }
                Reaction::default()
            }
            _ => Reaction::default(),
        }
    }

    /// Taste mit eingegebenem Text.
    pub fn key_event(&mut self, k: Option<Key>, text: Option<&str>) -> Reaction {
        let redraw = Reaction {
            redraw: true,
            ..Reaction::default()
        };
        if self.mods.ctrl {
            return match k {
                Some(Key::Char('o')) => {
                    self.start_chooser();
                    redraw
                }
                Some(Key::Char('q')) | Some(Key::Char('w')) => Reaction {
                    close: true,
                    ..Reaction::default()
                },
                _ => Reaction::default(),
            };
        }
        match k {
            Some(Key::Up) => self.move_selection(-1, None),
            Some(Key::Down) => self.move_selection(1, None),
            Some(Key::PageUp) => self.move_selection(-(self.list_rows() as isize), None),
            Some(Key::PageDown) => self.move_selection(self.list_rows() as isize, None),
            Some(Key::Home) => self.move_selection(0, Some(true)),
            Some(Key::End) => self.move_selection(0, Some(false)),
            Some(Key::Left) if self.tab == Tab::Tree => self.left_right(false),
            Some(Key::Right) if self.tab == Tab::Tree => self.left_right(true),
            Some(Key::Enter) if self.tab == Tab::Tree => {
                if let Some(s) = self.selected {
                    if self.tree_filter.trim().is_empty() {
                        self.toggle(s);
                    }
                }
            }
            Some(Key::Tab) => {
                self.tab = match self.tab {
                    Tab::Tree => Tab::Resources,
                    Tab::Resources => Tab::Tree,
                };
            }
            Some(Key::Backspace) => {
                if self.filter_mut().pop().is_none() {
                    return Reaction::default();
                }
                self.filter_changed();
            }
            Some(Key::Escape) => {
                if self.filter_mut().is_empty() {
                    return Reaction::default();
                }
                self.filter_mut().clear();
                self.filter_changed();
            }
            _ => match text {
                Some(t) => {
                    self.filter_mut().push_str(t);
                    self.filter_changed();
                }
                None => return Reaction::default(),
            },
        }
        redraw
    }

    /// Fenstertitel.
    pub fn title(&self) -> String {
        match &self.model {
            Some(m) => trf(
                "title.file",
                &[(
                    "file",
                    &m.path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                )],
            ),
            None => tr("title").to_owned(),
        }
    }

    /// Zustand als Text (Testzugang `JAM_SKIN_EDITOR_STATE`).
    pub fn state_text(&self) -> String {
        let mut s = String::new();
        if let Some(m) = &self.model {
            s.push_str(&format!("file={}\n", m.path.display()));
        }
        s.push_str(&format!(
            "tab={}\nfilter={}\n",
            if self.tab == Tab::Tree {
                "tree"
            } else {
                "resources"
            },
            match self.tab {
                Tab::Tree => &self.tree_filter,
                Tab::Resources => &self.res_filter,
            }
        ));
        if let (Some(m), Some(k)) = (&self.model, self.selected) {
            let e = &m.tree[k];
            s.push_str(&format!(
                "selected={}/{}/{}\n",
                m.forms[e.form].name, e.name, e.class
            ));
        }
        if let (Some(m), Some(k)) = (&self.model, self.res_selected) {
            s.push_str(&format!("resource={}\n", m.resources[k].name));
        }
        s.push_str(&format!("visible={}\n", self.visible_tree().len()));
        for l in self.inspector_lines() {
            match l {
                InspLine::Title(t) => s.push_str(&format!("title={t}\n")),
                InspLine::Text(k, v) => s.push_str(&format!("text={k}|{v}\n")),
                InspLine::Prop(r) => s.push_str(&format!(
                    "prop={}|{}|{}|{}|{}\n",
                    r.name,
                    tr(r.kind.key()),
                    r.value.as_deref().unwrap_or("-"),
                    default_text(&r.default).0,
                    if r.deviates { "abweichend" } else { "" }
                )),
            }
        }
        s
    }

    fn write_state(&self) {
        if let Some(p) = &self.state_file {
            let tmp = p.with_extension("tmp");
            if std::fs::write(&tmp, self.state_text()).is_ok() {
                let _ = std::fs::rename(&tmp, p);
            }
        }
    }
}

impl Default for Editor {
    fn default() -> Self {
        Self::new()
    }
}

fn section_title(s: &Section) -> String {
    if s.title.starts_with("group.") {
        tr(&s.title).to_owned()
    } else {
        s.title.clone()
    }
}

/// Anzeige der Vorgabe; `true` = Wert aus der Spec (sonst gedämpft).
pub fn default_text(d: &Dflt) -> (String, bool) {
    match d {
        Dflt::Unknown => (tr("default.unknown").to_owned(), false),
        Dflt::Known { text, ocr, .. } => {
            let t = if text.is_empty() {
                tr("default.empty").to_owned()
            } else {
                text.clone()
            };
            if *ocr {
                (format!("{t} {}", tr("default.ocr")), false)
            } else {
                (t, true)
            }
        }
    }
}

/// Art einer Ressource für die Anzeige.
pub fn kind_label(k: jam_skin_format::ResourceKind) -> &'static str {
    use jam_skin_format::ResourceKind as R;
    match k {
        R::Image => tr("kind.image"),
        R::ImageSet => tr("kind.imageset"),
        R::Layout => tr("kind.layout"),
        R::Font => tr("kind.font"),
        R::Bitmap => tr("kind.bitmap"),
        R::Language => tr("kind.language"),
        R::Script => tr("kind.script"),
        R::Unknown(_) | R::Unclassified => tr("kind.other"),
    }
}

impl WindowContent for Editor {
    fn title(&self) -> String {
        Editor::title(self)
    }

    fn initial_size(&self) -> (u32, u32) {
        SIZE
    }

    fn min_size(&self) -> (u32, u32) {
        MIN_SIZE
    }

    fn max_size(&self) -> (Option<u32>, Option<u32>) {
        (None, None)
    }

    fn render(&mut self, size: (u32, u32)) -> Option<Surface> {
        self.size = size;
        let s = self.draw(size);
        self.write_state();
        s
    }

    fn tick_interval(&self) -> Option<Duration> {
        self.chooser.as_ref().map(|_| Duration::from_millis(100))
    }

    fn tick(&mut self) -> bool {
        let Some(rx) = &self.chooser else {
            return false;
        };
        match rx.try_recv() {
            Ok(Choice::Chosen(paths)) => {
                self.chooser = None;
                if let Some(p) = paths.first() {
                    self.open(p);
                }
                true
            }
            Ok(Choice::Cancelled) => {
                self.chooser = None;
                false
            }
            Ok(Choice::Unavailable(msg)) => {
                self.chooser = None;
                self.message = Some(msg);
                true
            }
            Err(TryRecvError::Empty) => false,
            Err(TryRecvError::Disconnected) => {
                self.chooser = None;
                false
            }
        }
    }

    fn pointer(&mut self, event: PointerEvent) -> Reaction {
        self.pointer_event(event)
    }

    fn dropped(&mut self, paths: Vec<PathBuf>) -> Reaction {
        if let Some(p) = paths.first() {
            self.open(p);
        }
        Reaction {
            redraw: true,
            ..Reaction::default()
        }
    }

    fn wants_text(&self) -> bool {
        true
    }

    fn text_key(&mut self, k: Option<Key>, text: Option<&str>) -> Reaction {
        self.key_event(k, text)
    }

    fn key(&mut self, k: Key) -> Reaction {
        self.key_event(Some(k), None)
    }

    fn modifiers(&mut self, m: KeyModifiers) {
        self.mods = m;
    }

    fn edge_hit(&self, key: Option<u64>, x: i32, y: i32) -> Option<EdgeHit> {
        if key.is_some() {
            return None;
        }
        // nur am Rand (4 px), sonst Ereignis an den Inhalt
        let (w, h) = (self.size.0 as i32, self.size.1 as i32);
        if x >= 4 && y >= 4 && x < w - 4 && y < h - 4 {
            return None;
        }
        match dock::edge_hit(self.size, Insets::default(), x, y, (true, true)) {
            Some(EdgeHit::Move) => None,
            e => e,
        }
    }
}

#[cfg(test)]
mod tests;
