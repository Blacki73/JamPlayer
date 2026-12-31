//! W-7 (`skin-library.md` v0.4 §3c): Filter der Bibliothek je Spaltenart als Aufklappfeld
//! direkt unter dem Spaltenkopf (BUG-113: Menüfenster ohne Rahmen und Titel; schließt bei
//! Klick außerhalb, erneutem Klick auf den Filterknopf, Esc, Verschieben/Größenänderung).
//!
//! - **Textfilter** (Titel, Album, Interpret): Eingabezeile; ab dem ersten Zeichen bis zu
//!   [`SUGGESTIONS`] Vorschläge aus den Werten der Spalte (enthält, ohne Rücksicht auf
//!   Groß-/Kleinschreibung). Eingabe bzw. Klick nimmt einen Vorschlag in die Filterliste,
//!   Eingabe ohne Vorschlagswahl den getippten Text als „enthält“-Eintrag. Jeder Eintrag hat ✕;
//!   feste Einträge „(leer)“ und „alle“. ODER innerhalb der Spalte (UND zwischen Spalten macht
//!   die Bibliothek).
//! - **Bereichsfilter** (Jahr, Zuletzt gespielt): zwei Felder von – bis, jedes darf leer sein.
//!   Jahr: nur Jahreszahlen, ↑/↓ und Mausrad ändern um 1. Datum `TT.MM.JJJJ` (Deutsch) bzw.
//!   `JJJJ-MM-TT` (Englisch; beide Schreibweisen werden angenommen), dazu ein kleiner Kalender
//!   (Monat blättern, Tag anklicken setzt das gewählte Feld). Dazu „(leer)“ und „alle“.
//! - OK übernimmt, Abbrechen bzw. Escape schließt ohne Änderung.

use jam_render::window::{Key, KeyModifiers, PointerButton, PointerEvent};
use jam_render::{Pargb, Rect, Surface};
use jam_session::state::{LibraryRangeFilter, LibraryTextFilter};
use jam_skin_engine::menu::MenuLook;
use jam_skin_engine::text::{self, HAlign, TextStyle, VAlign};
use jam_skin_engine::FilterBoxColors;
use jam_ui::{Interact, Palette, FOOT_H};

use crate::i18n::{tr, trf, Lang};
use crate::textedit::TextEdit;

/// Höchstzahl der Vorschläge.
pub const SUGGESTIONS: usize = 10;
/// Größen je Art (Aufklappfeld ohne Titelzeile).
pub const TEXT_SIZE: (u32, u32) = (360, 460);
pub const YEAR_SIZE: (u32, u32) = (300, 160);
pub const DATE_SIZE: (u32, u32) = (300, 330);

const PAD: i32 = 12;
const FIELD_H: i32 = 22;
const ROW_H: i32 = 20;
const FIELD_Y: i32 = 8;
/// Textfilter: Vorschläge unter dem Feld, darunter feste Einträge und die Liste.
const SUGG_Y: i32 = FIELD_Y + FIELD_H + 2;
const FIXED_Y: i32 = SUGG_Y + SUGGESTIONS as i32 * ROW_H + 8;
const LIST_Y: i32 = FIXED_Y + 2 * ROW_H + 4;
/// Bereichsfilter: Feldspalte, feste Einträge, Kalender.
const RANGE_X: i32 = 70;
const RANGE_FIXED_Y: i32 = FIELD_Y + 2 * (FIELD_H + 6) + 2;
const CAL_Y: i32 = RANGE_FIXED_Y + 2 * ROW_H + 8;
const FOOT_BTN: (i32, i32) = (100, 24);

/// Art des Filters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Text,
    Year,
    Date,
}

/// Ergebnis (übernommener Filter).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Filter {
    Text(LibraryTextFilter),
    Range(LibraryRangeFilter),
}

/// Ergebnis einer Bedienung.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    None,
    Redraw,
    Close,
    Apply(usize, Filter),
}

/// Getroffene Stelle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// Eingabefeld (Text: 0; Bereich: 0 = von, 1 = bis)
    Field(usize),
    Suggestion(usize),
    All,
    Empty,
    /// ✕ des Eintrags
    Remove(usize),
    PrevMonth,
    NextMonth,
    /// Tag des Kalenders (`JJJJMMTT`)
    Day(i64),
    Ok,
    Cancel,
}

/// Zustand des Dialogs.
pub struct FilterPane {
    pub column: usize,
    pub kind: Kind,
    pub look: MenuLook,
    pub palette: Palette,
    /// Farben der Filterliste des Skins (`MLTable` › `StyleFilterBox`, §3d); `None`: eigene
    pub skin: Option<FilterBoxColors>,
    /// Lage relativ zum Inhalt des Elternfensters (linke Kante des Spaltenkopfs, Unterkante
    /// der Kopfzeile) und Elternfenster (`None` = Hauptfenster, sonst die Bibliothek)
    pub at: (i32, i32),
    pub parent: Option<u64>,
    pub generation: u64,
    pub ui: Interact,
    pub lang: Lang,
    /// Werte der Spalte (klein, Original), ohne leere, alphabetisch
    values: Vec<(String, String)>,
    /// Texteingabe bzw. Feld „von“
    pub edit: TextEdit,
    /// Feld „bis“
    pub to: TextEdit,
    /// Feld mit dem Tastaturfokus (0, 1)
    pub focus: usize,
    /// Vorschläge (Indizes in `values`) und gewählter
    pub suggestions: Vec<usize>,
    pub sel: Option<usize>,
    /// Textfilter in Arbeit
    pub text: LibraryTextFilter,
    /// „(leer)“ beim Bereichsfilter
    pub empty: bool,
    /// erster sichtbarer Eintrag der Liste
    pub list_scroll: usize,
    /// BUG-136: Bildlaufleiste der Filterliste
    pub list_bar: jam_ui::listbar::ListBar,
    /// angezeigter Monat des Kalenders (Jahr, Monat 1–12)
    pub month: (i64, i64),
    /// heute (`JJJJMMTT`; Vorgabe für Kalender und ↑/↓)
    today: i64,
    pub message: Option<String>,
}

impl FilterPane {
    /// Textfilter der Spalte `column` mit den Werten `values` (Vorschläge) und dem jetzigen
    /// Filter.
    pub fn text(
        look: MenuLook,
        column: usize,
        values: &[String],
        current: &LibraryTextFilter,
    ) -> FilterPane {
        let mut v: Vec<(String, String)> = values
            .iter()
            .filter(|s| !s.trim().is_empty())
            .map(|s| (s.to_lowercase(), s.clone()))
            .collect();
        v.sort();
        v.dedup_by(|a, b| a.1 == b.1);
        let mut p = FilterPane::new(look, column, Kind::Text, today());
        p.values = v;
        p.text = current.clone();
        p
    }

    /// Bereichsfilter (`Kind::Year` bzw. `Kind::Date`) mit dem jetzigen Filter; `today` als
    /// `JJJJMMTT`.
    pub fn range(
        look: MenuLook,
        column: usize,
        kind: Kind,
        current: &LibraryRangeFilter,
        today: i64,
    ) -> FilterPane {
        let mut p = FilterPane::new(look, column, kind, today);
        let show = |v: Option<i64>| match (v, kind) {
            (None, _) => String::new(),
            (Some(y), Kind::Year) => y.to_string(),
            (Some(d), _) => format_date(d, p.lang),
        };
        p.edit = TextEdit::new(&show(current.from), false);
        p.to = TextEdit::new(&show(current.to), false);
        p.empty = current.empty;
        if let Some(d) = current.from.filter(|_| kind == Kind::Date) {
            p.month = (d / 10_000, d / 100 % 100);
        }
        p
    }

    fn new(look: MenuLook, column: usize, kind: Kind, today: i64) -> FilterPane {
        let (palette, look) = jam_ui::palette(&look);
        FilterPane {
            column,
            kind,
            look,
            palette,
            skin: None,
            at: (0, 0),
            parent: None,
            generation: 0,
            ui: Interact::default(),
            lang: crate::i18n::lang(),
            values: Vec::new(),
            edit: TextEdit::default(),
            to: TextEdit::default(),
            focus: 0,
            suggestions: Vec::new(),
            sel: None,
            text: LibraryTextFilter::default(),
            empty: false,
            list_scroll: 0,
            list_bar: jam_ui::listbar::ListBar::default(),
            month: (today / 10_000, today / 100 % 100),
            today,
            message: None,
        }
    }

    /// Fenstergröße.
    pub fn size(&self) -> (u32, u32) {
        match self.kind {
            Kind::Text => TEXT_SIZE,
            Kind::Year => YEAR_SIZE,
            Kind::Date => DATE_SIZE,
        }
    }

    /// Neues Aussehen (Skinwechsel).
    pub fn set_look(&mut self, look: MenuLook) {
        let (p, l) = jam_ui::palette(&look);
        self.palette = p;
        self.look = l;
        self.apply_skin();
        self.generation += 1;
    }

    /// `skin-library.md` §3d: Farben der Filterliste des Skins (Hintergrund, Zeilen, Hover,
    /// Auswahl, Schrift); `None` oder fehlende Werte: die bisherigen Farben.
    pub fn set_skin_colors(&mut self, c: Option<FilterBoxColors>) {
        if self.skin != c {
            let (p, _) = jam_ui::palette(&self.look);
            self.palette = p;
            self.skin = c;
            self.apply_skin();
            self.generation += 1;
        }
    }

    fn apply_skin(&mut self) {
        let Some(c) = self.skin else {
            return;
        };
        let p = &mut self.palette;
        if let Some(b) = c.background {
            p.bg = b;
            p.field = b;
        }
        if let Some(t) = c.text {
            p.fg = t;
        }
        if let Some(b) = c.border {
            p.border = b;
        }
        // Auswahl wie in der Tabelle: Schriftfarbe mit Deckkraft 0x50 über dem Grund
        // [Festlegung W2, Rückfrage 223]
        let sel_text = c.selected_text.or(c.text);
        if let (Some(t), true) = (sel_text, c.background.is_some() || c.text.is_some()) {
            p.select = blend(p.field, t, 0x50);
            p.select_fg = c.selected_text.unwrap_or(p.fg);
        }
    }

    /// Fläche einer Zeile unter der Maus: `RowColorHovered` des Skins, sonst die eigene.
    fn hover_fill(&self, base: u32, st: jam_ui::CtrlState) -> u32 {
        self.skin
            .and_then(|c| c.hover)
            .unwrap_or_else(|| self.palette.state_fill(base, st))
    }

    /// Zeilenfarbe `k` (Wechsel `RowColor1`/`RowColor2`) des Skins.
    fn row_fill(&self, k: usize) -> Option<u32> {
        let c = self.skin?;
        c.rows[k % 2].or(c.rows[0])
    }

    /// Vorschläge zur Eingabe: Werte, die den Text enthalten (ohne Rücksicht auf Groß-/
    /// Kleinschreibung) und noch nicht in der Liste sind, höchstens [`SUGGESTIONS`].
    fn update_suggestions(&mut self) {
        self.sel = None;
        self.suggestions.clear();
        let needle = self.edit.text.trim().to_lowercase();
        if needle.is_empty() {
            return;
        }
        for (k, (low, orig)) in self.values.iter().enumerate() {
            if low.contains(&needle) && !self.text.values.contains(orig) {
                self.suggestions.push(k);
                if self.suggestions.len() == SUGGESTIONS {
                    break;
                }
            }
        }
    }

    /// Vorschläge als Text (Tests, Zeichnen).
    pub fn suggestion_texts(&self) -> Vec<&str> {
        self.suggestions
            .iter()
            .map(|&k| self.values[k].1.as_str())
            .collect()
    }

    /// Einträge der Filterliste: Werte, dann „enthält“-Einträge (Beschriftung).
    pub fn entries(&self) -> Vec<String> {
        let mut v: Vec<String> = self.text.values.clone();
        v.extend(
            self.text
                .contains
                .iter()
                .map(|c| trf("ml.filter.contains", &[("text", c)])),
        );
        v
    }

    fn add_value(&mut self, v: String) {
        if !self.text.values.contains(&v) {
            self.text.values.push(v);
        }
        self.edit = TextEdit::default();
        self.update_suggestions();
    }

    fn add_contains(&mut self) {
        let t = self.edit.text.trim().to_owned();
        if !t.is_empty()
            && !self
                .text
                .contains
                .iter()
                .any(|c| c.eq_ignore_ascii_case(&t))
        {
            self.text.contains.push(t);
        }
        self.edit = TextEdit::default();
        self.update_suggestions();
    }

    fn remove(&mut self, k: usize) {
        let n = self.text.values.len();
        if k < n {
            self.text.values.remove(k);
        } else if k - n < self.text.contains.len() {
            self.text.contains.remove(k - n);
        }
        self.list_scroll = self.list_scroll.min(self.entries().len().saturating_sub(1));
        self.update_suggestions();
    }

    fn field_mut(&mut self) -> &mut TextEdit {
        if self.focus == 1 && self.kind != Kind::Text {
            &mut self.to
        } else {
            &mut self.edit
        }
    }

    /// Jahr im gewählten Feld um `d` ändern (leer: das laufende Jahr).
    fn step_year(&mut self, d: i64) {
        let now = self.today / 10_000;
        let f = self.field_mut();
        let v = f.text.trim().parse::<i64>().map_or(now, |y| y + d);
        *f = TextEdit::new(&v.clamp(1, 9999).to_string(), false);
    }

    fn parse_bound(&self, s: &str) -> Result<Option<i64>, ()> {
        let s = s.trim();
        if s.is_empty() {
            return Ok(None);
        }
        match self.kind {
            Kind::Year => match s.parse::<i64>() {
                Ok(y) if (1..=9999).contains(&y) && s.len() == 4 => Ok(Some(y)),
                _ => Err(()),
            },
            _ => parse_date(s).map(Some).ok_or(()),
        }
    }

    /// Übernehmen: Textfilter (mit noch getipptem Text als „enthält“) bzw. geprüfte Grenzen.
    fn validate(&mut self) -> Action {
        if self.kind == Kind::Text {
            if !self.edit.text.trim().is_empty() {
                self.add_contains();
            }
            return Action::Apply(self.column, Filter::Text(self.text.clone()));
        }
        let (a, b) = (self.edit.text.clone(), self.to.text.clone());
        match (self.parse_bound(&a), self.parse_bound(&b)) {
            (Ok(from), Ok(to)) => {
                let (from, to) = match (from, to) {
                    (Some(x), Some(y)) if x > y => (Some(y), Some(x)),
                    v => v,
                };
                Action::Apply(
                    self.column,
                    Filter::Range(LibraryRangeFilter {
                        from,
                        to,
                        empty: self.empty,
                    }),
                )
            }
            _ => {
                self.message = Some(tr("ml.filter.bad").to_owned());
                Action::Redraw
            }
        }
    }

    /// Ist „alle“ gewählt (kein Eintrag)?
    pub fn all(&self) -> bool {
        match self.kind {
            Kind::Text => self.text.is_empty(),
            _ => self.edit.text.trim().is_empty() && self.to.text.trim().is_empty() && !self.empty,
        }
    }

    /// „(leer)“ gewählt?
    pub fn empty_on(&self) -> bool {
        match self.kind {
            Kind::Text => self.text.empty,
            _ => self.empty,
        }
    }

    /// Ziel ausführen (Klick).
    pub fn activate(&mut self, t: Target) -> Action {
        self.generation += 1;
        self.message = None;
        match t {
            Target::Field(k) => self.focus = k,
            Target::Suggestion(k) => {
                if let Some(&i) = self.suggestions.get(k) {
                    let v = self.values[i].1.clone();
                    self.add_value(v);
                }
            }
            Target::All => {
                self.text = LibraryTextFilter::default();
                self.edit = TextEdit::default();
                self.to = TextEdit::default();
                self.empty = false;
                self.list_scroll = 0;
                self.update_suggestions();
            }
            Target::Empty => {
                if self.kind == Kind::Text {
                    self.text.empty = !self.text.empty;
                } else {
                    self.empty = !self.empty;
                }
            }
            Target::Remove(k) => self.remove(k),
            Target::PrevMonth => self.month = add_month(self.month, -1),
            Target::NextMonth => self.month = add_month(self.month, 1),
            Target::Day(d) => {
                let s = format_date(d, self.lang);
                *self.field_mut() = TextEdit::new(&s, false);
                if self.focus == 0 {
                    self.focus = 1;
                }
            }
            Target::Ok => return self.validate(),
            Target::Cancel => return Action::Close,
        }
        Action::Redraw
    }

    // --- Lagen ---

    fn foot_buttons(&self) -> [(Target, Rect); 2] {
        let (w, h) = (self.size().0 as i32, self.size().1 as i32);
        let y = h - FOOT_H + (FOOT_H - FOOT_BTN.1) / 2;
        [
            (
                Target::Ok,
                Rect::new(w - 2 * FOOT_BTN.0 - 20, y, FOOT_BTN.0, FOOT_BTN.1),
            ),
            (
                Target::Cancel,
                Rect::new(w - FOOT_BTN.0 - 12, y, FOOT_BTN.0, FOOT_BTN.1),
            ),
        ]
    }

    fn width(&self) -> i32 {
        self.size().0 as i32
    }

    fn field_rect(&self, k: usize) -> Rect {
        let w = self.width();
        match self.kind {
            Kind::Text => Rect::new(PAD, FIELD_Y, w - 2 * PAD, FIELD_H),
            _ => Rect::new(
                RANGE_X,
                FIELD_Y + k as i32 * (FIELD_H + 6),
                w - RANGE_X - PAD,
                FIELD_H,
            ),
        }
    }

    pub fn fixed_rows(&self) -> [(Target, Rect); 2] {
        let w = self.width() - 2 * PAD;
        let y = if self.kind == Kind::Text {
            FIXED_Y
        } else {
            RANGE_FIXED_Y
        };
        [
            (Target::All, Rect::new(PAD, y, w, ROW_H)),
            (Target::Empty, Rect::new(PAD, y + ROW_H, w, ROW_H)),
        ]
    }

    /// BUG-136: Bereich der Filterliste (ganze Zeilen).
    fn list_view(&self) -> Rect {
        Rect::new(
            PAD,
            LIST_Y,
            self.width() - 2 * PAD,
            self.list_capacity() as i32 * ROW_H,
        )
    }

    /// Sichtbare Zeilen der Filterliste (Index, Zeile, ✕); mit Bildlaufleiste schmaler.
    fn list_rows(&self) -> Vec<(usize, Rect, Rect)> {
        let bottom = self.size().1 as i32 - FOOT_H - 4;
        let n = self.entries().len();
        let rw = jam_ui::listbar::rows_width(self.list_view(), self.list_capacity(), n);
        let mut out = Vec::new();
        let mut y = LIST_Y;
        let mut k = self.list_scroll;
        while k < n && y + ROW_H <= bottom {
            let row = Rect::new(PAD, y, rw, ROW_H);
            let x = Rect::new(PAD + rw - ROW_H, y, ROW_H, ROW_H);
            out.push((k, row, x));
            y += ROW_H;
            k += 1;
        }
        out
    }

    fn list_capacity(&self) -> usize {
        ((self.size().1 as i32 - FOOT_H - 4 - LIST_Y) / ROW_H).max(1) as usize
    }

    fn cal_cell_w(&self) -> i32 {
        (self.width() - 2 * PAD) / 7
    }

    fn cal_head(&self) -> [(Target, Rect); 2] {
        let w = self.width();
        [
            (Target::PrevMonth, Rect::new(PAD, CAL_Y, 22, ROW_H)),
            (Target::NextMonth, Rect::new(w - PAD - 22, CAL_Y, 22, ROW_H)),
        ]
    }

    /// Tage des angezeigten Monats mit Zelle (Woche beginnt Montag).
    fn cal_days(&self) -> Vec<(i64, Rect)> {
        let (y, m) = self.month;
        let first = days_from_civil(y, m, 1);
        let lead = (first + 3).rem_euclid(7);
        let n = days_in_month(y, m);
        let cw = self.cal_cell_w();
        (1..=n)
            .map(|d| {
                let k = lead + d - 1;
                let r = Rect::new(
                    PAD + (k % 7) as i32 * cw,
                    CAL_Y + 2 * ROW_H + (k / 7) as i32 * ROW_H,
                    cw,
                    ROW_H,
                );
                (y * 10_000 + m * 100 + d, r)
            })
            .collect()
    }

    /// Stelle unter (`x`, `y`).
    pub fn hit(&self, x: i32, y: i32) -> Option<Target> {
        let fields = if self.kind == Kind::Text { 1 } else { 2 };
        for k in 0..fields {
            if self.field_rect(k).contains(x, y) {
                return Some(Target::Field(k));
            }
        }
        if self.kind == Kind::Text {
            let w = self.width();
            for k in 0..self.suggestions.len() {
                let r = Rect::new(PAD, SUGG_Y + k as i32 * ROW_H, w - 2 * PAD, ROW_H);
                if r.contains(x, y) {
                    return Some(Target::Suggestion(k));
                }
            }
            if !self.suggestions.is_empty() && y < FIXED_Y {
                return None;
            }
            for (k, _, xr) in self.list_rows() {
                if xr.contains(x, y) {
                    return Some(Target::Remove(k));
                }
            }
        }
        if let Some((t, _)) = self
            .fixed_rows()
            .into_iter()
            .find(|(_, r)| r.contains(x, y))
        {
            return Some(t);
        }
        if self.kind == Kind::Date {
            if let Some((t, _)) = self.cal_head().into_iter().find(|(_, r)| r.contains(x, y)) {
                return Some(t);
            }
            if let Some((d, _)) = self.cal_days().into_iter().find(|(_, r)| r.contains(x, y)) {
                return Some(Target::Day(d));
            }
        }
        self.foot_buttons()
            .into_iter()
            .find(|(_, r)| r.contains(x, y))
            .map(|(t, _)| t)
    }

    // --- Bedienung ---

    /// Mausereignis (Koordinaten im Fenster).
    pub fn pointer(&mut self, ev: PointerEvent) -> Action {
        let changed = self.ui.pointer(&ev);
        // BUG-136: Bildlaufleiste der Filterliste (Mausrad, Ziehen, Klick in die Bahn)
        if self.kind == Kind::Text {
            let was = self.list_bar.dragging();
            let (view, cap, n) = (self.list_view(), self.list_capacity(), self.entries().len());
            if let Some(f) = self.list_bar.pointer(&ev, view, self.list_scroll, cap, n) {
                if f != self.list_scroll || was != self.list_bar.dragging() || changed {
                    self.list_scroll = f;
                    self.generation += 1;
                    return Action::Redraw;
                }
                return Action::None;
            }
        }
        let a = match ev {
            PointerEvent::Pressed(x, y, PointerButton::Left) => match self.hit(x, y) {
                Some(t) => self.activate(t),
                None => Action::None,
            },
            PointerEvent::Wheel(x, y, d) => self.wheel(x, y, d),
            _ => Action::None,
        };
        if changed && a == Action::None {
            self.generation += 1;
            return Action::Redraw;
        }
        a
    }

    fn wheel(&mut self, x: i32, y: i32, d: f64) -> Action {
        let step = if d > 0.0 { 1 } else { -1 };
        match (self.kind, self.hit(x, y)) {
            (Kind::Year, Some(Target::Field(k))) => {
                self.focus = k;
                self.step_year(step);
            }
            (Kind::Date, _) if y >= CAL_Y => self.month = add_month(self.month, -step),
            (Kind::Text, _) if y >= LIST_Y => {
                let max = self.entries().len().saturating_sub(self.list_capacity());
                self.list_scroll = if step > 0 {
                    self.list_scroll.saturating_sub(1)
                } else {
                    (self.list_scroll + 1).min(max)
                };
            }
            _ => return Action::None,
        }
        self.generation += 1;
        Action::Redraw
    }

    /// Taste bzw. Texteingabe.
    pub fn key(&mut self, k: Option<Key>, text: Option<&str>, m: KeyModifiers) -> Action {
        self.generation += 1;
        if let (Some(t), false, false) = (text, m.ctrl, m.alt) {
            if t.chars().any(char::is_control) {
                return Action::None;
            }
            let ok = match self.kind {
                Kind::Text => true,
                Kind::Year => t.chars().all(|c| c.is_ascii_digit()),
                Kind::Date => t
                    .chars()
                    .all(|c| c.is_ascii_digit() || c == '.' || c == '-'),
            };
            if !ok {
                return Action::None;
            }
            self.field_mut().insert(t);
            self.message = None;
            if self.kind == Kind::Text {
                self.update_suggestions();
            }
            return Action::Redraw;
        }
        let n = self.suggestions.len();
        match k {
            Some(Key::Escape) => return Action::Close,
            Some(Key::Enter) => {
                if self.kind != Kind::Text {
                    return self.validate();
                }
                match self.sel {
                    Some(s) => {
                        let v = self.values[self.suggestions[s]].1.clone();
                        self.add_value(v);
                    }
                    None if !self.edit.text.trim().is_empty() => self.add_contains(),
                    None => return self.validate(),
                }
            }
            Some(Key::Tab) if self.kind != Kind::Text => self.focus = 1 - self.focus.min(1),
            Some(Key::Up) if self.kind == Kind::Year => self.step_year(1),
            Some(Key::Down) if self.kind == Kind::Year => self.step_year(-1),
            Some(Key::Down) if n > 0 => self.sel = Some(self.sel.map_or(0, |s| (s + 1).min(n - 1))),
            Some(Key::Up) if n > 0 => self.sel = self.sel.and_then(|s| s.checked_sub(1)),
            Some(Key::Backspace) => self.field_mut().backspace(),
            Some(Key::Delete) => self.field_mut().delete(),
            Some(Key::Left) => self.field_mut().left(m.shift),
            Some(Key::Right) => self.field_mut().right(m.shift),
            Some(Key::Home) => self.field_mut().home(m.shift),
            Some(Key::End) => self.field_mut().end(m.shift),
            Some(Key::Char('a')) if m.ctrl => self.field_mut().select_all(),
            _ => return Action::None,
        }
        if self.kind == Kind::Text && matches!(k, Some(Key::Backspace | Key::Delete)) {
            self.update_suggestions();
        }
        self.message = None;
        Action::Redraw
    }

    // --- Zeichnen ---

    fn style(&self, bold: bool) -> TextStyle {
        let mut s = jam_ui::style(&self.look, bold);
        if let Some(t) = self.skin.and_then(|c| c.text) {
            s.color = t;
        }
        s.halign = HAlign::Left;
        s.valign = VAlign::Center;
        s
    }

    fn text_at(&self, s: &mut Surface, st: &TextStyle, txt: &str, r: Rect) {
        jam_ui::draw_text(s, &self.look, st, txt, r);
    }

    fn render_edit(&self, s: &mut Surface, e: &TextEdit, r: Rect, focused: bool) {
        let c = &self.palette;
        jam_ui::input_box(s, c, &self.ui, r, true, focused);
        let inner = Rect::new(r.x + 4, r.y + 1, r.w - 8, r.h - 2);
        let st = self.style(false);
        let measure = |t: &str| {
            if t.is_empty() {
                0
            } else {
                text::drawn_width(&self.look.fonts, &st, t).unwrap_or(0)
            }
        };
        let caret = measure(&e.text[..e.cursor]);
        let scroll = (caret - inner.w + 2).max(0);
        let clip = inner.intersect(&s.bounds());
        let tr_ = Rect::new(inner.x - scroll, inner.y, inner.w + scroll + 2000, inner.h);
        if !e.text.is_empty() {
            let sel = e.selection().map(|(a, b)| {
                let (xa, xb) = (measure(&e.text[..a]), measure(&e.text[..b]));
                Rect::new(inner.x + xa - scroll, inner.y + 1, xb - xa, inner.h - 2)
            });
            if let Some(l) =
                text::layout_text_in(&self.look.fonts, &st, &e.text, tr_, clip, s.bounds())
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

    fn check_row(&self, s: &mut Surface, r: Rect, label: &str, on: bool) {
        let c = &self.palette;
        let all = s.bounds();
        let st = self.ui.state(r, true);
        if st.hover {
            s.fill_rect(r, Pargb::from_argb(self.hover_fill(c.bg, st)), &all);
        }
        let b = Rect::new(r.x + 2, r.y + (r.h - 12) / 2, 12, 12);
        jam_ui::field_box(s, b, c.field, c.border);
        if on {
            s.fill_rect(
                Rect::new(b.x + 3, b.y + 3, 6, 6),
                Pargb::from_argb(c.accent()),
                &all,
            );
        }
        self.text_at(
            s,
            &self.style(false),
            label,
            Rect::new(b.right() + 6, r.y, r.w - 20, r.h),
        );
    }

    /// Bild des Dialogs.
    pub fn render(&self) -> Option<Surface> {
        self.ui.begin();
        let size = self.size();
        let mut s = Surface::for_ui(size.0, size.1)?;
        let c = self.palette.clone();
        let all = s.bounds();
        let w = size.0 as i32;
        // Aufklappfeld: Grund und Rahmen, kein Titel (BUG-113)
        s.fill_rect(all, Pargb::from_argb(c.bg), &all);
        jam_ui::outline(&mut s, all, c.border);
        let st = self.style(false);
        match self.kind {
            Kind::Text => {
                self.render_edit(&mut s, &self.edit, self.field_rect(0), true);
                if self.edit.text.is_empty() {
                    let mut h = st.clone();
                    h.color = c.dim;
                    let f = self.field_rect(0);
                    self.text_at(
                        &mut s,
                        &h,
                        tr("ml.filter.hint"),
                        Rect::new(f.x + 4, f.y, f.w - 8, f.h),
                    );
                }
                // Vorschläge
                if !self.suggestions.is_empty() {
                    let n = self.suggestions.len() as i32;
                    let r = Rect::new(PAD, SUGG_Y, w - 2 * PAD, n * ROW_H);
                    jam_ui::field_box(&mut s, r, c.field, c.border);
                    for (k, txt) in self.suggestion_texts().into_iter().enumerate() {
                        let row =
                            Rect::new(PAD + 1, SUGG_Y + k as i32 * ROW_H, w - 2 * PAD - 2, ROW_H);
                        let mut t = st.clone();
                        let hot = self.ui.state(row, true);
                        if let Some(f) = self.row_fill(k) {
                            s.fill_rect(row, Pargb::from_argb(f), &all);
                        }
                        if self.sel == Some(k) {
                            s.fill_rect(row, Pargb::from_argb(c.select), &all);
                            t.color = c.select_fg;
                        } else if hot.hover {
                            s.fill_rect(row, Pargb::from_argb(self.hover_fill(c.field, hot)), &all);
                            if let Some(h) = self.skin.and_then(|c| c.hover_text) {
                                t.color = h;
                            }
                        }
                        self.text_at(
                            &mut s,
                            &t,
                            txt,
                            Rect::new(row.x + 4, row.y, row.w - 8, row.h),
                        );
                    }
                }
                s.fill_rect(
                    Rect::new(PAD, FIXED_Y - 4, w - 2 * PAD, 1),
                    Pargb::from_argb(c.line),
                    &all,
                );
                self.render_fixed(&mut s);
                let entries = self.entries();
                self.list_bar.draw(
                    &mut s,
                    &c,
                    self.list_view(),
                    self.list_scroll,
                    self.list_capacity(),
                    entries.len(),
                );
                for (k, row, x) in self.list_rows() {
                    if let Some(f) = self.row_fill(k) {
                        s.fill_rect(row, Pargb::from_argb(f), &all);
                    }
                    self.text_at(
                        &mut s,
                        &st,
                        &entries[k],
                        Rect::new(row.x + 20, row.y, row.w - 44, row.h),
                    );
                    let xs = jam_ui::ui_button(&mut s, &c, &self.ui, x, c.field, true);
                    let mut g = st.clone();
                    g.halign = HAlign::Center;
                    g.color = c.state_text(xs);
                    self.text_at(&mut s, &g, "✕", x);
                }
            }
            Kind::Year | Kind::Date => {
                for k in 0..2 {
                    let f = self.field_rect(k);
                    let label = tr(if k == 0 {
                        "ml.filter.from"
                    } else {
                        "ml.filter.to"
                    });
                    self.text_at(
                        &mut s,
                        &st,
                        label,
                        Rect::new(PAD, f.y, RANGE_X - PAD - 6, f.h),
                    );
                    let e = if k == 0 { &self.edit } else { &self.to };
                    self.render_edit(&mut s, e, f, self.focus == k);
                }
                self.render_fixed(&mut s);
                if self.kind == Kind::Date {
                    self.render_calendar(&mut s);
                }
            }
        }
        jam_ui::foot_line(&mut s, &c, size);
        if let Some(m) = &self.message {
            let mut e = st.clone();
            e.color = c.error;
            let h = size.1 as i32;
            self.text_at(
                &mut s,
                &e,
                m,
                Rect::new(PAD, h - FOOT_H, w - 2 * FOOT_BTN.0 - 44, FOOT_H),
            );
        }
        for (t, r) in self.foot_buttons() {
            let label = tr(if t == Target::Ok {
                "ml.filter.ok"
            } else {
                "ml.filter.cancel"
            });
            let state = self.ui.state(r, true);
            jam_ui::foot_button(&mut s, &self.look, &c, r, label, t == Target::Ok, state);
        }
        Some(s)
    }

    fn render_fixed(&self, s: &mut Surface) {
        let [(_, all), (_, empty)] = self.fixed_rows();
        self.check_row(s, all, tr("ml.filter.all"), self.all());
        self.check_row(s, empty, tr("ml.filter.empty"), self.empty_on());
    }

    fn render_calendar(&self, s: &mut Surface) {
        let c = &self.palette;
        let all = s.bounds();
        let w = self.width();
        let st = self.style(false);
        let mut center = st.clone();
        center.halign = HAlign::Center;
        for (t, r) in self.cal_head() {
            let bs = jam_ui::ui_button(s, c, &self.ui, r, c.head, true);
            let mut g = center.clone();
            g.bold = true;
            g.color = c.state_text(bs);
            self.text_at(s, &g, if t == Target::PrevMonth { "‹" } else { "›" }, r);
        }
        let months: Vec<&str> = tr("ml.months").split(',').collect();
        let (y, m) = self.month;
        let name = months.get((m - 1) as usize).copied().unwrap_or("");
        let mut head = center.clone();
        head.bold = true;
        self.text_at(
            s,
            &head,
            &format!("{name} {y}"),
            Rect::new(PAD + 24, CAL_Y, w - 2 * PAD - 48, ROW_H),
        );
        let cw = self.cal_cell_w();
        let mut dim = center.clone();
        dim.color = c.dim;
        for (k, d) in tr("ml.weekdays").split(',').enumerate().take(7) {
            self.text_at(
                s,
                &dim,
                d,
                Rect::new(PAD + k as i32 * cw, CAL_Y + ROW_H, cw, ROW_H),
            );
        }
        let chosen: Vec<i64> = [&self.edit, &self.to]
            .iter()
            .filter_map(|e| parse_date(e.text.trim()))
            .collect();
        for (d, r) in self.cal_days() {
            let hot = self.ui.state(r, true);
            let mut t = center.clone();
            if chosen.contains(&d) {
                s.fill_rect(r, Pargb::from_argb(c.select), &all);
                t.color = c.select_fg;
            } else if hot.hover {
                s.fill_rect(r, Pargb::from_argb(self.hover_fill(c.bg, hot)), &all);
            }
            if d == self.today {
                jam_ui::outline(s, r, c.accent());
            }
            self.text_at(s, &t, &(d % 100).to_string(), r);
        }
    }
}

/// `top` mit Deckkraft `alpha` über `base` (deckend).
fn blend(base: u32, top: u32, alpha: u32) -> u32 {
    let ch = |sh: u32| {
        let (b, t) = ((base >> sh) & 0xFF, (top >> sh) & 0xFF);
        ((t * alpha + b * (255 - alpha) + 127) / 255) << sh
    };
    0xFF00_0000 | ch(16) | ch(8) | ch(0)
}

// --- Datum ---

/// Tage seit 1970-01-01 (H. Hinnant, „days_from_civil“).
pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn days_in_month(y: i64, m: i64) -> i64 {
    match m {
        2 if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn add_month((y, m): (i64, i64), d: i64) -> (i64, i64) {
    let k = y * 12 + (m - 1) + d;
    (k.div_euclid(12), k.rem_euclid(12) + 1)
}

/// `TT.MM.JJJJ` oder `JJJJ-MM-TT` → `JJJJMMTT` (gültiges Datum).
pub fn parse_date(s: &str) -> Option<i64> {
    let s = s.trim();
    let num = |p: &str| -> Option<i64> {
        (!p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
            .then(|| p.parse().ok())
            .flatten()
    };
    let (y, m, d) = if let Some((a, rest)) = s.split_once('.') {
        let (b, c) = rest.split_once('.')?;
        (num(c)?, num(b)?, num(a)?)
    } else {
        let mut it = s.splitn(3, '-');
        let (a, b, c) = (it.next()?, it.next()?, it.next()?);
        if a.len() != 4 {
            return None;
        }
        (num(a)?, num(b)?, num(c)?)
    };
    ((1..=9999).contains(&y) && (1..=12).contains(&m) && d >= 1 && d <= days_in_month(y, m))
        .then_some(y * 10_000 + m * 100 + d)
}

/// `JJJJMMTT` in der Schreibweise der Sprache.
pub fn format_date(d: i64, lang: Lang) -> String {
    let (y, m, day) = (d / 10_000, d / 100 % 100, d % 100);
    match lang {
        Lang::De => format!("{day:02}.{m:02}.{y:04}"),
        Lang::En => format!("{y:04}-{m:02}-{day:02}"),
    }
}

/// Heute in Ortszeit als `JJJJMMTT` – wie die Spalte „Zuletzt gespielt“ (Antwort 549).
pub fn today() -> i64 {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    let local = secs + crate::skinwin::mlwin::local_offset(secs);
    ymd_of_days(local.div_euclid(86_400))
}

fn ymd_of_days(days: i64) -> i64 {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    y * 10_000 + m * 100 + d
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn look() -> MenuLook {
        MenuLook::fallback(Default::default())
    }

    fn m() -> KeyModifiers {
        KeyModifiers::default()
    }

    fn typed(p: &mut FilterPane, s: &str) {
        for ch in s.chars() {
            let t = ch.to_string();
            p.key(None, Some(&t), m());
        }
    }

    fn center(r: Rect) -> (i32, i32) {
        (r.x + r.w / 2, r.y + r.h / 2)
    }

    fn click(p: &mut FilterPane, (x, y): (i32, i32)) -> Action {
        p.pointer(PointerEvent::Pressed(x, y, PointerButton::Left))
    }

    fn text_pane() -> FilterPane {
        let vals: Vec<String> = ["Granite", "Rapids", "grand", "Delta", "", "Gravel"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        FilterPane::text(look(), 2, &vals, &LibraryTextFilter::default())
    }

    /// Vorschläge: enthält, ohne Groß-/Kleinschreibung, höchstens zehn; ↓ + Eingabe nimmt
    /// den Vorschlag, Eingabe ohne Wahl den Text als „enthält“; ✕ entfernt; OK liefert den
    /// Filter (getippter Rest als „enthält“).
    #[test]
    fn text_filter_completion_and_entries() {
        let mut p = text_pane();
        assert!(p.all());
        typed(&mut p, "GRA");
        assert_eq!(p.suggestion_texts(), ["grand", "Granite", "Gravel"]);
        p.key(Some(Key::Down), None, m());
        p.key(Some(Key::Down), None, m());
        assert_eq!(p.sel, Some(1));
        p.key(Some(Key::Enter), None, m());
        assert_eq!(p.text.values, ["Granite"]);
        assert!(p.edit.text.is_empty());
        assert!(p.suggestions.is_empty());
        // schon gewählt: kein Vorschlag mehr
        typed(&mut p, "gran");
        assert_eq!(p.suggestion_texts(), ["grand"]);
        // Klick auf den Vorschlag
        let r = Rect::new(PAD, SUGG_Y, 10, ROW_H);
        click(&mut p, center(r));
        assert_eq!(p.text.values, ["Granite", "grand"]);
        // Eingabe ohne Wahl: „enthält“
        typed(&mut p, "pid");
        p.key(Some(Key::Enter), None, m());
        assert_eq!(p.text.contains, ["pid"]);
        assert_eq!(p.entries().len(), 3);
        assert!(!p.all());
        // ✕ des ersten Eintrags
        let (_, _, x) = p.list_rows()[0];
        click(&mut p, center(x));
        assert_eq!(p.text.values, ["grand"]);
        // „(leer)“ an
        let [_, (_, e)] = p.fixed_rows();
        click(&mut p, center(e));
        assert!(p.text.empty);
        typed(&mut p, "elt");
        assert_eq!(p.key(Some(Key::Enter), None, m()), Action::Redraw);
        // Eingabe bei leerem Feld = OK
        let Action::Apply(2, Filter::Text(f)) = p.key(Some(Key::Enter), None, m()) else {
            panic!()
        };
        assert_eq!(f.contains, ["pid", "elt"]);
        assert!(f.empty);
        // OK nimmt getippten Rest als „enthält“
        typed(&mut p, "ra");
        let Action::Apply(2, Filter::Text(f)) = p.activate(Target::Ok) else {
            panic!()
        };
        assert_eq!(f.contains, ["pid", "elt", "ra"]);
        // „alle“ leert alles
        let [(_, all), _] = p.fixed_rows();
        click(&mut p, center(all));
        assert!(p.all());
        assert_eq!(p.key(Some(Key::Escape), None, m()), Action::Close);
        assert!(p.render().is_some());
    }

    /// Höchstens zehn Vorschläge.
    #[test]
    fn at_most_ten_suggestions() {
        let vals: Vec<String> = (0..30).map(|k| format!("Song {k:02}")).collect();
        let mut p = FilterPane::text(look(), 2, &vals, &LibraryTextFilter::default());
        typed(&mut p, "song");
        assert_eq!(p.suggestions.len(), SUGGESTIONS);
    }

    /// Leistung (§3c): 10 000 Titel – jeder Tastendruck samt Vorschlägen und Neuzeichnen
    /// bleibt flüssig.
    #[test]
    fn completion_fast_with_10000_titles() {
        let vals: Vec<String> = (0..10_000)
            .map(|k| format!("Titel Nummer {k:05} von Interpret {}", k % 97))
            .collect();
        let t = Instant::now();
        let mut p = FilterPane::text(look(), 2, &vals, &LibraryTextFilter::default());
        let open = t.elapsed();
        let mut worst = Duration::ZERO;
        for ch in "nummer 0999".chars() {
            let t = Instant::now();
            p.key(None, Some(&ch.to_string()), m());
            p.render().unwrap();
            worst = worst.max(t.elapsed());
        }
        let got = p.suggestion_texts();
        assert_eq!(got.len(), SUGGESTIONS);
        assert!(
            got.iter().all(|t| t.starts_with("Titel Nummer 0999")),
            "{got:?}"
        );
        // auch im Debug-Build unter einer Zehntelsekunde je Taste
        assert!(
            worst < Duration::from_millis(100),
            "langsamste Taste {worst:?}"
        );
        assert!(open < Duration::from_millis(500), "Öffnen {open:?}");
    }

    /// Jahr: nur Ziffern, ↑/↓ und Mausrad ±1, leere Felder offen, vertauschte Grenzen
    /// werden geordnet, ungültige gemeldet.
    #[test]
    fn year_range() {
        let mut p = FilterPane::range(
            look(),
            6,
            Kind::Year,
            &LibraryRangeFilter::default(),
            20261226,
        );
        assert!(p.all());
        typed(&mut p, "19x99");
        assert_eq!(p.edit.text, "1999");
        p.key(Some(Key::Up), None, m());
        assert_eq!(p.edit.text, "2000");
        p.key(Some(Key::Tab), None, m());
        assert_eq!(p.focus, 1);
        p.key(Some(Key::Down), None, m());
        assert_eq!(p.to.text, "2026", "leer: das laufende Jahr");
        let f = p.field_rect(1);
        p.pointer(PointerEvent::Wheel(f.x + 5, f.y + 5, 1.0));
        assert_eq!(p.to.text, "2027");
        let Action::Apply(6, Filter::Range(r)) = p.key(Some(Key::Enter), None, m()) else {
            panic!()
        };
        assert_eq!((r.from, r.to, r.empty), (Some(2000), Some(2027), false));
        // vertauscht, nur „bis“ leer
        p.edit = TextEdit::new("2010", false);
        p.to = TextEdit::new("1990", false);
        let Action::Apply(_, Filter::Range(r)) = p.activate(Target::Ok) else {
            panic!()
        };
        assert_eq!((r.from, r.to), (Some(1990), Some(2010)));
        p.to = TextEdit::default();
        let Action::Apply(_, Filter::Range(r)) = p.activate(Target::Ok) else {
            panic!()
        };
        assert_eq!((r.from, r.to), (Some(2010), None));
        p.edit = TextEdit::new("99", false);
        assert_eq!(p.activate(Target::Ok), Action::Redraw);
        assert!(p.message.is_some());
        p.activate(Target::Empty);
        p.activate(Target::All);
        assert!(p.all() && !p.empty);
        assert!(p.render().is_some());
    }

    /// Datum: beide Schreibweisen, Kalender blättert und setzt „von“, dann „bis“.
    #[test]
    fn date_range_with_calendar() {
        assert_eq!(parse_date("24.12.2026"), Some(20261224));
        assert_eq!(parse_date("2026-02-29"), None);
        assert_eq!(parse_date("2024-02-29"), Some(20240229));
        assert_eq!(parse_date("31.04.2026"), None);
        assert_eq!(format_date(20260105, Lang::De), "05.01.2026");
        assert_eq!(format_date(20260105, Lang::En), "2026-01-05");
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(ymd_of_days(days_from_civil(2026, 12, 26)), 20261226);
        let mut p = FilterPane::range(
            look(),
            11,
            Kind::Date,
            &LibraryRangeFilter::default(),
            20261226,
        );
        p.lang = Lang::De;
        assert_eq!(p.month, (2026, 12));
        // 1. Dezember 2026 ist ein Dienstag: zweite Spalte der ersten Zeile
        let days = p.cal_days();
        assert_eq!(days[0].0, 20261201);
        assert_eq!(days[0].1.x, PAD + p.cal_cell_w());
        let [(_, prev), (_, next)] = p.cal_head();
        click(&mut p, center(prev));
        assert_eq!(p.month, (2026, 11));
        click(&mut p, center(next));
        click(&mut p, center(next));
        assert_eq!(p.month, (2027, 1));
        click(&mut p, center(prev));
        let d3 = p.cal_days()[2].1;
        click(&mut p, center(d3));
        assert_eq!(p.edit.text, "03.12.2026");
        assert_eq!(p.focus, 1);
        let d20 = p.cal_days()[19].1;
        click(&mut p, center(d20));
        assert_eq!(p.to.text, "20.12.2026");
        let Action::Apply(11, Filter::Range(r)) = p.activate(Target::Ok) else {
            panic!()
        };
        assert_eq!((r.from, r.to), (Some(20261203), Some(20261220)));
        // englische Schreibweise wird auch angenommen
        p.edit = TextEdit::new("2026-12-01", false);
        let Action::Apply(_, Filter::Range(r)) = p.activate(Target::Ok) else {
            panic!()
        };
        assert_eq!(r.from, Some(20261201));
        assert!(p.render().is_some());
        // Wiederöffnen zeigt den Monat von „von“
        let q = FilterPane::range(look(), 11, Kind::Date, &r, 20261226);
        assert_eq!(q.month, (2026, 12));
    }

    /// `skin-library.md` §3d: Mit Farben der Filterliste des Skins (`MLTable` ›
    /// `StyleFilterBox`) nutzt der Dialog deren Hintergrund, Zeilen, Hover, Auswahl und
    /// Schrift; ohne sie die bisherigen Farben.
    #[test]
    fn skin_filter_box_colors() {
        const BG: u32 = 0xFF20_2428;
        const ROW: u32 = 0xFF30_3438;
        const HOVER: u32 = 0xFFED_A559;
        const TEXT: u32 = 0xFFE0_E0E0;
        let px = |s: &Surface, x: i32, y: i32| {
            let rgba = s.to_rgba();
            let k = (y as usize * s.width() as usize + x as usize) * 4;
            0xFF00_0000
                | u32::from(rgba[k]) << 16
                | u32::from(rgba[k + 1]) << 8
                | u32::from(rgba[k + 2])
        };
        let row_y = |k: i32| SUGG_Y + k * ROW_H + ROW_H / 2;
        let x = TEXT_SIZE.0 as i32 - PAD - 6;
        let shot = |p: &mut FilterPane| {
            typed(p, "gra");
            p.pointer(PointerEvent::Moved(x, row_y(1)));
            p.render().unwrap()
        };
        // ohne Skin-Farben: eigene
        let mut plain = text_pane();
        let before = plain.palette.clone();
        let s = shot(&mut plain);
        assert_ne!(px(&s, x, row_y(1)), HOVER);
        assert_eq!(px(&s, x, row_y(0)), before.field);
        // mit
        let mut p = text_pane();
        p.set_skin_colors(Some(FilterBoxColors {
            background: Some(BG),
            rows: [Some(ROW), None],
            hover: Some(HOVER),
            text: Some(TEXT),
            ..Default::default()
        }));
        assert_eq!(
            (p.palette.bg, p.palette.field, p.palette.fg),
            (BG, BG, TEXT)
        );
        assert_eq!(p.palette.select, blend(BG, TEXT, 0x50));
        assert_eq!(p.style(false).color, TEXT);
        let s = shot(&mut p);
        assert_eq!(
            px(&s, x, row_y(0)),
            ROW,
            "Zeile im Wechsel (RowColor2 fehlt: RowColor1)"
        );
        assert_eq!(px(&s, x, row_y(1)), HOVER, "Zeile unter der Maus");
        // gewählter Vorschlag: Auswahlfarbe
        p.key(Some(Key::Down), None, m());
        p.pointer(PointerEvent::Moved(1, 1));
        let s = p.render().unwrap();
        assert_eq!(px(&s, x, row_y(0)), blend(BG, TEXT, 0x50));
        // Skinwechsel ohne Farben: wieder die eigenen
        p.set_skin_colors(None);
        assert_eq!(p.palette.bg, before.bg);
        assert_eq!(p.palette.select, before.select);
    }

    /// BUG-136 (Durchsicht der eigenen Dialoge): Filterliste mit Bildlaufleiste, wenn sie
    /// mehr Einträge hat als Platz; die ✕ rücken vor die Leiste.
    #[test]
    fn filter_list_has_scrollbar() {
        let vals: Vec<String> = (0..40).map(|k| format!("Wert {k}")).collect();
        let f = LibraryTextFilter {
            values: vals.clone(),
            ..LibraryTextFilter::default()
        };
        let mut p = FilterPane::text(look(), 2, &vals, &f);
        let (view, cap) = (p.list_view(), p.list_capacity());
        let (track, _) = jam_ui::listbar::geometry(view, 0, cap, 40).unwrap();
        let (_, _, x) = p.list_rows()[0];
        assert!(x.right() <= track.x, "✕ vor der Leiste");
        crate::listbar_check::exercise(view, cap, 40, &mut |e| {
            if let Some(e) = e {
                p.pointer(e);
            }
            p.list_scroll
        });
        assert_eq!(p.entries().len(), 40, "Leiste entfernt keinen Eintrag");
    }
}
