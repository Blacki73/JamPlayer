//! JamPlayer Skin-/Theme-Editor. 0.8-Z1: Inspektor – Skin öffnen (ACS5/ACS4/ACS3),
//! Strukturbaum mit Filter, Eigenschaften mit Vorgaben aus `docs/spec/skin-editor-properties.md`,
//! Ressourcen mit Rückverweisen, Vorschau mit der Engine. Z2: Bearbeiten (Editoren je Typ,
//! Struktur), Rückgängig/Wiederholen, Speichern als ACS5.
//!
//! Aufruf: `jam-skin-editor [DATEI]`, `--help`, `--version`.
#![forbid(unsafe_code)]

mod app;
mod arrange;
mod catalog;
mod clip;
mod defaults;
mod edit;
mod editors;
mod i18n;
mod inspect;
mod model;
mod res;
mod script;
mod template;
#[cfg(test)]
mod testskin;
mod tex;
mod ui;
// Byte-Builder für synthetische ACS3/ACS4-Dateien aus den Tests von jam-skin-format
#[cfg(test)]
#[path = "../../../crates/jam-skin-format/tests/common/mod.rs"]
mod skin_bytes;

use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    // eigenes Symbol und eigene Kennung (F5b, Rückfrage 375)
    jam_render::icon::set_app(jam_render::icon::App::SkinEditor);
    i18n::set_english(i18n::english_from_env());
    let mut file: Option<PathBuf> = None;
    for a in std::env::args_os().skip(1) {
        match a.to_str() {
            Some("-h" | "--help") => {
                println!("{}", i18n::tr("help"));
                return ExitCode::SUCCESS;
            }
            Some("-V" | "--version") => {
                println!("{} {}", env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            Some(s) if s.starts_with("--") => {
                eprintln!("{}", i18n::tr("help"));
                return ExitCode::from(2);
            }
            _ if file.is_none() => file = Some(PathBuf::from(a)),
            _ => {
                eprintln!("{}", i18n::tr("help"));
                return ExitCode::from(2);
            }
        }
    }
    let mut editor = app::Editor::new();
    if let Some(f) = &file {
        editor.open(f);
        if let Some(m) = &editor.message {
            eprintln!("{m}");
        }
    }
    match jam_render::window::run(editor) {
        Ok(_) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(1)
        }
    }
}
