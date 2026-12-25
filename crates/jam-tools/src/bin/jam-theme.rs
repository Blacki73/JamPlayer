//! J2: `jam-theme` – Baukette der mitgelieferten Skins.
//!
//! - `jam-theme build <ordner> <ziel.jamps|zielordner>`: `theme.xml` im Ordner → `.jamps`
//!   (Zielordner: Dateiname aus `theme.xml`).
//! - `jam-theme preview <skin> <formular> <bild.png> [breite höhe]`: Formular in
//!   Anfangsgröße (bzw. der angegebenen) als PNG, zur Sichtprüfung; `--scale=<Prozent>`
//!   zeichnet skaliert (D3, `ui-scaling.md` §3).
#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn usage() -> ExitCode {
    eprintln!(
        "Aufruf:\n  jam-theme build <ordner> <ziel.jamps|zielordner>\n  \
         jam-theme preview <skin> <formular> <bild.png> [breite höhe] [--scale=<Prozent>]"
    );
    ExitCode::from(2)
}

fn preview(
    skin: &Path,
    form: &str,
    out: &Path,
    size: Option<(u32, u32)>,
    pct: u16,
) -> Result<(), String> {
    let data = std::fs::read(skin).map_err(|e| format!("{}: {e}", skin.display()))?;
    let loaded = jam_skin_format::read_skin(&data).map_err(|e| e.to_string())?;
    let mut f =
        jam_skin_engine::Form::load(&loaded.skin, form).map_err(|e| format!("{form}: {e:?}"))?;
    let size = size.unwrap_or_else(|| f.initial_size());
    f.layout(size);
    let mut s = jam_render::Surface::new_scaled(size.0, size.1, pct).ok_or("Größe 0")?;
    f.render(&mut s);
    for w in f.warnings() {
        eprintln!("Warnung: {w}");
    }
    let png = s.to_png().map_err(|e| e.0)?;
    std::fs::write(out, png).map_err(|e| format!("{}: {e}", out.display()))
}

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut pct = 100u16;
    if let Some(k) = args.iter().position(|a| a.starts_with("--scale=")) {
        match args[k]["--scale=".len()..].parse() {
            Ok(p) => pct = p,
            Err(_) => return usage(),
        }
        args.remove(k);
    }
    let result = match args.first().map(String::as_str) {
        Some("build") if args.len() == 3 => {
            let dir = PathBuf::from(&args[1]);
            let target = PathBuf::from(&args[2]);
            let out = if target.extension().is_some_and(|e| e == "jamps") {
                Ok(target)
            } else {
                jam_tools::theme::build(&dir).map(|b| target.join(b.file))
            };
            out.and_then(|out| {
                jam_tools::theme::build_to(&dir, &out).map(|b| {
                    println!(
                        "jam-theme: {} → {} ({} Ressourcen)",
                        dir.display(),
                        out.display(),
                        b.skin.resources.len()
                    )
                })
            })
        }
        Some("preview") if args.len() == 4 || args.len() == 6 => {
            let size = if args.len() == 6 {
                match (args[4].parse(), args[5].parse()) {
                    (Ok(w), Ok(h)) => Some((w, h)),
                    _ => return usage(),
                }
            } else {
                None
            };
            preview(
                Path::new(&args[1]),
                &args[2],
                Path::new(&args[3]),
                size,
                pct,
            )
        }
        _ => return usage(),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("jam-theme: {e}");
            ExitCode::FAILURE
        }
    }
}
