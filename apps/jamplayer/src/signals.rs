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
//!
//! S5 (BUG-060): Im AppImage ist der Elternprozess die AppImage-Laufzeit; sie startet `AppRun`
//! (und damit per `exec` den Player) als Kind und reicht SIGTERM nicht weiter (im
//! Extrahier-Modus nachgestellt: die Laufzeit endet mit 143, das Kind läuft verwaist weiter).
//! Läuft der Player in einem AppImage (`APPIMAGE` gesetzt), beobachtet ein Faden deshalb den
//! Elternprozess: Wechselt er (die Laufzeit ist beendet, der Player wurde einem anderen
//! Prozess zugeordnet), setzt das dieselbe Marke wie ein Signal. Damit die Programmdatei nach
//! dem Aushängen des AppImage noch lesbar bleibt, liest der Faden sie beim Start einmal ganz
//! (Seiten-Cache).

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

/// S5 (BUG-060): im AppImage den Elternprozess beobachten (siehe Modulbeschreibung). Ohne
/// `APPIMAGE` geschieht nichts; einmal je Prozess.
pub fn watch_appimage_parent() {
    if std::env::var_os("APPIMAGE").is_none() {
        return;
    }
    let Some(flag) = FLAG.get().cloned() else {
        return;
    };
    static DONE: OnceLock<()> = OnceLock::new();
    DONE.get_or_init(|| {
        let start = std::os::unix::process::parent_id();
        let spawned = std::thread::Builder::new()
            .name("eltern".into())
            .spawn(move || {
                // Programmdatei in den Seiten-Cache (Fehler sind unerheblich)
                if let Ok(mut f) = std::fs::File::open("/proc/self/exe") {
                    let _ = std::io::copy(&mut f, &mut std::io::sink());
                }
                watch_parent(
                    start,
                    std::os::unix::process::parent_id,
                    &flag,
                    std::time::Duration::from_millis(200),
                );
            });
        if let Err(e) = spawned {
            eprintln!("Elternprozess nicht beobachtet: {e}");
        }
    });
}

/// Setzt `flag`, sobald `parent()` nicht mehr `start` liefert, und kehrt dann zurück; ebenso,
/// wenn `flag` schon anders gesetzt wurde. Prüft alle `every`.
fn watch_parent(
    start: u32,
    parent: impl Fn() -> u32,
    flag: &AtomicBool,
    every: std::time::Duration,
) {
    loop {
        if flag.load(Ordering::Relaxed) {
            return;
        }
        if parent() != start {
            eprintln!("Elternprozess beendet (AppImage), beende geordnet");
            flag.store(true, Ordering::Relaxed);
            return;
        }
        std::thread::sleep(every);
    }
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

    /// S5 (BUG-060): Wechselt der Elternprozess, wird das Beenden angefordert; solange er
    /// bleibt, nicht.
    #[test]
    fn parent_change_requests_exit() {
        use std::sync::atomic::AtomicU32;
        let flag = AtomicBool::new(false);
        let parent = AtomicU32::new(42);
        let calls = AtomicU32::new(0);
        watch_parent(
            42,
            || {
                // nach drei Takten „stirbt“ der Elternprozess (Zuordnung zu PID 1)
                if calls.fetch_add(1, Ordering::Relaxed) == 3 {
                    parent.store(1, Ordering::Relaxed);
                }
                parent.load(Ordering::Relaxed)
            },
            &flag,
            std::time::Duration::from_millis(1),
        );
        assert!(flag.load(Ordering::Relaxed));
        assert_eq!(calls.load(Ordering::Relaxed), 4);
        // schon angefordert: kehrt sofort zurück
        let flag = AtomicBool::new(true);
        watch_parent(
            7,
            || panic!("nicht gefragt"),
            &flag,
            std::time::Duration::ZERO,
        );
    }
}
