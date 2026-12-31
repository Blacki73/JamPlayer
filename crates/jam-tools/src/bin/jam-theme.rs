//! J2: `jam-theme` – Baukette der mitgelieferten Skins.
//!
//! - `jam-theme build <ordner> <ziel.jamps|zielordner>`: `theme.xml` im Ordner → `.jamps`
//!   (Zielordner: Dateiname aus `theme.xml`).
//! - `jam-theme preview <skin> <formular> <bild.png> [breite höhe]`: Formular in
//!   Anfangsgröße (bzw. der angegebenen) als PNG, zur Sichtprüfung; `--scale=<Prozent>`
//!   zeichnet skaliert (D3, `ui-scaling.md` §3).
//! - N13 (Diagnose): `jam-theme layout <skin> <formular> [breite höhe]` – eine Zeile je
//!   Element (Pfad, Klasse, Rechteck, Sichtbarkeit mit Grund, Mindestgröße, Anordnung);
//!   `jam-theme res <skin> <ID> [breite höhe]` – Kette einer Verzeichnis-ID bis zum Bild,
//!   Bilddaten und Zeichenregel. Siehe [`jam_tools::diag`].
#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use std::process::ExitCode;

const HELP: &str = "\
Aufruf:
  jam-theme build <ordner> <ziel.jamps|zielordner>
  jam-theme preview <skin> <formular> <bild.png> [breite höhe] [--scale=<Prozent>] [--hide Name …]
  jam-theme layout <skin> <formular> [breite höhe] [--scale=<Prozent>] [--playing]
                   [--counter Name=Wert …]
  jam-theme res <skin> <ID> [breite höhe]

build    theme.xml im Ordner → .jamps
preview  Formular als PNG (Anfangsgröße bzw. angegebene Größe); --hide Name verbirgt ein
         Element (mehrfach möglich), etwa um ein deckendes Panel zu finden
layout   Diagnose: eine Zeile je Layout-Element und Steuerelement in Baumreihenfolge:
         Pfad | Klasse | x,y,B,H | sichtbar (ja / nein mit Grund: Bindung, AutoHide,
         Eltern, Eigenschaft, gesetzt, Seite, Bildlauf) | Mindestgröße B,H |
         Alignment AlignmentLevel (Steuerelemente: PlaceInfo; AllowResizeBy=False wie
         angegeben, „fest“ wie wirksam) | Visibility-Bindungen.
         Zustand wie beim Start: Ruhewerte (gestoppt, ohne Titel), Formularskript und
         Zähler gelaufen, Timer bis 2000 ms. Eingebettete Formulare folgen ihrem
         Dock-Bereich (Pfad …/[Formular]/…). --scale ergänzt Gerätepixel. Danach
         übrige Bindungen mit dem Wert der Quelle und je Provider Klasse, Eingänge und
         Result. --playing: eigener Testtitel spielt (1:00 von 4:00) statt Ruhezustand.
         --counter Name=Wert: Zähler des Skins vor dem Layout stellen (wie gespeichert,
         z. B. ThemeSettingLayout=1); per Skript abgedockte Formulare folgen am Ende
         in der Größe ihres eigenen Fensters (Zeile „# Fenster …“).
res      Diagnose: Verweise auf die Verzeichnis-ID, Kette link → … → Bild, Attribute
         (AllowColoration, Scalable, ColorMode, ColorID, HitTestMode), Bildsatz und
         dpi-Varianten, je Bild Format, Größe, Einzelbilder, Ausrichtung, Streckmodus,
         Ränder A/D, Tile Areas, Flags, fram/ifam (Kopf A, B); je Einzelbild gleiche
         Zeilen/Spalten, die Zeichenregel für die Zielgröße (Vorgabe: doppelte Größe des
         Einzelbilds) und die Werte aus fram bzw. ifam (X, Y als Code oder Farbe).
";

fn usage() -> ExitCode {
    eprint!("{HELP}");
    ExitCode::from(2)
}

/// Liest und wandelt um wie der Player (`migrate_skin`: ACS3/ACS4 → Stand ACS5).
fn load_skin(skin: &Path) -> Result<jam_skin_format::Skin, String> {
    let data = std::fs::read(skin).map_err(|e| format!("{}: {e}", skin.display()))?;
    let loaded = jam_skin_format::read_skin(&data).map_err(|e| e.to_string())?;
    let m = jam_skin_format::migrate::migrate_skin(&loaded.skin).map_err(|e| e.to_string())?;
    for w in &m.warnings {
        eprintln!("Umwandlung: {w}");
    }
    Ok(m.skin)
}

fn preview(
    skin: &Path,
    form: &str,
    out: &Path,
    size: Option<(u32, u32)>,
    pct: u16,
    hide: &[String],
) -> Result<(), String> {
    let data = std::fs::read(skin).map_err(|e| format!("{}: {e}", skin.display()))?;
    let loaded = jam_skin_format::read_skin(&data).map_err(|e| e.to_string())?;
    let mut f =
        jam_skin_engine::Form::load(&loaded.skin, form).map_err(|e| format!("{form}: {e:?}"))?;
    let size = size.unwrap_or_else(|| f.initial_size());
    f.layout(size);
    // BUG-141: einzelne Elemente verbergen (Ursache eingrenzen, z. B. ein deckendes Panel)
    for n in hide {
        if !f.hide_element(n) {
            eprintln!("Warnung: Element „{n}“ nicht gefunden");
        }
    }
    if !hide.is_empty() {
        f.layout(size);
    }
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
    if args.iter().any(|a| a == "--help" || a == "-h") {
        print!("{HELP}");
        return ExitCode::SUCCESS;
    }
    // BUG-141: `--hide Name` (mehrfach) – Element in `preview` verbergen
    let mut hide: Vec<String> = Vec::new();
    while let Some(k) = args.iter().position(|a| a == "--hide") {
        if k + 1 >= args.len() {
            return usage();
        }
        hide.push(args.remove(k + 1));
        args.remove(k);
    }
    let playing = args.iter().any(|a| a == "--playing");
    args.retain(|a| a != "--playing");
    // BUG-137: `--counter Name=Wert` (mehrfach) – Zählerstellung vor dem Layout
    let mut counters: Vec<(String, i64)> = Vec::new();
    let mut k = 0;
    while k < args.len() {
        let spec = if args[k] == "--counter" && k + 1 < args.len() {
            let v = args.remove(k + 1);
            args.remove(k);
            Some(v)
        } else if let Some(v) = args[k].strip_prefix("--counter=") {
            let v = v.to_owned();
            args.remove(k);
            Some(v)
        } else {
            k += 1;
            None
        };
        if let Some(spec) = spec {
            match spec
                .split_once('=')
                .map(|(n, v)| (n.trim(), v.trim().parse::<i64>()))
            {
                Some((n, Ok(v))) if !n.is_empty() => counters.push((n.to_owned(), v)),
                _ => return usage(),
            }
        }
    }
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
                &hide,
            )
        }
        Some(cmd @ ("layout" | "res")) if args.len() == 3 || args.len() == 5 => {
            let size = if args.len() == 5 {
                match (args[3].parse::<u32>(), args[4].parse::<u32>()) {
                    (Ok(w), Ok(h)) => Some((w, h)),
                    _ => return usage(),
                }
            } else {
                None
            };
            load_skin(Path::new(&args[1])).and_then(|skin| {
                let text = if cmd == "layout" {
                    jam_tools::diag::layout_report_counters(
                        &skin, &args[2], size, pct, playing, &counters,
                    )
                } else {
                    let dst = size.map(|(w, h)| (w as i32, h as i32));
                    jam_tools::diag::res_report(&skin, &args[2], dst)
                }?;
                print!("{text}");
                Ok(())
            })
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
