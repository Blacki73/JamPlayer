//! `skin-dump <datei> [--verify] [--roundtrip] [--write-acs5 <ausgabe>]`: zeigt Format, Info,
//! Ressourcen und Warnungen einer Skin-Datei.
//!
//! Mit `--write-acs5 <ausgabe>` wird der gelesene Skin nach `docs/spec/skin-migration.md`
//! umgewandelt (`jam_skin_format::migrate`) und mit zufälligem Schlüssel als ACS5 geschrieben;
//! Warnungen der Umwandlung und weggelassene Ressourcen (ohne ACS5-Typ) werden ausgegeben.
//! Skins der Stufe 1 (ACS2, ACS3 Variante A) werden mit Exit-Code 3 abgelehnt.
//!
//! Mit `--verify` wird zusätzlich jede Ressource nach ihrem Format geparst (Bild, XML, Skript,
//! BMP, Bildsatz) und eine Zusammenfassung je Art ausgegeben. Fehler einer Ressource brechen die
//! Prüfung der übrigen nicht ab.
//!
//! Mit `--roundtrip` wird der Skin als ACS5 geschrieben, wieder gelesen und verglichen
//! (Metadaten, Anzahl/Namen/Arten der Ressourcen, Daten bytegleich), danach ACS5 → ACS5 → ACS5
//! (inhaltsgleich, mit festem Schlüssel bytegleich). Ressourcen ohne ACS5-Typ werden gezählt und
//! gemeldet, sind aber kein Fehler (siehe `jam_skin_format::roundtrip`).
//!
//! Exit-Code 0 = alles in Ordnung, 1 = Lesefehler, fehlerhafte Ressourcen oder Abweichung bei der
//! Rundreise, 2 = Aufruffehler, 3 = Stufe 1 (`--write-acs5`) nicht unterstützt.

use std::collections::BTreeMap;
use std::process::ExitCode;

use jam_skin_format::image::{decode_bmp, read_image_with_warnings};
use jam_skin_format::migrate::{migrate_skin, STAGE1_MESSAGE};
use jam_skin_format::script::read_program;
use jam_skin_format::xml::{read_any, ImageSet};
use jam_skin_format::{
    compatibility_mode_of, read_skin, roundtrip, write_acs5_with_random_key, DataFormat, Error,
    Resource, ResourceKind, Skin,
};

const USAGE: &str = "\
Aufruf: skin-dump <datei> [--verify] [--roundtrip] [--write-acs5 <ausgabe>]

  --verify               jede Ressource nach ihrem Format prüfen
  --roundtrip            Rundreise ACS5 → ACS5 → ACS5 prüfen
  --write-acs5 <ausgabe> Skin umwandeln (skin-migration.md) und mit zufälligem Schlüssel
                         als ACS5 schreiben; Skins der Stufe 1 (ACS2, ACS3 A): Exit-Code 3
  -h, --help             diese Hilfe

Exit-Code: 0 = in Ordnung, 1 = Fehler, 2 = Aufruffehler, 3 = Stufe 1 nicht unterstützt";

fn usage() -> ExitCode {
    eprintln!("{USAGE}");
    ExitCode::from(2)
}

/// Ergebnis der Prüfung einer Ressource: Art, Ergebnis (Fehlertext), Warnungen.
type Check = (&'static str, Result<(), String>, Vec<String>);

/// Prüft eine Ressource; `None` = Format nicht prüfbar (z. B. Schrift, Sprachdatei).
fn verify(skin: &Skin, r: &Resource) -> Option<Check> {
    let fmt = r.data_format();
    let res = match fmt {
        DataFormat::Aclimg32 | DataFormat::Aseimg32 | DataFormat::MySknImg => {
            match read_image_with_warnings(&r.data) {
                Ok((_, w)) => ("Bild", Ok(()), w.iter().map(|w| w.to_string()).collect()),
                Err(e) => ("Bild", Err(e.to_string()), Vec::new()),
            }
        }
        // Nicht unterstützte BMP-Varianten (z. B. RLE) sind nur eine Warnung für diese
        // Ressource (Spec `skin-image-formats.md` §7).
        DataFormat::Bmp => match decode_bmp(&r.data) {
            Ok(_) => ("BMP", Ok(()), Vec::new()),
            Err(e @ Error::Unsupported(_)) => {
                ("BMP (nicht unterstützt)", Ok(()), vec![e.to_string()])
            }
            Err(e) => ("BMP", Err(e.to_string()), Vec::new()),
        },
        DataFormat::Sxml | DataFormat::Bxml | DataFormat::TextXml => match read_any(&r.data) {
            Err(e) => ("XML", Err(e.to_string()), Vec::new()),
            Ok((_, doc)) => {
                let warnings: Vec<String> = doc.warnings.iter().map(|w| w.to_string()).collect();
                let is_set = r.kind == ResourceKind::ImageSet
                    || doc.root().is_some_and(|e| e.name == "imageSet");
                let res = if is_set {
                    doc.single_root()
                        .ok_or_else(|| "Bildsatz ohne eindeutige Wurzel".to_owned())
                        .and_then(|el| ImageSet::from_element(el).map_err(|e| e.to_string()))
                        .and_then(|set| match set.check(skin, &r.name).first() {
                            Some(w) => Err(w.to_string()),
                            None => Ok(()),
                        })
                } else {
                    Ok(())
                };
                ("XML", res, warnings)
            }
        },
        DataFormat::FsxmlBin => (
            "Skript",
            read_program(&r.data).map(|_| ()).map_err(|e| e.to_string()),
            Vec::new(),
        ),
        DataFormat::TrueType | DataFormat::Utf16Text | DataFormat::Unknown => return None,
    };
    Some(res)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut path = None;
    let mut do_verify = false;
    let mut do_roundtrip = false;
    let mut write_to: Option<String> = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--verify" => do_verify = true,
            "--roundtrip" => do_roundtrip = true,
            "--write-acs5" => match it.next() {
                Some(out) if write_to.is_none() => write_to = Some(out.clone()),
                _ => return usage(),
            },
            "-h" | "--help" => {
                println!("{USAGE}");
                return ExitCode::SUCCESS;
            }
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
    match skin.compatibility_mode {
        Some(m) => println!("Stufe:   CompatibilityMode {m}"),
        None => println!("Stufe:   nativ (ohne CompatibilityMode)"),
    }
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
            let check = verify(skin, r);
            if let Some((_, _, warnings)) = &check {
                for w in warnings {
                    println!("Warnung: {} „{}“: {w}", r.kind.label(), r.name);
                }
            }
            match check {
                Some((kind, Ok(()), _)) => summary.entry(kind).or_default().0 += 1,
                Some((kind, Err(e), _)) => {
                    summary.entry(kind).or_default().1 += 1;
                    println!("Fehler:  {} „{}“: {e}", r.kind.label(), r.name);
                    failed = true;
                }
                None => unchecked += 1,
            }
        }
        println!("Prüfung:");
        for (kind, (ok, bad)) in &summary {
            println!("  {kind:<24} ok {ok:>5}  fehlerhaft {bad:>5}");
        }
        println!("  nicht geprüft (Schrift/Sprache/sonstig): {unchecked}");
    }
    if let Some(out) = &write_to {
        if compatibility_mode_of(skin.format) == Some(1) {
            println!("ACS5 schreiben: {STAGE1_MESSAGE}");
            return ExitCode::from(3);
        }
        let migrated = match migrate_skin(skin) {
            Ok(m) => m,
            Err(e) => {
                println!("Umwandlung: Fehler: {e}");
                return ExitCode::from(1);
            }
        };
        for w in &migrated.warnings {
            println!("Warnung (Umwandlung): {w}");
        }
        let skin = &migrated.skin;
        // Zufälliger Schlüssel wie im Skin-Editor (Spec ACS5 §6).
        match write_acs5_with_random_key(skin) {
            Ok(written) => {
                for w in &written.warnings {
                    println!("Warnung (ACS5 schreiben): {w}");
                }
                match std::fs::write(out, &written.data) {
                    Ok(()) => println!(
                        "ACS5 geschrieben: {out} ({} Bytes, {} Ressourcen, {} weggelassen)",
                        written.data.len(),
                        skin.resources.len() - written.warnings.len(),
                        written.warnings.len()
                    ),
                    Err(e) => {
                        println!("ACS5 schreiben: {out}: {e}");
                        failed = true;
                    }
                }
            }
            Err(e) => {
                println!("ACS5 schreiben: Fehler: {e}");
                failed = true;
            }
        }
    }
    if do_roundtrip {
        // Fester Schlüssel: Datei 2 und 3 müssen dann bytegleich sein.
        let key: Vec<u8> = (0..16u8)
            .map(|i| i.wrapping_mul(37).wrapping_add(11))
            .collect();
        match roundtrip(&data, &key) {
            Ok(rep) => {
                println!(
                    "Rundreise (Quelle {}, dann ACS5 → ACS5 → ACS5):",
                    rep.source_format
                );
                println!("  verglichen:   {} Ressourcen", rep.compared);
                println!(
                    "  weggelassen:  {} (ohne ACS5-Typ, kein Fehler)",
                    rep.omitted.len()
                );
                for w in &rep.omitted {
                    println!("    {w}");
                }
                println!("  Abweichungen: {}", rep.differences.len());
                for d in &rep.differences {
                    println!("Abweichung: {d}");
                }
                if rep.is_ok() {
                    println!(
                        "  Ergebnis: inhaltsgleich; ACS5 → ACS5 mit festem Schlüssel bytegleich"
                    );
                } else {
                    failed = true;
                }
            }
            Err(e) => {
                println!("Rundreise: Fehler: {e}");
                failed = true;
            }
        }
    }
    if failed {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}
