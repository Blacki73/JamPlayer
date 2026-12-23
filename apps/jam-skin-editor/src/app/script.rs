//! Skript-Editor im Fenster (Z5): mehrzeiliges Feld über Vorschau und rechter Spalte mit
//! Zeilennummern, Syntaxhervorhebung (`source::highlight`), Einrückung mit Tab/Umschalt+Tab,
//! Suchen (Strg+F), laufender Prüfung mit Fehlerstelle (Strg+G springt) und Hinweis, dass
//! Kommentare beim Speichern verloren gehen. Jede Eingabe ist ein Schritt des Verlaufs
//! (fortlaufendes Tippen zusammengefasst); übersetzbarer Text ändert sofort den Syntaxbaum.

use jam_render::window::{Key, PointerButton, PointerEvent, Reaction};
use jam_render::{Rect, Surface};
use jam_skin_format::script::source::{self, SourceError, TokenKind};
use jam_skin_format::ResourceKind;

use super::{redraw, Areas, Cmd, Editor, Focus, Tab, ROW_H};
use crate::i18n::{tr, trf};
use crate::script;
use crate::ui;

/// Höhe der Kopfzeile und der Fußzeile.
const HEAD: i32 = 26;
const FOOT: i32 = 20;
/// Breite der Zeilennummern.
const GUTTER: i32 = 44;
/// Einrückung (Leerzeichen).
pub const INDENT: usize = 2;

/// Zustand des Skript-Editors.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScriptView {
    /// Name der Skriptressource
    pub name: String,
    /// Schreibmarke (Zeile, Spalte in Zeichen; 0-basiert)
    pub cur: (usize, usize),
    /// Anfang der Auswahl
    pub anchor: Option<(usize, usize)>,
    /// erste sichtbare Zeile
    pub scroll: usize,
    /// Suchtext (offen, wenn `Some`)
    pub find: Option<String>,
    /// Eingaben gehen in das Suchfeld
    pub find_focus: bool,
    /// Skript nicht lesbar (Meldung); der Text beginnt dann leer
    pub unreadable: Option<String>,
}

/// Byte-Index der Spalte `col` (Zeichen) in `s`.
fn byte_at(s: &str, col: usize) -> usize {
    s.char_indices().nth(col).map_or(s.len(), |(i, _)| i)
}

fn char_len(s: &str) -> usize {
    s.chars().count()
}

/// Flächen des Skript-Editors.
#[derive(Debug, Clone, Copy)]
pub struct ScriptRects {
    pub all: Rect,
    pub head: Rect,
    /// Fehlermeldung (Klick springt)
    pub status: Rect,
    pub find: Rect,
    pub code: Rect,
    pub foot: Rect,
}

impl Editor {
    pub(super) fn script_rects(&self) -> ScriptRects {
        let a = Areas::of(self.size);
        let all = Rect::new(
            a.preview.x,
            a.preview.y,
            a.right.right() - a.preview.x - 6,
            a.preview.h,
        );
        let head = Rect::new(all.x, all.y, all.w, HEAD);
        let find = Rect::new(all.right() - 230, all.y + 2, 226, HEAD - 4);
        let status = Rect::new(all.x + 200, all.y, (find.x - all.x - 206).max(0), HEAD);
        let code = Rect::new(all.x, all.y + HEAD, all.w, (all.h - HEAD - FOOT).max(ROW_H));
        let foot = Rect::new(all.x, code.bottom(), all.w, FOOT);
        ScriptRects {
            all,
            head,
            status,
            find,
            code,
            foot,
        }
    }

    /// Index der geöffneten Skriptressource.
    pub(super) fn script_idx(&self) -> Option<usize> {
        let v = self.script.as_ref()?;
        let m = self.model.as_ref()?;
        m.skin
            .resources
            .iter()
            .position(|r| r.kind == ResourceKind::Script && r.name.eq_ignore_ascii_case(&v.name))
    }

    /// Ist in der Ressourcenliste ein Skript gewählt?
    pub(super) fn script_possible(&self) -> bool {
        let Some(m) = &self.model else { return false };
        self.tab == Tab::Resources
            && self
                .res_selected
                .and_then(|k| m.resources.get(k))
                .is_some_and(|e| e.kind == ResourceKind::Script)
    }

    /// Gewähltes Skript öffnen.
    pub(super) fn open_script(&mut self) {
        let Some(m) = &self.model else { return };
        let Some(e) = self.res_selected.and_then(|k| m.resources.get(k)) else {
            return;
        };
        if e.kind != ResourceKind::Script {
            return;
        }
        let name = e.name.clone();
        self.open_script_named(&name);
    }

    /// Skript `name` im Editor öffnen (Ressourcenansicht).
    pub(super) fn open_script_named(&mut self, name: &str) {
        self.close_editor(true);
        self.tex = None;
        self.tab = Tab::Resources;
        self.select_res(7, name);
        let unreadable = self.model.as_ref().and_then(|m| {
            let i = m
                .skin
                .resources
                .iter()
                .position(|r| r.name.eq_ignore_ascii_case(name))?;
            script::source_of(&m.skin, &self.history, i).err()
        });
        self.script = Some(ScriptView {
            name: name.to_owned(),
            unreadable,
            ..ScriptView::default()
        });
        self.focus = Focus::Code;
        self.history.seal();
    }

    pub(super) fn close_script(&mut self) {
        if self.script.take().is_some() {
            self.focus = Focus::List;
            self.history.seal();
        }
    }

    /// Angezeigter Quelltext (leer, wenn das Skript nicht lesbar ist).
    pub(super) fn script_text(&self) -> String {
        let (Some(i), Some(m)) = (self.script_idx(), &self.model) else {
            return String::new();
        };
        script::source_of(&m.skin, &self.history, i).unwrap_or_default()
    }

    fn script_lines(&self) -> Vec<String> {
        self.script_text().split('\n').map(str::to_owned).collect()
    }

    /// Schreibmarke und Bildlauf an den Text anpassen (nach Rückgängig usw.).
    pub(super) fn script_clamp(&mut self) {
        let lines = self.script_lines();
        let rows = self.script_rows();
        let Some(v) = &mut self.script else { return };
        let clamp = |p: (usize, usize)| {
            let l = p.0.min(lines.len().saturating_sub(1));
            (l, p.1.min(char_len(&lines[l])))
        };
        let cur = v.cur;
        v.cur = clamp(cur);
        v.anchor = v.anchor.map(&clamp);
        if v.cur.0 < v.scroll {
            v.scroll = v.cur.0;
        } else if v.cur.0 >= v.scroll + rows {
            v.scroll = v.cur.0 + 1 - rows;
        }
    }

    fn script_rows(&self) -> usize {
        (self.script_rects().code.h / ROW_H).max(1) as usize
    }

    /// Erster Fehler des angezeigten Texts.
    pub(super) fn script_error(&self) -> Option<SourceError> {
        self.script.as_ref()?;
        script::check(&self.script_text())
    }

    /// Neuer Text: Schritt (zusammengefasst mit vorigen Eingaben, wenn `merge`).
    fn script_replace(&mut self, lines: &[String], cur: (usize, usize), merge: bool) {
        let (Some(i), Some(m)) = (self.script_idx(), &self.model) else {
            return;
        };
        let name = m.skin.resources[i].name.clone();
        let text = lines.join("\n");
        if !merge {
            self.history.seal();
        }
        if let Some(step) = script::edit_step(
            &m.skin,
            &self.history,
            i,
            &text,
            trf("step.script", &[("name", &name)]),
        ) {
            let sel = self.sel_key();
            self.push(
                step.merging(format!("script|{}", script::text_key(&name))),
                sel,
            );
        }
        if let Some(v) = &mut self.script {
            v.cur = cur;
            v.anchor = None;
            v.unreadable = None;
        }
        self.focus = Focus::Code;
        self.script_clamp();
    }

    /// Auswahl als (Anfang, Ende), sortiert; `None` ohne Auswahl.
    fn script_sel(&self) -> Option<((usize, usize), (usize, usize))> {
        let v = self.script.as_ref()?;
        let a = v.anchor?;
        (a != v.cur).then(|| if a < v.cur { (a, v.cur) } else { (v.cur, a) })
    }

    /// Auswahl löschen; liefert Zeilen und neue Schreibmarke.
    fn delete_sel(&self, lines: &mut Vec<String>) -> Option<(usize, usize)> {
        let (a, b) = self.script_sel()?;
        let head = lines[a.0][..byte_at(&lines[a.0], a.1)].to_owned();
        let tail = lines[b.0][byte_at(&lines[b.0], b.1)..].to_owned();
        lines.splice(a.0..=b.0, [format!("{head}{tail}")]);
        Some(a)
    }

    fn insert_text(&mut self, t: &str) {
        let mut lines = self.script_lines();
        let cur = self
            .delete_sel(&mut lines)
            .unwrap_or(self.script.as_ref().map_or((0, 0), |v| v.cur));
        let line = &lines[cur.0];
        let b = byte_at(line, cur.1);
        let (head, tail) = (line[..b].to_owned(), line[b..].to_owned());
        let t = t.replace('\t', &" ".repeat(INDENT)).replace('\r', "");
        let parts: Vec<&str> = t.split('\n').collect();
        let new_cur = if parts.len() == 1 {
            lines[cur.0] = format!("{head}{t}{tail}");
            (cur.0, cur.1 + char_len(&t))
        } else {
            let last = parts[parts.len() - 1];
            let mut repl = vec![format!("{head}{}", parts[0])];
            repl.extend(parts[1..parts.len() - 1].iter().map(|p| (*p).to_owned()));
            repl.push(format!("{last}{tail}"));
            let n = repl.len();
            lines.splice(cur.0..=cur.0, repl);
            (cur.0 + n - 1, char_len(last))
        };
        self.script_replace(&lines, new_cur, true);
    }

    fn newline(&mut self) {
        let lines = self.script_lines();
        let cur = self.script.as_ref().map_or((0, 0), |v| v.cur);
        // Einrückung der Zeile übernehmen; nach `begin`/`then`/`do`/`of`/`try` eine Stufe mehr
        let line = &lines[cur.0];
        let indent = line.len() - line.trim_start().len();
        let before = line[..byte_at(line, cur.1)].trim_end().to_ascii_lowercase();
        let more = [
            "begin", "then", "do", "of", "try", "finally", "else", "repeat", "var", "const",
        ]
        .iter()
        .any(|w| {
            before.ends_with(w)
                && before[..before.len() - w.len()]
                    .chars()
                    .last()
                    .is_none_or(|c| !c.is_ascii_alphanumeric() && c != '_')
        });
        let n = indent + if more { INDENT } else { 0 };
        self.insert_text(&format!("\n{}", " ".repeat(n)));
    }

    fn backspace(&mut self, forward: bool) {
        let mut lines = self.script_lines();
        if let Some(c) = self.delete_sel(&mut lines) {
            self.script_replace(&lines, c, true);
            return;
        }
        let (l, c) = self.script.as_ref().map_or((0, 0), |v| v.cur);
        let new_cur = if forward {
            if c < char_len(&lines[l]) {
                let b = byte_at(&lines[l], c);
                let e = byte_at(&lines[l], c + 1);
                lines[l].replace_range(b..e, "");
                (l, c)
            } else if l + 1 < lines.len() {
                let next = lines.remove(l + 1);
                lines[l].push_str(&next);
                (l, c)
            } else {
                return;
            }
        } else if c > 0 {
            let b = byte_at(&lines[l], c - 1);
            let e = byte_at(&lines[l], c);
            lines[l].replace_range(b..e, "");
            (l, c - 1)
        } else if l > 0 {
            let line = lines.remove(l);
            let pc = char_len(&lines[l - 1]);
            lines[l - 1].push_str(&line);
            (l - 1, pc)
        } else {
            return;
        };
        self.script_replace(&lines, new_cur, true);
    }

    /// Zeilen der Auswahl (bzw. die Zeile der Schreibmarke) ein- oder ausrücken.
    fn indent(&mut self, out: bool) {
        let mut lines = self.script_lines();
        let Some(v) = self.script.clone() else { return };
        let (a, b) = self.script_sel().unwrap_or((v.cur, v.cur));
        // ohne Auswahl und ohne Umschalt: Leerzeichen bis zur nächsten Stufe einfügen
        if !out && self.script_sel().is_none() {
            let n = INDENT - v.cur.1 % INDENT;
            self.insert_text(&" ".repeat(n));
            return;
        }
        let last = if b.1 == 0 && b.0 > a.0 { b.0 - 1 } else { b.0 };
        let mut shift = vec![0isize; lines.len()];
        for (i, line) in lines.iter_mut().enumerate().take(last + 1).skip(a.0) {
            if out {
                let n = line.len() - line.trim_start_matches(' ').len();
                let k = n.min(INDENT);
                line.replace_range(..k, "");
                shift[i] = -(k as isize);
            } else {
                line.insert_str(0, &" ".repeat(INDENT));
                shift[i] = INDENT as isize;
            }
        }
        let mv = |p: (usize, usize)| (p.0, (p.1 as isize + shift[p.0]).max(0) as usize);
        let (cur, anchor) = (mv(v.cur), v.anchor.map(mv));
        self.script_replace(&lines, cur, false);
        self.history.seal();
        if let Some(sv) = &mut self.script {
            sv.anchor = anchor;
        }
    }

    fn move_cursor(&mut self, k: Key) {
        let lines = self.script_lines();
        let rows = self.script_rows();
        let shift = self.mods.shift;
        let Some(v) = &mut self.script else { return };
        let (mut l, mut c) = v.cur;
        match k {
            Key::Left if c > 0 => c -= 1,
            Key::Left if l > 0 => {
                l -= 1;
                c = char_len(&lines[l]);
            }
            Key::Right if c < char_len(&lines[l]) => c += 1,
            Key::Right if l + 1 < lines.len() => {
                l += 1;
                c = 0;
            }
            Key::Up => l = l.saturating_sub(1),
            Key::Down => l = (l + 1).min(lines.len() - 1),
            Key::PageUp => l = l.saturating_sub(rows),
            Key::PageDown => l = (l + rows).min(lines.len() - 1),
            Key::Home => {
                // erst zum ersten Zeichen, dann zum Zeilenanfang
                let first = lines[l].len() - lines[l].trim_start().len();
                c = if c == first { 0 } else { first };
            }
            Key::End => c = char_len(&lines[l]),
            _ => {}
        }
        c = c.min(char_len(&lines[l]));
        if shift {
            v.anchor.get_or_insert(v.cur);
        } else {
            v.anchor = None;
        }
        v.cur = (l, c);
        self.history.seal();
        self.script_clamp();
    }

    /// Zur Fehlerstelle springen.
    pub(super) fn script_jump_error(&mut self) {
        if let Some(e) = self.script_error() {
            if let Some(v) = &mut self.script {
                v.cur = (
                    e.line.saturating_sub(1) as usize,
                    e.column.saturating_sub(1) as usize,
                );
                v.anchor = None;
                v.find_focus = false;
            }
            self.focus = Focus::Code;
            self.script_clamp();
        }
    }

    /// Nächster Treffer des Suchtexts ab der Schreibmarke (ohne Groß-/Kleinschreibung, mit
    /// Umlauf); der Treffer wird ausgewählt.
    fn script_find_next(&mut self) {
        let lines = self.script_lines();
        let Some(v) = &mut self.script else { return };
        let Some(q) = v.find.clone().filter(|q| !q.is_empty()) else {
            return;
        };
        let ql = q.to_lowercase();
        let n = lines.len();
        let start = v.cur;
        for k in 0..=n {
            let l = (start.0 + k) % n;
            let low = lines[l].to_lowercase();
            let from = if k == 0 { byte_at(&low, start.1) } else { 0 };
            if let Some(p) = low.get(from..).and_then(|s| s.find(&ql)) {
                let c = char_len(&low[..from + p]);
                v.anchor = Some((l, c));
                v.cur = (l, c + char_len(&q));
                self.message = None;
                self.script_clamp();
                return;
            }
        }
        self.message = Some(trf("info.not_found", &[("text", &q)]));
    }

    pub(super) fn script_key(&mut self, k: Option<Key>, text: Option<&str>) -> Reaction {
        self.script_clamp();
        if self.mods.ctrl {
            let c = match k {
                Some(Key::Char(c)) => c.to_ascii_lowercase(),
                _ => return Reaction::default(),
            };
            let cmd = match (c, self.mods.shift) {
                ('f', _) => {
                    if let Some(v) = &mut self.script {
                        v.find.get_or_insert_with(String::new);
                        v.find_focus = true;
                    }
                    return redraw();
                }
                ('g', _) => {
                    self.script_jump_error();
                    return redraw();
                }
                ('s', false) => Cmd::Save,
                ('s', true) => Cmd::SaveAs,
                ('o', _) => Cmd::Open,
                ('q', _) | ('w', _) => Cmd::Quit,
                ('z', false) => Cmd::Undo,
                ('z', true) | ('y', _) => Cmd::Redo,
                ('t', _) => Cmd::EditTexture,
                ('h', _) => Cmd::NewHandler,
                _ => return Reaction::default(),
            };
            let r = self.run(cmd);
            self.script_clamp();
            return r;
        }
        // Suchfeld
        if self.script.as_ref().is_some_and(|v| v.find_focus) {
            let v = self.script.as_mut().expect("Skript");
            match k {
                Some(Key::Escape) => {
                    v.find = None;
                    v.find_focus = false;
                }
                Some(Key::Enter) => self.script_find_next(),
                Some(Key::Tab) => v.find_focus = false,
                Some(Key::Backspace) => {
                    if let Some(f) = &mut v.find {
                        f.pop();
                    }
                }
                _ => match text {
                    Some(t) if !t.chars().any(char::is_control) => {
                        if let Some(f) = &mut v.find {
                            f.push_str(t);
                        }
                    }
                    _ => return Reaction::default(),
                },
            }
            return redraw();
        }
        match k {
            Some(Key::Escape) => {
                let find_open = self.script.as_ref().is_some_and(|v| v.find.is_some());
                if find_open {
                    if let Some(v) = &mut self.script {
                        v.find = None;
                    }
                } else {
                    self.close_script();
                }
            }
            Some(Key::F4) => {
                self.close_script();
                self.tab = Tab::Tree;
            }
            Some(Key::Enter) => self.newline(),
            Some(Key::Backspace) => self.backspace(false),
            Some(Key::Delete) => self.backspace(true),
            Some(Key::Tab) => self.indent(self.mods.shift),
            Some(
                key @ (Key::Left
                | Key::Right
                | Key::Up
                | Key::Down
                | Key::Home
                | Key::End
                | Key::PageUp
                | Key::PageDown),
            ) => self.move_cursor(key),
            Some(Key::Space) => self.insert_text(" "),
            _ => match text {
                Some(t) if !t.is_empty() && !t.chars().any(|c| c.is_control() && c != '\t') => {
                    self.insert_text(t)
                }
                _ => return Reaction::default(),
            },
        }
        redraw()
    }

    /// Spalte (Zeichen) unter `x` in Zeile `line`.
    fn script_col_at(&self, line: &str, x: i32) -> usize {
        let st = ui::style(&self.look, false);
        let r = self.script_rects();
        let x0 = r.code.x + GUTTER + 6;
        let mut best = 0;
        let mut prev = 0;
        for (k, (i, _)) in line.char_indices().chain([(line.len(), ' ')]).enumerate() {
            let w = ui::measure(&self.look, &st, &line[..i]);
            if x0 + w > x {
                // näher am linken oder rechten Rand des Zeichens
                best = if x - (x0 + prev) < x0 + w - x {
                    k.saturating_sub(1)
                } else {
                    k
                };
                return best;
            }
            prev = w;
            best = k;
        }
        best
    }

    pub(super) fn script_pointer(&mut self, ev: PointerEvent) -> Reaction {
        let r = self.script_rects();
        match ev {
            PointerEvent::Pressed(x, y, PointerButton::Left) => {
                self.focus = Focus::Code;
                if r.status.contains(x, y) {
                    self.script_jump_error();
                } else if r.find.contains(x, y) {
                    if let Some(v) = &mut self.script {
                        v.find.get_or_insert_with(String::new);
                        v.find_focus = true;
                    }
                } else if r.code.contains(x, y) {
                    let lines = self.script_lines();
                    let scroll = self.script.as_ref().map_or(0, |v| v.scroll);
                    let l = (scroll + ((y - r.code.y) / ROW_H) as usize).min(lines.len() - 1);
                    let c = self.script_col_at(&lines[l], x);
                    let shift = self.mods.shift;
                    if let Some(v) = &mut self.script {
                        if shift {
                            v.anchor.get_or_insert(v.cur);
                        } else {
                            v.anchor = None;
                        }
                        v.cur = (l, c);
                        v.find_focus = false;
                    }
                    self.history.seal();
                }
                redraw()
            }
            PointerEvent::Wheel(_, _, d) => {
                let n = self.script_lines().len();
                let rows = self.script_rows();
                if let Some(v) = &mut self.script {
                    let max = n.saturating_sub(rows);
                    v.scroll = if d > 0.0 {
                        v.scroll.saturating_sub(3)
                    } else {
                        (v.scroll + 3).min(max)
                    };
                }
                redraw()
            }
            _ => Reaction::default(),
        }
    }

    // ---------- Zeichnen ----------

    pub(super) fn draw_script(&self, s: &mut Surface) {
        let Some(v) = &self.script else { return };
        let c = &self.palette;
        let look = &self.look;
        let r = self.script_rects();
        ui::fill(s, r.all, c.bg);
        ui::outline(s, r.all, c.border);
        let st = ui::style(look, false);
        let bold = ui::style(look, true);
        // Kopfzeile: Name, Prüfung, Suchen
        ui::fill(s, r.head, c.head);
        ui::draw_text(
            s,
            look,
            &bold,
            &trf("script.title", &[("name", &v.name)]),
            Rect::new(r.head.x + 8, r.head.y + 4, 190, ROW_H),
        );
        let text = self.script_text();
        let err = script::check(&text);
        let (msg, col) = match (&v.unreadable, &err) {
            (Some(u), _) if text.is_empty() => (trf("script.unreadable", &[("error", u)]), c.error),
            (_, Some(e)) => (
                trf(
                    "script.error",
                    &[
                        ("line", &e.line.to_string()),
                        ("column", &e.column.to_string()),
                        ("error", &e.message),
                    ],
                ),
                c.error,
            ),
            _ => (tr("script.ok").to_owned(), 0xFF20_8040),
        };
        let msg = ui::ellipsize(look, &st, &msg, r.status.w - 8);
        ui::draw_colored(
            s,
            look,
            &msg,
            Rect::new(r.status.x + 4, r.status.y + 4, r.status.w - 8, ROW_H),
            col,
            false,
        );
        if let Some(q) = &v.find {
            ui::field_box(s, c, r.find, v.find_focus);
            let label = format!("{} {q}", tr("script.find"));
            let inner = Rect::new(r.find.x + 4, r.find.y + 1, r.find.w - 8, r.find.h);
            ui::draw_text(s, look, &st, &label, inner);
            if v.find_focus {
                let x = inner.x + ui::measure(look, &st, &label) + 1;
                ui::fill(s, Rect::new(x, r.find.y + 3, 1, r.find.h - 6), c.fg);
            }
        } else {
            ui::draw_colored(
                s,
                look,
                tr("script.find_hint"),
                Rect::new(r.find.x + 4, r.find.y + 2, r.find.w - 8, ROW_H),
                c.dim,
                false,
            );
        }
        // Code
        let code = r.code;
        ui::fill(s, code, c.field);
        ui::fill(s, Rect::new(code.x, code.y, GUTTER, code.h), c.head);
        let lines: Vec<&str> = text.split('\n').collect();
        let rows = self.script_rows();
        let x0 = code.x + GUTTER + 6;
        let clip = Rect::new(x0 - 2, code.y, code.right() - x0, code.h);
        // Hervorhebung über den ganzen Text, dann je Zeile
        let spans = source::highlight(&text);
        let mut line_start = vec![0usize];
        for (i, ch) in text.char_indices() {
            if ch == '\n' {
                line_start.push(i + 1);
            }
        }
        let color = |k: TokenKind| match k {
            TokenKind::Keyword => 0xFF00_3FA0,
            TokenKind::Str => 0xFFA0_3000,
            TokenKind::Number => 0xFF00_7A6E,
            TokenKind::Comment => 0xFF60_8060,
            TokenKind::Error => c.error,
            TokenKind::Ident | TokenKind::Symbol => c.fg,
        };
        let sel = self.script_sel();
        let mut kst = st.clone();
        for (row, l) in (v.scroll..lines.len()).take(rows).enumerate() {
            let y = code.y + row as i32 * ROW_H;
            let line = lines[l];
            let is_err = err.as_ref().is_some_and(|e| e.line as usize == l + 1);
            let mut nst = st.clone();
            nst.halign = jam_skin_engine::text::HAlign::Right;
            nst.color = if is_err { c.error } else { c.dim };
            ui::draw_text(
                s,
                look,
                &nst,
                &(l + 1).to_string(),
                Rect::new(code.x, y, GUTTER - 6, ROW_H),
            );
            // Auswahl
            if let Some((a, b)) = sel {
                if l >= a.0 && l <= b.0 {
                    let ca = if l == a.0 { a.1 } else { 0 };
                    let cb = if l == b.0 { b.1 } else { char_len(line) + 1 };
                    let xa = ui::measure(look, &st, &line[..byte_at(line, ca)]);
                    let xb = if cb > char_len(line) {
                        ui::measure(look, &st, line) + 6
                    } else {
                        ui::measure(look, &st, &line[..byte_at(line, cb)])
                    };
                    let rr = Rect::new(x0 + xa, y, (xb - xa).max(1), ROW_H).intersect(&clip);
                    ui::fill(s, rr, c.select);
                }
            }
            let ls = line_start[l];
            let le = ls + line.len();
            for sp in spans.iter().filter(|sp| sp.end > ls && sp.start < le) {
                let a = sp.start.max(ls) - ls;
                let b = sp.end.min(le) - ls;
                let x = x0 + ui::measure(look, &st, &line[..a]);
                if x > clip.right() {
                    break;
                }
                kst.color = color(sp.kind);
                let w = clip.right() - x;
                if w > 0 {
                    ui::draw_text(s, look, &kst, &line[a..b], Rect::new(x, y, w, ROW_H));
                }
            }
            // Fehlerstelle unterstreichen
            if let Some(e) = err.as_ref().filter(|_| is_err) {
                let cc = (e.column as usize).saturating_sub(1).min(char_len(line));
                let xa = x0 + ui::measure(look, &st, &line[..byte_at(line, cc)]);
                let rest = &line[byte_at(line, cc)..];
                let tok = rest.split_whitespace().next().unwrap_or("");
                let w = ui::measure(look, &st, tok).max(6);
                ui::fill(
                    s,
                    Rect::new(xa, y + ROW_H - 3, w, 2).intersect(&clip),
                    c.error,
                );
            }
            // Schreibmarke
            if l == v.cur.0 && self.focus == Focus::Code && !v.find_focus {
                let x = x0 + ui::measure(look, &st, &line[..byte_at(line, v.cur.1)]);
                ui::fill(s, Rect::new(x, y + 2, 1, ROW_H - 4).intersect(&clip), c.fg);
            }
        }
        // Fußzeile: Lage, Hinweis auf Kommentare
        ui::fill(s, r.foot, c.head);
        let mut foot = trf(
            "script.pos",
            &[
                ("line", &(v.cur.0 + 1).to_string()),
                ("column", &(v.cur.1 + 1).to_string()),
            ],
        );
        if source::has_comments(&text) {
            foot.push_str("   ");
            foot.push_str(tr("script.comments"));
        }
        ui::draw_colored(
            s,
            look,
            &foot,
            Rect::new(r.foot.x + 8, r.foot.y + 1, r.foot.w - 16, ROW_H),
            c.dim,
            false,
        );
    }

    /// Zustand für den Testzugang.
    pub(super) fn script_state(&self) -> String {
        let Some(v) = &self.script else {
            return String::new();
        };
        let mut s = format!(
            "script={}|{}|{}|{}\n",
            v.name,
            v.cur.0 + 1,
            v.cur.1 + 1,
            if v.find_focus { "find" } else { "code" }
        );
        match self.script_error() {
            Some(e) => s.push_str(&format!(
                "script_error={}:{}: {}\n",
                e.line, e.column, e.message
            )),
            None => s.push_str("script_error=-\n"),
        }
        if let Some(f) = &v.find {
            s.push_str(&format!("script_find={f}\n"));
        }
        if source::has_comments(&self.script_text()) {
            s.push_str("script_comments=true\n");
        }
        s
    }
}
