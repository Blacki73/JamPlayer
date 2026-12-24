//! H2: Panik-Abschottung. Eine Panik in einem Decoder, Parser, Netz-, Bibliotheks- oder
//! Skript-Aufruf darf das Programm nicht beenden: [`guard`] fängt sie ab und liefert sie als
//! Fehlertext; der Aufrufer überspringt dann den Titel bzw. meldet den Fehler.
//!
//! Voraussetzung ist `panic = "unwind"` (Vorgabe von Cargo; im Workspace nicht geändert).
//! Der Panik-Hook gibt die Meldung wie gewohnt auf stderr aus.

use std::panic::{catch_unwind, AssertUnwindSafe};

/// Text einer Panik-Nutzlast (`&str` oder `String`, sonst ein fester Text).
pub fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_owned()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "unbekannte Panik".to_owned()
    }
}

/// Führt `f` aus; eine Panik wird zu `Err("<what>: interner Fehler (<Meldung>)")`.
///
/// Nach einer Panik können die von `f` veränderten Daten halb fertig sein: der Aufrufer
/// verwirft sie (Titel überspringen, Ergebnis verwerfen). Daher `AssertUnwindSafe`.
pub fn guard<T>(what: &str, f: impl FnOnce() -> T) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(f))
        .map_err(|p| format!("{what}: interner Fehler ({})", panic_message(p.as_ref())))
}

/// Wie [`guard`], für Aufrufe, die selbst `Result` liefern: Panik und Fehler werden zu einem
/// Fehler, der Fehlertyp über `From<String>`.
pub fn guard_result<T, E: From<String>>(
    what: &str,
    f: impl FnOnce() -> Result<T, E>,
) -> Result<T, E> {
    guard(what, f).unwrap_or_else(|m| Err(E::from(m)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panics_become_errors() {
        assert_eq!(guard("x", || 3), Ok(3));
        let e = guard("Decoder", || -> u8 { panic!("kaputt {}", 7) }).unwrap_err();
        assert_eq!(e, "Decoder: interner Fehler (kaputt 7)");
        let e = guard("Index", || {
            let v: Vec<u8> = Vec::new();
            v[usize::MAX / 2]
        })
        .unwrap_err();
        assert!(
            e.starts_with("Index: interner Fehler (index out of bounds"),
            "{e}"
        );
        let r: Result<u8, String> = guard_result("y", || Err("normal".to_owned()));
        assert_eq!(r, Err("normal".to_owned()));
        let r: Result<u8, String> = guard_result("y", || panic!("p"));
        assert_eq!(r, Err("y: interner Fehler (p)".to_owned()));
    }
}
