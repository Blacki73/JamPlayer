//! Dateiinfo-Fenster (V2, `docs/spec/ui-fileinfo.md` v0.1): eigenes Fenster in eigener
//! Gestaltung mit Farben und Schrift der Skin-Gruppe `menu` (sonst deren Vorgabe), ohne fremdes
//! Logo; im Kopf das JamPlayer-Symbol.
//!
//! Aufbau (Rückfrage 195): Kopf mit Symbol, „JamPlayer – Dateiinfo“ und Zähler „i / n“;
//! Pfadzeile mit Knöpfen Pfad kopieren, Ordner öffnen, vorheriger/nächster Eintrag;
//! Registerkarten „Allgemein“ und „Liedtext“; Felder Titel … Kommentar, Technik (Format,
//! Dauer, Qualität, Größe, Geändert, ReplayGain), Coverfeld; Fußleiste mit Meldung,
//! „Speichern“ und „Schließen“.
//!
//! Bedienung: Klick setzt die Schreibmarke, Ziehen/Umschalt markiert, Doppelklick markiert
//! alles; Tasten ←/→/Pos1/Ende (mit Umschalt), Rücktaste, Entf, Tab/Umschalt+Tab (nächstes
//! Feld), Eingabe (nächstes Feld bzw. neue Zeile im Liedtext), Strg+A/C/X/V, Strg+S speichert,
//! Escape schließt. Nicht schreibbare Formate: Felder nur lesbar (markieren/kopieren geht).

use std::path::{Path, PathBuf};

use jam_desktop::clipboard::Clipboard;
use jam_render::window::{Key, KeyModifiers, PointerButton, PointerEvent};
use jam_render::{Pargb, Rect, Surface};
use jam_skin_engine::menu::MenuLook;
use jam_skin_engine::text::{self, HAlign, TextStyle, VAlign};
use jam_tags::fileinfo::{self, FileInfo, TagFields};

use crate::i18n::{tr, trf};
use crate::textedit::TextEdit;

/// Schlüssel des Fensters (weitere Fenster).
pub const INFO_KEY: u64 = 3;
/// Größe des Fensters (Rückfrage 195: passt auf 640 × 480).
pub const INFO_SIZE: (u32, u32) = (600, 450);
/// Abstand zum Hauptfenster beim ersten Öffnen (§1 beobachtet).
pub const INFO_OFFSET: (i32, i32) = (80, 49);

/// Beschriftungen der bearbeitbaren Felder (§4; Schlüssel der Sprachdateien, V5).
pub const FIELD_LABELS: [&str; 8] = [
    "info.field.title",
    "info.field.artist",
    "info.field.album",
    "info.field.album_artist",
    "info.field.genre",
    "info.field.year",
    "info.field.track",
    "info.field.comment",
];
/// Beschriftungen der technischen Angaben (§4; Schlüssel der Sprachdateien, V5).
pub const TECH_LABELS: [&str; 6] = [
    "info.tech.format",
    "info.tech.duration",
    "info.tech.quality",
    "info.tech.size",
    "info.tech.modified",
    "info.tech.replaygain",
];

// Maße (Pixel)
const HEAD_H: i32 = 40;
const PATH_Y: i32 = 46;
const ROW_H: i32 = 22;
const BTN_W: i32 = 24;
const TAB_Y: i32 = 74;
const TAB_H: i32 = 24;
const BODY_Y: i32 = 104;
const LABEL_X: i32 = 16;
const VALUE_X: i32 = 140;
const FIELD_STEP: i32 = 22;
const FIELD_H: i32 = 20;
const TECH_STEP: i32 = 17;
const COVER: i32 = 104;
const FOOT_H: i32 = 38;
const FOOT_BTN: (i32, i32) = (96, 24);
/// Breite der Bildlaufleiste des Liedtexts (W4).
const LYR_BAR_W: i32 = 8;
/// Mindestlänge ihres Schiebers.
const LYR_THUMB_MIN: i32 = 12;

/// Registerkarte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    General,
    Lyrics,
}

/// Eingabefeld mit Fokus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Field(usize),
    Lyrics,
}

/// Bedienelement unter der Maus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Input(Focus),
    Tab(Tab),
    CopyPath,
    OpenFolder,
    Prev,
    Next,
    Save,
    Close,
    /// Kopf (Fenster verschieben)
    Head,
}

/// Was nach einer Rückfrage (oder ohne Änderungen sofort) geschehen soll.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum After {
    /// Fenster schließen
    Close,
    /// Eintrag `i` laden (Blättern)
    Goto(usize),
    /// Neue Einträge zeigen (erneutes F4)
    Replace(Vec<PathBuf>, usize),
}

/// Was das Hauptprogramm tun soll.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    None,
    Redraw,
    /// Fenster verschieben (Druck auf den Kopf)
    Drag,
    Save,
    OpenFolder,
    /// Ohne (weitere) Rückfrage ausführen
    Do(After),
    /// Speichern, danach (nur bei Erfolg) ausführen
    SaveThen(After),
}

/// Knöpfe der Rückfrage „Änderungen speichern?“ (Rückfrage 198).
pub const ASK_BUTTONS: [&str; 3] = ["info.ask.yes", "info.ask.no", "info.ask.cancel"];
/// Größe der Rückfrage.
const ASK_SIZE: (i32, i32) = (320, 112);

/// Offene Rückfrage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ask {
    pub after: After,
    /// Knopf mit Fokus (0 = Ja)
    pub button: usize,
}

/// Farben des Fensters: alle aus dem Skin oder alle aus der Vorgabe (BUG-017).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Palette {
    /// aus der Skin-Gruppe `menu`
    pub from_skin: bool,
    pub bg: u32,
    pub fg: u32,
    pub dim: u32,
    pub border: u32,
    pub field: u32,
    pub head: u32,
    pub select: u32,
    /// Schrift auf `select`
    pub select_fg: u32,
    pub line: u32,
    pub error: u32,
}

/// Kleinster Kontrast Schrift/Hintergrund (WCAG 2, Rückfrage 201).
pub const MIN_CONTRAST: f64 = 4.5;

/// Relative Leuchtdichte (WCAG 2) einer ARGB-Farbe.
fn luminance(c: u32) -> f64 {
    let lin = |v: u32| {
        let s = f64::from(v & 255) / 255.0;
        if s <= 0.039_28 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c >> 16) + 0.7152 * lin(c >> 8) + 0.0722 * lin(c)
}

/// Kontrastverhältnis zweier Farben (1 … 21).
pub fn contrast(a: u32, b: u32) -> f64 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// Farben der Vorgabe ([`MenuLook::fallback`]).
fn default_palette(look: &MenuLook) -> Palette {
    Palette {
        from_skin: false,
        bg: look.background,
        fg: look.font.color,
        dim: look.font_disabled.color,
        border: look.border1,
        field: 0xFFFF_FFFF,
        head: mix(look.background, look.highlight, 0.25),
        select: look.highlight,
        select_fg: look.font_selected.color,
        line: look.separator_color,
        error: 0xFFC0_2020,
    }
}

/// Farben und Schrift für das Fenster: aus der Skin-Gruppe `menu`, wenn sie `Texture` hat und
/// die Schrift auf Hintergrund und Eingabefeldern mindestens [`MIN_CONTRAST`] erreicht; sonst
/// insgesamt die Vorgabe (auch die Schrift).
pub fn palette(look: &MenuLook) -> (Palette, MenuLook) {
    let fallback = MenuLook::fallback(look.fonts.clone());
    let Some(bg) = look.texture_color(0) else {
        return (default_palette(&fallback), fallback);
    };
    let fg = look.font.color | 0xFF00_0000;
    let light = luminance(bg) > 0.18;
    // Eingabefelder etwas vom Hintergrund abgesetzt, weg von der Schriftfarbe
    let away = if luminance(fg) < luminance(bg) {
        0xFFFF_FFFF
    } else {
        0xFF00_0000
    };
    let field = mix(bg, away, 0.12);
    let select = look.texture_color(1).unwrap_or_else(|| mix(bg, fg, 0.3));
    let sel_font = look.font_selected.color | 0xFF00_0000;
    let select_fg = if contrast(sel_font, select) >= contrast(fg, select) {
        sel_font
    } else {
        fg
    };
    let p = Palette {
        from_skin: true,
        bg,
        fg,
        dim: look.font_disabled.color | 0xFF00_0000,
        border: look.border1 | 0xFF00_0000,
        field,
        head: mix(bg, select, 0.35),
        select,
        select_fg,
        line: mix(bg, fg, 0.3),
        error: if light { 0xFFC0_2020 } else { 0xFFFF_7070 },
    };
    if contrast(p.fg, p.bg) < MIN_CONTRAST || contrast(p.fg, p.field) < MIN_CONTRAST {
        return (default_palette(&fallback), fallback);
    }
    (p, look.clone())
}

/// Geöffnete Dateiinfo.
pub struct InfoPane {
    pub look: MenuLook,
    /// Einträge zum Blättern (Pfade) und der angezeigte
    pub items: Vec<PathBuf>,
    pub index: usize,
    /// Gelesene Daten; `None`, wenn die Datei nicht lesbar ist (Meldung)
    pub info: Option<FileInfo>,
    pub fields: Vec<TextEdit>,
    pub lyrics: TextEdit,
    pub tab: Tab,
    pub focus: Option<Focus>,
    pub cover: Option<Surface>,
    /// Meldung in der Fußleiste (Text, Fehler)
    pub message: Option<(String, bool)>,
    /// Lage (Bildschirm), soweit bekannt
    pub pos: Option<(i32, i32)>,
    pub generation: u64,
    selecting: bool,
    /// Schreibmarke und Textlänge, zu denen der Liedtext zuletzt der Schreibmarke gefolgt ist
    /// (W4: Rad und Leiste blättern frei, bis sich die Schreibmarke bewegt)
    lyrics_follow: (usize, usize),
    /// Schieber des Liedtexts wird gezogen: Griffpunkt im Schieber (W4)
    lyrics_drag: Option<i32>,
    /// Liedtext, wie er beim Laden gezeigt wurde (W5: LRC-Zeitmarken ausgeblendet). Solange
    /// der Text so bleibt, wird der gespeicherte Text unverändert zurückgeschrieben.
    lyrics_shown: String,
    /// Zeitmarken des angezeigten Liedtexts (X5: SYLT, Tag, `.lrc`)
    lyrics_synced: jam_tags::lrc::Synced,
    /// Hervorgehobene Zeile und ihre Farbe (`None` = fett), solange die Datei läuft (X5)
    lyrics_mark: Option<(usize, Option<u32>)>,
    /// Mitscrollen in ganzen Zeilen (X5)
    lyrics_sync_follow: crate::lyricsync::Follow,
    pub clipboard: Clipboard,
    /// Farben (Skin oder Vorgabe)
    pub palette: Palette,
    /// Offene Rückfrage „Änderungen speichern?“
    pub ask: Option<Ask>,
}

pub use crate::covers::decode_image;

/// Cover: eingebettet, sonst ein Bild im Ordner (`cover`, `folder`, `front`, `album`).
fn load_cover(info: Option<&FileInfo>, path: &Path) -> Option<Surface> {
    if let Some(s) = info
        .and_then(|i| i.cover.as_ref())
        .and_then(|c| decode_image(&c.data))
    {
        return Some(s);
    }
    let file = crate::desktop::cover_of(path)?;
    decode_image(&std::fs::read(file).ok()?)
}

fn fields_of(t: &TagFields) -> Vec<TextEdit> {
    [
        &t.title,
        &t.artist,
        &t.album,
        &t.album_artist,
        &t.genre,
        &t.year,
        &t.track,
        &t.comment,
    ]
    .iter()
    .map(|s| TextEdit::new(s, false))
    .collect()
}

impl InfoPane {
    /// Dateiinfo für `items[index]` öffnen.
    pub fn open(look: MenuLook, items: Vec<PathBuf>, index: usize) -> InfoPane {
        let (palette, look) = palette(&look);
        let mut p = InfoPane {
            palette,
            ask: None,
            look,
            items,
            index: 0,
            info: None,
            fields: Vec::new(),
            lyrics: TextEdit::new("", true),
            tab: Tab::General,
            focus: None,
            cover: None,
            message: None,
            pos: None,
            generation: 0,
            selecting: false,
            lyrics_follow: (usize::MAX, 0),
            lyrics_drag: None,
            lyrics_shown: String::new(),
            lyrics_synced: Default::default(),
            lyrics_mark: None,
            lyrics_sync_follow: Default::default(),
            clipboard: Clipboard::default(),
        };
        p.load(index);
        p
    }

    /// Eintrag `index` laden (Änderungen am bisherigen verfallen, Rückfrage 198).
    pub fn load(&mut self, index: usize) {
        self.index = index.min(self.items.len().saturating_sub(1));
        let path = self.path().to_path_buf();
        self.message = None;
        self.info = match fileinfo::read(&path) {
            Ok(i) => Some(i),
            Err(e) => {
                self.message = Some((trf("info.unreadable", &[("error", &e.to_string())]), true));
                None
            }
        };
        let tags = self
            .info
            .as_ref()
            .map(|i| i.tags.clone())
            .unwrap_or_default();
        self.fields = fields_of(&tags);
        // dieselbe Quelle wie die Infobox (X5): SYLT, Tag mit Zeitmarken, `.lrc`, Tag
        self.lyrics_synced = jam_tags::lyrics::load(&path, &tags.lyrics).synced;
        self.lyrics = TextEdit::new(&self.lyrics_synced.text, true);
        self.lyrics_shown = self.lyrics.text.clone();
        self.lyrics_mark = None;
        self.lyrics_sync_follow.reset();
        self.cover = load_cover(self.info.as_ref(), &path);
        if self.focus.is_none() && self.writable() {
            self.focus = Some(Focus::Field(0));
        }
        self.generation += 1;
    }

    /// Angezeigte Datei.
    pub fn path(&self) -> &Path {
        self.items
            .get(self.index)
            .map_or(Path::new(""), PathBuf::as_path)
    }

    /// Tags lassen sich schreiben.
    pub fn writable(&self) -> bool {
        self.info.as_ref().is_some_and(|i| i.writable)
    }

    /// Aktuelle Feldwerte.
    pub fn current(&self) -> TagFields {
        let f = |i: usize| {
            self.fields
                .get(i)
                .map(|t| t.text.clone())
                .unwrap_or_default()
        };
        TagFields {
            title: f(0),
            artist: f(1),
            album: f(2),
            album_artist: f(3),
            genre: f(4),
            year: f(5),
            track: f(6),
            comment: f(7),
            // unverändert angezeigter Liedtext: der gespeicherte (mit LRC-Zeitmarken, W5)
            lyrics: match &self.info {
                Some(i) if self.lyrics.text == self.lyrics_shown => i.tags.lyrics.clone(),
                _ => self.lyrics.text.clone(),
            },
        }
    }

    /// Ungespeicherte Änderungen.
    pub fn dirty(&self) -> bool {
        self.info.as_ref().is_some_and(|i| i.tags != self.current())
    }

    /// Zähler „i / n“.
    pub fn counter(&self) -> String {
        format!("{} / {}", self.index + 1, self.items.len())
    }

    fn edit(&mut self, f: Focus) -> &mut TextEdit {
        match f {
            Focus::Field(i) => &mut self.fields[i],
            Focus::Lyrics => &mut self.lyrics,
        }
    }

    // ---------------------------------------------------------------- Maße

    fn input_rect(f: Focus, size: (u32, u32)) -> Rect {
        let w = size.0 as i32;
        match f {
            Focus::Field(i) => Rect::new(
                VALUE_X,
                BODY_Y + i as i32 * FIELD_STEP,
                w - VALUE_X - LABEL_X,
                FIELD_H,
            ),
            Focus::Lyrics => Rect::new(8, BODY_Y, w - 16, size.1 as i32 - FOOT_H - BODY_Y - 8),
        }
    }

    /// Liedtext (W4): (Zeilen, ganz sichtbare Zeilen, größter Bildlauf in Zeilen).
    fn lyrics_metrics(&self, size: (u32, u32)) -> (i32, i32, i32) {
        let r = Self::input_rect(Focus::Lyrics, size);
        let visible = ((r.h - 2) / self.line_height()).max(1);
        let lines = self.lyrics.lines().len() as i32;
        (lines, visible, (lines - visible).max(0))
    }

    /// Bildlaufleiste des Liedtexts (W4), nur wenn er nicht passt: Bahn und Schieber (oben,
    /// Länge). Länge Bahn · sichtbare / alle Zeilen, mindestens [`LYR_THUMB_MIN`].
    fn lyrics_bar(&self, size: (u32, u32)) -> Option<(Rect, i32, i32)> {
        let (lines, visible, max) = self.lyrics_metrics(size);
        if max == 0 {
            return None;
        }
        let r = Self::input_rect(Focus::Lyrics, size);
        let track = Rect::new(r.right() - 1 - LYR_BAR_W, r.y + 1, LYR_BAR_W, r.h - 2);
        let len = (track.h * visible / lines).clamp(LYR_THUMB_MIN.min(track.h), track.h);
        let top = track.y + (track.h - len) * self.lyrics.scroll.clamp(0, max) / max;
        Some((track, top, len))
    }

    /// Wiedergabe (X5): `playing` ist die laufende Datei, `pos_ms` die Position der Engine,
    /// `color` die Farbe des laufenden Playlist-Eintrags im Skin. Läuft die angezeigte Datei
    /// und ist ihr Liedtext zeitgestempelt und unverändert, wird die aktuelle Zeile
    /// hervorgehoben (Farbe mit ausreichendem Kontrast zum Feld, sonst fett) und auf der Karte
    /// „Liedtext“ ins obere Drittel geblättert (ruht 5 s nach eigenem Blättern). `true` bei
    /// Änderung.
    pub fn set_play_position(
        &mut self,
        playing: Option<&Path>,
        pos_ms: u64,
        color: Option<u32>,
        now: std::time::Instant,
    ) -> bool {
        let line = if playing == Some(self.path()) && self.lyrics.text == self.lyrics_shown {
            self.lyrics_synced.current_line(pos_ms)
        } else {
            None
        };
        let color = color.filter(|&c| contrast(c, self.palette.field) >= MIN_CONTRAST);
        let mark = line.map(|l| (l, color));
        let mut changed = mark != self.lyrics_mark;
        self.lyrics_mark = mark;
        if self.tab == Tab::Lyrics {
            let (_, visible, max) = self.lyrics_metrics(INFO_SIZE);
            let target = line.map(|l| crate::lyricsync::target(l as i32, 1, visible, max));
            let cur = self.lyrics.scroll;
            if let Some(to) = self.lyrics_sync_follow.tick(now, cur, target) {
                self.lyrics.scroll = to.clamp(0, max);
                changed |= self.lyrics.scroll != cur;
            }
        }
        if changed {
            self.generation += 1;
        }
        changed
    }

    /// Hervorgehobene Liedtextzeile (X5).
    #[cfg(test)]
    pub fn lyrics_mark(&self) -> Option<(usize, Option<u32>)> {
        self.lyrics_mark
    }

    /// Läuft das Mitscrollen des Liedtexts (schnellerer Takt)?
    pub fn lyrics_moving(&self) -> bool {
        self.lyrics_sync_follow.moving()
    }

    /// Bildlauf des Liedtexts auf `line` (begrenzt) durch den Nutzer; `true` bei Änderung.
    fn lyrics_scroll_to(&mut self, line: i32, size: (u32, u32)) -> bool {
        self.lyrics_sync_follow
            .user_scrolled(std::time::Instant::now());
        let (_, _, max) = self.lyrics_metrics(size);
        let to = line.clamp(0, max);
        if to == self.lyrics.scroll {
            return false;
        }
        self.lyrics.scroll = to;
        self.generation += 1;
        true
    }

    fn path_buttons(size: (u32, u32)) -> [(Target, Rect); 4] {
        let w = size.0 as i32;
        let x0 = w - 8 - 4 * (BTN_W + 2);
        let r = |k: i32| Rect::new(x0 + 2 + k * (BTN_W + 2), PATH_Y, BTN_W, ROW_H);
        [
            (Target::CopyPath, r(0)),
            (Target::OpenFolder, r(1)),
            (Target::Prev, r(2)),
            (Target::Next, r(3)),
        ]
    }

    fn tab_rect(t: Tab, size: (u32, u32)) -> Rect {
        let half = (size.0 as i32 - 16) / 2;
        match t {
            Tab::General => Rect::new(8, TAB_Y, half, TAB_H),
            Tab::Lyrics => Rect::new(8 + half, TAB_Y, size.0 as i32 - 16 - half, TAB_H),
        }
    }

    fn foot_buttons(size: (u32, u32)) -> [(Target, Rect); 2] {
        let (w, h) = (size.0 as i32, size.1 as i32);
        let y = h - FOOT_H + (FOOT_H - FOOT_BTN.1) / 2;
        [
            (
                Target::Save,
                Rect::new(w - 8 - 2 * FOOT_BTN.0 - 8, y, FOOT_BTN.0, FOOT_BTN.1),
            ),
            (
                Target::Close,
                Rect::new(w - 8 - FOOT_BTN.0, y, FOOT_BTN.0, FOOT_BTN.1),
            ),
        ]
    }

    fn cover_rect(size: (u32, u32)) -> Rect {
        let tech_y = BODY_Y + FIELD_LABELS.len() as i32 * FIELD_STEP + 14;
        Rect::new(size.0 as i32 - LABEL_X - COVER, tech_y, COVER, COVER)
    }

    /// Bedienelement bei (x, y).
    pub fn hit(&self, x: i32, y: i32, size: (u32, u32)) -> Option<Target> {
        for (t, r) in Self::path_buttons(size)
            .into_iter()
            .chain(Self::foot_buttons(size))
        {
            if r.contains(x, y) {
                return Some(t);
            }
        }
        for t in [Tab::General, Tab::Lyrics] {
            if Self::tab_rect(t, size).contains(x, y) {
                return Some(Target::Tab(t));
            }
        }
        match self.tab {
            Tab::General => {
                for i in 0..FIELD_LABELS.len() {
                    if Self::input_rect(Focus::Field(i), size).contains(x, y) {
                        return Some(Target::Input(Focus::Field(i)));
                    }
                }
            }
            Tab::Lyrics => {
                if Self::input_rect(Focus::Lyrics, size).contains(x, y) {
                    return Some(Target::Input(Focus::Lyrics));
                }
            }
        }
        (y < HEAD_H).then_some(Target::Head)
    }

    // ---------------------------------------------------------------- Zeichnen

    fn style(&self, bold: bool) -> TextStyle {
        let mut s = self.look.font.clone();
        s.bold = bold;
        s.halign = HAlign::Left;
        s.valign = VAlign::Center;
        s
    }

    fn measure(&self, txt: &str) -> i32 {
        if txt.is_empty() {
            return 0;
        }
        text::measure(&self.look.fonts, &self.style(false), txt).unwrap_or(0)
    }

    fn line_height(&self) -> i32 {
        text::line_height(&self.look.fonts, &self.style(false))
            .unwrap_or(16)
            .max(12)
    }

    fn draw_text(&self, s: &mut Surface, st: &TextStyle, txt: &str, rect: Rect, clip: Rect) {
        if txt.is_empty() || rect.w <= 0 {
            return;
        }
        let clip = clip.intersect(&s.bounds());
        if let Some(l) = text::layout_text_in(&self.look.fonts, st, txt, rect, clip, s.bounds()) {
            text::draw_mask(s, &l.mask, l.color, &clip);
        }
    }

    fn colors(&self) -> Palette {
        self.palette.clone()
    }

    /// Ausführen bzw. bei ungespeicherten Änderungen erst nachfragen (Rückfrage 198).
    pub fn request(&mut self, after: After) -> Action {
        self.generation += 1;
        if self.dirty() {
            self.selecting = false;
            self.ask = Some(Ask { after, button: 0 });
            Action::Redraw
        } else {
            Action::Do(after)
        }
    }

    /// Knopf `k` der Rückfrage (0 Ja, 1 Nein, 2 Abbrechen).
    pub fn answer(&mut self, k: usize) -> Action {
        self.generation += 1;
        let Some(ask) = self.ask.take() else {
            return Action::None;
        };
        match k {
            0 => Action::SaveThen(ask.after),
            1 => Action::Do(ask.after),
            _ => Action::Redraw,
        }
    }

    fn ask_rect(size: (u32, u32)) -> Rect {
        let (w, h) = (size.0 as i32, size.1 as i32);
        Rect::new(
            (w - ASK_SIZE.0) / 2,
            (h - ASK_SIZE.1) / 2,
            ASK_SIZE.0,
            ASK_SIZE.1,
        )
    }

    /// Knöpfe der Rückfrage.
    pub fn ask_buttons(size: (u32, u32)) -> [Rect; 3] {
        let r = Self::ask_rect(size);
        let (bw, bh, gap) = (90, 24, 10);
        let x0 = r.x + (r.w - 3 * bw - 2 * gap) / 2;
        let y = r.bottom() - bh - 14;
        [0, 1, 2].map(|k| Rect::new(x0 + k * (bw + gap), y, bw, bh))
    }

    fn render_ask(&self, s: &mut Surface, size: (u32, u32), c: &Palette) {
        let Some(ask) = self.ask.as_ref() else {
            return;
        };
        let all = s.bounds();
        // Fenster abdunkeln, Abfrage darüber
        s.fill_rect(all, Pargb::from_argb(0x6000_0000), &all);
        let r = Self::ask_rect(size);
        s.fill_rect(r, Pargb::from_argb(c.bg), &all);
        outline(s, r, c.border);
        let head = Rect::new(r.x + 1, r.y + 1, r.w - 2, 30);
        s.fill_rect(head, Pargb::from_argb(c.head), &all);
        let mut st = self.style(true);
        st.halign = HAlign::Center;
        self.draw_text(s, &st, tr("info.ask.save"), head, head);
        let name = self
            .path()
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut st = self.style(false);
        st.halign = HAlign::Center;
        let line = Rect::new(r.x + 8, r.y + 34, r.w - 16, 24);
        self.draw_text(s, &st, &name, line, line);
        for (k, b) in Self::ask_buttons(size).into_iter().enumerate() {
            let focused = ask.button == k;
            field_box(s, b, if focused { c.select } else { c.field }, c.border);
            let mut st = self.style(focused);
            st.halign = HAlign::Center;
            if focused {
                st.color = c.select_fg;
            }
            self.draw_text(s, &st, tr(ASK_BUTTONS[k]), b, b);
        }
    }

    fn ask_key(&mut self, k: Option<Key>, text: Option<&str>, m: KeyModifiers) -> Action {
        let Some(ask) = self.ask.as_mut() else {
            return Action::None;
        };
        self.generation += 1;
        match (k, text.map(str::to_lowercase).as_deref()) {
            (_, Some("j")) => self.answer(0),
            (_, Some("n")) => self.answer(1),
            (Some(Key::Escape), _) => self.answer(2),
            (Some(Key::Enter | Key::Space), _) => {
                let b = ask.button;
                self.answer(b)
            }
            (Some(Key::Left), _) => {
                ask.button = (ask.button + 2) % 3;
                Action::Redraw
            }
            (Some(Key::Right), _) => {
                ask.button = (ask.button + 1) % 3;
                Action::Redraw
            }
            (Some(Key::Tab), _) => {
                ask.button = if m.shift {
                    (ask.button + 2) % 3
                } else {
                    (ask.button + 1) % 3
                };
                Action::Redraw
            }
            _ => Action::None,
        }
    }

    /// Bild des Fensters.
    pub fn render(&mut self, size: (u32, u32)) -> Option<Surface> {
        let mut s = Surface::new(size.0, size.1)?;
        let c = self.colors();
        let all = s.bounds();
        let (w, h) = (size.0 as i32, size.1 as i32);
        s.fill_rect(all, Pargb::from_argb(c.bg), &all);
        outline(&mut s, all, c.border);
        // Kopf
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
        let bold = self.style(true);
        self.draw_text(
            &mut s,
            &bold,
            &format!("JamPlayer – {}", tr("info.title")),
            Rect::new(46, 0, w - 160, HEAD_H),
            all,
        );
        let mut right = self.style(true);
        right.halign = HAlign::Right;
        self.draw_text(
            &mut s,
            &right,
            &self.counter(),
            Rect::new(w - 120, 0, 108, HEAD_H),
            all,
        );
        // Pfadzeile
        let path_box = Rect::new(8, PATH_Y, w - 16 - 4 * (BTN_W + 2) - 4, ROW_H);
        field_box(&mut s, path_box, c.field, c.border);
        let path = self.path().display().to_string();
        let inner = Rect::new(path_box.x + 4, path_box.y, path_box.w - 8, path_box.h);
        self.draw_text(&mut s, &self.style(false), &path, inner, inner);
        for (t, r) in Self::path_buttons(size) {
            let enabled = match t {
                Target::Prev => self.index > 0,
                Target::Next => self.index + 1 < self.items.len(),
                _ => true,
            };
            button(&mut s, r, c.field, c.border);
            let col = if enabled { c.fg } else { c.dim };
            draw_icon(&mut s, t, r, col);
        }
        // Registerkarten
        for (t, label) in [
            (Tab::General, tr("info.tab.general")),
            (Tab::Lyrics, tr("info.tab.lyrics")),
        ] {
            let r = Self::tab_rect(t, size);
            let on = self.tab == t;
            s.fill_rect(
                r,
                Pargb::from_argb(if on { c.select } else { c.field }),
                &all,
            );
            outline(&mut s, r, c.border);
            let mut st = self.style(on);
            st.halign = HAlign::Center;
            if on {
                st.color = c.select_fg;
            }
            self.draw_text(&mut s, &st, label, r, r);
        }
        match self.tab {
            Tab::General => self.render_general(&mut s, size, &c),
            Tab::Lyrics => self.render_input(&mut s, Focus::Lyrics, size, &c),
        }
        // Fußleiste
        let foot_y = h - FOOT_H;
        s.fill_rect(
            Rect::new(8, foot_y, w - 16, 1),
            Pargb::from_argb(c.line),
            &all,
        );
        let (msg, err) = match &self.message {
            _ if self.ask.is_some() => (String::new(), false),
            Some((m, e)) => (m.clone(), *e),
            None if self.dirty() => (tr("info.dirty").into(), false),
            None if self.info.is_some() && !self.writable() => (tr("info.readonly").into(), false),
            None => (String::new(), false),
        };
        let mut st = self.style(false);
        if err {
            st.color = c.error;
        }
        let msg_rect = Rect::new(12, foot_y, w - 2 * FOOT_BTN.0 - 40, FOOT_H);
        self.draw_text(&mut s, &st, &msg, msg_rect, msg_rect);
        for (t, r) in Self::foot_buttons(size) {
            let (label, enabled) = match t {
                Target::Save => (tr("info.save"), self.writable()),
                _ => (tr("info.close"), true),
            };
            button(&mut s, r, c.field, c.border);
            let mut st = self.style(false);
            st.halign = HAlign::Center;
            if !enabled {
                st.color = c.dim;
            }
            self.draw_text(&mut s, &st, label, r, r);
        }
        self.render_ask(&mut s, size, &c);
        Some(s)
    }

    fn render_general(&mut self, s: &mut Surface, size: (u32, u32), c: &Palette) {
        let all = s.bounds();
        let w = size.0 as i32;
        let bold = self.style(true);
        for (i, label) in FIELD_LABELS.iter().enumerate() {
            let y = BODY_Y + i as i32 * FIELD_STEP;
            self.draw_text(
                s,
                &bold,
                tr(label),
                Rect::new(LABEL_X, y, VALUE_X - LABEL_X - 4, FIELD_H),
                all,
            );
            self.render_input(s, Focus::Field(i), size, c);
        }
        let sep_y = BODY_Y + FIELD_LABELS.len() as i32 * FIELD_STEP + 6;
        s.fill_rect(
            Rect::new(LABEL_X, sep_y, w - 2 * LABEL_X, 1),
            Pargb::from_argb(c.line),
            &all,
        );
        let values = self.tech_values();
        let cover = Self::cover_rect(size);
        let value_w = cover.x - VALUE_X - 8;
        for (i, (label, v)) in TECH_LABELS.iter().zip(&values).enumerate() {
            let y = sep_y + 8 + i as i32 * TECH_STEP;
            self.draw_text(
                s,
                &bold,
                tr(label),
                Rect::new(LABEL_X, y, VALUE_X - LABEL_X - 4, TECH_STEP),
                all,
            );
            let r = Rect::new(VALUE_X, y, value_w, TECH_STEP);
            self.draw_text(s, &self.style(false), v, r, r);
        }
        // Coverfeld: gestrichelter Rahmen, Bild eingepasst
        dashed(s, cover, c.border);
        if let Some(img) = self.cover.as_ref() {
            let inner = Rect::new(cover.x + 2, cover.y + 2, cover.w - 4, cover.h - 4);
            blit_fit(s, img, inner);
        }
    }

    /// Technische Angaben (§2/§4) als Text.
    pub fn tech_values(&self) -> [String; 6] {
        let Some(i) = self.info.as_ref() else {
            return Default::default();
        };
        [
            i.format
                .clone()
                .unwrap_or_else(|| tr("info.unknown").into()),
            i.duration
                .map(fileinfo::duration_text)
                .unwrap_or_else(|| "-".into()),
            fileinfo::quality_text(i),
            fileinfo::size_text(i.stamp.size),
            i.stamp
                .modified
                .map(fileinfo::date_text)
                .unwrap_or_else(|| "-".into()),
            fileinfo::replay_gain_text(i),
        ]
    }

    fn render_input(&mut self, s: &mut Surface, f: Focus, size: (u32, u32), c: &Palette) {
        let r = Self::input_rect(f, size);
        let focused = self.focus == Some(f);
        field_box(
            s,
            r,
            if self.writable() { c.field } else { c.bg },
            if focused { c.select } else { c.border },
        );
        let inner = Rect::new(r.x + 4, r.y + 1, r.w - 8, r.h - 2);
        let st = {
            let mut st = self.style(false);
            if !self.writable() {
                st.color = c.dim;
            }
            st
        };
        let lh = self.line_height();
        match f {
            Focus::Field(i) => {
                // Bildlauf: Schreibmarke sichtbar halten
                let (caret_x, sel) = {
                    let t = &self.fields[i];
                    let sel = t
                        .selection()
                        .map(|(a, b)| (self.measure(&t.text[..a]), self.measure(&t.text[..b])));
                    (self.measure(&t.text[..t.cursor]), sel)
                };
                let t = &mut self.fields[i];
                if caret_x - t.scroll > inner.w - 2 {
                    t.scroll = caret_x - inner.w + 2;
                }
                if caret_x < t.scroll {
                    t.scroll = caret_x;
                }
                let scroll = t.scroll;
                let txt = t.text.clone();
                if let Some((a, b)) = sel.filter(|_| focused) {
                    let sr = Rect::new(inner.x + a - scroll, inner.y + 1, b - a, inner.h - 2);
                    s.fill_rect(sr, Pargb::from_argb(c.select), &inner);
                }
                let tr = Rect::new(inner.x - scroll, inner.y, inner.w + scroll + 2000, inner.h);
                self.draw_text(s, &st, &txt, tr, inner);
                if focused {
                    let x = inner.x + caret_x - scroll;
                    s.fill_rect(
                        Rect::new(x, inner.y + 2, 1, inner.h - 4),
                        Pargb::from_argb(c.fg),
                        &inner,
                    );
                }
            }
            Focus::Lyrics => {
                let visible = (inner.h / lh).max(1);
                let (line, _) = self.lyrics.line_col();
                let (_, _, max) = self.lyrics_metrics(size);
                // der Schreibmarke nur folgen, wenn sie sich bewegt hat (W4)
                let follow = (self.lyrics.cursor, self.lyrics.text.len());
                let t = &mut self.lyrics;
                if follow != self.lyrics_follow {
                    self.lyrics_follow = follow;
                    if (line as i32) < t.scroll {
                        t.scroll = line as i32;
                    }
                    if line as i32 >= t.scroll + visible {
                        t.scroll = line as i32 - visible + 1;
                    }
                }
                t.scroll = t.scroll.clamp(0, max);
                let scroll = t.scroll;
                // Bildlaufleiste rechts (W4)
                let inner = match self.lyrics_bar(size) {
                    Some((track, top, len)) => {
                        s.fill_rect(track, Pargb::from_argb(c.bg), &r);
                        s.fill_rect(
                            Rect::new(track.x + 1, top, track.w - 2, len),
                            Pargb::from_argb(c.dim),
                            &r,
                        );
                        Rect::new(inner.x, inner.y, inner.w - LYR_BAR_W - 2, inner.h)
                    }
                    None => inner,
                };
                let t = &self.lyrics;
                let lines: Vec<(usize, String)> = t
                    .lines()
                    .into_iter()
                    .map(|(k, l)| (k, l.to_owned()))
                    .collect();
                let sel = t.selection();
                let cursor = t.cursor;
                for (n, (start, l)) in lines.iter().enumerate().skip(scroll.max(0) as usize) {
                    let y = inner.y + (n as i32 - scroll) * lh;
                    if y >= inner.bottom() {
                        break;
                    }
                    let end = start + l.len();
                    if let Some((a, b)) = sel.filter(|_| focused) {
                        let (sa, sb) = (a.max(*start), b.min(end + 1));
                        if sa < sb || (a <= *start && b > end) {
                            let xa = self.measure(&l[..sa.min(end) - start]);
                            let xb = if b > end {
                                self.measure(l) + 4
                            } else {
                                self.measure(&l[..sb - start])
                            };
                            s.fill_rect(
                                Rect::new(inner.x + xa, y, (xb - xa).max(0), lh),
                                Pargb::from_argb(c.select),
                                &inner,
                            );
                        }
                    }
                    let lr = Rect::new(inner.x, y, inner.w + 2000, lh);
                    // aktuelle Zeile des synchronen Liedtexts (X5)
                    match self.lyrics_mark.filter(|m| m.0 == n) {
                        Some((_, color)) => {
                            let mut hs = st.clone();
                            match color {
                                Some(c) => hs.color = c,
                                None => hs.bold = true,
                            }
                            self.draw_text(s, &hs, l, lr, inner);
                        }
                        None => self.draw_text(s, &st, l, lr, inner),
                    }
                    if focused && cursor >= *start && cursor <= end {
                        let x = inner.x + self.measure(&l[..cursor - start]);
                        s.fill_rect(
                            Rect::new(x, y + 1, 1, lh - 2),
                            Pargb::from_argb(c.fg),
                            &inner,
                        );
                    }
                }
            }
        }
    }

    // ---------------------------------------------------------------- Bedienung

    /// Index im Feld `f` zu der Mausposition (x, y).
    fn index_at(&self, f: Focus, x: i32, y: i32, size: (u32, u32)) -> usize {
        let r = Self::input_rect(f, size);
        let inner_x = r.x + 4;
        let (t, line_txt, start) = match f {
            Focus::Field(i) => {
                let t = &self.fields[i];
                (t, t.text.as_str(), 0)
            }
            Focus::Lyrics => {
                let t = &self.lyrics;
                let lh = self.line_height();
                let n = ((y - r.y - 1) / lh + t.scroll).max(0) as usize;
                let lines = t.lines();
                match lines.get(n).or(lines.last()) {
                    Some(&(k, l)) => (t, l, k),
                    None => (t, "", 0),
                }
            }
        };
        let scroll = if matches!(f, Focus::Field(_)) {
            t.scroll
        } else {
            0
        };
        let px = x - inner_x + scroll;
        let mut best = (0usize, i32::MAX);
        let mut idx: Vec<usize> = line_txt.char_indices().map(|(k, _)| k).collect();
        idx.push(line_txt.len());
        for k in idx {
            let d = (self.measure(&line_txt[..k]) - px).abs();
            if d < best.1 {
                best = (k, d);
            }
        }
        start + best.0
    }

    /// Mausereignis (Fensterkoordinaten).
    pub fn pointer(&mut self, ev: PointerEvent, mods: KeyModifiers, size: (u32, u32)) -> Action {
        if self.ask.is_some() {
            // nur die Knöpfe der Rückfrage
            if let PointerEvent::Pressed(x, y, PointerButton::Left) = ev {
                if let Some(k) = Self::ask_buttons(size)
                    .iter()
                    .position(|b| b.contains(x, y))
                {
                    return self.answer(k);
                }
            }
            return Action::None;
        }
        match ev {
            PointerEvent::Pressed(x, y, PointerButton::Left) => {
                // Bildlaufleiste des Liedtexts (W4): Schieber ziehen, Bahn seitenweise
                if let Some((track, top, len)) = self.lyrics_bar(size) {
                    if self.tab == Tab::Lyrics && track.contains(x, y) {
                        if (top..top + len).contains(&y) {
                            self.lyrics_drag = Some(y - top);
                            return Action::None;
                        }
                        let (_, visible, _) = self.lyrics_metrics(size);
                        let to = self.lyrics.scroll + if y < top { -visible } else { visible };
                        return if self.lyrics_scroll_to(to, size) {
                            Action::Redraw
                        } else {
                            Action::None
                        };
                    }
                }
                let Some(t) = self.hit(x, y, size) else {
                    return Action::None;
                };
                self.generation += 1;
                match t {
                    Target::Input(f) => {
                        let i = self.index_at(f, x, y, size);
                        let extend = mods.shift && self.focus == Some(f);
                        self.focus = Some(f);
                        self.edit(f).move_to(i, extend);
                        self.selecting = true;
                        Action::Redraw
                    }
                    Target::Tab(tab) => {
                        self.tab = tab;
                        self.focus = match tab {
                            Tab::General => Some(Focus::Field(0)),
                            Tab::Lyrics => Some(Focus::Lyrics),
                        };
                        Action::Redraw
                    }
                    Target::CopyPath => {
                        let p = self.path().display().to_string();
                        self.clipboard.set(&p);
                        self.message = Some((tr("info.path_copied").into(), false));
                        Action::Redraw
                    }
                    Target::OpenFolder => Action::OpenFolder,
                    Target::Prev if self.index > 0 => self.request(After::Goto(self.index - 1)),
                    Target::Next if self.index + 1 < self.items.len() => {
                        self.request(After::Goto(self.index + 1))
                    }
                    Target::Save if self.writable() => Action::Save,
                    Target::Close => self.request(After::Close),
                    Target::Head => Action::Drag,
                    _ => Action::None,
                }
            }
            PointerEvent::DoubleClicked(x, y) => {
                if let Some(Target::Input(f)) = self.hit(x, y, size) {
                    self.focus = Some(f);
                    self.edit(f).select_all();
                    self.selecting = false;
                    self.generation += 1;
                    return Action::Redraw;
                }
                Action::None
            }
            PointerEvent::Moved(_, y) if self.lyrics_drag.is_some() => {
                let (Some(grab), Some((track, _, len))) = (self.lyrics_drag, self.lyrics_bar(size))
                else {
                    return Action::None;
                };
                let (_, _, max) = self.lyrics_metrics(size);
                let free = track.h - len;
                if free <= 0 {
                    return Action::None;
                }
                let pos = (y - grab - track.y).clamp(0, free);
                let line = (pos * max + free / 2) / free;
                if self.lyrics_scroll_to(line, size) {
                    Action::Redraw
                } else {
                    Action::None
                }
            }
            PointerEvent::Moved(x, y) if self.selecting => {
                let Some(f) = self.focus else {
                    return Action::None;
                };
                let i = self.index_at(f, x, y, size);
                let t = self.edit(f);
                if t.cursor == i {
                    return Action::None;
                }
                t.move_to(i, true);
                self.generation += 1;
                Action::Redraw
            }
            PointerEvent::Released(..) | PointerEvent::Left | PointerEvent::Cancel => {
                self.selecting = false;
                self.lyrics_drag = None;
                Action::None
            }
            PointerEvent::Wheel(_, _, notches) if self.tab == Tab::Lyrics => {
                // drei Zeilen je Raste, höchstens bis die letzte Zeile unten steht (W4)
                let to = self.lyrics.scroll - notches.round() as i32 * 3;
                if self.lyrics_scroll_to(to, size) {
                    Action::Redraw
                } else {
                    Action::None
                }
            }
            _ => Action::None,
        }
    }

    fn focus_order(&self) -> Vec<Focus> {
        match self.tab {
            Tab::General => (0..FIELD_LABELS.len()).map(Focus::Field).collect(),
            Tab::Lyrics => vec![Focus::Lyrics],
        }
    }

    fn move_focus(&mut self, back: bool) {
        let order = self.focus_order();
        let k = self
            .focus
            .and_then(|f| order.iter().position(|o| *o == f))
            .unwrap_or(0);
        let n = order.len();
        let next = if back { (k + n - 1) % n } else { (k + 1) % n };
        self.focus = Some(order[next]);
        self.edit(order[next]).select_all();
    }

    /// Taste (mit eingegebenem Text).
    pub fn key(&mut self, k: Option<Key>, text: Option<&str>, m: KeyModifiers) -> Action {
        if self.ask.is_some() {
            return self.ask_key(k, text, m);
        }
        self.generation += 1;
        // Tasten im Liedtext bewegen Schreibmarke und Bildlauf: Mitscrollen ruht (X5)
        if self.focus == Some(Focus::Lyrics) {
            self.lyrics_sync_follow
                .user_scrolled(std::time::Instant::now());
        }
        let writable = self.writable();
        if let (Some(t), false, false) = (text, m.ctrl, m.alt) {
            if let (Some(f), true) = (self.focus, writable) {
                self.edit(f).insert(t);
                self.message = None;
                return Action::Redraw;
            }
            return Action::None;
        }
        let Some(k) = k else {
            return Action::None;
        };
        match k {
            Key::Escape => return self.request(After::Close),
            Key::Char('s') if m.ctrl => {
                return if writable { Action::Save } else { Action::None };
            }
            Key::Tab => {
                self.move_focus(m.shift);
                return Action::Redraw;
            }
            _ => {}
        }
        let Some(f) = self.focus else {
            return Action::None;
        };
        let multi = f == Focus::Lyrics;
        if multi {
            // nach einer Taste wieder der Schreibmarke folgen (W4)
            self.lyrics_follow = (usize::MAX, 0);
        }
        let before = self.current();
        match k {
            Key::Left => self.edit(f).left(m.shift),
            Key::Right => self.edit(f).right(m.shift),
            Key::Home => self.edit(f).home(m.shift),
            Key::End => self.edit(f).end(m.shift),
            Key::Up if multi => self.edit(f).up(m.shift),
            Key::Down if multi => self.edit(f).down(m.shift),
            // Bild ↑/↓ im Liedtext: Schreibmarke und Bildlauf eine Seite (W4)
            Key::PageUp | Key::PageDown if multi => {
                let (_, page, _) = self.lyrics_metrics(INFO_SIZE);
                let down = k == Key::PageDown;
                for _ in 0..page {
                    if down {
                        self.edit(f).down(m.shift);
                    } else {
                        self.edit(f).up(m.shift);
                    }
                }
                let to = self.lyrics.scroll + if down { page } else { -page };
                self.lyrics_scroll_to(to, INFO_SIZE);
            }
            Key::Up => self.move_focus(true),
            Key::Down => self.move_focus(false),
            Key::Enter if multi && writable => self.edit(f).insert("\n"),
            Key::Enter => self.move_focus(false),
            Key::Backspace if writable => self.edit(f).backspace(),
            Key::Delete if writable => self.edit(f).delete(),
            Key::Char('a') if m.ctrl => self.edit(f).select_all(),
            Key::Char('c') if m.ctrl => {
                let s = self.edit(f).selected_text();
                if !s.is_empty() {
                    self.clipboard.set(&s);
                }
            }
            Key::Char('x') if m.ctrl && writable => {
                let s = self.edit(f).selected_text();
                if !s.is_empty() {
                    self.clipboard.set(&s);
                    self.edit(f).delete_selection();
                }
            }
            Key::Char('v') if m.ctrl && writable => {
                let s = self.clipboard.get();
                self.edit(f).insert(&s);
            }
            _ => return Action::None,
        }
        if self.current() != before {
            self.message = None;
        }
        Action::Redraw
    }
}

/// Mischung zweier ARGB-Farben (`t` = Anteil von `b`), deckend.
pub(crate) fn mix(a: u32, b: u32, t: f32) -> u32 {
    let ch = |s: u32| {
        let (x, y) = (((a >> s) & 255) as f32, ((b >> s) & 255) as f32);
        ((x + (y - x) * t).round() as u32) << s
    };
    0xFF00_0000 | ch(16) | ch(8) | ch(0)
}

pub(crate) fn outline(s: &mut Surface, r: Rect, argb: u32) {
    let c = Pargb::from_argb(argb);
    let all = s.bounds();
    s.fill_rect(Rect::new(r.x, r.y, r.w, 1), c, &all);
    s.fill_rect(Rect::new(r.x, r.bottom() - 1, r.w, 1), c, &all);
    s.fill_rect(Rect::new(r.x, r.y, 1, r.h), c, &all);
    s.fill_rect(Rect::new(r.right() - 1, r.y, 1, r.h), c, &all);
}

fn dashed(s: &mut Surface, r: Rect, argb: u32) {
    let c = Pargb::from_argb(argb);
    let all = s.bounds();
    for x in (r.x..r.right()).step_by(4) {
        s.fill_rect(Rect::new(x, r.y, 2, 1), c, &all);
        s.fill_rect(Rect::new(x, r.bottom() - 1, 2, 1), c, &all);
    }
    for y in (r.y..r.bottom()).step_by(4) {
        s.fill_rect(Rect::new(r.x, y, 1, 2), c, &all);
        s.fill_rect(Rect::new(r.right() - 1, y, 1, 2), c, &all);
    }
}

pub(crate) fn field_box(s: &mut Surface, r: Rect, fill: u32, border: u32) {
    let all = s.bounds();
    s.fill_rect(r, Pargb::from_argb(fill), &all);
    outline(s, r, border);
}

pub(crate) fn button(s: &mut Surface, r: Rect, fill: u32, border: u32) {
    field_box(s, r, fill, border);
}

/// Symbole der Pfadzeile (eigene Zeichnung).
fn draw_icon(s: &mut Surface, t: Target, r: Rect, argb: u32) {
    let c = Pargb::from_argb(argb);
    let all = s.bounds();
    let (cx, cy) = (r.x + r.w / 2, r.y + r.h / 2);
    match t {
        Target::CopyPath => {
            outline(s, Rect::new(cx - 6, cy - 6, 8, 9), argb);
            outline(s, Rect::new(cx - 2, cy - 3, 8, 9), argb);
        }
        Target::OpenFolder => {
            s.fill_rect(Rect::new(cx - 7, cy - 5, 6, 2), c, &all);
            s.fill_rect(Rect::new(cx - 7, cy - 3, 14, 9), c, &all);
        }
        Target::Prev | Target::Next => {
            for k in 0..6 {
                let x = if t == Target::Prev {
                    cx - 3 + k
                } else {
                    cx + 2 - k
                };
                s.fill_rect(Rect::new(x, cy - k, 1, 2 * k + 1), c, &all);
            }
        }
        _ => {}
    }
}

/// Bild in `dst` einpassen (Seitenverhältnis bleibt, mittig; gefiltert, W3).
pub(crate) fn blit_fit(s: &mut Surface, img: &Surface, dst: Rect) {
    let r = jam_render::fit_rect(img.width(), img.height(), dst);
    if r.w <= 0 || r.h <= 0 {
        return;
    }
    let Some(scaled) = jam_render::resample(img, r.w as u32, r.h as u32) else {
        return;
    };
    for y in 0..r.h {
        for x in 0..r.w {
            if let Some(p) = scaled.pixel(x, y) {
                s.blend_pixel(r.x + x, r.y + y, p, &dst);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn look() -> MenuLook {
        MenuLook::fallback(Arc::new(jam_skin_engine::text::FontDb::default()))
    }

    fn wav(path: &Path) {
        let rate = 44_100u32;
        let data_len = rate * 4;
        let mut v = Vec::new();
        v.extend_from_slice(b"RIFF");
        v.extend_from_slice(&(36 + data_len).to_le_bytes());
        v.extend_from_slice(b"WAVEfmt ");
        v.extend_from_slice(&16u32.to_le_bytes());
        v.extend_from_slice(&1u16.to_le_bytes());
        v.extend_from_slice(&2u16.to_le_bytes());
        v.extend_from_slice(&rate.to_le_bytes());
        v.extend_from_slice(&(rate * 4).to_le_bytes());
        v.extend_from_slice(&4u16.to_le_bytes());
        v.extend_from_slice(&16u16.to_le_bytes());
        v.extend_from_slice(b"data");
        v.extend_from_slice(&data_len.to_le_bytes());
        v.resize(v.len() + data_len as usize, 0);
        std::fs::write(path, v).unwrap();
    }

    /// W4: Karte „Liedtext“ mit langem Text: Rad drei Zeilen (bleibt beim Zeichnen stehen),
    /// Leiste rechts mit Schieber, Bahn seitenweise, Ziehen, Bild ↓.
    /// W5 (Antwort 230): LRC-Liedtext ohne Zeitmarken anzeigen; unverändert gilt der
    /// gespeicherte Text (mit Marken), bearbeitet der angezeigte.
    #[test]
    fn lyrics_hide_lrc_times() {
        let d = std::env::temp_dir().join(format!("jam-infowin-lrc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let a = d.join("a.wav");
        wav(&a);
        let info = fileinfo::read(&a).unwrap();
        let lrc = "[ti:Lied]\n[00:01.00]Eins\n[00:02.00]Zwei";
        let fields = TagFields {
            lyrics: lrc.into(),
            ..info.tags.clone()
        };
        fileinfo::write_tags(&a, info.stamp, &fields).unwrap();
        let mut p = InfoPane::open(look(), vec![a], 0);
        assert_eq!(p.lyrics.text, "Eins\nZwei");
        assert_eq!(p.current().lyrics, lrc, "unverändert: gespeicherter Text");
        p.lyrics.move_to(p.lyrics.text.len(), false);
        p.lyrics.insert("!");
        assert_eq!(p.current().lyrics, "Eins\nZwei!");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// X5: `.lrc` neben der Datei; läuft die Datei, ist die aktuelle Zeile hervorgehoben und
    /// die Karte „Liedtext“ scrollt mit (ruht nach eigenem Blättern); bearbeitet oder andere
    /// Datei: keine Hervorhebung.
    #[test]
    fn lyrics_synced_card() {
        use std::time::{Duration, Instant};

        let d = std::env::temp_dir().join(format!("jam-infowin-sync-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let a = d.join("a.wav");
        wav(&a);
        let lrc: String = (0..60)
            .map(|k| format!("[00:{k:02}.00]Zeile {k}\n"))
            .collect();
        std::fs::write(d.join("a.lrc"), &lrc).unwrap();
        let mut p = InfoPane::open(look(), vec![a.clone()], 0);
        assert!(p.lyrics.text.starts_with("Zeile 0\nZeile 1\n"));
        // gespeichert wird der (leere) Tag, nicht die `.lrc`
        assert_eq!(p.current().lyrics, "");
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let other = d.join("b.wav");
        assert!(!p.set_play_position(Some(&other), 5_000, None, at(0)));
        assert_eq!(p.lyrics_mark(), None);
        // Farbe mit zu wenig Kontrast zum Feld: fett
        let field = p.palette.field;
        assert!(p.set_play_position(Some(&a), 5_500, Some(field), at(0)));
        assert_eq!(p.lyrics_mark(), Some((5, None)));
        let good = if luminance(field) > 0.5 {
            0xFF00_0000
        } else {
            0xFFFF_FFFF
        };
        p.set_play_position(Some(&a), 5_500, Some(good), at(0));
        assert_eq!(p.lyrics_mark(), Some((5, Some(good))));
        // Karte „Liedtext“: Zeile 40 ins obere Drittel, schrittweise
        p.tab = Tab::Lyrics;
        let (_, visible, max) = p.lyrics_metrics(INFO_SIZE);
        let goal = crate::lyricsync::target(40, 1, visible, max);
        let mut now = 0;
        while p.lyrics.scroll != goal {
            assert!(now < 5_000, "Mitscrollen");
            p.set_play_position(Some(&a), 40_000, Some(good), at(now));
            now += 50;
        }
        assert!(goal > 0);
        let s = p.render(INFO_SIZE).unwrap();
        assert!(s.width() > 0);
        // Rad: Mitscrollen ruht 5 s
        let m = KeyModifiers::default();
        p.pointer(PointerEvent::Wheel(100, 200, 2.0), m, INFO_SIZE);
        let user = p.lyrics.scroll;
        assert_ne!(user, goal);
        p.set_play_position(Some(&a), 45_000, Some(good), at(now + 4_000));
        assert_eq!(p.lyrics.scroll, user);
        // bearbeiteter Text: keine Hervorhebung
        p.lyrics.move_to(0, false);
        p.lyrics.insert("x");
        p.set_play_position(Some(&a), 45_000, Some(good), at(now + 6_000));
        assert_eq!(p.lyrics_mark(), None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn lyrics_scroll_and_bar() {
        let d = std::env::temp_dir().join(format!("jam-infowin-lyr-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let a = d.join("a.wav");
        wav(&a);
        let mut p = InfoPane::open(look(), vec![a], 0);
        let text: Vec<String> = (1..=60).map(|k| format!("Zeile {k}")).collect();
        p.lyrics = TextEdit::new(&text.join("\n"), true);
        let m = KeyModifiers::default();
        let tab = InfoPane::tab_rect(Tab::Lyrics, INFO_SIZE);
        p.pointer(
            PointerEvent::Pressed(tab.x + 2, tab.y + 2, PointerButton::Left),
            m,
            INFO_SIZE,
        );
        assert_eq!(p.focus, Some(Focus::Lyrics));
        let (lines, visible, max) = p.lyrics_metrics(INFO_SIZE);
        assert_eq!((lines, max), (60, 60 - visible));
        p.lyrics.move_to(0, false);
        let s = p.render(INFO_SIZE).unwrap();
        let (track, top, len) = p.lyrics_bar(INFO_SIZE).expect("Leiste");
        assert_eq!(top, track.y);
        assert_eq!(len, (track.h * visible / 60).max(LYR_THUMB_MIN));
        let dim = Pargb::from_argb(p.palette.dim);
        let thumb_px = |s: &Surface, y: i32| s.pixel(track.x + 4, y) == Some(dim.0);
        assert!(thumb_px(&s, top + 1));
        // Rad: drei Zeilen; Zeichnen springt nicht zur Schreibmarke zurück
        let r = InfoPane::input_rect(Focus::Lyrics, INFO_SIZE);
        let wheel = PointerEvent::Wheel(r.x + 20, r.y + 20, -1.0);
        assert_eq!(p.pointer(wheel, m, INFO_SIZE), Action::Redraw);
        assert_eq!(p.lyrics.scroll, 3);
        let s = p.render(INFO_SIZE).unwrap();
        assert_eq!(p.lyrics.scroll, 3);
        let (_, top, _) = p.lyrics_bar(INFO_SIZE).unwrap();
        assert_eq!(top, track.y + (track.h - len) * 3 / max);
        assert!(thumb_px(&s, top + 1));
        // Bahn unter dem Schieber: eine Seite
        p.pointer(
            PointerEvent::Pressed(track.x + 4, track.bottom() - 2, PointerButton::Left),
            m,
            INFO_SIZE,
        );
        assert_eq!(p.lyrics.scroll, 3 + visible);
        // Ziehen bis ans Ende
        let (_, top, _) = p.lyrics_bar(INFO_SIZE).unwrap();
        p.pointer(
            PointerEvent::Pressed(track.x + 4, top + 2, PointerButton::Left),
            m,
            INFO_SIZE,
        );
        p.pointer(PointerEvent::Moved(track.x + 4, 2000), m, INFO_SIZE);
        assert_eq!(p.lyrics.scroll, max);
        p.pointer(
            PointerEvent::Released(0, 0, PointerButton::Left),
            m,
            INFO_SIZE,
        );
        p.pointer(PointerEvent::Moved(track.x + 4, 0), m, INFO_SIZE);
        assert_eq!(p.lyrics.scroll, max);
        // Rad über das Ende hinaus: nichts
        assert_eq!(p.pointer(wheel, m, INFO_SIZE), Action::None);
        // Bild ↓ von oben: Schreibmarke und Bildlauf eine Seite
        p.lyrics.move_to(0, false);
        p.key(Some(Key::Home), None, m);
        p.render(INFO_SIZE);
        assert_eq!(p.lyrics.scroll, 0);
        p.key(Some(Key::PageDown), None, m);
        p.render(INFO_SIZE);
        assert_eq!(p.lyrics.line_col().0 as i32, visible);
        assert_eq!(p.lyrics.scroll, visible);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn edit_fields_and_navigate() {
        let d = std::env::temp_dir().join(format!("jam-infowin-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let a = d.join("a.wav");
        let b = d.join("b.wav");
        wav(&a);
        wav(&b);
        // Cover aus dem Ordner (kein eingebettetes)
        let png = jam_render::encode_png(2, 1, &[0, 0, 255, 255, 0, 255, 0, 255]).unwrap();
        std::fs::write(d.join("folder.png"), png).unwrap();
        let mut p = InfoPane::open(look(), vec![a.clone(), b.clone()], 0);
        p.clipboard.local_only = true;
        assert_eq!(p.counter(), "1 / 2");
        assert_eq!(
            p.cover.as_ref().map(|c| (c.width(), c.height())),
            Some((2, 1))
        );
        assert!(p.writable());
        assert_eq!(p.focus, Some(Focus::Field(0)));
        let m = KeyModifiers::default();
        for ch in ["N", "e", "u"] {
            p.key(None, Some(ch), m);
        }
        assert_eq!(p.current().title, "Neu");
        assert!(p.dirty());
        // Strg+A, Strg+C, Tab, Strg+V
        let ctrl = KeyModifiers { ctrl: true, ..m };
        p.key(Some(Key::Char('a')), None, ctrl);
        p.key(Some(Key::Char('c')), None, ctrl);
        p.key(Some(Key::Tab), None, m);
        assert_eq!(p.focus, Some(Focus::Field(1)));
        p.key(Some(Key::Char('v')), None, ctrl);
        assert_eq!(p.current().artist, "Neu");
        assert_eq!(p.key(Some(Key::Char('s')), None, ctrl), Action::Save);
        // Escape mit Änderungen: Rückfrage; Escape darin = Abbrechen (Rückfrage 198)
        assert_eq!(p.key(Some(Key::Escape), None, m), Action::Redraw);
        assert_eq!(
            p.ask,
            Some(Ask {
                after: After::Close,
                button: 0
            })
        );
        assert!(p.render(INFO_SIZE).is_some());
        assert_eq!(p.key(Some(Key::Escape), None, m), Action::Redraw);
        assert_eq!(p.ask, None);
        assert!(p.dirty(), "Abbrechen behält die Änderungen");
        // Schließen-Knopf, dann „Ja“ (Enter): speichern und schließen
        let close = InfoPane::foot_buttons(INFO_SIZE)[1].1;
        p.pointer(
            PointerEvent::Pressed(close.x + 2, close.y + 2, PointerButton::Left),
            m,
            INFO_SIZE,
        );
        assert!(p.ask.is_some());
        // Tasten wirken nur auf die Rückfrage
        p.key(None, Some("x"), m);
        assert_eq!(p.current().artist, "Neu");
        assert_eq!(
            p.key(Some(Key::Enter), None, m),
            Action::SaveThen(After::Close)
        );
        // Bild
        let s = p.render(INFO_SIZE).unwrap();
        assert_eq!((s.width(), s.height()), INFO_SIZE);
        assert_eq!(p.tech_values()[0], "WAVE (PCM)");
        assert_eq!(p.tech_values()[1], "0:01.000");
        // Klick auf „nächster“: Aktion, Laden verwirft Änderungen
        let next = InfoPane::path_buttons(INFO_SIZE)[3].1;
        let a2 = p.pointer(
            PointerEvent::Pressed(next.x + 2, next.y + 2, PointerButton::Left),
            m,
            INFO_SIZE,
        );
        assert_eq!(a2, Action::Redraw, "geändert: erst nachfragen");
        // Klick auf „Nein“: blättern ohne Speichern
        let no = InfoPane::ask_buttons(INFO_SIZE)[1];
        let a3 = p.pointer(
            PointerEvent::Pressed(no.x + 2, no.y + 2, PointerButton::Left),
            m,
            INFO_SIZE,
        );
        assert_eq!(a3, Action::Do(After::Goto(1)));
        assert_eq!(p.ask, None);
        p.load(1);
        assert_eq!(p.counter(), "2 / 2");
        assert!(!p.dirty());
        // Klick in den Liedtext-Reiter, Eingabe mit Zeilenumbruch
        let tab = InfoPane::tab_rect(Tab::Lyrics, INFO_SIZE);
        p.pointer(
            PointerEvent::Pressed(tab.x + 5, tab.y + 5, PointerButton::Left),
            m,
            INFO_SIZE,
        );
        assert_eq!(p.focus, Some(Focus::Lyrics));
        p.key(None, Some("a"), m);
        p.key(Some(Key::Enter), None, m);
        p.key(None, Some("b"), m);
        assert_eq!(p.current().lyrics, "a\nb");
        assert!(p.render(INFO_SIZE).is_some());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Ohne Änderungen: Escape und Blättern sofort.
    #[test]
    fn no_question_without_changes() {
        let d = std::env::temp_dir().join(format!("jam-infowin-n-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let a = d.join("a.wav");
        wav(&a);
        let mut p = InfoPane::open(look(), vec![a.clone(), a], 0);
        let m = KeyModifiers::default();
        assert_eq!(p.request(After::Goto(1)), Action::Do(After::Goto(1)));
        assert_eq!(p.key(Some(Key::Escape), None, m), Action::Do(After::Close));
        assert_eq!(p.ask, None);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Menüaussehen eines Testskins (Gruppe `menu`).
    fn skin_look(tex: [[u8; 4]; 2], fonts: [u32; 3]) -> MenuLook {
        let (skin, _) = crate::skinwin::load_skin(&crate::testskin::acs5_menu(tex, fonts)).unwrap();
        jam_skin_engine::Form::load(&skin, crate::skinwin::MAIN_FORM)
            .unwrap()
            .menu_look()
    }

    fn argb(c: [u8; 4]) -> u32 {
        u32::from(c[3]) << 24 | u32::from(c[2]) << 16 | u32::from(c[1]) << 8 | u32::from(c[0])
    }

    /// BUG-017: dunkler Testskin – alle Farben und die Schrift aus dem Skin.
    #[test]
    fn dark_skin_colors_together() {
        use crate::testskin::*;
        let look = skin_look(
            MENU_TEXTURE,
            [MENU_FONT, MENU_FONT_DISABLED, MENU_FONT_SELECTED],
        );
        let (p, l) = palette(&look);
        assert!(p.from_skin);
        assert_eq!(p.bg, argb(MENU_TEXTURE[0]));
        assert_eq!(p.select, argb(MENU_TEXTURE[1]));
        assert_eq!(p.fg, MENU_FONT);
        assert_eq!(p.border, argb(MENU_BORDER1));
        assert_eq!(l.font.color, MENU_FONT);
        // Eingabefelder dunkler als der dunkle Hintergrund (weg von der hellen Schrift)
        assert!(luminance(p.field) < luminance(p.bg));
        assert!(contrast(p.fg, p.bg) >= MIN_CONTRAST);
        assert!(contrast(p.fg, p.field) >= MIN_CONTRAST);
        assert_eq!(p.select_fg, MENU_FONT_SELECTED);
        // Bild: Hintergrund in der Skin-Farbe
        let mut pane = InfoPane::open(look, vec![PathBuf::from("/nicht/da.wav")], 0);
        let s = pane.render(INFO_SIZE).unwrap();
        let bg = MENU_TEXTURE[0];
        assert_eq!(s.pixel(300, 200 + 150), Some(bg), "Fläche unten Mitte");
    }

    /// BUG-017: heller Testskin mit dunkler Schrift – aus dem Skin, Felder heller.
    #[test]
    fn light_skin_colors_together() {
        let tex = [
            [0xE0, 0xE8, 0xF0, 0xFF], // B, G, R, A
            [0xC0, 0x90, 0x60, 0xFF],
        ];
        let look = skin_look(tex, [0xFF20_2020, 0xFF70_7070, 0xFFFF_FFFF]);
        let (p, _) = palette(&look);
        assert!(p.from_skin);
        assert_eq!(p.bg, 0xFFF0_E8E0);
        assert_eq!(p.select, 0xFF60_90C0);
        assert!(luminance(p.field) > luminance(p.bg));
        // Schrift auf der Hervorhebung: die mit mehr Kontrast (hier `Font` statt weiß)
        assert_eq!(p.select_fg, 0xFF20_2020);
    }

    /// BUG-017: helle Schrift auf hellem Skin (zu wenig Kontrast) – insgesamt die Vorgabe,
    /// auch die Schrift; ebenso ohne `Texture`.
    #[test]
    fn low_contrast_uses_default_everywhere() {
        let tex = [[0xE0, 0xE0, 0xE0, 0xFF], [0xC0, 0xC0, 0xC0, 0xFF]];
        let look = skin_look(tex, [0xFFCB_CBCB, 0xFF80_8080, 0xFFFF_FFFF]);
        let (p, l) = palette(&look);
        assert!(!p.from_skin);
        let def = MenuLook::fallback(look.fonts.clone());
        assert_eq!(p.bg, def.background);
        assert_eq!(p.fg, def.font.color);
        assert_eq!(l.font.color, def.font.color, "Schrift der Vorgabe");
        assert_eq!(l.font.family, def.font.family);
        assert!(contrast(p.fg, p.bg) >= MIN_CONTRAST);
        let (q, _) = palette(&def);
        assert!(!q.from_skin, "ohne Texture: Vorgabe");
        assert!((contrast(0xFF00_0000, 0xFFFF_FFFF) - 21.0).abs() < 1e-9);
    }

    #[test]
    fn png_cover_decodes() {
        // 1×1 rot, unkomprimiert
        let png = jam_render::encode_png(1, 1, &[255, 0, 0, 255]);
        let s = decode_image(&png.unwrap()).unwrap();
        assert_eq!(s.width(), 1);
        assert!(decode_image(b"kein Bild").is_none());
    }
}
