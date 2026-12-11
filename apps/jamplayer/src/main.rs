//! JamPlayer – Kommandozeilen-Player (Phase 1). Die Skin-Oberfläche folgt ab Phase 3/5.
#![forbid(unsafe_code)]

use std::io::BufRead;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::mpsc;
use std::time::Duration;

use jam_audio::{list_devices, render_until_finished, Player};
use jam_core::{AudioSpec, PlaybackSettings, PlayerEvent, PlayerState, ReplayGainMode};
use jam_dsp::{builtin_presets, DspSettings, VolumeCurve, BANDS, BAND_FREQS};

const HELP: &str = "\
JamPlayer – Audioplayer (Entwicklungsstand: Phase 1, Kommandozeile)

Aufruf:
  jamplayer [OPTIONEN] DATEI...

Optionen:
  --device ID          Ausgabegerät (siehe --list-devices), sonst Standardgerät
  --volume 0-100       Lautstärke in Prozent (Standard 100)
  --curve K            Lautstärke-Kennlinie: linear | log (Standard) | loudness
  --eq-preset NAME     Equalizer-Voreinstellung (siehe --list-presets)
  --eq G1,...,G20      Equalizer: 20 Werte in dB (31 Hz … 22 kHz)
  --preamp DB          Equalizer-Vorverstärkung in dB
  --fx LISTE           Effekte einschalten (Standardwerte), kommagetrennt:
                       echo, reverb, chorus, flanger, bass, enhancer, voice
  --no-limiter         Begrenzer gegen Übersteuerung ausschalten
  --crossfade MS       Überblendung zwischen Titeln (0 = lückenlos)
  --gap MS             Pause zwischen Titeln
  --skip-silence       Stille am Titelanfang und -ende entfernen
  --replaygain M       off | track | album
  --rg-preamp DB       Zusatzverstärkung für Titel mit ReplayGain-Tags
  --tempo F            Tempo ohne Tonhöhenänderung (0.5–2.0)
  --pitch HT           Tonhöhe in Halbtönen ohne Tempoänderung (−12–12)
  --speed F            Geschwindigkeit, Tempo und Tonhöhe gemeinsam (0.5–2.0)
  --mono               Alle Kanäle zu Mono zusammenmischen
  --swap-lr            Links und rechts vertauschen
  --mix-lfe            Tieftonkanal beim Heruntermischen einmischen
  --list-presets       Equalizer-Voreinstellungen auflisten
  --list-devices       Ausgabegeräte auflisten
  --render AUS.wav     Ohne Gerät in eine WAV-Datei (32 Bit float) rendern
  --rate HZ            Abtastrate für --render (Standard 44100)
  --channels N         Kanäle für --render (Standard 2)
  -h, --help           Diese Hilfe
  -V, --version        Version

Steuerung während der Wiedergabe (Eingabe + Enter):
  p  Pause/Fortsetzen   n  nächster Titel   s SEK  springen   + / -  Lautstärke   q  Beenden
";

struct Args {
    files: Vec<PathBuf>,
    device: Option<String>,
    volume: f32,
    list_devices: bool,
    render: Option<PathBuf>,
    rate: u32,
    channels: u16,
    dsp: DspSettings,
    playback: PlaybackSettings,
    list_presets: bool,
}

fn parse_args() -> Result<Option<Args>, String> {
    let mut a = Args {
        files: Vec::new(),
        device: None,
        volume: 1.0,
        list_devices: false,
        render: None,
        rate: 44_100,
        channels: 2,
        dsp: DspSettings::default(),
        playback: PlaybackSettings::default(),
        list_presets: false,
    };
    let mut it = std::env::args_os().skip(1);
    while let Some(arg) = it.next() {
        let s = arg.to_string_lossy().into_owned();
        let mut value = |name: &str| {
            it.next()
                .ok_or_else(|| format!("{name} erwartet einen Wert"))
        };
        match s.as_str() {
            "-h" | "--help" => {
                print!("{HELP}");
                return Ok(None);
            }
            "-V" | "--version" => {
                println!("jamplayer {}", env!("CARGO_PKG_VERSION"));
                return Ok(None);
            }
            "--list-devices" => a.list_devices = true,
            "--list-presets" => a.list_presets = true,
            "--no-limiter" => a.dsp.limiter = false,
            "--skip-silence" => a.playback.silence.enabled = true,
            "--mono" => a.playback.channels.mode = jam_core::ChannelMode::Mono,
            "--swap-lr" => a.playback.channels.swap_left_right = true,
            "--mix-lfe" => a.playback.channels.mix_lfe = true,
            "--crossfade" => {
                a.playback.crossfade_ms = value("--crossfade")?
                    .to_string_lossy()
                    .parse()
                    .map_err(|_| "--crossfade: Millisekunden erwartet")?
            }
            "--gap" => {
                a.playback.gap_ms = value("--gap")?
                    .to_string_lossy()
                    .parse()
                    .map_err(|_| "--gap: Millisekunden erwartet")?
            }
            "--replaygain" => {
                a.playback.replay_gain.mode =
                    match value("--replaygain")?.to_string_lossy().as_ref() {
                        "off" => ReplayGainMode::Off,
                        "track" => ReplayGainMode::Track,
                        "album" => ReplayGainMode::Album,
                        other => return Err(format!("--replaygain: unbekannt „{other}“")),
                    }
            }
            "--tempo" | "--pitch" | "--speed" => {
                let name = s.clone();
                let v: f32 = value(&name)?
                    .to_string_lossy()
                    .parse()
                    .map_err(|_| format!("{name}: Zahl erwartet"))?;
                match name.as_str() {
                    "--tempo" => a.playback.tempo = v,
                    "--pitch" => a.playback.pitch_semitones = v,
                    _ => a.playback.speed = v,
                }
            }
            "--rg-preamp" => {
                a.playback.replay_gain.preamp_db =
                    value("--rg-preamp")?
                        .to_string_lossy()
                        .parse()
                        .map_err(|_| "--rg-preamp: Zahl in dB erwartet")?
            }
            "--curve" => {
                a.dsp.volume_curve = match value("--curve")?.to_string_lossy().as_ref() {
                    "linear" => VolumeCurve::Linear,
                    "log" => VolumeCurve::Logarithmic,
                    "loudness" => VolumeCurve::Loudness,
                    other => return Err(format!("--curve: unbekannt „{other}“")),
                }
            }
            "--eq-preset" => {
                let name = value("--eq-preset")?.to_string_lossy().into_owned();
                let p = builtin_presets()
                    .into_iter()
                    .find(|p| p.name.eq_ignore_ascii_case(&name))
                    .ok_or_else(|| format!("--eq-preset: unbekannt „{name}“"))?;
                a.dsp.eq.enabled = true;
                a.dsp.eq.preamp_db = p.preamp_db;
                a.dsp.eq.gains_db = p.gains_db;
            }
            "--eq" => {
                let v = value("--eq")?.to_string_lossy().into_owned();
                let gains: Vec<f32> = v
                    .split(',')
                    .map(|x| x.trim().parse::<f32>())
                    .collect::<Result<_, _>>()
                    .map_err(|_| "--eq: Zahlen in dB erwartet")?;
                if gains.len() != BANDS {
                    return Err(format!(
                        "--eq: {BANDS} Werte erwartet, {} erhalten",
                        gains.len()
                    ));
                }
                a.dsp.eq.enabled = true;
                a.dsp.eq.gains_db.copy_from_slice(&gains);
            }
            "--preamp" => {
                a.dsp.eq.enabled = true;
                a.dsp.eq.preamp_db = value("--preamp")?
                    .to_string_lossy()
                    .parse()
                    .map_err(|_| "--preamp: Zahl in dB erwartet")?;
            }
            "--fx" => {
                for fx in value("--fx")?.to_string_lossy().split(',') {
                    match fx.trim() {
                        "echo" => a.dsp.echo.enabled = true,
                        "reverb" => a.dsp.reverb.enabled = true,
                        "chorus" => a.dsp.chorus.enabled = true,
                        "flanger" => a.dsp.flanger.enabled = true,
                        "bass" => a.dsp.bass.enabled = true,
                        "enhancer" => a.dsp.enhancer.enabled = true,
                        "voice" => a.dsp.voice_remover.enabled = true,
                        other => return Err(format!("--fx: unbekannter Effekt „{other}“")),
                    }
                }
            }
            "--device" => a.device = Some(value("--device")?.to_string_lossy().into_owned()),
            "--render" => a.render = Some(value("--render")?.into()),
            "--volume" => {
                let v: f32 = value("--volume")?
                    .to_string_lossy()
                    .parse()
                    .map_err(|_| "--volume: Zahl 0-100 erwartet")?;
                a.volume = (v / 100.0).clamp(0.0, 1.0);
            }
            "--rate" => {
                a.rate = value("--rate")?
                    .to_string_lossy()
                    .parse()
                    .map_err(|_| "--rate: Zahl erwartet")?
            }
            "--channels" => {
                a.channels = value("--channels")?
                    .to_string_lossy()
                    .parse()
                    .map_err(|_| "--channels: Zahl erwartet")?
            }
            _ if s.starts_with("--") => return Err(format!("unbekannte Option {s}")),
            _ => a.files.push(arg.into()),
        }
    }
    Ok(Some(a))
}

fn fmt_time(d: Duration) -> String {
    let s = d.as_secs();
    format!("{}:{:02}", s / 60, s % 60)
}

fn main() -> ExitCode {
    let args = match parse_args() {
        Ok(Some(a)) => a,
        Ok(None) => return ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Fehler: {e}\n\n{HELP}");
            return ExitCode::from(2);
        }
    };
    let result = if args.list_presets {
        run_list_presets();
        Ok(())
    } else if args.list_devices {
        run_list()
    } else if args.files.is_empty() {
        eprint!("Keine Dateien angegeben.\n\n{HELP}");
        return ExitCode::from(2);
    } else if let Some(out) = &args.render {
        run_render(&args, out)
    } else {
        run_play(&args)
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Fehler: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run_list() -> Result<(), String> {
    for d in list_devices().map_err(|e| e.to_string())? {
        let mark = if d.is_default { "*" } else { " " };
        println!("{mark} {:<30} {}", d.id, d.name);
    }
    Ok(())
}

fn run_list_presets() {
    let freqs: Vec<String> = BAND_FREQS
        .iter()
        .map(|f| {
            if *f >= 1000.0 {
                format!("{}k", f / 1000.0)
            } else {
                f.to_string()
            }
        })
        .collect();
    println!("{:<12} {:>6}  {}", "Name", "Vorv.", freqs.join(" "));
    for p in builtin_presets() {
        let g: Vec<String> = p.gains_db.iter().map(|g| format!("{g:+.1}")).collect();
        println!("{:<12} {:>+6.1}  {}", p.name, p.preamp_db, g.join(" "));
    }
}

fn print_event(ev: &PlayerEvent) {
    match ev {
        PlayerEvent::TrackStarted(i) => {
            let dur = i.duration.map(fmt_time).unwrap_or_else(|| "?".into());
            println!(
                "\n▶ {}  [{dur}, {}, {} Bit]",
                i.display_name(),
                i.source_spec,
                i.bits_per_sample.map_or("?".into(), |b| b.to_string())
            );
        }
        PlayerEvent::TrackError { path, message } => {
            eprintln!("\n✗ {}: {message}", path.display())
        }
        _ => {}
    }
}

fn run_render(args: &Args, out: &PathBuf) -> Result<(), String> {
    let spec = AudioSpec::new(args.rate, args.channels);
    let (player, mut pipe) = Player::offline(spec);
    let ws = hound::WavSpec {
        channels: spec.channels,
        sample_rate: spec.sample_rate,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut writer = hound::WavWriter::create(out, ws).map_err(|e| e.to_string())?;
    let mut werr = None;
    player.set_dsp(args.dsp);
    player.set_playback(args.playback);
    player.set_volume(args.volume);
    player.load(args.files.clone());
    let events = render_until_finished(&player, &mut pipe, Duration::from_secs(30), |s| {
        for &x in s {
            if let Err(e) = writer.write_sample(x) {
                werr.get_or_insert(e);
            }
        }
    })
    .map_err(|e| e.to_string())?;
    events.iter().for_each(print_event);
    if let Some(e) = werr {
        return Err(e.to_string());
    }
    let frames = writer.duration();
    writer.finalize().map_err(|e| e.to_string())?;
    println!(
        "\n{} geschrieben: {} ({spec})",
        out.display(),
        fmt_time(spec.duration_of_frames(u64::from(frames)))
    );
    Ok(())
}

fn run_play(args: &Args) -> Result<(), String> {
    let player = Player::open_device(args.device.as_deref()).map_err(|e| e.to_string())?;
    println!("Ausgabe: {}", player.output_spec());
    player.set_dsp(args.dsp);
    player.set_playback(args.playback);
    player.set_volume(args.volume);
    player.load(args.files.clone());

    let (tx, rx) = mpsc::channel::<String>();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            if tx.send(line).is_err() {
                break;
            }
        }
    });

    let mut state = PlayerState::Stopped;
    loop {
        while let Ok(line) = rx.try_recv() {
            let mut parts = line.split_whitespace();
            match parts.next() {
                Some("q") => return Ok(()),
                Some("p") => {
                    if state == PlayerState::Playing {
                        player.pause()
                    } else {
                        player.play()
                    }
                }
                Some("n") => player.next(),
                Some("s") => match parts.next().and_then(|v| v.parse::<f64>().ok()) {
                    Some(sec) if sec >= 0.0 => player.seek(Duration::from_secs_f64(sec)),
                    _ => eprintln!("s SEKUNDEN"),
                },
                Some("+") => player.set_volume((player.volume() + 0.1).min(1.0)),
                Some("-") => player.set_volume((player.volume() - 0.1).max(0.0)),
                _ => {}
            }
        }
        match player.events().recv_timeout(Duration::from_millis(50)) {
            Ok(PlayerEvent::Position {
                position, duration, ..
            }) => {
                let dur = duration.map(fmt_time).unwrap_or_else(|| "?".into());
                print!(
                    "\r  {} / {dur}  Lautstärke {:>3} %   ",
                    fmt_time(position),
                    (player.volume() * 100.0).round()
                );
                use std::io::Write;
                let _ = std::io::stdout().flush();
            }
            Ok(PlayerEvent::StateChanged(s)) => state = s,
            Ok(PlayerEvent::QueueFinished) => {
                println!();
                return Ok(());
            }
            Ok(ev) => print_event(&ev),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return Ok(()),
        }
    }
}
