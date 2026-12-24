//! `skin-render <skin> <Formular> [--size BxH] -o out.png [--dump-rects] [--no-text]`
//!
//! Rendert ein Formular eines Skins ohne Fenster als PNG (`docs/spec/skin-layout.md`, Phase 5
//! Schritte 1–2): Ruhezustand, Einzelbild 0, ohne Text und dynamische Inhalte. Ohne `--size` gilt
//! die Anfangsgröße (`skin-layout.md` §7.3: `InitialSize` aus dem Schema, begrenzt auf Mindest-
//! und Höchstgröße; ohne `InitialSize` die Mindestgröße). Ältere Skins (ACS3 B, ACS4) werden vorher nach
//! `skin-migration.md` umgewandelt; Stufe 1 wird abgelehnt.
//!
//! `--size-info` gibt Anfangs-, Mindest- und Höchstgröße des Formulars aus (Fenstergrößen).
//! `--dump-rects` gibt die berechneten Rechtecke aller Objekte aus (Einrückung = Tiefe). Objekte
//! eines in einen sichtbaren Dock-Bereich eingebetteten Formulars (§7.12) stehen eingerückt unter
//! dem Dock-Bereich, mit absoluten Koordinaten im Fenster; bei `ContentExtends` (§7.12) die
//! tatsächlichen, nicht auf das Dock beschnittenen Rechtecke. Für jeden gezeichneten Text folgt
//! unter dem Element eine Zeile `text „…“ (x,y,b,h)` mit dem Hüllrechteck der Tinte
//! (`skin-text.md` §7).
//!
//! `--no-text` zeichnet dasselbe Formular ohne Text und ohne Textschatten, auch in eingebetteten
//! Formularen; alles andere bleibt gleich (Hintergrund für die Textprüfung, `skin-text.md` §7
//! v0.3). `--dump-rects` gibt die Textzeilen trotzdem aus.
//!
//! `--state <datei>` rendert einen Wiedergabezustand statt des Ruhezustands
//! (`skin-data-providers.md` §11, Testversion T2). Format der Zustandsdatei: siehe
//! `jam_skin_engine::StateFile` (Schlüssel `file`, `index`, `state`, `position`, `volume`,
//! `playlist`). Metadaten und technische Daten des laufenden Titels werden aus der Datei gelesen
//! (jam-audio, RIFF-INFO über jam-tags).
//!
//! `--time <s>` setzt die Phase der Laufschriften (`skin-displays.md` §4.3, Testversion T2b):
//! Sekunden seit Titelbeginn (Dezimalzahl, z. B. `4.5`), Lage nach dem Bewegungsmodell. Ohne
//! `--time` steht der Text in der Ruhelage (Halt nach dem Hereingleiten, Stift bei x = 6).
//! Mit `--time` laufen auch Timer, Verzögerer und Animatoren bis zu dieser Zeit (T6).
//!
//! Exit-Code: 0 = in Ordnung, 1 = Fehler, 2 = Aufruffehler, 3 = Stufe 1 nicht unterstützt.

use std::process::ExitCode;

use jam_render::Surface;
use std::path::Path;
use std::sync::Arc;

use jam_skin_engine::{Form, PlaybackState, StateFile, TrackData};
use jam_skin_format::migrate::migrate_skin;
use jam_skin_format::{read_skin, Error};

const USAGE: &str = "Aufruf: skin-render <skin> <Formular> [--size BxH] -o out.png \
                     [--dump-rects] [--size-info] [--no-text] [--state datei] [--time s]";

/// Zustandsdatei lesen, laufenden Titel aus der Datei lesen.
fn load_state(path: &str) -> Result<PlaybackState, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let mut st = StateFile::parse(&text).map_err(|e| format!("{path}: {e}"))?;
    st.resolve(Path::new(path).parent().unwrap_or(Path::new(".")));
    // alle Dateien der Playlist lesen (T4: Einträge der Playlist)
    let mut entries = Vec::new();
    for (k, f) in st.files.iter().enumerate() {
        let (_, info) = jam_audio::FileDecoder::open(f, jam_core::TrackId(0))
            .map_err(|e| format!("{}: {e}", f.display()))?;
        let size = std::fs::metadata(f).map(|m| m.len()).unwrap_or(0);
        entries.push(TrackData::from_core(&info, size, k + 1));
    }
    let track = st
        .current_file()
        .and_then(|_| entries.get(st.index - 1).cloned());
    let mut pb = st.playback(track);
    pb.playlist_current = st.current_file().map(|_| st.index - 1);
    pb.playlist = entries.into();
    Ok(pb)
}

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
    let mut size_info = false;
    let mut no_text = false;
    let mut state = None;
    let mut time_ms = None;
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
            "--size-info" => size_info = true,
            "--state" => match it.next() {
                Some(p) => state = Some(p.clone()),
                None => return usage(),
            },
            "--time" => match it.next().and_then(|v| v.parse::<f64>().ok()) {
                Some(t) if t >= 0.0 && t.is_finite() => time_ms = Some((t * 1000.0).round() as u64),
                _ => return usage(),
            },
            "--no-text" => no_text = true,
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
    let skin = match migrate_skin(&loaded.skin) {
        Ok(m) => {
            for w in &m.warnings {
                eprintln!("Warnung (Umwandlung): {w}");
            }
            m.skin
        }
        // Stufe 1 ohne Umwandlung (ACS2)
        Err(Error::Unsupported(msg)) => {
            eprintln!("{skin_path}: {msg}");
            return ExitCode::from(3);
        }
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
    if let Some(p) = &state {
        match load_state(p) {
            Ok(mut st) => {
                // eigenes Fenster sieht sich sichtbar (V3, wie im Ruhezustand)
                if jam_skin_engine::WINDOW_FORMS
                    .iter()
                    .any(|f| f.eq_ignore_ascii_case(form_name))
                {
                    st.open_forms.push(form_name.to_owned());
                }
                form.set_pin_source(Arc::new(st.pin_source()))
            }
            Err(e) => {
                eprintln!("{e}");
                return ExitCode::from(1);
            }
        }
    }
    form.set_running_time(time_ms);
    if size_info {
        // Fenstergrößen wie im Player (an winit: freie Seite 16384, BUG-010)
        let side = |v: Option<u32>| v.map_or_else(|| "frei".to_owned(), |v| v.to_string());
        let (min, max, init) = (form.min_size(), form.max_size(), form.initial_size());
        println!(
            "Größe: anfangs {}x{}, min {}x{}, max {}x{}",
            init.0,
            init.1,
            min.0,
            min.1,
            side(max.0),
            side(max.1)
        );
    }
    let size = size.unwrap_or_else(|| form.initial_size());
    form.layout(size);
    // Zeittakt (T6): Timer, Verzögerer, Animatoren laufen bis `--time` (in 10-ms-Schritten)
    if let Some(ms) = time_ms {
        let mut t = 0;
        while t < ms {
            t = (t + 10).min(ms);
            form.advance_clock(t);
        }
    }
    // Skripte des Ruhezustands (Aufrufe, OutputDebugString, Laufzeitfehler)
    for l in form.script_log() {
        eprintln!("Skript: {l}");
    }
    let Some(mut surface) = Surface::new(size.0, size.1) else {
        eprintln!("Größe {}×{} zu groß", size.0, size.1);
        return ExitCode::from(1);
    };
    form.set_text_enabled(!no_text);
    form.render(&mut surface);
    if dump {
        print!("{}", form.dump_rects());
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
