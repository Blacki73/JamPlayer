//! Konverter mit selbst erzeugten Testtönen (X4). Tests mit externen Encodern überspringen
//! sich mit Hinweis, wenn das Programm fehlt (Pakete: siehe Containerfile).

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use jam_audio::FileDecoder;
use jam_convert::job::{self, Options};
use jam_convert::{Batch, Encoders, FileStatus, Format, Mp3Mode};
use jam_core::TrackId;
use jam_tags::fileinfo::{self, Cover, TagFields};

/// Eigener Ordner je Test, am Ende gelöscht.
struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        let d = std::env::temp_dir().join(format!("jam-conv-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Dir(d)
    }
    fn path(&self, f: &str) -> PathBuf {
        self.0.join(f)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Testton: Sinus je Kanal mit eigener Frequenz und etwas Rauschen in den unteren Bits.
fn sample(i: usize, c: usize, bits: u8) -> i32 {
    let f = 220.0 * (c + 1) as f64;
    let x = (i as f64 * f * 2.0 * std::f64::consts::PI / 44100.0).sin() * 0.6;
    let full = if bits == 24 { 8_388_607.0 } else { 32767.0 };
    // pseudozufällige kleinste Bits (verlustfreie Kodierung muss sie erhalten)
    let noise = ((i * 7919 + c * 104_729) % 13) as i32 - 6;
    (x * full) as i32 + noise
}

/// WAV mit eigenem kleinen Schreiber (unabhängig vom Konverter).
fn write_wav(path: &Path, rate: u32, channels: u16, bits: u8, frames: usize) {
    let bps = usize::from(bits / 8);
    let mut data = Vec::new();
    for i in 0..frames {
        for c in 0..usize::from(channels) {
            let v = sample(i, c, bits);
            data.extend_from_slice(&v.to_le_bytes()[..bps]);
        }
    }
    let block = channels * u16::from(bits / 8);
    let mut f = Vec::new();
    f.extend_from_slice(b"RIFF");
    f.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    f.extend_from_slice(b"WAVEfmt ");
    f.extend_from_slice(&16u32.to_le_bytes());
    f.extend_from_slice(&1u16.to_le_bytes());
    f.extend_from_slice(&channels.to_le_bytes());
    f.extend_from_slice(&rate.to_le_bytes());
    f.extend_from_slice(&(rate * u32::from(block)).to_le_bytes());
    f.extend_from_slice(&block.to_le_bytes());
    f.extend_from_slice(&u16::from(bits).to_le_bytes());
    f.extend_from_slice(b"data");
    f.extend_from_slice(&(data.len() as u32).to_le_bytes());
    f.extend_from_slice(&data);
    std::fs::write(path, f).unwrap();
}

fn tags(title: &str) -> TagFields {
    TagFields {
        title: title.into(),
        artist: "Testband".into(),
        album: "Töne/Klänge".into(),
        track: "4".into(),
        year: "2026".into(),
        genre: "Test".into(),
        ..TagFields::default()
    }
}

/// Kleines „Titelbild“ (nur Bytes mit PNG-Kopf; geprüft wird die Übernahme).
fn cover() -> Cover {
    let mut data = b"\x89PNG\r\n\x1a\n".to_vec();
    data.extend((0..200u8).collect::<Vec<_>>());
    Cover {
        mime: Some("image/png".into()),
        data,
    }
}

/// Testton mit Tags und Titelbild.
fn source(dir: &Dir, name: &str, channels: u16, bits: u8, secs: f32, title: &str) -> PathBuf {
    let p = dir.path(name);
    write_wav(&p, 44100, channels, bits, (44100.0 * secs) as usize);
    fileinfo::write_new(&p, &tags(title), Some(&cover())).unwrap();
    p
}

fn decode(p: &Path) -> (Vec<f32>, jam_core::AudioSpec) {
    let (mut d, _) = FileDecoder::open(p, TrackId(0)).unwrap();
    let mut v = Vec::new();
    while d.decode_next(&mut v).unwrap() {}
    (v, d.spec())
}

fn options(dir: &Dir, f: Format) -> Options {
    Options {
        format: f,
        template: "%Artist%/%Album%/%TrackNumber% - %Title%".into(),
        jobs: 2,
        ..Options::new(dir.path("ziel"))
    }
}

fn have(f: Format) -> bool {
    let ok = Encoders::detect().available(f);
    if !ok {
        eprintln!(
            "{} nicht gefunden (Paket {}) – übersprungen",
            f.program().unwrap_or("?"),
            f.package().unwrap_or("?")
        );
    }
    ok
}

/// Einen Lauf mit einer Datei; Ziel.
fn run_one(src: &Path, opts: Options) -> PathBuf {
    let files = Batch::start(vec![src.to_path_buf()], opts).wait();
    assert_eq!(files[0].status, FileStatus::Done, "{files:?}");
    files[0].output.clone().unwrap()
}

/// Tags und Titelbild wie in der Quelle; Dauer ± `tol`.
fn check_tags_and_duration(out: &Path, title: &str, secs: f32, tol: f32) {
    let i = fileinfo::read(out).unwrap();
    assert_eq!(i.tags.title, title, "{}", out.display());
    assert_eq!(i.tags.artist, "Testband");
    assert_eq!(i.tags.album, "Töne/Klänge");
    assert_eq!(i.tags.track.split('/').next(), Some("4"));
    assert_eq!(i.tags.genre, "Test");
    let c = i.cover.expect("Titelbild");
    assert_eq!(c.data, cover().data);
    let d = i.duration.expect("Dauer").as_secs_f32();
    assert!(
        (d - secs).abs() <= tol,
        "{}: Dauer {d} statt {secs}",
        out.display()
    );
}

/// WAV → FLAC → dekodiert: bitgleiche Samples (16 und 24 bit), Tags, Titelbild, Name nach
/// Vorlage (`/` im Album ersetzt).
#[test]
fn flac_round_trip_is_bit_exact() {
    let f = Format::Flac { level: 8 };
    if !have(f) {
        return;
    }
    let dir = Dir::new("flac");
    for (bits, ch) in [(16u8, 2u16), (24, 1), (16, 6)] {
        let title = format!("Ton {bits} {ch}");
        let src = source(&dir, &format!("q{bits}-{ch}.wav"), ch, bits, 1.5, &title);
        let out = run_one(&src, options(&dir, f));
        assert_eq!(
            out,
            dir.path(&format!("ziel/Testband/Töne_Klänge/04 - {title}.flac"))
        );
        let (a, sa) = decode(&src);
        let (b, sb) = decode(&out);
        assert_eq!(sa, sb);
        assert_eq!(a.len(), b.len());
        assert!(a == b, "Samples verschieden ({bits} bit, {ch} Kanäle)");
        check_tags_and_duration(&out, &title, 1.5, 0.01);
        let info = fileinfo::read(&out).unwrap();
        assert_eq!(info.bit_depth, Some(bits));
    }
}

/// Eigener WAV-Schreiber: 16 bit bitgleich, 24 bit aus 16 bit ebenso (nur breiter).
#[test]
fn wav_round_trip() {
    let dir = Dir::new("wav");
    let src = source(&dir, "q.wav", 2, 16, 0.5, "W");
    for bits in [16u8, 24] {
        let out = run_one(&src, options(&dir, Format::Wav { bits }));
        let (a, _) = decode(&src);
        let (b, _) = decode(&out);
        assert!(a == b, "{bits} bit");
        check_tags_and_duration(&out, "W", 0.5, 0.01);
    }
    // zweiter Lauf: „ (2)“
    let out = dir.path("ziel/Testband/Töne_Klänge/04 - W (2).wav");
    assert!(out.exists(), "Namenskonflikt nicht aufgelöst");
}

/// Ogg Vorbis, MP3 (CBR und VBR, Mono und 6 Kanäle → Stereo), Opus: Dauer und Tags.
#[test]
fn lossy_formats_keep_duration_and_tags() {
    let dir = Dir::new("lossy");
    let st = source(&dir, "st.wav", 2, 16, 2.0, "Stereo");
    let mono = source(&dir, "mono.wav", 1, 16, 2.0, "Mono");
    let six = source(&dir, "six.wav", 6, 16, 2.0, "Sechs");
    for (f, src, title) in [
        (Format::Vorbis { quality: 3 }, &st, "Stereo"),
        (Format::Mp3(Mp3Mode::Cbr(192)), &st, "Stereo"),
        (Format::Mp3(Mp3Mode::Vbr(4)), &mono, "Mono"),
        (Format::Mp3(Mp3Mode::Vbr(4)), &six, "Sechs"),
        (Format::Opus { kbps: 96 }, &st, "Stereo"),
    ] {
        if !have(f) {
            continue;
        }
        let out = run_one(src, options(&dir, f));
        assert_eq!(out.extension().unwrap(), f.extension());
        check_tags_and_duration(&out, title, 2.0, 0.08);
        let i = fileinfo::read(&out).unwrap();
        let want = if title == "Mono" { 1 } else { 2 };
        assert_eq!(i.channels, Some(want), "{}", out.display());
        if matches!(f, Format::Vorbis { .. } | Format::Mp3(_)) {
            // die Engine dekodiert sie wieder
            let (s, spec) = decode(&out);
            let secs = s.len() as f32 / f32::from(spec.channels) / spec.sample_rate as f32;
            assert!((secs - 2.0).abs() < 0.08, "{}: {secs}", out.display());
        }
    }
}

/// Abtastrate 44,1 → 48 kHz mit dem Resampler der Engine: Dauer bleibt.
#[test]
fn resample_to_48k() {
    let dir = Dir::new("rate");
    let src = source(&dir, "q.wav", 2, 16, 1.0, "R");
    let out = run_one(
        &src,
        Options {
            sample_rate: Some(48000),
            ..options(&dir, Format::Wav { bits: 16 })
        },
    );
    let (s, spec) = decode(&out);
    assert_eq!(spec.sample_rate, 48000);
    let frames = s.len() / 2;
    assert!(frames.abs_diff(48000) <= 2, "{frames} Frames");
}

/// Mehrere Dateien parallel: gleiche Tags → „ (2)“, „ (3)“; vorhandene Datei bleibt; fehlende
/// Quelle und fehlender Encoder in der Fehlerliste; Fortschritt am Ende 1.
#[test]
fn batch_names_conflicts_and_errors() {
    let dir = Dir::new("batch");
    let srcs: Vec<_> = (0..4)
        .map(|k| source(&dir, &format!("{k}.wav"), 1, 16, 0.3, "Gleich"))
        .collect();
    let target = dir.path("ziel/Testband/Töne_Klänge");
    std::fs::create_dir_all(&target).unwrap();
    std::fs::write(target.join("04 - Gleich.wav"), b"alt").unwrap();
    let mut all = srcs.clone();
    all.push(dir.path("fehlt.wav"));
    let b = Batch::start(
        all,
        Options {
            jobs: 4,
            ..options(&dir, Format::Wav { bits: 16 })
        },
    );
    let files = b.wait();
    let mut names: Vec<String> = files
        .iter()
        .filter_map(|f| f.output.as_ref())
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            "04 - Gleich (2).wav",
            "04 - Gleich (3).wav",
            "04 - Gleich (4).wav",
            "04 - Gleich (5).wav"
        ]
    );
    assert_eq!(
        std::fs::read(target.join("04 - Gleich.wav")).unwrap(),
        b"alt"
    );
    assert!(matches!(files[4].status, FileStatus::Failed(_)));
    assert!(files[..4].iter().all(|f| f.status == FileStatus::Done));
    // Encoder fehlt
    let b = Batch::start(
        vec![srcs[0].clone()],
        Options {
            encoders: Encoders::only(&[]),
            ..options(&dir, Format::Flac { level: 5 })
        },
    );
    while !b.finished() {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!((b.progress() - 1.0).abs() < 1e-6);
    let e = b.errors();
    assert_eq!(e.len(), 1);
    assert!(e[0].1.contains("flac nicht gefunden"), "{}", e[0].1);
    assert!(b.outputs().is_empty());
}

/// Abbrechen: laufende Encoder enden, keine halben Dateien, wartende Dateien „abgebrochen“.
#[test]
fn cancel_leaves_nothing() {
    let f = Format::Flac { level: 8 };
    let f = if have(f) { f } else { Format::Wav { bits: 24 } };
    let dir = Dir::new("cancel");
    let srcs: Vec<_> = (0..3)
        .map(|k| source(&dir, &format!("{k}.wav"), 2, 16, 60.0, &format!("Lang {k}")))
        .collect();
    let b = Batch::start(
        srcs,
        Options {
            jobs: 1,
            ..options(&dir, f)
        },
    );
    // warten, bis der erste läuft
    for _ in 0..500 {
        if b.files()[0].progress > 0.0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    b.cancel();
    let files = b.wait();
    assert_eq!(files[0].status, FileStatus::Cancelled, "{files:?}");
    assert!(files[1..].iter().all(|f| f.status == FileStatus::Cancelled));
    let left: Vec<_> = walk(&dir.path("ziel"));
    assert!(left.is_empty(), "übrig: {left:?}");
}

/// Dateien unter `d` (rekursiv).
fn walk(d: &Path) -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Ok(rd) = std::fs::read_dir(d) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                v.extend(walk(&p));
            } else {
                v.push(p);
            }
        }
    }
    v
}

/// Ein Auftrag direkt (ohne Batch) mit Fortschritt.
#[test]
fn single_job_reports_progress() {
    let dir = Dir::new("job");
    let src = source(&dir, "q.wav", 2, 16, 1.0, "P");
    let out = dir.path("aus/p.wav");
    let mut seen = Vec::new();
    let opts = options(&dir, Format::Wav { bits: 16 });
    let (t, c) = job::source_tags(&src);
    job::convert(
        &src,
        &out,
        &opts,
        &t,
        c.as_ref(),
        &mut |p| seen.push(p),
        &AtomicBool::new(false),
    )
    .unwrap();
    assert!(seen.len() > 2);
    assert!(seen.windows(2).all(|w| w[0] <= w[1]));
    assert_eq!(seen.last(), Some(&1.0));
    assert!(!job::part_path(&out).exists());
}

/// F2: WavPack, TTA und Monkey's Audio als Quelle (mit APEv2-Tags und Titelbild) → WAV
/// bitgleich, Tags und Titelbild übernommen. Ohne `wavpack`/`ttaenc`/`mac` übersprungen.
#[test]
fn lossless_sources_convert_to_wav() {
    let dir = Dir::new("lossless");
    let wav = dir.path("q.wav");
    write_wav(&wav, 44100, 2, 16, 44100);
    let s = |p: &Path| p.to_str().unwrap().to_owned();
    let encoders: [(&str, &str, Vec<String>); 3] = [
        (
            "wavpack",
            "wv",
            vec![
                "-q".into(),
                "-y".into(),
                s(&wav),
                "-o".into(),
                s(&dir.path("q.wv")),
            ],
        ),
        (
            "ttaenc",
            "tta",
            vec!["-e".into(), s(&wav), "-o".into(), s(&dir.path("q.tta"))],
        ),
        (
            "mac",
            "ape",
            vec![s(&wav), s(&dir.path("q.ape")), "-c2000".into()],
        ),
    ];
    let (want, _) = decode(&wav);
    for (tool, ext, args) in encoders {
        let ok = std::process::Command::new(tool)
            .args(&args)
            .output()
            .is_ok_and(|o| o.status.success());
        if !ok {
            eprintln!("{tool} nicht gefunden – übersprungen (siehe Containerfile)");
            continue;
        }
        let src = dir.path(&format!("q.{ext}"));
        let title = format!("Quelle {ext}");
        fileinfo::write_new(&src, &tags(&title), Some(&cover())).unwrap();
        let out = run_one(&src, options(&dir, Format::Wav { bits: 16 }));
        let (got, _) = decode(&out);
        assert!(got == want, "{ext}: Samples verschieden");
        check_tags_and_duration(&out, &title, 1.0, 0.01);
    }
}

/// F3/F4: Musepack (mit APEv2-Tags und Titelbild), AC-3, DTS und Opus (48 kHz) als Quelle →
/// WAV mit den Samples des Dekoders (auf 16 Bit gerundet). Ohne `mpcenc`/`ffmpeg`/`opusenc`
/// übersprungen.
#[test]
fn lossy_sources_convert_to_wav() {
    let dir = Dir::new("lossysrc");
    let wav = dir.path("q.wav");
    write_wav(&wav, 44100, 2, 16, 44100);
    let s = |p: &Path| p.to_str().unwrap().to_owned();
    let ff = |codec: &[&str], out: &str| -> Vec<String> {
        let mut a: Vec<String> = ["-hide_banner", "-loglevel", "error", "-y", "-i"]
            .iter()
            .map(|x| x.to_string())
            .collect();
        a.push(s(&wav));
        a.extend(codec.iter().map(|x| x.to_string()));
        a.push(s(&dir.path(out)));
        a
    };
    let encoders: [(&str, &str, Vec<String>); 4] = [
        (
            "opusenc",
            "opus",
            vec!["--quiet".into(), s(&wav), s(&dir.path("q.opus"))],
        ),
        (
            "mpcenc",
            "mpc",
            vec![
                "--silent".into(),
                "--overwrite".into(),
                s(&wav),
                s(&dir.path("q.mpc")),
            ],
        ),
        ("ffmpeg", "ac3", ff(&["-c:a", "ac3"], "q.ac3")),
        (
            "ffmpeg",
            "dts",
            ff(&["-strict", "-2", "-c:a", "dca"], "q.dts"),
        ),
    ];
    for (tool, ext, args) in encoders {
        let ok = std::process::Command::new(tool)
            .args(&args)
            .output()
            .is_ok_and(|o| o.status.success());
        if !ok {
            eprintln!("{tool} nicht gefunden – übersprungen (siehe Containerfile)");
            continue;
        }
        let src = dir.path(&format!("q.{ext}"));
        let (want, spec) = decode(&src);
        let out = if ext == "mpc" {
            let title = format!("Quelle {ext}");
            fileinfo::write_new(&src, &tags(&title), Some(&cover())).unwrap();
            let out = run_one(&src, options(&dir, Format::Wav { bits: 16 }));
            check_tags_and_duration(&out, &title, 1.0, 0.001);
            out
        } else {
            run_one(&src, options(&dir, Format::Wav { bits: 16 }))
        };
        let (got, ospec) = decode(&out);
        assert_eq!(ospec, spec, "{ext}");
        assert_eq!(got.len(), want.len(), "{ext}: Länge");
        let err = got
            .iter()
            .zip(&want)
            .fold(0.0f32, |m, (a, b)| m.max((a - b).abs()));
        assert!(err <= 1.0 / 32768.0 + 1e-6, "{ext}: Abweichung {err}");
    }
}
