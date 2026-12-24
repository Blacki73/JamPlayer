//! Eigene Fuzzing-Harness auf stable Rust (H1, Rückfrage 436).
//!
//! - **Mutation** ([`mutate`]): Bitkipper, Bytes und Ganzzahlen mit Grenzwerten (0, −1,
//!   2³¹ … – trifft Längenfelder), Einfügen, Löschen, Verdoppeln, Kürzen, Verbinden zweier
//!   Eingaben, für Textformate Wörterbuch-Bausteine. 1–4 Schritte je Eingabe.
//! - **Rückmeldung ohne Instrumentierung:** jedes Ziel liefert eine Signatur seines Ergebnisses
//!   (Art des Fehlers ohne Zahlen, Größenklassen des Ergebnisses). Eingaben mit neuer
//!   Signatur kommen in den Korpus (höchstens [`MAX_CORPUS`]).
//! - **Überwachung** (`main.rs`): jedes Ziel läuft in einem eigenen Kindprozess, der vor jeder
//!   Eingabe diese in eine Datei schreibt. Der Elternprozess erkennt Panik/Abbruch (Exit-Code),
//!   Endlosschleifen (Datei länger als `--timeout` unverändert) und Speicherexplosion (RSS aus
//!   `/proc/<pid>/status` über `--rss-mb`) und legt die letzte Eingabe als Fund ab.
//! - **Korpus:** nur selbst erzeugte Startdateien ([`seeds`]), dazu – falls installiert – mit
//!   den Encodern des Containers aus eigener WAV erzeugte Audiodateien. Nichts aus
//!   `testdata/thirdparty`.
#![forbid(unsafe_code)]

use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub mod seeds;
pub mod targets;

/// Größter Korpus je Ziel.
pub const MAX_CORPUS: usize = 2048;
/// Größte Eingabe nach Mutation.
pub const MAX_INPUT: usize = 4 << 20;

/// Eine Eingabe: Bytes und eine Dateiendung (für Ziele, die über eine Datei lesen).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    pub data: Vec<u8>,
    pub ext: &'static str,
}

impl Input {
    pub fn new(data: impl Into<Vec<u8>>, ext: &'static str) -> Input {
        Input {
            data: data.into(),
            ext,
        }
    }
}

/// Ein Fuzz-Ziel.
pub struct Target {
    pub name: &'static str,
    /// Kurzbeschreibung (Liste)
    pub about: &'static str,
    /// Startdateien (Arbeitsordner für erzeugte Dateien)
    pub seeds: fn(&Path) -> Vec<Input>,
    /// Eine Eingabe prüfen; Ergebnis-Signatur. Darf nicht in Panik geraten.
    pub run: fn(&Input, &Path) -> u64,
    /// Wörterbuch für Textformate
    pub dict: &'static [&'static [u8]],
}

/// Signatur aus beliebigen hashbaren Teilen.
pub fn sig(parts: impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    parts.hash(&mut h);
    h.finish()
}

/// Signatur eines Fehlertexts: Ziffern entfernt (Lagen und Längen sollen keine neue
/// Signatur ergeben), auf 60 Zeichen gekürzt.
pub fn err_sig(kind: &str, msg: &str) -> u64 {
    let m: String = msg
        .chars()
        .filter(|c| !c.is_ascii_digit())
        .take(60)
        .collect();
    sig((kind, m))
}

/// Größenklasse (0, 1, 2–3, 4–7, …) – damit „mehr Elemente“ als neu zählt, aber nicht jede Zahl.
pub fn class(n: usize) -> u32 {
    usize::BITS - n.leading_zeros()
}

/// Kleiner Zufallsgenerator (xorshift64*), reproduzierbar über den Startwert.
#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// 0..n (n > 0)
    pub fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n.max(1) as u64) as usize
    }

    pub fn chance(&mut self, num: u64, den: u64) -> bool {
        self.next_u64() % den < num
    }
}

const BYTES: [u8; 8] = [0, 1, 0x7F, 0x80, 0xFF, 0xFE, b'\n', b'0'];
const INTS: [u64; 10] = [
    0,
    1,
    0xFF,
    0xFFFF,
    0x7FFF_FFFF,
    0x8000_0000,
    0xFFFF_FFFF,
    0x7FFF_FFFF_FFFF_FFFF,
    u64::MAX,
    0x1000_0000,
];

/// Eine Eingabe aus `base` (und wahlweise `other` zum Verbinden) mutieren.
pub fn mutate(rng: &mut Rng, base: &[u8], other: &[u8], dict: &[&[u8]]) -> Vec<u8> {
    let mut d = base.to_vec();
    let steps = 1 + rng.below(4);
    for _ in 0..steps {
        let len = d.len();
        match rng.below(if dict.is_empty() { 11 } else { 13 }) {
            0 if len > 0 => {
                let i = rng.below(len);
                d[i] ^= 1 << rng.below(8);
            }
            1 if len > 0 => {
                let i = rng.below(len);
                d[i] = rng.next_u64() as u8;
            }
            2 if len > 0 => {
                let i = rng.below(len);
                d[i] = BYTES[rng.below(BYTES.len())];
            }
            3 | 4 if len >= 2 => {
                // Ganzzahl mit Grenzwert, Breite 2/4/8, Byte-Reihenfolge zufällig
                let w = [2usize, 4, 8][rng.below(3)].min(len);
                let i = rng.below(len - w + 1);
                let mut v = INTS[rng.below(INTS.len())];
                if rng.chance(1, 4) {
                    v = v.wrapping_add(rng.below(16) as u64).wrapping_sub(8);
                }
                let b = if rng.chance(1, 2) {
                    v.to_le_bytes()
                } else {
                    v.to_be_bytes()
                };
                let b = if rng.chance(1, 2) {
                    &b[..w]
                } else {
                    &b[8 - w..]
                };
                d[i..i + w].copy_from_slice(b);
            }
            5 if len > 0 => {
                // Bereich löschen
                let i = rng.below(len);
                let n = 1 + rng.below((len - i).min(64));
                d.drain(i..i + n);
            }
            6 => {
                // Zufallsbytes einfügen
                let i = rng.below(len + 1);
                let n = 1 + rng.below(16);
                let ins: Vec<u8> = (0..n).map(|_| rng.next_u64() as u8).collect();
                d.splice(i..i, ins);
            }
            7 if len > 0 => {
                // Abschnitt verdoppeln (auch mehrfach: Wiederholungen, Verschachtelung)
                let i = rng.below(len);
                let n = 1 + rng.below((len - i).min(256));
                let chunk = d[i..i + n].to_vec();
                let at = rng.below(len + 1);
                let many = if rng.chance(1, 8) { 64 } else { 2 };
                for _ in 0..1 + rng.below(many) {
                    d.splice(at..at, chunk.iter().copied());
                }
            }
            8 if len > 0 => d.truncate(rng.below(len)),
            9 if !other.is_empty() => {
                let a = rng.below(len + 1);
                let b = rng.below(other.len());
                d.truncate(a);
                d.extend_from_slice(&other[b..]);
            }
            10 if len > 0 => {
                // Byte vervielfachen (lange Läufe)
                let i = rng.below(len);
                let n = 1 + rng.below(512);
                let b = d[i];
                d.splice(i..i, std::iter::repeat_n(b, n));
            }
            11 | 12 => {
                let w = dict[rng.below(dict.len())];
                let i = rng.below(len + 1);
                d.splice(i..i, w.iter().copied());
            }
            _ => {}
        }
        if d.len() > MAX_INPUT {
            d.truncate(MAX_INPUT);
        }
    }
    d
}

/// Ergebnis eines Kindlaufs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Stats {
    pub execs: u64,
    pub corpus: usize,
    /// abgefangene bekannte Fremd-Paniken
    pub known: u64,
}

/// Bekannte Paniken in Fremd-Crates, die an der Aufrufstelle abgefangen werden (H2,
/// `jam_core::guard`) und upstream gemeldet sind (Entwurf in `docs/upstream/`). Sie beenden
/// den Lauf nicht, werden aber gezählt. Nur Überlaufprüfungen des Debug-Baus; im Release-Bau
/// rechnet der Code dort mit Umbruch weiter.
pub const KNOWN_THIRD_PARTY: &[&str] = &[
    // lofty 0.26.0: DSF-Eigenschaften, `div_round` mit riesiger Abtastzahl (BUG-051)
    "lofty-0.26.0/src/util/math.rs:",
    // symphonia-format-riff 0.6.1: AIFF/WAV `make_packet_info`, `(bits / 8) * Kanäle` als u16
    // (BUG-052)
    "symphonia-format-riff-0.6.1/src/common.rs:215:",
    // symphonia-bundle-flac 0.6.1: Mitte/Seite-Rückrechnung `mid + side` als i32 (BUG-052)
    "symphonia-bundle-flac-0.6.1/src/decoder.rs:73:",
];

static KNOWN_HITS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Panik-Hook des Kindprozesses: jede Panik – auch eine, die `jam_core::guard` im Programm
/// abfangen würde – ist ein Fund (Meldung, dann Exit-Code 101), außer den bekannten.
fn install_hook() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        // Eintrag „Datei:“ oder „Datei:Zeile:“
        let at = info
            .location()
            .map_or(String::new(), |l| format!("{}:{}:", l.file(), l.line()));
        if KNOWN_THIRD_PARTY.iter().any(|k| at.contains(k)) {
            KNOWN_HITS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            return;
        }
        default(info);
        std::process::exit(101);
    }));
}

/// Kindprozess: `target` bis `deadline` fuzzen. Vor jeder Eingabe steht sie in `cur`, alle
/// 256 Ausführungen der Zählerstand in `stat`.
pub fn fuzz_child(target: &Target, work: &Path, seed: u64, secs: f64) -> Stats {
    let cur = work.join(format!("{}.cur", target.name));
    let stat = work.join(format!("{}.stat", target.name));
    let deadline = Instant::now() + Duration::from_secs_f64(secs);
    install_hook();
    let mut rng = Rng::new(seed ^ sig(target.name));
    let mut corpus: Vec<Input> = (target.seeds)(work);
    if corpus.is_empty() {
        corpus.push(Input::new(Vec::new(), "bin"));
    }
    corpus.truncate(MAX_CORPUS / 2);
    let n_seeds = corpus.len();
    let mut seen = HashSet::new();
    let mut execs = 0u64;
    let mut cur_file = std::fs::File::create(&cur).ok();
    let mut buf = Vec::new();
    let mut run = |inp: &Input, execs: &mut u64| -> u64 {
        if let Some(f) = cur_file.as_mut() {
            write_cur(f, &mut buf, inp);
        }
        // nur bekannte Paniken kommen hier an (alle anderen beendet der Hook)
        let s = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (target.run)(inp, work)))
            .unwrap_or(1);
        *execs += 1;
        if (*execs).is_multiple_of(256) {
            let _ = std::fs::write(&stat, format!("{} {} {}\n", execs, 0, known()));
        }
        s
    };
    // Startdateien unverändert
    for inp in corpus.clone() {
        seen.insert(run(&inp, &mut execs));
    }
    while Instant::now() < deadline {
        let a = rng.below(corpus.len());
        let b = rng.below(corpus.len());
        let data = mutate(&mut rng, &corpus[a].data, &corpus[b].data, target.dict);
        let inp = Input {
            data,
            ext: corpus[a].ext,
        };
        let s = run(&inp, &mut execs);
        if seen.insert(s) {
            if corpus.len() < MAX_CORPUS {
                corpus.push(inp);
            } else {
                // voll: einen zufälligen Nicht-Start-Eintrag ersetzen
                let k = n_seeds + rng.below(MAX_CORPUS - n_seeds);
                corpus[k] = inp;
            }
        }
    }
    let _ = std::fs::write(&stat, format!("{} {} {}\n", execs, corpus.len(), known()));
    Stats {
        execs,
        corpus: corpus.len(),
        known: known(),
    }
}

fn known() -> u64 {
    KNOWN_HITS.load(std::sync::atomic::Ordering::Relaxed)
}

/// Aktuelle Eingabe in die offene Datei (ein Schreibaufruf, dann Länge setzen). Endung in der
/// ersten Zeile, damit Funde wieder mit der richtigen Endung laufen.
fn write_cur(f: &mut std::fs::File, buf: &mut Vec<u8>, inp: &Input) {
    buf.clear();
    buf.extend_from_slice(inp.ext.as_bytes());
    buf.push(b'\n');
    buf.extend_from_slice(&inp.data);
    let _ = f.seek(SeekFrom::Start(0));
    let _ = f.write_all(buf);
    let _ = f.set_len(buf.len() as u64);
}

/// Fund-Datei (Endung + Zeilenumbruch + Daten) lesen.
pub fn read_case(path: &Path) -> std::io::Result<Input> {
    let b = std::fs::read(path)?;
    let nl = b.iter().position(|&c| c == b'\n').unwrap_or(0);
    let ext = std::str::from_utf8(&b[..nl]).unwrap_or("bin");
    let ext = targets::known_ext(ext);
    Ok(Input::new(b[(nl + 1).min(b.len())..].to_vec(), ext))
}

/// Arbeitsordner für Dateien eines Ziels.
pub fn input_path(work: &Path, target: &str, ext: &str) -> PathBuf {
    work.join(format!("{target}-in.{ext}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mutate_is_reproducible_and_bounded() {
        let base = b"#EXTM3U\n/a.mp3\n".to_vec();
        let mut a = Rng::new(7);
        let mut b = Rng::new(7);
        for _ in 0..2000 {
            let x = mutate(&mut a, &base, b"other", &[b"#EXTINF:"]);
            let y = mutate(&mut b, &base, b"other", &[b"#EXTINF:"]);
            assert_eq!(x, y);
            assert!(x.len() <= MAX_INPUT);
        }
    }

    #[test]
    fn err_sig_ignores_numbers() {
        assert_eq!(
            err_sig("e", "Länge 12 bei 4"),
            err_sig("e", "Länge 99 bei 1")
        );
        assert_ne!(err_sig("e", "Länge"), err_sig("e", "CRC"));
        assert_eq!(class(0), 0);
        assert_eq!(class(3), 2);
    }
}
