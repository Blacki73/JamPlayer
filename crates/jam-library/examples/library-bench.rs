//! Messung der Bibliotheksdatei (W7, Antwort 219, Risiko R10): synthetische Einträge erzeugen,
//! `library.json` schreiben, in einem frischen Prozess laden, Speicherbedarf und Abfragezeiten
//! messen. Nur eigene, erzeugte Daten.
//!
//! ```text
//! library-bench gen <N> <datei>   # N Einträge erzeugen und speichern (Zeit, Größe)
//! library-bench load <datei>      # laden, Speicher (RSS, Spitze), Abfragen, erneut speichern
//! ```
//!
//! `make bench-library` ruft beides im Release-Build für 10 000, 50 000 und 100 000 auf.

use std::path::{Path, PathBuf};
use std::time::Instant;

use jam_library::model::Tags;
use jam_library::smart::Preset;
use jam_library::{Cover, Filter, GroupBy, Library, Scanned, Sort, SortKey};

const GENRES: [&str; 7] = ["Rock", "Pop", "Jazz", "Klassik", "Folk", "Metal", "Blues"];

/// Eintrag Nr. `k`: je Interpret zwei Alben zu zehn Titeln, Pfade wie in einer Sammlung.
fn synthetic(k: usize) -> Scanned {
    let artist = format!("Interpret {:05}", k / 20);
    let album = format!("Album {:06}", k / 10);
    Scanned {
        path: PathBuf::from(format!(
            "/home/nutzer/Musik/{artist}/{album}/{:02} Lied Nummer {k}.flac",
            k % 10 + 1
        )),
        size: 20_000_000 + k as u64 * 13,
        mtime_ns: 1_700_000_000_000_000_000 + k as i64,
        fingerprint: (k as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15),
        format: Some("FLAC".into()),
        duration_ms: Some(120_000 + (k as u64 * 7919) % 300_000),
        tags: Tags {
            title: format!("Lied Nummer {k}"),
            artist: artist.into(),
            album: album.into(),
            album_artist: Default::default(),
            genre: GENRES[k % GENRES.len()].into(),
            year: format!("{}", 1960 + k % 60).into(),
            track: Some((k % 10) as u32 + 1),
        },
        cover: Cover::Embedded,
        rating: 0,
    }
}

/// (aktueller, höchster) Speicher des Prozesses in KiB (`/proc/self/status`).
fn memory_kib() -> (u64, u64) {
    let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let field = |name: &str| {
        s.lines()
            .find_map(|l| l.strip_prefix(name))
            .and_then(|v| v.split_whitespace().next())
            .and_then(|v| v.parse().ok())
            .unwrap_or(0)
    };
    (field("VmRSS:"), field("VmHWM:"))
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

fn generate(n: usize, file: &Path) {
    let t = Instant::now();
    let mut lib = Library::new();
    for k in 0..n {
        lib.apply_scanned(synthetic(k), 1_600_000_000 + k as i64);
    }
    // Statistik wie nach einiger Nutzung: jeder 7. bewertet und gespielt
    for k in (0..n).step_by(7) {
        let p = synthetic(k).path;
        lib.set_rating(&p, (k % 6) as u8);
        lib.record_play(&p, 1_700_000_000 + k as i64);
    }
    let build = ms(t);
    let t = Instant::now();
    lib.save(file).expect("speichern");
    let save = ms(t);
    let size = std::fs::metadata(file).map_or(0, |m| m.len());
    println!(
        "gen n={n} aufbau_ms={build:.0} speichern_ms={save:.0} datei_mb={:.1}",
        size as f64 / 1_048_576.0
    );
}

fn load(file: &Path) {
    let (rss0, _) = memory_kib();
    let t = Instant::now();
    let mut lib = Library::load(file).expect("laden");
    let load = ms(t);
    let (rss, hwm) = memory_kib();
    let n = lib.len();
    println!(
        "load n={n} laden_ms={load:.0} rss_mb={:.1} spitze_mb={:.1}",
        rss.saturating_sub(rss0) as f64 / 1024.0,
        hwm.saturating_sub(rss0) as f64 / 1024.0
    );
    let time = |name: &str, f: &dyn Fn() -> usize| {
        let t = Instant::now();
        let hits = f();
        println!("query n={n} {name}: {hits} Treffer in {:.1} ms", ms(t));
    };
    time("Gruppen Interpret", &|| {
        lib.groups(GroupBy::Artist, &Filter::default()).len()
    });
    time("Gruppen Ordner", &|| {
        lib.groups(GroupBy::Folder, &Filter::default()).len()
    });
    time("Suche ein Treffer", &|| {
        lib.query(&Filter::text("nummer 4711"), &[]).len()
    });
    time("Suche viele Treffer", &|| {
        lib.query(&Filter::text("lied rock"), &[]).len()
    });
    time("alles sortiert", &|| {
        lib.query(
            &Filter::default(),
            &[
                Sort::asc(SortKey::Artist),
                Sort::asc(SortKey::Album),
                Sort::asc(SortKey::TrackNumber),
            ],
        )
        .len()
    });
    for (name, p) in [
        ("intelligent 5 Sterne", Preset::FiveStars),
        ("intelligent Zufällige 100", Preset::Random100),
        ("intelligent Am häufigsten gespielt", Preset::MostPlayed),
    ] {
        let def = p.build(name, 7);
        time(name, &|| def.evaluate(&lib, 1_700_100_000).len());
    }
    // erneut speichern (wie beim Beenden nach einer Änderung)
    let out = file.with_extension("neu.json");
    let t = Instant::now();
    lib.save(&out).expect("speichern");
    println!("save n={n} speichern_ms={:.0}", ms(t));
    let _ = std::fs::remove_file(out);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [cmd, n, file] if cmd == "gen" => generate(n.parse().expect("Anzahl"), Path::new(file)),
        [cmd, file] if cmd == "load" => load(Path::new(file)),
        _ => {
            eprintln!("Aufruf: library-bench gen <N> <datei> | library-bench load <datei>");
            std::process::exit(2);
        }
    }
}
