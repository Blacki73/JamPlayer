//! Schlaftimer und Wecker (X3, JamPlayer-Festlegung): Zeitrechnung ohne Fenster und Sitzung.
//!
//! - [`SleepTimer`]: löst nach N Minuten, zu einer Uhrzeit, am Ende des Titels oder am Ende der
//!   Playlist aus; auf Wunsch klingt die Wiedergabe vorher aus (Lautstärke linear auf 0).
//! - [`alarm_between`]/[`next_alarm`]: Weckzeiten an den gewählten Wochentagen;
//!   [`Ramp`]: Lautstärke steigt nach dem Wecken linear an.
//!
//! Zeiten sind die fortlaufende Zeit der [`crate::clock::Clock`]; Uhrzeiten deren Ortszeit.

use std::time::Duration;

use chrono::{Datelike, NaiveDateTime, Timelike};
use jam_session::settings::{AlarmSettings, SleepSettings, SleepWhen};

/// Was die Wiedergabe gerade tut (für [`SleepTimer::step`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Observe {
    /// spielt oder pausiert (nicht gestoppt)
    pub playing: bool,
    /// Lautstärke 0…1
    pub volume: f32,
    /// Restzeit des laufenden Titels, falls bekannt
    pub track_left: Option<Duration>,
}

/// Ergebnis eines Schritts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SleepStep {
    /// nichts zu tun
    Idle,
    /// Ausklingen: Lautstärke setzen
    Volume(f32),
    /// Auslösen; `restore`: Lautstärke vor dem Ausklingen (nach dem Anhalten wieder setzen)
    Fire { restore: Option<f32> },
}

/// Laufender Schlaftimer.
#[derive(Debug, Clone, PartialEq)]
pub struct SleepTimer {
    pub cfg: SleepSettings,
    /// Auslösezeit bei „nach N Minuten“/„um Uhrzeit“
    deadline: Option<Duration>,
    /// Ausklingen: Beginn, Länge, Lautstärke davor
    fading: Option<(Duration, Duration, f32)>,
    /// bei „Ende des Titels/der Playlist“: es lief schon etwas
    seen_playing: bool,
    /// ausgelöst
    pub fired: bool,
}

/// Zeit bis zur nächsten Uhrzeit `hour`:`minute` nach `local` (heute oder morgen; genau
/// jetzt = morgen).
pub fn until(local: NaiveDateTime, hour: u8, minute: u8) -> Duration {
    let Some(t) = local
        .date()
        .and_hms_opt(u32::from(hour.min(23)), u32::from(minute.min(59)), 0)
    else {
        return Duration::ZERO;
    };
    let t = if t <= local {
        t + chrono::Duration::days(1)
    } else {
        t
    };
    (t - local).to_std().unwrap_or_default()
}

impl SleepTimer {
    /// Timer zur Zeit `now` (Ortszeit `local`) starten.
    pub fn arm(cfg: SleepSettings, now: Duration, local: NaiveDateTime) -> SleepTimer {
        let deadline = match cfg.when {
            SleepWhen::After => Some(now + Duration::from_secs(u64::from(cfg.minutes) * 60)),
            SleepWhen::At => Some(now + until(local, cfg.hour, cfg.minute)),
            SleepWhen::TrackEnd | SleepWhen::PlaylistEnd => None,
        };
        SleepTimer {
            cfg,
            deadline,
            fading: None,
            seen_playing: false,
            fired: false,
        }
    }

    /// Restzeit bis zum Auslösen: bei Zeitbedingungen bis zur Auslösezeit, „Ende des Titels“
    /// dessen Restzeit; „Ende der Playlist“: `rest_of_playlist`.
    pub fn remaining(
        &self,
        now: Duration,
        track_left: Option<Duration>,
        rest_of_playlist: Option<Duration>,
    ) -> Option<Duration> {
        match self.cfg.when {
            SleepWhen::After | SleepWhen::At => self.deadline.map(|d| d.saturating_sub(now)),
            SleepWhen::TrackEnd => track_left,
            SleepWhen::PlaylistEnd => rest_of_playlist,
        }
    }

    /// Lautstärke vor dem Ausklingen, falls es schon begonnen hat.
    pub fn faded_from(&self) -> Option<f32> {
        self.fading.map(|f| f.2)
    }

    /// Die Sitzung soll nach dem laufenden Titel anhalten.
    pub fn stops_after_track(&self) -> bool {
        self.cfg.when == SleepWhen::TrackEnd && !self.fired
    }

    fn fade_len(&self) -> Option<Duration> {
        (self.cfg.fade_s > 0).then(|| Duration::from_secs(u64::from(self.cfg.fade_s)))
    }

    /// Lautstärke beim Ausklingen ab `start` über `left`.
    fn fade(&mut self, now: Duration, left: Duration, volume: f32) -> SleepStep {
        let (s, len, from) = *self.fading.get_or_insert((now, left, volume));
        let f = if len.is_zero() {
            1.0
        } else {
            (now.saturating_sub(s).as_secs_f32() / len.as_secs_f32()).clamp(0.0, 1.0)
        };
        SleepStep::Volume(from * (1.0 - f))
    }

    fn fire(&mut self) -> SleepStep {
        self.fired = true;
        SleepStep::Fire {
            restore: self.fading.take().map(|f| f.2),
        }
    }

    /// Ein Schritt zur Zeit `now`.
    pub fn step(&mut self, now: Duration, o: Observe) -> SleepStep {
        if self.fired {
            return SleepStep::Idle;
        }
        match self.cfg.when {
            SleepWhen::After | SleepWhen::At => {
                let Some(dl) = self.deadline else {
                    return SleepStep::Idle;
                };
                if now >= dl {
                    return self.fire();
                }
                match self.fade_len() {
                    Some(len) if o.playing && now + len >= dl => self.fade(now, dl - now, o.volume),
                    _ => SleepStep::Idle,
                }
            }
            SleepWhen::TrackEnd | SleepWhen::PlaylistEnd => {
                if !o.playing {
                    return if self.seen_playing {
                        self.fire()
                    } else {
                        SleepStep::Idle
                    };
                }
                self.seen_playing = true;
                // Ausklingen nur am Titelende (das Ende der Playlist ist nicht absehbar)
                match (self.cfg.when, self.fade_len(), o.track_left) {
                    (SleepWhen::TrackEnd, Some(len), Some(left)) if left <= len => {
                        self.fade(now, left, o.volume)
                    }
                    _ => SleepStep::Idle,
                }
            }
        }
    }
}

/// Weckt der Wecker an diesem Tag? (`days` 1 = Montag … 7 = Sonntag)
fn alarm_day(cfg: &AlarmSettings, t: NaiveDateTime) -> bool {
    let d = t.weekday().number_from_monday() as u8;
    cfg.days.contains(&d)
}

/// Weckzeit am Tag von `t`.
fn alarm_on(cfg: &AlarmSettings, date: chrono::NaiveDate) -> Option<NaiveDateTime> {
    date.and_hms_opt(
        u32::from(cfg.hour.min(23)),
        u32::from(cfg.minute.min(59)),
        0,
    )
}

/// Fällt eine Weckzeit in (`prev`, `now`]?
pub fn alarm_between(cfg: &AlarmSettings, prev: NaiveDateTime, now: NaiveDateTime) -> bool {
    if !cfg.enabled || now <= prev {
        return false;
    }
    let mut date = prev.date();
    while date <= now.date() {
        if let Some(t) = alarm_on(cfg, date) {
            if prev < t && t <= now && alarm_day(cfg, t) {
                return true;
            }
        }
        let Some(d) = date.succ_opt() else {
            break;
        };
        date = d;
    }
    false
}

/// Nächste Weckzeit nach `now` (innerhalb einer Woche), falls eingeschaltet.
pub fn next_alarm(cfg: &AlarmSettings, now: NaiveDateTime) -> Option<NaiveDateTime> {
    if !cfg.enabled {
        return None;
    }
    (0..=7)
        .filter_map(|k| alarm_on(cfg, now.date() + chrono::Duration::days(k)))
        .find(|t| *t > now && alarm_day(cfg, *t))
}

/// Uhrzeit als `HH:MM`.
pub fn hhmm(t: NaiveDateTime) -> String {
    format!("{:02}:{:02}", t.hour(), t.minute())
}

/// Ansteigende Lautstärke nach dem Wecken.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ramp {
    pub start: Duration,
    pub len: Duration,
    /// Ziel-Lautstärke 0…1
    pub target: f32,
}

impl Ramp {
    /// Lautstärke zur Zeit `now` und ob der Anstieg fertig ist.
    pub fn volume(&self, now: Duration) -> (f32, bool) {
        if self.len.is_zero() {
            return (self.target, true);
        }
        let f = now.saturating_sub(self.start).as_secs_f32() / self.len.as_secs_f32();
        if f >= 1.0 {
            (self.target, true)
        } else {
            (self.target * f.max(0.0), false)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jam_session::settings::SleepAction;

    fn at(d: u32, h: u32, m: u32, s: u32) -> NaiveDateTime {
        // 2026-12-21 ist ein Montag
        chrono::NaiveDate::from_ymd_opt(2026, 12, d)
            .unwrap()
            .and_hms_opt(h, m, s)
            .unwrap()
    }

    const fn secs(s: u64) -> Duration {
        Duration::from_secs(s)
    }

    fn playing(v: f32) -> Observe {
        Observe {
            playing: true,
            volume: v,
            track_left: None,
        }
    }

    #[test]
    fn after_minutes_with_fade() {
        let cfg = SleepSettings {
            minutes: 1,
            fade_s: 10,
            ..SleepSettings::default()
        };
        let mut t = SleepTimer::arm(cfg, secs(100), at(22, 22, 0, 0));
        assert_eq!(t.remaining(secs(130), None, None), Some(secs(30)));
        assert_eq!(t.step(secs(149), playing(0.8)), SleepStep::Idle);
        // 10 s vor dem Ende beginnt das Ausklingen bei 0,8
        assert_eq!(t.step(secs(150), playing(0.8)), SleepStep::Volume(0.8));
        let SleepStep::Volume(v) = t.step(secs(155), playing(0.4)) else {
            panic!()
        };
        assert!((v - 0.4).abs() < 1e-6, "{v}");
        assert_eq!(
            t.step(secs(160), playing(0.0)),
            SleepStep::Fire { restore: Some(0.8) }
        );
        assert!(t.fired);
        assert_eq!(t.step(secs(170), playing(0.0)), SleepStep::Idle);
    }

    #[test]
    fn at_time_today_or_tomorrow_without_fade_when_stopped() {
        let cfg = SleepSettings {
            when: SleepWhen::At,
            hour: 23,
            minute: 30,
            fade_s: 30,
            action: SleepAction::Quit,
            ..SleepSettings::default()
        };
        let mut t = SleepTimer::arm(cfg.clone(), secs(0), at(22, 23, 0, 0));
        assert_eq!(t.remaining(secs(0), None, None), Some(secs(1800)));
        // gestoppt: kein Ausklingen, aber Auslösen
        let stopped = Observe {
            playing: false,
            volume: 1.0,
            track_left: None,
        };
        assert_eq!(t.step(secs(1790), stopped), SleepStep::Idle);
        assert_eq!(
            t.step(secs(1800), stopped),
            SleepStep::Fire { restore: None }
        );
        // schon vorbei: morgen
        assert_eq!(until(at(22, 23, 45, 0), 23, 30), secs(23 * 3600 + 45 * 60));
        assert_eq!(until(at(22, 23, 30, 0), 23, 30), secs(24 * 3600));
    }

    #[test]
    fn end_of_track_and_playlist() {
        let cfg = SleepSettings {
            when: SleepWhen::TrackEnd,
            fade_s: 5,
            ..SleepSettings::default()
        };
        let mut t = SleepTimer::arm(cfg, secs(0), at(22, 1, 0, 0));
        assert!(t.stops_after_track());
        let o = |playing, left| Observe {
            playing,
            volume: 1.0,
            track_left: Some(secs(left)),
        };
        // noch nichts gespielt: kein Auslösen
        assert_eq!(t.step(secs(1), o(false, 0)), SleepStep::Idle);
        assert_eq!(t.step(secs(2), o(true, 60)), SleepStep::Idle);
        assert_eq!(t.remaining(secs(2), Some(secs(60)), None), Some(secs(60)));
        assert_eq!(t.step(secs(57), o(true, 5)), SleepStep::Volume(1.0));
        assert_eq!(
            t.step(secs(63), o(false, 0)),
            SleepStep::Fire { restore: Some(1.0) }
        );
        assert!(!t.stops_after_track());
        let cfg = SleepSettings {
            when: SleepWhen::PlaylistEnd,
            fade_s: 5,
            ..SleepSettings::default()
        };
        let mut t = SleepTimer::arm(cfg, secs(0), at(22, 1, 0, 0));
        assert!(!t.stops_after_track());
        assert_eq!(
            t.step(secs(1), o(true, 2)),
            SleepStep::Idle,
            "kein Ausklingen"
        );
        assert_eq!(
            t.remaining(secs(1), Some(secs(2)), Some(secs(300))),
            Some(secs(300))
        );
        assert_eq!(
            t.step(secs(3), o(false, 0)),
            SleepStep::Fire { restore: None }
        );
    }

    #[test]
    fn alarm_days_and_next() {
        let mut cfg = AlarmSettings {
            enabled: true,
            hour: 7,
            minute: 0,
            days: vec![1, 2, 3, 4, 5],
            ..AlarmSettings::default()
        };
        // Montag 06:59:59 → 07:00:00
        assert!(alarm_between(&cfg, at(21, 6, 59, 59), at(21, 7, 0, 0)));
        assert!(!alarm_between(&cfg, at(21, 7, 0, 0), at(21, 7, 0, 1)));
        // Samstag nicht
        assert!(!alarm_between(&cfg, at(26, 6, 0, 0), at(26, 8, 0, 0)));
        // über Mitternacht (Fr 23:00 → Mo 08:00): Montag
        assert!(alarm_between(&cfg, at(25, 23, 0, 0), at(28, 8, 0, 0)));
        assert_eq!(next_alarm(&cfg, at(25, 8, 0, 0)), Some(at(28, 7, 0, 0)));
        assert_eq!(hhmm(at(28, 7, 0, 0)), "07:00");
        cfg.enabled = false;
        assert!(!alarm_between(&cfg, at(21, 6, 0, 0), at(21, 8, 0, 0)));
        assert_eq!(next_alarm(&cfg, at(21, 6, 0, 0)), None);
        cfg.enabled = true;
        cfg.days.clear();
        assert_eq!(next_alarm(&cfg, at(21, 6, 0, 0)), None);
    }

    #[test]
    fn ramp_rises_linearly() {
        let r = Ramp {
            start: secs(10),
            len: secs(20),
            target: 0.6,
        };
        assert_eq!(r.volume(secs(10)), (0.0, false));
        let (v, done) = r.volume(secs(20));
        assert!((v - 0.3).abs() < 1e-6 && !done);
        assert_eq!(r.volume(secs(30)), (0.6, true));
        let now = Ramp {
            len: Duration::ZERO,
            ..r
        };
        assert_eq!(now.volume(secs(10)), (0.6, true));
    }
}
