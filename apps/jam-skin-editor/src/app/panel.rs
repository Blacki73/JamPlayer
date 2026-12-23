//! Editor unter dem Inspektor (Z2): Aufbau je Typ, Zeichnen, Maus und Tasten.

use jam_render::window::{Key, Reaction};
use jam_render::{Rect, Surface};

use super::{redraw, Areas, Editor, Focus, ROW_H};
use crate::editors::{FieldEditor, PALETTE};
use crate::i18n::tr;
use crate::inspect::{EditKind, ResKind};
use crate::ui;

/// Sichtbare Zeilen einer Auswahlliste.
pub const LIST_ROWS: usize = 7;
const FIELD_H: i32 = 22;
const CELL: i32 = 16;

/// Flächen des Editors.
#[derive(Debug, Clone, Default)]
pub struct PanelRects {
    pub title: Rect,
    /// Eingabefelder (Index = Feld)
    pub fields: Vec<Rect>,
    /// Beschriftungen über den Feldern
    pub labels: Vec<(Rect, String)>,
    /// sichtbare Auswahlzeilen (Index in `options`)
    pub options: Vec<(usize, Rect)>,
    /// Farbfeld
    pub swatch: Option<Rect>,
    pub palette: Vec<(u32, Rect)>,
    /// Stilknöpfe der Schrift
    pub styles: Vec<Rect>,
    /// Bildvorschau der gewählten Ressource
    pub preview: Option<Rect>,
    pub error: Rect,
    pub ok: Rect,
    pub reset: Option<Rect>,
    pub cancel: Rect,
}

/// Aufbau des Editors in `p`.
pub fn rects(ed: &FieldEditor, p: Rect) -> PanelRects {
    let x0 = p.x + 10;
    let w = p.w - 20;
    let y0 = p.y + 8;
    let mut r = PanelRects {
        title: Rect::new(x0, y0, w, ROW_H),
        error: Rect::new(x0, p.bottom() - 54, w, ROW_H),
        ok: Rect::new(x0, p.bottom() - 30, 110, 24),
        cancel: Rect::new(p.right() - 10 - 110, p.bottom() - 30, 110, 24),
        swatch: None,
        preview: None,
        reset: None,
        ..PanelRects::default()
    }
    .with_reset(ed.resettable, x0);
    let top = y0 + ROW_H + 6;
    let palette = |r: &mut PanelRects, y: i32| {
        for (i, c) in PALETTE.iter().enumerate() {
            let (col, row) = ((i % 12) as i32, (i / 12) as i32);
            r.palette.push((
                *c,
                Rect::new(x0 + col * (CELL + 3), y + row * (CELL + 3), CELL, CELL),
            ));
        }
    };
    match &ed.kind {
        EditKind::Number | EditKind::Text | EditKind::Name => {
            r.fields.push(Rect::new(x0, top, w, FIELD_H));
        }
        EditKind::Color => {
            r.fields.push(Rect::new(x0, top, 120, FIELD_H));
            r.swatch = Some(Rect::new(x0 + 128, top, 40, FIELD_H));
            palette(&mut r, top + FIELD_H + 8);
        }
        EditKind::List(labels) => {
            let n = labels.len() as i32;
            let fw = ((w - (n - 1) * 8) / n).min(90);
            for (i, l) in labels.iter().enumerate() {
                let x = x0 + i as i32 * (fw + 8);
                r.labels
                    .push((Rect::new(x, top, fw, ROW_H), tr(l).to_owned()));
                r.fields.push(Rect::new(x, top + ROW_H, fw, FIELD_H));
            }
        }
        EditKind::Binding => {
            let fw = (w - 16) / 3;
            for (i, l) in ["lbl.target_pin", "lbl.source", "lbl.source_pin"]
                .iter()
                .enumerate()
            {
                let x = x0 + i as i32 * (fw + 8);
                r.labels
                    .push((Rect::new(x, top, fw, ROW_H), tr(l).to_owned()));
                r.fields.push(Rect::new(x, top + ROW_H, fw, FIELD_H));
            }
            for (i, l) in ["lbl.expression", "lbl.text_format"].iter().enumerate() {
                let y = top + (i as i32 + 1) * (ROW_H + FIELD_H + 4);
                r.labels
                    .push((Rect::new(x0, y, w, ROW_H), tr(l).to_owned()));
                r.fields.push(Rect::new(x0, y + ROW_H, w, FIELD_H));
            }
        }
        EditKind::Font => {
            let nw = w - 90 - 8;
            r.labels
                .push((Rect::new(x0, top, nw, ROW_H), tr("font.name").to_owned()));
            r.fields.push(Rect::new(x0, top + ROW_H, nw, FIELD_H));
            r.labels.push((
                Rect::new(x0 + nw + 8, top, 90, ROW_H),
                tr("font.size").to_owned(),
            ));
            r.fields
                .push(Rect::new(x0 + nw + 8, top + ROW_H, 90, FIELD_H));
            let y2 = top + ROW_H + FIELD_H + 8;
            r.fields.push(Rect::new(x0 + 4 * 30 + 12, y2, 100, FIELD_H));
            r.swatch = Some(Rect::new(x0 + 4 * 30 + 12 + 108, y2, 40, FIELD_H));
            for i in 0..4 {
                r.styles.push(Rect::new(x0 + i * 30, y2, 26, FIELD_H));
            }
            palette(&mut r, y2 + FIELD_H + 8);
        }
        EditKind::Bool | EditKind::Enum(_) | EditKind::Resource(_) => {
            let lw = if ed.res_kind() == Some(ResKind::Image) {
                w - 96
            } else {
                w
            };
            for (i, k) in (ed.scroll..ed.options.len()).take(LIST_ROWS).enumerate() {
                r.options
                    .push((k, Rect::new(x0, top + i as i32 * ROW_H, lw, ROW_H)));
            }
            if ed.res_kind() == Some(ResKind::Image) {
                r.preview = Some(Rect::new(x0 + lw + 8, top, 88, 88));
            }
        }
    }
    r
}

impl PanelRects {
    fn with_reset(mut self, on: bool, x0: i32) -> PanelRects {
        if on {
            self.reset = Some(Rect::new(x0 + 118, self.ok.y, 150, 24));
        }
        self
    }
}

impl Editor {
    /// Editor zeichnen.
    pub(super) fn draw_panel(&self, s: &mut Surface) {
        let Some(ed) = &self.editor else { return };
        let c = &self.palette;
        let look = &self.look;
        let p = Areas::of(self.size).panel();
        ui::fill(s, p, c.bg);
        ui::fill(s, Rect::new(p.x + 4, p.y, p.w - 8, 1), c.line);
        let r = rects(ed, p);
        let focused = self.focus == Focus::Edit;
        ui::draw_text(
            s,
            look,
            &ui::style(look, true),
            &format!("{} · {}", ed.label, tr(kind_key(&ed.kind))),
            r.title,
        );
        for (rect, l) in &r.labels {
            ui::draw_colored(s, look, l, *rect, c.dim, false);
        }
        for (i, f) in r.fields.iter().enumerate() {
            let has = focused && ed.focus == i;
            ui::field_box(s, c, *f, has);
            let inner = Rect::new(f.x + 4, f.y, f.w - 8, f.h);
            let st = ui::style(look, false);
            let t = ed.fields.get(i).map(String::as_str).unwrap_or("");
            ui::draw_text(s, look, &st, t, inner);
            if has {
                let x = inner.x + ui::measure(look, &st, t) + 1;
                ui::fill(
                    s,
                    Rect::new(x.min(inner.right()), f.y + 4, 1, f.h - 8),
                    c.fg,
                );
            }
        }
        if let (Some(sw), Some(col)) = (r.swatch, ed.color()) {
            let all = s.bounds();
            ui::fill_checker(s, sw, (sw.x, sw.y));
            s.fill_rect(sw, jam_render::Pargb::from_argb(col), &all);
            ui::outline(s, sw, c.border);
        }
        for (col, cell) in &r.palette {
            ui::fill(s, *cell, *col);
            ui::outline(s, *cell, c.border);
        }
        for (i, b) in r.styles.iter().enumerate() {
            let label = tr(["font.bold", "font.italic", "font.underline", "font.strike"][i]);
            ui::button(s, look, c, *b, label, ed.style[i]);
            if focused && ed.focus == 3 + i {
                ui::outline(s, Rect::new(b.x - 1, b.y - 1, b.w + 2, b.h + 2), c.select);
            }
        }
        let thumbs = ed.res_kind() == Some(ResKind::Image);
        for (k, row) in &r.options {
            if *k == ed.choice {
                ui::fill(s, *row, c.select);
            }
            let v = &ed.options[*k];
            let mut x = row.x + 4;
            if thumbs && !v.is_empty() {
                if let Some(img) = self.resource_image(v) {
                    let t = Rect::new(row.x + 2, row.y + 1, ROW_H - 2, ROW_H - 2);
                    ui::blit_fit(s, &img, t, 1);
                }
                x += ROW_H;
            }
            let txt = if v.is_empty() {
                tr("res.none")
            } else {
                v.as_str()
            };
            ui::draw_text(
                s,
                look,
                &ui::style(look, *k == ed.choice),
                txt,
                Rect::new(x, row.y, row.right() - x - 4, ROW_H),
            );
        }
        if let Some(pr) = r.preview {
            ui::field_box(s, c, pr, false);
            if let Some(img) = ed
                .options
                .get(ed.choice)
                .and_then(|v| self.resource_image(v))
            {
                let inner = Rect::new(pr.x + 2, pr.y + 2, pr.w - 4, pr.h - 4);
                ui::fill_checker(s, inner, (inner.x, inner.y));
                ui::blit_fit(s, &img, inner, 4);
            }
        }
        if let Some(e) = &ed.error {
            ui::draw_colored(s, look, e, r.error, c.error, false);
        }
        ui::button(s, look, c, r.ok, tr("edit.apply"), false);
        if let Some(b) = r.reset {
            ui::button(s, look, c, b, tr("edit.reset"), false);
        }
        ui::button(s, look, c, r.cancel, tr("edit.cancel"), false);
    }

    /// Bild einer Ressource nach Namen (Vorschau im Verweis-Editor).
    fn resource_image(&self, name: &str) -> Option<Surface> {
        let m = self.model.as_ref()?;
        let r = m
            .resources
            .iter()
            .find(|r| r.name.eq_ignore_ascii_case(name))?;
        m.image_of(r)
    }

    /// Klick in den Editor.
    pub(super) fn panel_pointer(&mut self, x: i32, y: i32) -> Reaction {
        let p = Areas::of(self.size).panel();
        let Some(ed) = &self.editor else {
            return Reaction::default();
        };
        let r = rects(ed, p);
        self.focus = Focus::Edit;
        if r.ok.contains(x, y) {
            self.close_editor(true);
            return redraw();
        }
        if r.cancel.contains(x, y) {
            self.close_editor(false);
            return redraw();
        }
        if r.reset.is_some_and(|b| b.contains(x, y)) {
            self.reset_selected_row();
            return redraw();
        }
        let mut changed = false;
        if let Some(ed) = &mut self.editor {
            if let Some(i) = r.fields.iter().position(|f| f.contains(x, y)) {
                ed.focus = i;
            } else if let Some((k, _)) = r.options.iter().find(|(_, o)| o.contains(x, y)) {
                ed.choice = *k;
                changed = true;
            } else if let Some((col, _)) = r.palette.iter().find(|(_, c)| c.contains(x, y)) {
                ed.set_color(*col);
                changed = true;
            } else if let Some(i) = r.styles.iter().position(|b| b.contains(x, y)) {
                ed.style[i] = !ed.style[i];
                ed.focus = 3 + i;
                changed = true;
            }
        }
        if changed {
            self.editor_changed();
        }
        redraw()
    }

    /// Taste im Editor.
    pub(super) fn panel_key(&mut self, k: Option<Key>, text: Option<&str>) -> Reaction {
        match k {
            Some(Key::Enter) => {
                // Namen erst beim Übernehmen prüfen; ungültig → offen lassen
                if let Some(ed) = &mut self.editor {
                    if ed.validate().is_none() {
                        return redraw();
                    }
                }
                self.close_editor(true);
                return redraw();
            }
            Some(Key::Escape) => {
                self.close_editor(false);
                return redraw();
            }
            _ => {}
        }
        let shift = self.mods.shift;
        let changed = match &mut self.editor {
            Some(ed) => {
                let c = ed.key(k, text, shift);
                // Liste sichtbar halten
                if ed.choice < ed.scroll {
                    ed.scroll = ed.choice;
                } else if ed.choice >= ed.scroll + LIST_ROWS {
                    ed.scroll = ed.choice + 1 - LIST_ROWS;
                }
                c
            }
            None => false,
        };
        if changed {
            self.editor_changed();
        }
        redraw()
    }
}

/// Schlüssel des Typs für die Überschrift.
fn kind_key(k: &EditKind) -> &'static str {
    match k {
        EditKind::Number => "type.number",
        EditKind::Bool => "type.bool",
        EditKind::Enum(_) => "type.enum",
        EditKind::Color => "type.color",
        EditKind::Text => "type.text",
        EditKind::List(_) => "type.list",
        EditKind::Font => "type.font",
        EditKind::Resource(ResKind::Image) => "type.image",
        EditKind::Resource(ResKind::Script) => "type.event",
        EditKind::Name => "type.name",
        EditKind::Binding => "type.bindings",
    }
}
