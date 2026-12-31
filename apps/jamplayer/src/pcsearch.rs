//! Dialog „Podcast suchen und abonnieren“ (F6c, Entscheidung des Projektinhabers).
//!
//! **Oben:** Suchbegriff, Land (zwei Buchstaben, Vorgabe aus dem Gebietsschema, wird
//! gemerkt) und „Suchen“.
//! **Mitte:** Treffer mit Bild, Titel, Autor und Genre; Doppelklick abonniert.
//! **Darunter:** Feld „Feed-Adresse“ (die Wahl eines Treffers trägt dessen Feed ein; eine
//! Adresse lässt sich auch von Hand eingeben) und der Vermerk „Suche über Apple Podcasts“.
//! **Unten:** Statuszeile und „Abonnieren“, „Podcast-Seite öffnen“ (`collectionViewUrl`),
//! „Schließen“.
//!
//! Tab wechselt zwischen den Feldern, Eingabe sucht (im Feld „Feed-Adresse“: abonniert),
//! ↑/↓ wählen Treffer, Escape schließt.

use std::collections::HashMap;
use std::sync::Arc;

use jam_net::podcast::search::SearchHit;
use jam_render::window::{Key, KeyModifiers, PointerButton, PointerEvent};
use jam_render::{Pargb, Rect, ScaledImage, Surface};
use jam_skin_engine::menu::MenuLook;
use jam_skin_engine::text::{self, HAlign};

use crate::i18n::{tr, trf};
use crate::infowin::{field_box, outline, palette, Palette};
use crate::msgwin::{draw_text, foot_line, frame, style, FOOT_H, HEAD_H};
use crate::namewin::normalize_address;
use crate::textedit::TextEdit;
use jam_ui::{ui_button, Interact};

/// Schlüssel des Fensters (weitere Fenster).
pub const PCS_KEY: u64 = 17;
/// Größe des Fensters.
pub const PCS_SIZE: (u32, u32) = (620, 540);
/// Abstand zum Hauptfenster beim ersten Öffnen.
pub const PCS_OFFSET: (i32, i32) = (90, 60);
/// Treffer je Suche.
pub const SEARCH_LIMIT: u32 = 25;

const PAD: i32 = 12;
const ROW_Y: i32 = HEAD_H + 12;
const FIELD_H: i32 = 24;
const COUNTRY_W: i32 = 44;
const SEARCH_W: i32 = 100;
const LIST_Y: i32 = ROW_Y + FIELD_H + 10;
/// Zeilenhöhe der Treffer
pub const HIT_ROW: i32 = 56;
const IMG: i32 = 48;
const FEED_LABEL_W: i32 = 96;
const FOOT_BTN: (i32, i32) = (150, 24);

/// Eingabefelder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Term,
    Country,
    Feed,
}

/// Getroffene Stelle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Field(Field),
    Search,
    Hit(usize),
    /// Fußleiste: Abonnieren, Podcast-Seite, Schließen
    Button(u8),
}

/// Ergebnis einer Bedienung.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    None,
    Redraw,
    Drag,
    Close,
    /// Suche (Begriff, Land)
    Search(String, String),
    /// Feed abonnieren (Adresse)
    Subscribe(String),
    /// Seite öffnen (Adresse)
    OpenPage(String),
}

/// Zustand des Dialogs.
pub struct SearchPane {
    pub look: MenuLook,
    pub palette: Palette,
    pub pos: Option<(i32, i32)>,
    pub generation: u64,
    /// D0c: Hover/gedrückt der Bedienelemente
    pub ui: Interact,
    pub term: TextEdit,
    pub country: TextEdit,
    pub feed: TextEdit,
    pub focus: Field,
    pub hits: Vec<SearchHit>,
    pub selected: Option<usize>,
    pub scroll: usize,
    /// BUG-136: Bildlaufleiste der Ergebnisliste
    pub bar: jam_ui::listbar::ListBar,
    /// Suche läuft
    pub busy: bool,
    pub note: Option<(String, bool)>,
    /// Name der Quelle für den Vermerk
    pub source: String,
    /// Bilder (Adresse → Bild; `None` = keins)
    pub images: HashMap<String, Option<Arc<ScaledImage>>>,
    pub clipboard: jam_desktop::clipboard::Clipboard,
}

impl SearchPane {
    pub fn open(look: MenuLook, country: &str, source: &str) -> SearchPane {
        let (palette, look) = palette(&look);
        SearchPane {
            look,
            palette,
            pos: None,
            generation: 0,
            ui: Interact::default(),
            term: TextEdit::new("", false),
            country: TextEdit::new(country, false),
            feed: TextEdit::new("", false),
            focus: Field::Term,
            hits: Vec::new(),
            selected: None,
            scroll: 0,
            bar: jam_ui::listbar::ListBar::default(),
            busy: false,
            note: None,
            source: source.to_owned(),
            images: HashMap::new(),
            clipboard: Default::default(),
        }
    }

    pub fn set_look(&mut self, look: MenuLook) {
        let (p, l) = palette(&look);
        self.palette = p;
        self.look = l;
        self.generation += 1;
    }

    /// Ergebnis einer Suche übernehmen.
    pub fn set_hits(&mut self, r: Result<Vec<SearchHit>, String>) {
        self.busy = false;
        self.generation += 1;
        self.selected = None;
        self.scroll = 0;
        match r {
            Ok(h) => {
                self.note = Some((trf("pcs.found", &[("n", &h.len().to_string())]), false));
                self.hits = h;
            }
            Err(e) => {
                self.hits.clear();
                self.note = Some((trf("pcs.failed", &[("error", &e)]), true));
            }
        }
    }

    /// Hinweis zeigen.
    pub fn set_note(&mut self, text: String, error: bool) {
        self.note = Some((text, error));
        self.generation += 1;
    }

    /// Gewählter Treffer.
    pub fn hit(&self) -> Option<&SearchHit> {
        self.hits.get(self.selected?)
    }

    fn field_rect(f: Field, size: (u32, u32)) -> Rect {
        let w = size.0 as i32;
        match f {
            Field::Term => Rect::new(PAD, ROW_Y, w - 2 * PAD - COUNTRY_W - SEARCH_W - 16, FIELD_H),
            Field::Country => Rect::new(
                w - PAD - SEARCH_W - 8 - COUNTRY_W,
                ROW_Y,
                COUNTRY_W,
                FIELD_H,
            ),
            Field::Feed => Rect::new(
                PAD + FEED_LABEL_W,
                Self::feed_y(size),
                w - 2 * PAD - FEED_LABEL_W,
                FIELD_H,
            ),
        }
    }

    fn search_rect(size: (u32, u32)) -> Rect {
        Rect::new(size.0 as i32 - PAD - SEARCH_W, ROW_Y, SEARCH_W, FIELD_H)
    }

    fn status_y(size: (u32, u32)) -> i32 {
        size.1 as i32 - FOOT_H - 26
    }

    fn source_y(size: (u32, u32)) -> i32 {
        Self::status_y(size) - 24
    }

    fn feed_y(size: (u32, u32)) -> i32 {
        Self::source_y(size) - FIELD_H - 8
    }

    fn list_rect(size: (u32, u32)) -> Rect {
        let bottom = Self::feed_y(size) - 10;
        Rect::new(PAD, LIST_Y, size.0 as i32 - 2 * PAD, bottom - LIST_Y)
    }

    /// Sichtbare Trefferzeilen.
    pub fn rows(size: (u32, u32)) -> usize {
        (Self::list_rect(size).h / HIT_ROW).max(1) as usize
    }

    fn foot_buttons(size: (u32, u32)) -> [Rect; 3] {
        let (w, h) = (size.0 as i32, size.1 as i32);
        let y = h - FOOT_H + (FOOT_H - FOOT_BTN.1) / 2;
        let x0 = w - PAD - 3 * FOOT_BTN.0 - 16;
        [0, 1, 2].map(|k| Rect::new(x0 + k * (FOOT_BTN.0 + 8), y, FOOT_BTN.0, FOOT_BTN.1))
    }

    /// Stelle unter (`x`, `y`).
    pub fn hit_test(&self, x: i32, y: i32, size: (u32, u32)) -> Option<Target> {
        for f in [Field::Term, Field::Country, Field::Feed] {
            if Self::field_rect(f, size).contains(x, y) {
                return Some(Target::Field(f));
            }
        }
        if Self::search_rect(size).contains(x, y) {
            return Some(Target::Search);
        }
        let l = Self::list_rect(size);
        if l.contains(x, y) {
            let k = self.scroll + ((y - l.y) / HIT_ROW) as usize;
            return (k < self.hits.len()).then_some(Target::Hit(k));
        }
        Self::foot_buttons(size)
            .iter()
            .position(|r| r.contains(x, y))
            .map(|k| Target::Button(k as u8))
    }

    fn edit_mut(&mut self) -> &mut TextEdit {
        match self.focus {
            Field::Term => &mut self.term,
            Field::Country => &mut self.country,
            Field::Feed => &mut self.feed,
        }
    }

    /// Treffer `k` wählen (sichtbar machen, Feed eintragen).
    pub fn select(&mut self, k: usize) {
        if self.hits.is_empty() {
            return;
        }
        let k = k.min(self.hits.len() - 1);
        self.selected = Some(k);
        let rows = Self::rows(PCS_SIZE);
        if k < self.scroll {
            self.scroll = k;
        } else if k >= self.scroll + rows {
            self.scroll = k + 1 - rows;
        }
        self.feed = TextEdit::new(&self.hits[k].feed_url, false);
        self.generation += 1;
    }

    fn search(&mut self) -> Action {
        let term = self.term.text.trim().to_owned();
        if term.is_empty() {
            self.set_note(tr("pcs.empty").to_owned(), true);
            return Action::Redraw;
        }
        // Feed-Adresse im Suchfeld (ohne Leerzeichen, mit „/“ bzw. Schema): direkt abonnieren
        if !term.contains(char::is_whitespace) && (term.contains('/') || term.contains("://")) {
            if let Some(u) = normalize_address(&term) {
                return Action::Subscribe(u);
            }
        }
        let c = self.country.text.trim().to_ascii_uppercase();
        if c.len() != 2 || !c.chars().all(|c| c.is_ascii_alphabetic()) {
            self.focus = Field::Country;
            self.set_note(tr("pcs.country.bad").to_owned(), true);
            return Action::Redraw;
        }
        self.busy = true;
        self.note = Some((tr("pcs.searching").to_owned(), false));
        self.generation += 1;
        Action::Search(term, c)
    }

    fn subscribe(&mut self) -> Action {
        match normalize_address(&self.feed.text) {
            Some(u) => Action::Subscribe(u),
            None => {
                self.focus = Field::Feed;
                self.set_note(tr("pcs.feed.bad").to_owned(), true);
                Action::Redraw
            }
        }
    }

    /// Ziel ausführen (Klick).
    pub fn activate(&mut self, t: Target) -> Action {
        self.generation += 1;
        match t {
            Target::Field(f) => {
                self.focus = f;
                Action::Redraw
            }
            Target::Search => self.search(),
            Target::Hit(k) => {
                self.select(k);
                Action::Redraw
            }
            Target::Button(0) => self.subscribe(),
            Target::Button(1) => match self.hit() {
                Some(h) if !h.page_url.is_empty() => Action::OpenPage(h.page_url.clone()),
                _ => Action::None,
            },
            Target::Button(_) => Action::Close,
        }
    }

    /// Mausereignis.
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
        // BUG-136: Bildlaufleiste der Ergebnisliste (Mausrad, Ziehen, Klick in die Bahn)
        let was = self.bar.dragging();
        if let Some(f) = self.bar.pointer(
            &ev,
            Self::list_rect(size),
            self.scroll,
            Self::rows(size),
            self.hits.len(),
        ) {
            if f != self.scroll || was != self.bar.dragging() {
                self.scroll = f;
                self.generation += 1;
                return Action::Redraw;
            }
            return Action::None;
        }
        match ev {
            PointerEvent::Pressed(x, y, PointerButton::Left) => match self.hit_test(x, y, size) {
                Some(t) => self.activate(t),
                None if y < HEAD_H => Action::Drag,
                None => Action::None,
            },
            PointerEvent::DoubleClicked(x, y) => match self.hit_test(x, y, size) {
                Some(Target::Hit(k)) => {
                    self.select(k);
                    self.subscribe()
                }
                _ => Action::None,
            },
            _ => Action::None,
        }
    }

    /// Taste bzw. Texteingabe.
    pub fn key(&mut self, k: Option<Key>, text: Option<&str>, m: KeyModifiers) -> Action {
        self.generation += 1;
        if let (Some(t), false, false) = (text, m.ctrl, m.alt) {
            if !t.chars().any(char::is_control) {
                self.edit_mut().insert(t);
                return Action::Redraw;
            }
        }
        match k {
            Some(Key::Escape) => return Action::Close,
            Some(Key::Enter) => {
                return if self.focus == Field::Feed {
                    self.subscribe()
                } else {
                    self.search()
                }
            }
            Some(Key::Tab) => {
                self.focus = match (self.focus, m.shift) {
                    (Field::Term, false) | (Field::Feed, true) => Field::Country,
                    (Field::Country, false) | (Field::Term, true) => Field::Feed,
                    (Field::Feed, false) | (Field::Country, true) => Field::Term,
                };
            }
            Some(Key::Down) => self.select(self.selected.map_or(0, |s| s + 1)),
            Some(Key::Up) => self.select(self.selected.map_or(0, |s| s.saturating_sub(1))),
            Some(Key::Backspace) => self.edit_mut().backspace(),
            Some(Key::Delete) => self.edit_mut().delete(),
            Some(Key::Left) => self.edit_mut().left(m.shift),
            Some(Key::Right) => self.edit_mut().right(m.shift),
            Some(Key::Home) => self.edit_mut().home(m.shift),
            Some(Key::End) => self.edit_mut().end(m.shift),
            Some(Key::Char('a')) if m.ctrl => self.edit_mut().select_all(),
            Some(Key::Char('c')) if m.ctrl => {
                let s = self.edit_mut().selected_text();
                if !s.is_empty() {
                    self.clipboard.set(&s);
                }
                return Action::None;
            }
            Some(Key::Char('v')) if m.ctrl => {
                let s = self.clipboard.get().replace(['\r', '\n'], " ");
                self.edit_mut().insert(s.trim());
            }
            _ => return Action::None,
        }
        Action::Redraw
    }

    fn render_field(&self, s: &mut Surface, f: Field, size: (u32, u32)) {
        let c = &self.palette;
        let r = Self::field_rect(f, size);
        let focused = self.focus == f;
        jam_ui::input_box(s, c, &self.ui, r, true, focused);
        let e = match f {
            Field::Term => &self.term,
            Field::Country => &self.country,
            Field::Feed => &self.feed,
        };
        let inner = Rect::new(r.x + 4, r.y + 1, r.w - 8, r.h - 2);
        let st = style(&self.look, false);
        let measure = |t: &str| {
            if t.is_empty() {
                0
            } else {
                text::drawn_width(&self.look.fonts, &st, t).unwrap_or(0)
            }
        };
        let caret = measure(&e.text[..e.cursor]);
        let scroll = (caret - inner.w + 2).max(0);
        let tr = Rect::new(inner.x - scroll, inner.y, inner.w + scroll + 2000, inner.h);
        let clip = inner.intersect(&s.bounds());
        if !e.text.is_empty() {
            let sel = e.selection().map(|(a, b)| {
                let (xa, xb) = (measure(&e.text[..a]), measure(&e.text[..b]));
                Rect::new(inner.x + xa - scroll, inner.y + 1, xb - xa, inner.h - 2)
            });
            if let Some(l) =
                text::layout_text_in(&self.look.fonts, &st, &e.text, tr, clip, s.bounds())
            {
                jam_ui::draw_edit_text(s, &l, sel, clip);
            }
        }
        if focused {
            s.fill_rect(
                Rect::new(inner.x + caret - scroll, inner.y + 3, 1, inner.h - 6),
                Pargb::from_argb(c.fg),
                &inner,
            );
        }
    }

    fn render_hits(&self, s: &mut Surface, size: (u32, u32)) {
        let c = &self.palette;
        let look = &self.look;
        let l = Self::list_rect(size);
        field_box(s, l, c.field, c.border);
        let rows = Self::rows(size);
        self.bar.draw(s, c, l, self.scroll, rows, self.hits.len());
        let rw = jam_ui::listbar::rows_width(l, rows, self.hits.len());
        for (k, h) in self
            .hits
            .iter()
            .enumerate()
            .skip(self.scroll)
            .take(Self::rows(size))
        {
            let y = l.y + (k - self.scroll) as i32 * HIT_ROW;
            let row = Rect::new(l.x + 1, y + 1, rw - 2, HIT_ROW - 1);
            let sel = self.selected == Some(k);
            if sel {
                s.fill_rect(row, Pargb::from_argb(c.select), &l);
            }
            let img = Rect::new(row.x + 4, y + (HIT_ROW - IMG) / 2, IMG, IMG);
            match self.images.get(&h.artwork).and_then(Clone::clone) {
                Some(i) => i.draw_fit(s, img, &l),
                None => outline(s, img, c.line),
            }
            let tx = img.right() + 10;
            let tw = row.right() - tx - 4;
            let mut name = style(look, true);
            let mut dim = style(look, false);
            dim.color = c.dim;
            if sel {
                name.color = c.select_fg;
                dim.color = c.select_fg;
            }
            draw_text(s, look, &name, &h.title, Rect::new(tx, y + 4, tw, 18));
            draw_text(s, look, &dim, &h.author, Rect::new(tx, y + 20, tw, 16));
            draw_text(s, look, &dim, &h.genre, Rect::new(tx, y + 36, tw, 16));
        }
        if self.hits.is_empty() {
            let mut st = style(look, false);
            st.color = c.dim;
            st.halign = HAlign::Center;
            let t = if self.busy {
                tr("pcs.searching")
            } else {
                tr("pcs.hint")
            };
            draw_text(s, look, &st, t, Rect::new(l.x, l.y + 20, l.w, 20));
        }
    }

    /// Bild des Dialogs.
    pub fn render(&self, size: (u32, u32)) -> Option<Surface> {
        self.ui.begin();
        let mut s = Surface::for_ui(size.0, size.1)?;
        let c = &self.palette;
        let look = &self.look;
        frame(&mut s, look, c, tr("pcs.title"));
        for f in [Field::Term, Field::Country, Field::Feed] {
            self.render_field(&mut s, f, size);
        }
        let r = Self::search_rect(size);
        ui_button(&mut s, c, &self.ui, r, c.field, true);
        let mut st = style(look, true);
        st.halign = HAlign::Center;
        if self.busy {
            st.color = c.dim;
        }
        draw_text(&mut s, look, &st, tr("pcs.search"), r);
        self.render_hits(&mut s, size);
        let fy = Self::feed_y(size);
        draw_text(
            &mut s,
            look,
            &style(look, false),
            tr("pcs.feed"),
            Rect::new(PAD, fy, FEED_LABEL_W - 6, FIELD_H),
        );
        // Vermerk der Quelle (Vorgabe des Projektinhabers)
        let mut dim = style(look, false);
        dim.color = c.dim;
        draw_text(
            &mut s,
            look,
            &dim,
            &trf("pcs.source", &[("source", &self.source)]),
            Rect::new(PAD, Self::source_y(size), size.0 as i32 - 2 * PAD, 20),
        );
        if let Some((t, err)) = &self.note {
            let mut st = style(look, false);
            if *err {
                st.color = c.error;
            }
            draw_text(
                &mut s,
                look,
                &st,
                t,
                Rect::new(PAD, Self::status_y(size), size.0 as i32 - 2 * PAD, 22),
            );
        }
        foot_line(&mut s, c, size);
        let page = self.hit().is_some_and(|h| !h.page_url.is_empty());
        let labels = [tr("pcs.subscribe"), tr("pcs.page"), tr("pc.close")];
        for (k, r) in Self::foot_buttons(size).into_iter().enumerate() {
            ui_button(&mut s, c, &self.ui, r, c.field, true);
            let mut st = style(look, k == 0);
            st.halign = HAlign::Center;
            if k == 1 && !page {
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

    fn pane() -> SearchPane {
        SearchPane::open(
            MenuLook::fallback(Default::default()),
            "DE",
            "Apple Podcasts",
        )
    }

    fn hit(n: usize) -> SearchHit {
        SearchHit {
            title: format!("Pod {n}"),
            author: "Autor".into(),
            genre: "Technik".into(),
            feed_url: format!("http://127.0.0.1:9/{n}.xml"),
            artwork: String::new(),
            page_url: format!("http://127.0.0.1:9/{n}"),
        }
    }

    fn typed(p: &mut SearchPane, s: &str) {
        p.key(None, Some(s), KeyModifiers::default());
    }

    #[test]
    fn layout_fits() {
        let size = PCS_SIZE;
        assert!(SearchPane::rows(size) >= 5);
        let l = SearchPane::list_rect(size);
        assert!(l.bottom() < SearchPane::feed_y(size));
        assert!(SearchPane::source_y(size) > SearchPane::feed_y(size) + FIELD_H);
        assert!(SearchPane::status_y(size) + 22 <= size.1 as i32 - FOOT_H);
        let b = SearchPane::foot_buttons(size);
        assert!(b[0].x >= PAD);
        assert!(pane().render(size).is_some());
    }

    /// Suchen, wählen (Feed eingetragen), abonnieren, Seite öffnen; Feed von Hand.
    #[test]
    fn feed_address_in_search_field_subscribes() {
        let mut p = pane();
        typed(&mut p, "127.0.0.1:9/feed.xml");
        assert_eq!(
            p.key(Some(Key::Enter), None, KeyModifiers::default()),
            Action::Subscribe("http://127.0.0.1:9/feed.xml".into())
        );
        // mit Leerzeichen: Suche
        let mut p = pane();
        typed(&mut p, "rock / pop");
        assert_eq!(
            p.key(Some(Key::Enter), None, KeyModifiers::default()),
            Action::Search("rock / pop".into(), "DE".into())
        );
    }

    #[test]
    fn search_select_subscribe() {
        let mut p = pane();
        assert_eq!(
            p.key(Some(Key::Enter), None, KeyModifiers::default()),
            Action::Redraw
        );
        assert!(p.note.as_ref().unwrap().1, "leerer Begriff");
        typed(&mut p, "rust");
        assert_eq!(
            p.key(Some(Key::Enter), None, KeyModifiers::default()),
            Action::Search("rust".into(), "DE".into())
        );
        assert!(p.busy);
        p.set_hits(Ok((0..12).map(hit).collect()));
        assert!(!p.busy);
        let size = PCS_SIZE;
        let l = SearchPane::list_rect(size);
        let a = p.pointer(
            PointerEvent::Pressed(l.x + 80, l.y + HIT_ROW + 10, PointerButton::Left),
            size,
        );
        assert_eq!(a, Action::Redraw);
        assert_eq!(p.selected, Some(1));
        assert_eq!(p.feed.text, "http://127.0.0.1:9/1.xml");
        let b = SearchPane::foot_buttons(size);
        let mid = |r: Rect| (r.x + 5, r.y + 5);
        let (x, y) = mid(b[1]);
        assert_eq!(
            p.pointer(PointerEvent::Pressed(x, y, PointerButton::Left), size),
            Action::OpenPage("http://127.0.0.1:9/1".into())
        );
        assert_eq!(
            p.pointer(PointerEvent::DoubleClicked(l.x + 80, l.y + 10), size),
            Action::Subscribe("http://127.0.0.1:9/0.xml".into())
        );
        // Tastatur: ↓ wählt weiter und blättert
        for _ in 0..10 {
            p.key(Some(Key::Down), None, KeyModifiers::default());
        }
        assert_eq!(p.selected, Some(10));
        assert!(p.scroll > 0);
        // Feed von Hand
        let f = SearchPane::field_rect(Field::Feed, size);
        p.pointer(
            PointerEvent::Pressed(f.x + 5, f.y + 5, PointerButton::Left),
            size,
        );
        assert_eq!(p.focus, Field::Feed);
        p.key(
            Some(Key::Char('a')),
            None,
            KeyModifiers {
                ctrl: true,
                ..Default::default()
            },
        );
        typed(&mut p, "127.0.0.1:9/eigen.rss");
        assert_eq!(
            p.key(Some(Key::Enter), None, KeyModifiers::default()),
            Action::Subscribe("http://127.0.0.1:9/eigen.rss".into())
        );
        // ungültiges Land
        p.focus = Field::Country;
        p.key(Some(Key::Backspace), None, KeyModifiers::default());
        assert_eq!(
            p.key(Some(Key::Enter), None, KeyModifiers::default()),
            Action::Redraw
        );
        assert!(p.note.as_ref().unwrap().1);
        p.set_hits(Err("kaputt".into()));
        assert!(p.hits.is_empty() && p.note.as_ref().unwrap().1);
        assert!(p.render(size).is_some());
    }

    /// BUG-136: Ergebnisliste „Podcast suchen und abonnieren“ mit Bildlaufleiste.
    #[test]
    fn hit_list_has_scrollbar() {
        let mut p = pane();
        let size = PCS_SIZE;
        p.set_hits(Ok((0..30).map(hit).collect()));
        crate::listbar_check::exercise(
            SearchPane::list_rect(size),
            SearchPane::rows(size),
            30,
            &mut |e| {
                if let Some(e) = e {
                    p.pointer(e, size);
                }
                p.scroll
            },
        );
        assert_eq!(p.selected, None, "Leiste wählt keinen Treffer");
    }
}
