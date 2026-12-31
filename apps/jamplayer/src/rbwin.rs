//! Fenster „Radio-Browser“ (Y3b, JamPlayer-Festlegung; Rückfragen 299 ff.) im Stil der
//! Einstellungen und des Konverters.
//!
//! **Oben:** Umschalter „Suche / Beliebt / Bestbewertet / Favoriten“; bei „Suche“ das Suchfeld
//! (Teil des Namens, Eingabe sucht) und die Filter Genre, Land und Sprache als Auswahl
//! „‹ Wert ›“ aus den Listen des Dienstes (nach Senderzahl, „Alle“ = kein Filter).
//!
//! **Liste:** je Sender Logo, Name (★ = Favorit) und darunter Land, Codec/Bitrate und Tags;
//! Mausrad und ↑/↓ blättern, Doppelklick bzw. Eingabe spielt. Darunter Stand bzw. Meldung
//! und „Mehr laden“ (nächste Seite), die Einstellung „Abrufe für Beliebtheitsstatistik
//! melden“ mit Datenschutzhinweis und die Knöpfe „Abspielen“, „Zur Playlist ‚Radio‘“,
//! „Favorit“ und „Schließen“.

use std::collections::HashMap;
use std::sync::Arc;

use jam_net::radiobrowser::{Category, Station, PAGE};
use jam_render::window::{Key, KeyModifiers, PointerButton, PointerEvent};
use jam_render::{Pargb, Rect, ScaledImage, Surface};
use jam_session::settings::RadioFavorite;
use jam_skin_engine::menu::MenuLook;
use jam_skin_engine::text::{self, HAlign};

use crate::i18n::{tr, trf};
use crate::infowin::{field_box, outline, palette, Palette};
use crate::msgwin::{choice, draw_text, foot_line, frame, measure, style, ARROW_W, FOOT_H, HEAD_H};
use crate::rbrowser::station_of;
use crate::textedit::TextEdit;
use jam_ui::{ui_button, Interact};

/// Schlüssel des Fensters (weitere Fenster).
pub const RB_KEY: u64 = 15;
/// Größe des Fensters.
pub const RB_SIZE: (u32, u32) = (640, 540);
/// Abstand zum Hauptfenster beim ersten Öffnen.
pub const RB_OFFSET: (i32, i32) = (50, 30);

const PAD: i32 = 12;
const TAB_Y: i32 = HEAD_H + 10;
const TAB_W: i32 = 120;
const CTRL_H: i32 = 22;
const SEARCH_Y: i32 = TAB_Y + 34;
const FILTER_Y: i32 = SEARCH_Y + 30;
const SEARCH_BTN_W: i32 = 100;
/// Zeilenhöhe der Ergebnisliste
pub const ROW_H: i32 = 44;
const LOGO: i32 = 36;
const MORE_W: i32 = 120;
const FOOT_BTN: (i32, i32) = (146, 24);

/// Umschalter oben.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Search,
    Popular,
    Top,
    Favorites,
}

impl Tab {
    pub const ALL: [Tab; 4] = [Tab::Search, Tab::Popular, Tab::Top, Tab::Favorites];

    /// Nummer (0–3).
    pub fn index(self) -> usize {
        self as usize
    }

    fn label(self) -> &'static str {
        match self {
            Tab::Search => tr("rb.tab.search"),
            Tab::Popular => tr("rb.tab.popular"),
            Tab::Top => tr("rb.tab.top"),
            Tab::Favorites => tr("rb.tab.favorites"),
        }
    }
}

/// Getroffene Stelle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Tab(Tab),
    Search,
    SearchButton,
    FilterPrev(usize),
    FilterNext(usize),
    Row(usize),
    More,
    ReportClicks,
    /// Fußleiste: Abspielen, Zur Playlist, Favorit, Schließen
    Button(u8),
}

/// Ergebnis einer Bedienung.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    None,
    Redraw,
    Drag,
    Close,
    /// Liste laden: neu (`append = false`) bzw. nächste Seite; bei Favoriten: auffrischen
    Load {
        tab: Tab,
        append: bool,
    },
    Play(Station),
    AddToRadio(Station),
    ToggleFavorite(Station),
    ReportClicks(bool),
}

/// Zustand des Fensters.
pub struct RbPane {
    pub look: MenuLook,
    pub palette: Palette,
    pub pos: Option<(i32, i32)>,
    pub generation: u64,
    /// D0c: Hover/gedrückt der Bedienelemente
    pub ui: Interact,
    pub tab: Tab,
    pub edit: TextEdit,
    pub editing: bool,
    /// Listen der Filter (Genre, Land, Sprache)
    pub filters: [Vec<Category>; 3],
    /// gewählter Eintrag je Filter (0 = Alle, sonst Index + 1)
    pub filter_sel: [usize; 3],
    /// Ergebnisse von Suche, Beliebt, Bestbewertet
    pub lists: [Vec<Station>; 3],
    /// weitere Seite möglich
    pub more: [bool; 3],
    pub loaded: [bool; 3],
    pub favorites: Vec<RadioFavorite>,
    pub selected: [Option<usize>; 4],
    pub scroll: [usize; 4],
    /// BUG-136: Bildlaufleiste der Ergebnisliste
    pub bar: jam_ui::listbar::ListBar,
    /// Anfrage läuft (je Reiter)
    pub loading: [bool; 4],
    /// letzte Meldung (Fehler oder Hinweis)
    pub note: Option<(String, bool)>,
    pub report_clicks: bool,
    /// Logos (Logo-Adresse → Bild; `None` = keins)
    pub logos: HashMap<String, Option<Arc<ScaledImage>>>,
}

impl RbPane {
    pub fn open(look: MenuLook, favorites: Vec<RadioFavorite>, report_clicks: bool) -> RbPane {
        let (palette, look) = palette(&look);
        RbPane {
            look,
            palette,
            pos: None,
            generation: 0,
            ui: Interact::default(),
            tab: Tab::Search,
            edit: TextEdit::new("", false),
            editing: true,
            filters: Default::default(),
            filter_sel: [0; 3],
            lists: Default::default(),
            more: [false; 3],
            loaded: [false; 3],
            favorites,
            selected: [None; 4],
            scroll: [0; 4],
            bar: jam_ui::listbar::ListBar::default(),
            loading: [false; 4],
            note: None,
            report_clicks,
            logos: HashMap::new(),
        }
    }

    pub fn set_look(&mut self, look: MenuLook) {
        let (p, l) = palette(&look);
        self.palette = p;
        self.look = l;
        self.generation += 1;
    }

    /// Einträge des gezeigten Reiters.
    pub fn items(&self) -> Vec<Station> {
        match self.tab {
            Tab::Favorites => self.favorites.iter().map(station_of).collect(),
            t => self.lists[t.index()].clone(),
        }
    }

    fn count(&self) -> usize {
        match self.tab {
            Tab::Favorites => self.favorites.len(),
            t => self.lists[t.index()].len(),
        }
    }

    /// Gewählter Sender.
    pub fn selected_station(&self) -> Option<Station> {
        let k = self.selected[self.tab.index()]?;
        match self.tab {
            Tab::Favorites => self.favorites.get(k).map(station_of),
            t => self.lists[t.index()].get(k).cloned(),
        }
    }

    /// Suchtext.
    pub fn search_text(&self) -> &str {
        self.edit.text.trim()
    }

    /// Gewählter Filter (Genre, Land, Sprache) oder `None` = Alle.
    pub fn filter(&self, k: usize) -> Option<&Category> {
        self.filter_sel[k]
            .checked_sub(1)
            .and_then(|i| self.filters[k].get(i))
    }

    /// Ergebnis einer Abfrage übernehmen.
    pub fn set_stations(&mut self, tab: Tab, append: bool, r: Result<Vec<Station>, String>) {
        let i = tab.index();
        self.loading[i] = false;
        self.generation += 1;
        match r {
            Ok(v) => {
                self.more[i] = v.len() >= PAGE as usize;
                if append {
                    let have: Vec<String> = self.lists[i]
                        .iter()
                        .map(|s| s.stationuuid.clone())
                        .collect();
                    self.lists[i].extend(v.into_iter().filter(|s| !have.contains(&s.stationuuid)));
                } else {
                    self.lists[i] = v;
                    self.selected[i] = None;
                    self.scroll[i] = 0;
                }
                self.loaded[i] = true;
                self.note = None;
            }
            Err(e) => {
                self.note = Some((trf("rb.offline", &[("error", &e)]), true));
            }
        }
    }

    /// Liste eines Filters übernehmen (die Wahl bleibt, soweit der Eintrag noch da ist).
    pub fn set_filter(&mut self, k: usize, list: Vec<Category>) {
        let old = self.filter(k).map(|c| c.name.clone());
        self.filter_sel[k] = old
            .and_then(|n| list.iter().position(|c| c.name == n))
            .map_or(0, |i| i + 1);
        self.filters[k] = list;
        self.generation += 1;
    }

    /// Hinweis zeigen (kein Fehler).
    pub fn set_note(&mut self, text: String, error: bool) {
        self.note = Some((text, error));
        self.generation += 1;
    }

    /// Rechteck der Liste.
    pub fn list_rect(&self, size: (u32, u32)) -> Rect {
        let top = if self.tab == Tab::Search {
            FILTER_Y + CTRL_H + 10
        } else {
            SEARCH_Y
        };
        let bottom = size.1 as i32 - FOOT_H - 62;
        Rect::new(PAD, top, size.0 as i32 - 2 * PAD, bottom - top)
    }

    fn visible_rows(&self, size: (u32, u32)) -> usize {
        (self.list_rect(size).h / ROW_H).max(1) as usize
    }

    fn tab_rect(t: Tab) -> Rect {
        Rect::new(PAD + t.index() as i32 * (TAB_W + 6), TAB_Y, TAB_W, 24)
    }

    fn search_rect(size: (u32, u32)) -> Rect {
        Rect::new(
            PAD,
            SEARCH_Y,
            size.0 as i32 - 2 * PAD - SEARCH_BTN_W - 8,
            CTRL_H,
        )
    }

    fn search_button(size: (u32, u32)) -> Rect {
        Rect::new(
            size.0 as i32 - PAD - SEARCH_BTN_W,
            SEARCH_Y,
            SEARCH_BTN_W,
            CTRL_H,
        )
    }

    fn filter_rect(k: usize, size: (u32, u32)) -> Rect {
        let w = (size.0 as i32 - 2 * PAD - 16) / 3;
        Rect::new(PAD + k as i32 * (w + 8), FILTER_Y, w, CTRL_H)
    }

    fn status_y(size: (u32, u32)) -> i32 {
        size.1 as i32 - FOOT_H - 56
    }

    fn more_rect(size: (u32, u32)) -> Rect {
        Rect::new(
            size.0 as i32 - PAD - MORE_W,
            Self::status_y(size),
            MORE_W,
            CTRL_H,
        )
    }

    fn report_rect(size: (u32, u32)) -> Rect {
        Rect::new(
            PAD,
            size.1 as i32 - FOOT_H - 28,
            size.0 as i32 - 2 * PAD,
            22,
        )
    }

    fn foot_buttons(size: (u32, u32)) -> [Rect; 4] {
        let y = size.1 as i32 - FOOT_H + (FOOT_H - FOOT_BTN.1) / 2;
        std::array::from_fn(|k| {
            Rect::new(PAD + k as i32 * (FOOT_BTN.0 + 8), y, FOOT_BTN.0, FOOT_BTN.1)
        })
    }

    fn more_enabled(&self) -> bool {
        self.tab != Tab::Favorites && self.more[self.tab.index()] && !self.loading[self.tab.index()]
    }

    /// Ziel an `(x, y)`.
    pub fn hit(&self, x: i32, y: i32, size: (u32, u32)) -> Option<Target> {
        let inside = |r: Rect| r.contains(x, y);
        for t in Tab::ALL {
            if inside(Self::tab_rect(t)) {
                return Some(Target::Tab(t));
            }
        }
        if self.tab == Tab::Search {
            if inside(Self::search_rect(size)) {
                return Some(Target::Search);
            }
            if inside(Self::search_button(size)) {
                return Some(Target::SearchButton);
            }
            for k in 0..3 {
                let r = Self::filter_rect(k, size);
                if inside(Rect::new(r.x, r.y, ARROW_W, r.h)) {
                    return Some(Target::FilterPrev(k));
                }
                if inside(Rect::new(r.right() - ARROW_W, r.y, ARROW_W, r.h)) {
                    return Some(Target::FilterNext(k));
                }
            }
        }
        let l = self.list_rect(size);
        if inside(l) {
            let k = self.scroll[self.tab.index()] + ((y - l.y) / ROW_H) as usize;
            return (k < self.count()).then_some(Target::Row(k));
        }
        if inside(Self::more_rect(size)) {
            return Some(Target::More);
        }
        let r = Self::report_rect(size);
        if inside(Rect::new(r.x, r.y, 24 + self.report_label_w(), r.h)) {
            return Some(Target::ReportClicks);
        }
        for (k, r) in Self::foot_buttons(size).into_iter().enumerate() {
            if inside(r) {
                return Some(Target::Button(k as u8));
            }
        }
        None
    }

    fn report_label_w(&self) -> i32 {
        measure(&self.look, &style(&self.look, false), tr("rb.report"))
    }

    /// Mitte eines Ziels (Tests).
    #[cfg(test)]
    pub fn target_center(&self, t: Target, size: (u32, u32)) -> Option<(i32, i32)> {
        let c = |r: Rect| Some((r.x + r.w / 2, r.y + r.h / 2));
        match t {
            Target::Tab(t) => c(Self::tab_rect(t)),
            Target::Search => c(Self::search_rect(size)),
            Target::SearchButton => c(Self::search_button(size)),
            Target::FilterPrev(k) => {
                let r = Self::filter_rect(k, size);
                Some((r.x + ARROW_W / 2, r.y + r.h / 2))
            }
            Target::FilterNext(k) => {
                let r = Self::filter_rect(k, size);
                Some((r.right() - ARROW_W / 2, r.y + r.h / 2))
            }
            Target::Row(k) => {
                let l = self.list_rect(size);
                let v = k.checked_sub(self.scroll[self.tab.index()])? as i32;
                (v < l.h / ROW_H).then(|| (l.x + l.w / 2, l.y + v * ROW_H + ROW_H / 2))
            }
            Target::More => c(Self::more_rect(size)),
            Target::ReportClicks => {
                let r = Self::report_rect(size);
                Some((r.x + 7, r.y + r.h / 2))
            }
            Target::Button(k) => Self::foot_buttons(size)
                .get(k as usize)
                .copied()
                .and_then(c),
        }
    }

    fn search(&mut self) -> Action {
        self.tab = Tab::Search;
        self.loading[0] = true;
        self.generation += 1;
        Action::Load {
            tab: Tab::Search,
            append: false,
        }
    }

    fn switch(&mut self, t: Tab) -> Action {
        self.generation += 1;
        self.tab = t;
        self.editing = t == Tab::Search && self.editing;
        match t {
            Tab::Favorites => Action::Load {
                tab: t,
                append: false,
            },
            Tab::Popular | Tab::Top if !self.loaded[t.index()] => {
                self.loading[t.index()] = true;
                Action::Load {
                    tab: t,
                    append: false,
                }
            }
            _ => Action::Redraw,
        }
    }

    fn step_filter(&mut self, k: usize, dir: i32) -> Action {
        let n = self.filters[k].len() as i32 + 1;
        self.filter_sel[k] = (self.filter_sel[k] as i32 + dir).rem_euclid(n) as usize;
        self.search()
    }

    fn select(&mut self, k: usize, size: (u32, u32)) {
        let i = self.tab.index();
        let n = self.count();
        if n == 0 {
            return;
        }
        let k = k.min(n - 1);
        self.selected[i] = Some(k);
        let v = self.visible_rows(size);
        if k < self.scroll[i] {
            self.scroll[i] = k;
        } else if k >= self.scroll[i] + v {
            self.scroll[i] = k + 1 - v;
        }
        self.generation += 1;
    }

    fn scroll_by(&mut self, d: i32, size: (u32, u32)) -> Action {
        let i = self.tab.index();
        let max = self.count().saturating_sub(self.visible_rows(size));
        let s = (self.scroll[i] as i32 + d).clamp(0, max as i32) as usize;
        if s == self.scroll[i] {
            return Action::None;
        }
        self.scroll[i] = s;
        self.generation += 1;
        Action::Redraw
    }

    fn with_selected(&self, f: fn(Station) -> Action) -> Action {
        self.selected_station().map_or(Action::None, f)
    }

    /// Ziel bedienen.
    pub fn activate(&mut self, t: Target) -> Action {
        if t != Target::Search && self.editing {
            self.editing = false;
            self.generation += 1;
        }
        match t {
            Target::Tab(tab) => self.switch(tab),
            Target::Search => {
                self.editing = true;
                self.generation += 1;
                Action::Redraw
            }
            Target::SearchButton => self.search(),
            Target::FilterPrev(k) => self.step_filter(k, -1),
            Target::FilterNext(k) => self.step_filter(k, 1),
            Target::Row(k) => {
                self.select(k, RB_SIZE);
                Action::Redraw
            }
            Target::More if self.more_enabled() => {
                self.loading[self.tab.index()] = true;
                self.generation += 1;
                Action::Load {
                    tab: self.tab,
                    append: true,
                }
            }
            Target::More => Action::Redraw,
            Target::ReportClicks => {
                self.report_clicks = !self.report_clicks;
                self.generation += 1;
                Action::ReportClicks(self.report_clicks)
            }
            Target::Button(0) => self.with_selected(Action::Play),
            Target::Button(1) => self.with_selected(Action::AddToRadio),
            Target::Button(2) => self.with_selected(Action::ToggleFavorite),
            Target::Button(_) => Action::Close,
        }
    }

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
        // BUG-136: Bildlaufleiste der Liste (Mausrad, Ziehen, Klick in die Bahn)
        let i = self.tab.index();
        let (l, rows, n) = (self.list_rect(size), self.visible_rows(size), self.count());
        let was = self.bar.dragging();
        if let Some(first) = self.bar.pointer(&ev, l, self.scroll[i], rows, n) {
            if first != self.scroll[i] || was != self.bar.dragging() {
                self.scroll[i] = first;
                self.generation += 1;
                return Action::Redraw;
            }
            return Action::None;
        }
        match ev {
            PointerEvent::Pressed(x, y, PointerButton::Left) => match self.hit(x, y, size) {
                Some(t) => self.activate(t),
                None if y < HEAD_H => Action::Drag,
                None if self.editing => {
                    self.editing = false;
                    self.generation += 1;
                    Action::Redraw
                }
                None => Action::None,
            },
            PointerEvent::DoubleClicked(x, y) => match self.hit(x, y, size) {
                Some(Target::Row(k)) => {
                    self.select(k, size);
                    self.with_selected(Action::Play)
                }
                _ => Action::None,
            },
            PointerEvent::Wheel(x, y, d) => {
                let steps = if d > 0.0 { -1 } else { 1 };
                match self.hit(x, y, size) {
                    Some(Target::FilterPrev(k) | Target::FilterNext(k)) => {
                        self.step_filter(k, steps)
                    }
                    _ if self.list_rect(size).contains(x, y) => self.scroll_by(steps * 3, size),
                    _ => Action::None,
                }
            }
            _ => Action::None,
        }
    }

    /// Taste: Suchfeld bearbeiten; sonst ↑/↓ wählen, Eingabe spielt, Escape schließt.
    pub fn key(&mut self, k: Option<Key>, text: Option<&str>, m: KeyModifiers) -> Action {
        let size = RB_SIZE;
        if self.editing {
            match k {
                Some(Key::Escape) => {
                    self.editing = false;
                    self.generation += 1;
                    return Action::Redraw;
                }
                Some(Key::Enter) => {
                    self.editing = false;
                    return self.search();
                }
                Some(Key::Down) if self.count() > 0 => {
                    self.editing = false;
                    self.select(0, size);
                    return Action::Redraw;
                }
                _ => {}
            }
            let e = &mut self.edit;
            if let (Some(t), false, false) = (text, m.ctrl, m.alt) {
                if t.chars().any(char::is_control) {
                    return Action::None;
                }
                e.insert(t);
            } else {
                match k {
                    Some(Key::Backspace) => e.backspace(),
                    Some(Key::Delete) => e.delete(),
                    Some(Key::Left) => e.left(m.shift),
                    Some(Key::Right) => e.right(m.shift),
                    Some(Key::Home) => e.home(m.shift),
                    Some(Key::End) => e.end(m.shift),
                    Some(Key::Char('a')) if m.ctrl => e.select_all(),
                    _ => return Action::None,
                }
            }
            self.generation += 1;
            return Action::Redraw;
        }
        let cur = self.selected[self.tab.index()];
        let page = self.visible_rows(size);
        match k {
            Some(Key::Escape) => Action::Close,
            Some(Key::Enter) => self.with_selected(Action::Play),
            Some(Key::Down) => {
                self.select(cur.map_or(0, |c| c + 1), size);
                Action::Redraw
            }
            Some(Key::Up) => {
                self.select(cur.map_or(0, |c| c.saturating_sub(1)), size);
                Action::Redraw
            }
            Some(Key::PageDown) => {
                self.select(cur.map_or(0, |c| c + page), size);
                Action::Redraw
            }
            Some(Key::PageUp) => {
                self.select(cur.map_or(0, |c| c.saturating_sub(page)), size);
                Action::Redraw
            }
            Some(Key::Home) => {
                self.select(0, size);
                Action::Redraw
            }
            Some(Key::End) => {
                self.select(usize::MAX, size);
                Action::Redraw
            }
            _ => match text {
                // Tippen springt ins Suchfeld
                Some(t)
                    if self.tab == Tab::Search
                        && !m.ctrl
                        && !m.alt
                        && !t.chars().any(char::is_control) =>
                {
                    self.editing = true;
                    self.edit.insert(t);
                    self.generation += 1;
                    Action::Redraw
                }
                _ => Action::None,
            },
        }
    }

    fn render_input(&self, s: &mut Surface, r: Rect) {
        let c = &self.palette;
        let look = &self.look;
        jam_ui::input_box(s, c, &self.ui, r, true, self.editing);
        let inner = Rect::new(r.x + 4, r.y + 1, r.w - 8, r.h - 2);
        let st = style(look, false);
        let e = &self.edit;
        let caret = measure(look, &st, &e.text[..e.cursor]);
        let scroll = (caret - inner.w + 2).max(0);
        let sel = e.selection().filter(|_| self.editing).map(|(a, b)| {
            let (xa, xb) = (
                measure(look, &st, &e.text[..a]),
                measure(look, &st, &e.text[..b]),
            );
            Rect::new(inner.x + xa - scroll, inner.y + 1, xb - xa, inner.h - 2)
        });
        let clip = inner.intersect(&s.bounds());
        if e.text.is_empty() && !self.editing {
            let mut d = st.clone();
            d.color = c.dim;
            draw_text(s, look, &d, tr("rb.search.hint"), inner);
        } else if !e.text.is_empty() {
            let tr_ = Rect::new(inner.x - scroll, inner.y, inner.w + scroll + 2000, inner.h);
            if let Some(l) = text::layout_text_in(&look.fonts, &st, &e.text, tr_, clip, s.bounds())
            {
                jam_ui::draw_edit_text(s, &l, sel, clip);
            }
        }
        if self.editing {
            s.fill_rect(
                Rect::new(inner.x + caret - scroll, inner.y + 2, 1, inner.h - 4),
                Pargb::from_argb(c.fg),
                &inner,
            );
        }
    }

    fn filter_value(&self, k: usize) -> String {
        let label = [
            tr("rb.filter.tag"),
            tr("rb.filter.country"),
            tr("rb.filter.language"),
        ][k];
        match self.filter(k) {
            Some(c) => format!("{label}: {} ({})", c.name, c.stationcount),
            None => format!("{label}: {}", tr("rb.all")),
        }
    }

    /// Zweite Zeile eines Eintrags: Land · Codec Bitrate · Tags.
    pub fn details(s: &Station) -> String {
        let mut parts = Vec::new();
        if !s.countrycode.is_empty() {
            parts.push(s.countrycode.clone());
        }
        let mut codec = s.codec.clone();
        if s.bitrate > 0 {
            let b = trf("rb.kbps", &[("n", &s.bitrate.to_string())]);
            codec = if codec.is_empty() {
                b
            } else {
                format!("{codec} {b}")
            };
        }
        if s.hls {
            codec = format!("{codec} HLS").trim().to_owned();
        }
        if !codec.is_empty() {
            parts.push(codec);
        }
        let tags = s.tag_list();
        if !tags.is_empty() {
            parts.push(tags.into_iter().take(5).collect::<Vec<_>>().join(", "));
        }
        parts.join(" · ")
    }

    fn render_list(&self, s: &mut Surface, size: (u32, u32)) {
        let c = &self.palette;
        let look = &self.look;
        let l = self.list_rect(size);
        field_box(s, l, c.field, c.border);
        let i = self.tab.index();
        let items = self.items();
        let first = self.scroll[i];
        let rows = self.visible_rows(size);
        let rw = jam_ui::listbar::rows_width(l, rows, items.len());
        for (v, st) in items.iter().enumerate().skip(first).take(rows) {
            let y = l.y + (v - first) as i32 * ROW_H;
            let row = Rect::new(l.x + 1, y + 1, rw - 2, ROW_H - 1);
            let sel = self.selected[i] == Some(v);
            if sel {
                s.fill_rect(row, Pargb::from_argb(c.select), &l);
            }
            let logo = Rect::new(row.x + 4, y + (ROW_H - LOGO) / 2, LOGO, LOGO);
            match self.logos.get(st.favicon.trim()).and_then(Clone::clone) {
                Some(img) => img.draw_fit(s, logo, &l),
                None => outline(s, logo, c.line),
            }
            let tx = logo.right() + 10;
            let tw = row.right() - tx - 6;
            let mut name = style(look, true);
            let mut dim = style(look, false);
            dim.color = c.dim;
            if sel {
                name.color = c.select_fg;
                dim.color = c.select_fg;
            }
            let fav = self.favorites.iter().any(|f| f.uuid == st.stationuuid);
            let title = if fav {
                format!("★ {}", st.name)
            } else {
                st.name.clone()
            };
            draw_text(s, look, &name, &title, Rect::new(tx, y + 3, tw, 19));
            draw_text(
                s,
                look,
                &dim,
                &Self::details(st),
                Rect::new(tx, y + 22, tw, 18),
            );
        }
        self.bar.draw(s, c, l, first, rows, items.len());
        if items.is_empty() && !self.loading[i] {
            let msg = match self.tab {
                Tab::Favorites => tr("rb.no_favorites"),
                Tab::Search if !self.loaded[0] => "",
                _ => tr("rb.empty"),
            };
            let mut st = style(look, false);
            st.color = c.dim;
            st.halign = HAlign::Center;
            draw_text(s, look, &st, msg, Rect::new(l.x, l.y + 10, l.w, 24));
        }
    }

    /// Text der Statuszeile.
    pub fn status_text(&self) -> (String, bool) {
        if self.loading[self.tab.index()] {
            return (tr("rb.loading").to_owned(), false);
        }
        if let Some(n) = &self.note {
            return n.clone();
        }
        let n = self.count();
        if self.tab != Tab::Favorites && !self.loaded[self.tab.index()] {
            return (String::new(), false);
        }
        (trf("rb.count", &[("n", &n.to_string())]), false)
    }

    pub fn render(&self, size: (u32, u32)) -> Option<Surface> {
        self.ui.begin();
        let mut s = Surface::for_ui(size.0, size.1)?;
        let c = &self.palette;
        let look = &self.look;
        let all = s.bounds();
        frame(&mut s, look, c, tr("rb.title"));
        for t in Tab::ALL {
            let r = Self::tab_rect(t);
            let on = t == self.tab;
            ui_button(
                &mut s,
                c,
                &self.ui,
                r,
                if on { c.select } else { c.field },
                true,
            );
            let mut st = style(look, on);
            st.halign = HAlign::Center;
            if on {
                st.color = c.select_fg;
            }
            draw_text(&mut s, look, &st, t.label(), r);
        }
        if self.tab == Tab::Search {
            self.render_input(&mut s, Self::search_rect(size));
            let b = Self::search_button(size);
            ui_button(&mut s, c, &self.ui, b, c.field, true);
            let mut st = style(look, true);
            st.halign = HAlign::Center;
            draw_text(&mut s, look, &st, tr("rb.search"), b);
            for k in 0..3 {
                let on = !self.filters[k].is_empty();
                choice(
                    &mut s,
                    look,
                    c,
                    &self.ui,
                    Self::filter_rect(k, size),
                    &self.filter_value(k),
                    on,
                );
            }
        }
        self.render_list(&mut s, size);
        // Stand und „Mehr laden“
        let (status, error) = self.status_text();
        let mut st = style(look, false);
        if error {
            st.color = c.error;
        }
        let sy = Self::status_y(size);
        draw_text(
            &mut s,
            look,
            &st,
            &status,
            Rect::new(PAD, sy, size.0 as i32 - 3 * PAD - MORE_W, CTRL_H),
        );
        if self.tab != Tab::Favorites {
            let r = Self::more_rect(size);
            ui_button(&mut s, c, &self.ui, r, c.field, true);
            let mut st = style(look, false);
            st.halign = HAlign::Center;
            if !self.more_enabled() {
                st.color = c.dim;
            }
            draw_text(&mut s, look, &st, tr("rb.more"), r);
        }
        // Klickzählung mit Datenschutzhinweis
        let r = Self::report_rect(size);
        let b = Rect::new(r.x, r.y + (r.h - 14) / 2, 14, 14);
        field_box(&mut s, b, c.field, c.border);
        if self.report_clicks {
            s.fill_rect(
                Rect::new(b.x + 3, b.y + 3, 8, 8),
                Pargb::from_argb(c.fg),
                &all,
            );
        }
        let st = style(look, false);
        let lw = self.report_label_w();
        draw_text(
            &mut s,
            look,
            &st,
            tr("rb.report"),
            Rect::new(b.right() + 8, r.y, lw + 4, r.h),
        );
        let mut dim = style(look, false);
        dim.color = c.dim;
        let hx = b.right() + 8 + lw + 10;
        draw_text(
            &mut s,
            look,
            &dim,
            tr("rb.privacy"),
            Rect::new(hx, r.y, r.right() - hx, r.h),
        );
        foot_line(&mut s, c, size);
        let sel = self.selected_station();
        let fav = sel
            .as_ref()
            .is_some_and(|st| self.favorites.iter().any(|f| f.uuid == st.stationuuid));
        let labels = [
            tr("rb.play"),
            tr("rb.add"),
            if fav {
                tr("rb.fav.remove")
            } else {
                tr("rb.fav.add")
            },
            tr("rb.close"),
        ];
        for (k, r) in Self::foot_buttons(size).into_iter().enumerate() {
            ui_button(&mut s, c, &self.ui, r, c.field, true);
            let mut st = style(look, k == 0);
            st.halign = HAlign::Center;
            if k < 3 && sel.is_none() {
                st.color = c.dim;
            }
            draw_text(&mut s, look, &st, labels[k], r);
        }
        Some(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jam_net::radiobrowser::Category;

    fn pane() -> RbPane {
        RbPane::open(MenuLook::fallback(Default::default()), Vec::new(), true)
    }

    fn st(k: usize) -> Station {
        Station {
            stationuuid: format!("u{k}"),
            name: format!("Sender {k}"),
            url: format!("http://127.0.0.1/{k}"),
            codec: "MP3".into(),
            bitrate: 128,
            countrycode: "DE".into(),
            tags: "a,b".into(),
            ..Station::default()
        }
    }

    #[test]
    fn layout_fits_and_hits() {
        let p = pane();
        let size = RB_SIZE;
        let l = p.list_rect(size);
        assert!(l.h >= 6 * ROW_H, "{l:?}");
        let more = RbPane::more_rect(size);
        assert!(more.y >= l.bottom());
        let rep = RbPane::report_rect(size);
        assert!(rep.y >= more.bottom());
        let b = RbPane::foot_buttons(size);
        assert!(b[3].right() <= size.0 as i32 - 8);
        assert!(rep.bottom() <= b[0].y);
        for t in [
            Target::Tab(Tab::Favorites),
            Target::Search,
            Target::SearchButton,
            Target::FilterPrev(2),
            Target::FilterNext(0),
            Target::More,
            Target::ReportClicks,
            Target::Button(3),
        ] {
            let (x, y) = p.target_center(t, size).unwrap();
            assert_eq!(p.hit(x, y, size), Some(t));
        }
        assert!(p.render(size).is_some());
    }

    #[test]
    fn search_paging_selection_and_actions() {
        let mut p = pane();
        let size = RB_SIZE;
        // Tippen und Eingabe: Suche
        for ch in ["j", "a", "z"] {
            p.key(None, Some(ch), KeyModifiers::default());
        }
        assert_eq!(p.search_text(), "jaz");
        assert_eq!(
            p.key(Some(Key::Enter), None, KeyModifiers::default()),
            Action::Load {
                tab: Tab::Search,
                append: false
            }
        );
        assert!(p.loading[0]);
        assert_eq!(p.status_text().0, tr("rb.loading"));
        p.set_stations(Tab::Search, false, Ok((0..PAGE as usize).map(st).collect()));
        assert!(p.more[0]);
        assert_eq!(
            p.activate(Target::More),
            Action::Load {
                tab: Tab::Search,
                append: true
            }
        );
        p.set_stations(Tab::Search, true, Ok((50..60).map(st).collect()));
        assert_eq!(p.items().len(), 60);
        assert!(!p.more[0]);
        assert_eq!(p.activate(Target::More), Action::Redraw);
        // Doppelklick spielt
        let (x, y) = p.target_center(Target::Row(1), size).unwrap();
        assert_eq!(
            p.pointer(PointerEvent::DoubleClicked(x, y), size),
            Action::Play(st(1))
        );
        // ↓ bis außerhalb der Sicht: blättert mit
        for _ in 0..20 {
            p.key(Some(Key::Down), None, KeyModifiers::default());
        }
        assert_eq!(p.selected[0], Some(21));
        assert!(p.scroll[0] > 0);
        assert_eq!(p.activate(Target::Button(1)), Action::AddToRadio(st(21)));
        assert_eq!(
            p.activate(Target::Button(2)),
            Action::ToggleFavorite(st(21))
        );
        assert_eq!(
            p.activate(Target::ReportClicks),
            Action::ReportClicks(false)
        );
        assert_eq!(p.activate(Target::Button(3)), Action::Close);
        // Fehler: klare Meldung, Liste bleibt
        p.set_stations(Tab::Search, false, Err("aus".into()));
        let (text, err) = p.status_text();
        assert!(err && text.contains("aus"), "{text}");
        assert_eq!(p.items().len(), 60);
        assert!(p.render(size).is_some());
    }

    #[test]
    fn tabs_filters_and_favorites() {
        let mut p = pane();
        assert_eq!(
            p.activate(Target::Tab(Tab::Popular)),
            Action::Load {
                tab: Tab::Popular,
                append: false
            }
        );
        p.set_stations(Tab::Popular, false, Ok(vec![st(1)]));
        p.activate(Target::Tab(Tab::Search));
        assert_eq!(p.activate(Target::Tab(Tab::Popular)), Action::Redraw);
        p.activate(Target::Tab(Tab::Search));
        p.set_filter(
            0,
            vec![
                Category {
                    name: "rock".into(),
                    stationcount: 9,
                    code: String::new(),
                },
                Category {
                    name: "pop".into(),
                    stationcount: 3,
                    code: String::new(),
                },
            ],
        );
        assert_eq!(
            p.activate(Target::FilterNext(0)),
            Action::Load {
                tab: Tab::Search,
                append: false
            }
        );
        assert_eq!(p.filter(0).unwrap().name, "rock");
        p.activate(Target::FilterPrev(0));
        p.activate(Target::FilterPrev(0));
        assert_eq!(p.filter(0).unwrap().name, "pop");
        p.activate(Target::FilterNext(0));
        assert!(p.filter(0).is_none());
        // Favoriten ohne Netz
        p.favorites = vec![crate::rbrowser::favorite_of(&st(4))];
        p.activate(Target::Tab(Tab::Favorites));
        assert_eq!(p.items()[0].name, "Sender 4");
        assert_eq!(p.status_text().0, trf("rb.count", &[("n", "1")]));
        assert!(RbPane::details(&st(1)).starts_with("DE · MP3"));
        assert!(p.render(RB_SIZE).is_some());
    }

    /// BUG-136: Ergebnisliste des Radio-Browsers mit Bildlaufleiste (Mausrad, Bahn, Ziehen);
    /// ein Klick auf die Leiste wählt keinen Sender.
    #[test]
    fn result_list_has_scrollbar() {
        let mut p = pane();
        let size = RB_SIZE;
        p.set_stations(Tab::Search, false, Ok((0..40).map(st).collect()));
        let (l, rows) = (p.list_rect(size), p.visible_rows(size));
        crate::listbar_check::exercise(l, rows, 40, &mut |e| {
            if let Some(e) = e {
                p.pointer(e, size);
            }
            p.scroll[0]
        });
        assert_eq!(p.selected[0], None, "Leiste wählt keinen Sender");
    }
}
