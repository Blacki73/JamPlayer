//! `png-compare <a.png> <b.png> [--fuzz 6] [--mask x,y,b,h]... [--diff out.png]`
//!
//! Vergleicht zwei gleich große PNG-Bilder nach `docs/spec/skin-layout.md` §6: Ein Pixel zählt als
//! verschieden, wenn ein Kanal (R, G, B, A) um mehr als `--fuzz` Prozent (Vorgabe 6) abweicht.
//! Maskenrechtecke werden nicht verglichen. Ausgabe: Anzahl und Anteil verschiedener Pixel.
//!
//! Exit-Code: 0 = verglichen, 1 = Lese-/Größenfehler, 2 = Aufruffehler.

use std::process::ExitCode;

use jam_render::{compare, decode_png, encode_png, Rect};

const USAGE: &str =
    "Aufruf: png-compare <a.png> <b.png> [--fuzz 6] [--mask x,y,b,h]... [--diff out.png]";

fn parse_rect(s: &str) -> Option<Rect> {
    let v: Vec<i32> = s
        .split(',')
        .map(|x| x.trim().parse().ok())
        .collect::<Option<_>>()?;
    match v.as_slice() {
        [x, y, w, h] => Some(Rect::new(*x, *y, *w, *h)),
        _ => None,
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut files = Vec::new();
    let mut fuzz = 6.0f64;
    let mut masks = Vec::new();
    let mut diff_out = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--fuzz" => match it.next().and_then(|v| v.parse().ok()) {
                Some(f) => fuzz = f,
                None => {
                    eprintln!("{USAGE}");
                    return ExitCode::from(2);
                }
            },
            "--mask" => match it.next().and_then(|v| parse_rect(v)) {
                Some(r) => masks.push(r),
                None => {
                    eprintln!("{USAGE}");
                    return ExitCode::from(2);
                }
            },
            "--diff" => match it.next() {
                Some(p) => diff_out = Some(p.clone()),
                None => {
                    eprintln!("{USAGE}");
                    return ExitCode::from(2);
                }
            },
            "-h" | "--help" => {
                println!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            f => files.push(f.to_owned()),
        }
    }
    let [a, b] = files.as_slice() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let load = |p: &str| -> Result<_, String> {
        let d = std::fs::read(p).map_err(|e| format!("{p}: {e}"))?;
        decode_png(&d).map_err(|e| format!("{p}: {e}"))
    };
    let (ia, ib) = match (load(a), load(b)) {
        (Ok(x), Ok(y)) => (x, y),
        (Err(e), _) | (_, Err(e)) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };
    let res = match compare(&ia, &ib, fuzz, &masks) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };
    println!("Größe:        {}×{}", ia.width, ia.height);
    println!(
        "verglichen:   {} Pixel ({} Masken)",
        res.compared,
        masks.len()
    );
    println!(
        "verschieden:  {} Pixel ({:.3} %), Schwelle {fuzz} %",
        res.different,
        res.ratio() * 100.0
    );
    if let Some(p) = diff_out {
        let png = match encode_png(res.diff.width, res.diff.height, &res.diff.data) {
            Ok(d) => d,
            Err(e) => {
                eprintln!("{e}");
                return ExitCode::from(1);
            }
        };
        if let Err(e) = std::fs::write(&p, png) {
            eprintln!("{p}: {e}");
            return ExitCode::from(1);
        }
        println!("Differenzbild: {p}");
    }
    ExitCode::SUCCESS
}
