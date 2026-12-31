//! Menüs (`docs/spec/ui-menus.md` v0.1, Schritt U3): Einträge, Aussehen aus der Skin-Gruppe
//! `menu`, Maße, Zeichnen, Lage und Bedienung (Maus, Tastatur, Untermenüs) ohne Fenster.
//!
//! Was JamPlayer in die Menüs schreibt, legt die Anwendung fest; hier stehen nur Aufbau und
//! Bedienung. Koordinaten der Menüs sind Bildschirmkoordinaten, die Koordinaten eines
//! Mausereignisses sind relativ zum jeweiligen Menü.
//!
//! Festlegungen von JamPlayer (Rückfragen 160 ff.):
//! - **Breite (Rückfrage 160):** `31 + max(Textbreite + 26, Textbreite + 23 + Kürzelbreite + 12)`
//!   über alle Einträge, mindestens 118 ([`menu_width`]). Textbreiten mit den Vorschüben aus
//!   `skin-text.md` (Standardbefehl fett). Trifft die vier Belege aus §2 (222, 176, 148, 118).
//! - **Ohne Gruppe `menu` (Rückfrage 161):** [`MenuLook::fallback`]: hellgrau, Tahoma 13.
//! - **Untermenü (Rückfrage 163):** öffnet und schließt nach [`SUBMENU_DELAY`] Verweilen,
//!   Klick öffnet sofort; am Bildschirmrand rechts klappt es nach links (Windows-Konvention).
//! - **Tastatur (Rückfrage 163):** ↑/↓ wählen (Trennlinien und nicht verfügbare Einträge
//!   werden übersprungen, am Ende geht es von vorn los), → bzw. Eingabe öffnet ein Untermenü
//!   (erster Eintrag gewählt), ← und Escape schließen das oberste Menü, Eingabe führt aus.

use std::sync::Arc;
use std::time::{Duration, Instant};

use jam_render::{Pargb, Rect, Surface};
use jam_skin_format::image::SkinImage;

use crate::form::draw_skin_image;
use crate::text::{self, FontDb, HAlign, TextStyle, VAlign};

/// Rahmen: außen `ColorBorder1`, innen `ColorBorder2`, je 1 px (§2).
pub const BORDER: i32 = 2;
/// Eintragshöhe ohne `Texture` (§2: Höhe eines `Texture`-Bilds, Pandemic 20).
pub const ROW_HEIGHT: i32 = 20;
/// Höhe einer Trennlinie ohne `TextureSeparator` (Pandemic 5).
pub const SEPARATOR_HEIGHT: i32 = 5;
/// Breite der Randspalte ohne `TextureGutter` (Pandemic 25).
pub const GUTTER_WIDTH: i32 = 25;
/// Abstand des Texts hinter der Randspalte (§2: Text bei x = 2 + 25 + 4 = 31).
pub const TEXT_GAP: i32 = 4;
/// Rand rechts hinter dem Text eines Eintrags ohne Kürzel (Platz für den Pfeil; Rückfrage 160).
pub const TEXT_RIGHT: i32 = 26;
/// Abstand zwischen Text und Kürzel (Rückfrage 160).
pub const SHORTCUT_GAP: i32 = 23;
/// Rand rechts hinter dem Kürzel in der Breitenregel; gezeichnet wird das Kürzel so, dass das
/// letzte Pixel seiner Tinte bei Breite − 12 liegt (§2, Rückfrage 160).
pub const SHORTCUT_RIGHT: i32 = 12;
/// Mindestbreite (Playlist-Liste mit einem kurzen Eintrag: 118; Rückfrage 160).
pub const MIN_WIDTH: i32 = 118;
/// Verweildauer bis ein Untermenü auf- bzw. zuklappt (Rückfrage 163).
pub const SUBMENU_DELAY: Duration = Duration::from_millis(400);
/// Lage des Symbols relativ zum Eintrag (Inhalt-x + 4, Eintrag-y + 2; §2).
pub const GLYPH_OFFSET: (i32, i32) = (BORDER + 4, 2);

/// Haken oder Radio-Punkt in der Randspalte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mark {
    /// keiner (Randspalte Einzelbild 0)
    #[default]
    None,
    /// Haken (Einzelbild 2)
    Check,
    /// Radio-Punkt (Einzelbild 4)
    Radio,
}

/// Ein Menüeintrag oder eine Trennlinie.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MenuItem {
    /// Kennung des Befehls (von der Anwendung vergeben; leer bei Trennlinien).
    pub id: String,
    /// Text.
    pub text: String,
    /// Tastenkürzel (rechtsbündig), z. B. `Strg+Einfg`.
    pub shortcut: Option<String>,
    /// Haken/Radio-Punkt.
    pub mark: Mark,
    /// verfügbar
    pub enabled: bool,
    /// Standardbefehl (fett, §2)
    pub default: bool,
    /// Einzelbild in `Glyphs` (nur wenn kein Haken/Radio-Punkt).
    pub glyph: Option<u32>,
    /// Untermenü
    pub submenu: Option<Vec<MenuItem>>,
    /// Trennlinie
    pub separator: bool,
    /// N6: Kästchen, das ein Klick umschaltet, ohne das Menü zu schließen (Filter der
    /// Bibliothek, `skin-library.md` §3a)
    pub toggle: Toggle,
}

/// N6: Art eines umschaltbaren Eintrags.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Toggle {
    /// gewöhnlicher Befehl
    #[default]
    No,
    /// eigenes Kästchen
    Item,
    /// „alle“: setzt bzw. löscht alle Kästchen des Menüs; angehakt, wenn alle angehakt sind
    All,
}

impl MenuItem {
    /// Verfügbarer Befehl.
    pub fn new(id: &str, text: &str) -> MenuItem {
        MenuItem {
            id: id.to_owned(),
            text: text.to_owned(),
            enabled: true,
            ..MenuItem::default()
        }
    }

    /// Trennlinie.
    pub fn separator() -> MenuItem {
        MenuItem {
            separator: true,
            ..MenuItem::default()
        }
    }

    /// Eintrag mit Untermenü.
    pub fn submenu(id: &str, text: &str, items: Vec<MenuItem>) -> MenuItem {
        MenuItem {
            submenu: Some(items),
            ..MenuItem::new(id, text)
        }
    }

    /// mit Tastenkürzel
    pub fn shortcut(mut self, s: &str) -> MenuItem {
        self.shortcut = Some(s.to_owned());
        self
    }

    /// mit Haken bzw. Radio-Punkt, falls `on`
    pub fn mark(mut self, mark: Mark, on: bool) -> MenuItem {
        self.mark = if on { mark } else { Mark::None };
        self
    }

    /// N6: als Kästchen (Haken nach `on`), das ein Klick umschaltet, ohne zu schließen
    pub fn toggle(mut self, kind: Toggle, on: bool) -> MenuItem {
        self.toggle = kind;
        self.mark = if on { Mark::Check } else { Mark::None };
        self
    }

    /// verfügbar oder nicht
    pub fn enabled(mut self, on: bool) -> MenuItem {
        self.enabled = on;
        self
    }

    /// als Standardbefehl (fett)
    pub fn bold(mut self) -> MenuItem {
        self.default = true;
        self
    }

    /// mit Symbol (Einzelbild in `Glyphs`)
    pub fn glyph(mut self, k: u32) -> MenuItem {
        self.glyph = Some(k);
        self
    }

    /// Kann gewählt werden (kein Trenner, verfügbar).
    pub fn selectable(&self) -> bool {
        !self.separator && self.enabled
    }
}

/// Aussehen der Menüs: aus der Skin-Gruppe `menu` ([`crate::Form::menu_look`]) oder Vorgabe.
#[derive(Debug, Clone)]
pub struct MenuLook {
    /// Schriften des Skins.
    pub fonts: Arc<FontDb>,
    /// `Font`
    pub font: TextStyle,
    /// `FontDisabled`
    pub font_disabled: TextStyle,
    /// `FontSelected` (Eintrag unter der Maus)
    pub font_selected: TextStyle,
    /// `ColorBorder1` (außen, ARGB)
    pub border1: u32,
    /// `ColorBorder2` (innen, ARGB)
    pub border2: u32,
    /// `Texture` (Einzelbild 0 normal, 1 unter der Maus)
    pub texture: Option<Arc<SkinImage>>,
    /// `TextureGutter` (0/1 normal, 2/3 Haken, 4/5 Radio)
    pub gutter: Option<Arc<SkinImage>>,
    /// `TextureSeparator`
    pub separator: Option<Arc<SkinImage>>,
    /// `Glyphs` (16×16 je Einzelbild)
    pub glyphs: Option<Arc<SkinImage>>,
    /// Hintergrund ohne `Texture` (ARGB).
    pub background: u32,
    /// Eintrag unter der Maus ohne `Texture` (ARGB).
    pub highlight: u32,
    /// Linie der Trennlinie ohne `TextureSeparator` (ARGB).
    pub separator_color: u32,
    /// BUG-114: `CornerRadius` – runde Ecken des Menüs (außerhalb durchsichtig, Kante
    /// geglättet, Antwort 550); 0 = eckig.
    pub corner_radius: i32,
    /// Antwort 550: `ColorItem` – Grund der Einträge, über `Texture` gezeichnet.
    pub item_color: Option<u32>,
    /// Antwort 550: `ColorItemSelected` – Grund des Eintrags unter der Maus, über `Texture`
    /// und `ColorItem`.
    pub item_color_selected: Option<u32>,
}

/// Schrift der Vorgabe: Tahoma 13 in `color` (§1 Vorschlag).
fn default_font(color: u32) -> TextStyle {
    TextStyle {
        family: "Tahoma".into(),
        height: 13,
        color,
        bold: false,
        italic: false,
        underline: false,
        strikeout: false,
        shadow: None,
        halign: HAlign::Left,
        valign: VAlign::Center,
        bitmaps: true,
        mono_hinting: false,
        embedded_fonts: true,
        smooth: false,
    }
}

impl MenuLook {
    /// Vorgabe ohne Gruppe `menu` (Rückfrage 161): Systemfarben-ähnlich (Hintergrund F0F0F0,
    /// Rahmen außen 979797, innen F0F0F0, Auswahl 91C9F7, Trennlinie D7D7D7), Tahoma 13 schwarz,
    /// nicht verfügbar 6D6D6D.
    pub fn fallback(fonts: Arc<FontDb>) -> MenuLook {
        MenuLook {
            fonts,
            font: default_font(0xFF00_0000),
            font_disabled: default_font(0xFF6D_6D6D),
            font_selected: default_font(0xFF00_0000),
            border1: 0xFF97_9797,
            border2: 0xFFF0_F0F0,
            texture: None,
            gutter: None,
            separator: None,
            glyphs: None,
            background: 0xFFF0_F0F0,
            highlight: 0xFF91_C9F7,
            separator_color: 0xFFD7_D7D7,
            corner_radius: 0,
            item_color: None,
            item_color_selected: None,
        }
    }

    fn frame_size(img: &Option<Arc<SkinImage>>) -> Option<(i32, i32)> {
        let r = img.as_ref()?.frame_rect(0)?;
        (r.width > 0 && r.height > 0).then_some((r.width as i32, r.height as i32))
    }

    /// Eintragshöhe: Höhe eines `Texture`-Bilds, sonst [`ROW_HEIGHT`].
    pub fn row_height(&self) -> i32 {
        Self::frame_size(&self.texture).map_or(ROW_HEIGHT, |s| s.1)
    }

    /// Höhe einer Trennlinie: Höhe von `TextureSeparator`, sonst [`SEPARATOR_HEIGHT`].
    pub fn separator_height(&self) -> i32 {
        Self::frame_size(&self.separator).map_or(SEPARATOR_HEIGHT, |s| s.1)
    }

    /// Mittlere Farbe des Einzelbilds `frame` von `Texture` (deckend, ARGB; gewichtet mit der
    /// Deckkraft). `None` ohne `Texture`, ohne das Einzelbild oder ganz durchsichtig (V2b).
    pub fn texture_color(&self, frame: u32) -> Option<u32> {
        let img = self.texture.as_ref()?;
        let r = img.frame_rect(frame)?;
        let (w, h) = (r.width.clamp(1, 256), r.height.clamp(1, 256));
        let mut s = Surface::new(w, h)?;
        let all = s.bounds();
        draw_skin_image(&mut s, img, frame, all, &all);
        let mut sum = [0u64; 4];
        for p in s.data().as_chunks::<4>().0 {
            for (acc, &v) in sum.iter_mut().zip(p) {
                *acc += u64::from(v);
            }
        }
        if sum[3] == 0 {
            return None;
        }
        // vormultipliziert (B, G, R, A): Kanal / Alpha
        let ch = |k: usize| ((sum[k] * 255 + sum[3] / 2) / sum[3]).min(255) as u32;
        Some(0xFF00_0000 | ch(2) << 16 | ch(1) << 8 | ch(0))
    }

    /// Breite der Randspalte: Bildbreite von `TextureGutter`, sonst [`GUTTER_WIDTH`].
    pub fn gutter_width(&self) -> i32 {
        Self::frame_size(&self.gutter).map_or(GUTTER_WIDTH, |s| s.0)
    }

    /// Textanfang vom linken Rand (Pandemic 31).
    pub fn text_x(&self) -> i32 {
        BORDER + self.gutter_width() + TEXT_GAP
    }

    fn style(&self, item: &MenuItem, hover: bool) -> TextStyle {
        let mut st = if !item.enabled {
            self.font_disabled.clone()
        } else if hover {
            self.font_selected.clone()
        } else {
            self.font.clone()
        };
        st.bold |= item.default;
        st
    }
}

/// Maße eines Menüs: Größe und je Eintrag (y, Höhe) relativ zum Menü.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuLayout {
    /// Breite
    pub width: i32,
    /// Höhe
    pub height: i32,
    /// je Eintrag (y, Höhe)
    pub rows: Vec<(i32, i32)>,
}

impl MenuLayout {
    /// Eintrag unter (x, y) relativ zum Menü (auch Trennlinien).
    pub fn hit(&self, x: i32, y: i32) -> Option<usize> {
        if x < BORDER || x >= self.width - BORDER {
            return None;
        }
        self.rows.iter().position(|&(ry, h)| y >= ry && y < ry + h)
    }
}

/// Breite nach der Regel aus Rückfrage 160: `text_x + max(t + 26, t + 23 + k + 12)`, mindestens
/// [`MIN_WIDTH`]; `t` Textbreite, `k` Kürzelbreite (0 = kein Kürzel).
pub fn width_rule(text_x: i32, widths: impl IntoIterator<Item = (i32, i32)>) -> i32 {
    let need = widths
        .into_iter()
        .map(|(t, k)| {
            if k > 0 {
                (t + TEXT_RIGHT).max(t + SHORTCUT_GAP + k + SHORTCUT_RIGHT)
            } else {
                t + TEXT_RIGHT
            }
        })
        .max()
        .unwrap_or(0);
    (text_x + need).max(MIN_WIDTH)
}

/// Breite eines Menüs (Textbreiten mit den Schriften von `look`).
pub fn menu_width(items: &[MenuItem], look: &MenuLook) -> i32 {
    let w = items.iter().filter(|i| !i.separator).map(|i| {
        let t = text::measure(&look.fonts, &look.style(i, false), &i.text).unwrap_or(0);
        let k = i
            .shortcut
            .as_deref()
            .filter(|s| !s.is_empty())
            .map_or(0, |s| {
                text::measure(&look.fonts, &look.style(i, false), s).unwrap_or(0)
            });
        (t, k)
    });
    width_rule(look.text_x(), w)
}

/// Maße eines Menüs (§2): Höhe 2 + Σ Einträge·Zeile + Σ Trennlinien·Trennhöhe + 2.
pub fn layout(items: &[MenuItem], look: &MenuLook) -> MenuLayout {
    let (rh, sh) = (look.row_height(), look.separator_height());
    let mut y = BORDER;
    let rows = items
        .iter()
        .map(|i| {
            let h = if i.separator { sh } else { rh };
            let r = (y, h);
            y += h;
            r
        })
        .collect();
    MenuLayout {
        width: menu_width(items, look),
        height: y + BORDER,
        rows,
    }
}

fn draw_text(s: &mut Surface, look: &MenuLook, style: &TextStyle, txt: &str, rect: Rect) {
    if txt.is_empty() || rect.w <= 0 {
        return;
    }
    if let Some(l) = text::layout_text_in(&look.fonts, style, txt, rect, rect, s.bounds()) {
        if let Some((m, c)) = &l.shadow {
            text::draw_mask(s, m, *c, &s.bounds());
        }
        text::draw_mask(s, &l.mask, l.color, &rect);
    }
}

/// Kürzel rechtsbündig nach der Tinte: letztes Pixel bei `last_x` (§2: Breite − 12).
fn draw_shortcut(
    s: &mut Surface,
    look: &MenuLook,
    style: &TextStyle,
    txt: &str,
    row: Rect,
    last_x: i32,
) {
    if txt.is_empty() {
        return;
    }
    let mut st = style.clone();
    st.halign = HAlign::Left;
    let wide = Rect::new(row.x, row.y, row.w.max(1) * 4, row.h);
    let Some(mut l) = text::layout_text_in(&look.fonts, &st, txt, wide, wide, s.bounds()) else {
        return;
    };
    let Some(ink) = l.ink() else {
        return;
    };
    let dx = last_x + 1 - ink.right();
    l.mask.rect.x += dx;
    if let Some((m, c)) = l.shadow.as_mut() {
        m.rect.x += dx;
        text::draw_mask(s, m, *c, &s.bounds());
    }
    text::draw_mask(s, &l.mask, l.color, &row);
}

/// Einzelbild `k` von `img` grau und halb durchsichtig zeichnen (nicht verfügbares Symbol,
/// Umrechnung [UNBESTÄTIGT, Rückfrage 162]: Helligkeit 0,3 R + 0,59 G + 0,11 B, Deckkraft ½).
fn draw_gray(s: &mut Surface, img: &SkinImage, k: u32, dst: Rect) {
    // D3: Zwischenbild im Faktor des Ziels, gemischt in Gerätepixeln
    let Some(mut tmp) =
        Surface::new_scaled(dst.w.max(1) as u32, dst.h.max(1) as u32, s.scale_pct())
    else {
        return;
    };
    let local = Rect::new(0, 0, dst.w, dst.h);
    draw_skin_image(&mut tmp, img, k, local, &local);
    let clip = s.device_bounds();
    let d = s.to_device(dst);
    for y in 0..tmp.height() as i32 {
        for x in 0..tmp.width() as i32 {
            let Some([b, g, r, a]) = tmp.device_pixel(x, y) else {
                continue;
            };
            if a == 0 {
                continue;
            }
            let l = (0.3 * f32::from(r) + 0.59 * f32::from(g) + 0.11 * f32::from(b)).round() as u8;
            let a2 = a / 2;
            // vormultipliziert: Grauwert mit halber Deckkraft
            let c = ((u32::from(l) * u32::from(a2)) / u32::from(a.max(1))) as u8;
            s.blend_device_pixel(d.x + x, d.y + y, [c, c, c, a2], &clip);
        }
    }
}

/// Kleiner Haken bzw. Radio-Punkt ohne `TextureGutter` (Vorgabe, Rückfrage 161).
fn draw_mark(s: &mut Surface, mark: Mark, cx: i32, cy: i32, argb: u32) {
    let c = Pargb::from_argb(argb).0;
    let clip = s.bounds();
    match mark {
        Mark::None => {}
        Mark::Check => {
            // Haken: 7×5, zwei Pixel dick
            let pts = [(-3, 0), (-2, 1), (-1, 2), (0, 1), (1, 0), (2, -1), (3, -2)];
            for (dx, dy) in pts {
                s.blend_pixel(cx + dx, cy + dy, c, &clip);
                s.blend_pixel(cx + dx, cy + dy + 1, c, &clip);
            }
        }
        Mark::Radio => {
            for dy in -2..=2i32 {
                let half = if dy.abs() == 2 { 1 } else { 2 };
                for dx in -half..=half {
                    s.blend_pixel(cx + dx, cy + dy, c, &clip);
                }
            }
        }
    }
}

/// Pfeil eines Untermenüs: Dreieck nach rechts, x Breite − 17 … Breite − 15 (§2), 5 hoch.
fn draw_arrow(s: &mut Surface, width: i32, cy: i32, argb: u32) {
    let c = Pargb::from_argb(argb).0;
    let clip = s.bounds();
    for (k, half) in [2, 1, 0].into_iter().enumerate() {
        let x = width - 17 + k as i32;
        for dy in -half..=half {
            s.blend_pixel(x, cy + dy, c, &clip);
        }
    }
}

/// Zeichnet ein Menü; `hover` = Eintrag unter der Maus bzw. mit offenem Untermenü.
pub fn render(items: &[MenuItem], look: &MenuLook, hover: Option<usize>) -> Option<Surface> {
    let l = layout(items, look);
    let mut s = Surface::for_ui(l.width as u32, l.height as u32)?;
    let all = s.bounds();
    let (w, h) = (l.width, l.height);
    s.fill_rect(all, Pargb::from_argb(look.border1), &all);
    s.fill_rect(
        Rect::new(1, 1, w - 2, h - 2),
        Pargb::from_argb(look.border2),
        &all,
    );
    let content = Rect::new(BORDER, BORDER, w - 2 * BORDER, h - 2 * BORDER);
    s.fill_rect(content, Pargb::from_argb(look.background), &all);
    let gw = look.gutter_width();
    for (k, (item, &(y, rh))) in items.iter().zip(&l.rows).enumerate() {
        let row = Rect::new(BORDER, y, content.w, rh);
        if item.separator {
            match &look.separator {
                Some(img) => draw_skin_image(&mut s, img, 0, row, &content),
                None => s.fill_rect(
                    Rect::new(
                        BORDER + gw + TEXT_GAP,
                        y + rh / 2,
                        content.w - gw - TEXT_GAP,
                        1,
                    ),
                    Pargb::from_argb(look.separator_color),
                    &content,
                ),
            }
            continue;
        }
        let hot = hover == Some(k) && item.enabled;
        // Antwort 550: `Texture`, darüber `ColorItem`, unter der Maus `ColorItemSelected`
        // (ohne Textur und ohne `ColorItemSelected` die Auswahlfarbe)
        if let Some(img) = &look.texture {
            draw_skin_image(&mut s, img, u32::from(hot), row, &content);
        }
        if let Some(c) = look.item_color {
            s.fill_rect(row, Pargb::from_argb(c), &content);
        }
        let selected = look
            .item_color_selected
            .or_else(|| look.texture.is_none().then_some(look.highlight));
        if let (true, Some(c)) = (hot, selected) {
            s.fill_rect(row, Pargb::from_argb(c), &content);
        }
        let base = match item.mark {
            Mark::None => 0,
            Mark::Check => 2,
            Mark::Radio => 4,
        };
        let style = look.style(item, hot);
        let gutter = Rect::new(BORDER, y, gw, rh);
        match &look.gutter {
            Some(img) => draw_skin_image(&mut s, img, base + u32::from(hot), gutter, &content),
            None => draw_mark(&mut s, item.mark, BORDER + gw / 2, y + rh / 2, style.color),
        }
        if let (Some(g), Mark::None, Some(img)) = (item.glyph, item.mark, &look.glyphs) {
            let dst = Rect::new(GLYPH_OFFSET.0, y + GLYPH_OFFSET.1, 16, 16);
            if item.enabled {
                draw_skin_image(&mut s, img, g, dst, &content);
            } else {
                draw_gray(&mut s, img, g, dst);
            }
        }
        let tx = look.text_x();
        draw_text(
            &mut s,
            look,
            &style,
            &item.text,
            Rect::new(tx, y, w - tx - BORDER, rh),
        );
        if let Some(k) = item.shortcut.as_deref() {
            draw_shortcut(
                &mut s,
                look,
                &style,
                k,
                Rect::new(tx, y, w - BORDER - tx, rh),
                w - SHORTCUT_RIGHT,
            );
        }
        if item.submenu.is_some() {
            draw_arrow(&mut s, w, y + rh / 2, style.color);
        }
    }
    round_corners(&mut s, w, h, look.corner_radius);
    Some(s)
}

/// BUG-114 (`CornerRadius`, Antwort 550): in den vier Ecken außerhalb eines Viertelkreises
/// mit Radius `r` durchsichtig, an der Kante geglättet (Deckung nach dem Abstand der
/// Pixelmitte zum Kreis).
fn round_corners(s: &mut Surface, w: i32, h: i32, r: i32) {
    let r = r.min(w / 2).min(h / 2);
    if r <= 0 {
        return;
    }
    for dy in 0..r {
        for dx in 0..r {
            // Mittelpunkt des Pixels zum Kreismittelpunkt (r, r)
            let (fx, fy) = (r as f64 - dx as f64 - 0.5, r as f64 - dy as f64 - 0.5);
            let cover = (r as f64 - (fx * fx + fy * fy).sqrt() + 0.5).clamp(0.0, 1.0);
            if cover >= 1.0 {
                continue;
            }
            for (x, y) in [
                (dx, dy),
                (w - 1 - dx, dy),
                (dx, h - 1 - dy),
                (w - 1 - dx, h - 1 - dy),
            ] {
                // vormultipliziert: alle Kanäle mit der Deckung skalieren
                let p = s.pixel(x, y).unwrap_or([0; 4]);
                let k = |v: u8| (f64::from(v) * cover).round() as u8;
                s.set_pixel(x, y, [k(p[0]), k(p[1]), k(p[2]), k(p[3])]);
            }
        }
    }
}

/// Lage eines Menüs mit linker oberer Ecke bei `at` (Kontextmenü: Mausposition, Knopf: unter
/// dem Knopf; §3), am Bildschirmrand nach links bzw. oben verschoben.
pub fn place(at: (i32, i32), size: (i32, i32), screen: Rect) -> (i32, i32) {
    let mut x = at.0;
    let mut y = at.1;
    if x + size.0 > screen.right() {
        x = screen.right() - size.0;
    }
    if y + size.1 > screen.bottom() {
        y = screen.bottom() - size.1;
    }
    (x.max(screen.x), y.max(screen.y))
}

/// Lage am Knopf (x, y, b, h) im Fenster mit Ursprung `origin` (Bildschirm): (x, y + h) (§3).
pub fn below_button(origin: (i32, i32), button: Rect) -> (i32, i32) {
    (origin.0 + button.x, origin.1 + button.bottom())
}

/// Lage eines Untermenüs der Größe `size` zum Eintrag mit y `row_y` im Elternmenü `parent`:
/// x = Eltern-x + Elternbreite − 2, y = Eintrag-y − 2 (§3); passt es rechts nicht, links vom
/// Elternmenü (Rahmen überdecken sich wieder um 2), unten nach oben verschoben.
pub fn place_submenu(parent: Rect, row_y: i32, size: (i32, i32), screen: Rect) -> (i32, i32) {
    let mut x = parent.right() - BORDER;
    if x + size.0 > screen.right() {
        x = parent.x - size.0 + BORDER;
    }
    let mut y = parent.y + row_y - BORDER;
    if y + size.1 > screen.bottom() {
        y = screen.bottom() - size.1;
    }
    (x.max(screen.x), y.max(screen.y))
}

/// Ein offenes Menü.
#[derive(Debug, Clone)]
pub struct OpenMenu {
    /// Einträge
    pub items: Vec<MenuItem>,
    /// Lage und Größe (Bildschirm)
    pub rect: Rect,
    /// Maße
    pub layout: MenuLayout,
    /// Eintrag unter der Maus bzw. mit offenem Untermenü
    pub hover: Option<usize>,
}

/// Taste für ein offenes Menü.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuKey {
    /// ↑
    Up,
    /// ↓
    Down,
    /// ←
    Left,
    /// →
    Right,
    /// Eingabe
    Enter,
    /// Escape
    Escape,
}

/// Ergebnis eines Ereignisses an offene Menüs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuOutcome {
    /// nichts geändert
    Nothing,
    /// Aussehen oder Zahl der Menüs geändert
    Redraw,
    /// Befehl gewählt; alle Menüs sind zu
    Chosen(String),
    /// alle Menüs geschlossen
    Closed,
}

/// Offene Menüs: das Hauptmenü und seine offenen Untermenüs (§3, §4).
#[derive(Debug, Clone)]
pub struct MenuStack {
    look: MenuLook,
    levels: Vec<OpenMenu>,
    screen: Rect,
    /// Gewünschte Lage des Hauptmenüs (Knopf bzw. Mauspunkt, vor dem Verschieben)
    at: (i32, i32),
    /// Verweilen über (Ebene, Eintrag) seit …: danach Untermenüs dieser Ebene anpassen.
    pending: Option<(usize, Option<usize>, Instant)>,
    generation: u64,
    /// N6: angehakte Kästchen ([`Toggle::Item`]) des Menüs, aus dem zuletzt ein Befehl kam
    checked: Vec<String>,
}

impl MenuStack {
    /// N6: Kennungen der angehakten Kästchen beim zuletzt gewählten Befehl (z. B. „OK“).
    pub fn take_checked(&mut self) -> Vec<String> {
        std::mem::take(&mut self.checked)
    }

    /// N6: Kästchen `k` der Ebene `level` umschalten; „alle“ setzt alle, die übrigen führen
    /// „alle“ nach.
    fn toggle_item(&mut self, level: usize, k: usize) -> MenuOutcome {
        let Some(m) = self.levels.get_mut(level) else {
            return MenuOutcome::Nothing;
        };
        let on = m.items[k].mark != Mark::Check;
        let set = |i: &mut MenuItem, on: bool| i.mark = if on { Mark::Check } else { Mark::None };
        if m.items[k].toggle == Toggle::All {
            for i in m.items.iter_mut().filter(|i| i.toggle != Toggle::No) {
                set(i, on);
            }
        } else {
            set(&mut m.items[k], on);
            let all = m
                .items
                .iter()
                .filter(|i| i.toggle == Toggle::Item)
                .all(|i| i.mark == Mark::Check);
            for i in m.items.iter_mut().filter(|i| i.toggle == Toggle::All) {
                set(i, all);
            }
        }
        self.changed()
    }

    /// Befehl `k` der Ebene `level` gewählt: angehakte Kästchen merken, alle Menüs zu.
    fn choose(&mut self, level: usize, k: usize) -> MenuOutcome {
        let m = &self.levels[level];
        let id = m.items[k].id.clone();
        self.checked = m
            .items
            .iter()
            .filter(|i| i.toggle == Toggle::Item && i.mark == Mark::Check)
            .map(|i| i.id.clone())
            .collect();
        self.levels.clear();
        self.pending = None;
        MenuOutcome::Chosen(id)
    }

    /// Öffnet `items` mit linker oberer Ecke bei `at` (Bildschirm), verschoben in `screen`.
    pub fn open(look: MenuLook, items: Vec<MenuItem>, at: (i32, i32), screen: Rect) -> MenuStack {
        Self::open_at(look, items, at, false, screen)
    }

    /// Wie [`MenuStack::open`]; mit `above` steht das Menü über `at` (untere Kante bei
    /// `at.1`, linksbündig; `pmMisc`, `ui-menus.md` §5), passt es dort nicht, darunter.
    pub fn open_at(
        look: MenuLook,
        items: Vec<MenuItem>,
        at: (i32, i32),
        above: bool,
        screen: Rect,
    ) -> MenuStack {
        let l = layout(&items, &look);
        let at = if above && at.1 - l.height >= screen.y {
            (at.0, at.1 - l.height)
        } else {
            at
        };
        let (x, y) = place(at, (l.width, l.height), screen);
        let rect = Rect::new(x, y, l.width, l.height);
        MenuStack {
            look,
            levels: vec![OpenMenu {
                items,
                rect,
                layout: l,
                hover: None,
            }],
            screen,
            at,
            pending: None,
            generation: 1,
            checked: Vec::new(),
        }
    }

    /// Wo Menü `level` hängt (V6, Wayland-Popups), in denselben Koordinaten wie
    /// [`OpenMenu::rect`]: das Hauptmenü am gewünschten Punkt (Breite/Höhe 0, darunter), ein
    /// Untermenü am Eintrag seines Elternmenüs, innen um [`BORDER`] verkleinert, so dass es
    /// rechts daneben wie bei [`place_submenu`] liegt (`true` = Untermenü, rechts daneben).
    pub fn anchor(&self, level: usize) -> Option<(Rect, bool)> {
        if level >= self.levels.len() {
            return None;
        }
        if level == 0 {
            return Some((Rect::new(self.at.0, self.at.1, 0, 0), false));
        }
        let parent = self.levels.get(level - 1)?;
        let k = parent.hover?;
        let (row_y, row_h) = *parent.layout.rows.get(k)?;
        let r = parent.rect;
        Some((
            Rect::new(
                r.x + BORDER,
                r.y + row_y - BORDER,
                (r.w - 2 * BORDER).max(0),
                row_h,
            ),
            true,
        ))
    }

    /// Offene Menüs, das Hauptmenü zuerst.
    pub fn levels(&self) -> &[OpenMenu] {
        &self.levels
    }

    /// Zähler, der sich bei jeder sichtbaren Änderung erhöht.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Aussehen.
    pub fn look(&self) -> &MenuLook {
        &self.look
    }

    /// Zeichnet Menü `level`.
    pub fn render(&self, level: usize) -> Option<Surface> {
        let m = self.levels.get(level)?;
        render(&m.items, &self.look, m.hover)
    }

    /// Nächster Zeitpunkt für [`MenuStack::tick`].
    pub fn deadline(&self) -> Option<Instant> {
        self.pending.map(|(_, _, t)| t + SUBMENU_DELAY)
    }

    fn changed(&mut self) -> MenuOutcome {
        self.generation += 1;
        MenuOutcome::Redraw
    }

    fn open_sub(&mut self, level: usize, k: usize, select_first: bool) -> bool {
        self.levels.truncate(level + 1);
        let parent = &self.levels[level];
        let Some(items) = parent.items.get(k).and_then(|i| i.submenu.clone()) else {
            return false;
        };
        if !parent.items[k].enabled {
            return false;
        }
        let l = layout(&items, &self.look);
        let (x, y) = place_submenu(
            parent.rect,
            parent.layout.rows[k].0,
            (l.width, l.height),
            self.screen,
        );
        let hover = select_first
            .then(|| items.iter().position(MenuItem::selectable))
            .flatten();
        self.levels[level].hover = Some(k);
        self.levels.push(OpenMenu {
            items,
            rect: Rect::new(x, y, l.width, l.height),
            layout: l,
            hover,
        });
        true
    }

    /// Maus bewegt über Menü `level` (Koordinaten relativ zum Menü).
    pub fn pointer_move(&mut self, level: usize, x: i32, y: i32, now: Instant) -> MenuOutcome {
        let Some(m) = self.levels.get(level) else {
            return MenuOutcome::Nothing;
        };
        let hit = m.layout.hit(x, y).filter(|&k| m.items[k].selectable());
        let old = m.hover;
        // Maus im Untermenü: Elterneintrag bleibt markiert, Verweilen endet
        if level > 0 && self.pending.is_some_and(|(l, _, _)| l < level) {
            self.pending = None;
        }
        let child_of = self.levels.get(level + 1).map(|_| old);
        if hit == old {
            return MenuOutcome::Nothing;
        }
        if hit.is_none() && child_of.is_some() {
            // aus dem Eintrag mit offenem Untermenü auf einen Trenner/Rand: Markierung bleibt
            return MenuOutcome::Nothing;
        }
        self.levels[level].hover = hit;
        let wants_sub = hit.is_some_and(|k| self.levels[level].items[k].submenu.is_some());
        if self.levels.len() > level + 1 || wants_sub {
            self.pending = Some((level, hit, now));
        } else {
            self.pending = None;
        }
        self.changed()
    }

    /// Maus hat Menü `level` verlassen: Markierung weg, außer ein Untermenü ist offen.
    pub fn pointer_leave(&mut self, level: usize) -> MenuOutcome {
        let has_child = self.levels.len() > level + 1;
        match self.levels.get_mut(level) {
            Some(m) if m.hover.is_some() && !has_child => {
                m.hover = None;
                if self.pending.is_some_and(|(l, _, _)| l == level) {
                    self.pending = None;
                }
                self.changed()
            }
            _ => MenuOutcome::Nothing,
        }
    }

    /// Taste gedrückt über Menü `level`: ein Untermenü-Eintrag öffnet sofort.
    pub fn press(&mut self, level: usize, x: i32, y: i32) -> MenuOutcome {
        let Some(m) = self.levels.get(level) else {
            return MenuOutcome::Nothing;
        };
        let Some(k) = m.layout.hit(x, y).filter(|&k| m.items[k].selectable()) else {
            return MenuOutcome::Nothing;
        };
        if m.items[k].submenu.is_some() && self.levels.len() == level + 1 {
            self.pending = None;
            if self.open_sub(level, k, false) {
                return self.changed();
            }
        }
        MenuOutcome::Nothing
    }

    /// Taste losgelassen über Menü `level`: verfügbaren Befehl ausführen, alle Menüs zu (§4).
    pub fn release(&mut self, level: usize, x: i32, y: i32) -> MenuOutcome {
        let Some(m) = self.levels.get(level) else {
            return MenuOutcome::Nothing;
        };
        match m.layout.hit(x, y).map(|k| (k, &m.items[k])) {
            Some((k, i)) if i.selectable() && i.submenu.is_none() => {
                if i.toggle != Toggle::No {
                    return self.toggle_item(level, k);
                }
                self.choose(level, k)
            }
            _ => MenuOutcome::Nothing,
        }
    }

    /// Takt: nach [`SUBMENU_DELAY`] Verweilen Untermenüs öffnen bzw. schließen.
    pub fn tick(&mut self, now: Instant) -> MenuOutcome {
        let Some((level, k, since)) = self.pending else {
            return MenuOutcome::Nothing;
        };
        if now < since + SUBMENU_DELAY {
            return MenuOutcome::Nothing;
        }
        self.pending = None;
        if level >= self.levels.len() {
            return MenuOutcome::Nothing;
        }
        let before = self.levels.len();
        self.levels.truncate(level + 1);
        let opened = k.is_some_and(|k| self.open_sub(level, k, false));
        if opened || self.levels.len() != before {
            self.changed()
        } else {
            MenuOutcome::Nothing
        }
    }

    /// Taste (§4, Rückfrage 163); wirkt auf das oberste Menü.
    pub fn key(&mut self, key: MenuKey) -> MenuOutcome {
        self.pending = None;
        let Some(d) = self.levels.len().checked_sub(1) else {
            return MenuOutcome::Nothing;
        };
        let m = &self.levels[d];
        let sel: Vec<usize> = (0..m.items.len())
            .filter(|&k| m.items[k].selectable())
            .collect();
        let cur = m.hover;
        match key {
            MenuKey::Up | MenuKey::Down => {
                if sel.is_empty() {
                    return MenuOutcome::Nothing;
                }
                let pos = cur.and_then(|c| sel.iter().position(|&k| k == c));
                let next = match (key, pos) {
                    (MenuKey::Down, None) => sel[0],
                    (MenuKey::Down, Some(p)) => sel[(p + 1) % sel.len()],
                    (_, Some(p)) => sel[(p + sel.len() - 1) % sel.len()],
                    (_, None) => sel[sel.len() - 1],
                };
                self.levels[d].hover = Some(next);
                self.changed()
            }
            MenuKey::Right | MenuKey::Enter => {
                let Some(c) = cur else {
                    return MenuOutcome::Nothing;
                };
                let item = &self.levels[d].items[c];
                if !item.selectable() {
                    return MenuOutcome::Nothing;
                }
                if item.submenu.is_some() {
                    if self.open_sub(d, c, true) {
                        return self.changed();
                    }
                    return MenuOutcome::Nothing;
                }
                if key == MenuKey::Enter {
                    if item.toggle != Toggle::No {
                        return self.toggle_item(d, c);
                    }
                    return self.choose(d, c);
                }
                MenuOutcome::Nothing
            }
            MenuKey::Left => {
                if d == 0 {
                    return MenuOutcome::Nothing;
                }
                self.levels.truncate(d);
                self.changed()
            }
            MenuKey::Escape => {
                self.levels.truncate(d);
                if self.levels.is_empty() {
                    MenuOutcome::Closed
                } else {
                    self.changed()
                }
            }
        }
    }

    /// Alle Menüs schließen (Klick außerhalb, Fokus verloren).
    pub fn close(&mut self) -> MenuOutcome {
        self.pending = None;
        if self.levels.is_empty() {
            return MenuOutcome::Nothing;
        }
        self.levels.clear();
        MenuOutcome::Closed
    }

    /// Sind alle Menüs zu?
    pub fn is_closed(&self) -> bool {
        self.levels.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Die Regel trifft die vier Belege aus §2 mit den Textbreiten (Tahoma 13, Vorschübe nach
    /// `skin-text.md`) der breitesten Einträge.
    #[test]
    fn width_rule_hits_references() {
        // Kontextmenü: „Copy selected files to clipboard“ 165, „Remove selected files“+„Del“
        assert_eq!(
            width_rule(31, [(165, 0), (118, 20), (28, 31), (76, 34)]),
            222
        );
        // Hauptmenü: „Information Box“ 85, „Music Library“+„Ctrl+M“ 71+39
        assert_eq!(width_rule(31, [(85, 0), (71, 39), (67, 36)]), 176);
        // Untermenü „Add“: „Folder“+„Ctrl+Ins“ 36+46
        assert_eq!(width_rule(31, [(27, 19), (36, 46), (39, 0), (23, 37)]), 148);
        // Playlist-Liste: „Default“ 42
        assert_eq!(width_rule(31, [(42, 0)]), 118);
    }

    /// N6: Kästchen schalten ohne zu schließen, „alle“ setzt alle und folgt ihnen; der
    /// gewählte Befehl liefert die angehakten Kästchen.
    #[test]
    fn toggle_items_stay_open() {
        let look = MenuLook::fallback(Arc::new(FontDb::default()));
        let items = vec![
            MenuItem::new("all", "alle").toggle(Toggle::All, true),
            MenuItem::new("v0", "A").toggle(Toggle::Item, true),
            MenuItem::new("v1", "B").toggle(Toggle::Item, true),
            MenuItem::separator(),
            MenuItem::new("ok", "OK"),
        ];
        let mut st = MenuStack::open(look, items, (0, 0), Rect::new(0, 0, 640, 480));
        let click = |st: &mut MenuStack, k: usize| {
            let (y, h) = st.levels()[0].layout.rows[k];
            let x = st.levels()[0].rect.w / 2;
            st.release(0, x, y + h / 2)
        };
        let marks = |st: &MenuStack| -> Vec<bool> {
            st.levels()[0]
                .items
                .iter()
                .map(|i| i.mark == Mark::Check)
                .collect()
        };
        assert_eq!(click(&mut st, 1), MenuOutcome::Redraw);
        assert_eq!(marks(&st), [false, false, true, false, false]);
        click(&mut st, 0);
        assert_eq!(marks(&st), [true, true, true, false, false]);
        click(&mut st, 0);
        assert_eq!(marks(&st), [false, false, false, false, false]);
        click(&mut st, 2);
        assert!(!st.is_closed());
        assert_eq!(click(&mut st, 4), MenuOutcome::Chosen("ok".into()));
        assert!(st.is_closed());
        assert_eq!(st.take_checked(), ["v1"]);
    }

    #[test]
    fn open_above_button() {
        let look = MenuLook::fallback(Arc::new(FontDb::default()));
        let items = vec![MenuItem::new("a", "A"), MenuItem::new("b", "B")];
        let screen = Rect::new(0, 0, 640, 480);
        let h = layout(&items, &look).height;
        let st = MenuStack::open_at(look.clone(), items.clone(), (20, 300), true, screen);
        let r = st.levels()[0].rect;
        assert_eq!((r.x, r.bottom()), (20, 300));
        // kein Platz darüber: darunter
        let st = MenuStack::open_at(look, items, (20, h - 1), true, screen);
        assert_eq!(st.levels()[0].rect.y, h - 1);
    }

    #[test]
    fn placement() {
        let screen = Rect::new(0, 0, 640, 480);
        assert_eq!(place((420, 300), (222, 100), screen), (418, 300));
        assert_eq!(place((10, 400), (100, 120), screen), (10, 360));
        assert_eq!(below_button((100, 50), Rect::new(20, 6, 16, 15)), (120, 71));
        let parent = Rect::new(420, 100, 222, 359);
        // Untermenü passt rechts nicht: links vom Elternmenü
        assert_eq!(place_submenu(parent, 42, (148, 84), screen), (274, 140));
        let parent = Rect::new(100, 100, 222, 359);
        assert_eq!(place_submenu(parent, 42, (148, 84), screen), (320, 140));
    }
}
