//! Fenstergeometrie ohne Fenster (U6, `docs/spec/ui-window.md` v0.2): sichtbarer Rand,
//! Griffzonen zum Größe ändern, Einrasten und Gruppen eingerasteter Fenster.
//!
//! - **Sichtbarer Rand** [Vorschlag JamPlayer, Rückfrage 181]: je Seite die Zahl der Zeilen
//!   bzw. Spalten am Rand, in denen kein Pixel mindestens halb deckend ist (Alpha < 128).
//!   Ein ganz durchsichtiges Bild hat keinen Rand (alle 0).
//! - **Griffzone** (§1): Abstand d vom Fensterrand (0 = äußerste Pixelreihe) mit
//!   `rand ≤ d ≤ rand + 4`, wobei `rand` der durchsichtige Rand dieser Seite ist (Pandemic:
//!   4 … 8). Unten ändert sie die Höhe, links/rechts die Breite, wenn die Richtung erlaubt ist;
//!   sonst und am oberen Rand verschiebt sie das Fenster (§1, Rückfrage 182).
//! - **Einrasten** (§3): Ein verschobenes Fenster springt bündig an den sichtbaren Rand eines
//!   anderen Fensters oder des Bildschirms, wenn der Abstand höchstens [`SNAP`] ist und sich
//!   die Fenster quer dazu überdecken.

use crate::{Rect, Surface};

/// Breite der Griffzone hinter dem sichtbaren Rand (d = rand … rand + 4).
pub const GRIP: i32 = 4;

/// Einrastabstand zwischen sichtbaren Rändern (§3: 7 rastet ein, 9 nicht; 8 rastet ein).
pub const SNAP: i32 = 8;

/// Ab diesem Alpha gilt ein Pixel als sichtbar.
pub const VISIBLE_ALPHA: u8 = 128;

/// Durchsichtiger Rand je Seite in Pixeln.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Insets {
    /// links
    pub left: i32,
    /// oben
    pub top: i32,
    /// rechts
    pub right: i32,
    /// unten
    pub bottom: i32,
}

impl Insets {
    /// Sichtbares Rechteck eines Fensters bei `pos` mit Größe `size`.
    pub fn visible(&self, pos: (i32, i32), size: (u32, u32)) -> Rect {
        Rect::new(
            pos.0 + self.left,
            pos.1 + self.top,
            (size.0 as i32 - self.left - self.right).max(0),
            (size.1 as i32 - self.top - self.bottom).max(0),
        )
    }
}

/// Durchsichtiger Rand eines gezeichneten Fensterbilds.
pub fn visible_insets(s: &Surface) -> Insets {
    let (w, h) = (s.width() as i32, s.height() as i32);
    // in Gerätepixeln (D3: auch bei skaliertem Bild)
    let seen = |x: i32, y: i32| s.device_pixel(x, y).is_some_and(|p| p[3] >= VISIBLE_ALPHA);
    let row = |y: i32| (0..w).any(|x| seen(x, y));
    let col = |x: i32| (0..h).any(|y| seen(x, y));
    let Some(top) = (0..h).find(|&y| row(y)) else {
        return Insets::default();
    };
    let bottom = (0..h).rev().find(|&y| row(y)).map_or(0, |y| h - 1 - y);
    let left = (0..w).find(|&x| col(x)).unwrap_or(0);
    let right = (0..w).rev().find(|&x| col(x)).map_or(0, |x| w - 1 - x);
    Insets {
        left,
        top,
        right,
        bottom,
    }
}

/// Richtung einer Größenänderung.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    /// unten
    South,
    /// rechts
    East,
    /// links
    West,
    /// unten rechts
    SouthEast,
    /// unten links
    SouthWest,
}

/// Wirkung eines Drucks am Fensterrand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeHit {
    /// Größe ändern
    Resize(Edge),
    /// Fenster verschieben (Rand ohne erlaubte Richtung)
    Move,
}

/// Griffzone bei (`x`, `y`) eines Fensters der Größe `size` mit durchsichtigem Rand `ins`;
/// `allow` = (Breite, Höhe) änderbar. `None` = keine Griffzone (Ereignis geht an den Inhalt).
pub fn edge_hit(
    size: (u32, u32),
    ins: Insets,
    x: i32,
    y: i32,
    allow: (bool, bool),
) -> Option<EdgeHit> {
    let (w, h) = (size.0 as i32, size.1 as i32);
    if x < 0 || y < 0 || x >= w || y >= h {
        return None;
    }
    let (dl, dt, dr, db) = (x, y, w - 1 - x, h - 1 - y);
    // im durchsichtigen Rand: keine Wirkung (§1, 0 … 3 px bei Pandemic)
    if dl < ins.left || dt < ins.top || dr < ins.right || db < ins.bottom {
        return None;
    }
    let zone = |d: i32, r: i32| d <= r + GRIP;
    let (l, t, r, b) = (
        zone(dl, ins.left),
        zone(dt, ins.top),
        zone(dr, ins.right),
        zone(db, ins.bottom),
    );
    let (aw, ah) = allow;
    let edge = match (l || r, b) {
        (true, true) if aw && ah => Some(if r { Edge::SouthEast } else { Edge::SouthWest }),
        (_, true) if ah => Some(Edge::South),
        (true, _) if aw => Some(if r { Edge::East } else { Edge::West }),
        _ => None,
    };
    match edge {
        Some(e) => Some(EdgeHit::Resize(e)),
        None if l || t || r || b => Some(EdgeHit::Move),
        None => None,
    }
}

/// Neue Lage und Größe bei einer Größenänderung `edge` um die Mausstrecke (`dx`, `dy`) ab
/// Lage `pos` und Größe `size`, begrenzt auf `min`/`max`. Links bleibt der rechte Rand stehen.
pub fn resized(
    edge: Edge,
    pos: (i32, i32),
    size: (u32, u32),
    (dx, dy): (i32, i32),
    min: (u32, u32),
    max: (Option<u32>, Option<u32>),
) -> ((i32, i32), (u32, u32)) {
    let clamp = |v: i64, lo: u32, hi: Option<u32>| -> u32 {
        let lo = i64::from(lo.max(1));
        let hi = hi.map_or(i64::from(u32::MAX), |h| i64::from(h).max(lo));
        v.clamp(lo, hi) as u32
    };
    let (w0, h0) = (i64::from(size.0), i64::from(size.1));
    let (dx, dy) = (i64::from(dx), i64::from(dy));
    let east = matches!(edge, Edge::East | Edge::SouthEast);
    let west = matches!(edge, Edge::West | Edge::SouthWest);
    let south = matches!(edge, Edge::South | Edge::SouthEast | Edge::SouthWest);
    let w = if east {
        clamp(w0 + dx, min.0, max.0)
    } else if west {
        clamp(w0 - dx, min.0, max.0)
    } else {
        size.0
    };
    let h = if south {
        clamp(h0 + dy, min.1, max.1)
    } else {
        size.1
    };
    let x = if west {
        pos.0 + (size.0 as i32 - w as i32)
    } else {
        pos.0
    };
    ((x, pos.1), (w, h))
}

/// Überdecken sich die Spannen [a0, a1) und [b0, b1) (oder berühren sie sich bis auf `slack`)?
fn spans_meet(a0: i32, a1: i32, b0: i32, b1: i32, slack: i32) -> bool {
    a0 < b1 + slack && b0 < a1 + slack
}

/// Verschiebung (dx, dy), die das sichtbare Rechteck `moving` an das nächste andere sichtbare
/// Rechteck bzw. an den Bildschirmrand `screen` anlegt (Abstand ≤ `threshold`, je Achse der
/// kleinste); (0, 0) ohne Treffer.
pub fn snap_delta(
    moving: Rect,
    others: &[Rect],
    screen: Option<Rect>,
    threshold: i32,
) -> (i32, i32) {
    let mut best: (Option<i32>, Option<i32>) = (None, None);
    let take = |slot: &mut Option<i32>, d: i32| {
        if d.abs() <= threshold && slot.is_none_or(|b| d.abs() < b.abs()) {
            *slot = Some(d);
        }
    };
    for o in others {
        if o.is_empty() {
            continue;
        }
        if spans_meet(moving.y, moving.bottom(), o.y, o.bottom(), threshold) {
            // links an die rechte Kante des anderen, rechts an dessen linke Kante
            take(&mut best.0, o.right() - moving.x);
            take(&mut best.0, o.x - moving.right());
        }
        if spans_meet(moving.x, moving.right(), o.x, o.right(), threshold) {
            take(&mut best.1, o.bottom() - moving.y);
            take(&mut best.1, o.y - moving.bottom());
        }
    }
    if let Some(s) = screen {
        take(&mut best.0, s.x - moving.x);
        take(&mut best.0, s.right() - moving.right());
        take(&mut best.1, s.y - moving.y);
        take(&mut best.1, s.bottom() - moving.bottom());
    }
    (best.0.unwrap_or(0), best.1.unwrap_or(0))
}

/// Liegen die sichtbaren Rechtecke `a` und `b` bündig aneinander (eine Kante gemeinsam, quer
/// dazu überdeckt)?
pub fn attached(a: Rect, b: Rect) -> bool {
    let horiz =
        (a.right() == b.x || b.right() == a.x) && spans_meet(a.y, a.bottom(), b.y, b.bottom(), 0);
    let vert =
        (a.bottom() == b.y || b.bottom() == a.y) && spans_meet(a.x, a.right(), b.x, b.right(), 0);
    horiz || vert
}

/// Fenster, die (auch über andere) an Fenster `root` eingerastet sind, ohne `root` selbst;
/// Indizes in `rects`.
pub fn group(rects: &[Rect], root: usize) -> Vec<usize> {
    let mut inside = vec![false; rects.len()];
    if root >= rects.len() {
        return Vec::new();
    }
    inside[root] = true;
    let mut queue = vec![root];
    while let Some(k) = queue.pop() {
        for (j, r) in rects.iter().enumerate() {
            if !inside[j] && attached(rects[k], *r) {
                inside[j] = true;
                queue.push(j);
            }
        }
    }
    (0..rects.len())
        .filter(|&j| inside[j] && j != root)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const RIM: Insets = Insets {
        left: 4,
        top: 4,
        right: 4,
        bottom: 4,
    };

    #[test]
    fn insets_from_alpha() {
        let mut s = Surface::new(20, 10).unwrap();
        assert_eq!(visible_insets(&s), Insets::default());
        for y in 4..6 {
            for x in 3..15 {
                s.set_pixel(x, y, [0, 0, 0, 255]);
            }
        }
        // halb durchsichtiger Schatten zählt nicht
        s.set_pixel(0, 0, [0, 0, 0, 100]);
        assert_eq!(
            visible_insets(&s),
            Insets {
                left: 3,
                top: 4,
                right: 5,
                bottom: 4
            }
        );
    }

    /// Testfall 1: AllowResizeByHeight, ab 5 px über dem unteren Rand → Höhe; ab 2 px bei
    /// durchsichtigem Rand → nichts. Ziehen um +10 → Höhe +10.
    #[test]
    fn grip_zone_bottom() {
        let size = (100, 80);
        let hit = |y| edge_hit(size, RIM, 50, y, (false, true));
        assert_eq!(hit(80 - 5), Some(EdgeHit::Resize(Edge::South)));
        assert_eq!(hit(80 - 9), Some(EdgeHit::Resize(Edge::South)), "d = 8");
        assert_eq!(hit(80 - 10), None, "d = 9: Inhalt");
        assert_eq!(hit(80 - 2), None, "Schattenrand");
        let (pos, sz) = resized(
            Edge::South,
            (10, 20),
            size,
            (0, 10),
            (50, 40),
            (Some(100), None),
        );
        assert_eq!((pos, sz), ((10, 20), (100, 90)));
        // Begrenzung
        let (_, sz) = resized(
            Edge::South,
            (10, 20),
            size,
            (0, -100),
            (50, 40),
            (None, Some(85)),
        );
        assert_eq!(sz, (100, 40));
        let (_, sz) = resized(
            Edge::South,
            (10, 20),
            size,
            (0, 100),
            (50, 40),
            (None, Some(85)),
        );
        assert_eq!(sz, (100, 85));
        // ohne Rand: d 0 … 4
        assert_eq!(
            edge_hit(size, Insets::default(), 50, 79, (false, true)),
            Some(EdgeHit::Resize(Edge::South))
        );
    }

    /// Testfall 2: AllowResizeByWidth = False: rechter Rand verschiebt; oberer Rand ebenso.
    #[test]
    fn grip_zone_disallowed_moves() {
        let size = (100, 80);
        assert_eq!(
            edge_hit(size, RIM, 94, 40, (false, true)),
            Some(EdgeHit::Move)
        );
        assert_eq!(
            edge_hit(size, RIM, 50, 5, (true, true)),
            Some(EdgeHit::Move)
        );
        assert_eq!(
            edge_hit(size, RIM, 94, 40, (true, true)),
            Some(EdgeHit::Resize(Edge::East))
        );
        assert_eq!(
            edge_hit(size, RIM, 5, 74, (true, true)),
            Some(EdgeHit::Resize(Edge::SouthWest))
        );
        let (pos, sz) = resized(Edge::West, (10, 20), size, (-10, 0), (50, 40), (None, None));
        assert_eq!((pos, sz), ((0, 20), (110, 80)), "rechter Rand bleibt");
        assert_eq!(edge_hit(size, RIM, 50, 40, (true, true)), None);
    }

    /// Testfall 3: zwei Fenster mit 4-px-Schattenrand: sichtbarer Abstand 7 → bündig (Rechtecke
    /// überlappen 8); 9 → bleibt.
    #[test]
    fn snap_between_visible_edges() {
        let size = (100, 60);
        let main = RIM.visible((0, 0), size);
        for (gap, snapped) in [(6, true), (7, true), (8, true), (9, false), (12, false)] {
            // zweites Fenster darunter: sichtbarer Abstand `gap`
            let y = main.bottom() + gap - RIM.top;
            let moving = RIM.visible((0, y), size);
            let (dx, dy) = snap_delta(moving, &[main], None, SNAP);
            assert_eq!(dx, 0);
            if snapped {
                assert_eq!(dy, -gap);
                let window_y = y + dy;
                assert_eq!(size.1 as i32 - window_y, 8, "Rechtecke überlappen 8");
            } else {
                assert_eq!(dy, 0, "Abstand {gap}");
            }
        }
        // ohne Überdeckung quer dazu: kein Einrasten
        let far = RIM.visible((300, 63), size);
        assert_eq!(snap_delta(far, &[main], None, SNAP), (0, 0));
        // Bildschirmrand
        let screen = Rect::new(0, 0, 640, 480);
        let near = Rect::new(5, 100, 50, 50);
        assert_eq!(snap_delta(near, &[], Some(screen), SNAP), (-5, 0));
    }

    /// Testfall 4: Hauptfenster mit eingerasteter Playlist (unten) und Equalizer (rechts an der
    /// Playlist) → Gruppe; ein entferntes Fenster gehört nicht dazu.
    #[test]
    fn attached_group() {
        let main = Rect::new(100, 100, 120, 50);
        let pl = Rect::new(100, 150, 120, 80);
        let eq = Rect::new(220, 160, 60, 40);
        let far = Rect::new(400, 100, 50, 50);
        assert!(attached(main, pl));
        assert!(!attached(main, eq), "Ecke berührt nicht");
        assert_eq!(group(&[main, pl, eq, far], 0), vec![1, 2]);
        // gemeinsames Verschieben um (+100, +60): alle Lagen gleich versetzt
        let moved: Vec<Rect> = [main, pl, eq]
            .iter()
            .map(|r| Rect::new(r.x + 100, r.y + 60, r.w, r.h))
            .collect();
        assert_eq!(group(&[moved[0], moved[1], moved[2], far], 0), vec![1, 2]);
    }
}
