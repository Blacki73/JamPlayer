//! Dialoge über dem Fenster: Texteingabe, Klasse wählen, ungespeicherte Änderungen (Z2) sowie
//! Namenskonflikt beim Import, Liste der Änderungen/Fehler, Löschen mit Warnung und
//! „Ungenutzte finden“ (Z3).

use jam_render::window::{Key, PointerEvent, Reaction};
use jam_render::{Rect, Surface};

use super::ops::element_classes;
use super::{kind_label, redraw, AskFor, Editor, Modal, PromptFor, ROW_H};
use crate::i18n::{tr, trf};
use crate::ui;

/// Flächen eines Dialogs.
#[derive(Debug, Clone, Default)]
pub struct ModalRects {
    pub frame: Rect,
    /// Eingabefeld (Texteingabe)
    pub field: Option<Rect>,
    /// sichtbare Listenzeilen (Index, Fläche)
    pub list: Vec<(usize, Rect)>,
    /// Anzahl sichtbarer Listenzeilen
    pub rows: usize,
    pub buttons: Vec<Rect>,
}

/// Beschriftungen der Knöpfe.
fn button_keys(m: &Modal) -> &'static [&'static str] {
    match m {
        Modal::Prompt { .. } => &["dlg.ok", "dlg.cancel"],
        Modal::NewElement { .. } => &["dlg.create", "dlg.cancel"],
        Modal::Confirm { .. } => &["dlg.save", "dlg.discard", "dlg.cancel"],
        Modal::Conflict { .. } => &["dlg.replace", "dlg.rename_new", "dlg.skip"],
        Modal::Report { .. } => &["dlg.ok"],
        Modal::ConfirmDelete { .. } => &["dlg.delete", "dlg.cancel"],
        Modal::Unused { .. } => &["dlg.delete_checked", "dlg.cancel"],
        Modal::Ask {
            purpose: AskFor::SaveWithErrors(..),
            ..
        } => &["dlg.save_old_tree", "dlg.goto_error"],
        Modal::Ask {
            purpose: AskFor::ScriptRename(_),
            ..
        } => &["dlg.change", "dlg.keep"],
    }
}

/// Auswahl unter den Knöpfen (Dialoge mit Knopf-Auswahl per Pfeiltasten).
fn button_sel(m: &Modal) -> Option<usize> {
    match m {
        Modal::Confirm { sel, .. }
        | Modal::Conflict { sel, .. }
        | Modal::ConfirmDelete { sel, .. }
        | Modal::Ask { sel, .. } => Some(*sel),
        _ => None,
    }
}

/// Listenlänge, Bildlauf und gewählte Zeile.
fn list_state(m: &Modal) -> Option<(usize, usize, Option<usize>)> {
    match m {
        Modal::NewElement { sel, scroll } => Some((element_classes().len(), *scroll, Some(*sel))),
        Modal::Report { lines, scroll, .. } => Some((lines.len(), *scroll, None)),
        Modal::ConfirmDelete { lines, .. } | Modal::Ask { lines, .. } => {
            Some((lines.len(), 0, None))
        }
        Modal::Unused { items, sel, scroll } => Some((items.len(), *scroll, Some(*sel))),
        _ => None,
    }
}

impl Editor {
    /// Flächen des Dialogs.
    pub(super) fn modal_rects(&self) -> ModalRects {
        let (w, h) = (self.size.0 as i32, self.size.1 as i32);
        let Some(m) = &self.modal else {
            return ModalRects::default();
        };
        let (bw, bh, top) = match m {
            Modal::NewElement { .. } => (340, 420, 40),
            Modal::Report { .. } | Modal::Unused { .. } => (540, 420, 56),
            Modal::ConfirmDelete { .. } | Modal::Ask { .. } => (540, 300, 56),
            Modal::Conflict { .. } => (480, 170, 0),
            _ => (420, 150, 0),
        };
        let bw = bw.min(w - 20).max(200);
        let bh = bh.min(h - 20).max(120);
        let b = Rect::new((w - bw) / 2, (h - bh) / 2, bw, bh);
        let n = button_keys(m).len();
        let butw = if n == 3 { 130 } else { 140 };
        let buttons = (0..n)
            .map(|i| {
                let x = b.right() - 12 - (n - i) as i32 * (butw + 8) + 8;
                Rect::new(x, b.bottom() - 34, butw, 24)
            })
            .collect();
        let mut r = ModalRects {
            frame: b,
            buttons,
            ..ModalRects::default()
        };
        if matches!(m, Modal::Prompt { .. }) {
            r.field = Some(Rect::new(b.x + 12, b.y + 50, b.w - 24, 24));
        }
        if let Some((len, scroll, _)) = list_state(m) {
            let rows = ((b.h - top - 48) / ROW_H).max(1) as usize;
            r.rows = rows;
            r.list = (scroll..len)
                .take(rows)
                .enumerate()
                .map(|(i, k)| {
                    (
                        k,
                        Rect::new(b.x + 12, b.y + top + i as i32 * ROW_H, b.w - 24, ROW_H),
                    )
                })
                .collect();
        }
        r
    }

    /// Dialog bestätigen (Enter bzw. erster Knopf; bei Knopf-Auswahl der gewählte).
    fn modal_submit(&mut self) -> Reaction {
        let Some(m) = self.modal.take() else {
            return redraw();
        };
        match m {
            Modal::Prompt { purpose, text, .. } => {
                let res = match purpose {
                    PromptFor::Rename(k) => self.rename(k, text.trim()),
                    PromptFor::NewForm => self.new_form(text.trim()),
                    PromptFor::CloneForm(fi) => self.clone_form(fi, text.trim()),
                    PromptFor::ResRename(i) => self.res_rename(i, text.trim()),
                };
                if let Err(e) = res {
                    self.modal = Some(Modal::Prompt {
                        purpose,
                        text,
                        error: Some(e),
                    });
                }
                redraw()
            }
            Modal::NewElement { sel, .. } => {
                if let Some(c) = element_classes().get(sel) {
                    let c = c.clone();
                    self.new_element(&c);
                }
                redraw()
            }
            Modal::Confirm { then, sel } => match sel {
                0 => self.save(Some(then)),
                1 => {
                    // Verwerfen
                    self.history.mark_saved();
                    self.proceed(then)
                }
                _ => redraw(),
            },
            Modal::Conflict {
                item,
                existing,
                sel,
            } => {
                self.conflict_resolved(item, existing, sel);
                redraw()
            }
            Modal::Report { .. } => redraw(),
            Modal::ConfirmDelete { index, sel, .. } => {
                if sel == 0 {
                    self.delete_resources(&[index]);
                }
                redraw()
            }
            Modal::Ask { purpose, sel, .. } => match purpose {
                AskFor::SaveWithErrors(then, script) => {
                    if sel == 0 {
                        self.save_with_errors = true;
                        return self.save(then);
                    }
                    self.open_script_named(&script);
                    self.script_jump_error();
                    redraw()
                }
                AskFor::ScriptRename(step) => {
                    if sel == 0 {
                        let sel = self.sel_key();
                        self.push(*step, sel);
                    }
                    redraw()
                }
            },
            Modal::Unused { items, .. } => {
                let chosen: Vec<usize> = items
                    .iter()
                    .filter(|i| i.checked)
                    .map(|i| i.index)
                    .collect();
                self.delete_resources(&chosen);
                redraw()
            }
        }
    }

    /// Dialog abbrechen (Escape bzw. letzter Knopf). Beim Namenskonflikt wird die Datei
    /// übersprungen und der Import fortgesetzt.
    fn modal_cancel(&mut self) -> Reaction {
        if let Some(Modal::Conflict { item, existing, .. }) = self.modal.take() {
            self.conflict_resolved(item, existing, 2);
        }
        redraw()
    }

    pub(super) fn modal_key(&mut self, k: Option<Key>, text: Option<&str>) -> Reaction {
        if k == Some(Key::Escape) {
            return self.modal_cancel();
        }
        if k == Some(Key::Enter) {
            return self.modal_submit();
        }
        let rows = self.modal_rects().rows.max(1);
        let n_buttons = self.modal.as_ref().map_or(1, |m| button_keys(m).len());
        let n_list = self.modal.as_ref().and_then(list_state).map_or(0, |s| s.0);
        match &mut self.modal {
            Some(Modal::Prompt { text: t, error, .. }) => match (k, text) {
                (Some(Key::Backspace), _) => {
                    t.pop();
                    *error = None;
                }
                (_, Some(s)) => {
                    t.push_str(s);
                    *error = None;
                }
                _ => return Reaction::default(),
            },
            Some(Modal::Confirm { sel, .. })
            | Some(Modal::Conflict { sel, .. })
            | Some(Modal::ConfirmDelete { sel, .. })
            | Some(Modal::Ask { sel, .. }) => match k {
                Some(Key::Left) => *sel = sel.saturating_sub(1),
                Some(Key::Right) | Some(Key::Tab) => *sel = (*sel + 1) % n_buttons,
                _ => return Reaction::default(),
            },
            Some(Modal::Report { lines, scroll, .. }) => {
                let max = lines.len().saturating_sub(rows);
                *scroll = match k {
                    Some(Key::Up) => scroll.saturating_sub(1),
                    Some(Key::Down) => (*scroll + 1).min(max),
                    Some(Key::PageUp) => scroll.saturating_sub(rows),
                    Some(Key::PageDown) => (*scroll + rows).min(max),
                    Some(Key::Home) => 0,
                    Some(Key::End) => max,
                    _ => return Reaction::default(),
                };
            }
            Some(Modal::Unused { items, sel, .. }) if k == Some(Key::Space) => {
                if let Some(it) = items.get_mut(*sel) {
                    if it.reason.is_none() {
                        it.checked = !it.checked;
                    }
                }
            }
            Some(Modal::NewElement { sel, scroll }) | Some(Modal::Unused { sel, scroll, .. }) => {
                let n = n_list.max(1);
                let j = match k {
                    Some(Key::Up) => sel.saturating_sub(1),
                    Some(Key::Down) => (*sel + 1).min(n - 1),
                    Some(Key::PageUp) => sel.saturating_sub(rows),
                    Some(Key::PageDown) => (*sel + rows).min(n - 1),
                    Some(Key::Home) => 0,
                    Some(Key::End) => n - 1,
                    _ => return Reaction::default(),
                };
                *sel = j;
                if j < *scroll {
                    *scroll = j;
                } else if j >= *scroll + rows {
                    *scroll = j + 1 - rows;
                }
            }
            None => return Reaction::default(),
        }
        redraw()
    }

    pub(super) fn modal_pointer(&mut self, ev: PointerEvent) -> Reaction {
        let r = self.modal_rects();
        let (x, y, double) = match ev {
            PointerEvent::Pressed(x, y, _) => (x, y, false),
            PointerEvent::DoubleClicked(x, y) => (x, y, true),
            PointerEvent::Wheel(_, _, d) => {
                let delta: isize = if d > 0.0 { -3 } else { 3 };
                let rows = r.rows;
                match &mut self.modal {
                    Some(Modal::Report { lines, scroll, .. }) => {
                        let max = lines.len().saturating_sub(rows) as isize;
                        *scroll = (*scroll as isize + delta).clamp(0, max) as usize;
                    }
                    Some(Modal::Unused { items, scroll, .. }) => {
                        let max = items.len().saturating_sub(rows) as isize;
                        *scroll = (*scroll as isize + delta).clamp(0, max) as usize;
                    }
                    Some(Modal::NewElement { scroll, .. }) => {
                        let max = element_classes().len().saturating_sub(rows) as isize;
                        *scroll = (*scroll as isize + delta).clamp(0, max) as usize;
                    }
                    _ => return Reaction::default(),
                }
                return redraw();
            }
            _ => return Reaction::default(),
        };
        if !r.frame.contains(x, y) {
            return Reaction::default();
        }
        if let Some(i) = r.buttons.iter().position(|b| b.contains(x, y)) {
            let n = r.buttons.len();
            match &mut self.modal {
                Some(Modal::Confirm { sel, .. })
                | Some(Modal::Conflict { sel, .. })
                | Some(Modal::ConfirmDelete { sel, .. })
                | Some(Modal::Ask { sel, .. }) => {
                    *sel = i;
                    return self.modal_submit();
                }
                _ if i == 0 => return self.modal_submit(),
                _ if i + 1 == n => return self.modal_cancel(),
                _ => return redraw(),
            }
        }
        if let Some((k, _)) = r.list.iter().find(|(_, b)| b.contains(x, y)) {
            match &mut self.modal {
                Some(Modal::NewElement { sel, .. }) => {
                    *sel = *k;
                    if double {
                        return self.modal_submit();
                    }
                }
                Some(Modal::Unused { items, sel, .. }) => {
                    *sel = *k;
                    if let Some(it) = items.get_mut(*k) {
                        if it.reason.is_none() {
                            it.checked = !it.checked;
                        }
                    }
                }
                _ => {}
            }
            return redraw();
        }
        Reaction::default()
    }

    /// Dialog zeichnen.
    pub(super) fn draw_modal(&self, s: &mut Surface) {
        let Some(m) = &self.modal else { return };
        let c = &self.palette;
        let look = &self.look;
        let r = self.modal_rects();
        let b = r.frame;
        ui::fill(s, b, c.bg);
        ui::outline(s, b, c.border);
        let title_r = Rect::new(b.x + 12, b.y + 8, b.w - 24, ROW_H + 4);
        let bold = ui::style(look, true);
        let st = ui::style(look, false);
        let text_lines = |s: &mut Surface, text: &str, y: i32| {
            for (i, line) in jam_ui::wrap(look, &st, text, b.w - 24).iter().enumerate() {
                ui::draw_text(
                    s,
                    look,
                    &st,
                    line,
                    Rect::new(b.x + 12, y + i as i32 * ROW_H, b.w - 24, ROW_H),
                );
            }
        };
        match m {
            Modal::Prompt {
                purpose,
                text,
                error,
            } => {
                let title = match purpose {
                    PromptFor::Rename(_) => tr("dlg.rename"),
                    PromptFor::NewForm => tr("dlg.new_form"),
                    PromptFor::CloneForm(_) => tr("dlg.clone_form"),
                    PromptFor::ResRename(_) => tr("dlg.res_rename"),
                };
                ui::draw_text(s, look, &bold, title, title_r);
                if let Some(f) = r.field {
                    ui::field_box(s, c, f, true);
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
            }
            Modal::NewElement { sel, .. } => {
                ui::draw_text(s, look, &bold, tr("dlg.new_element"), title_r);
                let classes = element_classes();
                for (k, row) in &r.list {
                    if k == sel {
                        ui::fill(s, *row, c.select);
                    }
                    ui::draw_text(
                        s,
                        look,
                        &ui::style(look, k == sel),
                        &classes[*k],
                        Rect::new(row.x + 4, row.y, row.w - 8, row.h),
                    );
                }
            }
            Modal::Confirm { .. } => {
                ui::draw_text(s, look, &bold, tr("dlg.unsaved"), title_r);
                text_lines(s, tr("dlg.unsaved_text"), b.y + 36);
            }
            Modal::Conflict { item, existing, .. } => {
                ui::draw_text(s, look, &bold, tr("dlg.conflict"), title_r);
                let kind = self
                    .model
                    .as_ref()
                    .and_then(|m| m.skin.resources.get(*existing))
                    .map_or("", |r| kind_label(r.kind));
                let new = self
                    .model
                    .as_ref()
                    .map(|m| crate::res::unique_name(&m.skin, item.kind, &item.name, &[]))
                    .unwrap_or_default();
                text_lines(
                    s,
                    &trf(
                        "dlg.conflict_text",
                        &[("name", &item.name), ("kind", kind), ("new", &new)],
                    ),
                    b.y + 36,
                );
            }
            Modal::Report { title, .. } => {
                ui::draw_text(s, look, &bold, title, title_r);
                self.draw_modal_lines(s, &r, m);
            }
            Modal::ConfirmDelete { index, .. } => {
                let name = self
                    .model
                    .as_ref()
                    .and_then(|m| m.skin.resources.get(*index))
                    .map(|r| r.name.clone())
                    .unwrap_or_default();
                ui::draw_text(
                    s,
                    look,
                    &bold,
                    &trf("dlg.delete_used", &[("name", &name)]),
                    title_r,
                );
                ui::draw_colored(
                    s,
                    look,
                    tr("dlg.delete_used_text"),
                    Rect::new(b.x + 12, b.y + 32, b.w - 24, ROW_H),
                    c.dim,
                    false,
                );
                self.draw_modal_lines(s, &r, m);
            }
            Modal::Ask { title, purpose, .. } => {
                ui::draw_text(s, look, &bold, title, title_r);
                let hint = match purpose {
                    AskFor::SaveWithErrors(..) => tr("dlg.script_errors_text"),
                    AskFor::ScriptRename(_) => tr("dlg.script_rename_text"),
                };
                ui::draw_colored(
                    s,
                    look,
                    hint,
                    Rect::new(b.x + 12, b.y + 32, b.w - 24, ROW_H),
                    c.dim,
                    false,
                );
                self.draw_modal_lines(s, &r, m);
            }
            Modal::Unused { items, .. } => {
                let n = items.iter().filter(|i| i.checked).count();
                ui::draw_text(
                    s,
                    look,
                    &bold,
                    &trf("dlg.unused", &[("n", &n.to_string())]),
                    title_r,
                );
                ui::draw_colored(
                    s,
                    look,
                    tr("dlg.unused_text"),
                    Rect::new(b.x + 12, b.y + 32, b.w - 24, ROW_H),
                    c.dim,
                    false,
                );
                self.draw_modal_lines(s, &r, m);
            }
        }
        let sel = button_sel(m);
        for (i, (rect, key)) in r.buttons.iter().zip(button_keys(m)).enumerate() {
            ui::button(s, look, c, *rect, tr(key), sel.map_or(i == 0, |x| x == i));
        }
    }

    /// Listenzeilen der Listen-Dialoge.
    fn draw_modal_lines(&self, s: &mut Surface, r: &ModalRects, m: &Modal) {
        let c = &self.palette;
        let look = &self.look;
        let st = ui::style(look, false);
        for (k, row) in &r.list {
            let inner = Rect::new(row.x + 4, row.y, row.w - 8, row.h);
            match m {
                Modal::Report { lines, .. }
                | Modal::ConfirmDelete { lines, .. }
                | Modal::Ask { lines, .. } => {
                    let t = ui::ellipsize(look, &st, &lines[*k], inner.w);
                    let col = if lines[*k].starts_with("! ") {
                        c.error
                    } else {
                        c.fg
                    };
                    ui::draw_colored(s, look, &t, inner, col, false);
                }
                Modal::Unused { items, sel, .. } => {
                    let it = &items[*k];
                    if k == sel {
                        ui::fill(s, *row, c.select);
                    }
                    let mark = match (&it.reason, it.checked) {
                        (Some(_), _) => "  ?  ",
                        (None, true) => "[x] ",
                        (None, false) => "[ ] ",
                    };
                    let text = match &it.reason {
                        Some(why) => format!("{mark}{} – {why}", it.label),
                        None => format!("{mark}{}", it.label),
                    };
                    let t = ui::ellipsize(look, &st, &text, inner.w);
                    let col = if it.reason.is_some() { c.dim } else { c.fg };
                    ui::draw_colored(s, look, &t, inner, col, false);
                }
                _ => {}
            }
        }
        if let Some((len, scroll, _)) = list_state(m) {
            if len > r.rows {
                let top = r.list.first().map_or(r.frame.y, |(_, b)| b.y);
                let h = r.rows as i32 * ROW_H;
                let th = (h as usize * r.rows / len).max(10) as i32;
                let max = len - r.rows;
                let ty = top + ((h - th) as usize * scroll.min(max) / max.max(1)) as i32;
                ui::fill(s, Rect::new(r.frame.right() - 8, ty, 3, th), c.border);
            }
        }
    }
}
