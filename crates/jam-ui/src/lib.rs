//! Gemeinsame Zeichenhilfen der eigenen Fenster (Dateiinfo, Meldungen, Einstellungen,
//! Konverter, Skin-Editor …), ausgelagert aus dem Player in Z2 (Antwort zu Rückfrage 339).
//! Unverändert übernommen: Farben ([`Palette`], [`palette`]) und Zeichenfunktionen; der Player
//! sieht dadurch gleich aus.
#![forbid(unsafe_code)]

use jam_render::{Pargb, Rect, Surface};
use jam_skin_engine::menu::MenuLook;

pub mod interact;
pub mod listbar;
pub use interact::{input_box, state_box, ui_button, CtrlState, Interact, FOCUS_RING};
use jam_skin_engine::text::{self, HAlign, TextStyle, VAlign};

/// Höhe des Kopfs (Symbol, Titel) der Dialoge.
pub const HEAD_H: i32 = 40;
/// Höhe der Fußleiste mit Knöpfen.
pub const FOOT_H: i32 = 38;
/// Breite der Pfeilknöpfe eines Auswahlfelds.
pub const ARROW_W: i32 = 22;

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

/// Fläche markierten Texts in Eingabefeldern (BUG-030): deutlich und unabhängig vom Skin – die
/// Vorgabe des `SearchEdit` (`skin-editor-properties.md`: `SelectionColor` FF3096FA).
pub const TEXT_SELECTION: u32 = 0xFF30_96FA;
/// Schrift markierten Texts (Vorgabe `SelectionTextColor` FFFFFFFF).
pub const TEXT_SELECTION_FG: u32 = 0xFFFF_FFFF;

/// Gesetzten Text eines Eingabefelds zeichnen; im Rechteck `sel` (Markierung) die Fläche
/// [`TEXT_SELECTION`] und die Schrift in [`TEXT_SELECTION_FG`] (BUG-030).
pub fn draw_edit_text(s: &mut Surface, l: &text::TextLayout, sel: Option<Rect>, clip: Rect) {
    draw_edit_text_in(s, l, sel, clip, TEXT_SELECTION, TEXT_SELECTION_FG);
}

/// Wie [`draw_edit_text`] mit eigenen Farben für Fläche und Schrift der Markierung.
pub fn draw_edit_text_in(
    s: &mut Surface,
    l: &text::TextLayout,
    sel: Option<Rect>,
    clip: Rect,
    fill: u32,
    fg: u32,
) {
    let clip = clip.intersect(&s.bounds());
    let Some(r) = sel.map(|r| r.intersect(&clip)).filter(|r| !r.is_empty()) else {
        text::draw_mask(s, &l.mask, l.color, &clip);
        return;
    };
    s.fill_rect(r, Pargb::from_argb(fill), &clip);
    let left = Rect::new(clip.x, clip.y, (r.x - clip.x).max(0), clip.h);
    let right = Rect::new(r.right(), clip.y, (clip.right() - r.right()).max(0), clip.h);
    for c in [left, right] {
        if !c.is_empty() {
            text::draw_mask(s, &l.mask, l.color, &c);
        }
    }
    text::draw_mask(s, &l.mask, fg, &Rect::new(r.x, clip.y, r.w, clip.h));
}

/// Kleinster Kontrast Schrift/Hintergrund (WCAG 2, Rückfrage 201).
pub const MIN_CONTRAST: f64 = 4.5;

/// Relative Leuchtdichte (WCAG 2) einer ARGB-Farbe.
pub fn luminance(c: u32) -> f64 {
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
pub fn default_palette(look: &MenuLook) -> Palette {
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

/// Mischung zweier ARGB-Farben (`t` = Anteil von `b`), deckend.
pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let ch = |s: u32| {
        let (x, y) = (((a >> s) & 255) as f32, ((b >> s) & 255) as f32);
        ((x + (y - x) * t).round() as u32) << s
    };
    0xFF00_0000 | ch(16) | ch(8) | ch(0)
}

/// 1-px-Rahmen.
pub fn outline(s: &mut Surface, r: Rect, argb: u32) {
    let c = Pargb::from_argb(argb);
    let all = s.bounds();
    s.fill_rect(Rect::new(r.x, r.y, r.w, 1), c, &all);
    s.fill_rect(Rect::new(r.x, r.bottom() - 1, r.w, 1), c, &all);
    s.fill_rect(Rect::new(r.x, r.y, 1, r.h), c, &all);
    s.fill_rect(Rect::new(r.right() - 1, r.y, 1, r.h), c, &all);
}

/// Gefülltes Feld mit Rahmen.
pub fn field_box(s: &mut Surface, r: Rect, fill: u32, border: u32) {
    let all = s.bounds();
    s.fill_rect(r, Pargb::from_argb(fill), &all);
    outline(s, r, border);
}

/// Knopf (Fläche mit Rahmen).
pub fn button(s: &mut Surface, r: Rect, fill: u32, border: u32) {
    field_box(s, r, fill, border);
}

/// Bild in `dst` einpassen (Seitenverhältnis bleibt, mittig; gefiltert, W3).
pub fn blit_fit(s: &mut Surface, img: &Surface, dst: Rect) {
    let r = jam_render::fit_rect(img.width(), img.height(), dst);
    if r.w <= 0 || r.h <= 0 {
        return;
    }
    if s.is_scaled() {
        // D4: in Gerätepixeln umrechnen (scharf statt vergrößerter Pixel)
        let (d, c) = (s.to_device(r), s.to_device(dst));
        if d.w <= 0 || d.h <= 0 {
            return;
        }
        let Some(scaled) = jam_render::resample(img, d.w as u32, d.h as u32) else {
            return;
        };
        for y in 0..d.h {
            for x in 0..d.w {
                if let Some(p) = scaled.pixel(x, y) {
                    s.blend_device_pixel(d.x + x, d.y + y, p, &c);
                }
            }
        }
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

/// Schrift des Dialogs (links, senkrecht mittig).
pub fn style(look: &MenuLook, bold: bool) -> TextStyle {
    let mut s = look.font.clone();
    s.bold = bold;
    s.halign = HAlign::Left;
    s.valign = VAlign::Center;
    s
}

/// Text in `rect` (beschnitten).
pub fn draw_text(s: &mut Surface, look: &MenuLook, st: &TextStyle, txt: &str, rect: Rect) {
    if txt.is_empty() || rect.w <= 0 {
        return;
    }
    let clip = rect.intersect(&s.bounds());
    if let Some(l) = text::layout_text_in(&look.fonts, st, txt, rect, clip, s.bounds()) {
        text::draw_mask(s, &l.mask, l.color, &clip);
    }
}

/// Breite eines Texts, wie er gezeichnet wird (BUG-024: nicht das Textmaß M der Engine, das
/// einen Zuschlag enthält und bei eingebetteten Bitmaps andere Vorschübe nutzt).
pub fn measure(look: &MenuLook, st: &TextStyle, txt: &str) -> i32 {
    if txt.is_empty() {
        return 0;
    }
    text::drawn_width(&look.fonts, st, txt).unwrap_or(0)
}

/// Zeilen höchstens `width` breit, an Leerzeichen umbrochen; `\n` beginnt eine neue Zeile.
pub fn wrap(look: &MenuLook, st: &TextStyle, txt: &str, width: i32) -> Vec<String> {
    let mut out = Vec::new();
    for para in txt.split('\n') {
        let mut line = String::new();
        for word in para.split(' ') {
            let cand = if line.is_empty() {
                word.to_owned()
            } else {
                format!("{line} {word}")
            };
            if !line.is_empty() && measure(look, st, &cand) > width {
                out.push(std::mem::take(&mut line));
                line = word.to_owned();
            } else {
                line = cand;
            }
        }
        out.push(line);
    }
    out
}

/// Hintergrund, Rahmen und Kopf mit Programmsymbol und Titel.
pub fn frame(s: &mut Surface, look: &MenuLook, c: &Palette, title: &str) {
    let all = s.bounds();
    let w = all.w;
    s.fill_rect(all, Pargb::from_argb(c.bg), &all);
    outline(s, all, c.border);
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
            blit_fit(s, &icon, Rect::new(6, 4, 32, 32));
        }
    }
    draw_text(
        s,
        look,
        &style(look, true),
        title,
        Rect::new(46, 0, w - 60, HEAD_H),
    );
}

/// Trennlinie über der Fußleiste.
pub fn foot_line(s: &mut Surface, c: &Palette, size: (u32, u32)) {
    let all = s.bounds();
    let (w, h) = (size.0 as i32, size.1 as i32);
    s.fill_rect(
        Rect::new(8, h - FOOT_H, w - 16, 1),
        Pargb::from_argb(c.line),
        &all,
    );
}

/// Knopf mit mittiger Beschriftung (Standardknopf fett) im Zustand `state` (D0c).
pub fn foot_button(
    s: &mut Surface,
    look: &MenuLook,
    c: &Palette,
    r: Rect,
    label: &str,
    default: bool,
    state: CtrlState,
) {
    state_box(s, c, r, c.field, state);
    let mut st = style(look, default);
    st.halign = HAlign::Center;
    st.color = c.state_text(state);
    draw_text(s, look, &st, label, r);
}

/// Auswahlfeld „‹ Wert ›“ (wie in den Einstellungen); `enabled = false` gedämpft. Die
/// Pfeilknöpfe zeigen ihren Zustand aus `ui` (D0c).
pub fn choice(
    s: &mut Surface,
    look: &MenuLook,
    c: &Palette,
    ui: &Interact,
    r: Rect,
    value: &str,
    enabled: bool,
) {
    let mut st = style(look, false);
    if !enabled {
        st.color = c.dim;
    }
    let field = ui.peek(r, enabled);
    state_box(
        s,
        c,
        r,
        c.field,
        CtrlState {
            pressed: false,
            ..field
        },
    );
    for (x, glyph) in [(r.x, "‹"), (r.right() - ARROW_W, "›")] {
        let b = Rect::new(x, r.y, ARROW_W, r.h);
        ui_button(s, c, ui, b, c.head, enabled);
        let mut g = st.clone();
        g.halign = HAlign::Center;
        g.bold = true;
        draw_text(s, look, &g, glyph, b);
    }
    let mut v = st;
    v.halign = HAlign::Center;
    draw_text(
        s,
        look,
        &v,
        value,
        Rect::new(r.x + ARROW_W + 4, r.y, r.w - 2 * ARROW_W - 8, r.h),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    /// Vorgabefarben, Kontrast, Mischung.
    #[test]
    fn palette_defaults_and_contrast() {
        let look = MenuLook::fallback(Arc::new(Default::default()));
        let (p, _) = palette(&look);
        assert!(!p.from_skin);
        assert_eq!(p, default_palette(&look));
        assert!(contrast(p.fg, p.bg) >= MIN_CONTRAST);
        assert!((contrast(0xFF00_0000, 0xFFFF_FFFF) - 21.0).abs() < 1e-9);
        assert_eq!(mix(0xFF00_0000, 0xFFFF_FFFF, 0.5), 0xFF80_8080);
    }

    /// Rahmen und Umbruch.
    #[test]
    fn outline_and_wrap() {
        let mut s = Surface::new(10, 10).unwrap();
        outline(&mut s, Rect::new(0, 0, 10, 10), 0xFFFF_0000);
        assert_eq!(s.pixel(0, 5), Some([0, 0, 255, 255]));
        assert_eq!(s.pixel(5, 5), Some([0, 0, 0, 0]));
        let look = MenuLook::fallback(Arc::new(Default::default()));
        let st = style(&look, false);
        assert_eq!(wrap(&look, &st, "a\nb", 1000), ["a", "b"]);
    }

    /// Rechter Rand der gezeichneten Pixel (relativ zu `x0`), 0 ohne Pixel.
    fn ink(look: &MenuLook, st: &TextStyle, t: &str, x0: i32) -> (Surface, i32) {
        let mut s = Surface::new(1200, 60).unwrap();
        draw_text(&mut s, look, st, t, Rect::new(x0, 0, 1100, 60));
        let mut right = x0;
        for y in 0..60 {
            for x in 0..1200 {
                if s.pixel(x, y).unwrap()[3] > 0 {
                    right = right.max(x + 1);
                }
            }
        }
        (s, right - x0)
    }

    /// BUG-024: `measure` liefert die gezeichnete Breite (mehrere Größen, fett, verschiedene
    /// Zeichen; eingebettete Bitmaps und Konturen): nichts liegt rechts davon, und der Abstand
    /// zum letzten Pixel ist höchstens der Seitenabstand der letzten Glyphe. Zusammengesetzt:
    /// `a` und dahinter `b` bei `measure(a)` deckt dieselben Pixel wie `a+b` (Schreibmarke).
    #[test]
    fn measure_equals_drawn_width() {
        let look = MenuLook::fallback(Arc::new(Default::default()));
        let words = [
            "AIMPMainForm › Play › Skin",
            "Btn (Bild)",
            "iiiii",
            "WWWW",
            "Hallo Welt",
            "Größe 160 × 90",
            "fl.,;:!|",
        ];
        for h in [9, 11, 13, 16, 20, 28] {
            for bold in [false, true] {
                let mut st = style(&look, bold);
                st.height = h;
                for t in words {
                    let m = measure(&look, &st, t);
                    let (_, w) = ink(&look, &st, t, 10);
                    assert!(w <= m, "h={h} bold={bold} „{t}“: Pixel bis {w}, Maß {m}");
                    // Abstand rechts = Seitenabstand der letzten Glyphe
                    let last = t.chars().last().unwrap().to_string();
                    let gap = measure(&look, &st, &last) - ink(&look, &st, &last, 10).1;
                    assert!(
                        m - w <= gap.max(1),
                        "h={h} bold={bold} „{t}“: Maß {m}, Pixel bis {w}"
                    );
                }
                for (a, b) in [("Hallo ", "Welt"), ("Btn", " (Bild)"), ("Größe", " 160")] {
                    let whole = format!("{a}{b}");
                    let l = text::layout_text(
                        &look.fonts,
                        &st,
                        &whole,
                        Rect::new(0, 0, 1 << 20, 60),
                        Rect::new(0, 0, 0, 0),
                    )
                    .unwrap();
                    if l.advance > l.measure {
                        // Die Engine beschneidet am Textmaß M (skin-text §5.1); dann ist das
                        // Ganze schmaler als seine Teile.
                        continue;
                    }
                    let (joined, _) = ink(&look, &st, &whole, 10);
                    let mut parts = Surface::new(1200, 60).unwrap();
                    draw_text(&mut parts, &look, &st, a, Rect::new(10, 0, 1100, 60));
                    let x = 10 + measure(&look, &st, a);
                    draw_text(&mut parts, &look, &st, b, Rect::new(x, 0, 1100, 60));
                    // gleiche Lage aller Pixel; die Deckung der Kantenglättung kann je
                    // Zeichenkette um wenige Stufen abweichen (Hinting im Zusammenhang)
                    let mask = |s: &Surface| -> Vec<bool> {
                        s.data().chunks(4).map(|p| p[3] > 0).collect()
                    };
                    assert!(
                        mask(&parts) == mask(&joined),
                        "h={h} bold={bold} „{a}“+„{b}“"
                    );
                }
            }
        }
    }
}
