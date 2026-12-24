//! Eine Datei umwandeln.
//!
//! Ablauf: Quelle mit [`jam_audio::FileDecoder`] zu `f32` dekodieren; wenn nötig mit
//! [`jam_audio::Converter`] auf die Zielrate bringen bzw. abmischen (MP3: höchstens Stereo);
//! als ganzzahliges PCM (gerundet, wahlweise mit Dither, [`crate::pcm`]) an den eingebauten
//! Encoder (WAV, AIFF, FLAC, WavPack) oder über die Standardeingabe an das externe Programm
//! geben. Geschrieben wird in `ZIEL.part`; danach Tags und Titelbild der Quelle
//! (über `jam-tags`) und Umbenennen ins Ziel. Bei Abbruch oder Fehler bleibt nichts liegen.

use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;

use jam_audio::{Converter, FileDecoder};
use jam_core::{AudioSpec, TrackId};
use jam_tags::fileinfo::{Cover, TagFields};

use crate::aiff::AiffWriter;
use crate::flac::FlacWriter;
use crate::format::{Encoders, Engine, Format};
use crate::pcm::{needs_dither, to_le, Quantizer};
use crate::wav::WavWriter;
use crate::wavpack::WavPackWriter;

/// Einstellungen eines Konvertierlaufs.
#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    pub format: Format,
    /// Zielordner
    pub folder: PathBuf,
    /// Vorlage für Ordner und Namen ([`crate::template`])
    pub template: String,
    /// Zielrate (`None` = wie die Quelle)
    pub sample_rate: Option<u32>,
    /// Gleichzeitige Aufträge (mindestens 1)
    pub jobs: usize,
    /// Text für fehlende Angaben in Namen (z. B. „Unbekannt“)
    pub unknown: String,
    pub encoders: Encoders,
    /// Externes Programm statt des eingebauten Encoders (nur bei Formaten mit beidem)
    pub external: bool,
    /// Bit-Tiefe der verlustfrei komprimierenden Formate (0 = wie die Quelle, 16, 24;
    /// [`Format::target_bits`])
    pub bits: u8,
    /// TPDF-Dither, wenn die Bit-Tiefe sinkt ([`crate::pcm`])
    pub dither: bool,
}

impl Options {
    /// Vorgaben: FLAC Stufe 5 (eingebaut) nach `folder`, Vorgabe-Vorlage, Rate und Bit-Tiefe
    /// wie die Quelle, Dither an, so viele Aufträge wie Prozessoren.
    pub fn new(folder: PathBuf) -> Options {
        Options {
            format: Format::Flac { level: 5 },
            folder,
            template: crate::template::DEFAULT.into(),
            sample_rate: None,
            jobs: default_jobs(),
            unknown: "Unbekannt".into(),
            encoders: Encoders::detect(),
            external: false,
            bits: 0,
            dither: true,
        }
    }
}

/// Anzahl der Prozessoren (mindestens 1).
pub fn default_jobs() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get())
}

/// Ergebnis eines gescheiterten Auftrags.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobError {
    Cancelled,
    Failed(String),
}

/// Tags und Titelbild der Quelle (leer, wenn nicht lesbar).
pub fn source_tags(src: &Path) -> (TagFields, Option<Cover>) {
    match jam_tags::fileinfo::read(src) {
        Ok(i) => (i.tags, i.cover),
        Err(_) => (TagFields::default(), None),
    }
}

/// Zielpfad ohne Endung (vor der Suche nach einem freien Namen).
pub fn target_base(src: &Path, tags: &TagFields, opts: &Options) -> PathBuf {
    let v = crate::template::Values::from_tags(tags, src);
    opts.folder
        .join(crate::template::render(&opts.template, &v, &opts.unknown))
}

/// Pfad der Zwischendatei zu `out`.
pub fn part_path(out: &Path) -> PathBuf {
    let mut s = out.as_os_str().to_owned();
    s.push(".part");
    PathBuf::from(s)
}

enum Sink {
    Wav(WavWriter),
    Aiff(AiffWriter),
    Flac(Box<FlacWriter>),
    WavPack(WavPackWriter),
    Pipe {
        child: Child,
        stdin: BufWriter<ChildStdin>,
        err: JoinHandle<String>,
        name: String,
        bits: u8,
    },
}

impl Sink {
    fn open(
        f: Format,
        engine: Engine,
        enc: &Encoders,
        out: &Path,
        (rate, ch, bits): (u32, u16, u8),
    ) -> Result<Sink, String> {
        if engine == Engine::Builtin {
            let io = |e: std::io::Error| e.to_string();
            return match f {
                Format::Wav { .. } => WavWriter::create(out, rate, ch, bits)
                    .map(Sink::Wav)
                    .map_err(io),
                Format::Aiff { .. } => AiffWriter::create(out, rate, ch, bits)
                    .map(Sink::Aiff)
                    .map_err(io),
                Format::Flac { level } => {
                    FlacWriter::create(out, level, rate, ch, bits).map(|w| Sink::Flac(Box::new(w)))
                }
                Format::WavPack { level } => {
                    WavPackWriter::create(out, level, rate, ch, bits).map(Sink::WavPack)
                }
                _ => Err(format!("{}: kein eingebauter Encoder", f.name())),
            };
        }
        let prog = f.program().ok_or("kein externes Programm")?;
        let path = enc
            .program(f)
            .ok_or_else(|| format!("{prog} nicht gefunden"))?;
        let mut child = Command::new(path)
            .args(f.args(rate, ch, bits, out))
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("{prog}: {e}"))?;
        let stdin = child.stdin.take().ok_or("keine Pipe")?;
        let mut stderr = child.stderr.take().ok_or("keine Pipe")?;
        // Fehlerausgabe nebenher lesen (sonst kann der Encoder blockieren)
        let err = std::thread::spawn(move || {
            let mut s = String::new();
            let _ = stderr.read_to_string(&mut s);
            s
        });
        let mut stdin = BufWriter::with_capacity(1 << 16, stdin);
        if f.wants_wav_header() {
            // `mac`: WAV mit offener Länge
            let head = crate::wav::header(rate, ch, bits, u32::MAX);
            if let Err(e) = stdin.write_all(&head) {
                drop(stdin);
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("{prog}: {e}"));
            }
        }
        Ok(Sink::Pipe {
            child,
            stdin,
            err,
            name: prog.into(),
            bits,
        })
    }

    fn write(&mut self, samples: &[i32], scratch: &mut Vec<u8>) -> Result<(), String> {
        match self {
            Sink::Wav(w) => w.write_int(samples).map_err(|e| e.to_string()),
            Sink::Aiff(w) => w.write(samples).map_err(|e| e.to_string()),
            Sink::Flac(w) => w.write(samples),
            Sink::WavPack(w) => w.write(samples),
            Sink::Pipe {
                stdin, name, bits, ..
            } => {
                scratch.clear();
                to_le(samples, *bits, scratch);
                stdin.write_all(scratch).map_err(|e| format!("{name}: {e}"))
            }
        }
    }

    fn finish(self) -> Result<(), String> {
        match self {
            Sink::Wav(w) => w.finish().map_err(|e| e.to_string()),
            Sink::Aiff(w) => w.finish().map_err(|e| e.to_string()),
            Sink::Flac(w) => w.finish(),
            Sink::WavPack(w) => w.finish(),
            Sink::Pipe {
                mut child,
                mut stdin,
                err,
                name,
                ..
            } => {
                let flushed = stdin.flush();
                drop(stdin);
                let st = child.wait().map_err(|e| format!("{name}: {e}"))?;
                let msg = err.join().unwrap_or_default();
                if st.success() && flushed.is_ok() {
                    return Ok(());
                }
                let last = msg
                    .lines()
                    .rev()
                    .find(|l| !l.trim().is_empty())
                    .unwrap_or("");
                Err(format!("{name}: {st} {}", last.trim()).trim().to_owned())
            }
        }
    }

    fn abort(self) {
        if let Sink::Pipe {
            mut child,
            stdin,
            err,
            ..
        } = self
        {
            drop(stdin);
            let _ = child.kill();
            let _ = child.wait();
            let _ = err.join();
        }
    }
}

/// `src` nach `out` umwandeln (Ziel darf nicht existieren; geschrieben wird über
/// [`part_path`]). `progress` bekommt den Anteil 0…1, `cancel` bricht ab.
pub fn convert(
    src: &Path,
    out: &Path,
    opts: &Options,
    tags: &TagFields,
    cover: Option<&Cover>,
    progress: &mut dyn FnMut(f32),
    cancel: &AtomicBool,
) -> Result<(), JobError> {
    // H2: Panik in Dekoder oder Encoder → Fehler dieser Datei (Stapel und Aufnahme laufen
    // weiter; die halbe Zieldatei bleibt als `.part` und wird wie bei Fehlern behandelt)
    jam_core::guard("Umwandeln", || {
        convert_unguarded(src, out, opts, tags, cover, progress, cancel)
    })
    .unwrap_or_else(|m| Err(JobError::Failed(m)))
}

fn convert_unguarded(
    src: &Path,
    out: &Path,
    opts: &Options,
    tags: &TagFields,
    cover: Option<&Cover>,
    progress: &mut dyn FnMut(f32),
    cancel: &AtomicBool,
) -> Result<(), JobError> {
    let fail = |e: String| JobError::Failed(e);
    let (mut dec, info) = FileDecoder::open(src, TrackId(0)).map_err(|e| fail(e.to_string()))?;
    let in_spec = dec.spec();
    let f = opts.format;
    let ch = in_spec.channels.min(f.max_channels());
    let rate = opts.sample_rate.unwrap_or(in_spec.sample_rate);
    let engine = opts.encoders.engine(f, opts.external).ok_or_else(|| {
        fail(format!(
            "{} nicht gefunden",
            f.program().unwrap_or_else(|| f.name())
        ))
    })?;
    let bits = f.target_bits(info.bits_per_sample, opts.bits);
    let mut conv = if ch != in_spec.channels || rate != in_spec.sample_rate {
        Some(Converter::new(in_spec, AudioSpec::new(rate, ch)).map_err(|e| fail(e.to_string()))?)
    } else {
        None
    };
    // Dither nur, wenn Auflösung verloren geht (feinere/unbekannte Quelle oder Wandlung)
    let lossy_path = conv.is_some() || needs_dither(info.bits_per_sample, bits);
    let mut quant = Quantizer::new(bits, opts.dither && lossy_path);
    let total = info
        .duration
        .map(|d| d.as_secs_f64() * f64::from(in_spec.sample_rate))
        .filter(|t| *t > 0.0);
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir).map_err(|e| fail(format!("{}: {e}", dir.display())))?;
    }
    let part = part_path(out);
    let mut sink = Sink::open(f, engine, &opts.encoders, &part, (rate, ch, bits)).map_err(fail)?;
    let (mut buf, mut conv_out, mut scratch) = (Vec::new(), Vec::new(), Vec::new());
    let mut ints = Vec::new();
    let mut put = |sink: &mut Sink, x: &[f32]| {
        ints.clear();
        quant.run(x, &mut ints);
        sink.write(&ints, &mut scratch)
    };
    let mut frames = 0u64;
    let in_ch = usize::from(in_spec.channels.max(1));
    let result = (|| -> Result<(), JobError> {
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(JobError::Cancelled);
            }
            buf.clear();
            if !dec.decode_next(&mut buf).map_err(|e| fail(e.to_string()))? {
                break;
            }
            frames += (buf.len() / in_ch) as u64;
            match conv.as_mut() {
                Some(c) => {
                    conv_out.clear();
                    c.process(&buf, &mut conv_out)
                        .map_err(|e| fail(e.to_string()))?;
                    put(&mut sink, &conv_out).map_err(fail)?;
                }
                None => put(&mut sink, &buf).map_err(fail)?,
            }
            if let Some(t) = total {
                progress((frames as f64 / t).min(1.0) as f32);
            }
        }
        if let Some(c) = conv.as_mut() {
            conv_out.clear();
            c.flush(&mut conv_out).map_err(|e| fail(e.to_string()))?;
            put(&mut sink, &conv_out).map_err(fail)?;
        }
        Ok(())
    })();
    if let Err(e) = result {
        sink.abort();
        let _ = std::fs::remove_file(&part);
        return Err(e);
    }
    if let Err(e) = sink.finish() {
        let _ = std::fs::remove_file(&part);
        return Err(fail(e));
    }
    if let Err(e) = jam_tags::fileinfo::write_new(&part, tags, cover) {
        let _ = std::fs::remove_file(&part);
        return Err(fail(format!("Tags: {e}")));
    }
    if out.exists() {
        let _ = std::fs::remove_file(&part);
        return Err(fail(format!("{} existiert schon", out.display())));
    }
    std::fs::rename(&part, out).map_err(|e| {
        let _ = std::fs::remove_file(&part);
        fail(e.to_string())
    })?;
    progress(1.0);
    Ok(())
}
