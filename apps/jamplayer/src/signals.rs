//! R3 (BUG-057): geordnetes Beenden bei SIGTERM, SIGINT und SIGHUP.
//!
//! Das erste Signal setzt nur eine Marke ([`requested`]); die Skin-Oberfläche, die
//! Terminal-Oberfläche und die Zeilen-Wiedergabe fragen sie im Takt ab und beenden sich wie
//! beim Schließen über das Fenster bzw. `q` (Sitzung speichern, Datenbank abschließen, WAL
//! übertragen). Ein zweites Signal beendet sofort (Exit-Code [`EXIT_SECOND`]).
//!
//! Die Signalbehandlung selbst kapselt `signal-hook` (MIT/Apache-2.0, schon über crossterm im
//! Baum; PLAN §3): `flag::register_conditional_shutdown` vor `flag::register`, damit das erste
//! Signal nur die Marke setzt und erst das zweite beendet. Unser Code bleibt ohne `unsafe`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};

/// Exit-Code beim zweiten Signal (sofortiges Ende ohne Speichern).
pub const EXIT_SECOND: i32 = 130;

/// Abgefangene Signale.
pub const SIGNALS: [i32; 3] = [SIGTERM, SIGINT, SIGHUP];

static FLAG: OnceLock<Arc<AtomicBool>> = OnceLock::new();

/// Signale abfangen (einmal je Prozess; weitere Aufrufe ändern nichts). Fehler beim
/// Einrichten werden auf stderr gemeldet, das Programm läuft dann mit der Standardwirkung.
pub fn install() {
    let flag = FLAG.get_or_init(|| Arc::new(AtomicBool::new(false)));
    static DONE: OnceLock<()> = OnceLock::new();
    DONE.get_or_init(|| {
        for sig in SIGNALS {
            let r =
                signal_hook::flag::register_conditional_shutdown(sig, EXIT_SECOND, flag.clone())
                    .and_then(|_| signal_hook::flag::register(sig, flag.clone()));
            if let Err(e) = r {
                eprintln!("Signal {sig} nicht abgefangen: {e}");
            }
        }
    });
}

/// Wurde ein Beenden per Signal angefordert?
pub fn requested() -> bool {
    FLAG.get().is_some_and(|f| f.load(Ordering::Relaxed))
}

/// Sind die Signale eingerichtet (dann braucht die Oberfläche einen Takt)?
pub fn installed() -> bool {
    FLAG.get().is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Vor dem Einrichten ist nichts angefordert; die Signalliste enthält die drei.
    #[test]
    fn signal_list() {
        assert_eq!(SIGNALS, [15, 2, 1]);
        if !installed() {
            assert!(!requested());
        }
    }
}
