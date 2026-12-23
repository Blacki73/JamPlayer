//! Zeichnen des Fensters: Kopf mit Menüs, Liste, Vorschau, Inspektor, Editor, Statuszeile,
//! aufgeklapptes Menü und Dialoge.

use jam_render::{Rect, Surface};
use jam_skin_engine::text::HAlign;

use super::ops::{element_classes, shortcut};
use super::{
    default_text, insp_cols, kind_label, Areas, Editor, Focus, InspLine, Modal, PromptFor, Tab,
    HEAD_H, INDENT, ROW_H, STATUS_H, TOOL_H,
};
use crate::edit::Place;
use crate::i18n::{tr, trf};
use crate::ui;

impl Editor {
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
        ui::button(
            s,
            &self.look,
            c,
            a.menu_file,
            tr("menu.file"),
            self.menu == Some(super::Menu::File),
        );
        ui::button(
            s,
            &self.look,
            c,
            a.menu_edit,
            tr("menu.edit"),
            self.menu == Some(super::Menu::Edit),
        );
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
                Rect::new(
                    a.menu_edit.right() + 12,
                    HEAD_H,
                    w - a.menu_edit.right() - 20,
                    TOOL_H,
                ),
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
        let list_focus = self.focus == Focus::List && self.modal.is_none();
        ui::field_box(s, c, a.filter, list_focus);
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
            if list_focus {
                let x = inner.x + ui::measure(look, &st, f) + 1;
                ui::fill(s, Rect::new(x, inner.y + 4, 1, inner.h - 8), c.fg);
            }
        }
        ui::field_box(s, c, a.list, false);
        let Some(m) = &self.model else { return };
        let rows = self.list_rows();
        match self.tab {
            Tab::Tree => {
                let v = self.visible_tree();
                let filt = self.tree_filter.trim();
                let target = self
                    .drag
                    .as_ref()
                    .filter(|d| d.active)
                    .and_then(|d| d.target);
                for (i, &k) in v.iter().skip(self.tree_scroll).take(rows).enumerate() {
                    let e = &m.tree[k];
                    let y = a.list.y + 1 + i as i32 * ROW_H;
                    let row = Rect::new(a.list.x + 1, y, a.list.w - 2, ROW_H);
                    if self.selected == Some(k) {
                        ui::fill(
                            s,
                            row,
                            if list_focus {
                                c.select
                            } else {
                                ui::mix(c.select, c.field, 0.5)
                            },
                        );
                    }
                    let x = row.x + 4 + e.depth as i32 * INDENT;
                    if e.has_children {
                        let open = !filt.is_empty() || self.is_expanded(k);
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
                    let label = if e.is_form() {
                        e.name.clone()
                    } else if e.name.is_empty() {
                        format!("({})", e.class)
                    } else {
                        format!("{} ({})", e.name, e.class)
                    };
                    let hit = !filt.is_empty() && e.matches(filt);
                    let st = ui::style(look, e.is_form() || hit);
                    let tr_ = Rect::new(x + 14, y, row.right() - x - 16, ROW_H);
                    let shown = ui::ellipsize(look, &st, &label, tr_.w);
                    ui::draw_text(s, look, &st, &shown, tr_);
                    // Ziel beim Ziehen
                    if let Some((t, place)) = target.filter(|(t, _)| *t == k) {
                        let _ = t;
                        match place {
                            Place::Into => ui::outline(s, row, c.frame),
                            Place::Before => {
                                ui::fill(s, Rect::new(x, y, row.right() - x, 2), c.frame)
                            }
                            Place::After => ui::fill(
                                s,
                                Rect::new(x, y + ROW_H - 2, row.right() - x, 2),
                                c.frame,
                            ),
                        }
                    }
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
        let msg_rect = Rect::new(a.preview.x + 10, a.preview.y + 10, a.preview.w - 20, 24);
        let Some(m) = &self.model else {
            ui::fill(s, a.preview, c.field);
            let msg = self.message.as_deref().unwrap_or(tr("preview.empty"));
            let col = if self.message.is_some() {
                c.error
            } else {
                c.dim
            };
            ui::draw_colored(s, &self.look, msg, msg_rect, col, false);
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
                        ui::draw_colored(s, &self.look, &err, msg_rect, c.error, false);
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
                    let fit = if img.width() as i32 <= inner.w && img.height() as i32 <= inner.h {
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
                        jam_render::fit_rect(img.width(), img.height(), inner)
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
                    ui::draw_colored(s, &self.look, tr("res.no_preview"), msg_rect, c.dim, false);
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
        let n = self.insp_rows_visible();
        let clip = self.insp_area();
        let sel = self.insp_index(&lines);
        for (i, line) in lines.iter().enumerate().skip(self.insp_scroll).take(n) {
            let y = clip.y + (i - self.insp_scroll) as i32 * ROW_H;
            let full = Rect::new(a.right.x + 4, y, a.right.w - 8, ROW_H);
            match line {
                InspLine::Title(t) => {
                    ui::fill(s, full, c.head);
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
                        ui::fill(s, full, c.changed);
                    }
                    if sel == Some(i) {
                        let col = if self.focus == Focus::List {
                            ui::mix(c.select, c.field, 0.5)
                        } else {
                            c.select
                        };
                        ui::fill(s, full, col);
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
                    let name_col = if r.edit.is_some() { c.fg } else { c.dim };
                    cell(s, 0, shown, name_col, indent);
                    cell(s, 1, tr(r.kind.key()), c.dim, 0);
                    match &r.value {
                        Some(v) => cell(s, 2, v, c.fg, 0),
                        None => cell(s, 2, tr("value.unset"), c.dim, 0),
                    }
                    let (dtext, dcol) = default_text(&r.default);
                    cell(s, 3, &dtext, if dcol { c.fg } else { c.dim }, 0);
                }
            }
        }
        if lines.len() > n {
            let track = Rect::new(a.right.right() - 5, clip.y, 3, clip.h);
            let th = (track.h as usize * n / lines.len()).max(12) as i32;
            let max = lines.len() - n;
            let ty =
                track.y + ((track.h - th) as usize * self.insp_scroll.min(max) / max.max(1)) as i32;
            ui::fill(s, Rect::new(track.x, ty, track.w, th), c.border);
        }
        self.draw_panel(s);
    }

    fn draw_status(&self, s: &mut Surface, a: &Areas) {
        let c = &self.palette;
        ui::fill(s, a.status, c.head);
        let (txt, col) = if let Some(msg) = &self.message {
            (msg.clone(), c.error)
        } else if let Some(i) = &self.info {
            (i.clone(), c.fg)
        } else if let Some(m) = &self.model {
            let elements: usize = m.tree.iter().filter(|e| !e.is_form()).count();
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

    fn draw_menu(&self, s: &mut Surface) {
        let Some(menu) = self.menu else { return };
        let c = &self.palette;
        let (b, items) = self.menu_rects(menu);
        ui::fill(s, b, c.field);
        ui::outline(s, b, c.border);
        for (cmd, r) in items {
            match cmd {
                None => ui::fill(s, Rect::new(r.x + 6, r.y + r.h / 2, r.w - 12, 1), c.line),
                Some(cmd) => {
                    let on = self.enabled(cmd);
                    let col = if on { c.fg } else { c.dim };
                    let st = ui::style(&self.look, false);
                    let sc = shortcut(cmd);
                    let sw = ui::measure(&self.look, &st, sc);
                    let label = ui::ellipsize(&self.look, &st, &self.cmd_label(cmd), r.w - sw - 30);
                    ui::draw_colored(
                        s,
                        &self.look,
                        &label,
                        Rect::new(r.x + 10, r.y, r.w - sw - 24, r.h),
                        col,
                        false,
                    );
                    ui::draw_colored(
                        s,
                        &self.look,
                        sc,
                        Rect::new(r.right() - sw - 10, r.y, sw + 4, r.h),
                        c.dim,
                        false,
                    );
                }
            }
        }
    }

    fn draw_modal(&self, s: &mut Surface) {
        let Some(m) = &self.modal else { return };
        let c = &self.palette;
        let look = &self.look;
        let (b, field, list, buttons) = self.modal_rects();
        ui::fill(s, b, c.bg);
        ui::outline(s, b, c.border);
        let title_r = Rect::new(b.x + 12, b.y + 8, b.w - 24, ROW_H + 4);
        let bold = ui::style(look, true);
        match m {
            Modal::Prompt {
                purpose,
                text,
                error,
            } => {
                let title = match purpose {
                    PromptFor::Rename(_) => tr("dlg.rename"),
                    PromptFor::NewForm => tr("dlg.new_form"),
                };
                ui::draw_text(s, look, &bold, title, title_r);
                if let Some(f) = field {
                    ui::field_box(s, c, f, true);
                    let st = ui::style(look, false);
                    let inner = Rect::new(f.x + 4, f.y, f.w - 8, f.h);
                    ui::draw_text(s, look, &st, text, inner);
                    let x = inner.x + ui::measure(look, &st, text) + 1;
                    ui::fill(s, Rect::new(x, f.y + 4, 1, f.h - 8), c.fg);
                    if let Some(e) = error {
                        ui::draw_colored(
                            s,
                            look,
                            e,
                            Rect::new(f.x, f.bottom() + 4, f.w, ROW_H),
                            c.error,
                            false,
                        );
                    }
                }
                for (i, r) in buttons.iter().enumerate() {
                    ui::button(s, look, c, *r, tr(["dlg.ok", "dlg.cancel"][i]), i == 0);
                }
            }
            Modal::NewElement { sel, .. } => {
                ui::draw_text(s, look, &bold, tr("dlg.new_element"), title_r);
                let classes = element_classes();
                for (k, r) in &list {
                    if k == sel {
                        ui::fill(s, *r, c.select);
                    }
                    ui::draw_text(
                        s,
                        look,
                        &ui::style(look, k == sel),
                        &classes[*k],
                        Rect::new(r.x + 4, r.y, r.w - 8, r.h),
                    );
                }
                for (i, r) in buttons.iter().enumerate() {
                    ui::button(s, look, c, *r, tr(["dlg.create", "dlg.cancel"][i]), i == 0);
                }
            }
            Modal::Confirm { sel, .. } => {
                ui::draw_text(s, look, &bold, tr("dlg.unsaved"), title_r);
                let st = ui::style(look, false);
                for (i, line) in jam_ui::wrap(look, &st, tr("dlg.unsaved_text"), b.w - 24)
                    .iter()
                    .enumerate()
                {
                    ui::draw_text(
                        s,
                        look,
                        &st,
                        line,
                        Rect::new(b.x + 12, b.y + 36 + i as i32 * ROW_H, b.w - 24, ROW_H),
                    );
                }
                for (i, r) in buttons.iter().enumerate() {
                    ui::button(
                        s,
                        look,
                        c,
                        *r,
                        tr(["dlg.save", "dlg.discard", "dlg.cancel"][i]),
                        i == *sel,
                    );
                }
            }
        }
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
        self.draw_menu(&mut s);
        self.draw_modal(&mut s);
        ui::outline(&mut s, all, self.palette.border);
        Some(s)
    }
}
