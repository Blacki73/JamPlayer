//! `TabControl` im Ruhezustand (`skin-list-controls.md` v0.1 §1): Registerkarten aus dem
//! Binding auf `Action`, Anordnung waagerecht oder senkrecht, Überdeckung, Beschriftung mit
//! Kürzung.

use jam_render::{Rect, Surface};
use jam_skin_format::xml::Element;

use super::{draw_skin_image, Form};
use crate::props;
use crate::resources::{FontSpec, TextureRef};
use crate::text::{self, HAlign, TextLayout, VAlign};

/// Eine gezeichnete Registerkarte.
#[derive(Debug, Clone, PartialEq)]
pub struct TabItem {
    /// Index in der Datenquelle (0 = erste Karte).
    pub index: usize,
    /// Name der Registerkarte.
    pub name: String,
    /// Kartenrechteck (absolut, unbeschnitten).
    pub rect: Rect,
    /// Sichtbarer Teil: Kartenrechteck beschnitten auf Fläche bzw. Elementrechteck.
    pub clip: Rect,
    /// Aktive Karte.
    pub active: bool,
    /// Einzelbild von `TabsOptions.Skin` (§1.3; fehlt es, 0).
    pub frame: u32,
    /// Gezeichneter Text (nach Kürzung) und sein Satz; `None` ohne Text oder Schrift.
    pub text: Option<(String, TextLayout)>,
}

/// `TabsOptions.ZOrderSorting` (§1.4 Überdeckung).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ZOrder {
    /// `tctzFromLeftAndRightToMain` (Vorgabe)
    ToMain,
    /// `tctzFromLeftToRight`: rechts liegt oben
    LeftToRight,
    /// `tctzFromRightToLeft`: links liegt oben
    RightToLeft,
}

fn sub<'a>(el: &'a Element, name: &str) -> Option<&'a Element> {
    el.children_named("property").find(|c| {
        c.get_attr("name")
            .is_some_and(|n| n.eq_ignore_ascii_case(name))
    })
}

fn sub_value<'a>(el: &'a Element, name: &str) -> Option<&'a str> {
    sub(el, name)?.get_attr("value")
}

/// Kürzung (§1.5): passt M(Text) nicht in `width`, das längste Präfix p mit
/// M(p + "...") ≤ `width` und p + "..."; ohne solches Präfix "...".
pub(super) fn ellipsize(textw: &str, width: i32, measure: &dyn Fn(&str) -> Option<i32>) -> String {
    ellipsize_with(textw, width, "...", measure)
}

/// Kürzung wie [`ellipsize`] mit frei wählbarem Auslassungszeichen `e`: längstes Präfix p
/// mit P(p + e) ≤ `width`, sonst nur `e`.
pub(super) fn ellipsize_with(
    textw: &str,
    width: i32,
    e: &str,
    measure: &dyn Fn(&str) -> Option<i32>,
) -> String {
    if measure(textw).is_none_or(|m| m <= width) {
        return textw.to_owned();
    }
    // N5 (BUG-085): Halbierungssuche statt Zeichen für Zeichen (die Breite wächst mit dem
    // Präfix); vorher bis zu eine Messung je Zeichen, bei langen Pfaden Dutzende je Zelle
    let chars: Vec<char> = textw.chars().collect();
    let with = |k: usize| chars[..k].iter().collect::<String>() + e;
    let fits = |k: usize| measure(&with(k)).is_some_and(|m| m <= width);
    let (mut lo, mut hi) = (0usize, chars.len().saturating_sub(1));
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if fits(mid) {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    if lo >= 1 && fits(lo) {
        with(lo)
    } else {
        e.to_owned()
    }
}

impl Form {
    /// `TabsOptions.Skin` von Objekt `i`, aufgelöst.
    pub(super) fn tab_texture(&self, i: usize) -> Option<crate::resources::ResolvedTexture> {
        let opts = props::find(&self.nodes[i].properties, "TabsOptions")?;
        let t = TextureRef::parse(sub(opts, "Skin")?);
        if !t.is_set() {
            return None;
        }
        self.resources.resolve_texture(&t)
    }

    /// Registerkarten des `TabControl` `i` in Zeichenreihenfolge (die aktive zuletzt), nur
    /// die gezeichneten (§1.4 Sichtbarkeit). Leer für andere Klassen oder ohne Datenquelle.
    pub fn tabs(&self, i: usize) -> Vec<TabItem> {
        let n = &self.nodes[i];
        if !n.class.eq_ignore_ascii_case("TabControl") {
            return Vec::new();
        }
        // Datenquelle: Binding auf `Action` (§1.1); das letzte mit angebotenen Karten
        let Some((names, active)) = n
            .bindings
            .iter()
            .rev()
            .filter(|b| b.target_pin.eq_ignore_ascii_case("Action"))
            .find_map(|b| {
                let names = self.pin_source.tabs(&b.source, &b.source_pin)?;
                Some((names, self.pin_source.active_tab(&b.source, &b.source_pin)))
            })
        else {
            return Vec::new();
        };
        if names.is_empty() {
            return Vec::new();
        }
        let active = active.min(names.len() - 1);
        let empty = Element::new("property");
        let opts = props::find(&n.properties, "TabsOptions").unwrap_or(&empty);
        let opt_bool = |name: &str| {
            sub_value(opts, name)
                .and_then(props::parse_bool)
                .unwrap_or(false)
        };
        let opt_int = |name: &str| sub_value(opts, name).and_then(props::parse_int);
        let opt_list = |name: &str, def: [i32; 4]| {
            sub_value(opts, name)
                .and_then(props::parse_list::<4>)
                .unwrap_or(def)
        };
        let vertical = props::value(&n.properties, "VerticalLayout")
            .and_then(props::parse_bool)
            .unwrap_or(false);
        let [ol, ot, or, ob] = props::value(&n.properties, "TabsOffset")
            .and_then(props::parse_list::<4>)
            .unwrap_or([0; 4]);
        let r = n.rect;
        let area = Rect::new(
            r.x + ol,
            r.y + ot,
            (r.w - ol - or).max(0),
            (r.h - ot - ob).max(0),
        );
        // Registertextur (§1.3): Einzelbildgröße fw × fh
        let tex = self.tab_texture(i);
        let img = tex.as_ref().and_then(|t| self.image_named(&t.image));
        let (fw, fh) = img
            .and_then(|im| im.frame_rect(0))
            .map_or((0, 0), |f| (f.width as i32, f.height as i32));
        let frames = img.map_or(1, |im| im.frame_count());
        // Schriften und Abstände je Zustand (§1.5)
        let font = |active: bool| -> FontSpec {
            let el = if active {
                sub(opts, "FontActive").or_else(|| sub(opts, "Font"))
            } else {
                sub(opts, "Font")
            };
            el.map(|e| self.resources.resolve_font(e))
                .unwrap_or_default()
        };
        let offsets = |active: bool| {
            if active {
                opt_list("TextOffsetsActive", [0, 1, 0, 0])
            } else {
                opt_list("TextOffsets", [0, 0, 0, 0])
            }
        };
        let halign = sub_value(opts, "TextAlignment")
            .and_then(HAlign::parse)
            .unwrap_or(HAlign::Center);
        let style = |active: bool| self.make_style(&font(active), halign, VAlign::Center);
        let measure = |s: &str, active: bool| text::measure(&self.fonts, &style(active), s);
        let auto = opt_bool("AutoSize");
        let fill = opt_bool("FillTheWidth");
        let max_w = opt_int("AutoSizeMaxWidth").unwrap_or(0);
        let indent = opt_int("IndentBetweenTabs").unwrap_or(0);
        let partial = opt_bool("ShowPartiallyVisibleTabs");
        let zorder = match sub_value(opts, "ZOrderSorting").map(str::trim) {
            Some(z) if z.eq_ignore_ascii_case("tctzFromLeftToRight") => ZOrder::LeftToRight,
            Some(z) if z.eq_ignore_ascii_case("tctzFromRightToLeft") => ZOrder::RightToLeft,
            _ => ZOrder::ToMain,
        };
        let count = names.len() as i32;
        // Kartenrechtecke
        let mut rects = Vec::new();
        let (mut x, mut y) = (area.x, area.y);
        for (k, name) in names.iter().enumerate() {
            let act = k == active;
            let rect = if vertical {
                // v0.13 §1.4: bei AutoSize max(Fläche, fw); gezeichnet auf die Fläche beschnitten
                let w = if auto { area.w.max(fw) } else { fw };
                let rc = Rect::new(area.x, y, w, fh);
                y += fh + indent;
                rc
            } else {
                let w = if fill {
                    // Rest an die letzten Karten [UNBESTÄTIGT]
                    let base = area.w / count;
                    let rest = area.w % count;
                    base + i32::from(k as i32 >= count - rest)
                } else if auto {
                    let [l, _, rr, _] = offsets(act);
                    let m = measure(name, act).unwrap_or(0);
                    let w = fw.max(m + l + rr);
                    if max_w > 0 {
                        w.min(max_w)
                    } else {
                        w
                    }
                } else {
                    fw
                };
                let h = if auto && !fill { area.h } else { fh };
                let rc = Rect::new(x, area.y, w, h);
                x += w + indent;
                rc
            };
            rects.push(rect);
        }
        // Sichtbarkeit (§1.4): über den Rand der Fläche ragende Karten entfallen, mit
        // ShowPartiallyVisibleTabs abgeschnitten
        let element_clip = r;
        let mut items: Vec<TabItem> = Vec::new();
        for (k, (name, rect)) in names.iter().zip(&rects).enumerate() {
            let (end, limit, start) = if vertical {
                (rect.bottom(), area.bottom(), rect.y)
            } else {
                (rect.right(), area.right(), rect.x)
            };
            let clip = if end <= limit {
                rect.intersect(&element_clip)
            } else if partial && start < limit {
                rect.intersect(&area).intersect(&element_clip)
            } else {
                continue;
            };
            // senkrecht: Karte auf die Fläche beschnitten (v0.13 §1.4); Text nach der vollen
            // Kartenbreite
            let clip = if vertical {
                clip.intersect(&area)
            } else {
                clip
            };
            if clip.is_empty() {
                continue;
            }
            let act = k == active;
            let frame = {
                let f = u32::from(act);
                if f < frames {
                    f
                } else {
                    0
                }
            };
            let [l, t, rr, b] = offsets(act);
            let trect = Rect::new(
                rect.x + l,
                rect.y + t,
                (rect.w - l - rr).max(0),
                (rect.h - t - b).max(0),
            );
            let st = style(act);
            let shown = ellipsize(name, trect.w, &|s| text::measure(&self.fonts, &st, s));
            // Beschnitt auf Karte und Element, nicht auf das Textrechteck (v0.4 §1.5)
            let text =
                text::layout_text_in(&self.fonts, &st, &shown, trect, clip, clip).map(|mut t| {
                    t.clip_to(&clip);
                    (shown.clone(), t)
                });
            items.push(TabItem {
                index: k,
                name: name.clone(),
                rect: *rect,
                clip,
                active: act,
                frame,
                text,
            });
        }
        // Zeichenreihenfolge: aktive zuletzt, übrige nach ZOrderSorting
        let key = |t: &TabItem| -> i64 {
            if t.active {
                return i64::MAX;
            }
            let k = t.index as i64;
            match zorder {
                ZOrder::ToMain => -(k - active as i64).abs(),
                ZOrder::LeftToRight => k,
                ZOrder::RightToLeft => -k,
            }
        };
        items.sort_by_key(key);
        items
    }

    /// Zeichnet die Registerkarten von `TabControl` `i` (§1.3–§1.5).
    /// Registerkarte des `TabControl` `i` unter (`x`, `y`) (W5): (Index, Quelle, Pin der
    /// Datenquelle). Die zuletzt gezeichnete (oben liegende) gewinnt.
    pub fn tab_at(&self, i: usize, x: i32, y: i32) -> Option<(usize, String, String)> {
        let t = self
            .tabs(i)
            .into_iter()
            .rev()
            .find(|t| t.clip.contains(x, y))?;
        let b = self.nodes[i].bindings.iter().rev().find(|b| {
            b.target_pin.eq_ignore_ascii_case("Action")
                && self.pin_source.tabs(&b.source, &b.source_pin).is_some()
        })?;
        Some((
            t.index,
            b.source.trim().to_owned(),
            b.source_pin.trim().to_owned(),
        ))
    }

    pub(super) fn render_tabs(&self, i: usize, s: &mut Surface, clip: &Rect) {
        let tex = self.tab_texture(i);
        let img = tex.as_ref().and_then(|t| self.image_named(&t.image));
        for t in self.tabs(i) {
            let c = t.clip.intersect(clip);
            if c.is_empty() {
                continue;
            }
            if let Some(img) = img {
                match tex.as_ref().and_then(|x| self.tint_color(x)) {
                    Some((mode, color)) => {
                        let tinted = super::tint_image(img, mode, color);
                        draw_skin_image(s, &tinted, t.frame, t.rect, &c);
                    }
                    None => draw_skin_image(s, img, t.frame, t.rect, &c),
                }
            }
            if !self.text_enabled {
                continue;
            }
            if let Some((_, l)) = &t.text {
                if let Some((m, col)) = &l.shadow {
                    text::draw_mask(s, m, *col, &c);
                }
                text::draw_mask(s, &l.mask, l.color, &c);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ellipsize;

    #[test]
    fn ellipsis_rule() {
        // Maß = 10 je Zeichen
        let m = |s: &str| Some(10 * s.chars().count() as i32);
        assert_eq!(ellipsize("abcdef", 60, &m), "abcdef");
        assert_eq!(ellipsize("abcdef", 59, &m), "ab...");
        assert_eq!(ellipsize("abcdef", 40, &m), "a...");
        assert_eq!(ellipsize("abcdef", 39, &m), "...");
    }

    /// N5 (BUG-085): Die Halbierungssuche liefert dasselbe wie die Suche Zeichen für Zeichen
    /// (längstes Präfix, das mit „...“ passt), bei unterschiedlich breiten Zeichen.
    #[test]
    fn ellipsis_bisection_matches_linear() {
        let w = |c: char| match c {
            'i' | 'l' | '.' => 3,
            'm' | 'w' => 11,
            _ => 7,
        };
        let calls = std::cell::Cell::new(0);
        let m = |s: &str| {
            calls.set(calls.get() + 1);
            Some(s.chars().map(w).sum::<i32>())
        };
        let linear = |t: &str, width: i32| {
            let chars: Vec<char> = t.chars().collect();
            if m(t).unwrap() <= width {
                return t.to_owned();
            }
            for k in (1..chars.len()).rev() {
                let p: String = chars[..k].iter().collect::<String>() + "...";
                if m(&p).unwrap() <= width {
                    return p;
                }
            }
            "...".to_owned()
        };
        let text = "/home/nutzer/Musik/Interpret mit langem Namen/Album/01 Titel.wav";
        for width in [0, 5, 9, 10, 15, 30, 77, 120, 300, 1000] {
            assert_eq!(
                ellipsize(text, width, &m),
                linear(text, width),
                "Breite {width}"
            );
        }
        calls.set(0);
        ellipsize(text, 120, &m);
        assert!(
            calls.get() <= 10,
            "{} Messungen statt höchstens 10",
            calls.get()
        );
    }
}
