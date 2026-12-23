//! Lage und Größe in der Vorschau ändern (Z6): Rechtecke in Formularkoordinaten (wie die
//! Engine sie für das Ruhebild berechnet) in Eigenschaften zurückrechnen, Ausrichtungshilfen,
//! Ausrichten und Verteilen.
//!
//! Regel nach `skin-layout.md` (Rückfrage 371):
//! - **Steuerelemente** (`PlaceInfo`, §3): Die Ränder werden so gesetzt, dass bei der
//!   aktuellen Größe des Elternobjekts `l + B + r` = Breite und `o + H + u` = Höhe gilt; dann
//!   liegt das Element bei jeder Verankerung (L/R/O/U) genau an der neuen Stelle. Die
//!   Verankerung bleibt.
//! - **Hintergrundobjekte** (`Alignment`, §2): Die Lage ergibt sich aus der Ausrichtung.
//!   Verschieben ändert `AlignmentMargins` (links/oben um die Verschiebung mehr, rechts/unten
//!   entsprechend weniger); ein Rand unter 0 wird abgelehnt. Die Größe ergibt sich aus
//!   Ausrichtung, Mindestgröße und Inhalt – Größe ändern wird mit Hinweis abgelehnt.
//! - Die Wurzel eines Formulars wird nicht verschoben.

use jam_render::Rect;
use jam_skin_format::xml::Element;

use crate::edit::{self, PropKey};

/// Toleranz der Ausrichtungshilfen in Pixeln.
pub const SNAP: i32 = 4;
/// Rasterweite.
pub const GRID: i32 = 4;

/// Warum eine Änderung abgelehnt wurde (Schlüssel der Sprachdatei).
pub type Refusal = &'static str;

fn nums(s: &str) -> Vec<i32> {
    s.trim_matches(|c| c == '(' || c == ')')
        .split(',')
        .map(|p| p.trim().parse().unwrap_or(0))
        .collect()
}

fn get_prop<'a>(el: &'a Element, name: &str) -> Option<&'a Element> {
    edit::find_prop(el, &[name.to_owned()])
}

/// Neue Lage `new` (Formularkoordinaten) für ein Element mit bisheriger Lage `old` im
/// Elternobjekt `parent` (Formularkoordinaten) in seine Eigenschaften schreiben.
pub fn place(el: &mut Element, parent: Rect, old: Rect, new: Rect) -> Result<bool, Refusal> {
    if old == new {
        return Ok(false);
    }
    match el.name.as_str() {
        "control" => {
            let (x, y) = (new.x - parent.x, new.y - parent.y);
            let (w, h) = (new.w.max(0), new.h.max(0));
            let anchors = get_prop(el, "PlaceInfo")
                .and_then(|p| p.get_attr("anchors"))
                .unwrap_or("1,1,0,0")
                .to_owned();
            let margins = format!("{x},{y},{},{}", parent.w - x - w, parent.h - y - h);
            edit::set_value(el, &PropKey::attr("PlaceInfo", "anchors"), Some(&anchors));
            edit::set_value(el, &PropKey::attr("PlaceInfo", "margins"), Some(&margins));
            edit::set_value(
                el,
                &PropKey::attr("PlaceInfo", "Size"),
                Some(&format!("{w},{h}")),
            );
            Ok(true)
        }
        "item" => {
            if (new.w, new.h) != (old.w, old.h) {
                return Err("info.item_size");
            }
            let (dx, dy) = (new.x - old.x, new.y - old.y);
            let mut m = get_prop(el, "AlignmentMargins")
                .and_then(|p| p.get_attr("value"))
                .map(nums)
                .unwrap_or_default();
            m.resize(4, 0);
            let n = [m[0] + dx, m[1] + dy, m[2] - dx, m[3] - dy];
            if n.iter().any(|v| *v < 0) {
                return Err("info.item_margins");
            }
            let v = format!("{},{},{},{}", n[0], n[1], n[2], n[3]);
            edit::set_value(el, &PropKey::value("AlignmentMargins"), Some(&v));
            Ok(true)
        }
        _ => Err("info.root_move"),
    }
}

/// Kanten und Mitten als Ausrichtungshilfen (x- bzw. y-Werte).
pub fn guides(rects: &[Rect]) -> (Vec<i32>, Vec<i32>) {
    let mut xs = Vec::new();
    let mut ys = Vec::new();
    for r in rects {
        xs.extend([r.x, r.x + r.w / 2, r.right()]);
        ys.extend([r.y, r.y + r.h / 2, r.bottom()]);
    }
    xs.sort_unstable();
    xs.dedup();
    ys.sort_unstable();
    ys.dedup();
    (xs, ys)
}

/// Bester Abstand von einem der Werte `own` zu einer Hilfe (höchstens [`SNAP`]); dazu die Hilfe.
fn best(own: &[i32], cands: &[i32]) -> Option<(i32, i32)> {
    let mut out: Option<(i32, i32)> = None;
    for &o in own {
        for &c in cands {
            let d = c - o;
            if d.abs() <= SNAP && out.is_none_or(|(b, _)| d.abs() < b.abs()) {
                out = Some((d, c));
            }
        }
    }
    out
}

fn grid_snap(v: i32) -> i32 {
    (v as f64 / GRID as f64).round() as i32 * GRID - v
}

/// Verschiebung (dx, dy) einrasten: erst an Hilfen (Kanten, Mitten), sonst am Raster (linke
/// obere Ecke). Liefert die Verschiebung und die benutzten Hilfslinien (x, y).
pub fn snap_move(
    r: Rect,
    (dx, dy): (i32, i32),
    xs: &[i32],
    ys: &[i32],
    grid: bool,
) -> ((i32, i32), (Option<i32>, Option<i32>)) {
    let m = Rect::new(r.x + dx, r.y + dy, r.w, r.h);
    let (mut gx, mut gy) = (None, None);
    let ax = match best(&[m.x, m.x + m.w / 2, m.right()], xs) {
        Some((d, c)) => {
            gx = Some(c);
            d
        }
        None if grid => grid_snap(m.x),
        None => 0,
    };
    let ay = match best(&[m.y, m.y + m.h / 2, m.bottom()], ys) {
        Some((d, c)) => {
            gy = Some(c);
            d
        }
        None if grid => grid_snap(m.y),
        None => 0,
    };
    ((dx + ax, dy + ay), (gx, gy))
}

/// Griffe: 0 links oben, 1 oben, 2 rechts oben, 3 rechts, 4 rechts unten, 5 unten,
/// 6 links unten, 7 links.
pub fn handles(r: Rect) -> [(i32, i32); 8] {
    let (cx, cy) = (r.x + r.w / 2, r.y + r.h / 2);
    [
        (r.x, r.y),
        (cx, r.y),
        (r.right(), r.y),
        (r.right(), cy),
        (r.right(), r.bottom()),
        (cx, r.bottom()),
        (r.x, r.bottom()),
        (r.x, cy),
    ]
}

/// Größe am Griff `h` um (dx, dy) ändern; bewegte Kanten rasten an Hilfen bzw. am Raster ein.
pub fn resize(
    r: Rect,
    h: usize,
    (dx, dy): (i32, i32),
    xs: &[i32],
    ys: &[i32],
    grid: bool,
) -> (Rect, (Option<i32>, Option<i32>)) {
    let (mut l, mut t, mut rr, mut b) = (r.x, r.y, r.right(), r.bottom());
    let (mut gx, mut gy) = (None, None);
    let edge = |v: i32, cands: &[i32], g: &mut Option<i32>| match best(&[v], cands) {
        Some((d, c)) => {
            *g = Some(c);
            v + d
        }
        None if grid => v + grid_snap(v),
        None => v,
    };
    if [0, 6, 7].contains(&h) {
        l = edge(l + dx, xs, &mut gx).min(rr);
    }
    if [2, 3, 4].contains(&h) {
        rr = edge(rr + dx, xs, &mut gx).max(l);
    }
    if [0, 1, 2].contains(&h) {
        t = edge(t + dy, ys, &mut gy).min(b);
    }
    if [4, 5, 6].contains(&h) {
        b = edge(b + dy, ys, &mut gy).max(t);
    }
    (Rect::new(l, t, rr - l, b - t), (gx, gy))
}

/// Ausrichten bzw. Verteilen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Right,
    Top,
    Bottom,
    HCenter,
    VCenter,
    DistributeH,
    DistributeV,
}

/// Neue Rechtecke (gleiche Reihenfolge): ausrichten an der gemeinsamen Hülle; verteilen mit
/// gleichen Abständen zwischen dem ersten und dem letzten (nach Lage sortiert).
pub fn align(rects: &[Rect], how: Align) -> Vec<Rect> {
    if rects.is_empty() {
        return Vec::new();
    }
    let l = rects.iter().map(|r| r.x).min().unwrap_or(0);
    let t = rects.iter().map(|r| r.y).min().unwrap_or(0);
    let rr = rects.iter().map(|r| r.right()).max().unwrap_or(0);
    let b = rects.iter().map(|r| r.bottom()).max().unwrap_or(0);
    let mut out = rects.to_vec();
    match how {
        Align::Left => out.iter_mut().for_each(|r| r.x = l),
        Align::Right => out.iter_mut().for_each(|r| r.x = rr - r.w),
        Align::Top => out.iter_mut().for_each(|r| r.y = t),
        Align::Bottom => out.iter_mut().for_each(|r| r.y = b - r.h),
        Align::HCenter => out.iter_mut().for_each(|r| r.x = (l + rr) / 2 - r.w / 2),
        Align::VCenter => out.iter_mut().for_each(|r| r.y = (t + b) / 2 - r.h / 2),
        Align::DistributeH | Align::DistributeV => {
            let h = how == Align::DistributeH;
            let mut order: Vec<usize> = (0..rects.len()).collect();
            order.sort_by_key(|&i| if h { rects[i].x } else { rects[i].y });
            let n = order.len() as i32;
            if n < 3 {
                return out;
            }
            let size: i32 = rects.iter().map(|r| if h { r.w } else { r.h }).sum();
            let span = if h { rr - l } else { b - t };
            let free = span - size;
            let mut pos = if h { l } else { t };
            for (k, &i) in order.iter().enumerate() {
                // Rest der Teilung auf die ersten Lücken verteilt
                if h {
                    out[i].x = pos;
                    pos += rects[i].w;
                } else {
                    out[i].y = pos;
                    pos += rects[i].h;
                }
                let k = k as i32;
                if k < n - 1 {
                    pos += free / (n - 1) + i32::from(k < free.rem_euclid(n - 1));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests;
