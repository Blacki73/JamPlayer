//! `skin-render <skin> <Formular> [--size BxH] -o out.png [--dump-rects]`
//!
//! Rendert ein Formular eines Skins ohne Fenster als PNG (`docs/spec/skin-layout.md`, Phase 5
//! Schritte 1–2): Ruhezustand, Einzelbild 0, ohne Text und dynamische Inhalte. Ohne `--size` gilt
//! die Anfangsgröße (`skin-layout.md` §7.3: `InitialSize` aus dem Schema, begrenzt auf Mindest-
//! und Höchstgröße; ohne `InitialSize` die Mindestgröße). Ältere Skins (ACS3 B, ACS4) werden vorher nach
//! `skin-migration.md` umgewandelt; Stufe 1 wird abgelehnt.
//!
//! `--dump-rects` gibt die berechneten Rechtecke aller Objekte aus (Einrückung = Tiefe). Objekte
//! eines in einen sichtbaren Dock-Bereich eingebetteten Formulars (§7.12) stehen eingerückt unter
//! dem Dock-Bereich, mit absoluten Koordinaten im Fenster; bei `ContentExtends` (§7.12) die
//! tatsächlichen, nicht auf das Dock beschnittenen Rechtecke.
//!
//! Exit-Code: 0 = in Ordnung, 1 = Fehler, 2 = Aufruffehler, 3 = Stufe 1 nicht unterstützt.

use std::process::ExitCode;

use jam_render::Surface;
use jam_skin_engine::{Form, NodeKind};
use jam_skin_format::migrate::{migrate_skin, STAGE1_MESSAGE};
use jam_skin_format::{compatibility_mode_of, read_skin};

const USAGE: &str = "Aufruf: skin-render <skin> <Formular> [--size BxH] -o out.png [--dump-rects]";

fn usage() -> ExitCode {
    eprintln!("{USAGE}");
    ExitCode::from(2)
}

fn parse_size(s: &str) -> Option<(u32, u32)> {
    let (w, h) = s.split_once(['x', 'X', '×'])?;
    let (w, h) = (w.trim().parse().ok()?, h.trim().parse().ok()?);
    (w > 0 && h > 0).then_some((w, h))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut pos = Vec::new();
    let mut size = None;
    let mut out = None;
    let mut dump = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--size" => match it.next().and_then(|v| parse_size(v)) {
                Some(s) => size = Some(s),
                None => return usage(),
            },
            "-o" => match it.next() {
                Some(p) => out = Some(p.clone()),
                None => return usage(),
            },
            "--dump-rects" => dump = true,
            "-h" | "--help" => {
                println!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            p => pos.push(p.to_owned()),
        }
    }
    let ([skin_path, form_name], Some(out)) = (pos.as_slice(), out) else {
        return usage();
    };
    let data = match std::fs::read(skin_path) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{skin_path}: {e}");
            return ExitCode::from(1);
        }
    };
    let loaded = match read_skin(&data) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("{skin_path}: {e}");
            return ExitCode::from(1);
        }
    };
    if compatibility_mode_of(loaded.skin.format) == Some(1) {
        eprintln!("{skin_path}: {STAGE1_MESSAGE}");
        return ExitCode::from(3);
    }
    let skin = match migrate_skin(&loaded.skin) {
        Ok(m) => m.skin,
        Err(e) => {
            eprintln!("{skin_path}: Umwandlung: {e}");
            return ExitCode::from(1);
        }
    };
    let mut form = match Form::load(&skin, form_name) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("{skin_path}: {e}");
            return ExitCode::from(1);
        }
    };
    for w in form.warnings() {
        eprintln!("Warnung: {w}");
    }
    let size = size.unwrap_or_else(|| form.initial_size());
    form.layout(size);
    let Some(mut surface) = Surface::new(size.0, size.1) else {
        eprintln!("Größe {}×{} zu groß", size.0, size.1);
        return ExitCode::from(1);
    };
    form.render(&mut surface);
    if dump {
        dump_rects(&form, 0);
    }
    let png = match surface.to_png() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };
    if let Err(e) = std::fs::write(&out, png) {
        eprintln!("{out}: {e}");
        return ExitCode::from(1);
    }
    println!("{} {}×{} → {out}", form.name(), size.0, size.1);
    ExitCode::SUCCESS
}

/// Gibt die Rechtecke aller Objekte aus (Einrückung = Tiefe). Objekte eines in einen
/// Dock-Bereich eingebetteten Formulars (§7.12) folgen eingerückt unter dem Dock-Bereich, mit
/// absoluten Koordinaten im Fenster.
fn dump_rects(form: &Form, indent: usize) {
    for (i, n) in form.nodes().iter().enumerate() {
        let kind = match n.kind {
            NodeKind::Background => "item",
            NodeKind::Control => "control",
        };
        println!(
            "{}{kind} {} „{}“ ({},{},{},{}){}",
            "  ".repeat(indent + n.depth),
            if n.class.is_empty() { "-" } else { &n.class },
            n.name.as_deref().unwrap_or(""),
            n.rect.x,
            n.rect.y,
            n.rect.w,
            n.rect.h,
            if n.visible { "" } else { " unsichtbar" }
        );
        // eingebettetes Formular: seine Wurzel `layout` eine Ebene unter dem Dock-Bereich
        if let Some(f) = form.docked_form(i).filter(|_| n.visible) {
            dump_rects(f, indent + n.depth + 1);
        }
    }
}
