//! Zeichenhilfen im Stil der Player-Dialoge (Konverter, Einstellungen): Farben und Schrift der
//! Menü-Vorgabe (`MenuLook::fallback`), Text über die Textschicht der Engine, Rahmen, Knöpfe,
//! Felder. Eigenständig im Editor (der Player hält seine Hilfen privat).

use std::sync::Arc;

use jam_render::{FillMode, Pargb, Rect, Surface};
use jam_skin_engine::menu::MenuLook;
use jam_skin_engine::text::{self, FontDb, HAlign, TextStyle, VAlign};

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

/// Mischung zweier Farben (`t` = Anteil von `b`), deckend.
pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let ch = |s: u32| {
        let (x, y) = (((a >> s) & 255) as f32, ((b >> s) & 255) as f32);
        ((x + (y - x) * t).round() as u32) << s
    };
    0xFF00_0000 | ch(16) | ch(8) | ch(0)
}

/// Schrift und Farben (Vorgabe der Menüs, wie die Player-Dialoge ohne Skin-Farben).
pub fn look() -> (MenuLook, Palette) {
    let look = MenuLook::fallback(Arc::new(FontDb::default()));
    let p = Palette {
        bg: look.background,
        fg: look.font.color,
        dim: look.font_disabled.color,
        border: look.border1,
        field: 0xFFFF_FFFF,
        head: mix(look.background, look.highlight, 0.25),
        select: look.highlight,
        line: look.separator_color,
        error: 0xFFC0_2020,
        changed: 0xFFFF_E9A8,
        frame: 0xFFE0_1E5A,
    };
    (look, p)
}

/// Schrift (links, senkrecht mittig).
pub fn style(look: &MenuLook, bold: bool) -> TextStyle {
    let mut s = look.font.clone();
    s.bold = bold;
    s.halign = HAlign::Left;
    s.valign = VAlign::Center;
    s
}

/// Text in `rect` (beschnitten auf `rect`).
pub fn draw_text(s: &mut Surface, look: &MenuLook, st: &TextStyle, txt: &str, rect: Rect) {
    if txt.is_empty() || rect.w <= 0 || rect.h <= 0 {
        return;
    }
    let clip = rect.intersect(&s.bounds());
    if let Some(l) = text::layout_text_in(&look.fonts, st, txt, rect, clip, s.bounds()) {
        text::draw_mask(s, &l.mask, l.color, &clip);
    }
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

/// Breite eines Texts.
pub fn measure(look: &MenuLook, st: &TextStyle, txt: &str) -> i32 {
    if txt.is_empty() {
        return 0;
    }
    text::measure(&look.fonts, st, txt).unwrap_or(0)
}

/// Fläche füllen.
pub fn fill(s: &mut Surface, r: Rect, argb: u32) {
    let all = s.bounds();
    s.fill_rect(r, Pargb::from_argb(argb), &all);
}

/// 1-px-Rahmen.
pub fn outline(s: &mut Surface, r: Rect, argb: u32) {
    fill(s, Rect::new(r.x, r.y, r.w, 1), argb);
    fill(s, Rect::new(r.x, r.bottom() - 1, r.w, 1), argb);
    fill(s, Rect::new(r.x, r.y, 1, r.h), argb);
    fill(s, Rect::new(r.right() - 1, r.y, 1, r.h), argb);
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
    fill(s, r, if on { c.select } else { c.field });
    outline(s, r, c.border);
    let mut st = style(look, on);
    st.halign = HAlign::Center;
    draw_text(s, look, &st, label, r);
}

/// Eingabefeld.
pub fn field_box(s: &mut Surface, c: &Palette, r: Rect, focused: bool) {
    fill(s, r, c.field);
    outline(s, r, if focused { c.select } else { c.border });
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
