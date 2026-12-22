//! Einfärben von Bildern (`docs/spec/skin-resources.md` §4.3, `ColorMode`).
//!
//! Eingefärbt wird jedes Pixel ohne Vormultiplikation; das Alpha des Bildes bleibt erhalten.

use crate::premul;

/// Einfärbemodus (`ColorMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TintMode {
    /// 0 (`cmTint`): `rgb' = rgb + (c.rgb − rgb) · ca/255`.
    #[default]
    Tint,
    /// 1 (`cmHue`): in HSL `H' = H(c)`, `S' = S · S(c)`, `L' = L`.
    Hue,
    /// 2 (`cmColor`): in HSL `H' = H(c)`, `S' = S(c)`, `L' = L`.
    Color,
}

impl TintMode {
    /// Modus zu einem `ColorMode`-Wert; `None` bei unbekannten Werten.
    pub fn from_code(code: i32) -> Option<Self> {
        match code {
            0 => Some(TintMode::Tint),
            1 => Some(TintMode::Hue),
            2 => Some(TintMode::Color),
            _ => None,
        }
    }
}

/// Färbt BGRA-Pixel (vormultipliziert) mit der ARGB-Farbe `color` ein.
pub fn tint_pixels(data: &mut [u8], mode: TintMode, color: u32) {
    let ca = (color >> 24) & 0xFF;
    let (cr, cg, cb) = ((color >> 16) as u8, (color >> 8) as u8, color as u8);
    let (ch, cs, _) = rgb_to_hsl(cr, cg, cb);
    for px in data.as_chunks_mut::<4>().0 {
        let a = px[3];
        if a == 0 {
            continue;
        }
        let (r, g, b) = (unpremul(px[2], a), unpremul(px[1], a), unpremul(px[0], a));
        let (r, g, b) = match mode {
            TintMode::Tint => {
                let mix = |v: u8, c: u8| -> u8 {
                    ((u32::from(v) * (255 - ca) + u32::from(c) * ca + 127) / 255) as u8
                };
                (mix(r, cr), mix(g, cg), mix(b, cb))
            }
            TintMode::Hue => {
                let (_, s, l) = rgb_to_hsl(r, g, b);
                hsl_to_rgb(ch, s * cs, l)
            }
            TintMode::Color => {
                let (_, _, l) = rgb_to_hsl(r, g, b);
                hsl_to_rgb(ch, cs, l)
            }
        };
        px[0] = premul(b, a);
        px[1] = premul(g, a);
        px[2] = premul(r, a);
    }
}

fn unpremul(c: u8, a: u8) -> u8 {
    ((u32::from(c) * 255 + u32::from(a) / 2) / u32::from(a)).min(255) as u8
}

/// RGB (0–255) → HSL (H in Grad 0–360, S und L 0–1), Doppelkegelmodell.
pub fn rgb_to_hsl(r: u8, g: u8, b: u8) -> (f64, f64, f64) {
    let (r, g, b) = (
        f64::from(r) / 255.0,
        f64::from(g) / 255.0,
        f64::from(b) / 255.0,
    );
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    let d = max - min;
    if d <= 0.0 {
        return (0.0, 0.0, l);
    }
    let s = if l <= 0.5 {
        d / (max + min)
    } else {
        d / (2.0 - max - min)
    };
    let h = if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    } * 60.0;
    (h, s, l)
}

/// HSL → RGB (0–255, gerundet).
pub fn hsl_to_rgb(h: f64, s: f64, l: f64) -> (u8, u8, u8) {
    let s = s.clamp(0.0, 1.0);
    let l = l.clamp(0.0, 1.0);
    let q = if l <= 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let hk = h.rem_euclid(360.0) / 360.0;
    let ch = |t: f64| -> u8 {
        let t = t.rem_euclid(1.0);
        let v = if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        };
        (v * 255.0).round().clamp(0.0, 255.0) as u8
    };
    (ch(hk + 1.0 / 3.0), ch(hk), ch(hk - 1.0 / 3.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsl_roundtrip() {
        for &(r, g, b) in &[(255, 182, 119), (127, 73, 25), (0, 0, 255), (12, 200, 99)] {
            let (h, s, l) = rgb_to_hsl(r, g, b);
            assert_eq!(hsl_to_rgb(h, s, l), (r, g, b));
        }
    }
}
