//! Dialog „Intelligente Playlist“ (W5, JamPlayer-Festlegung, Rückfrage 234): eigenes Fenster
//! im Stil der Einstellungen (Farben und Schrift der Skin-Gruppe `menu` mit Kontrastregel).
//!
//! Zeilen von oben: Name, Vorlage, Verknüpfung (alle/eine der Regeln), bis zu
//! [`MAX_RULES`] Regeln (Feld ‹ ›, Vergleich ‹ ›, Wert, Entfernen „×“), „Regel hinzufügen“,
//! Sortierung (Feld, Richtung), Begrenzung (keine/Anzahl/Minuten, Wert). Unten die Vorschau
//! („N Titel“), „Speichern“ und „Abbrechen“.
//!
//! Auswahlfelder schalten mit ‹ › (Klick ins Feld: nächster Wert, Mausrad); Textfelder werden
//! durch Klick gewählt, Tab springt zum nächsten. Eingabe speichert, Escape bricht ab.

use jam_library::smart::{Field, Limit, Op, Order, Preset, Rule, SmartPlaylist};
use jam_render::window::{Key, KeyModifiers, PointerButton, PointerEvent};
use jam_render::{Pargb, Rect, Surface};
use jam_skin_engine::menu::MenuLook;
use jam_skin_engine::text::{self, HAlign, TextStyle, VAlign};

use crate::i18n::{tr, trf};
use crate::infowin::{blit_fit, field_box, outline, palette, Palette};
use crate::textedit::TextEdit;
use jam_ui::{ui_button, Interact};

/// Schlüssel des Fensters (weitere Fenster).
pub const SMART_KEY: u64 = 10;
/// Größe des Fensters (passt auf 640 × 480).
pub const SMART_SIZE: (u32, u32) = (540, 430);
/// Abstand zum Hauptfenster beim ersten Öffnen.
pub const SMART_OFFSET: (i32, i32) = (80, 40);
/// Höchstzahl der Regeln.
pub const MAX_RULES: usize = 6;

// Maße (Pixel)
const HEAD_H: i32 = 40;
const TOP: i32 = 50;
const ROW_H: i32 = 28;
const FIELD_H: i32 = 22;
const LABEL_X: i32 = 12;
const CTRL_X: i32 = 130;
const ARROW_W: i32 = 22;
const FOOT_H: i32 = 38;
const FOOT_BTN: (i32, i32) = (96, 24);

/// Zeilen (Nummer ab [`TOP`]).
const ROW_NAME: usize = 0;
const ROW_PRESET: usize = 1;
const ROW_MATCH: usize = 2;
const ROW_RULES: usize = 3;
const ROW_ADD: usize = ROW_RULES + MAX_RULES;
const ROW_SORT: usize = ROW_ADD + 1;
const ROW_LIMIT: usize = ROW_SORT + 1;

/// Auswahlfeld.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChoiceId {
    Preset,
    Match,
    RuleField(usize),
    RuleOp(usize),
    Order,
    Direction,
    LimitKind,
}

/// Textfeld.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Name,
    Value(usize),
    Limit,
}

/// Getroffene Stelle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Prev(ChoiceId),
    Next(ChoiceId),
    Text(Focus),
    RemoveRule(usize),
    AddRule,
    Save,
    Cancel,
}

/// Ergebnis einer Bedienung.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    None,
    Redraw,
    /// Definition geändert (Vorschau neu)
    Changed,
    /// Fenster am Kopf verschieben
    Drag,
    /// Abbrechen
    Close,
    /// Speichern (die Definition ist gültig)
    Save,
}

/// Name einer Vorgabe in der aktuellen Sprache.
pub fn preset_name(p: Preset) -> &'static str {
    match p {
        Preset::FiveStars => tr("smart.preset.five_stars"),
        Preset::RecentlyAdded => tr("smart.preset.recent"),
        Preset::NeverPlayed => tr("smart.preset.never"),
        Preset::MostPlayed => tr("smart.preset.most"),
        Preset::Random100 => tr("smart.preset.random"),
    }
}

pub fn field_label(f: Field) -> &'static str {
    match f {
        Field::Artist => tr("smart.field.artist"),
        Field::Album => tr("smart.field.album"),
        Field::Genre => tr("smart.field.genre"),
        Field::Year => tr("smart.field.year"),
        Field::Rating => tr("smart.field.rating"),
        Field::PlayCount => tr("smart.field.plays"),
        Field::LastPlayed => tr("smart.field.last_played"),
        Field::Added => tr("smart.field.added"),
        Field::Duration => tr("smart.field.duration"),
        Field::Format => tr("smart.field.format"),
        Field::Folder => tr("smart.field.folder"),
    }
}

pub fn op_label(o: Op, field: Field) -> &'static str {
    match o {
        Op::Contains => tr("smart.op.contains"),
        Op::Is => tr("smart.op.is"),
        Op::Greater if field.is_time() => tr("smart.op.after"),
        Op::Less if field.is_time() => tr("smart.op.before"),
        Op::Greater => tr("smart.op.greater"),
        Op::Less => tr("smart.op.less"),
        Op::Within => tr("smart.op.within"),
        Op::NotWithin => tr("smart.op.not_within"),
    }
}

pub fn order_label(o: Order) -> &'static str {
    match o {
        Order::Artist => tr("smart.field.artist"),
        Order::Album => tr("smart.field.album"),
        Order::Title => tr("smart.order.title"),
        Order::Year => tr("smart.field.year"),
        Order::Rating => tr("smart.field.rating"),
        Order::PlayCount => tr("smart.field.plays"),
        Order::LastPlayed => tr("smart.field.last_played"),
        Order::Added => tr("smart.field.added"),
        Order::Duration => tr("smart.field.duration"),
        Order::Random => tr("smart.order.random"),
    }
}

fn step_in<T: Copy + PartialEq>(list: &[T], v: T, step: i32) -> T {
    let n = list.len() as i32;
    let k = list.iter().position(|x| *x == v).unwrap_or(0) as i32;
    list[(k + step).rem_euclid(n) as usize]
}

/// Geöffneter Dialog.
pub struct SmartPane {
    pub look: MenuLook,
    pub palette: Palette,
    /// bearbeitete Definition (Kennung 0 = neu)
    pub def: SmartPlaylist,
    /// gewählte Vorlage (0 = eigene)
    pub preset: usize,
    /// Begrenzung: Art (0 keine, 1 Anzahl, 2 Minuten) und Wert als Text
    pub limit_kind: usize,
    pub limit_text: String,
    pub focus: Option<Focus>,
    edit: TextEdit,
    /// Titel in der Vorschau; `None` ohne Bibliothek
    pub preview: Option<usize>,
    /// Meldung in der Fußleiste (Text, Fehler)
    pub message: Option<(String, bool)>,
    /// Lage (Bildschirm), soweit bekannt
    pub pos: Option<(i32, i32)>,
    pub generation: u64,
    /// D0c: Hover/gedrückt der Bedienelemente
    pub ui: Interact,
}

impl SmartPane {
    pub fn open(look: MenuLook, def: SmartPlaylist) -> SmartPane {
        let (palette, look) = palette(&look);
        let (limit_kind, limit_text) = match def.limit {
            Limit::None => (0, String::new()),
            Limit::Count(n) => (1, n.to_string()),
            Limit::Minutes(m) => (2, m.to_string()),
        };
        let edit = TextEdit::new(&def.name, false);
        SmartPane {
            look,
            palette,
            def,
            preset: 0,
            limit_kind,
            limit_text,
            focus: Some(Focus::Name),
            edit,
            preview: None,
            message: None,
            pos: None,
            generation: 0,
            ui: Interact::default(),
        }
    }

    /// Neues Aussehen (Skinwechsel).
    pub fn set_look(&mut self, look: MenuLook) {
        let (p, l) = palette(&look);
        self.palette = p;
        self.look = l;
        self.generation += 1;
    }

    fn style(&self, bold: bool) -> TextStyle {
        let mut s = self.look.font.clone();
        s.bold = bold;
        s.halign = HAlign::Left;
        s.valign = VAlign::Center;
        s
    }

    fn text_of(&self, f: Focus) -> String {
        match f {
            Focus::Name => self.def.name.clone(),
            Focus::Value(k) => self
                .def
                .rules
                .get(k)
                .map(|r| r.value.clone())
                .unwrap_or_default(),
            Focus::Limit => self.limit_text.clone(),
        }
    }

    fn set_text(&mut self, f: Focus, t: String) {
        match f {
            Focus::Name => self.def.name = t,
            Focus::Value(k) => {
                if let Some(r) = self.def.rules.get_mut(k) {
                    r.value = t;
                }
            }
            Focus::Limit => {
                self.limit_text = t;
                self.apply_limit();
            }
        }
    }

    fn apply_limit(&mut self) {
        let n = self
            .limit_text
            .trim()
            .parse::<u32>()
            .ok()
            .filter(|n| *n > 0);
        self.def.limit = match (self.limit_kind, n) {
            (1, Some(n)) => Limit::Count(n),
            (2, Some(n)) => Limit::Minutes(n),
            _ => Limit::None,
        };
    }

    /// Textfeld wählen.
    pub fn set_focus(&mut self, f: Option<Focus>) {
        self.focus = f;
        if let Some(f) = f {
            self.edit = TextEdit::new(&self.text_of(f), false);
        }
    }

    // --- Lage ---

    fn row_y(k: usize) -> i32 {
        TOP + k as i32 * ROW_H
    }

    fn ctrl_rect(k: usize, size: (u32, u32)) -> Rect {
        Rect::new(CTRL_X, Self::row_y(k), size.0 as i32 - CTRL_X - 12, FIELD_H)
    }

    /// Zwei Felder nebeneinander in Zeile `k` (Sortierung, Begrenzung).
    fn pair_rects(k: usize, size: (u32, u32)) -> (Rect, Rect) {
        let r = Self::ctrl_rect(k, size);
        let w = (r.w - 8) / 2;
        (
            Rect::new(r.x, r.y, w, r.h),
            Rect::new(r.x + w + 8, r.y, r.w - w - 8, r.h),
        )
    }

    /// Regel `k`: Feld, Vergleich, Wert, Entfernen.
    fn rule_rects(k: usize, size: (u32, u32)) -> [Rect; 4] {
        let y = Self::row_y(ROW_RULES + k);
        let right = size.0 as i32 - 12;
        let x_del = right - FIELD_H;
        [
            Rect::new(LABEL_X, y, 150, FIELD_H),
            Rect::new(LABEL_X + 156, y, 160, FIELD_H),
            Rect::new(LABEL_X + 322, y, x_del - 6 - (LABEL_X + 322), FIELD_H),
            Rect::new(x_del, y, FIELD_H, FIELD_H),
        ]
    }

    fn add_rect(size: (u32, u32)) -> Rect {
        Rect::new(LABEL_X, Self::row_y(ROW_ADD), 180, FIELD_H).intersect(&Rect::new(
            0,
            0,
            size.0 as i32,
            size.1 as i32,
        ))
    }

    fn foot_buttons(size: (u32, u32)) -> [(Target, Rect); 2] {
        let (w, h) = (size.0 as i32, size.1 as i32);
        let y = h - FOOT_H + (FOOT_H - FOOT_BTN.1) / 2;
        [
            (
                Target::Save,
                Rect::new(w - 2 * FOOT_BTN.0 - 20, y, FOOT_BTN.0, FOOT_BTN.1),
            ),
            (
                Target::Cancel,
                Rect::new(w - FOOT_BTN.0 - 12, y, FOOT_BTN.0, FOOT_BTN.1),
            ),
        ]
    }

    fn choice_target(id: ChoiceId, r: Rect, x: i32) -> Target {
        if x < r.x + ARROW_W {
            Target::Prev(id)
        } else {
            Target::Next(id)
        }
    }

    /// Was liegt bei (`x`, `y`)?
    pub fn hit(&self, x: i32, y: i32, size: (u32, u32)) -> Option<Target> {
        if let Some((t, _)) = Self::foot_buttons(size)
            .into_iter()
            .find(|(_, r)| r.contains(x, y))
        {
            return Some(t);
        }
        let row = |k: usize| Self::ctrl_rect(k, size);
        if row(ROW_NAME).contains(x, y) {
            return Some(Target::Text(Focus::Name));
        }
        for (k, id) in [(ROW_PRESET, ChoiceId::Preset), (ROW_MATCH, ChoiceId::Match)] {
            if row(k).contains(x, y) {
                return Some(Self::choice_target(id, row(k), x));
            }
        }
        for k in 0..self.def.rules.len().min(MAX_RULES) {
            let [f, o, v, d] = Self::rule_rects(k, size);
            if f.contains(x, y) {
                return Some(Self::choice_target(ChoiceId::RuleField(k), f, x));
            }
            if o.contains(x, y) {
                return Some(Self::choice_target(ChoiceId::RuleOp(k), o, x));
            }
            if v.contains(x, y) {
                return Some(Target::Text(Focus::Value(k)));
            }
            if d.contains(x, y) {
                return Some(Target::RemoveRule(k));
            }
        }
        if self.def.rules.len() < MAX_RULES && Self::add_rect(size).contains(x, y) {
            return Some(Target::AddRule);
        }
        let (a, b) = Self::pair_rects(ROW_SORT, size);
        if a.contains(x, y) {
            return Some(Self::choice_target(ChoiceId::Order, a, x));
        }
        if b.contains(x, y) && self.def.order != Order::Random {
            return Some(Self::choice_target(ChoiceId::Direction, b, x));
        }
        let (a, b) = Self::pair_rects(ROW_LIMIT, size);
        if a.contains(x, y) {
            return Some(Self::choice_target(ChoiceId::LimitKind, a, x));
        }
        if b.contains(x, y) && self.limit_kind != 0 {
            return Some(Target::Text(Focus::Limit));
        }
        None
    }

    /// Vorlage `k` (1 … 5) übernehmen; Kennung und Ausblendungen bleiben, der Name wird
    /// ersetzt, wenn er leer ist oder der Name einer Vorlage.
    fn apply_preset(&mut self, k: usize) {
        self.preset = k;
        let Some(p) = k.checked_sub(1).and_then(|i| Preset::ALL.get(i)) else {
            return;
        };
        let is_preset_name = self.def.name.trim().is_empty()
            || Preset::ALL.iter().any(|q| preset_name(*q) == self.def.name);
        let name = if is_preset_name {
            preset_name(*p).to_owned()
        } else {
            self.def.name.clone()
        };
        let mut d = p.build(&name, self.def.seed);
        d.id = self.def.id;
        d.hidden = std::mem::take(&mut self.def.hidden);
        self.def = d;
        let (kind, text) = match self.def.limit {
            Limit::None => (0, String::new()),
            Limit::Count(n) => (1, n.to_string()),
            Limit::Minutes(m) => (2, m.to_string()),
        };
        self.limit_kind = kind;
        self.limit_text = text;
        if let Some(f) = self.focus {
            self.edit = TextEdit::new(&self.text_of(f), false);
        }
    }

    fn step(&mut self, id: ChoiceId, step: i32) -> Action {
        match id {
            ChoiceId::Preset => {
                let n = Preset::ALL.len() as i32 + 1;
                let k = (self.preset as i32 + step).rem_euclid(n) as usize;
                self.apply_preset(k);
                if k == 0 {
                    return Action::Redraw;
                }
            }
            ChoiceId::Match => self.def.match_all = !self.def.match_all,
            ChoiceId::RuleField(k) => {
                let Some(r) = self.def.rules.get_mut(k) else {
                    return Action::None;
                };
                r.field = step_in(&Field::ALL, r.field, step);
                if !r.field.ops().contains(&r.op) {
                    r.op = r.field.ops()[0];
                }
            }
            ChoiceId::RuleOp(k) => {
                let Some(r) = self.def.rules.get_mut(k) else {
                    return Action::None;
                };
                r.op = step_in(r.field.ops(), r.op, step);
            }
            ChoiceId::Order => self.def.order = step_in(&Order::ALL, self.def.order, step),
            ChoiceId::Direction => self.def.descending = !self.def.descending,
            ChoiceId::LimitKind => {
                self.limit_kind = (self.limit_kind as i32 + step).rem_euclid(3) as usize;
                if self.limit_kind != 0 && self.limit_text.trim().is_empty() {
                    self.limit_text = if self.limit_kind == 1 { "25" } else { "60" }.to_owned();
                }
                if self.limit_kind == 0 && self.focus == Some(Focus::Limit) {
                    self.focus = None;
                }
                self.apply_limit();
            }
        }
        if !matches!(id, ChoiceId::Preset) {
            self.preset = 0;
        }
        Action::Changed
    }

    /// Auswirkung eines Ziels.
    pub fn activate(&mut self, t: Target) -> Action {
        self.generation += 1;
        self.message = None;
        match t {
            Target::Prev(id) => self.step(id, -1),
            Target::Next(id) => self.step(id, 1),
            Target::Text(f) => {
                self.set_focus(Some(f));
                Action::Redraw
            }
            Target::RemoveRule(k) => {
                if k < self.def.rules.len() {
                    self.def.rules.remove(k);
                }
                self.preset = 0;
                self.set_focus(match self.focus {
                    Some(Focus::Value(_)) => None,
                    f => f,
                });
                Action::Changed
            }
            Target::AddRule => {
                if self.def.rules.len() < MAX_RULES {
                    self.def
                        .rules
                        .push(Rule::new(Field::Artist, Op::Contains, ""));
                    self.preset = 0;
                    self.set_focus(Some(Focus::Value(self.def.rules.len() - 1)));
                }
                Action::Changed
            }
            Target::Save => self.validate(),
            Target::Cancel => Action::Close,
        }
    }

    /// Speichern, wenn gültig; sonst Meldung.
    fn validate(&mut self) -> Action {
        if self.def.name.trim().is_empty() {
            self.message = Some((tr("smart.err.name").to_owned(), true));
            self.set_focus(Some(Focus::Name));
            return Action::Redraw;
        }
        if self.limit_kind != 0 && self.def.limit == Limit::None {
            self.message = Some((tr("smart.err.limit").to_owned(), true));
            self.set_focus(Some(Focus::Limit));
            return Action::Redraw;
        }
        self.def.name = self.def.name.trim().to_owned();
        Action::Save
    }

    /// Mausereignis (Koordinaten im Fenster).
    /// Mausereignis (Koordinaten im Fenster); D0c: Hover und Drücken der Bedienelemente
    /// werden nachgeführt und neu gezeichnet, wenn sie sich ändern.
    pub fn pointer(&mut self, ev: PointerEvent, size: (u32, u32)) -> Action {
        let changed = self.ui.pointer(&ev);
        let a = self.pointer_inner(ev, size);
        if changed {
            self.generation += 1;
            if matches!(a, Action::None) {
                return Action::Redraw;
            }
        }
        a
    }

    fn pointer_inner(&mut self, ev: PointerEvent, size: (u32, u32)) -> Action {
        match ev {
            PointerEvent::Pressed(x, y, PointerButton::Left) => match self.hit(x, y, size) {
                Some(t) => self.activate(t),
                None if y < HEAD_H => Action::Drag,
                None => Action::None,
            },
            PointerEvent::Wheel(x, y, d) => match self.hit(x, y, size) {
                Some(Target::Prev(id) | Target::Next(id)) => {
                    self.generation += 1;
                    self.step(id, if d > 0.0 { -1 } else { 1 })
                }
                _ => Action::None,
            },
            _ => Action::None,
        }
    }

    /// Reihenfolge der Textfelder für Tab.
    fn focus_order(&self) -> Vec<Focus> {
        let mut v = vec![Focus::Name];
        v.extend((0..self.def.rules.len().min(MAX_RULES)).map(Focus::Value));
        if self.limit_kind != 0 {
            v.push(Focus::Limit);
        }
        v
    }

    /// Taste bzw. Texteingabe im Dialog.
    pub fn key(&mut self, k: Option<Key>, text: Option<&str>, m: KeyModifiers) -> Action {
        self.generation += 1;
        match k {
            Some(Key::Escape) => return Action::Close,
            Some(Key::Enter) => return self.validate(),
            Some(Key::Tab) => {
                let order = self.focus_order();
                let k0 = self.focus.and_then(|f| order.iter().position(|x| *x == f));
                let n = order.len();
                let k1 = match (k0, m.shift) {
                    (Some(i), false) => (i + 1) % n,
                    (Some(i), true) => (i + n - 1) % n,
                    (None, _) => 0,
                };
                self.set_focus(Some(order[k1]));
                return Action::Redraw;
            }
            _ => {}
        }
        let Some(f) = self.focus else {
            return Action::None;
        };
        let before = self.edit.text.clone();
        let e = &mut self.edit;
        // Zeichentasten meldet das Fenster mit Taste und Text: Text zuerst (X2, BUGS.md)
        match (text, k) {
            (Some(t), _) if !m.ctrl && !m.alt && !t.chars().any(char::is_control) => e.insert(t),
            (_, Some(Key::Backspace)) => e.backspace(),
            (_, Some(Key::Delete)) => e.delete(),
            (_, Some(Key::Left)) => e.left(m.shift),
            (_, Some(Key::Right)) => e.right(m.shift),
            (_, Some(Key::Home)) => e.home(m.shift),
            (_, Some(Key::End)) => e.end(m.shift),
            _ => return Action::None,
        }
        if self.edit.text == before {
            return Action::Redraw;
        }
        let t = self.edit.text.clone();
        self.set_text(f, t);
        if f != Focus::Name {
            self.preset = 0;
        }
        Action::Changed
    }

    // --- Zeichnen ---

    fn draw_text(&self, s: &mut Surface, st: &TextStyle, txt: &str, rect: Rect) {
        if txt.is_empty() || rect.w <= 0 {
            return;
        }
        let clip = rect.intersect(&s.bounds());
        if let Some(l) = text::layout_text_in(&self.look.fonts, st, txt, rect, clip, s.bounds()) {
            text::draw_mask(s, &l.mask, l.color, &clip);
        }
    }

    fn measure(&self, txt: &str) -> i32 {
        if txt.is_empty() {
            return 0;
        }
        // BUG-034: gezeichnete Breite (wie BUG-024), nicht das Textmaß M
        text::drawn_width(&self.look.fonts, &self.style(false), txt).unwrap_or(0)
    }

    fn render_choice(&self, s: &mut Surface, r: Rect, value: &str, enabled: bool) {
        let c = &self.palette;
        let mut st = self.style(false);
        if !enabled {
            st.color = c.dim;
        }
        field_box(s, r, c.field, c.border);
        if enabled {
            for (x, glyph) in [(r.x, "‹"), (r.right() - ARROW_W, "›")] {
                let b = Rect::new(x, r.y, ARROW_W, r.h);
                ui_button(s, c, &self.ui, b, c.head, enabled);
                let mut g = st.clone();
                g.halign = HAlign::Center;
                g.bold = true;
                self.draw_text(s, &g, glyph, b);
            }
        }
        st.halign = HAlign::Center;
        self.draw_text(
            s,
            &st,
            value,
            Rect::new(r.x + ARROW_W + 2, r.y, r.w - 2 * ARROW_W - 4, r.h),
        );
    }

    fn render_input(&self, s: &mut Surface, r: Rect, f: Focus, enabled: bool) {
        let c = &self.palette;
        let focused = self.focus == Some(f) && enabled;
        jam_ui::input_box(s, c, &self.ui, r, enabled, focused);
        let inner = Rect::new(r.x + 4, r.y + 1, r.w - 8, r.h - 2);
        let mut st = self.style(false);
        if !enabled {
            st.color = c.dim;
        }
        let (txt, caret) = if focused {
            (
                self.edit.text.clone(),
                self.measure(&self.edit.text[..self.edit.cursor]),
            )
        } else {
            (self.text_of(f), 0)
        };
        let scroll = (caret - inner.w + 2).max(0);
        let sel = self.edit.selection().filter(|_| focused).map(|(a, b)| {
            let (xa, xb) = (
                self.measure(&self.edit.text[..a]),
                self.measure(&self.edit.text[..b]),
            );
            Rect::new(inner.x + xa - scroll, inner.y + 1, xb - xa, inner.h - 2)
        });
        let clip = inner.intersect(&s.bounds());
        let tr = Rect::new(inner.x - scroll, inner.y, inner.w + scroll + 2000, inner.h);
        if !txt.is_empty() {
            if let Some(l) = text::layout_text_in(&self.look.fonts, &st, &txt, tr, clip, s.bounds())
            {
                jam_ui::draw_edit_text(s, &l, sel, clip);
            }
        }
        if focused {
            s.fill_rect(
                Rect::new(inner.x + caret - scroll, inner.y + 2, 1, inner.h - 4),
                Pargb::from_argb(c.fg),
                &inner,
            );
        }
    }

    fn label(&self, s: &mut Surface, k: usize, txt: &str) {
        self.draw_text(
            s,
            &self.style(false),
            txt,
            Rect::new(LABEL_X, Self::row_y(k), CTRL_X - LABEL_X - 8, FIELD_H),
        );
    }

    /// Bild des Dialogs.
    pub fn render(&self, size: (u32, u32)) -> Option<Surface> {
        self.ui.begin();
        let mut s = Surface::for_ui(size.0, size.1)?;
        let c = &self.palette;
        let all = s.bounds();
        let (w, h) = (size.0 as i32, size.1 as i32);
        s.fill_rect(all, Pargb::from_argb(c.bg), &all);
        outline(&mut s, all, c.border);
        s.fill_rect(
            Rect::new(1, 1, w - 2, HEAD_H - 1),
            Pargb::from_argb(c.head),
            &all,
        );
        if let Some(img) = jam_render::icon::images()
            .into_iter()
            .find(|i| i.size == 32)
        {
            if let Some(icon) = Surface::from_rgba(img.size, img.size, &img.rgba) {
                blit_fit(&mut s, &icon, Rect::new(6, 4, 32, 32));
            }
        }
        let title = if self.def.id == 0 {
            tr("smart.title.new")
        } else {
            tr("smart.title.edit")
        };
        self.draw_text(
            &mut s,
            &self.style(true),
            title,
            Rect::new(46, 0, w - 60, HEAD_H),
        );
        // Name, Vorlage, Verknüpfung
        self.label(&mut s, ROW_NAME, tr("smart.name"));
        self.render_input(&mut s, Self::ctrl_rect(ROW_NAME, size), Focus::Name, true);
        self.label(&mut s, ROW_PRESET, tr("smart.preset"));
        let preset = match self.preset.checked_sub(1).and_then(|i| Preset::ALL.get(i)) {
            Some(p) => preset_name(*p),
            None => tr("smart.preset.custom"),
        };
        self.render_choice(&mut s, Self::ctrl_rect(ROW_PRESET, size), preset, true);
        self.label(&mut s, ROW_MATCH, tr("smart.match"));
        let m = if self.def.match_all {
            tr("smart.match.all")
        } else {
            tr("smart.match.any")
        };
        self.render_choice(&mut s, Self::ctrl_rect(ROW_MATCH, size), m, true);
        // Regeln
        if self.def.rules.is_empty() {
            let mut st = self.style(false);
            st.color = c.dim;
            self.draw_text(
                &mut s,
                &st,
                tr("smart.rules.none"),
                Rect::new(LABEL_X, Self::row_y(ROW_RULES), w - 24, FIELD_H),
            );
        }
        for (k, r) in self.def.rules.iter().take(MAX_RULES).enumerate() {
            let [fr, or, vr, dr] = Self::rule_rects(k, size);
            self.render_choice(&mut s, fr, field_label(r.field), true);
            self.render_choice(&mut s, or, op_label(r.op, r.field), true);
            self.render_input(&mut s, vr, Focus::Value(k), true);
            ui_button(&mut s, c, &self.ui, dr, c.head, true);
            let mut g = self.style(true);
            g.halign = HAlign::Center;
            self.draw_text(&mut s, &g, "×", dr);
        }
        let full = self.def.rules.len() >= MAX_RULES;
        let ar = Self::add_rect(size);
        ui_button(&mut s, c, &self.ui, ar, c.field, !full);
        let mut st = self.style(false);
        st.halign = HAlign::Center;
        if full {
            st.color = c.dim;
        }
        self.draw_text(&mut s, &st, tr("smart.rules.add"), ar);
        // Sortierung, Begrenzung
        self.label(&mut s, ROW_SORT, tr("smart.sort"));
        let (a, b) = Self::pair_rects(ROW_SORT, size);
        self.render_choice(&mut s, a, order_label(self.def.order), true);
        let dir = if self.def.descending {
            tr("smart.sort.desc")
        } else {
            tr("smart.sort.asc")
        };
        self.render_choice(&mut s, b, dir, self.def.order != Order::Random);
        self.label(&mut s, ROW_LIMIT, tr("smart.limit"));
        let (a, b) = Self::pair_rects(ROW_LIMIT, size);
        let kinds = [
            tr("smart.limit.none"),
            tr("smart.limit.count"),
            tr("smart.limit.minutes"),
        ];
        self.render_choice(&mut s, a, kinds[self.limit_kind.min(2)], true);
        self.render_input(&mut s, b, Focus::Limit, self.limit_kind != 0);
        // Fußleiste: Meldung bzw. Vorschau, Knöpfe
        let foot_y = h - FOOT_H;
        s.fill_rect(
            Rect::new(8, foot_y, w - 16, 1),
            Pargb::from_argb(c.line),
            &all,
        );
        let (msg, err) = match (&self.message, self.preview) {
            (Some((m, e)), _) => (m.clone(), *e),
            (None, Some(n)) => (
                trf(
                    "smart.preview",
                    &[("n", &jam_tags::fileinfo::thousands(n as u64))],
                ),
                false,
            ),
            (None, None) => (tr("smart.preview.none").to_owned(), false),
        };
        let mut st = self.style(false);
        if err {
            st.color = c.error;
        }
        self.draw_text(
            &mut s,
            &st,
            &msg,
            Rect::new(12, foot_y, w - 2 * FOOT_BTN.0 - 44, FOOT_H),
        );
        for (t, r) in Self::foot_buttons(size) {
            ui_button(&mut s, c, &self.ui, r, c.field, true);
            let mut st = self.style(t == Target::Save);
            st.halign = HAlign::Center;
            let label = if t == Target::Save {
                tr("smart.save")
            } else {
                tr("smart.cancel")
            };
            self.draw_text(&mut s, &st, label, r);
        }
        Some(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pane() -> SmartPane {
        SmartPane::open(
            MenuLook::fallback(Default::default()),
            SmartPlaylist::default(),
        )
    }

    fn center(r: Rect) -> (i32, i32) {
        (r.x + r.w / 2, r.y + r.h / 2)
    }

    #[test]
    fn preset_rules_and_limit() {
        let mut p = pane();
        let size = SMART_SIZE;
        // Vorlage „5 Sterne“ über den Pfeil ›
        let r = SmartPane::ctrl_rect(ROW_PRESET, size);
        let a = p.activate(p.hit(r.right() - 5, r.y + 5, size).unwrap());
        assert_eq!(a, Action::Changed);
        assert_eq!(p.def.name, tr("smart.preset.five_stars"));
        assert_eq!(p.def.rules, [Rule::new(Field::Rating, Op::Is, "5")]);
        // ‹ zweimal: „Zufällige 100“ (rückwärts über „eigene“)
        p.activate(Target::Prev(ChoiceId::Preset));
        assert_eq!(p.preset, 0);
        p.activate(Target::Prev(ChoiceId::Preset));
        assert_eq!(p.def.order, Order::Random);
        assert_eq!(p.def.limit, Limit::Count(100));
        assert_eq!((p.limit_kind, p.limit_text.as_str()), (1, "100"));
        assert_eq!(
            p.def.name,
            tr("smart.preset.random"),
            "Vorlagenname ersetzt"
        );
        // Regel hinzufügen, Wert tippen, Feld wechseln (Vergleich passt sich an)
        assert_eq!(p.activate(Target::AddRule), Action::Changed);
        assert_eq!(p.focus, Some(Focus::Value(0)));
        p.key(None, Some("Ab"), KeyModifiers::default());
        p.key(Some(Key::Backspace), None, KeyModifiers::default());
        assert_eq!(p.def.rules[0].value, "A");
        assert_eq!(p.preset, 0);
        let [f, ..] = SmartPane::rule_rects(0, size);
        let (fx, fy) = center(f);
        assert_eq!(
            p.hit(fx, fy, size),
            Some(Target::Next(ChoiceId::RuleField(0)))
        );
        for _ in 0..4 {
            p.activate(Target::Next(ChoiceId::RuleField(0)));
        }
        assert_eq!(p.def.rules[0].field, Field::Rating);
        assert_eq!(p.def.rules[0].op, Op::Is);
        p.activate(Target::Next(ChoiceId::RuleOp(0)));
        assert_eq!(p.def.rules[0].op, Op::Greater);
        // Begrenzung Minuten 90
        p.activate(Target::Next(ChoiceId::LimitKind));
        assert_eq!(p.def.limit, Limit::Minutes(100));
        p.activate(Target::Text(Focus::Limit));
        p.key(Some(Key::Backspace), None, KeyModifiers::default());
        p.key(Some(Key::Backspace), None, KeyModifiers::default());
        p.key(Some(Key::Backspace), None, KeyModifiers::default());
        assert_eq!(p.def.limit, Limit::None);
        assert_eq!(p.activate(Target::Save), Action::Redraw, "Wert fehlt");
        assert!(p.message.as_ref().is_some_and(|m| m.1));
        p.key(None, Some("90"), KeyModifiers::default());
        assert_eq!(p.def.limit, Limit::Minutes(90));
        // Regel entfernen; leerer Name wird abgelehnt
        p.activate(Target::RemoveRule(0));
        assert!(p.def.rules.is_empty());
        p.def.name = "  ".into();
        assert_eq!(
            p.key(Some(Key::Enter), None, KeyModifiers::default()),
            Action::Redraw
        );
        assert_eq!(p.focus, Some(Focus::Name));
        p.key(None, Some("Meine"), KeyModifiers::default());
        assert_eq!(
            p.key(Some(Key::Enter), None, KeyModifiers::default()),
            Action::Save
        );
        assert_eq!(p.def.name, "Meine");
        assert_eq!(
            p.key(Some(Key::Escape), None, KeyModifiers::default()),
            Action::Close
        );
        assert!(p.render(size).is_some());
    }

    #[test]
    fn tab_cycles_fields_and_buttons_hit() {
        let mut p = pane();
        p.activate(Target::AddRule);
        p.activate(Target::AddRule);
        p.set_focus(Some(Focus::Name));
        let m = KeyModifiers::default();
        p.key(Some(Key::Tab), None, m);
        assert_eq!(p.focus, Some(Focus::Value(0)));
        p.key(Some(Key::Tab), None, m);
        p.key(Some(Key::Tab), None, m);
        assert_eq!(
            p.focus,
            Some(Focus::Name),
            "ohne Begrenzung kein Feld dafür"
        );
        let [(_, save), (_, cancel)] = SmartPane::foot_buttons(SMART_SIZE);
        let (x, y) = center(save);
        assert_eq!(p.hit(x, y, SMART_SIZE), Some(Target::Save));
        let (x, y) = center(cancel);
        assert_eq!(p.hit(x, y, SMART_SIZE), Some(Target::Cancel));
        let (x, y) = center(SmartPane::add_rect(SMART_SIZE));
        assert_eq!(p.hit(x, y, SMART_SIZE), Some(Target::AddRule));
        for _ in 0..10 {
            p.activate(Target::AddRule);
        }
        assert_eq!(p.def.rules.len(), MAX_RULES);
        assert_eq!(p.hit(x, y, SMART_SIZE), None, "voll");
    }

    /// BUG-020: Zeichentasten kommen vom Fenster mit Taste und Text; der Text zählt.
    #[test]
    fn char_key_with_text_types() {
        let mut p = pane();
        p.set_focus(Some(Focus::Name));
        let m = KeyModifiers::default();
        p.edit.select_all();
        p.key(Some(Key::Char('r')), Some("R"), m);
        p.key(Some(Key::Space), Some(" "), m);
        p.key(Some(Key::Char('ä')), Some("ä"), m);
        assert_eq!(p.edit.text, "R ä");
        let ctrl = KeyModifiers {
            ctrl: true,
            ..KeyModifiers::default()
        };
        p.key(Some(Key::Char('a')), Some("a"), ctrl);
        assert_eq!(p.edit.text, "R ä", "Strg+Zeichen fügt nichts ein");
    }
}
