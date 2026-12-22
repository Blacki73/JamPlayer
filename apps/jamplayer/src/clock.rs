//! Uhr für Schlaftimer und Wecker (X3): fortlaufende Zeit und Ortszeit, für Tests simuliert.
//!
//! - **System:** fortlaufende Zeit seit dem Start (`Instant`), Ortszeit = Ortszeit beim Start
//!   plus fortlaufende Zeit (Zeitumstellungen während des Laufs verschieben die Ortszeit bis
//!   zum nächsten Start um die Differenz). Mit `JAMPLAYER_TEST_CLOCK_SPEED=N` läuft sie N-mal
//!   so schnell (Tests unter Xvfb: „nach 1 Minute“ in einer Sekunde).
//! - **Von Hand** (Komponententests): steht, bis [`Clock::advance`] sie weiterstellt.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use chrono::NaiveDateTime;

/// Umgebungsvariable für eine schnellere Uhr (Tests).
pub const SPEED_ENV: &str = "JAMPLAYER_TEST_CLOCK_SPEED";

#[derive(Debug)]
enum Mode {
    System {
        start: Instant,
        speed: f64,
    },
    /// nur in Tests
    #[cfg_attr(not(test), allow(dead_code))]
    Manual {
        now: Duration,
    },
}

#[derive(Debug)]
struct Inner {
    mode: Mode,
    /// Ortszeit beim Start
    wall0: NaiveDateTime,
}

/// Geteilte Uhr.
#[derive(Debug, Clone)]
pub struct Clock(Arc<Mutex<Inner>>);

impl Clock {
    /// Systemuhr (mit `JAMPLAYER_TEST_CLOCK_SPEED` beschleunigt).
    pub fn system() -> Clock {
        let speed = std::env::var(SPEED_ENV)
            .ok()
            .and_then(|s| s.trim().parse::<f64>().ok())
            .filter(|v| v.is_finite() && *v > 0.0)
            .unwrap_or(1.0);
        Clock(Arc::new(Mutex::new(Inner {
            mode: Mode::System {
                start: Instant::now(),
                speed,
            },
            wall0: chrono::Local::now().naive_local(),
        })))
    }

    /// Stehende Uhr mit der Ortszeit `wall0` (Tests).
    #[cfg(test)]
    pub fn manual(wall0: NaiveDateTime) -> Clock {
        Clock(Arc::new(Mutex::new(Inner {
            mode: Mode::Manual {
                now: Duration::ZERO,
            },
            wall0,
        })))
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Fortlaufende Zeit seit dem Start.
    pub fn elapsed(&self) -> Duration {
        match self.lock().mode {
            Mode::System { start, speed } => start.elapsed().mul_f64(speed),
            Mode::Manual { now } => now,
        }
    }

    /// Ortszeit.
    pub fn local(&self) -> NaiveDateTime {
        let wall0 = self.lock().wall0;
        let e = chrono::Duration::from_std(self.elapsed()).unwrap_or_default();
        wall0 + e
    }

    /// Von Hand weiterstellen (nur die Testuhr).
    #[cfg(test)]
    pub fn advance(&self, d: Duration) {
        if let Mode::Manual { now } = &mut self.lock().mode {
            *now += d;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_clock_moves_on_request() {
        let t0 = chrono::NaiveDate::from_ymd_opt(2026, 12, 22)
            .unwrap()
            .and_hms_opt(23, 59, 30)
            .unwrap();
        let c = Clock::manual(t0);
        assert_eq!(c.elapsed(), Duration::ZERO);
        c.clone().advance(Duration::from_secs(45));
        assert_eq!(c.elapsed(), Duration::from_secs(45));
        assert_eq!(c.local().to_string(), "2026-12-23 00:00:15");
        // Systemuhr läuft
        let s = Clock::system();
        let a = s.elapsed();
        std::thread::sleep(Duration::from_millis(5));
        assert!(s.elapsed() > a);
    }
}
