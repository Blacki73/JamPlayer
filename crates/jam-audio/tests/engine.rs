//! Integrationstests der Wiedergabe-Engine mit zur Laufzeit erzeugten WAV-Dateien.

use std::path::{Path, PathBuf};
use std::time::Duration;

use jam_audio::{render_until_finished, FileDecoder, OutputPipe, Player};
use jam_core::{AudioSpec, PlayerEvent, PlayerState, TrackId};

const TIMEOUT: Duration = Duration::from_secs(10);

struct TempDir(PathBuf);
impl TempDir {
    fn new(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("jam-audio-{}-{}", name, std::process::id()));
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

/// Schreibt eine 16-Bit-WAV; Sample i jedes Kanals = f(i, kanal).
fn write_wav16(path: &Path, spec: AudioSpec, frames: usize, f: impl Fn(usize, usize) -> i16) {
    let ws = hound::WavSpec {
        channels: spec.channels,
        sample_rate: spec.sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(path, ws).unwrap();
    for i in 0..frames {
        for c in 0..usize::from(spec.channels) {
            w.write_sample(f(i, c)).unwrap();
        }
    }
    w.finalize().unwrap();
}

/// Eindeutiges, aber gut prüfbares Signal: Zähler modulo 30000, Kanal 1 negiert.
fn ramp(offset: usize) -> impl Fn(usize, usize) -> i16 {
    move |i, c| {
        let v = ((i + offset) % 30_000) as i16;
        if c == 0 {
            v
        } else {
            -v
        }
    }
}

fn expected(frames: usize, offset: usize) -> Vec<f32> {
    let f = ramp(offset);
    (0..frames)
        .flat_map(|i| [f(i, 0), f(i, 1)])
        .map(|s| f32::from(s) / 32768.0)
        .collect()
}

fn render_all(player: &Player, pipe: &mut OutputPipe) -> (Vec<f32>, Vec<PlayerEvent>) {
    let mut out = Vec::new();
    let ev = render_until_finished(player, pipe, TIMEOUT, |s| out.extend_from_slice(s)).unwrap();
    (out, ev)
}

const CD: AudioSpec = AudioSpec::new(44_100, 2);

/// Player ohne jede Signalformung (Ein-/Ausblenden aus) für Bit-Vergleiche.
fn exact(spec: AudioSpec) -> (Player, jam_audio::OutputPipe) {
    let (p, pipe) = Player::offline(spec);
    p.set_playback(jam_core::PlaybackSettings::EXACT);
    p.sync();
    (p, pipe)
}

#[test]
fn decoder_is_bit_exact_for_pcm16() {
    let dir = TempDir::new("exact");
    let p = dir.path("a.wav");
    write_wav16(&p, CD, 10_000, ramp(0));
    let (mut dec, info) = FileDecoder::open(&p, TrackId(7)).unwrap();
    assert_eq!(info.source_spec, CD);
    assert_eq!(info.bits_per_sample, Some(16));
    assert_eq!(info.id, TrackId(7));
    let d = info.duration.unwrap().as_secs_f64();
    assert!((d - 10_000.0 / 44_100.0).abs() < 1e-3, "Dauer {d}");
    let mut out = Vec::new();
    while dec.decode_next(&mut out).unwrap() {}
    assert_eq!(out, expected(10_000, 0));
}

#[test]
fn decoder_seek_is_sample_accurate() {
    let dir = TempDir::new("seek");
    let p = dir.path("a.wav");
    write_wav16(&p, CD, 44_100 * 2, ramp(0));
    let (mut dec, _) = FileDecoder::open(&p, TrackId(1)).unwrap();
    let reached = dec.seek(Duration::from_millis(1250)).unwrap();
    assert_eq!(reached, Duration::from_millis(1250));
    let mut out = Vec::new();
    dec.decode_next(&mut out).unwrap();
    let first = 55_125; // 1,25 s · 44100
    assert_eq!(&out[..4], &expected(first + 2, 0)[first * 2..]);
}

#[test]
fn gapless_concatenation_is_exact() {
    let dir = TempDir::new("gapless");
    let (a, b) = (dir.path("a.wav"), dir.path("b.wav"));
    // ungerade Längen, damit keine Blockgrenzen zufällig passen
    write_wav16(&a, CD, 12_345, ramp(0));
    write_wav16(&b, CD, 23_456, ramp(12_345));
    let (player, mut pipe) = exact(CD);
    player.load(vec![a, b]);
    let (out, events) = render_all(&player, &mut pipe);
    assert_eq!(out.len(), (12_345 + 23_456) * 2);
    assert_eq!(
        out,
        expected(12_345 + 23_456, 0),
        "Übergang nicht lückenlos"
    );

    let started: Vec<_> = events
        .iter()
        .filter_map(|e| match e {
            PlayerEvent::TrackStarted(i) => Some(i.path.file_name().unwrap().to_owned()),
            _ => None,
        })
        .collect();
    assert_eq!(started, ["a.wav", "b.wav"]);
    assert!(events.contains(&PlayerEvent::StateChanged(PlayerState::Playing)));
    assert_eq!(events.last(), Some(&PlayerEvent::QueueFinished));
}

#[test]
fn resampled_and_upmixed_output_has_exact_length() {
    let dir = TempDir::new("resample");
    let a = dir.path("mono22.wav");
    let b = dir.path("stereo44.wav");
    write_wav16(&a, AudioSpec::new(22_050, 1), 22_050, |i, _| {
        ((i as f32 * 0.05).sin() * 8000.0) as i16
    });
    write_wav16(&b, CD, 44_100, ramp(0));
    let out_spec = AudioSpec::new(48_000, 2);
    let (player, mut pipe) = exact(out_spec);
    player.load(vec![a, b]);
    let (out, _) = render_all(&player, &mut pipe);
    // je 1 s Quelle → je 1 s Ausgabe bei 48 kHz, Stereo
    assert_eq!(out.len(), 2 * 48_000 * 2);
    // Mono wurde auf beide Kanäle verteilt
    let first: Vec<_> = out[..2 * 48_000].chunks(2).collect();
    assert!(first.iter().all(|f| (f[0] - f[1]).abs() < 1e-6));
    assert!(first.iter().any(|f| f[0].abs() > 0.1));
}

#[test]
fn missing_file_is_reported_and_skipped() {
    let dir = TempDir::new("missing");
    let a = dir.path("a.wav");
    write_wav16(&a, CD, 1000, ramp(0));
    let (player, mut pipe) = exact(CD);
    player.load(vec![dir.path("gibt-es-nicht.mp3"), a]);
    let (out, events) = render_all(&player, &mut pipe);
    assert_eq!(out, expected(1000, 0));
    assert!(
        matches!(&events[0], PlayerEvent::TrackError { path, .. } if path.ends_with("gibt-es-nicht.mp3"))
    );
}

#[test]
fn volume_scales_output() {
    let dir = TempDir::new("volume");
    let a = dir.path("a.wav");
    write_wav16(&a, CD, 2000, ramp(0));
    let (player, mut pipe) = exact(CD);
    player.set_dsp(jam_dsp::DspSettings {
        volume_curve: jam_dsp::VolumeCurve::Linear,
        ..Default::default()
    });
    player.set_volume(0.5);
    player.load(vec![a]);
    let (out, _) = render_all(&player, &mut pipe);
    let want: Vec<f32> = expected(2000, 0).iter().map(|s| s * 0.5).collect();
    assert_eq!(out, want);
}

#[test]
fn pause_stops_consumption_and_play_resumes() {
    let dir = TempDir::new("pause");
    let a = dir.path("a.wav");
    write_wav16(&a, CD, 5000, ramp(0));
    let (player, mut pipe) = exact(CD);
    player.load(vec![a]);
    player.pause();
    player.sync();
    let mut buf = vec![0.0; 1024];
    std::thread::sleep(Duration::from_millis(20));
    assert_eq!(
        pipe.pull(&mut buf),
        0,
        "im Pausenzustand darf nichts gelesen werden"
    );
    player.play();
    player.sync();
    let (out, _) = render_all(&player, &mut pipe);
    assert_eq!(out, expected(5000, 0));
}

#[test]
fn seek_jumps_to_exact_sample() {
    let dir = TempDir::new("pseek");
    let a = dir.path("a.wav");
    write_wav16(&a, CD, 44_100 * 3, ramp(0));
    let (player, mut pipe) = exact(CD);
    player.load(vec![a]);
    player.seek(Duration::from_secs(2));
    player.sync();
    let (out, events) = render_all(&player, &mut pipe);
    assert_eq!(out, expected(44_100 * 3, 0)[44_100 * 2 * 2..].to_vec());
    // TrackStarted genau einmal. Vor dem Sprung darf (je nach Thread-Zeitpunkt) noch
    // „Position 0“ gemeldet werden; ab der ersten Position ≥ 2 s darf keine kleinere folgen.
    let starts = events
        .iter()
        .filter(|e| matches!(e, PlayerEvent::TrackStarted(_)))
        .count();
    assert_eq!(starts, 1);
    let positions: Vec<Duration> = events
        .iter()
        .filter_map(|e| match e {
            PlayerEvent::Position { position, .. } => Some(*position),
            _ => None,
        })
        .collect();
    let first_after = positions
        .iter()
        .position(|p| *p >= Duration::from_secs(2))
        .expect("Position nach dem Sprung");
    assert!(positions[..first_after]
        .iter()
        .all(|p| *p < Duration::from_millis(100)));
    assert!(positions[first_after..]
        .iter()
        .all(|p| *p >= Duration::from_secs(2)));
}

#[test]
fn next_skips_to_following_track() {
    let dir = TempDir::new("next");
    let (a, b) = (dir.path("a.wav"), dir.path("b.wav"));
    write_wav16(&a, CD, 44_100 * 2, ramp(0));
    write_wav16(&b, CD, 3000, ramp(500));
    let (player, mut pipe) = exact(CD);
    player.load(vec![a, b]);
    player.next();
    player.sync();
    let (out, _) = render_all(&player, &mut pipe);
    assert_eq!(out, expected(3000, 500));
}

#[test]
fn stop_then_play_restarts_track() {
    let dir = TempDir::new("stop");
    let a = dir.path("a.wav");
    write_wav16(&a, CD, 4000, ramp(0));
    let (player, mut pipe) = exact(CD);
    player.load(vec![a]);
    player.sync();
    let mut buf = vec![0.0; 1000];
    while pipe.pull(&mut buf) == 0 {
        std::thread::sleep(Duration::from_millis(1));
    }
    player.stop();
    player.sync();
    assert_eq!(pipe.pull(&mut buf), 0, "nach Stopp keine Ausgabe");
    player.play();
    player.sync();
    let (out, _) = render_all(&player, &mut pipe);
    assert_eq!(out, expected(4000, 0), "Play nach Stopp beginnt von vorn");
}

#[test]
fn dsp_changes_apply_immediately_during_playback() {
    let dir = TempDir::new("dsp");
    let a = dir.path("mitte.wav");
    // identisches Signal auf beiden Kanälen = „Stimme in der Mitte“
    write_wav16(&a, CD, 44_100 * 2, |i, _| {
        ((i as f32 * 0.2).sin() * 10_000.0) as i16
    });
    let (player, mut pipe) = exact(CD);
    player.load(vec![a]);
    player.sync();
    let mut before = vec![0.0f32; 8192];
    while pipe.pull(&mut before) == 0 {
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(before.iter().any(|v| v.abs() > 0.2), "vorher hörbar");

    let mut s = jam_dsp::DspSettings::default();
    s.voice_remover.enabled = true;
    s.voice_remover.keep_bass_hz = 0.0;
    player.set_dsp(s);
    assert_eq!(player.dsp(), s);
    // Der Ringpuffer enthält bereits ~1 s Audio; die Änderung muss trotzdem sofort wirken.
    let after = pull_some(&mut pipe, 8192);
    assert!(!after.is_empty());
    assert!(
        after.iter().all(|v| v.abs() < 1e-6),
        "Mitte sofort entfernt"
    );
}

fn constant_wav(path: &Path, frames: usize, value: i16) {
    write_wav16(path, CD, frames, |_, _| value);
}

fn pull_some(pipe: &mut OutputPipe, max: usize) -> Vec<f32> {
    let mut buf = vec![0.0f32; max];
    for _ in 0..2000 {
        let n = pipe.pull(&mut buf);
        if n > 0 {
            buf.truncate(n);
            return buf;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    Vec::new()
}

#[test]
fn crossfade_overlaps_tracks() {
    let dir = TempDir::new("xfade");
    let (a, b) = (dir.path("a.wav"), dir.path("b.wav"));
    constant_wav(&a, 44_100, 16_384); // 0,5
    constant_wav(&b, 44_100, -16_384); // −0,5
    let (player, mut pipe) = exact(CD);
    player.set_playback(jam_core::PlaybackSettings {
        crossfade_ms: 500,
        ..jam_core::PlaybackSettings::EXACT
    });
    player.load(vec![a, b]);
    let (out, events) = render_all(&player, &mut pipe);
    let frames = out.len() / 2;
    assert_eq!(frames, 44_100 * 2 - 22_050, "Überlappung 0,5 s");
    assert_eq!(out[0], 0.5);
    assert_eq!(out[(frames - 1) * 2], -0.5);
    // in der Mitte der Überblendung heben sich ±0,5 (gleiche Leistung) etwa auf
    let mid = out[(22_050 + 11_025) * 2];
    assert!(mid.abs() < 0.01, "Mitte {mid}");
    // monoton fallend während der Überblendung
    let fade = &out[22_050 * 2..44_100 * 2];
    assert!(fade
        .chunks(2)
        .collect::<Vec<_>>()
        .windows(2)
        .all(|w| w[1][0] <= w[0][0] + 1e-6));
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e, PlayerEvent::TrackStarted(_)))
            .count(),
        2
    );
}

#[test]
fn gap_inserts_silence_between_tracks() {
    let dir = TempDir::new("gap");
    let (a, b) = (dir.path("a.wav"), dir.path("b.wav"));
    constant_wav(&a, 1000, 16_384);
    constant_wav(&b, 1000, 16_384);
    let (player, mut pipe) = exact(CD);
    player.set_playback(jam_core::PlaybackSettings {
        gap_ms: 100,
        ..jam_core::PlaybackSettings::EXACT
    });
    player.load(vec![a, b]);
    let (out, _) = render_all(&player, &mut pipe);
    assert_eq!(out.len(), (1000 + 4410 + 1000) * 2);
    assert!(out[2000..2000 + 8820].iter().all(|v| *v == 0.0));
    assert!(out[..2000].iter().chain(&out[10_820..]).all(|v| *v == 0.5));
}

#[test]
fn silence_remover_trims_track_edges() {
    let dir = TempDir::new("silence");
    let a = dir.path("a.wav");
    // 0,5 s Stille, 1000 Frames Signal, 0,5 s Stille
    write_wav16(&a, CD, 22_050 * 2 + 1000, |i, _| {
        if (22_050..22_050 + 1000).contains(&i) {
            8000
        } else {
            0
        }
    });
    let (player, mut pipe) = exact(CD);
    player.set_playback(jam_core::PlaybackSettings {
        silence: jam_core::SilenceSettings {
            enabled: true,
            threshold_db: -60.0,
        },
        ..jam_core::PlaybackSettings::EXACT
    });
    player.load(vec![a]);
    let (out, _) = render_all(&player, &mut pipe);
    assert_eq!(out.len(), 1000 * 2);
}

#[test]
fn replay_gain_fallback_and_live_change() {
    let dir = TempDir::new("rg");
    let a = dir.path("a.wav");
    constant_wav(&a, 44_100 * 3, 16_384);
    let (player, mut pipe) = exact(CD);
    player.load(vec![a]);
    player.sync();
    let before = pull_some(&mut pipe, 4096);
    assert!(before.iter().all(|v| *v == 0.5));
    // Datei ohne Tags → Ersatzwert −6,0206 dB (= ×0,5); muss sofort wirken
    player.set_playback(jam_core::PlaybackSettings {
        replay_gain: jam_core::ReplayGainSettings {
            mode: jam_core::ReplayGainMode::Track,
            fallback_db: -6.020_6,
            ..Default::default()
        },
        ..jam_core::PlaybackSettings::EXACT
    });
    player.sync();
    let after = pull_some(&mut pipe, 4096);
    assert!(!after.is_empty());
    assert!(
        after.iter().all(|v| (v - 0.25).abs() < 1e-4),
        "{:?}",
        &after[..4]
    );
}

#[test]
fn pause_fades_out_and_resume_fades_in() {
    let dir = TempDir::new("pfade");
    let a = dir.path("a.wav");
    constant_wav(&a, 44_100 * 3, 16_384);
    let (player, mut pipe) = exact(CD);
    player.set_playback(jam_core::PlaybackSettings {
        pause_fade_ms: 10, // 441 Frames
        ..jam_core::PlaybackSettings::EXACT
    });
    player.load(vec![a]);
    player.sync();
    let start = pull_some(&mut pipe, 2048);
    assert!(start[0] < 0.01, "Start blendet ein");
    let _ = pull_some(&mut pipe, 4096);
    player.pause();
    player.sync();
    let mut faded = Vec::new();
    let mut buf = vec![0.0f32; 256];
    loop {
        let n = pipe.pull(&mut buf);
        if n == 0 {
            break;
        }
        faded.extend_from_slice(&buf[..n]);
    }
    assert_eq!(faded.len(), 441 * 2, "Ausblenden dauert genau 10 ms");
    assert!(faded
        .chunks(2)
        .collect::<Vec<_>>()
        .windows(2)
        .all(|w| w[1][0] < w[0][0]));
    assert!(faded[faded.len() - 1].abs() < 1e-6);
    assert_eq!(pipe.pull(&mut buf), 0, "danach keine Ausgabe");
    player.play();
    player.sync();
    let resumed = pull_some(&mut pipe, 2048);
    assert!(resumed[0] < 0.01 && resumed[resumed.len() - 1] > 0.49);
}

#[test]
fn seek_declicks_without_jumps() {
    let dir = TempDir::new("declick");
    let a = dir.path("a.wav");
    // Rampe: zwischen Anfang und 2 s liegt ein großer Wertesprung
    write_wav16(&a, CD, 44_100 * 3, |i, _| {
        ((i % 44_100) as f32 / 44_100.0 * 30_000.0) as i16
    });
    let (player, mut pipe) = exact(CD);
    player.set_playback(jam_core::PlaybackSettings {
        declick_ms: 5,
        ..jam_core::PlaybackSettings::EXACT
    });
    player.load(vec![a]);
    player.sync();
    let mut out = pull_some(&mut pipe, 20_000);
    player.seek(Duration::from_millis(2900)); // Wert ≈ 0,82
    player.sync();
    for _ in 0..10 {
        out.extend(pull_some(&mut pipe, 1024));
    }
    let left: Vec<f32> = out.chunks(2).map(|f| f[0]).collect();
    let max_jump = left
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0f32, f32::max);
    assert!(max_jump < 0.01, "größter Sprung {max_jump}");
    assert!(left.last().unwrap() > &0.8, "neue Position erreicht");
}

#[test]
fn tempo_shortens_output_and_scales_position() {
    let dir = TempDir::new("tempo");
    let a = dir.path("a.wav");
    write_wav16(&a, CD, 44_100 * 2, |i, _| {
        ((i as f32 * std::f32::consts::TAU * 440.0 / 44_100.0).sin() * 10_000.0) as i16
    });
    let (player, mut pipe) = exact(CD);
    player.set_playback(jam_core::PlaybackSettings {
        tempo: 2.0,
        ..jam_core::PlaybackSettings::EXACT
    });
    player.load(vec![a]);
    let (out, events) = render_all(&player, &mut pipe);
    assert_eq!(out.len(), 44_100 * 2, "2 s bei Tempo 2 → 1 s");
    let last_pos = events
        .iter()
        .rev()
        .filter_map(|e| match e {
            PlayerEvent::Position { position, .. } => Some(*position),
            _ => None,
        })
        .next()
        .unwrap_or_default();
    // Position läuft in Titelzeit (doppelt so schnell wie die Ausgabe)
    assert!(
        last_pos > Duration::from_millis(1000),
        "Position {last_pos:?}"
    );
}

#[test]
fn neutral_tempo_stays_bit_exact_after_change_back() {
    let dir = TempDir::new("tempo0");
    let a = dir.path("a.wav");
    write_wav16(&a, CD, 3000, ramp(0));
    let (player, mut pipe) = exact(CD);
    player.set_playback(jam_core::PlaybackSettings {
        pitch_semitones: 3.0,
        ..jam_core::PlaybackSettings::EXACT
    });
    player.set_playback(jam_core::PlaybackSettings::EXACT);
    player.load(vec![a]);
    let (out, _) = render_all(&player, &mut pipe);
    assert_eq!(out, expected(3000, 0));
}

#[test]
fn surround_file_is_downmixed_and_reordered() {
    use jam_core::{OutputOrder, Speaker};
    let dir = TempDir::new("surround");
    let a = dir.path("51.wav");
    let six = AudioSpec::new(44_100, 6);
    // jeder Kanal trägt einen eigenen konstanten Wert: FL .1, FR .2, FC .3, LFE .4, BL .5, BR .6
    write_wav16(&a, six, 1000, |_, c| {
        (3276.8 * (c + 1) as f32).round() as i16
    });
    let (_, info) = FileDecoder::open(&a, TrackId(1)).unwrap();
    assert_eq!(
        info.channel_layout,
        vec![
            Speaker::FrontLeft,
            Speaker::FrontRight,
            Speaker::FrontCenter,
            Speaker::Lfe,
            Speaker::BackLeft,
            Speaker::BackRight
        ]
    );

    // Stereo: L = (FL + 0,707·FC + 0,707·BL) / (1 + 2·0,707)
    let (player, mut pipe) = exact(CD);
    player.load(vec![a.clone()]);
    let (out, _) = render_all(&player, &mut pipe);
    let h = std::f32::consts::FRAC_1_SQRT_2;
    let n = 1.0 + 2.0 * h;
    let v = |x: f32| (x * 32768.0 / 10.0).round() / 32768.0 * 10.0; // Quantisierung wie in der Datei
    let want_l = (v(0.1) + h * v(0.3) + h * v(0.5)) / n;
    let want_r = (v(0.2) + h * v(0.3) + h * v(0.6)) / n;
    assert_eq!(out.len(), 2000);
    assert!((out[0] - want_l).abs() < 1e-3, "L {} vs {want_l}", out[0]);
    assert!((out[1] - want_r).abs() < 1e-3, "R {} vs {want_r}", out[1]);

    // 5.1-Gerät in ALSA-Reihenfolge: FL FR RL RR FC LFE
    let (player, mut pipe) = Player::offline_with_order(six, OutputOrder::Alsa);
    player.set_playback(jam_core::PlaybackSettings::EXACT);
    player.load(vec![a]);
    let (out, _) = render_all(&player, &mut pipe);
    let frame: Vec<f32> = out[..6].iter().map(|x| (x * 10.0).round() / 10.0).collect();
    assert_eq!(frame, vec![0.1, 0.2, 0.5, 0.6, 0.3, 0.4]);
}

#[test]
fn channel_settings_survive_seek() {
    let dir = TempDir::new("swapseek");
    let a = dir.path("a.wav");
    write_wav16(&a, CD, 20_000, ramp(0));
    let (player, mut pipe) = exact(CD);
    player.set_playback(jam_core::PlaybackSettings {
        channels: jam_core::ChannelSettings {
            swap_left_right: true,
            ..Default::default()
        },
        ..jam_core::PlaybackSettings::EXACT
    });
    player.load(vec![a]);
    player.seek(Duration::from_nanos(10_000 * 1_000_000_000 / 44_100 + 1));
    let (out, _) = render_all(&player, &mut pipe);
    let want = expected(20_000, 0);
    // nach dem Sprung: Frames ab 10 000, Kanäle vertauscht
    let tail = &out[out.len() - 2 * 10_000..];
    for (i, f) in tail.chunks(2).enumerate() {
        let src = &want[(10_000 + i) * 2..(10_000 + i) * 2 + 2];
        assert_eq!(f, [src[1], src[0]], "Frame {i}");
    }
}

#[test]
fn channel_change_applies_immediately() {
    let dir = TempDir::new("swaplive");
    let a = dir.path("a.wav");
    write_wav16(&a, CD, 88_200, ramp(0));
    let (player, mut pipe) = exact(CD);
    player.load(vec![a]);
    let head = pull_some(&mut pipe, 2 * 4410);
    assert!(head[0] >= 0.0 && head[1] <= 0.0, "anfangs nicht getauscht");
    player.set_playback(jam_core::PlaybackSettings {
        channels: jam_core::ChannelSettings {
            swap_left_right: true,
            ..Default::default()
        },
        ..jam_core::PlaybackSettings::EXACT
    });
    player.sync();
    // gepufferte Daten (1 s) werden verworfen; der nächste Block ist schon getauscht
    let buf = pull_some(&mut pipe, 2 * 4410);
    assert!(!buf.is_empty());
    let f = &buf[buf.len() - 2..];
    assert!(f[0] < 0.0 && f[1] > 0.0, "sofort getauscht: {f:?}");
}

fn section(path: &Path, start: usize, end: Option<usize>, tag: u64) -> jam_core::TrackSource {
    // Grenzen absichtlich über Duration (ungerade Nanosekunden) angeben
    let d = |f: usize| Duration::from_nanos(f as u64 * 1_000_000_000 / 44_100);
    jam_core::TrackSource {
        path: path.to_path_buf(),
        start: d(start),
        end: end.map(d),
        tag,
    }
}

#[test]
fn sections_concatenate_bit_exact() {
    let dir = TempDir::new("sections");
    let a = dir.path("a.wav");
    write_wav16(&a, CD, 30_000, ramp(0));
    let (player, mut pipe) = exact(CD);
    player.load([
        section(&a, 0, Some(10_007), 1),
        section(&a, 10_007, Some(20_011), 2),
        section(&a, 20_011, None, 3),
    ]);
    let (out, events) = render_all(&player, &mut pipe);
    assert_eq!(out, expected(30_000, 0));
    let started: Vec<(u64, Option<Duration>, Duration)> = events
        .iter()
        .filter_map(|e| match e {
            PlayerEvent::TrackStarted(i) => Some((i.tag, i.duration, i.start)),
            _ => None,
        })
        .collect();
    let d = |f: u64| CD.duration_of_frames(f);
    assert_eq!(started.len(), 3);
    assert_eq!((started[0].0, started[0].1), (1, Some(d(10_007))));
    assert_eq!((started[1].0, started[1].1), (2, Some(d(10_004))));
    assert_eq!((started[2].0, started[2].1), (3, Some(d(9_989))));
}

#[test]
fn seek_inside_section_is_relative() {
    let dir = TempDir::new("secseek");
    let a = dir.path("a.wav");
    write_wav16(&a, CD, 40_000, ramp(0));
    let (player, mut pipe) = exact(CD);
    player.load([section(&a, 10_000, Some(30_000), 7)]);
    player.seek(CD.duration_of_frames(5_000));
    let (out, events) = render_all(&player, &mut pipe);
    // Ende: genau bis Frame 30 000 der Datei
    let want = expected(30_000, 0);
    assert_eq!(&out[out.len() - 2 * 15_000..], &want[2 * 15_000..]);
    for e in &events {
        if let PlayerEvent::Position {
            position, duration, ..
        } = e
        {
            assert_eq!(*duration, Some(CD.duration_of_frames(20_000)));
            assert!(*position <= CD.duration_of_frames(20_000), "{position:?}");
        }
    }
    // Sprung hinter das Abschnittsende → fertig
    let (player, mut pipe) = exact(CD);
    player.load([section(&a, 10_000, Some(30_000), 7)]);
    player.seek(CD.duration_of_frames(25_000));
    let (_, events) = render_all(&player, &mut pipe);
    assert!(events
        .iter()
        .any(|e| matches!(e, PlayerEvent::QueueFinished)));
}

/// H2: kaputte Dateien aller Formate (richtige Kennung, danach Unsinn ohne MPEG-Sync) vor
/// einer gültigen WAV – jede wird gemeldet und übersprungen, die Engine spielt danach die
/// WAV vollständig und bleibt bedienbar.
#[test]
fn broken_files_are_skipped_and_playback_continues() {
    let dir = TempDir::new("broken");
    let mut seed = 0x2545_F491_4F6C_DD1Du64;
    let mut noise = |n: usize| -> Vec<u8> {
        (0..n)
            .map(|_| {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                (seed >> 33) as u8 & 0x7F
            })
            .collect()
    };
    let heads: [(&str, &[u8]); 16] = [
        ("a.flac", b"fLaC\0\0\0\x22"),
        ("a.ogg", b"OggS\0\x02"),
        ("a.opus", b"OggS\0\x02"),
        ("a.mp3", b"ID3\x04\0\0\0\0\x01\0"),
        ("a.wav", b"RIFF\x10\0\0\0WAVEfmt \x10\0\0\0"),
        ("a.ape", b"MAC \x96\x0f"),
        ("a.wv", b"wvpk\x20\0\0\0"),
        ("a.tta", b"TTA1\x01\0\x02\0"),
        ("a.dsf", b"DSD \x1c\0\0\0\0\0\0\0"),
        ("a.dff", b"FRM8\0\0\0\0\0\0\x10\0DSD "),
        ("a.mid", b"MThd\0\0\0\x06\0\x01\0\x01"),
        ("a.mod", b""),
        ("a.it", b"IMPM"),
        ("a.m4a", b"\0\0\0\x18ftypM4A "),
        ("a.ac3", b"\x0b\x77"),
        ("a.mpc", b"MPCK"),
    ];
    let mut queue = Vec::new();
    for (k, (name, head)) in heads.iter().enumerate() {
        let p = dir.path(&format!("{k}{name}"));
        let mut b = head.to_vec();
        b.extend(noise(3000));
        std::fs::write(&p, b).unwrap();
        queue.push(p);
    }
    let good = dir.path("gut.wav");
    write_wav16(&good, CD, 1000, ramp(0));
    queue.push(good);
    let (player, mut pipe) = exact(CD);
    player.load(queue);
    let (out, events) = render_all(&player, &mut pipe);
    let want = expected(1000, 0);
    assert!(out.len() >= want.len());
    assert_eq!(&out[out.len() - want.len()..], &want[..]);
    let errors = events
        .iter()
        .filter(|e| matches!(e, PlayerEvent::TrackError { .. }))
        .count();
    assert!(errors >= 8, "nur {errors} Fehlermeldungen");
}

#[test]
fn bad_section_reports_tag_and_continues() {
    let dir = TempDir::new("badsec");
    let a = dir.path("a.wav");
    write_wav16(&a, CD, 3000, ramp(0));
    let (player, mut pipe) = exact(CD);
    player.load([section(&a, 2000, Some(1000), 41), section(&a, 0, None, 42)]);
    let (out, events) = render_all(&player, &mut pipe);
    assert_eq!(out, expected(3000, 0));
    assert!(events
        .iter()
        .any(|e| matches!(e, PlayerEvent::TrackError { tag: 41, .. })));
}

#[test]
fn late_enqueue_after_decoder_finished_still_plays() {
    let dir = TempDir::new("late");
    let (a, b) = (dir.path("a.wav"), dir.path("b.wav"));
    write_wav16(&a, CD, 2000, ramp(0));
    write_wav16(&b, CD, 3000, ramp(2000));
    let (player, mut pipe) = exact(CD);
    player.load(vec![a]);
    // a ist kürzer als der Puffer: nach sync ist er komplett dekodiert, aber nicht ausgegeben
    player.sync();
    std::thread::sleep(Duration::from_millis(50));
    player.enqueue(vec![b]);
    let (out, _) = render_all(&player, &mut pipe);
    assert_eq!(out, expected(5000, 0), "lückenlos angehängt");
}

/// Stummer Ausgabeweg (ohne Audiogerät, Rückfrage 138): Die Wiedergabe läuft im Echtzeittakt
/// und endet mit `QueueFinished`, ohne Gerät.
#[test]
fn silent_output_plays_in_real_time() {
    let dir = TempDir::new("silent");
    let a = dir.path("a.wav");
    // 0,3 s
    write_wav16(&a, CD, 13_230, ramp(0));
    let player = Player::open_silent(CD);
    assert!(player.is_silent());
    let start = std::time::Instant::now();
    player.load(vec![a]);
    player.play();
    let mut finished = false;
    while start.elapsed() < TIMEOUT {
        if let Ok(ev) = player.events().recv_timeout(Duration::from_millis(50)) {
            if ev == PlayerEvent::QueueFinished {
                finished = true;
                break;
            }
        }
    }
    assert!(finished, "kein QueueFinished");
    // nicht schneller als Echtzeit
    assert!(
        start.elapsed() >= Duration::from_millis(250),
        "{:?}",
        start.elapsed()
    );
}

/// BUG-052 (H1-Fund, Fremd-Crate): AIFF mit 32 Bit und 0x4000 Kanälen ließ
/// symphonia-format-riff beim Erkennen in einen Überlauf laufen (`(bits / 8) * Kanäle` als
/// u16). `FileDecoder::open` fängt die Panik ab und meldet einen Fehler.
#[test]
fn aiff_with_absurd_channel_count_is_an_error() {
    let dir = TempDir::new("aiff-ch");
    let path = dir.path("x.aiff");
    let mut comm = Vec::new();
    comm.extend_from_slice(&0x4000u16.to_be_bytes()); // Kanäle
    comm.extend_from_slice(&4u32.to_be_bytes()); // Frames
    comm.extend_from_slice(&32u16.to_be_bytes()); // Bits
                                                  // 44100 als 80-Bit-Gleitkomma
    comm.extend_from_slice(&[0x40, 0x0E, 0xAC, 0x44, 0, 0, 0, 0, 0, 0]);
    let mut body = b"AIFF".to_vec();
    body.extend_from_slice(b"COMM");
    body.extend_from_slice(&(comm.len() as u32).to_be_bytes());
    body.extend_from_slice(&comm);
    body.extend_from_slice(b"SSND");
    body.extend_from_slice(&(8u32 + 64).to_be_bytes());
    body.extend_from_slice(&[0; 8 + 64]);
    let mut file = b"FORM".to_vec();
    file.extend_from_slice(&(body.len() as u32).to_be_bytes());
    file.extend_from_slice(&body);
    std::fs::write(&path, file).unwrap();
    let r = FileDecoder::open(&path, TrackId(1));
    assert!(r.is_err());
}
