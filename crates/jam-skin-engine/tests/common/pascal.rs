//! Pascal-Quelltext → FSXMLBIN-Knotenbaum für Tests. Seit Z5 über den Parser des Formats
//! (`jam_skin_format::script::source`, Spec `skin-script.md` §4); damit laufen alle Testskripte
//! der Engine auch durch den Parser, den der Skin-Editor beim Speichern nutzt.

#![allow(dead_code)]

use jam_skin_format::script::source;
use jam_skin_format::script::{write_fsxml, Node};

/// Übersetzt Quelltext in den Knotenbaum (Wurzel `program`).
pub fn compile(src: &str) -> Node {
    source::compile(src).unwrap_or_else(|e| panic!("Quelltext {e}\n{src}"))
}

/// Übersetzt Quelltext in eine FSXMLBIN-Datei.
pub fn fsxml(src: &str) -> Vec<u8> {
    write_fsxml(&compile(src)).expect("FSXMLBIN schreiben")
}
