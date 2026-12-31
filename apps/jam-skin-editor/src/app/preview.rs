//! Bearbeiten in der Vorschau (Z6): Auswahl (Klick, Strg-Klick, Rahmen), Verschieben und
//! Größe ändern mit der Maus (Griffe), Pfeiltasten (1 px, mit Umschalt 10 px),
//! Ausrichtungshilfen (Kanten und Mitten anderer Elemente) und Raster, Ausrichten und
//! Verteilen. Lage und Größe werden über [`crate::arrange::place`] in Eigenschaften
//! zurückgerechnet; ein Ziehen ist ein Schritt.

use jam_render::window::{Key, PointerButton, PointerEvent, Reaction};
use jam_render::{Rect, Surface};

use super::{redraw, Editor, Focus, Tab};
use crate::arrange::{self, Align};
use crate::edit::{ElPath, Step};
use crate::i18n::{tr, trf};
use crate::ui;

/// Benutzte Hilfslinien (x, y).
pub type Guides = (Option<i32>, Option<i32>);

/// Halbe Kantenlänge eines Griffs.
const HANDLE: i32 = 3;
/// Mindestweg, ab dem ein Druck zum Ziehen wird.
const DRAG_MIN: i32 = 3;

/// Art des Ziehens in der Vorschau.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DragKind {
    /// Auswahl verschieben
    Move,
    /// Größe am Griff (0–7, siehe [`arrange::handles`])
    Resize(usize),
    /// Auswahlrahmen
    Band,
}

/// Laufendes Ziehen (Koordinaten des Ruhebilds).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewDrag {
    pub kind: DragKind,
    pub start: (i32, i32),
    pub cur: (i32, i32),
    pub active: bool,
    /// Strg beim Druck (Rahmen ergänzt die Auswahl)
    pub add: bool,
}

/// Ein ausgewähltes Element mit Lage und Lage des Elternobjekts (Formularkoordinaten).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placed {
    pub path: ElPath,
    pub rect: Rect,
    pub parent: Rect,
}

impl Editor {
    /// Pfade der Auswahl im aktuellen Formular: Mehrfachauswahl und der gewählte Eintrag.
    pub(super) fn selected_paths(&self) -> Vec<ElPath> {
        let mut out = self.multi.clone();
        if let Some(p) = self
            .selected
            .and_then(|k| self.model.as_ref()?.tree.get(k)?.path.clone())
        {
            if !out.contains(&p) {
                out.push(p);
            }
        }
        out
    }

    /// Lage eines Elements und seines Elternobjekts (aus der Engine).
    pub(super) fn placed(&self, fi: usize, path: &ElPath) -> Option<Placed> {
        let m = self.model.as_ref()?;
        let e = m
            .tree
            .iter()
            .find(|e| e.form == fi && e.path.as_ref() == Some(path))?;
        let form = m.forms[fi].form.as_ref().ok()?;
        let nodes = form.nodes();
        let n = nodes.get(e.node?)?;
        let parent = n
            .parent
            .and_then(|p| nodes.get(p))
            .map_or(n.rect, |p| p.rect);
        Some(Placed {
            path: path.clone(),
            rect: n.rect,
            parent,
        })
    }

    /// Ausgewählte Elemente mit Lage; ohne Elemente, deren Vorfahre ebenfalls gewählt ist.
    pub(super) fn placed_selection(&self) -> Vec<Placed> {
        let Some(fi) = self.current_form() else {
            return Vec::new();
        };
        let paths = self.selected_paths();
        paths
            .iter()
            .filter(|p| !paths.iter().any(|q| q.len() < p.len() && p.starts_with(q)))
            .filter_map(|p| self.placed(fi, p))
            .collect()
    }

    /// Rechtecke aller sichtbaren übrigen Elemente des Formulars (Ausrichtungshilfen).
    fn guide_rects(&self, skip: &[ElPath]) -> Vec<Rect> {
        let (Some(m), Some(fi)) = (self.model.as_ref(), self.current_form()) else {
            return Vec::new();
        };
        let Ok(form) = m.forms[fi].form.as_ref() else {
            return Vec::new();
        };
        let nodes = form.nodes();
        let mut out = Vec::new();
        for e in m.tree.iter().filter(|e| e.form == fi) {
            if e.path
                .as_ref()
                .is_some_and(|p| skip.iter().any(|s| p.starts_with(s)))
            {
                continue;
            }
            if let Some(n) = e.node.and_then(|k| nodes.get(k)) {
                if n.visible && !n.rect.is_empty() {
                    out.push(n.rect);
                }
            }
        }
        // das Formular selbst (Wurzel)
        if let Some(n) = nodes.first() {
            out.push(n.rect);
        }
        out
    }

    /// Ergebnis des laufenden Ziehens: (Pfad, alt, neu) und Hilfslinien.
    pub(super) fn drag_result(&self) -> (Vec<(Placed, Rect)>, Guides) {
        let Some(d) = &self.pdrag else {
            return (Vec::new(), (None, None));
        };
        if !d.active {
            return (Vec::new(), (None, None));
        }
        let sel = self.placed_selection();
        let skip: Vec<ElPath> = sel.iter().map(|p| p.path.clone()).collect();
        let (xs, ys) = arrange::guides(&self.guide_rects(&skip));
        let delta = (d.cur.0 - d.start.0, d.cur.1 - d.start.1);
        match d.kind {
            DragKind::Move => {
                let Some(hull) = hull(&sel.iter().map(|p| p.rect).collect::<Vec<_>>()) else {
                    return (Vec::new(), (None, None));
                };
                let ((dx, dy), g) = arrange::snap_move(hull, delta, &xs, &ys, self.grid);
                let out = sel
                    .into_iter()
                    .map(|p| {
                        let r = Rect::new(p.rect.x + dx, p.rect.y + dy, p.rect.w, p.rect.h);
                        (p, r)
                    })
                    .collect();
                (out, g)
            }
            DragKind::Resize(h) => {
                let Some(p) = self.primary_placed() else {
                    return (Vec::new(), (None, None));
                };
                let (r, g) = arrange::resize(p.rect, h, delta, &xs, &ys, self.grid);
                (vec![(p, r)], g)
            }
            DragKind::Band => (Vec::new(), (None, None)),
        }
    }

    /// Der gewählte Eintrag mit Lage (Griffe).
    fn primary_placed(&self) -> Option<Placed> {
        let fi = self.current_form()?;
        let p = self
            .selected
            .and_then(|k| self.model.as_ref()?.tree.get(k)?.path.clone())?;
        self.placed(fi, &p)
    }

    /// Neue Lagen übernehmen (ein Schritt); abgelehnte Elemente mit Hinweis.
    pub(super) fn apply_rects(
        &mut self,
        items: &[(Placed, Rect)],
        label: String,
        merge: Option<String>,
    ) {
        let Some((fi, _, mut layout)) = self.selection() else {
            return;
        };
        let mut changed = false;
        let mut refused = None;
        for (p, new) in items {
            let Some(el) = crate::edit::get_mut(&mut layout, &p.path) else {
                continue;
            };
            match arrange::place(el, p.parent, p.rect, *new) {
                Ok(c) => changed |= c,
                Err(k) => refused = Some(k),
            }
        }
        if let Some(k) = refused {
            self.info = Some(tr(k).to_owned());
        }
        if !changed {
            return;
        }
        if let Ok(ch) = self.layout_change(fi, &layout) {
            let sel = self.sel_key();
            let mut step = Step::new(label, vec![ch]);
            if let Some(m) = merge {
                step = step.merging(m);
            }
            let info = self.info.take();
            let multi = std::mem::take(&mut self.multi);
            self.push(step, sel);
            self.multi = multi;
            if info.is_some() {
                self.info = info;
            }
        }
    }

    /// Pfeiltasten: Auswahl um 1 px (Umschalt: 10 px) verschieben; aufeinanderfolgende
    /// Tastendrücke sind ein Schritt.
    pub(super) fn nudge(&mut self, k: Key) {
        let n = if self.mods.shift { 10 } else { 1 };
        let (dx, dy) = match k {
            Key::Left => (-n, 0),
            Key::Right => (n, 0),
            Key::Up => (0, -n),
            Key::Down => (0, n),
            _ => return,
        };
        let items: Vec<(Placed, Rect)> = self
            .placed_selection()
            .into_iter()
            .map(|p| {
                let r = Rect::new(p.rect.x + dx, p.rect.y + dy, p.rect.w, p.rect.h);
                (p, r)
            })
            .collect();
        if items.is_empty() {
            return;
        }
        let key = format!("nudge|{:?}", self.selected_paths());
        self.apply_rects(&items, tr("step.nudge").to_owned(), Some(key));
    }

    /// Ausrichten/Verteilen der Auswahl.
    pub(super) fn align_selection(&mut self, how: Align) {
        let sel = self.placed_selection();
        let need = if matches!(how, Align::DistributeH | Align::DistributeV) {
            3
        } else {
            2
        };
        if sel.len() < need {
            self.info = Some(trf("info.align_need", &[("n", &need.to_string())]));
            return;
        }
        let rects: Vec<Rect> = sel.iter().map(|p| p.rect).collect();
        let new = arrange::align(&rects, how);
        let items: Vec<(Placed, Rect)> = sel.into_iter().zip(new).collect();
        self.history.seal();
        self.apply_rects(&items, tr("step.align").to_owned(), None);
    }

    /// Elemente im Rahmen (Formularkoordinaten) wählen.
    fn band_select(&mut self, band: Rect, add: bool) {
        let (Some(m), Some(fi)) = (self.model.as_ref(), self.current_form()) else {
            return;
        };
        let Ok(form) = m.forms[fi].form.as_ref() else {
            return;
        };
        let nodes = form.nodes();
        let hits: Vec<(usize, ElPath)> = m
            .tree
            .iter()
            .enumerate()
            .filter(|(_, e)| e.form == fi)
            .filter_map(|(k, e)| {
                let n = nodes.get(e.node?)?;
                (n.visible && !n.rect.is_empty() && contains(band, n.rect))
                    .then(|| (k, e.path.clone()))
                    .and_then(|(k, p)| Some((k, p?)))
            })
            .collect();
        if !add {
            self.multi.clear();
        }
        for (_, p) in &hits {
            if !self.multi.contains(p) {
                self.multi.push(p.clone());
            }
        }
        if let Some((k, p)) = hits.last().cloned() {
            self.multi.retain(|q| q != &p);
            let keep = self.multi.clone();
            self.reveal_entry(k);
            self.multi = keep;
        }
    }

    /// Mausereignisse in der Vorschau (Strukturansicht).
    pub(super) fn preview_pointer(&mut self, ev: PointerEvent) -> Reaction {
        // BUG-110: auch skaliert bearbeitbar; Lage in Skin-Pixeln
        let (ox, oy) = self.preview_origin();
        let (sn, sd) = (i64::from(self.window_pct()), i64::from(self.preview_pct()));
        let skin = move |x: i32, y: i32| {
            (
                super::scale_div(x - ox, sn, sd),
                super::scale_div(y - oy, sn, sd),
            )
        };
        let Some(fi) = self.current_form() else {
            return Reaction::default();
        };
        match ev {
            PointerEvent::Pressed(x, y, PointerButton::Left) => {
                self.close_editor(true);
                // Griffe sind nur sichtbar, wenn die Vorschau den Fokus hat
                let handles_shown = self.focus == Focus::Preview;
                self.focus = Focus::Preview;
                self.history.seal();
                let (px, py) = skin(x, y);
                let ctrl = self.mods.ctrl;
                // Griff der Auswahl? (Abstand in der Vorschau gemessen)
                if !ctrl && self.multi.is_empty() && handles_shown {
                    if let Some(p) = self.primary_placed() {
                        let v = self.view_rect(p.rect);
                        if let Some(h) = arrange::handles(v).iter().position(|&(hx, hy)| {
                            (hx - x).abs() <= HANDLE + 1 && (hy - y).abs() <= HANDLE + 1
                        }) {
                            self.pdrag = Some(PreviewDrag {
                                kind: DragKind::Resize(h),
                                start: (px, py),
                                cur: (px, py),
                                active: false,
                                add: false,
                            });
                            return redraw();
                        }
                    }
                }
                let node = self.model.as_ref().and_then(|m| m.node_at(fi, px, py));
                let entry = self.model.as_ref().and_then(|m| m.entry_of(fi, node));
                let path = entry.and_then(|k| self.model.as_ref()?.tree.get(k)?.path.clone());
                match (entry, path) {
                    (Some(k), Some(p)) => {
                        let chosen = self.selected_paths().contains(&p);
                        if ctrl {
                            // Strg-Klick: hinzufügen bzw. entfernen
                            if chosen {
                                self.multi.retain(|q| q != &p);
                                if self.selected == Some(k) {
                                    let next = self.multi.pop();
                                    let keep = self.multi.clone();
                                    if let Some(n) = next.and_then(|n| {
                                        self.model
                                            .as_ref()?
                                            .entry_by_path(&self.form_name(fi), Some(&n))
                                    }) {
                                        self.reveal_entry(n);
                                    }
                                    self.multi = keep;
                                }
                            } else {
                                let prev = self.selected_paths();
                                self.reveal_entry(k);
                                self.multi = prev;
                                self.multi.retain(|q| q != &p);
                            }
                            return redraw();
                        }
                        // ein noch nicht gewähltes Hintergrundobjekt: Klick wählt es, Ziehen
                        // zieht einen Auswahlrahmen (verschoben wird erst nach dem Wählen)
                        let item = p.last().is_some_and(|s| s.item);
                        if !chosen && item {
                            self.multi.clear();
                            self.reveal_entry(k);
                            self.pdrag = Some(PreviewDrag {
                                kind: DragKind::Band,
                                start: (px, py),
                                cur: (px, py),
                                active: false,
                                add: false,
                            });
                            self.focus = Focus::Preview;
                            return redraw();
                        }
                        if !chosen {
                            self.multi.clear();
                            self.reveal_entry(k);
                        } else if self.selected != Some(k) {
                            // anderes gewähltes Element wird das führende
                            let prev = self.selected_paths();
                            self.reveal_entry(k);
                            self.multi = prev.into_iter().filter(|q| q != &p).collect();
                        }
                        self.pdrag = Some(PreviewDrag {
                            kind: DragKind::Move,
                            start: (px, py),
                            cur: (px, py),
                            active: false,
                            add: false,
                        });
                    }
                    _ => {
                        // Formular bzw. freie Fläche: Rahmen
                        if !ctrl {
                            self.multi.clear();
                            self.select_node(fi, None);
                        }
                        self.pdrag = Some(PreviewDrag {
                            kind: DragKind::Band,
                            start: (px, py),
                            cur: (px, py),
                            active: false,
                            add: ctrl,
                        });
                    }
                }
                self.focus = Focus::Preview;
                redraw()
            }
            PointerEvent::Moved(x, y) => {
                let cur = skin(x, y);
                let min = self.to_skin(DRAG_MIN).max(1);
                let Some(d) = &mut self.pdrag else {
                    return Reaction::default();
                };
                d.cur = cur;
                if !d.active && (d.cur.0 - d.start.0).abs().max((d.cur.1 - d.start.1).abs()) >= min
                {
                    d.active = true;
                }
                if d.active {
                    redraw()
                } else {
                    Reaction::default()
                }
            }
            PointerEvent::Released(x, y, PointerButton::Left) => {
                let Some(mut d) = self.pdrag.clone() else {
                    return Reaction::default();
                };
                d.cur = skin(x, y);
                let min = self.to_skin(DRAG_MIN).max(1);
                if !d.active && (d.cur.0 - d.start.0).abs().max((d.cur.1 - d.start.1).abs()) >= min
                {
                    d.active = true;
                }
                self.pdrag = Some(d.clone());
                if d.active {
                    match d.kind {
                        DragKind::Band => {
                            let band = norm(d.start, d.cur);
                            self.band_select(band, d.add);
                        }
                        DragKind::Move | DragKind::Resize(_) => {
                            let (items, _) = self.drag_result();
                            let label = if d.kind == DragKind::Move {
                                tr("step.drag_move")
                            } else {
                                tr("step.drag_size")
                            };
                            self.history.seal();
                            self.apply_rects(&items, label.to_owned(), None);
                        }
                    }
                }
                self.pdrag = None;
                self.focus = Focus::Preview;
                redraw()
            }
            PointerEvent::Cancel | PointerEvent::Left => {
                if self.pdrag.take().is_some() {
                    return redraw();
                }
                Reaction::default()
            }
            _ => Reaction::default(),
        }
    }

    /// Tasten mit Fokus in der Vorschau.
    pub(super) fn preview_key(&mut self, k: Option<Key>) -> Option<Reaction> {
        match k {
            Some(key @ (Key::Left | Key::Right | Key::Up | Key::Down)) => {
                self.nudge(key);
                Some(redraw())
            }
            Some(Key::Escape) => {
                // laufendes Ziehen abbrechen; sonst Mehrfachauswahl aufheben und weiter wie in
                // der Liste
                if self.pdrag.take().is_some_and(|d| d.active) {
                    return Some(redraw());
                }
                self.multi.clear();
                self.focus = Focus::List;
                None
            }
            _ => None,
        }
    }

    /// Auswahlrahmen, Griffe, Vorschau des Ziehens und Hilfslinien.
    pub(super) fn draw_preview_overlay(&self, s: &mut Surface, area: Rect) {
        if self.tab != Tab::Tree {
            return;
        }
        let (ox, oy) = self.preview_origin();
        let c = &self.palette;
        // BUG-110: Skin-Pixel → Vorschau (Zoom)
        let at = |r: Rect| self.view_rect(r);
        let frame = |s: &mut Surface, r: Rect, col: u32| {
            for (k, cc) in [(1, col), (2, 0xFFFF_FFFF)] {
                ui::outline_clipped(
                    s,
                    Rect::new(r.x - k, r.y - k, r.w + 2 * k, r.h + 2 * k),
                    cc,
                    area,
                );
            }
        };
        if let Some(fi) = self.current_form() {
            for p in &self.multi {
                if let Some(pl) = self.placed(fi, p) {
                    frame(s, at(pl.rect), 0xFF20_80E0);
                }
            }
        }
        if let Some(r) = self
            .selected_rect()
            .filter(|_| self.focus == Focus::Preview && self.selected_paths().len() == 1)
        {
            if self.pdrag.as_ref().is_none_or(|d| !d.active) {
                for (hx, hy) in arrange::handles(at(r)) {
                    let h = Rect::new(hx - HANDLE, hy - HANDLE, 2 * HANDLE + 1, 2 * HANDLE + 1);
                    ui::fill(s, h.intersect(&area), 0xFFFF_FFFF);
                    ui::outline_clipped(s, h, c.frame, area);
                }
            }
        }
        let Some(d) = &self.pdrag else { return };
        if !d.active {
            return;
        }
        if d.kind == DragKind::Band {
            ui::outline_clipped(s, at(norm(d.start, d.cur)), 0xFF20_80E0, area);
            return;
        }
        let (items, (gx, gy)) = self.drag_result();
        for (_, r) in &items {
            ui::outline_clipped(s, at(*r), 0xFFE0_8000, area);
        }
        if let Some(x) = gx {
            ui::fill(
                s,
                Rect::new(self.to_view(x) + ox, area.y, 1, area.h).intersect(&area),
                0xFFFF_00FF,
            );
        }
        if let Some(y) = gy {
            ui::fill(
                s,
                Rect::new(area.x, self.to_view(y) + oy, area.w, 1).intersect(&area),
                0xFFFF_00FF,
            );
        }
    }

    /// Zustand für den Testzugang.
    pub(super) fn preview_state(&self) -> String {
        let mut s = String::new();
        if !self.multi.is_empty() {
            let names: Vec<String> = self
                .selected_paths()
                .iter()
                .filter_map(|p| {
                    let fi = self.current_form()?;
                    let m = self.model.as_ref()?;
                    let e = m.element_at(fi, p)?;
                    Some(e.get_attr("name").unwrap_or("").to_owned())
                })
                .collect();
            s.push_str(&format!("multi={}\n", names.join(",")));
        }
        s.push_str(&format!("grid={}\n", self.grid));
        if let Some(r) = self.selected_rect() {
            s.push_str(&format!("rect={},{},{},{}\n", r.x, r.y, r.w, r.h));
        }
        s
    }
}

fn hull(rs: &[Rect]) -> Option<Rect> {
    let l = rs.iter().map(|r| r.x).min()?;
    let t = rs.iter().map(|r| r.y).min()?;
    let r = rs.iter().map(|r| r.right()).max()?;
    let b = rs.iter().map(|r| r.bottom()).max()?;
    Some(Rect::new(l, t, r - l, b - t))
}

fn norm(a: (i32, i32), b: (i32, i32)) -> Rect {
    Rect::new(
        a.0.min(b.0),
        a.1.min(b.1),
        (a.0 - b.0).abs(),
        (a.1 - b.1).abs(),
    )
}

fn contains(outer: Rect, r: Rect) -> bool {
    r.x >= outer.x && r.y >= outer.y && r.right() <= outer.right() && r.bottom() <= outer.bottom()
}
