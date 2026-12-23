//! Konverter mit selbst erzeugten Testtönen (X4; eingebaute Encoder F5). Tests mit externen
//! Encodern oder Prüfprogrammen (`flac -t`, `wvunpack -v`) überspringen sich mit Hinweis, wenn
//! das Programm fehlt (Pakete: siehe Containerfile).

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use jam_audio::FileDecoder;
use jam_convert::job::{self, Options};
use jam_convert::{Batch, Encoders, Engine, FileStatus, Format, Mp3Mode};
use jam_core::TrackId;
use jam_tags::fileinfo::{self, Cover, TagFields};

#[path = "../../jam-audio/tests/synth/mod.rs"]
mod synth;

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

/// WAV 16 bit ohne Dither (F5: Dither ist Vorgabe; Vergleich hier nur mit Rundung).
fn plain(dir: &Dir) -> Options {
    Options {
        dither: false,
        ..options(dir, Format::Wav { bits: 16 })
    }
}

fn have(f: Format) -> bool {
    let ok = Encoders::detect().engine(f, true).is_some();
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

/// Ist das Prüfprogramm `prog` da? Sonst Hinweis.
fn tool(prog: &str, pkg: &str) -> bool {
    let ok = Command::new(prog).arg("--version").output().is_ok();
    if !ok {
        eprintln!("{prog} nicht gefunden (Paket {pkg}) – Gegenprobe übersprungen");
    }
    ok
}

/// Rohes PCM der Quelle (Little Endian, wie im WAV).
fn raw_pcm(channels: u16, bits: u8, frames: usize) -> Vec<u8> {
    let bps = usize::from(bits / 8);
    let mut v = Vec::new();
    for i in 0..frames {
        for c in 0..usize::from(channels) {
            v.extend_from_slice(&sample(i, c, bits).to_le_bytes()[..bps]);
        }
    }
    v
}

/// Eingebauter FLAC-Encoder (F5): WAV → FLAC → Dekoder bitgleich (16/24 bit, Mono bis
/// 6 Kanäle, Stufen 0, 5, 8), Tags und Titelbild, Name nach Vorlage (`/` im Album ersetzt).
/// Gegenprobe mit dem Referenz-Werkzeug: `flac -t` prüft (auch MD5), `flac -d` liefert
/// dieselben Bytes wie die Quelle.
#[test]
fn builtin_flac_round_trip_is_bit_exact() {
    let dir = Dir::new("bflac");
    let check = tool("flac", "flac");
    for (bits, ch, level) in [(16u8, 2u16, 5u8), (24, 1, 8), (16, 6, 0), (24, 2, 3)] {
        let f = Format::Flac { level };
        assert_eq!(Encoders::only(&[]).engine(f, false), Some(Engine::Builtin));
        let title = format!("Ton {bits} {ch}");
        let src = source(&dir, &format!("q{bits}-{ch}.wav"), ch, bits, 1.5, &title);
        let out = run_one(
            &src,
            Options {
                encoders: Encoders::only(&[]),
                ..options(&dir, f)
            },
        );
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
        if check {
            let t = Command::new("flac").args(["-t", "-s"]).arg(&out).status();
            assert!(t.unwrap().success(), "flac -t: {}", out.display());
            let d = Command::new("flac")
                .args([
                    "-d",
                    "-s",
                    "-c",
                    "--force-raw-format",
                    "--endian=little",
                    "--sign=signed",
                ])
                .arg(&out)
                .output()
                .unwrap();
            assert!(d.status.success(), "flac -d: {}", out.display());
            assert!(
                d.stdout == raw_pcm(ch, bits, (44100.0 * 1.5) as usize),
                "flac -d: andere Bytes ({bits} bit, {ch} Kanäle)"
            );
        }
    }
}

/// Externer FLAC-Encoder (`flac`, wählbar): WAV → FLAC → dekodiert bitgleich, Tags, Titelbild.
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
        let out = run_one(
            &src,
            Options {
                external: true,
                ..options(&dir, f)
            },
        );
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
    // externer Encoder gewählt, fehlt aber
    let b = Batch::start(
        vec![srcs[0].clone()],
        Options {
            encoders: Encoders::only(&[]),
            external: true,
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
            let out = run_one(&src, plain(&dir));
            check_tags_and_duration(&out, &title, 1.0, 0.001);
            out
        } else {
            run_one(&src, plain(&dir))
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

/// Eigene Schreiber für WAV und AIFF (F5): 16- und 24-bit-Quellen kommen in derselben
/// Bit-Tiefe bitgleich zurück, 16 bit in 24 bit ebenfalls; Tags (AIFF: ID3v2-Chunk) und
/// Titelbild übernommen; Mehrkanal.
#[test]
fn wav_and_aiff_round_trip_bit_exact() {
    let dir = Dir::new("aiff");
    for (sbits, ch) in [(16u8, 2u16), (24, 1), (24, 6)] {
        let title = format!("A {sbits} {ch}");
        let src = source(&dir, &format!("q{sbits}-{ch}.wav"), ch, sbits, 0.7, &title);
        let (a, sa) = decode(&src);
        for f in [
            Format::Aiff { bits: sbits },
            Format::Aiff { bits: 24 },
            Format::Wav { bits: sbits },
        ] {
            let out = run_one(&src, options(&dir, f));
            assert_eq!(out.extension().unwrap(), f.extension());
            let (b, sb) = decode(&out);
            assert_eq!(sa, sb, "{}", out.display());
            assert!(a == b, "Samples verschieden: {}", out.display());
            check_tags_and_duration(&out, &title, 0.7, 0.01);
            let i = fileinfo::read(&out).unwrap();
            assert_eq!(i.bit_depth, Some(f.bits(None)), "{}", out.display());
        }
    }
    // AIFF-Kopf: FORM … AIFF, COMM zuerst
    let any = walk(&dir.path("ziel"))
        .into_iter()
        .find(|p| p.extension().is_some_and(|e| e == "aiff"))
        .unwrap();
    let d = std::fs::read(&any).unwrap();
    assert_eq!(&d[..4], b"FORM");
    assert_eq!(&d[8..16], b"AIFFCOMM");
}

/// Eingebauter WavPack-Encoder (F5, verlustfrei): bitgleich (16/24 bit, Mono bis 6 Kanäle,
/// alle vier Stufen), Länge im Kopf (Dauer), APEv2-Tags und Titelbild; Gegenprobe
/// `wvunpack -v` (prüft die Blöcke) und `wvunpack -r` (dieselben Bytes). Extern (`wavpack`)
/// ebenso bitgleich.
#[test]
fn wavpack_round_trip_is_bit_exact() {
    let dir = Dir::new("wv");
    let check = tool("wvunpack", "wavpack");
    let ext = have(Format::WavPack { level: 1 });
    for (bits, ch, level) in [(16u8, 2u16, 1u8), (24, 1, 2), (16, 6, 0), (16, 2, 3)] {
        let title = format!("W {bits} {ch} {level}");
        let src = source(
            &dir,
            &format!("q{bits}-{ch}-{level}.wav"),
            ch,
            bits,
            1.2,
            &title,
        );
        let (a, sa) = decode(&src);
        for external in [false, true] {
            if external && !ext {
                continue;
            }
            let f = Format::WavPack { level };
            let out = run_one(
                &src,
                Options {
                    external,
                    ..options(&dir, f)
                },
            );
            assert_eq!(out.extension().unwrap(), "wv");
            let (b, sb) = decode(&out);
            assert_eq!(sa, sb, "{}", out.display());
            assert!(a == b, "Samples verschieden: {}", out.display());
            check_tags_and_duration(&out, &title, 1.2, 0.01);
            if check && !external {
                let v = Command::new("wvunpack")
                    .args(["-q", "-v"])
                    .arg(&out)
                    .status();
                assert!(v.unwrap().success(), "wvunpack -v: {}", out.display());
                let raw = dir.path("roh.pcm");
                let _ = std::fs::remove_file(&raw);
                let r = Command::new("wvunpack")
                    .args(["-q", "-y", "-r"])
                    .arg(&out)
                    .arg("-o")
                    .arg(&raw)
                    .status();
                assert!(r.unwrap().success(), "wvunpack -r: {}", out.display());
                assert!(
                    std::fs::read(&raw).unwrap() == raw_pcm(ch, bits, (44100.0 * 1.2) as usize),
                    "wvunpack: andere Bytes ({bits} bit, {ch} Kanäle)"
                );
            }
        }
    }
}

/// Monkey's Audio nur extern (`mac` bekommt WAV mit offener Länge): bitgleich, Tags.
#[test]
fn ape_external_round_trip() {
    let f = Format::Ape { level: 2 };
    assert!(!f.has_builtin());
    if !have(f) {
        return;
    }
    let dir = Dir::new("apeout");
    for (bits, ch) in [(16u8, 2u16), (24, 1)] {
        let title = format!("M {bits} {ch}");
        let src = source(&dir, &format!("q{bits}-{ch}.wav"), ch, bits, 1.0, &title);
        let out = run_one(&src, options(&dir, f));
        let (a, _) = decode(&src);
        let (b, _) = decode(&out);
        assert!(a == b, "Samples verschieden ({bits} bit)");
        check_tags_and_duration(&out, &title, 1.0, 0.01);
    }
}

/// Bit-Tiefe und Dither (F5): 24 → 16 bit ohne Dither = gerundet; mit Dither höchstens
/// 1 LSB daneben, aber nicht überall gleich; 16-bit-Quelle bleibt auch mit Dither bitgleich;
/// „24 bit“ hebt eine 16-bit-Quelle an.
#[test]
fn depth_and_dither() {
    let dir = Dir::new("dither");
    let src = source(&dir, "q24.wav", 2, 24, 0.5, "D");
    let (a, _) = decode(&src);
    let rounded: Vec<f32> = a
        .iter()
        .map(|x| ((f64::from(*x) * 32768.0).round().clamp(-32768.0, 32767.0) / 32768.0) as f32)
        .collect();
    let flac = Format::Flac { level: 5 };
    let plain = run_one(
        &src,
        Options {
            bits: 16,
            dither: false,
            ..options(&dir, flac)
        },
    );
    let (b, _) = decode(&plain);
    assert!(b == rounded, "ohne Dither nicht gerundet");
    assert_eq!(fileinfo::read(&plain).unwrap().bit_depth, Some(16));
    let dithered = run_one(
        &src,
        Options {
            bits: 16,
            dither: true,
            ..options(&dir, flac)
        },
    );
    let (c, _) = decode(&dithered);
    let lsb = |x: f32, y: f32| ((f64::from(x) - f64::from(y)) * 32768.0).abs();
    assert!(c.iter().zip(&a).all(|(x, y)| lsb(*x, *y) <= 1.5));
    assert!(c.iter().zip(&rounded).any(|(x, y)| x != y), "kein Dither");
    // 16-bit-Quelle: Dither ändert nichts
    let src16 = source(&dir, "q16.wav", 2, 16, 0.5, "E");
    let out = run_one(
        &src16,
        Options {
            dither: true,
            ..options(&dir, Format::WavPack { level: 0 })
        },
    );
    assert!(decode(&out).0 == decode(&src16).0);
    // 24 bit aus 16 bit
    let out = run_one(
        &src16,
        Options {
            bits: 24,
            ..options(&dir, flac)
        },
    );
    assert_eq!(fileinfo::read(&out).unwrap().bit_depth, Some(24));
    assert!(decode(&out).0 == decode(&src16).0);
}

/// Abbruch mitten im eingebauten Encoder (F5): während der Arbeit liegt nur `ZIEL.part`;
/// danach bleibt nichts liegen, das Ziel entsteht nicht.
#[test]
fn cancel_builtin_removes_part() {
    let dir = Dir::new("bcancel");
    let src = source(&dir, "lang.wav", 2, 16, 30.0, "Lang");
    for f in [
        Format::Flac { level: 8 },
        Format::WavPack { level: 3 },
        Format::Aiff { bits: 16 },
    ] {
        let out = dir.path(&format!("aus/x.{}", f.extension()));
        let part = job::part_path(&out);
        assert!(part.to_string_lossy().ends_with(".part"));
        let cancel = AtomicBool::new(false);
        let mut saw_part = false;
        let opts = options(&dir, f);
        let (t, c) = job::source_tags(&src);
        let r = job::convert(
            &src,
            &out,
            &opts,
            &t,
            c.as_ref(),
            &mut |p| {
                if p > 0.05 && !cancel.load(Ordering::Relaxed) {
                    saw_part = part.exists();
                    cancel.store(true, Ordering::Relaxed);
                }
            },
            &cancel,
        );
        assert_eq!(r, Err(job::JobError::Cancelled), "{}", f.name());
        assert!(
            saw_part,
            "{}: keine .part-Datei während der Arbeit",
            f.name()
        );
        assert!(!part.exists(), "{}: .part übrig", f.name());
        assert!(!out.exists());
    }
}

/// F2/F3: Musterquellen der neuen Formate als Quelle sind in eigenen Tests; F4 (F5 geprüft):
/// DSD (DSF), Tracker-Modul (MOD, XM) und MIDI (nur mit SoundFont) → FLAC eingebaut: Länge
/// und Pegel plausibel, Titel aus den Tags der Quelle; MIDI ohne SoundFont scheitert mit
/// Meldung.
#[test]
fn dsd_module_midi_sources_convert() {
    use jam_audio::formats::{set_options, FormatOptions};
    let dir = Dir::new("f4src");
    let dsf = dir.path("ton.dsf");
    synth::write_dsf(
        &dsf,
        &synth::dsd_bits(1.0),
        &synth::id3("DSD-Ton", "Testband"),
    );
    let m = dir.path("lied.mod");
    std::fs::write(&m, synth::build_mod(false)).unwrap();
    let xm = dir.path("lied.xm");
    std::fs::write(&xm, synth::build_xm()).unwrap();
    let mid = dir.path("lied.mid");
    std::fs::write(&mid, synth::build_mid(100)).unwrap();
    let sf2 = dir.path("mini.sf2");
    std::fs::write(&sf2, synth::build_sf2()).unwrap();
    let flac = Format::Flac { level: 5 };
    let opts = || Options {
        template: "%FileName%".into(),
        ..options(&dir, flac)
    };
    // ohne SoundFont: Fehler mit Meldung
    set_options(FormatOptions::default());
    let files = Batch::start(vec![mid.clone()], opts()).wait();
    assert!(
        matches!(&files[0].status, FileStatus::Failed(m) if m.contains("SoundFont")),
        "{files:?}"
    );
    set_options(FormatOptions {
        soundfont: Some(sf2.clone()),
        ..FormatOptions::default()
    });
    for (src, secs, tol) in [
        (&dsf, 1.0, 0.02),
        (&m, 1.92, 0.05),
        (&xm, 1.92, 0.05),
        (&mid, 3.0, 0.05),
    ] {
        let out = run_one(src, opts());
        assert_eq!(out.extension().unwrap(), "flac");
        let (s, spec) = decode(&out);
        let got = s.len() as f32 / f32::from(spec.channels) / spec.sample_rate as f32;
        assert!(
            (got - secs).abs() <= tol,
            "{}: {got} s statt {secs}",
            src.display()
        );
        let peak = s.iter().fold(0f32, |p, x| p.max(x.abs()));
        assert!(peak > 0.05, "{}: still ({peak})", src.display());
        let i = fileinfo::read(&out).unwrap();
        assert_eq!(i.bit_depth, Some(16), "{}", src.display());
        if src == &dsf {
            assert_eq!(i.tags.title, "DSD-Ton");
            assert_eq!(spec.sample_rate, 88200);
        }
    }
    set_options(FormatOptions::default());
}
