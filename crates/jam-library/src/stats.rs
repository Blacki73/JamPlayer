//! Wiedergaben zählen (W1, Rückfrage 221): Ein Titel zählt als gespielt, sobald **gehörte**
//! Zeit die Hälfte seiner Dauer oder vier Minuten erreicht (das Kleinere). Gehört ist nur
//! Zeit, in der die Position mit der Uhr fortschreitet; Sprünge (Spulen) zählen nicht. Jeder
//! Start eines Titels (auch Wiederholung) zählt höchstens einmal.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Obergrenze der nötigen Hörzeit.
pub const COUNT_AFTER: Duration = Duration::from_secs(4 * 60);
/// Spielraum zwischen Positionsfortschritt und Uhr (Takt der Positionsmeldungen).
pub const SLACK: Duration = Duration::from_secs(1);

/// Nötige Hörzeit für einen Titel der Dauer `duration` (unbekannt: [`COUNT_AFTER`]).
pub fn threshold(duration: Option<Duration>) -> Duration {
    match duration {
        Some(d) if !d.is_zero() => (d / 2).min(COUNT_AFTER),
        _ => COUNT_AFTER,
    }
}

/// Beobachteter Zustand der Wiedergabe.
#[derive(Debug, Clone, Copy)]
pub struct Observation<'a> {
    /// Kennung dieses Starts (neu bei jedem Start, auch bei Wiederholung)
    pub start_id: u64,
    pub path: &'a Path,
    pub position: Duration,
    pub duration: Option<Duration>,
    /// läuft gerade (nicht pausiert)
    pub playing: bool,
}

#[derive(Debug)]
struct Current {
    start_id: u64,
    path: PathBuf,
    threshold: Duration,
    last_pos: Duration,
    last_at: Instant,
    listened: Duration,
    counted: bool,
}

/// Zählt Wiedergaben aus regelmäßigen Beobachtungen.
#[derive(Debug, Default)]
pub struct PlayTracker {
    cur: Option<Current>,
}

impl PlayTracker {
    /// Neuer Stand zur Zeit `now` (`None` = nichts läuft). Liefert den Pfad, wenn die
    /// Wiedergabe gerade zu zählen ist.
    pub fn observe(&mut self, obs: Option<Observation<'_>>, now: Instant) -> Option<PathBuf> {
        let Some(o) = obs else {
            self.cur = None;
            return None;
        };
        let c = match self.cur.as_mut() {
            Some(c) if c.start_id == o.start_id => c,
            _ => {
                self.cur = Some(Current {
                    start_id: o.start_id,
                    path: o.path.to_path_buf(),
                    threshold: threshold(o.duration),
                    last_pos: o.position,
                    last_at: now,
                    listened: Duration::ZERO,
                    counted: false,
                });
                return None;
            }
        };
        if o.playing && o.position >= c.last_pos {
            let dp = o.position - c.last_pos;
            let dt = now.saturating_duration_since(c.last_at);
            if dp <= dt + SLACK {
                c.listened += dp;
            }
        }
        c.last_pos = o.position;
        c.last_at = now;
        if !c.counted && c.listened >= c.threshold {
            c.counted = true;
            return Some(c.path.clone());
        }
        None
    }

    /// Bisher gehörte Zeit des laufenden Starts.
    pub fn listened(&self) -> Duration {
        self.cur.as_ref().map_or(Duration::ZERO, |c| c.listened)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: fn(u64) -> Duration = Duration::from_secs;

    fn obs(id: u64, pos: u64, dur: Option<u64>, playing: bool) -> Option<Observation<'static>> {
        Some(Observation {
            start_id: id,
            path: Path::new("/m/a.mp3"),
            position: S(pos),
            duration: dur.map(S),
            playing,
        })
    }

    #[test]
    fn thresholds() {
        assert_eq!(threshold(Some(S(60))), S(30));
        assert_eq!(threshold(Some(S(480))), S(240));
        assert_eq!(threshold(Some(S(3600))), COUNT_AFTER);
        assert_eq!(threshold(None), COUNT_AFTER);
        assert_eq!(threshold(Some(Duration::ZERO)), COUNT_AFTER);
    }

    /// Hälfte eines kurzen Titels: gezählt genau einmal.
    #[test]
    fn counts_at_half() {
        let t0 = Instant::now();
        let mut p = PlayTracker::default();
        assert_eq!(p.observe(obs(1, 0, Some(100), true), t0), None);
        for k in 1..50 {
            assert_eq!(
                p.observe(obs(1, k, Some(100), true), t0 + S(k)),
                None,
                "{k}"
            );
        }
        assert_eq!(
            p.observe(obs(1, 50, Some(100), true), t0 + S(50)),
            Some(PathBuf::from("/m/a.mp3"))
        );
        assert_eq!(p.observe(obs(1, 90, Some(100), true), t0 + S(90)), None);
        // neuer Start (Wiederholung) zählt wieder
        assert_eq!(p.observe(obs(2, 0, Some(100), true), t0 + S(101)), None);
        let mut hit = None;
        for k in 1..=50 {
            hit = hit.or(p.observe(obs(2, k, Some(100), true), t0 + S(101 + k)));
        }
        assert!(hit.is_some());
    }

    /// Langer Titel: nach vier Minuten gezählt.
    #[test]
    fn counts_after_four_minutes() {
        let t0 = Instant::now();
        let mut p = PlayTracker::default();
        p.observe(obs(1, 0, Some(3600), true), t0);
        let mut at = None;
        for k in 1..=300u64 {
            if p.observe(obs(1, k, Some(3600), true), t0 + S(k)).is_some() {
                at = Some(k);
            }
        }
        assert_eq!(at, Some(240));
    }

    /// Spulen und Pause zählen nicht als gehört.
    #[test]
    fn seeking_and_pause_do_not_count() {
        let t0 = Instant::now();
        let mut p = PlayTracker::default();
        p.observe(obs(1, 0, Some(100), true), t0);
        p.observe(obs(1, 1, Some(100), true), t0 + S(1));
        // Sprung auf 90 s in einer Sekunde
        assert_eq!(p.observe(obs(1, 90, Some(100), true), t0 + S(2)), None);
        assert_eq!(p.listened(), S(1));
        // pausiert: Uhr läuft, Position nicht
        p.observe(obs(1, 90, Some(100), false), t0 + S(60));
        // zurückgespult
        p.observe(obs(1, 10, Some(100), true), t0 + S(61));
        assert_eq!(p.listened(), S(1));
        // danach normal weiter
        p.observe(obs(1, 11, Some(100), true), t0 + S(62));
        assert_eq!(p.listened(), S(2));
        // nichts läuft: vergessen
        assert_eq!(p.observe(None, t0 + S(63)), None);
        assert_eq!(p.listened(), Duration::ZERO);
    }
}
