//! Verlustfreie Formate (F2): WavPack, TTA, Monkey's Audio mit selbst erzeugten Dateien
//! (eigene WAVs, kodiert mit `wavpack`, `ttaenc`, `mac`). Laufen über `make test-formats`
//! (Encoder: siehe Containerfile).

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use jam_audio::{render_until_finished, AudioError, FileDecoder, Player};
use jam_core::{AudioSpec, TrackId};
use jam_tags::fileinfo::{self, Cover, TagFields};

struct TempDir(PathBuf);
impl TempDir {
    fn new(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("jam-ll-{}-{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Self(p)
    }
    fn path(&self, f: &str) -> PathBuf {
        self.0.join(f)
    }
}
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Beschreibung eines Testsignals.
#[derive(Clone, Copy)]
struct Src {
    rate: u32,
    ch: u16,
    bits: u16,
    float: bool,
    frames: usize,
    /// Versatz in Frames (Fortsetzung für Gapless)
    offset: usize,
}

const S16: Src = Src {
    rate: 44_100,
    ch: 2,
    bits: 16,
    float: false,
    frames: 30_000,
    offset: 0,
};

impl Src {
    fn with(self, ch: u16, bits: u16, float: bool) -> Src {
        Src {
            ch,
            bits,
            float,
            ..self
        }
    }
    fn len(self, frames: usize) -> Src {
        Src { frames, ..self }
    }
    fn spec(self) -> AudioSpec {
        AudioSpec::new(self.rate, self.ch)
    }

    /// Samples (Ganzzahl; bei Float das Bitmuster), verschachtelt.
    fn samples(self) -> Vec<i32> {
        let mut out = Vec::with_capacity(self.frames * usize::from(self.ch));
        for i in self.offset..self.offset + self.frames {
            for c in 0..usize::from(self.ch) {
                let f = 220.0 * (c + 1) as f64;
                let x =
                    (i as f64 * f * 2.0 * std::f64::consts::PI / f64::from(self.rate)).sin() * 0.6;
                // pseudozufällige kleinste Bits
                let noise = ((i * 7919 + c * 104_729) % 13) as i32 - 6;
                let v = if self.float {
                    (x as f32 + noise as f32 * 1e-5).to_bits() as i32
                } else {
                    let full = ((1i64 << (self.bits - 1)) - 1) as f64;
                    ((x * full) as i64 + i64::from(noise)).clamp(-full as i64 - 1, full as i64)
                        as i32
                };
                out.push(v);
            }
        }
        out
    }

    /// Erwartete Ausgabe des Dekoders.
    fn expected(self) -> Vec<f32> {
        let scale = 1.0 / (1u64 << (self.bits - 1)) as f32;
        self.samples()
            .into_iter()
            .map(|s| {
                if self.float {
                    f32::from_bits(s as u32)
                } else {
                    s as f32 * scale
                }
            })
            .collect()
    }

    fn write_wav(self, path: &Path) {
        let bps = usize::from(self.bits / 8);
        let mut data = Vec::new();
        for s in self.samples() {
            if bps == 1 {
                data.push((s + 128) as u8);
            } else {
                data.extend_from_slice(&s.to_le_bytes()[..bps]);
            }
        }
        let block = self.ch * (self.bits / 8);
        let ext = self.ch > 2 || self.bits > 16 || self.float;
        let mut fmt = Vec::new();
        fmt.extend_from_slice(&(if ext { 0xFFFEu16 } else { 1 }).to_le_bytes());
        fmt.extend_from_slice(&self.ch.to_le_bytes());
        fmt.extend_from_slice(&self.rate.to_le_bytes());
        fmt.extend_from_slice(&(self.rate * u32::from(block)).to_le_bytes());
        fmt.extend_from_slice(&block.to_le_bytes());
        fmt.extend_from_slice(&self.bits.to_le_bytes());
        if ext {
            let mask: u32 = match self.ch {
                1 => 4,
                2 => 3,
                6 => 0x3F,
                _ => 0,
            };
            fmt.extend_from_slice(&22u16.to_le_bytes());
            fmt.extend_from_slice(&self.bits.to_le_bytes());
            fmt.extend_from_slice(&mask.to_le_bytes());
            fmt.extend_from_slice(&(if self.float { 3u16 } else { 1 }).to_le_bytes());
            fmt.extend_from_slice(b"\x00\x00\x00\x00\x10\x00\x80\x00\x00\xaa\x00\x38\x9b\x71");
        }
        let mut f = Vec::new();
        f.extend_from_slice(b"RIFF");
        let riff = 4 + 8 + fmt.len() + 8 + data.len() + (data.len() & 1);
        f.extend_from_slice(&(riff as u32).to_le_bytes());
        f.extend_from_slice(b"WAVEfmt ");
        f.extend_from_slice(&(fmt.len() as u32).to_le_bytes());
        f.extend_from_slice(&fmt);
        f.extend_from_slice(b"data");
        f.extend_from_slice(&(data.len() as u32).to_le_bytes());
        f.extend_from_slice(&data);
        if data.len() % 2 == 1 {
            f.push(0);
        }
        std::fs::write(path, f).unwrap();
    }
}

fn run(tool: &str, args: &[&str]) {
    let st = Command::new(tool)
        .args(args)
        .output()
        .unwrap_or_else(|e| panic!("{tool} nicht ausführbar ({e}) – siehe Containerfile"));
    assert!(
        st.status.success(),
        "{tool} {args:?}: {}{}",
        String::from_utf8_lossy(&st.stdout),
        String::from_utf8_lossy(&st.stderr)
    );
}

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

/// `wavpack` mit Zusatzargumenten; Ausgabe `<wav>.<name>.wv`.
fn to_wv(wav: &Path, name: &str, args: &[&str]) -> PathBuf {
    let out = wav.with_extension(format!("{name}.wv"));
    let mut a = vec!["-q", "-y"];
    a.extend_from_slice(args);
    a.extend_from_slice(&[s(wav), "-o", s(&out)]);
    run("wavpack", &a);
    out
}

fn to_tta(wav: &Path) -> PathBuf {
    let out = wav.with_extension("tta");
    run("ttaenc", &["-e", s(wav), "-o", s(&out)]);
    out
}

fn to_ape(wav: &Path, level: u32) -> PathBuf {
    let out = wav.with_extension(format!("c{level}.ape"));
    run("mac", &[s(wav), s(&out), &format!("-c{level}")]);
    out
}

fn open(p: &Path) -> std::result::Result<(FileDecoder, jam_core::TrackInfo), AudioError> {
    FileDecoder::open(p, TrackId(1))
}

fn decode_all(p: &Path) -> Vec<f32> {
    let (mut d, _) = open(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
    let mut out = Vec::new();
    while d.decode_next(&mut out).unwrap() {}
    out
}

/// Bitgleich zum Quell-WAV, dazu Kopfdaten und Dauer.
fn check_exact(p: &Path, src: Src) {
    let (_, info) = open(p).unwrap();
    assert_eq!(info.source_spec, src.spec(), "{}", p.display());
    assert_eq!(
        info.bits_per_sample,
        Some(u32::from(src.bits)),
        "{}",
        p.display()
    );
    assert_eq!(
        info.duration,
        Some(src.spec().duration_of_frames(src.frames as u64))
    );
    let got = decode_all(p);
    let want = src.expected();
    assert_eq!(got.len(), want.len(), "{}: Länge", p.display());
    let diff = got.iter().zip(&want).position(|(a, b)| a != b);
    assert_eq!(diff, None, "{}: Abweichung ab Sample {diff:?}", p.display());
}

fn sources() -> Vec<(&'static str, Src)> {
    vec![
        ("s16", S16),
        ("m8", S16.with(1, 8, false).len(20_000)),
        ("c6", S16.with(6, 24, false).len(12_000)),
        (
            "s32",
            Src {
                rate: 96_000,
                ..S16.with(2, 32, false).len(20_000)
            },
        ),
        ("f32", S16.with(2, 32, true).len(20_000)),
    ]
}

#[test]
#[ignore = "benötigt wavpack: make test-formats"]
fn wavpack_is_bit_exact() {
    let dir = TempDir::new("wv");
    for (name, src) in sources() {
        let wav = dir.path(&format!("{name}.wav"));
        src.write_wav(&wav);
        check_exact(&to_wv(&wav, "n", &[]), src);
        check_exact(&to_wv(&wav, "hx", &["-hh", "-x6"]), src);
        check_exact(&to_wv(&wav, "f", &["-f"]), src);
        // Hybrid mit Korrekturdatei: verlustfrei
        let hy = to_wv(&wav, "hy", &["-b320", "-c"]);
        assert!(hy.with_extension("wvc").is_file());
        check_exact(&hy, src);
        // ohne .wvc: verlustbehaftet, aber volle Länge und nah am Original
        std::fs::remove_file(hy.with_extension("wvc")).unwrap();
        let lossy = decode_all(&hy);
        let want = src.expected();
        assert_eq!(lossy.len(), want.len());
        let err = lossy
            .iter()
            .zip(&want)
            .fold(0.0f32, |m, (a, b)| m.max((a - b).abs()));
        assert!(err < 0.05, "{name}: Hybrid ohne .wvc Abweichung {err}");
    }
}

#[test]
#[ignore = "benötigt ttaenc: make test-formats"]
fn tta_is_bit_exact() {
    let dir = TempDir::new("tta");
    for (name, src) in sources() {
        if src.float || src.bits == 32 {
            continue; // kann TTA nicht
        }
        let wav = dir.path(&format!("{name}.wav"));
        src.write_wav(&wav);
        // 8 Bit seit F6c (Antwort 377) über die eigene Dekodierung, ebenfalls bitgleich
        check_exact(&to_tta(&wav), src);
    }
}

#[test]
#[ignore = "benötigt mac: make test-formats"]
fn ape_is_bit_exact_at_all_levels() {
    let dir = TempDir::new("ape");
    for (name, src) in sources() {
        let wav = dir.path(&format!("{name}.wav"));
        src.write_wav(&wav);
        // Gleitkomma seit H5 (Rückfrage 446) ebenfalls auf allen Stufen
        let levels: &[u32] = if name == "s16" || src.float {
            &[1000, 2000, 3000, 4000, 5000]
        } else {
            &[2000]
        };
        for &l in levels {
            check_exact(&to_ape(&wav, l), src);
        }
    }
}

/// Gleitkomma-APE (H5, Rückfrage 446): beliebige Bitmuster (±0, ±∞, NaN mit Nutzlast,
/// subnormale Zahlen, Zufallswörter), mono und 6 Kanäle – Bit für Bit wie das Quell-WAV.
#[test]
#[ignore = "benötigt mac: make test-formats"]
fn ape_float_keeps_every_bit_pattern() {
    let dir = TempDir::new("apef");
    let special = [
        0u32,
        0x8000_0000,
        0x7F80_0000,
        0xFF80_0000,
        0x7FC0_0001,
        0xFFFF_FFFF,
        1,
        0x807F_FFFF,
        0x3F80_0000,
        0xBF80_0000,
        0x7F7F_FFFF,
        0x3C00_0000,
        0xC3FF_FFFF,
    ];
    let mut x = 0x1234_5678u32;
    for ch in [1u16, 2, 6] {
        let frames = 9000usize;
        let words: Vec<u32> = (0..frames * usize::from(ch))
            .map(|i| match i % 4 {
                0 => special[(i / 4) % special.len()],
                1 => {
                    x ^= x << 13;
                    x ^= x >> 17;
                    x ^= x << 5;
                    x
                }
                _ => ((i as f32 * 0.003).sin() * 0.7).to_bits(),
            })
            .collect();
        let wav = dir.path(&format!("b{ch}.wav"));
        let data: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        write_float_wav(&wav, ch, &data);
        for l in [1000, 3000, 5000] {
            let ape = to_ape(&wav, l);
            let got: Vec<u32> = decode_all(&ape).iter().map(|f| f.to_bits()).collect();
            assert_eq!(got.len(), words.len(), "{ch} Kanäle, Stufe {l}");
            let diff = got.iter().zip(&words).position(|(a, b)| a != b);
            assert_eq!(diff, None, "{ch} Kanäle, Stufe {l}");
        }
    }
}

/// WAV mit 32-Bit-Float (Format 3; bei mehr als zwei Kanälen trotzdem einfach, `mac` liest beides).
fn write_float_wav(path: &Path, ch: u16, data: &[u8]) {
    let rate = 48_000u32;
    let mut f = Vec::new();
    f.extend_from_slice(b"RIFF");
    f.extend_from_slice(&(4 + 8 + 16 + 8 + data.len() as u32).to_le_bytes());
    f.extend_from_slice(b"WAVEfmt ");
    f.extend_from_slice(&16u32.to_le_bytes());
    f.extend_from_slice(&3u16.to_le_bytes());
    f.extend_from_slice(&ch.to_le_bytes());
    f.extend_from_slice(&rate.to_le_bytes());
    f.extend_from_slice(&(rate * 4 * u32::from(ch)).to_le_bytes());
    f.extend_from_slice(&(4 * ch).to_le_bytes());
    f.extend_from_slice(&32u16.to_le_bytes());
    f.extend_from_slice(b"data");
    f.extend_from_slice(&(data.len() as u32).to_le_bytes());
    f.extend_from_slice(data);
    std::fs::write(path, f).unwrap();
}

/// Spulen auf Sample-Genauigkeit: an Block-/Rahmengrenzen, mittendrin, am Ende.
#[test]
#[ignore = "benötigt wavpack, ttaenc, mac: make test-formats"]
fn seek_is_sample_accurate() {
    let dir = TempDir::new("seek");
    // > 2 APE-Rahmen (73728 Blöcke bei -c2000), mehrere TTA-Rahmen und WavPack-Blöcke
    let src = S16.len(160_000);
    let wav = dir.path("long.wav");
    src.write_wav(&wav);
    let files = [
        to_wv(&wav, "n", &[]),
        to_wv(&wav, "hy", &["-b320", "-c"]),
        to_tta(&wav),
        to_ape(&wav, 2000),
        to_ape(&wav, 4000),
    ];
    let want = src.expected();
    let ch = 2;
    for f in &files {
        let (mut d, _) = open(f).unwrap();
        for target in [
            0u64, 1, 4095, 46_080, 73_727, 73_728, 100_001, 147_455, 159_999,
        ] {
            assert_eq!(d.seek_frame(target).unwrap(), target, "{}", f.display());
            let mut out = Vec::new();
            assert!(d.decode_next(&mut out).unwrap());
            let t = target as usize;
            let n = (out.len() / ch).min(64).min(src.frames - t);
            assert_eq!(
                &out[..n * ch],
                &want[t * ch..(t + n) * ch],
                "{} bei {target}",
                f.display()
            );
        }
        // am Ende: nichts mehr
        d.seek_frame(160_000).unwrap();
        assert!(!d.decode_next(&mut Vec::new()).unwrap());
        // Zeitangabe: 1,7 s
        let reached = d.seek(Duration::from_millis(1700)).unwrap();
        assert_eq!(reached, Duration::from_secs_f64(74_970.0 / 44_100.0));
        let mut out = Vec::new();
        d.decode_next(&mut out).unwrap();
        assert_eq!(&out[..8], &want[74_970 * 2..74_974 * 2], "{}", f.display());
    }
}

fn render(spec: AudioSpec, files: Vec<PathBuf>) -> Vec<f32> {
    let (player, mut pipe) = Player::offline(spec);
    player.set_playback(jam_core::PlaybackSettings::EXACT);
    player.sync();
    player.load(files);
    let mut out = Vec::new();
    render_until_finished(&player, &mut pipe, Duration::from_secs(20), |s| {
        out.extend_from_slice(s)
    })
    .unwrap();
    out
}

/// Zwei aufeinanderfolgende Teile ergeben lückenlos das Ganze.
#[test]
#[ignore = "benötigt wavpack, ttaenc, mac: make test-formats"]
fn gapless_transition() {
    let dir = TempDir::new("gap");
    let a = S16.len(30_001);
    let b = Src {
        offset: 30_001,
        ..S16.len(17_777)
    };
    let (wa, wb) = (dir.path("a.wav"), dir.path("b.wav"));
    a.write_wav(&wa);
    b.write_wav(&wb);
    let whole = S16.len(30_001 + 17_777).expected();
    for (fa, fb) in [
        (to_wv(&wa, "n", &[]), to_wv(&wb, "n", &[])),
        (to_tta(&wa), to_tta(&wb)),
        (to_ape(&wa, 3000), to_ape(&wb, 3000)),
    ] {
        let out = render(S16.spec(), vec![fa.clone(), fb]);
        assert_eq!(out.len(), whole.len(), "{}", fa.display());
        let diff = out.iter().zip(&whole).position(|(x, y)| x != y);
        assert_eq!(diff, None, "{}: Abweichung ab {diff:?}", fa.display());
    }
}

fn fields() -> TagFields {
    TagFields {
        title: "Grüße".into(),
        artist: "Testband".into(),
        album: "Töne/Klänge".into(),
        album_artist: "Alle".into(),
        genre: "Test".into(),
        year: "2026".into(),
        track: "4".into(),
        comment: "Kommentar".into(),
        lyrics: String::new(),
    }
}

fn cover() -> Cover {
    let mut data = b"\x89PNG\r\n\x1a\n".to_vec();
    data.extend(0..200u8);
    Cover {
        mime: Some("image/png".into()),
        data,
    }
}

/// ID3v1 („TAG“, 128 Byte) mit Titel anhängen.
fn append_id3v1(p: &Path, title: &str) {
    let mut b = [0u8; 128];
    b[..3].copy_from_slice(b"TAG");
    b[3..3 + title.len()].copy_from_slice(title.as_bytes());
    b[127] = 255;
    let mut d = std::fs::read(p).unwrap();
    d.extend_from_slice(&b);
    std::fs::write(p, d).unwrap();
}

/// APEv2 lesen/schreiben (Tag-Editor-Weg mit Stand-Prüfung, Konverter-Weg mit Cover),
/// ID3v1 als Rückfall und mitgeschrieben; Audio bleibt bitgleich.
#[test]
#[ignore = "benötigt wavpack, ttaenc, mac: make test-formats"]
fn apev2_tags_round_trip() {
    let dir = TempDir::new("tags");
    let src = S16.len(10_000);
    let wav = dir.path("t.wav");
    src.write_wav(&wav);
    let files = [to_wv(&wav, "n", &[]), to_tta(&wav), to_ape(&wav, 2000)];
    for f in &files {
        // nur ID3v1: Rückfall beim Lesen
        append_id3v1(f, "Alt");
        let i = fileinfo::read(f).unwrap();
        assert!(i.writable, "{}", f.display());
        assert_eq!(i.tags.title, "Alt", "{}", f.display());
        assert_eq!(i.sample_rate, Some(44_100));
        assert_eq!(i.channels, Some(2));
        assert_eq!(i.bit_depth, Some(16));
        let d = i.duration.unwrap().as_secs_f64();
        assert!((d - 10_000.0 / 44_100.0).abs() < 0.001, "{d}");
        assert!(
            i.bitrate.is_some_and(|b| b > 100 && b < 1411),
            "{:?}",
            i.bitrate
        );
        // schreiben (Tag-Editor)
        fileinfo::write_tags(f, i.stamp, &fields()).unwrap();
        let i = fileinfo::read(f).unwrap();
        assert_eq!(i.tags, fields(), "{}", f.display());
        // ID3v1 am Ende mitgeschrieben
        let all = std::fs::read(f).unwrap();
        let v1 = &all[all.len() - 128..];
        assert_eq!(&v1[..8], b"TAGGr\xfc\xdfe", "{}", f.display());
        // Cover (Konverter-Weg) und Feld entfernen
        let mut less = fields();
        less.comment.clear();
        fileinfo::write_new(f, &less, Some(&cover())).unwrap();
        let i = fileinfo::read(f).unwrap();
        assert_eq!(i.tags, less);
        assert_eq!(i.cover.as_ref().map(|c| &c.data), Some(&cover().data));
        // Player liest die Tags, Audio unverändert
        let (_, info) = open(f).unwrap();
        assert_eq!(info.title.as_deref(), Some("Grüße"));
        assert_eq!(info.track_number, Some(4));
        assert_eq!(decode_all(f), src.expected(), "{}", f.display());
        // Stand-Prüfung
        let old = i.stamp;
        fileinfo::write_tags(f, old, &fields()).unwrap();
        assert_eq!(
            fileinfo::write_tags(f, old, &fields()),
            Err(fileinfo::WriteError::Changed)
        );
    }
    // Schlüssel des Encoders (wavpack -w) und ReplayGain
    let wv = to_wv(
        &wav,
        "rg",
        &[
            "-w",
            "Title=Vom Encoder",
            "-w",
            "REPLAYGAIN_TRACK_GAIN=-6.02 dB",
            "-w",
            "REPLAYGAIN_TRACK_PEAK=0.5",
        ],
    );
    let (_, info) = open(&wv).unwrap();
    assert_eq!(info.title.as_deref(), Some("Vom Encoder"));
    assert_eq!(info.replay_gain.track_gain_db, Some(-6.02));
    assert_eq!(info.replay_gain.track_peak, Some(0.5));
}

/// Gekürzte und verfälschte Dateien: Fehler oder Ausgabe, keine Panik.
#[test]
#[ignore = "benötigt wavpack, ttaenc, mac: make test-formats"]
fn damaged_files_do_not_panic() {
    let dir = TempDir::new("bad");
    let src = S16.len(20_000);
    let wav = dir.path("b.wav");
    src.write_wav(&wav);
    let files = [
        to_wv(&wav, "n", &[]),
        to_wv(&wav, "hy", &["-b320", "-c"]),
        to_tta(&wav),
        to_ape(&wav, 2000),
        to_ape(&wav, 5000),
    ];
    let bad = dir.path("bad.bin");
    for f in &files {
        let good = std::fs::read(f).unwrap();
        let ext = f.extension().unwrap().to_str().unwrap().to_owned();
        let bad = bad.with_extension(&ext);
        let mut cases: Vec<Vec<u8>> = Vec::new();
        for cut in [4, 31, 33, 100, 1000, good.len() / 2, good.len() - 1] {
            cases.push(good[..cut.min(good.len())].to_vec());
        }
        let mut seed = 12345u64;
        for _ in 0..40 {
            let mut v = good.clone();
            for _ in 0..8 {
                seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
                let i = (seed >> 33) as usize % v.len();
                v[i] ^= (seed >> 13) as u8 | 1;
            }
            cases.push(v);
        }
        for (k, c) in cases.iter().enumerate() {
            std::fs::write(&bad, c).unwrap();
            if let Ok((mut d, _)) = open(&bad) {
                let mut out = Vec::new();
                let mut n = 0;
                while let Ok(true) = d.decode_next(&mut out) {
                    n += 1;
                    assert!(n < 10_000, "{ext} Fall {k}: endlos");
                    out.clear();
                }
                let _ = d.seek_frame(10_000);
                let _ = d.decode_next(&mut out);
            }
            let _ = fileinfo::read(&bad);
        }
    }
}
