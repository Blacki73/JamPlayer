//! Werkzeuge. J2: [`theme`] – Baukette der mitgelieferten Skins (`themes/<name>/` → `.jamps`),
//! Programm `jam-theme`. Konverter, CD-Grabber, Scheduler/Wecker, Tag-Editor-Logik: siehe
//! docs/PLAN.md.
#![forbid(unsafe_code)]

pub mod diag;
pub mod theme;

/// Name dieses Crates, für Diagnosezwecke.
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

#[cfg(test)]
mod tests {
    #[test]
    fn crate_name_is_set() {
        assert_eq!(super::CRATE_NAME, "jam-tools");
    }
}
