//! Skin-Objektmodell, Datenprovider, Binding-Ausdrücke, Skript-Interpreter
//!
//! Status: Gerüst (Phase 0). Siehe docs/PLAN.md.
#![forbid(unsafe_code)]

/// Name dieses Crates, für Diagnosezwecke.
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

#[cfg(test)]
mod tests {
    #[test]
    fn crate_name_is_set() {
        assert_eq!(super::CRATE_NAME, "jam-skin-engine");
    }
}
