//! BUG-136: senkrechte Bildlaufleiste der eigenen Listen (Podcasts, Podcast-Suche,
//! Radio-Browser, Filterliste …) – wie die übrigen eigenen Listen (Kürzel der Einstellungen,
//! Liedtext): Mausrad (3 Zeilen), Schieber ziehen, Klick in die Bahn blättert seitenweise. Nur
//! sichtbar, wenn die Liste mehr Zeilen hat als Platz.
//!
//! Die Liste hält ihren Bildlauf (erste sichtbare Zeile) selbst; [`ListBar`] merkt sich nur das
//! Ziehen. Zeilen werden um [`BAR_W`] + 2 schmaler, wenn die Leiste zu sehen ist
//! ([`rows_width`]).

use jam_render::window::{PointerButton, PointerEvent};
use jam_render::{Pargb, Rect, Surface};

use crate::Palette;

/// Breite der Leiste.
pub const BAR_W: i32 = 10;
/// Kleinste Länge des Schiebers.
pub const THUMB_MIN: i32 = 16;
/// Zeilen je Mausrad-Raste.
pub const WHEEL_ROWS: i32 = 3;

/// Bahn und Schieber an der rechten Innenkante von `view` für `total` Zeilen, von denen `rows`
/// ab `first` sichtbar sind; `None`, wenn alles passt.
pub fn geometry(view: Rect, first: usize, rows: usize, total: usize) -> Option<(Rect, Rect)> {
    let max = total.saturating_sub(rows.max(1));
    if max == 0 || view.h <= 2 {
        return None;
    }
    let track = Rect::new(view.right() - 1 - BAR_W, view.y + 1, BAR_W, view.h - 2);
    let len = ((i64::from(track.h) * rows as i64 / total as i64) as i32)
        .clamp(THUMB_MIN.min(track.h), track.h);
    let top = track.y + (track.h - len) * first.min(max) as i32 / max as i32;
    Some((track, Rect::new(track.x, top, track.w, len)))
}

/// Breite der Zeilen in `view`: ohne Leiste die ganze, mit Leiste um sie schmaler.
pub fn rows_width(view: Rect, rows: usize, total: usize) -> i32 {
    if total > rows.max(1) {
        view.w - BAR_W - 2
    } else {
        view.w
    }
}

/// Zieh-Zustand der Leiste einer Liste.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ListBar {
    /// Ziehen des Schiebers: Mauslage beim Drücken, Bildlauf beim Drücken.
    drag: Option<(i32, usize)>,
}

impl ListBar {
    /// Wird gerade gezogen?
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// Mausereignis für die Liste in `view`; `Some(neuer Bildlauf)`, wenn die Leiste (bzw. das
    /// Mausrad über der Liste) es nimmt – auch unverändert –, sonst `None` (dann ist es ein
    /// Ereignis für die Zeilen).
    pub fn pointer(
        &mut self,
        ev: &PointerEvent,
        view: Rect,
        first: usize,
        rows: usize,
        total: usize,
    ) -> Option<usize> {
        let max = total.saturating_sub(rows.max(1));
        let clamp = |v: i64| v.clamp(0, max as i64) as usize;
        match *ev {
            PointerEvent::Wheel(x, y, d) if view.contains(x, y) => {
                let step = if d > 0.0 { -WHEEL_ROWS } else { WHEEL_ROWS };
                Some(clamp(first as i64 + i64::from(step)))
            }
            PointerEvent::Pressed(x, y, PointerButton::Left) => {
                let (track, thumb) = geometry(view, first, rows, total)?;
                if thumb.contains(x, y) {
                    self.drag = Some((y, first));
                    return Some(first);
                }
                if !track.contains(x, y) {
                    return None;
                }
                // Klick in die Bahn: eine Seite weiter bzw. zurück
                let page = rows.max(1) as i64;
                Some(if y < thumb.y {
                    clamp(first as i64 - page)
                } else {
                    clamp(first as i64 + page)
                })
            }
            PointerEvent::Moved(_, y) => {
                let (y0, s0) = self.drag?;
                let (track, thumb) = geometry(view, first, rows, total)?;
                let free = i64::from((track.h - thumb.h).max(1));
                let dy = i64::from(y - y0);
                Some(clamp(
                    s0 as i64 + (dy * max as i64 + free / 2 * dy.signum()) / free,
                ))
            }
            PointerEvent::Released(..) | PointerEvent::Left | PointerEvent::Cancel => {
                self.drag.take().map(|_| first)
            }
            _ => None,
        }
    }

    /// Leiste zeichnen (Bahn in der Feldfarbe, Schieber in `dim`, beim Ziehen in `select`).
    pub fn draw(
        &self,
        s: &mut Surface,
        c: &Palette,
        view: Rect,
        first: usize,
        rows: usize,
        total: usize,
    ) {
        let Some((track, thumb)) = geometry(view, first, rows, total) else {
            return;
        };
        s.fill_rect(track, Pargb::from_argb(c.bg), &view);
        let fill = if self.dragging() { c.select } else { c.dim };
        s.fill_rect(
            Rect::new(thumb.x + 1, thumb.y, thumb.w - 2, thumb.h),
            Pargb::from_argb(fill),
            &view,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: Rect = Rect {
        x: 0,
        y: 0,
        w: 100,
        h: 202,
    };

    #[test]
    fn no_bar_when_everything_fits() {
        assert!(geometry(VIEW, 0, 10, 10).is_none());
        assert_eq!(rows_width(VIEW, 10, 10), 100);
        assert_eq!(rows_width(VIEW, 10, 11), 100 - BAR_W - 2);
    }

    #[test]
    fn wheel_track_click_and_drag() {
        let mut b = ListBar::default();
        // 100 Zeilen, 10 sichtbar
        let (track, thumb) = geometry(VIEW, 0, 10, 100).unwrap();
        assert_eq!(track, Rect::new(89, 1, BAR_W, 200));
        assert_eq!(thumb.h, 20);
        assert_eq!(
            b.pointer(&PointerEvent::Wheel(5, 5, -1.0), VIEW, 0, 10, 100),
            Some(3)
        );
        assert_eq!(
            b.pointer(&PointerEvent::Wheel(5, 5, 1.0), VIEW, 0, 10, 100),
            Some(0)
        );
        // Bahn unter dem Schieber: eine Seite weiter
        let below = PointerEvent::Pressed(track.x + 2, 150, PointerButton::Left);
        assert_eq!(b.pointer(&below, VIEW, 0, 10, 100), Some(10));
        // Zeilenbereich gehört nicht der Leiste
        let row = PointerEvent::Pressed(10, 50, PointerButton::Left);
        assert_eq!(b.pointer(&row, VIEW, 0, 10, 100), None);
        // Schieber ziehen: halbe freie Bahn → halber Bildlauf
        let grab = PointerEvent::Pressed(track.x + 2, thumb.y + 5, PointerButton::Left);
        assert_eq!(b.pointer(&grab, VIEW, 0, 10, 100), Some(0));
        assert!(b.dragging());
        let free = track.h - thumb.h;
        let to = b.pointer(
            &PointerEvent::Moved(0, thumb.y + 5 + free / 2),
            VIEW,
            0,
            10,
            100,
        );
        assert_eq!(to, Some(45));
        let end = b.pointer(&PointerEvent::Moved(0, 1000), VIEW, 45, 10, 100);
        assert_eq!(end, Some(90), "begrenzt");
        assert_eq!(
            b.pointer(
                &PointerEvent::Released(0, 0, PointerButton::Left),
                VIEW,
                90,
                10,
                100
            ),
            Some(90)
        );
        assert!(!b.dragging());
        // ohne Ziehen gehört Bewegen nicht der Leiste
        assert_eq!(
            b.pointer(&PointerEvent::Moved(0, 10), VIEW, 0, 10, 100),
            None
        );
    }
}
