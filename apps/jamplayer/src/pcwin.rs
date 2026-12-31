//! Fenster „Podcasts“ (Y5, JamPlayer-Festlegung; Rückfrage 313) im Stil des Radio-Browsers.
//!
//! **Oben:** „Abonnieren …“, „Aktualisieren“, „OPML-Import …“, „OPML-Export …“.
//! **Links:** Abos mit Bild, Titel und „N neu · M Folgen“ (bzw. Fehler beim Abruf).
//! **Rechts:** Folgen des gewählten Abos (neueste zuerst) mit Titel und darunter Datum,
//! Dauer, Status (neu, angefangen mit Position, gehört) und „geladen“ bzw. Ladefortschritt;
//! darunter die Beschreibung als Klartext.
//! **Unten:** Statuszeile und „Abspielen“, „Laden“ (bzw. „Abbrechen“ / „Datei löschen“),
//! „Gehört“ (bzw. „Ungehört“), „Abo entfernen“, „Schließen“.
//!
//! Doppelklick bzw. Eingabe auf einer Folge spielt sie; Entf entfernt das gewählte Abo
//! (Abolist) – mit Rückfrage über den Knopf. Escape schließt.

use std::collections::HashMap;
use std::sync::Arc;

use jam_net::podcast::{Episode, Status, Subscription};
use jam_render::window::{Key, KeyModifiers, PointerButton, PointerEvent};
use jam_render::{Pargb, Rect, ScaledImage, Surface};
use jam_skin_engine::menu::MenuLook;
use jam_skin_engine::text::HAlign;

use crate::i18n::{tr, trf};
use crate::infowin::{field_box, outline, palette, Palette};
use crate::msgwin::{draw_text, foot_line, frame, style, wrap, FOOT_H, HEAD_H};
use jam_ui::{ui_button, Interact};

/// Schlüssel des Fensters (weitere Fenster).
pub const PC_KEY: u64 = 16;
/// Größe des Fensters.
pub const PC_SIZE: (u32, u32) = (760, 560);
/// Abstand zum Hauptfenster beim ersten Öffnen.
pub const PC_OFFSET: (i32, i32) = (60, 40);

const PAD: i32 = 12;
const TOOL_Y: i32 = HEAD_H + 10;
const TOOL_H: i32 = 24;
const TOOL_W: i32 = 140;
const LIST_Y: i32 = TOOL_Y + TOOL_H + 10;
const SUB_W: i32 = 250;
/// Zeilenhöhe der Abos
pub const SUB_ROW: i32 = 44;
/// Zeilenhöhe der Folgen
pub const EP_ROW: i32 = 40;
const IMG: i32 = 36;
const DESC_H: i32 = 96;
const FOOT_BTN: (i32, i32) = (138, 24);

/// Getroffene Stelle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// Werkzeugleiste: Abonnieren, Aktualisieren, OPML-Import, OPML-Export
    Tool(u8),
    Sub(usize),
    Episode(usize),
    /// Fußleiste: Abspielen, Laden, Gehört, Abo entfernen, Schließen
    Button(u8),
}

/// Ergebnis einer Bedienung.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    None,
    Redraw,
    Drag,
    Close,
    Subscribe,
    Refresh,
    Import,
    Export,
    /// Folge abspielen (Abo-Adresse, Kennung der Folge)
    Play(String, String),
    Download(String, String),
    CancelDownload(String, String),
    DeleteFile(String, String),
    MarkPlayed(String, String, bool),
    Unsubscribe(String),
}

/// Zustand des Fensters (die Abos sind eine Kopie der Bibliothek des Hauptfensters).
pub struct PcPane {
    pub look: MenuLook,
    pub palette: Palette,
    pub pos: Option<(i32, i32)>,
    pub generation: u64,
    /// D0c: Hover/gedrückt der Bedienelemente
    pub ui: Interact,
    pub subs: Vec<Subscription>,
    /// Abo-Adresse des gewählten Abos
    pub selected_sub: Option<String>,
    /// gewählte Folge (Kennung)
    pub selected_ep: Option<String>,
    pub scroll_sub: usize,
    pub scroll_ep: usize,
    /// BUG-136: Bildlaufleisten der Abos und der Folgen
    pub bar_sub: jam_ui::listbar::ListBar,
    pub bar_ep: jam_ui::listbar::ListBar,
    /// laufende Downloads: (Abo, Folge) → (geladen, gesamt)
    pub downloads: HashMap<(String, String), (u64, Option<u64>)>,
    /// Abos, die gerade abgerufen werden
    pub refreshing: usize,
    pub note: Option<(String, bool)>,
    /// Bilder (Adresse → Bild; `None` = keins)
    pub images: HashMap<String, Option<Arc<ScaledImage>>>,
    /// „Abo entfernen“ wartet auf Bestätigung (zweiter Klick)
    pub confirm_remove: bool,
}

impl PcPane {
    pub fn open(look: MenuLook, subs: Vec<Subscription>) -> PcPane {
        let (palette, look) = palette(&look);
        let selected_sub = subs.first().map(|s| s.url.clone());
        PcPane {
            look,
            palette,
            pos: None,
            generation: 0,
            ui: Interact::default(),
            subs,
            selected_sub,
            selected_ep: None,
            scroll_sub: 0,
            scroll_ep: 0,
            bar_sub: jam_ui::listbar::ListBar::default(),
            bar_ep: jam_ui::listbar::ListBar::default(),
            downloads: HashMap::new(),
            refreshing: 0,
            note: None,
            images: HashMap::new(),
            confirm_remove: false,
        }
    }

    pub fn set_look(&mut self, look: MenuLook) {
        let (p, l) = palette(&look);
        self.palette = p;
        self.look = l;
        self.generation += 1;
    }

    /// Neue Abos übernehmen (Wahl bleibt, soweit vorhanden).
    pub fn set_subs(&mut self, subs: Vec<Subscription>) {
        self.subs = subs;
        if !self
            .selected_sub
            .as_ref()
            .is_some_and(|u| self.subs.iter().any(|s| &s.url == u))
        {
            self.selected_sub = self.subs.first().map(|s| s.url.clone());
            self.selected_ep = None;
            self.scroll_ep = 0;
        }
        if let Some(e) = &self.selected_ep {
            if !self
                .sub()
                .is_some_and(|s| s.episodes.iter().any(|x| &x.guid == e))
            {
                self.selected_ep = None;
            }
        }
        self.scroll_sub = self.scroll_sub.min(self.subs.len().saturating_sub(1));
        self.generation += 1;
    }

    /// Hinweis zeigen.
    pub fn set_note(&mut self, text: String, error: bool) {
        self.note = Some((text, error));
        self.generation += 1;
    }

    /// Gewähltes Abo.
    pub fn sub(&self) -> Option<&Subscription> {
        let u = self.selected_sub.as_ref()?;
        self.subs.iter().find(|s| &s.url == u)
    }

    fn sub_index(&self) -> Option<usize> {
        let u = self.selected_sub.as_ref()?;
        self.subs.iter().position(|s| &s.url == u)
    }

    /// Gewählte Folge.
    pub fn episode(&self) -> Option<&Episode> {
        let g = self.selected_ep.as_ref()?;
        self.sub()?.episodes.iter().find(|e| &e.guid == g)
    }

    fn ep_index(&self) -> Option<usize> {
        let g = self.selected_ep.as_ref()?;
        self.sub()?.episodes.iter().position(|e| &e.guid == g)
    }

    fn ep_count(&self) -> usize {
        self.sub().map_or(0, |s| s.episodes.len())
    }

    fn sub_rect(size: (u32, u32)) -> Rect {
        let bottom = Self::status_y(size) - 8;
        Rect::new(PAD, LIST_Y, SUB_W, bottom - LIST_Y)
    }

    fn ep_rect(size: (u32, u32)) -> Rect {
        let x = PAD + SUB_W + 8;
        let bottom = Self::desc_rect(size).y - 8;
        Rect::new(x, LIST_Y, size.0 as i32 - PAD - x, bottom - LIST_Y)
    }

    fn desc_rect(size: (u32, u32)) -> Rect {
        let x = PAD + SUB_W + 8;
        let bottom = Self::status_y(size) - 8;
        Rect::new(x, bottom - DESC_H, size.0 as i32 - PAD - x, DESC_H)
    }

    fn status_y(size: (u32, u32)) -> i32 {
        size.1 as i32 - FOOT_H - 28
    }

    fn tool_rect(k: u8) -> Rect {
        Rect::new(PAD + i32::from(k) * (TOOL_W + 8), TOOL_Y, TOOL_W, TOOL_H)
    }

    fn foot_buttons(size: (u32, u32)) -> [Rect; 5] {
        let y = size.1 as i32 - FOOT_H + (FOOT_H - FOOT_BTN.1) / 2;
        std::array::from_fn(|k| {
            Rect::new(PAD + k as i32 * (FOOT_BTN.0 + 8), y, FOOT_BTN.0, FOOT_BTN.1)
        })
    }

    fn sub_rows(size: (u32, u32)) -> usize {
        (Self::sub_rect(size).h / SUB_ROW).max(1) as usize
    }

    fn ep_rows(size: (u32, u32)) -> usize {
        (Self::ep_rect(size).h / EP_ROW).max(1) as usize
    }

    /// Ziel an `(x, y)`.
    pub fn hit(&self, x: i32, y: i32, size: (u32, u32)) -> Option<Target> {
        for k in 0..4u8 {
            if Self::tool_rect(k).contains(x, y) {
                return Some(Target::Tool(k));
            }
        }
        let l = Self::sub_rect(size);
        if l.contains(x, y) {
            let k = self.scroll_sub + ((y - l.y) / SUB_ROW) as usize;
            return (k < self.subs.len()).then_some(Target::Sub(k));
        }
        let l = Self::ep_rect(size);
        if l.contains(x, y) {
            let k = self.scroll_ep + ((y - l.y) / EP_ROW) as usize;
            return (k < self.ep_count()).then_some(Target::Episode(k));
        }
        for (k, r) in Self::foot_buttons(size).into_iter().enumerate() {
            if r.contains(x, y) {
                return Some(Target::Button(k as u8));
            }
        }
        None
    }

    /// Mitte eines Ziels (Tests).
    #[cfg(test)]
    pub fn target_center(&self, t: Target, size: (u32, u32)) -> Option<(i32, i32)> {
        let c = |r: Rect| Some((r.x + r.w / 2, r.y + r.h / 2));
        match t {
            Target::Tool(k) => c(Self::tool_rect(k)),
            Target::Sub(k) => {
                let l = Self::sub_rect(size);
                let v = k.checked_sub(self.scroll_sub)? as i32;
                (v < l.h / SUB_ROW).then(|| (l.x + l.w / 2, l.y + v * SUB_ROW + SUB_ROW / 2))
            }
            Target::Episode(k) => {
                let l = Self::ep_rect(size);
                let v = k.checked_sub(self.scroll_ep)? as i32;
                (v < l.h / EP_ROW).then(|| (l.x + l.w / 2, l.y + v * EP_ROW + EP_ROW / 2))
            }
            Target::Button(k) => Self::foot_buttons(size)
                .get(k as usize)
                .copied()
                .and_then(c),
        }
    }

    fn select_sub(&mut self, k: usize) {
        let n = self.subs.len();
        if n == 0 {
            return;
        }
        let k = k.min(n - 1);
        let url = self.subs[k].url.clone();
        if self.selected_sub.as_deref() != Some(&url) {
            self.selected_ep = None;
            self.scroll_ep = 0;
        }
        self.selected_sub = Some(url);
        let v = Self::sub_rows(PC_SIZE);
        if k < self.scroll_sub {
            self.scroll_sub = k;
        } else if k >= self.scroll_sub + v {
            self.scroll_sub = k + 1 - v;
        }
        self.confirm_remove = false;
        self.generation += 1;
    }

    fn select_ep(&mut self, k: usize) {
        let Some(s) = self.sub() else {
            return;
        };
        if s.episodes.is_empty() {
            return;
        }
        let k = k.min(s.episodes.len() - 1);
        self.selected_ep = Some(s.episodes[k].guid.clone());
        let v = Self::ep_rows(PC_SIZE);
        if k < self.scroll_ep {
            self.scroll_ep = k;
        } else if k >= self.scroll_ep + v {
            self.scroll_ep = k + 1 - v;
        }
        self.generation += 1;
    }

    fn with_ep(&self, f: impl Fn(String, String, &Episode) -> Action) -> Action {
        match (self.sub(), self.episode()) {
            (Some(s), Some(e)) => f(s.url.clone(), e.guid.clone(), e),
            _ => Action::None,
        }
    }

    fn play(&self) -> Action {
        self.with_ep(|s, g, _| Action::Play(s, g))
    }

    /// Wirkung des Knopfs „Laden“ für die gewählte Folge.
    fn download_action(&self) -> Action {
        self.with_ep(|s, g, e| {
            if self.downloads.contains_key(&(s.clone(), g.clone())) {
                Action::CancelDownload(s, g)
            } else if !e.file.is_empty() {
                Action::DeleteFile(s, g)
            } else {
                Action::Download(s, g)
            }
        })
    }

    /// Ziel bedienen.
    pub fn activate(&mut self, t: Target) -> Action {
        if t != Target::Button(3) && self.confirm_remove {
            self.confirm_remove = false;
            self.generation += 1;
        }
        match t {
            Target::Tool(0) => Action::Subscribe,
            Target::Tool(1) => Action::Refresh,
            Target::Tool(2) => Action::Import,
            Target::Tool(_) => Action::Export,
            Target::Sub(k) => {
                self.select_sub(k);
                Action::Redraw
            }
            Target::Episode(k) => {
                self.select_ep(k);
                Action::Redraw
            }
            Target::Button(0) => self.play(),
            Target::Button(1) => self.download_action(),
            Target::Button(2) => {
                self.with_ep(|s, g, e| Action::MarkPlayed(s, g, e.status != Status::Played))
            }
            Target::Button(3) => {
                let Some((url, name)) = self.sub().map(|s| (s.url.clone(), s.name().to_owned()))
                else {
                    return Action::None;
                };
                if self.confirm_remove {
                    self.confirm_remove = false;
                    Action::Unsubscribe(url)
                } else {
                    self.confirm_remove = true;
                    self.set_note(trf("pc.remove.confirm", &[("name", &name)]), false);
                    Action::Redraw
                }
            }
            Target::Button(_) => Action::Close,
        }
    }

    fn scroll(&mut self, subs: bool, d: i32, size: (u32, u32)) -> Action {
        let (cur, n, v) = if subs {
            (self.scroll_sub, self.subs.len(), Self::sub_rows(size))
        } else {
            (self.scroll_ep, self.ep_count(), Self::ep_rows(size))
        };
        let max = n.saturating_sub(v);
        let s = (cur as i32 + d).clamp(0, max as i32) as usize;
        if s == cur {
            return Action::None;
        }
        if subs {
            self.scroll_sub = s;
        } else {
            self.scroll_ep = s;
        }
        self.generation += 1;
        Action::Redraw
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
        // BUG-136: Bildlaufleisten (Mausrad, Ziehen, Klick in die Bahn); beim Ziehen nur die
        // gezogene
        let (sr, sn) = (Self::sub_rows(size), self.subs.len());
        let (er, en) = (Self::ep_rows(size), self.ep_count());
        let sub_first = (!self.bar_ep.dragging())
            .then(|| {
                let was = self.bar_sub.dragging();
                self.bar_sub
                    .pointer(&ev, Self::sub_rect(size), self.scroll_sub, sr, sn)
                    .map(|f| (f, was != self.bar_sub.dragging()))
            })
            .flatten();
        if let Some((f, look)) = sub_first {
            if f != self.scroll_sub || look {
                self.scroll_sub = f;
                self.generation += 1;
                return Action::Redraw;
            }
            return Action::None;
        }
        let was = self.bar_ep.dragging();
        if let Some(f) = self
            .bar_ep
            .pointer(&ev, Self::ep_rect(size), self.scroll_ep, er, en)
        {
            if f != self.scroll_ep || was != self.bar_ep.dragging() {
                self.scroll_ep = f;
                self.generation += 1;
                return Action::Redraw;
            }
            return Action::None;
        }
        match ev {
            PointerEvent::Pressed(x, y, PointerButton::Left) => match self.hit(x, y, size) {
                Some(t) => self.activate(t),
                None if y < HEAD_H => Action::Drag,
                None => Action::None,
            },
            PointerEvent::DoubleClicked(x, y) => match self.hit(x, y, size) {
                Some(Target::Episode(k)) => {
                    self.select_ep(k);
                    self.play()
                }
                _ => Action::None,
            },
            PointerEvent::Wheel(x, y, d) => {
                let steps = if d > 0.0 { -3 } else { 3 };
                if Self::sub_rect(size).contains(x, y) {
                    self.scroll(true, steps, size)
                } else if Self::ep_rect(size).contains(x, y) {
                    self.scroll(false, steps, size)
                } else {
                    Action::None
                }
            }
            _ => Action::None,
        }
    }

    /// Tasten: ↑/↓ wählen Folgen, Bild↑/Bild↓ Abos, Eingabe spielt, Einfg abonniert, Escape
    /// schließt.
    pub fn key(&mut self, k: Option<Key>, _text: Option<&str>, _m: KeyModifiers) -> Action {
        let cur = self.ep_index();
        match k {
            Some(Key::Escape) => Action::Close,
            Some(Key::Enter) => self.play(),
            Some(Key::Insert) => Action::Subscribe,
            Some(Key::Down) => {
                self.select_ep(cur.map_or(0, |c| c + 1));
                Action::Redraw
            }
            Some(Key::Up) => {
                self.select_ep(cur.map_or(0, |c| c.saturating_sub(1)));
                Action::Redraw
            }
            Some(Key::PageDown) => {
                let k = self.sub_index().map_or(0, |c| c + 1);
                self.select_sub(k);
                Action::Redraw
            }
            Some(Key::PageUp) => {
                let k = self.sub_index().map_or(0, |c| c.saturating_sub(1));
                self.select_sub(k);
                Action::Redraw
            }
            _ => Action::None,
        }
    }

    /// Zweite Zeile einer Folge: Datum · Dauer · Status · geladen.
    pub fn details(&self, sub: &str, e: &Episode) -> String {
        let mut parts = Vec::new();
        // Antwort 543: Ortszeit, Format nach Sprache
        if let Some(d) = e.published.and_then(crate::skinwin::pcctl::published_date) {
            parts.push(d);
        }
        if let Some(d) = e.duration_secs {
            parts.push(clock(u64::from(d)));
        }
        if let (Some(s), Some(n)) = (e.season, e.episode) {
            parts.push(trf(
                "pc.season_episode",
                &[("s", &s.to_string()), ("e", &n.to_string())],
            ));
        } else if let Some(n) = e.episode {
            parts.push(trf("pc.episode_no", &[("e", &n.to_string())]));
        }
        parts.push(match e.status {
            Status::New => tr("pc.status.new").to_owned(),
            // R4 (W1): Fortschritt in Prozent, dahinter die Stelle
            Status::Started => match e.progress_percent() {
                Some(p) => trf(
                    "pc.status.progress",
                    &[
                        ("pct", &p.to_string()),
                        ("pos", &clock(e.position_ms / 1000)),
                    ],
                ),
                None => trf(
                    "pc.status.started",
                    &[("pos", &clock(e.position_ms / 1000))],
                ),
            },
            Status::Played => tr("pc.status.played").to_owned(),
        });
        if let Some((n, t)) = self.downloads.get(&(sub.to_owned(), e.guid.clone())) {
            parts.push(match t {
                Some(t) if *t > 0 => trf(
                    "pc.loading.pct",
                    &[("pct", &(n * 100 / t).min(100).to_string())],
                ),
                _ => trf(
                    "pc.loading.mb",
                    &[("mb", &format!("{:.1}", *n as f64 / 1e6))],
                ),
            });
        } else if !e.file.is_empty() {
            parts.push(tr("pc.status.downloaded").to_owned());
        }
        if e.explicit == Some(true) {
            parts.push(tr("pc.explicit").to_owned());
        }
        parts.join(" · ")
    }

    /// Text der Statuszeile.
    pub fn status_text(&self) -> (String, bool) {
        if let Some(n) = &self.note {
            return n.clone();
        }
        if self.refreshing > 0 {
            return (tr("pc.refreshing").to_owned(), false);
        }
        if !self.downloads.is_empty() {
            return (
                trf("pc.downloads", &[("n", &self.downloads.len().to_string())]),
                false,
            );
        }
        let new: usize = self.subs.iter().map(Subscription::new_count).sum();
        (
            trf(
                "pc.count",
                &[
                    ("subs", &self.subs.len().to_string()),
                    ("new", &new.to_string()),
                ],
            ),
            false,
        )
    }

    fn render_subs(&self, s: &mut Surface, size: (u32, u32)) {
        let c = &self.palette;
        let look = &self.look;
        let l = Self::sub_rect(size);
        field_box(s, l, c.field, c.border);
        let rows = Self::sub_rows(size);
        self.bar_sub
            .draw(s, c, l, self.scroll_sub, rows, self.subs.len());
        let rw = jam_ui::listbar::rows_width(l, rows, self.subs.len());
        for (v, sub) in self
            .subs
            .iter()
            .enumerate()
            .skip(self.scroll_sub)
            .take(rows)
        {
            let y = l.y + (v - self.scroll_sub) as i32 * SUB_ROW;
            let row = Rect::new(l.x + 1, y + 1, rw - 2, SUB_ROW - 1);
            let sel = self.selected_sub.as_deref() == Some(sub.url.as_str());
            if sel {
                s.fill_rect(row, Pargb::from_argb(c.select), &l);
            }
            let img = Rect::new(row.x + 4, y + (SUB_ROW - IMG) / 2, IMG, IMG);
            match self.images.get(sub.image.trim()).and_then(Clone::clone) {
                Some(i) => i.draw_fit(s, img, &l),
                None => outline(s, img, c.line),
            }
            let tx = img.right() + 8;
            let tw = row.right() - tx - 4;
            let mut name = style(look, sub.new_count() > 0);
            let mut dim = style(look, false);
            dim.color = if sub.error.is_empty() { c.dim } else { c.error };
            if sel {
                name.color = c.select_fg;
                dim.color = c.select_fg;
            }
            draw_text(s, look, &name, sub.name(), Rect::new(tx, y + 3, tw, 19));
            let info = if !sub.error.is_empty() {
                trf("pc.sub.error", &[("error", &sub.error)])
            } else if sub.checked == 0 {
                tr("pc.sub.pending").to_owned()
            } else {
                trf(
                    "pc.sub.info",
                    &[
                        ("new", &sub.new_count().to_string()),
                        ("n", &sub.episodes.len().to_string()),
                    ],
                )
            };
            draw_text(s, look, &dim, &info, Rect::new(tx, y + 22, tw, 18));
        }
        if self.subs.is_empty() {
            let mut st = style(look, false);
            st.color = c.dim;
            for (k, line) in wrap(look, &st, tr("pc.no_subs"), l.w - 16)
                .iter()
                .enumerate()
            {
                draw_text(
                    s,
                    look,
                    &st,
                    line,
                    Rect::new(l.x + 8, l.y + 8 + k as i32 * 18, l.w - 16, 18),
                );
            }
        }
    }

    fn render_episodes(&self, s: &mut Surface, size: (u32, u32)) {
        let c = &self.palette;
        let look = &self.look;
        let l = Self::ep_rect(size);
        field_box(s, l, c.field, c.border);
        let Some(sub) = self.sub() else {
            return;
        };
        let rows = Self::ep_rows(size);
        self.bar_ep
            .draw(s, c, l, self.scroll_ep, rows, sub.episodes.len());
        let rw = jam_ui::listbar::rows_width(l, rows, sub.episodes.len());
        for (v, e) in sub
            .episodes
            .iter()
            .enumerate()
            .skip(self.scroll_ep)
            .take(rows)
        {
            let y = l.y + (v - self.scroll_ep) as i32 * EP_ROW;
            let row = Rect::new(l.x + 1, y + 1, rw - 2, EP_ROW - 1);
            let sel = self.selected_ep.as_deref() == Some(e.guid.as_str());
            if sel {
                s.fill_rect(row, Pargb::from_argb(c.select), &l);
            }
            let mut name = style(look, e.status == Status::New);
            let mut dim = style(look, false);
            dim.color = c.dim;
            if e.status == Status::Played && !sel {
                name.color = c.dim;
            }
            if sel {
                name.color = c.select_fg;
                dim.color = c.select_fg;
            }
            let tw = row.w - 12;
            let title = if e.title.trim().is_empty() {
                tr("pc.untitled")
            } else {
                e.title.as_str()
            };
            draw_text(s, look, &name, title, Rect::new(row.x + 6, y + 2, tw, 19));
            draw_text(
                s,
                look,
                &dim,
                &self.details(&sub.url, e),
                Rect::new(row.x + 6, y + 20, tw, 17),
            );
        }
        if sub.episodes.is_empty() {
            let mut st = style(look, false);
            st.color = c.dim;
            st.halign = HAlign::Center;
            let msg = if sub.checked == 0 {
                tr("pc.sub.pending")
            } else {
                tr("pc.no_episodes")
            };
            draw_text(s, look, &st, msg, Rect::new(l.x, l.y + 10, l.w, 24));
        }
    }

    fn render_desc(&self, s: &mut Surface, size: (u32, u32)) {
        let c = &self.palette;
        let look = &self.look;
        let r = Self::desc_rect(size);
        field_box(s, r, c.field, c.border);
        let text = match (self.episode(), self.sub()) {
            (Some(e), _) => e.description.clone(),
            (None, Some(sub)) => sub.description.clone(),
            _ => String::new(),
        };
        let st = style(look, false);
        let lines = wrap(look, &st, &text, r.w - 12);
        let max = ((r.h - 8) / 17) as usize;
        for (k, line) in lines.iter().take(max).enumerate() {
            let mut t = line.clone();
            if k + 1 == max && lines.len() > max {
                t.push_str(" …");
            }
            draw_text(
                s,
                look,
                &st,
                &t,
                Rect::new(r.x + 6, r.y + 4 + k as i32 * 17, r.w - 12, 17),
            );
        }
    }

    pub fn render(&self, size: (u32, u32)) -> Option<Surface> {
        self.ui.begin();
        let mut s = Surface::for_ui(size.0, size.1)?;
        let c = &self.palette;
        let look = &self.look;
        frame(&mut s, look, c, tr("pc.title"));
        let tools = [
            tr("pc.subscribe"),
            tr("pc.refresh"),
            tr("pc.import"),
            tr("pc.export"),
        ];
        for (k, label) in tools.iter().enumerate() {
            let r = Self::tool_rect(k as u8);
            ui_button(&mut s, c, &self.ui, r, c.field, true);
            let mut st = style(look, k == 0);
            st.halign = HAlign::Center;
            if k == 1 && self.refreshing > 0 {
                st.color = c.dim;
            }
            draw_text(&mut s, look, &st, label, r);
        }
        self.render_subs(&mut s, size);
        self.render_episodes(&mut s, size);
        self.render_desc(&mut s, size);
        let (status, error) = self.status_text();
        let mut st = style(look, false);
        if error {
            st.color = c.error;
        }
        draw_text(
            &mut s,
            look,
            &st,
            &status,
            Rect::new(PAD, Self::status_y(size), size.0 as i32 - 2 * PAD, 22),
        );
        foot_line(&mut s, c, size);
        let ep = self.episode();
        let load = match self.download_action() {
            Action::CancelDownload(..) => tr("pc.cancel"),
            Action::DeleteFile(..) => tr("pc.delete_file"),
            _ => tr("pc.download"),
        };
        let played = if ep.is_some_and(|e| e.status == Status::Played) {
            tr("pc.mark.unplayed")
        } else {
            tr("pc.mark.played")
        };
        let remove = if self.confirm_remove {
            tr("pc.remove.sure")
        } else {
            tr("pc.remove")
        };
        let labels = [tr("pc.play"), load, played, remove, tr("pc.close")];
        for (k, r) in Self::foot_buttons(size).into_iter().enumerate() {
            ui_button(&mut s, c, &self.ui, r, c.field, true);
            let mut st = style(look, k == 0);
            st.halign = HAlign::Center;
            let enabled = match k {
                0..=2 => ep.is_some(),
                3 => self.sub().is_some(),
                _ => true,
            };
            if !enabled {
                st.color = c.dim;
            }
            draw_text(&mut s, look, &st, labels[k], r);
        }
        Some(s)
    }
}

/// Sekunden als `M:SS` bzw. `H:MM:SS`.
pub fn clock(secs: u64) -> String {
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sub(url: &str, n: usize) -> Subscription {
        let mut s = Subscription::new(url);
        s.title = format!("Abo {url}");
        s.checked = 1;
        s.episodes = (0..n)
            .map(|k| Episode {
                guid: format!("{url}-{k}"),
                title: format!("Folge {k}"),
                url: format!("http://127.0.0.1:9/{k}.mp3"),
                duration_secs: Some(3725),
                published: Some(1_796_083_200),
                description: "Zeile eins\nZeile zwei".into(),
                ..Episode::default()
            })
            .collect();
        s
    }

    fn pane() -> PcPane {
        PcPane::open(
            MenuLook::fallback(Default::default()),
            vec![sub("a", 30), sub("b", 2)],
        )
    }

    #[test]
    fn layout_fits_and_hits() {
        let p = pane();
        let size = PC_SIZE;
        assert!(PcPane::sub_rows(size) >= 7);
        assert!(PcPane::ep_rows(size) >= 6);
        let d = PcPane::desc_rect(size);
        assert!(d.y >= PcPane::ep_rect(size).bottom());
        assert!(d.bottom() < PcPane::status_y(size));
        let b = PcPane::foot_buttons(size);
        assert!(b[4].right() <= size.0 as i32 - 8);
        assert!(PcPane::tool_rect(3).right() <= size.0 as i32 - 8);
        for t in [
            Target::Tool(0),
            Target::Tool(3),
            Target::Sub(1),
            Target::Episode(0),
            Target::Button(0),
            Target::Button(4),
        ] {
            let (x, y) = p.target_center(t, size).unwrap();
            assert_eq!(p.hit(x, y, size), Some(t), "{t:?}");
        }
        assert!(p.render(size).is_some());
    }

    #[test]
    fn selection_actions_and_details() {
        let mut p = pane();
        let size = PC_SIZE;
        assert_eq!(p.sub().unwrap().url, "a");
        assert_eq!(p.activate(Target::Button(0)), Action::None, "keine Folge");
        let (x, y) = p.target_center(Target::Episode(1), size).unwrap();
        assert_eq!(
            p.pointer(PointerEvent::DoubleClicked(x, y), size),
            Action::Play("a".into(), "a-1".into())
        );
        for _ in 0..12 {
            p.key(Some(Key::Down), None, KeyModifiers::default());
        }
        assert_eq!(p.episode().unwrap().guid, "a-13");
        assert!(p.scroll_ep > 0);
        assert_eq!(
            p.activate(Target::Button(1)),
            Action::Download("a".into(), "a-13".into())
        );
        p.downloads
            .insert(("a".into(), "a-13".into()), (500, Some(1000)));
        assert_eq!(
            p.activate(Target::Button(1)),
            Action::CancelDownload("a".into(), "a-13".into())
        );
        let e = p.episode().unwrap().clone();
        assert!(
            p.details("a", &e).contains("50 %"),
            "{}",
            p.details("a", &e)
        );
        assert!(p.details("a", &e).contains("1:02:05"));
        assert_eq!(
            p.activate(Target::Button(2)),
            Action::MarkPlayed("a".into(), "a-13".into(), true)
        );
        // anderes Abo: Folgenwahl zurückgesetzt
        p.key(Some(Key::PageDown), None, KeyModifiers::default());
        assert_eq!(p.sub().unwrap().url, "b");
        assert!(p.episode().is_none());
        // Abo entfernen mit Bestätigung
        assert_eq!(p.activate(Target::Button(3)), Action::Redraw);
        assert!(p.confirm_remove);
        assert_eq!(
            p.activate(Target::Button(3)),
            Action::Unsubscribe("b".into())
        );
        // neue Liste ohne „b“: Wahl springt aufs erste
        p.set_subs(vec![sub("a", 3)]);
        assert_eq!(p.sub().unwrap().url, "a");
        assert_eq!(p.activate(Target::Tool(0)), Action::Subscribe);
        assert_eq!(
            p.key(Some(Key::Insert), None, KeyModifiers::default()),
            Action::Subscribe
        );
        assert_eq!(p.activate(Target::Tool(1)), Action::Refresh);
        assert_eq!(p.activate(Target::Tool(2)), Action::Import);
        assert_eq!(p.activate(Target::Tool(3)), Action::Export);
        assert_eq!(p.activate(Target::Button(4)), Action::Close);
        assert_eq!(clock(3725), "1:02:05");
        assert_eq!(clock(65), "1:05");
        assert!(p.render(size).is_some());
        let empty = PcPane::open(MenuLook::fallback(Default::default()), Vec::new());
        assert!(empty.render(size).is_some());
        assert_eq!(
            empty.status_text().0,
            trf("pc.count", &[("subs", "0"), ("new", "0")])
        );
    }

    /// BUG-136: Abos und Folgen mit Bildlaufleiste (Mausrad, Bahn, Ziehen).
    #[test]
    fn both_lists_have_scrollbars() {
        let size = PC_SIZE;
        let subs: Vec<_> = (0..30).map(|k| sub(&format!("s{k}"), 40)).collect();
        let mut p = PcPane::open(MenuLook::fallback(Default::default()), subs);
        let selected = p.selected_ep.clone();
        crate::listbar_check::exercise(
            PcPane::sub_rect(size),
            PcPane::sub_rows(size),
            30,
            &mut |e| {
                if let Some(e) = e {
                    p.pointer(e, size);
                }
                p.scroll_sub
            },
        );
        crate::listbar_check::exercise(
            PcPane::ep_rect(size),
            PcPane::ep_rows(size),
            p.ep_count(),
            &mut |e| {
                if let Some(e) = e {
                    p.pointer(e, size);
                }
                p.scroll_ep
            },
        );
        assert_eq!(p.selected_ep, selected, "Leiste wählt keine Folge");
    }
}
