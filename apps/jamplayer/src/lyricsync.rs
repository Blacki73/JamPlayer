//! Mitscrollen des synchronen Liedtexts (X5, JamPlayer-Festlegung, Antwort 230; Vorschlag,
//! Rückfrage 260).
//!
//! - Ziel: die aktuelle Zeile im oberen Drittel der Ansicht (Oberkante der Zeile bei
//!   Ansichtshöhe / 3); in niedrigen Ansichten so, dass die Zeile ganz sichtbar ist; begrenzt
//!   auf den Bildlauf.
//! - Weich: je Schritt ein Anteil [`STEP_SHARE`] des Abstands, mindestens 1 px, ab
//!   [`SNAP`] px direkt ans Ziel. Schritte im Takt der Menüs (50 ms).
//! - Hat der Nutzer selbst geblättert (Rad, Leiste, Tasten: ein Ereignis in der Infobox hat den
//!   Bildlauf geändert), ruht das Mitscrollen [`USER_PAUSE`] lang ab dem letzten Blättern.

use std::time::{Duration, Instant};

/// Ruhezeit nach eigenem Blättern.
pub const USER_PAUSE: Duration = Duration::from_secs(5);
/// Anteil des Abstands je Schritt.
pub const STEP_SHARE: f64 = 0.35;
/// Abstand (px), ab dem ein Schritt direkt ans Ziel geht.
pub const SNAP: i32 = 2;

/// Zustand des Mitscrollens einer Ansicht.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Follow {
    /// letztes Blättern durch den Nutzer
    user_at: Option<Instant>,
    /// Bewegung läuft (letzter Schritt hat den Bildlauf geändert)
    moving: bool,
}

/// Bildlauf, der die Zeile mit Oberkante `line_top` (relativ zum Inhalt) und Höhe `line_h`
/// ins obere Drittel einer Ansicht der Höhe `view_h` bringt, mindestens so weit, dass die Zeile
/// unten nicht abgeschnitten ist; begrenzt auf 0…`max`.
pub fn target(line_top: i32, line_h: i32, view_h: i32, max: i32) -> i32 {
    (line_top - view_h / 3)
        .max(line_top + line_h - view_h)
        .clamp(0, max.max(0))
}

/// Nächster Bildlauf von `current` Richtung `target`.
pub fn step(current: i32, target: i32) -> i32 {
    let d = target - current;
    if d.abs() <= SNAP {
        return target;
    }
    let s = (f64::from(d) * STEP_SHARE).round() as i32;
    current + if s == 0 { d.signum() } else { s }
}

impl Follow {
    /// Der Nutzer hat zur Zeit `now` selbst geblättert.
    pub fn user_scrolled(&mut self, now: Instant) {
        self.user_at = Some(now);
    }

    /// Neu beginnen (anderer Titel, anderer Text, Klick auf eine Zeile).
    pub fn reset(&mut self) {
        *self = Follow::default();
    }

    /// Ruht das Mitscrollen (Nutzer hat vor weniger als [`USER_PAUSE`] geblättert)?
    pub fn paused(&self, now: Instant) -> bool {
        self.user_at
            .is_some_and(|t| now.saturating_duration_since(t) < USER_PAUSE)
    }

    /// Ein Schritt zur Zeit `now` beim Bildlauf `current`; `target` ist das Ziel (`None`: keine
    /// aktuelle Zeile). Liefert den neuen Bildlauf oder `None`, wenn nichts zu tun ist.
    pub fn tick(&mut self, now: Instant, current: i32, target: Option<i32>) -> Option<i32> {
        self.moving = false;
        if self.paused(now) {
            return None;
        }
        let target = target.filter(|&t| t != current)?;
        self.moving = true;
        Some(step(current, target))
    }

    /// Läuft gerade eine Bewegung (schnellerer Takt)?
    pub fn moving(&self) -> bool {
        self.moving
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_in_upper_third() {
        assert_eq!(target(300, 15, 90, 1000), 270);
        // am Anfang und am Ende begrenzt
        assert_eq!(target(10, 15, 90, 1000), 0);
        assert_eq!(target(990, 15, 90, 500), 500);
        assert_eq!(target(50, 15, 90, -5), 0);
        // niedrige Ansicht: Zeile ganz sichtbar
        assert_eq!(target(28, 14, 14, 100), 28);
        // Zeilen als Einheit (Dateiinfo): 9 sichtbare Zeilen, Zeile 10 → Bildlauf 7
        assert_eq!(target(10, 1, 9, 50), 7);
    }

    #[test]
    fn steps_are_smooth_and_reach_target() {
        assert_eq!(step(0, 100), 35);
        assert_eq!(step(100, 0), 65);
        assert_eq!(step(0, 2), 2);
        assert_eq!(step(10, 8), 8);
        let mut cur = 0;
        let mut n = 0;
        while cur != 200 {
            let next = step(cur, 200);
            assert!(next > cur && next <= 200);
            cur = next;
            n += 1;
        }
        assert!((5..=15).contains(&n), "{n} Schritte");
    }

    /// Simulierte Zeit: Mitscrollen, Blättern durch den Nutzer, 5 s Ruhe, weiter.
    #[test]
    fn user_scroll_pauses_five_seconds() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let mut f = Follow::default();
        let mut cur = 0;
        let mut now = 0;
        // folgt bis zum Ziel 100
        while let Some(o) = f.tick(at(now), cur, Some(100)) {
            cur = o;
            now += 50;
        }
        assert_eq!(cur, 100);
        assert!(!f.moving());
        // Nutzer blättert auf 20 (Rad)
        cur = 20;
        f.user_scrolled(at(now));
        let scrolled = now;
        assert_eq!(f.tick(at(now), cur, Some(140)), None);
        assert!(f.paused(at(now)));
        // weiteres Blättern verlängert die Ruhe
        now += 3_000;
        cur = 60;
        f.user_scrolled(at(now));
        let scrolled2 = now;
        now = scrolled + 5_000;
        assert_eq!(f.tick(at(now), cur, Some(140)), None, "noch in Ruhe");
        now = scrolled2 + 4_999;
        assert_eq!(f.tick(at(now), cur, Some(140)), None);
        assert!(!f.moving());
        now = scrolled2 + 5_000;
        let o = f.tick(at(now), cur, Some(140)).expect("folgt wieder");
        assert_eq!(o, step(60, 140));
        assert!(f.moving());
    }

    #[test]
    fn no_current_line_and_reset() {
        let t = Instant::now();
        let mut f = Follow::default();
        assert!(!f.moving());
        assert_eq!(f.tick(t, 30, None), None);
        assert_eq!(f.tick(t, 80, Some(80)), None);
        f.user_scrolled(t);
        assert_eq!(f.tick(t, 0, Some(80)), None);
        f.reset();
        assert!(!f.paused(t));
        assert_eq!(f.tick(t, 0, Some(80)), Some(step(0, 80)));
    }
}
