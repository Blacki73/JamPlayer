//! Zeichenhilfen des Editors. Farben, Schrift, Text und Rahmen kommen aus der gemeinsamen
//! Bibliothek `jam-ui` (wie die Player-Dialoge, Antwort zu Rückfrage 339); hier nur, was der
//! Editor zusätzlich braucht (Farben für Abweichung und Auswahlrahmen, Schachbrett, Kürzen).

use std::sync::Arc;

use jam_render::{FillMode, Pargb, Rect, Surface};
use jam_skin_engine::menu::MenuLook;
use jam_skin_engine::text::{FontDb, HAlign, TextStyle};

pub use jam_ui::{draw_text, measure, mix, outline, style};

/// Farben des Fensters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Palette {
    pub bg: u32,
    pub fg: u32,
    pub dim: u32,
    pub border: u32,
    pub field: u32,
    pub head: u32,
    pub select: u32,
    pub line: u32,
    pub error: u32,
    /// Hervorhebung abweichender Werte
    pub changed: u32,
    /// Rahmen um das gewählte Element in der Vorschau
    pub frame: u32,
}

/// Schrift und Farben (Vorgabe der Menüs, wie die Player-Dialoge ohne Skin-Farben).
pub fn look() -> (MenuLook, Palette) {
    let mut look = MenuLook::fallback(Arc::new(FontDb::default()));
    // BUG-088: Text der Oberfläche immer aus den Konturen, geglättet (keine eingebetteten
    // Bitmaps der Schrift wie bei Skin-Texten)
    for f in [
        &mut look.font,
        &mut look.font_disabled,
        &mut look.font_selected,
    ] {
        f.bitmaps = false;
        f.mono_hinting = false;
        f.smooth = true;
    }
    let b = jam_ui::default_palette(&look);
    let p = Palette {
        bg: b.bg,
        fg: b.fg,
        dim: b.dim,
        border: b.border,
        field: b.field,
        head: b.head,
        select: b.select,
        line: b.line,
        error: b.error,
        changed: 0xFFFF_E9A8,
        frame: 0xFFE0_1E5A,
    };
    (look, p)
}

/// Text in einer Farbe.
pub fn draw_colored(
    s: &mut Surface,
    look: &MenuLook,
    txt: &str,
    rect: Rect,
    color: u32,
    bold: bool,
) {
    let mut st = style(look, bold);
    st.color = color;
    draw_text(s, look, &st, txt, rect);
}

/// Fläche füllen.
pub fn fill(s: &mut Surface, r: Rect, argb: u32) {
    let all = s.bounds();
    s.fill_rect(r, Pargb::from_argb(argb), &all);
}

/// 1-px-Rahmen, beschnitten auf `clip`.
pub fn outline_clipped(s: &mut Surface, r: Rect, argb: u32, clip: Rect) {
    let c = Pargb::from_argb(argb);
    let clip = clip.intersect(&s.bounds());
    for e in [
        Rect::new(r.x, r.y, r.w, 1),
        Rect::new(r.x, r.bottom() - 1, r.w, 1),
        Rect::new(r.x, r.y, 1, r.h),
        Rect::new(r.right() - 1, r.y, 1, r.h),
    ] {
        s.fill_rect(e, c, &clip);
    }
}

/// Knopf mit mittiger Beschriftung.
pub fn button(s: &mut Surface, look: &MenuLook, c: &Palette, r: Rect, label: &str, on: bool) {
    jam_ui::button(s, r, if on { c.select } else { c.field }, c.border);
    let mut st = style(look, on);
    st.halign = HAlign::Center;
    draw_text(s, look, &st, label, r);
}

/// Eingabefeld.
pub fn field_box(s: &mut Surface, c: &Palette, r: Rect, focused: bool) {
    jam_ui::field_box(s, r, c.field, if focused { c.select } else { c.border });
}

/// Schachbrett hinter durchsichtigen Vorschauen (8 px, relativ zum Ursprung der Vorschau).
pub fn checker(x: i32, y: i32) -> u32 {
    if ((x.div_euclid(8)) + (y.div_euclid(8))) % 2 == 0 {
        0xFFFF_FFFF
    } else {
        0xFFCC_CCCC
    }
}

/// Schachbrett in `area` mit Ursprung `origin`.
pub fn fill_checker(s: &mut Surface, area: Rect, origin: (i32, i32)) {
    let area = area.intersect(&s.bounds());
    let x0 = (area.x - origin.0).div_euclid(8) * 8 + origin.0;
    let y0 = (area.y - origin.1).div_euclid(8) * 8 + origin.1;
    let mut y = y0;
    while y < area.bottom() {
        let mut x = x0;
        while x < area.right() {
            let c = checker(x - origin.0, y - origin.1);
            let r = Rect::new(x, y, 8, 8).intersect(&area);
            s.fill_rect(r, Pargb::from_argb(c), &area);
            x += 8;
        }
        y += 8;
    }
}

/// Bild 1:1 bei `at` („source over“), beschnitten auf `clip`.
pub fn blit(s: &mut Surface, img: &Surface, at: (i32, i32), clip: Rect) {
    let src = img.bounds();
    let dst = Rect::new(at.0, at.1, src.w, src.h);
    s.draw_image(&img.as_image(), src, dst, FillMode::Stretch, &clip);
}

/// Bild eingepasst (verkleinert, nie vergrößert über `max_scale`) mittig in `area`.
pub fn blit_fit(s: &mut Surface, img: &Surface, area: Rect, max_scale: u32) -> Rect {
    let (iw, ih) = (img.width().max(1), img.height().max(1));
    let scale = f64::min(
        f64::from(area.w.max(1)) / f64::from(iw),
        f64::from(area.h.max(1)) / f64::from(ih),
    )
    .min(f64::from(max_scale.max(1)));
    let (w, h) = (
        ((f64::from(iw) * scale).floor() as i32).max(1),
        ((f64::from(ih) * scale).floor() as i32).max(1),
    );
    let r = Rect::new(area.x + (area.w - w) / 2, area.y + (area.h - h) / 2, w, h);
    s.draw_image(&img.as_image(), img.bounds(), r, FillMode::Stretch, &area);
    r
}

/// Text auf `width` kürzen (mit „…“).
pub fn ellipsize(look: &MenuLook, st: &TextStyle, txt: &str, width: i32) -> String {
    if measure(look, st, txt) <= width {
        return txt.to_owned();
    }
    let chars: Vec<char> = txt.chars().collect();
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let cand: String = chars[..mid].iter().collect::<String>() + "…";
        if measure(look, st, &cand) <= width {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    chars[..lo].iter().collect::<String>() + "…"
}

#[cfg(test)]
mod tests {
    use super::*;

    /// BUG-088: Oberflächentext bei 130 % in Gerätepixeln und geglättet (Zwischentöne), ohne
    /// eingebettete Bitmaps.
    #[test]
    fn ui_text_smoothed_at_scale() {
        let (look, _) = look();
        assert!(!look.font.bitmaps && look.font.smooth);
        let mut s = Surface::new_scaled(120, 20, 130).unwrap();
        fill(&mut s, Rect::new(0, 0, 120, 20), 0xFFFF_FFFF);
        draw_colored(
            &mut s,
            &look,
            "Eigenschaften",
            Rect::new(2, 0, 116, 20),
            0xFF00_0000,
            false,
        );
        let (w, h) = (s.width() as i32, s.height() as i32);
        assert_eq!((w, h), (156, 26), "Gerätepixel");
        let mut dark = 0;
        let mut mid = 0;
        for y in 0..h {
            for x in 0..w {
                let v = s.device_pixel(x, y).unwrap()[1];
                if v < 0x30 {
                    dark += 1;
                } else if (0x40..0xC0).contains(&v) {
                    mid += 1;
                }
            }
        }
        assert!(dark > 20, "Text gezeichnet ({dark})");
        assert!(mid > 10, "geglättet ({mid} Zwischentöne)");
    }
}
