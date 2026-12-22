//! Wann ein Titel als gehört gilt (Y4).
//!
//! - Datei: Länge mindestens [`MIN_SECS`]; gemeldet wird nach der Hälfte der Länge, spätestens
//!   nach [`MAX_WAIT_SECS`]. Ohne bekannte Länge nach [`MAX_WAIT_SECS`].
//! - Radio (nur wenn eingeschaltet): je ICY-Titel einmal, nach [`RADIO_SECS`] Hörzeit
//!   desselben Titels; ohne Interpret/Titel nichts.
//! - Gezählt wird die **Hörzeit**: nur solange gespielt wird, Pausen zählen nicht, Spulen
//!   verfälscht nichts. Ein Sprung der Uhr über [`Tracker::max_step`] (Ruhezustand, hängender
//!   Takt) zählt höchstens als `max_step`.
//! - „Spielt gerade“ geht beim ersten Spielen eines meldbaren Titels hinaus.
//!
//! Die Uhr kommt von außen (`now`), damit Tests sie simulieren und Xvfb-Tests sie
//! beschleunigen können.

use std::time::Duration;

use super::{Listen, Track};

/// Mindestlänge eines Titels (s).
pub const MIN_SECS: u32 = 30;
/// Spätestens nach dieser Hörzeit wird gemeldet (s).
pub const MAX_WAIT_SECS: u32 = 240;
/// Hörzeit eines ICY-Titels bis zur Meldung (s).
pub const RADIO_SECS: u32 = 30;

/// Was gerade läuft.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Observation {
    /// Kennung des Abspielvorgangs (bei Radio zusätzlich der ICY-Titel); ändert sie sich,
    /// beginnt ein neuer Titel
    pub key: String,
    pub track: Track,
    pub stream: bool,
    /// spielt (nicht pausiert)
    pub playing: bool,
}

/// Ergebnis einer Beobachtung.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    NowPlaying(Track),
    Scrobble(Listen),
}

#[derive(Debug, Clone)]
struct Current {
    key: String,
    track: Track,
    stream: bool,
    heard: Duration,
    last: Option<Duration>,
    announced: bool,
    done: bool,
    started: Option<i64>,
}

/// Zählt die Hörzeit des laufenden Titels.
#[derive(Debug, Clone)]
pub struct Tracker {
    cur: Option<Current>,
    /// Radio scrobbeln
    pub radio: bool,
    /// größter gezählter Schritt zwischen zwei Beobachtungen
    pub max_step: Duration,
}

impl Default for Tracker {
    fn default() -> Self {
        Tracker {
            cur: None,
            radio: false,
            max_step: Duration::from_secs(10),
        }
    }
}

impl Tracker {
    /// Hörzeit des laufenden Titels.
    pub fn heard(&self) -> Duration {
        self.cur.as_ref().map_or(Duration::ZERO, |c| c.heard)
    }

    fn eligible(&self, c: &Current) -> bool {
        if !c.track.valid() {
            return false;
        }
        if c.stream {
            return self.radio;
        }
        c.track.duration_secs == 0 || c.track.duration_secs >= MIN_SECS
    }

    fn threshold(c: &Current) -> Duration {
        let secs = if c.stream {
            RADIO_SECS
        } else if c.track.duration_secs == 0 {
            MAX_WAIT_SECS
        } else {
            (c.track.duration_secs / 2).min(MAX_WAIT_SECS)
        };
        Duration::from_secs(u64::from(secs))
    }

    /// Stand zur Zeit `now` (Uhr des Aufrufers) und `unix` (Unix-Sekunden für den Start);
    /// `obs = None`: nichts läuft.
    pub fn observe(&mut self, now: Duration, unix: i64, obs: Option<Observation>) -> Vec<Event> {
        let Some(o) = obs else {
            if let Some(c) = self.cur.as_mut() {
                c.last = None;
            }
            return Vec::new();
        };
        if self.cur.as_ref().is_none_or(|c| c.key != o.key) {
            self.cur = Some(Current {
                key: o.key.clone(),
                track: o.track.clone(),
                stream: o.stream,
                heard: Duration::ZERO,
                last: None,
                announced: false,
                done: false,
                started: None,
            });
        }
        let max_step = self.max_step;
        let mut out = Vec::new();
        let Some(mut c) = self.cur.take() else {
            return out;
        };
        // Angaben können nachkommen (Tags, Länge), der Titel bleibt derselbe
        c.track = o.track;
        if o.playing {
            if let Some(l) = c.last {
                c.heard += now.saturating_sub(l).min(max_step);
            }
            c.last = Some(now);
            c.started.get_or_insert(unix);
        } else {
            c.last = None;
        }
        if self.eligible(&c) {
            if o.playing && !c.announced {
                c.announced = true;
                out.push(Event::NowPlaying(c.track.clone()));
            }
            if !c.done && c.heard >= Self::threshold(&c) {
                c.done = true;
                out.push(Event::Scrobble(Listen {
                    track: c.track.clone(),
                    listened_at: c.started.unwrap_or(unix),
                }));
            }
        }
        self.cur = Some(c);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(secs: u32) -> Track {
        Track {
            artist: "Band".into(),
            title: "Lied".into(),
            album: String::new(),
            duration_secs: secs,
        }
    }

    fn obs(key: &str, t: Track, playing: bool) -> Option<Observation> {
        Some(Observation {
            key: key.into(),
            track: t,
            stream: false,
            playing,
        })
    }

    /// Simulierte Uhr: `secs` Sekunden in Schritten von 1 s.
    fn run(tr: &mut Tracker, t0: &mut u64, secs: u64, o: &Option<Observation>) -> Vec<Event> {
        let mut out = Vec::new();
        for _ in 0..secs {
            *t0 += 1;
            out.extend(tr.observe(Duration::from_secs(*t0), 1_000_000 + *t0 as i64, o.clone()));
        }
        out
    }

    fn scrobbles(ev: &[Event]) -> usize {
        ev.iter()
            .filter(|e| matches!(e, Event::Scrobble(_)))
            .count()
    }

    #[test]
    fn half_and_four_minutes_and_minimum() {
        // 3 min: nach 90 s
        let mut tr = Tracker::default();
        let mut t = 0;
        let o = obs("1", track(180), true);
        let ev = run(&mut tr, &mut t, 1, &o);
        assert_eq!(ev, [Event::NowPlaying(track(180))]);
        assert_eq!(scrobbles(&run(&mut tr, &mut t, 88, &o)), 0);
        let ev = run(&mut tr, &mut t, 2, &o);
        assert_eq!(
            ev,
            [Event::Scrobble(Listen {
                track: track(180),
                listened_at: 1_000_001
            })]
        );
        assert_eq!(scrobbles(&run(&mut tr, &mut t, 200, &o)), 0, "nur einmal");
        // 20 min: nach 4 min
        let mut tr = Tracker::default();
        let o = obs("2", track(1200), true);
        assert_eq!(scrobbles(&run(&mut tr, &mut t, 240, &o)), 0);
        assert_eq!(scrobbles(&run(&mut tr, &mut t, 1, &o)), 1);
        // 29 s: zu kurz, auch kein „spielt gerade“
        let mut tr = Tracker::default();
        let o = obs("3", track(29), true);
        assert!(run(&mut tr, &mut t, 60, &o).is_empty());
        // ohne Interpret: nichts
        let mut tr = Tracker::default();
        let mut nt = track(100);
        nt.artist.clear();
        assert!(run(&mut tr, &mut t, 100, &obs("4", nt, true)).is_empty());
        // gleicher Titel neu gestartet (neue Kennung): wieder meldbar
        let mut tr = Tracker::default();
        assert_eq!(
            scrobbles(&run(&mut tr, &mut t, 40, &obs("5", track(60), true))),
            1
        );
        assert_eq!(
            scrobbles(&run(&mut tr, &mut t, 40, &obs("6", track(60), true))),
            1
        );
    }

    #[test]
    fn pause_and_seek_do_not_count() {
        let mut tr = Tracker::default();
        let mut t = 0;
        let play = obs("1", track(100), true);
        let pause = obs("1", track(100), false);
        run(&mut tr, &mut t, 20, &play);
        // lange Pause
        assert!(run(&mut tr, &mut t, 500, &pause).is_empty());
        assert_eq!(tr.heard(), Duration::from_secs(19));
        // Spulen ändert nur die Position: Hörzeit läuft normal weiter
        assert_eq!(scrobbles(&run(&mut tr, &mut t, 30, &play)), 0);
        assert_eq!(scrobbles(&run(&mut tr, &mut t, 2, &play)), 1);
        // Sprung der Uhr (Ruhezustand): höchstens max_step
        let mut tr = Tracker::default();
        tr.observe(Duration::from_secs(0), 0, play.clone());
        tr.observe(Duration::from_secs(3600), 0, play.clone());
        assert_eq!(tr.heard(), Duration::from_secs(10));
        // nichts läuft: danach zählt die Lücke nicht
        tr.observe(Duration::from_secs(3601), 0, None);
        tr.observe(Duration::from_secs(3700), 0, play.clone());
        assert_eq!(tr.heard(), Duration::from_secs(10));
    }

    #[test]
    fn radio_per_icy_title() {
        let radio = |title: &str, playing| {
            Some(Observation {
                key: format!("7\n{title}"),
                track: Track {
                    artist: "Band".into(),
                    title: title.into(),
                    album: "Sender".into(),
                    duration_secs: 0,
                },
                stream: true,
                playing,
            })
        };
        let mut t = 0;
        // aus (Vorgabe): nichts
        let mut tr = Tracker::default();
        assert!(run(&mut tr, &mut t, 60, &radio("A", true)).is_empty());
        let mut tr = Tracker {
            radio: true,
            ..Tracker::default()
        };
        let ev = run(&mut tr, &mut t, 29, &radio("A", true));
        assert_eq!(ev.len(), 1, "nur „spielt gerade“");
        assert_eq!(scrobbles(&run(&mut tr, &mut t, 2, &radio("A", true))), 1);
        // neuer ICY-Titel nach 10 s gewechselt: nicht gemeldet, der nächste schon
        assert_eq!(scrobbles(&run(&mut tr, &mut t, 10, &radio("B", true))), 0);
        assert_eq!(scrobbles(&run(&mut tr, &mut t, 40, &radio("C", true))), 1);
    }
}
