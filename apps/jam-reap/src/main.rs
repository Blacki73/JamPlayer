//! `jam-reap BEFEHL [ARGUMENTE …]` (BUG-021): führt den Befehl als *Unter-Reaper*
//! (`PR_SET_CHILD_SUBREAPER`) aus. Prozesse, die unterwegs verwaisen – Xvfb nach `xvfb-run`,
//! dbus-daemon nach `dbus-run-session`, die Hilfsprogramme von weston –, hängen dann an
//! `jam-reap` statt an PID 1 und werden hier eingesammelt. Im Container räumt PID 1 nicht ab;
//! ohne diesen Umweg blieben nach jedem CI-Lauf Zombies stehen.
//!
//! Ablauf: Befehl starten, alle Kinder ernten, bis der Befehl endet; dann noch lebende Kinder
//! mit SIGTERM beenden, nach [`GRACE`] mit SIGKILL, und warten, bis keines mehr übrig ist.
//! Rückgabe: Exit-Code des Befehls (bei Signal 128 + Nummer). Nur Werkzeug für `make`, wird
//! nicht ausgeliefert.

#![forbid(unsafe_code)]

use std::process::{Command, ExitCode};
use std::time::{Duration, Instant};

use rustix::process::{self, Pid, Signal, WaitOptions, WaitStatus};

/// Zeit für Nachzügler zwischen SIGTERM und SIGKILL.
const GRACE: Duration = Duration::from_secs(5);

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let Some(prog) = args.next() else {
        eprintln!("Aufruf: jam-reap BEFEHL [ARGUMENTE …]");
        return ExitCode::from(2);
    };
    if let Err(e) = process::set_child_subreaper(Some(process::getpid())) {
        // ohne Reaper-Rolle trotzdem ausführen (dann wie bisher)
        eprintln!("jam-reap: PR_SET_CHILD_SUBREAPER nicht möglich ({e})");
    }
    let child = match Command::new(&prog).args(args).spawn() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("jam-reap: {} nicht startbar: {e}", prog.to_string_lossy());
            return ExitCode::from(127);
        }
    };
    let main = Pid::from_child(&child);
    let code = reap_until(main);
    finish();
    ExitCode::from(code)
}

/// Kinder ernten, bis `main` endet; dessen Exit-Code.
fn reap_until(main: Pid) -> u8 {
    loop {
        match process::wait(WaitOptions::empty()) {
            Ok(Some((pid, st))) if pid == main => return code(st),
            Ok(_) => {}
            Err(rustix::io::Errno::INTR) => {}
            // keine Kinder mehr (sollte vor `main` nicht vorkommen)
            Err(_) => return 1,
        }
    }
}

fn code(st: WaitStatus) -> u8 {
    if let Some(c) = st.exit_status() {
        return c as u8;
    }
    st.terminating_signal()
        .map_or(1, |s| 128u8.wrapping_add(s as u8))
}

/// Übrige Kinder beenden und ernten.
fn finish() {
    signal_children(Signal::TERM);
    let t = Instant::now();
    let mut killed = false;
    loop {
        match process::wait(WaitOptions::NOHANG) {
            Ok(Some(_)) => continue,
            Ok(None) => {}
            Err(rustix::io::Errno::INTR) => continue,
            // ECHILD: alles geerntet
            Err(_) => return,
        }
        if !killed && t.elapsed() > GRACE {
            signal_children(Signal::KILL);
            killed = true;
        }
        if killed {
            // auch Waisen, die erst jetzt zu uns umgehängt wurden
            signal_children(Signal::KILL);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Signal an alle direkten Kinder (aus `/proc/*/stat`).
fn signal_children(sig: Signal) {
    for pid in children() {
        let _ = process::kill_process(pid, sig);
    }
}

/// Direkte Kinder dieses Prozesses.
fn children() -> Vec<Pid> {
    let me = process::getpid().as_raw_pid();
    let Ok(dir) = std::fs::read_dir("/proc") else {
        return Vec::new();
    };
    dir.filter_map(|e| {
        let name = e.ok()?.file_name();
        let pid: i32 = name.to_str()?.parse().ok()?;
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        (parent_of(&stat)? == me).then_some(())?;
        Pid::from_raw(pid)
    })
    .collect()
}

/// Elternprozess aus einer Zeile von `/proc/PID/stat` (Feld 4; der Name in Feld 2 kann
/// Leerzeichen und Klammern enthalten, daher ab der letzten „)“).
fn parent_of(stat: &str) -> Option<i32> {
    let rest = &stat[stat.rfind(')')? + 1..];
    rest.split_whitespace().nth(1)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parent_from_stat() {
        assert_eq!(parent_of("42 (Xvfb) S 7 42 42 0"), Some(7));
        assert_eq!(parent_of("43 (a) b) (c) Z 1 0"), Some(1));
        assert_eq!(parent_of("kaputt"), None);
    }
}
