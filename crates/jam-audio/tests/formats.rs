//! Formattests mit selbst erzeugten Dateien (flac, oggenc, lame).
//! Laufen über `make test-formats` (benötigt die Encoder, siehe Containerfile).

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use jam_audio::{render_until_finished, FileDecoder, Player};
use jam_core::{AudioSpec, TrackId};

const CD: AudioSpec = AudioSpec::new(44_100, 2);

/// Player ohne jede Signalformung (Ein-/Ausblenden aus) für Bit-Vergleiche.
fn exact(spec: AudioSpec) -> (Player, jam_audio::OutputPipe) {
    let (p, pipe) = Player::offline(spec);
    p.set_playback(jam_core::PlaybackSettings::EXACT);
    p.sync();
    (p, pipe)
}

struct TempDir(PathBuf);
impl TempDir {
    fn new(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("jam-fmt-{}-{}", name, std::process::id()));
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

fn sine(i: usize, c: usize) -> i16 {
    let f = if c == 0 { 440.0 } else { 660.0 };
    ((2.0 * std::f64::consts::PI * f * i as f64 / 44_100.0).sin() * 12_000.0) as i16
}

fn write_wav(path: &Path, frames: usize, offset: usize) {
    let ws = hound::WavSpec {
        channels: 2,
        sample_rate: 44_100,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(path, ws).unwrap();
    for i in 0..frames {
        for c in 0..2 {
            w.write_sample(sine(i + offset, c)).unwrap();
        }
    }
    w.finalize().unwrap();
}

fn reference(frames: usize, offset: usize) -> Vec<f32> {
    (0..frames)
        .flat_map(|i| [sine(i + offset, 0), sine(i + offset, 1)])
        .map(|s| f32::from(s) / 32768.0)
        .collect()
}

fn encode(tool: &str, args: &[&str]) {
    let st = Command::new(tool)
        .args(args)
        .output()
        .unwrap_or_else(|e| panic!("{tool} nicht ausführbar ({e}) – siehe Containerfile"));
    assert!(
        st.status.success(),
        "{tool}: {}",
        String::from_utf8_lossy(&st.stderr)
    );
}

fn to_flac(wav: &Path) -> PathBuf {
    let out = wav.with_extension("flac");
    encode(
        "flac",
        &[
            "-s",
            "-f",
            "--best",
            "-o",
            out.to_str().unwrap(),
            wav.to_str().unwrap(),
        ],
    );
    out
}

fn to_ogg(wav: &Path) -> PathBuf {
    let out = wav.with_extension("ogg");
    encode(
        "oggenc",
        &[
            "-Q",
            "-q",
            "6",
            "-o",
            out.to_str().unwrap(),
            wav.to_str().unwrap(),
        ],
    );
    out
}

fn to_mp3(wav: &Path) -> PathBuf {
    let out = wav.with_extension("mp3");
    encode(
        "lame",
        &[
            "--quiet",
            "-V",
            "2",
            wav.to_str().unwrap(),
            out.to_str().unwrap(),
        ],
    );
    out
}

fn decode_all(p: &Path) -> Vec<f32> {
    let (mut d, info) = FileDecoder::open(p, TrackId(1)).unwrap();
    assert_eq!(info.source_spec, CD);
    let mut out = Vec::new();
    while d.decode_next(&mut out).unwrap() {}
    out
}

/// Signal-Rausch-Abstand in dB.
fn snr_db(reference: &[f32], test: &[f32]) -> f64 {
    let (mut s, mut n) = (0.0f64, 0.0f64);
    for (r, t) in reference.iter().zip(test) {
        s += f64::from(*r).powi(2);
        n += f64::from(r - t).powi(2);
    }
    10.0 * (s / n.max(1e-20)).log10()
}

fn render(files: Vec<PathBuf>) -> Vec<f32> {
    let (player, mut pipe) = exact(CD);
    player.load(files);
    let mut out = Vec::new();
    render_until_finished(&player, &mut pipe, Duration::from_secs(10), |s| {
        out.extend_from_slice(s)
    })
    .unwrap();
    out
}

#[test]
#[ignore = "benötigt Encoder: make test-formats"]
fn flac_is_lossless_and_gapless() {
    let dir = TempDir::new("flac");
    let (a, b) = (dir.path("a.wav"), dir.path("b.wav"));
    write_wav(&a, 30_001, 0);
    write_wav(&b, 17_777, 30_001);
    let (fa, fb) = (to_flac(&a), to_flac(&b));
    assert_eq!(decode_all(&fa), reference(30_001, 0));
    assert_eq!(render(vec![fa, fb]), reference(30_001 + 17_777, 0));
}

#[test]
#[ignore = "benötigt Encoder: make test-formats"]
fn flac_seek_is_sample_accurate() {
    let dir = TempDir::new("flacseek");
    let a = dir.path("a.wav");
    write_wav(&a, 44_100 * 3, 0);
    let fa = to_flac(&a);
    let (mut d, _) = FileDecoder::open(&fa, TrackId(1)).unwrap();
    d.seek(Duration::from_millis(1700)).unwrap();
    let mut out = Vec::new();
    d.decode_next(&mut out).unwrap();
    let start = 74_970; // 1,7 s · 44100
    assert_eq!(&out[..8], &reference(start + 4, 0)[start * 2..]);
}

#[test]
#[ignore = "benötigt Encoder: make test-formats"]
fn vorbis_has_exact_length_and_good_quality() {
    let dir = TempDir::new("ogg");
    let a = dir.path("a.wav");
    write_wav(&a, 44_100, 0);
    let out = decode_all(&to_ogg(&a));
    assert_eq!(out.len(), 44_100 * 2, "Vorbis: Länge (gapless)");
    let snr = snr_db(&reference(44_100, 0), &out);
    assert!(snr > 30.0, "Vorbis SNR {snr:.1} dB");
}

#[test]
#[ignore = "benötigt Encoder: make test-formats"]
fn mp3_has_exact_length_and_good_quality() {
    let dir = TempDir::new("mp3");
    let a = dir.path("a.wav");
    write_wav(&a, 44_100, 0);
    let out = decode_all(&to_mp3(&a));
    assert_eq!(out.len(), 44_100 * 2, "MP3: Länge (LAME-Gapless-Header)");
    let snr = snr_db(&reference(44_100, 0), &out);
    assert!(snr > 20.0, "MP3 SNR {snr:.1} dB");
}

#[test]
#[ignore = "benötigt Encoder: make test-formats"]
fn flac_replay_gain_tags_are_read_and_applied() {
    let dir = TempDir::new("rgflac");
    let a = dir.path("a.wav");
    write_wav(&a, 44_100, 0);
    let out = a.with_extension("flac");
    encode(
        "flac",
        &[
            "-s",
            "-f",
            "--tag=REPLAYGAIN_TRACK_GAIN=-6.02 dB",
            "--tag=REPLAYGAIN_TRACK_PEAK=0.366211",
            "--tag=REPLAYGAIN_ALBUM_GAIN=-3.00 dB",
            "-o",
            out.to_str().unwrap(),
            a.to_str().unwrap(),
        ],
    );
    let (_, info) = FileDecoder::open(&out, TrackId(1)).unwrap();
    assert_eq!(info.replay_gain.track_gain_db, Some(-6.02));
    assert_eq!(info.replay_gain.track_peak, Some(0.366_211));
    assert_eq!(info.replay_gain.album_gain_db, Some(-3.0));

    let (player, mut pipe) = exact(CD);
    player.set_playback(jam_core::PlaybackSettings {
        replay_gain: jam_core::ReplayGainSettings {
            mode: jam_core::ReplayGainMode::Track,
            ..Default::default()
        },
        ..jam_core::PlaybackSettings::EXACT
    });
    player.load(vec![out]);
    let mut rendered = Vec::new();
    render_until_finished(&player, &mut pipe, Duration::from_secs(10), |s| {
        rendered.extend_from_slice(s)
    })
    .unwrap();
    let g = 10f32.powf(-6.02 / 20.0);
    let want: Vec<f32> = reference(44_100, 0).iter().map(|v| v * g).collect();
    let max_err = rendered
        .iter()
        .zip(&want)
        .fold(0.0f32, |m, (a, b)| m.max((a - b).abs()));
    assert_eq!(rendered.len(), want.len());
    assert!(max_err < 1e-6, "Abweichung {max_err}");
}

/// CUE-artige Abschnitte (Zeiten in 1/75 s) einer FLAC-Datei ergeben aneinandergereiht
/// bit-genau die ganze Datei – prüft das exakte Springen per Seektabelle.
#[test]
#[ignore = "braucht flac (make test-formats)"]
fn flac_cue_sections_bit_exact() {
    let dir = TempDir::new("cue");
    let wav = dir.path("cd.wav");
    let frames = 44_100 * 10;
    write_wav(&wav, frames, 0);
    let flac = to_flac(&wav);
    let cue = |f: u64| Duration::from_nanos(f * 1_000_000_000 / 75);
    let bounds = [0u64, 150, 337, 601];
    let mut sources = Vec::new();
    for (i, b) in bounds.iter().enumerate() {
        sources.push(jam_core::TrackSource {
            path: flac.clone(),
            start: cue(*b),
            end: bounds.get(i + 1).map(|e| cue(*e)),
            tag: i as u64,
        });
    }
    let (player, mut pipe) = exact(CD);
    player.load(sources);
    let mut out = Vec::new();
    render_until_finished(&player, &mut pipe, Duration::from_secs(30), |s| {
        out.extend_from_slice(s)
    })
    .unwrap();
    assert_eq!(out.len(), frames * 2);
    let want = reference(frames, 0);
    let first_diff = out.iter().zip(&want).position(|(a, b)| a != b);
    assert_eq!(first_diff, None, "Abweichung ab Sample {first_diff:?}");
}
