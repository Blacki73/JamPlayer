//! `skin-dump <datei> [--verify]`: zeigt Format, Info, Ressourcen und Warnungen einer Skin-Datei.
//!
//! Mit `--verify` wird zusätzlich jede Ressource nach ihrem Format geparst (Bild, XML, Skript,
//! BMP, Bildsatz) und eine Zusammenfassung je Art ausgegeben. Exit-Code 0 = alles in Ordnung,
//! 1 = Lesefehler oder fehlerhafte Ressourcen, 2 = Aufruffehler.

use std::collections::BTreeMap;
use std::process::ExitCode;

use jam_skin_format::image::{decode_bmp, read_image};
use jam_skin_format::script::read_program;
use jam_skin_format::xml::{read_any, ImageSet};
use jam_skin_format::{read_skin, DataFormat, Resource, ResourceKind, Skin};

fn usage() -> ExitCode {
    eprintln!("Aufruf: skin-dump <datei> [--verify]");
    ExitCode::from(2)
}

/// Prüft eine Ressource; `None` = Format nicht prüfbar (z. B. Schrift, Sprachdatei).
fn verify(skin: &Skin, r: &Resource) -> Option<(&'static str, Result<(), String>)> {
    let fmt = r.data_format();
    let res = match fmt {
        DataFormat::Aclimg32 | DataFormat::Aseimg32 | DataFormat::MySknImg => (
            "Bild",
            read_image(&r.data).map(|_| ()).map_err(|e| e.to_string()),
        ),
        DataFormat::Bmp => (
            "BMP",
            decode_bmp(&r.data).map(|_| ()).map_err(|e| e.to_string()),
        ),
        DataFormat::Sxml | DataFormat::Bxml | DataFormat::TextXml => {
            let res = read_any(&r.data)
                .map_err(|e| e.to_string())
                .and_then(|(_, el)| {
                    if el.name == "imageSet" || r.kind == ResourceKind::ImageSet {
                        let set = ImageSet::from_element(&el).map_err(|e| e.to_string())?;
                        let warnings = set.check(skin, &r.name);
                        if let Some(w) = warnings.first() {
                            return Err(w.to_string());
                        }
                    }
                    Ok(())
                });
            ("XML", res)
        }
        DataFormat::FsxmlBin => (
            "Skript",
            read_program(&r.data).map(|_| ()).map_err(|e| e.to_string()),
        ),
        DataFormat::TrueType | DataFormat::Utf16Text | DataFormat::Unknown => return None,
    };
    Some(res)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut path = None;
    let mut do_verify = false;
    for a in &args {
        match a.as_str() {
            "--verify" => do_verify = true,
            "-h" | "--help" => return usage(),
            p if path.is_none() => path = Some(p.to_owned()),
            _ => return usage(),
        }
    }
    let Some(path) = path else {
        return usage();
    };
    let data = match std::fs::read(&path) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{path}: {e}");
            return ExitCode::from(1);
        }
    };
    let loaded = match read_skin(&data) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("{path}: Fehler: {e}");
            return ExitCode::from(1);
        }
    };
    let skin = &loaded.skin;
    println!("Datei:   {path}");
    println!("Format:  {}", skin.format);
    match &skin.info {
        Some(i) => {
            println!("Name:    {}", i.name);
            println!("Autor:   {}", i.author);
            for (n, line) in i.description.lines().enumerate() {
                println!("{}{line}", if n == 0 { "Beschr.: " } else { "         " });
            }
            match &i.preview {
                Some(p) => match decode_bmp(p) {
                    Ok(b) => println!(
                        "Vorschau: {}×{}, {} Bit{}",
                        b.width,
                        b.height,
                        b.bits_per_pixel,
                        if b.is_truncated() {
                            " (abgeschnitten)"
                        } else {
                            ""
                        }
                    ),
                    Err(e) => println!("Vorschau: nicht lesbar ({e})"),
                },
                None => println!("Vorschau: keine"),
            }
        }
        None => println!("Info:    keine"),
    }
    println!("Ressourcen: {}", skin.resources.len());
    for r in &skin.resources {
        println!("  {:<10} {:>9}  {}", r.kind.label(), r.data.len(), r.name);
    }
    for w in &loaded.warnings {
        println!("Warnung: {w}");
    }

    let mut failed = false;
    if do_verify {
        // Art → (ok, fehlerhaft)
        let mut summary: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
        let mut unchecked = 0usize;
        for r in &skin.resources {
            match verify(skin, r) {
                Some((kind, Ok(()))) => summary.entry(kind).or_default().0 += 1,
                Some((kind, Err(e))) => {
                    summary.entry(kind).or_default().1 += 1;
                    println!("Fehler:  {} „{}“: {e}", r.kind.label(), r.name);
                    failed = true;
                }
                None => unchecked += 1,
            }
        }
        println!("Prüfung:");
        for (kind, (ok, bad)) in &summary {
            println!("  {kind:<7} ok {ok:>5}  fehlerhaft {bad:>5}");
        }
        println!("  nicht geprüft (Schrift/Sprache/sonstig): {unchecked}");
    }
    if failed {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}
