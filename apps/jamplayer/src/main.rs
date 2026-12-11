//! JamPlayer – Kommandozeilen-Player (Phase 1). Die Skin-Oberfläche folgt ab Phase 3/5.
#![forbid(unsafe_code)]

use std::io::BufRead;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::mpsc;
use std::time::Duration;

use jam_audio::{list_devices, render_until_finished, Player};
use jam_core::{AudioSpec, PlayerEvent, PlayerState};

const HELP: &str = "\
JamPlayer – Audioplayer (Entwicklungsstand: Phase 1, Kommandozeile)

Aufruf:
  jamplayer [OPTIONEN] DATEI...

Optionen:
  --device ID          Ausgabegerät (siehe --list-devices), sonst Standardgerät
  --volume 0-100       Lautstärke in Prozent (Standard 100)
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
    let result = if args.list_devices {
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
