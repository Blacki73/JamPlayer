//! JamPlayer – Audioplayer. Standard ist die Skin-Oberfläche (Hauptformular eines Skins als
//! Fenster, Testversion T5: Skinwahl, Sitzung, Drag & Drop); mit `--tui` Terminal-Oberfläche,
//! mit `--line` Zeilenmodus.
#![forbid(unsafe_code)]

use std::ffi::OsString;
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::mpsc;
use std::time::Duration;

mod desktop;
mod infowin;
mod skinwin;
mod start;
#[cfg(test)]
mod testskin;
mod textedit;
// Byte-Builder für synthetische Skin-Dateien (ACS3 A/B) aus den Tests von jam-skin-format
#[cfg(test)]
#[path = "../../../crates/jam-skin-format/tests/common/mod.rs"]
mod skin_bytes;
mod tui;

use jam_audio::{list_devices, Player};
use jam_core::{AudioSpec, PlaybackSettings, PlayerEvent, PlayerState, ReplayGainMode};
use jam_dsp::{builtin_presets, DspSettings, VolumeCurve, BANDS, BAND_FREQS};
use jam_playlist::{formats, ItemRef, PlayMode, PlaylistId, Repeat};
use jam_session::collect::collect;
use jam_session::Session;

const HELP: &str = "\
JamPlayer – Audioplayer mit Skin-Oberfläche (Testversion 0.3)

Aufruf:
  jamplayer [--skin DATEI] [EINGABE...]   Skin-Oberfläche; mit Eingaben neue Playlist ab dem
                                          ersten Titel, ohne: letzte Sitzung (gestoppt)
  jamplayer --tui [OPTIONEN] [EINGABE...] Terminal-Oberfläche (ohne Eingaben: letzte Sitzung)
  jamplayer --line [OPTIONEN] [EINGABE...] Zeilenmodus

Skinwahl: --skin, sonst der zuletzt benutzte Skin, sonst der erste Skin (.acs5/.acs4/.acs3) in
$XDG_DATA_HOME/jamplayer/skins (Standard ~/.local/share/jamplayer/skins). --skin nimmt einen
Pfad oder den Namen eines Skins in diesem Ordner (mit oder ohne Endung, z. B. --skin Fantasy). Dateien und Ordner
lassen sich auf das Fenster ziehen (an die Playlist angehängt). Ohne Audiogerät öffnet das
Fenster trotzdem; die Wiedergabe läuft dann ohne Ton.
Hinweise zu Skins (z. B. nicht unterstützte Quellen) mit JAMPLAYER_DEBUG=1 auf stderr.

Desktop: Skin- und Terminal-Oberfläche melden sich per MPRIS am Session-Bus an (Medientasten,
playerctl, Desktop-Steuerung). Läuft JamPlayer schon, übergibt ein weiterer Aufruf seine Eingaben
an die laufende Instanz (angehängt, der erste neue Titel spielt) und endet; ohne Eingaben holt er
deren Fenster nach vorn. --new-instance startet trotzdem eine weitere Instanz.

EINGABE: Audiodatei, Ordner (rekursiv; CUE-Sheets ersetzen ihre Abbilddatei), Playlist
(.m3u/.m3u8/.pls/.xspf/.cue) oder URL (URLs werden erst ab Phase 11 abgespielt).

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
  --shuffle            Zufällige Reihenfolge
  --repeat M           off | track | all
  --codepage NAME      Kodierung älterer Playlists ohne UTF-8 (Standard windows-1252)
  --save-playlist DATEI  Zusammengestellte Playlist speichern (.m3u/.m3u8/.pls/.xspf)
  --session DATEI      Sitzungsdatei (Standard ~/.config/jamplayer/session.json)
  --no-session         Sitzung weder laden noch speichern
  --skin DATEI         Skin (.acs5/.acs4/.acs3) für das Fenster; Schließen beendet und
                       speichert die Sitzung (mit dem Skin)
  --tui                Terminal-Oberfläche statt Skin-Fenster
  --line               Zeilenmodus statt Terminal-Oberfläche (Steuerung über Eingabezeilen)
  --new-instance       Eigene Instanz, auch wenn JamPlayer schon läuft
  --list-presets       Equalizer-Voreinstellungen auflisten
  --list-devices       Ausgabegeräte auflisten
  --render AUS.wav     Ohne Gerät in eine WAV-Datei (32 Bit float) rendern
  --rate HZ            Abtastrate für --render (Standard 44100)
  --channels N         Kanäle für --render (Standard 2)
  --                   Ende der Optionen: alles Weitere sind Eingaben (z. B. Dateien mit -)
  -h, --help           Diese Hilfe
  -V, --version        Version

Im Terminal startet eine Oberfläche (Tastenhilfe in der Fußzeile, Ende mit Strg+Q).
Zeilenmodus (--line oder ohne Terminal), Eingabe + Enter:
  p  Pause/Fortsetzen   n / b  nächster / vorheriger Titel   j NR  Titel NR spielen
  s SEK  springen       + / -  Lautstärke   l  Playlist zeigen   r  Wiederholmodus wechseln
  z  Zufall an/aus      k  nach diesem Titel anhalten   m  Lesezeichen setzen   q  Beenden
";

/// Welche Einstellungsgruppen ausdrücklich angegeben wurden (gelten auch beim Fortsetzen).
#[derive(Default)]
struct Given {
    volume: bool,
    dsp: bool,
    playback: bool,
}

struct Args {
    files: Vec<OsString>,
    line: bool,
    tui: bool,
    /// `--new-instance`: nicht an eine laufende Instanz übergeben (U1).
    new_instance: bool,
    skin: Option<PathBuf>,
    given: Given,
    session_file: Option<PathBuf>,
    mode: PlayMode,
    codepage: &'static encoding_rs::Encoding,
    save_playlist: Option<PathBuf>,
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

/// Alle Optionen (für die Fehlermeldung „meinten Sie …“; BUG-012).
const KNOWN_OPTIONS: &[&str] = &[
    "-h",
    "--help",
    "-V",
    "--version",
    "--device",
    "--volume",
    "--curve",
    "--eq-preset",
    "--eq",
    "--preamp",
    "--fx",
    "--no-limiter",
    "--crossfade",
    "--gap",
    "--skip-silence",
    "--replaygain",
    "--rg-preamp",
    "--tempo",
    "--pitch",
    "--speed",
    "--mono",
    "--swap-lr",
    "--mix-lfe",
    "--shuffle",
    "--repeat",
    "--codepage",
    "--save-playlist",
    "--session",
    "--no-session",
    "--skin",
    "--tui",
    "--line",
    "--new-instance",
    "--list-presets",
    "--list-devices",
    "--render",
    "--rate",
    "--channels",
];

/// Editierabstand (Levenshtein) zweier kurzer Zeichenketten.
fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut cur = vec![i + 1; b.len() + 1];
        for (j, cb) in b.iter().enumerate() {
            let sub = prev[j] + usize::from(ca != *cb);
            cur[j + 1] = sub.min(prev[j + 1] + 1).min(cur[j] + 1);
        }
        prev = cur;
    }
    prev[b.len()]
}

/// Meldung zu einer unbekannten Option, mit Vorschlag: Vergleich ohne führende Bindestriche und
/// ohne Groß-/Kleinschreibung, gleich oder Abstand ≤ 2 (Rückfrage 145).
fn unknown_option(arg: &str) -> String {
    let core = |s: &str| s.trim_start_matches('-').to_lowercase();
    let want = core(arg.split('=').next().unwrap_or(arg));
    let best = KNOWN_OPTIONS
        .iter()
        .filter(|o| o.starts_with("--"))
        .map(|o| (edit_distance(&want, &core(o)), *o))
        .filter(|(d, o)| *d <= 2.min(core(o).len() / 2))
        .min_by_key(|(d, _)| *d);
    match best {
        Some((_, o)) => format!("Unbekannte Option „{arg}“ – meinten Sie „{o}“?"),
        None => format!("Unbekannte Option „{arg}“"),
    }
}

fn parse_args() -> Result<Option<Args>, String> {
    parse_args_from(std::env::args_os().skip(1))
}

/// Argumente auswerten (ohne Programmnamen). `--` beendet die Optionen; ein einzelnes `-` ist
/// eine Eingabe; jedes andere Argument mit `-` am Anfang muss eine bekannte Option sein.
fn parse_args_from(args: impl IntoIterator<Item = OsString>) -> Result<Option<Args>, String> {
    let mut a = Args {
        files: Vec::new(),
        line: false,
        tui: false,
        new_instance: false,
        skin: None,
        given: Given::default(),
        session_file: jam_session::state::default_path(),
        mode: PlayMode::default(),
        codepage: jam_playlist::text::DEFAULT_FALLBACK,
        save_playlist: None,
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
    let mut it = args.into_iter();
    let mut only_inputs = false;
    while let Some(arg) = it.next() {
        if only_inputs {
            a.files.push(arg);
            continue;
        }
        let s = arg.to_string_lossy().into_owned();
        if s == "--" {
            only_inputs = true;
            continue;
        }
        match s.as_str() {
            "--volume" => a.given.volume = true,
            "--curve" | "--eq-preset" | "--eq" | "--preamp" | "--fx" | "--no-limiter" => {
                a.given.dsp = true
            }
            "--skip-silence" | "--mono" | "--swap-lr" | "--mix-lfe" | "--crossfade" | "--gap"
            | "--replaygain" | "--tempo" | "--pitch" | "--speed" | "--rg-preamp" => {
                a.given.playback = true
            }
            _ => {}
        }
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
            "--shuffle" => a.mode.shuffle = true,
            "--repeat" => {
                a.mode.repeat = match value("--repeat")?.to_string_lossy().as_ref() {
                    "off" => Repeat::Off,
                    "track" => Repeat::Track,
                    "all" => Repeat::Playlist,
                    v => return Err(format!("--repeat: unbekannter Modus {v}")),
                }
            }
            "--codepage" => {
                let v = value("--codepage")?;
                a.codepage = encoding_rs::Encoding::for_label(v.to_string_lossy().as_bytes())
                    .ok_or_else(|| {
                        format!("--codepage: unbekannte Kodierung {}", v.to_string_lossy())
                    })?;
            }
            "--save-playlist" => a.save_playlist = Some(value("--save-playlist")?.into()),
            "--session" => a.session_file = Some(value("--session")?.into()),
            "--no-session" => a.session_file = None,
            "--line" => a.line = true,
            "--tui" => a.tui = true,
            "--new-instance" => a.new_instance = true,
            "--skin" => a.skin = Some(value("--skin")?.into()),
            _ if s.starts_with('-') && s != "-" => return Err(unknown_option(&s)),
            _ => a.files.push(arg),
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
            // nichts starten; kurze Meldung statt der ganzen Hilfe (BUG-012)
            eprintln!("Fehler: {e}\nHilfe: jamplayer --help");
            return ExitCode::from(2);
        }
    };
    // Standard: Skin-Oberfläche (T5)
    if !args.tui && !args.line && args.render.is_none() && !args.list_devices && !args.list_presets
    {
        return match run_skin(&args) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("Fehler: {e}");
                ExitCode::FAILURE
            }
        };
    }
    let result = if args.list_presets {
        run_list_presets();
        Ok(())
    } else if args.list_devices {
        run_list()
    } else if args.files.is_empty() && (args.render.is_some() || args.session_file.is_none()) {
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

fn print_event(ev: &PlayerEvent, session: &Session) {
    match ev {
        PlayerEvent::TrackStarted(i) => {
            let dur = i.duration.map(fmt_time).unwrap_or_else(|| "?".into());
            let name = session
                .now_playing_entry()
                .map(|e| e.display_name())
                .unwrap_or_else(|| i.display_name());
            println!(
                "\n▶ {name}  [{dur}, {}, {} Bit]",
                i.source_spec,
                i.bits_per_sample.map_or("?".into(), |b| b.to_string())
            );
        }
        PlayerEvent::TrackError { path, message, .. } => {
            eprintln!("\n✗ {}: {message}", path.display())
        }
        _ => {}
    }
}

/// Playlist aus den Eingaben zusammenstellen.
fn build_session(args: &Args, player: Player) -> Result<(Session, PlaylistId), String> {
    player.set_dsp(args.dsp);
    player.set_playback(args.playback);
    player.set_volume(args.volume);
    let mut session = Session::new(player, seed());
    session.nav.set_mode(args.mode);
    let c = collect(&args.files, args.codepage);
    for (p, e) in &c.errors {
        eprintln!("✗ {}: {e}", p.display());
    }
    if c.entries.is_empty() {
        return Err("keine abspielbaren Einträge gefunden".into());
    }
    let id = session.playlists.create("Standard");
    let list = session.playlists.get_mut(id).map_err(|e| e.to_string())?;
    list.add(c.entries).map_err(|e| e.to_string())?;
    if let Some(out) = &args.save_playlist {
        formats::write(out, list.entries()).map_err(|e| format!("{}: {e}", out.display()))?;
        println!("Playlist gespeichert: {}", out.display());
    }
    Ok((session, id))
}

/// Skin-Oberfläche: Skinwahl, Sitzung aus Eingaben bzw. gespeicherter Sitzung, Fenster,
/// Speichern beim Beenden (T5).
/// Eine Instanz (U1): an eine laufende Instanz übergeben (`None` = dieser Aufruf endet), sonst
/// am Desktop anmelden (MPRIS; ohne Session-Bus `Some(None)`).
fn desktop_or_hand_over(args: &Args) -> Option<Option<desktop::Desktop>> {
    // „-“ (Standardeingabe) lässt sich nicht übergeben
    let stdin = args.files.iter().any(|f| f == "-");
    if args.new_instance || stdin {
        return Some(desktop::Desktop::start(args.new_instance));
    }
    let files: Vec<PathBuf> = args.files.iter().map(PathBuf::from).collect();
    if desktop::handed_over(&files) {
        return None;
    }
    match desktop::Desktop::start(false) {
        Some(d) => Some(Some(d)),
        // inzwischen gestartete Instanz (Wettlauf): doch übergeben
        None if desktop::handed_over(&files) => None,
        None => Some(None),
    }
}

fn run_skin(args: &Args) -> Result<(), String> {
    let Some(desk) = desktop_or_hand_over(args) else {
        return Ok(());
    };
    let saved = match &args.session_file {
        Some(p) => match jam_session::state::SessionState::load(p) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("Warnung: Sitzung nicht geladen ({}): {e}", p.display());
                None
            }
        },
        None => None,
    };
    let dir = start::skins_dir();
    let skin = start::choose_skin(
        args.skin.as_deref(),
        saved.as_ref().and_then(|s| s.skin.as_deref()),
        dir.as_deref(),
    )?;
    let mut entries = Vec::new();
    if !args.files.is_empty() {
        let c = collect(&args.files, args.codepage);
        for (p, e) in &c.errors {
            eprintln!("✗ {}: {e}", p.display());
        }
        if c.entries.is_empty() {
            return Err("keine abspielbaren Einträge gefunden".into());
        }
        entries = c.entries;
    }
    let device = args.device.clone();
    let mode = args.mode;
    let dsp = args.given.dsp.then_some(args.dsp);
    let playback = args.given.playback.then_some(args.playback);
    let player = move || -> Result<Player, String> {
        // Ohne Audiogerät: stummer Ausgabeweg, Meldung einmal (Rückfrage 138)
        let p = match Player::open_device(device.as_deref()) {
            Ok(p) => p,
            Err(e) => {
                static WARNED: std::sync::atomic::AtomicBool =
                    std::sync::atomic::AtomicBool::new(false);
                if !WARNED.swap(true, std::sync::atomic::Ordering::Relaxed) {
                    eprintln!("Kein Audiogerät verfügbar ({e}); Wiedergabe ohne Ton.");
                    alsa_diagnostics();
                }
                Player::open_silent(AudioSpec::new(44_100, 2))
            }
        };
        if let Some(d) = dsp {
            p.set_dsp(d);
        }
        if let Some(pb) = playback {
            p.set_playback(pb);
        }
        Ok(p)
    };
    let overrides = start::Overrides {
        volume: args.given.volume.then_some(args.volume),
    };
    let session = start::start_session(entries, saved.as_ref(), overrides, player.clone(), seed())?;
    let session = session.map(|mut s| {
        if !args.files.is_empty() {
            s.nav.set_mode(mode);
        }
        s
    });
    // Drag & Drop ohne Sitzung: Gerät erst dann öffnen
    let opener: skinwin::SessionOpener = Box::new(move || {
        let p = player()?;
        if let Some(v) = overrides.volume {
            p.set_volume(v);
        }
        Ok(Session::new(p, seed()))
    });
    let windows = skinwin::Windows {
        equalizer: saved.as_ref().is_some_and(|s| s.equalizer_window),
        layout: saved
            .as_ref()
            .map(|s| s.windows.clone())
            .unwrap_or_default(),
        close_to_tray: saved.as_ref().is_some_and(|s| s.close_to_tray),
    };
    let (session, skin, windows) = skinwin::run(&skin, session, Some(opener), desk, windows)?;
    if let Some(path) = &args.session_file {
        let mut st = start::state_to_save(session.as_ref(), saved, &skin);
        st.equalizer_window = windows.equalizer;
        st.windows = windows.layout;
        st.close_to_tray = windows.close_to_tray;
        if let Err(e) = st.save(path) {
            eprintln!("Sitzung nicht gespeichert ({}): {e}", path.display());
        }
    }
    Ok(())
}

fn seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(1)
        ^ u64::from(std::process::id())
}

fn run_render(args: &Args, out: &PathBuf) -> Result<(), String> {
    let spec = AudioSpec::new(args.rate, args.channels);
    let (player, mut pipe) = Player::offline(spec);
    let (mut session, _) = build_session(args, player)?;
    let ws = hound::WavSpec {
        channels: spec.channels,
        sample_rate: spec.sample_rate,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut writer = hound::WavWriter::create(out, ws).map_err(|e| e.to_string())?;
    if !session.play() {
        return Err("nichts abspielbar".into());
    }
    let mut buf = vec![0.0f32; 4096 * usize::from(spec.channels)];
    let mut idle = std::time::Instant::now();
    'outer: loop {
        let n = pipe.pull(&mut buf);
        for &x in &buf[..n] {
            writer.write_sample(x).map_err(|e| e.to_string())?;
        }
        while let Some(ev) = session.poll_one() {
            print_event(&ev, &session);
            if ev == PlayerEvent::QueueFinished {
                break 'outer;
            }
        }
        if n > 0 {
            idle = std::time::Instant::now();
        } else {
            if idle.elapsed() > Duration::from_secs(30) {
                return Err("Zeitüberschreitung beim Offline-Rendering".into());
            }
            std::thread::sleep(Duration::from_millis(1));
        }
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

fn print_playlist(session: &Session, id: PlaylistId) {
    let Some(list) = session.playlists.get(id) else {
        return;
    };
    let playing = session.now_playing().map(|n| n.0.entry);
    println!();
    for (i, e) in list.entries().iter().enumerate() {
        let mark = if Some(e.id) == playing { "▶" } else { " " };
        let q = session
            .nav
            .queue_position(ItemRef {
                playlist: id,
                entry: e.id,
            })
            .map(|q| format!("[{q}] "))
            .unwrap_or_default();
        let dur = e.duration.map(fmt_time).unwrap_or_default();
        println!("{mark}{:>4}. {q}{}  {dur}", i + 1, e.display_name());
    }
    let mode = session.nav.mode();
    println!(
        "  {} Einträge, {}  ·  Wiederholen: {:?}  ·  Zufall: {}",
        list.len(),
        fmt_time(list.total_duration()),
        mode.repeat,
        if mode.shuffle { "an" } else { "aus" }
    );
}

fn run_play(args: &Args) -> Result<(), String> {
    use std::io::IsTerminal;
    let use_tui =
        args.tui || !args.line && std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
    // eine Instanz und MPRIS nur für die Terminal-Oberfläche (U1)
    let desk = if use_tui {
        match desktop_or_hand_over(args) {
            Some(d) => d,
            None => return Ok(()),
        }
    } else {
        None
    };
    let player = match Player::open_device(args.device.as_deref()) {
        Ok(p) => p,
        // Terminal-Oberfläche ohne Audiogerät wie die Skin-Oberfläche: ohne Ton (Rückfrage 138;
        // U1, Steuerung per MPRIS auch ohne Gerät)
        Err(e) if use_tui => {
            eprintln!("Kein Audiogerät verfügbar ({e}); Wiedergabe ohne Ton.");
            alsa_diagnostics();
            Player::open_silent(AudioSpec::new(44_100, 2))
        }
        Err(e) => return Err(e.to_string()),
    };
    println!("Ausgabe: {}", player.output_spec());
    let (mut session, list_id) = if args.files.is_empty() {
        restore_session(args, player)?
    } else {
        let mut s = build_session(args, player)?;
        if !s.0.play() {
            return Err("nichts abspielbar".into());
        }
        s
    };
    let result = if use_tui {
        tui::run(&mut session, desk)
    } else {
        play_loop(&mut session, list_id)
    };
    if let Some(path) = &args.session_file {
        // den Skin der Skin-Oberfläche behalten (T5)
        let mut st = session.snapshot();
        st.skin = jam_session::state::SessionState::load(path)
            .ok()
            .flatten()
            .and_then(|s| s.skin);
        match st.save(path) {
            Ok(()) => println!("Sitzung gespeichert: {}", path.display()),
            Err(e) => eprintln!("Sitzung nicht gespeichert ({}): {e}", path.display()),
        }
    }
    result
}

/// Letzte Sitzung laden; ausdrücklich angegebene Einstellungen gelten zusätzlich.
fn restore_session(args: &Args, player: Player) -> Result<(Session, PlaylistId), String> {
    let path = args.session_file.as_ref().ok_or("keine Sitzungsdatei")?;
    let state = jam_session::state::SessionState::load(path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .ok_or_else(|| {
            format!(
                "keine Eingaben und keine gespeicherte Sitzung ({})",
                path.display()
            )
        })?;
    let mut session = Session::new(player, seed());
    session.restore(&state);
    if args.given.volume {
        session.player().set_volume(args.volume);
    }
    if args.given.dsp {
        session.player().set_dsp(args.dsp);
    }
    if args.given.playback {
        session.player().set_playback(args.playback);
    }
    let list_id = session
        .now_playing()
        .map(|n| n.0.playlist)
        .or_else(|| session.nav.current().map(|c| c.playlist))
        .or_else(|| session.playlists.active())
        .ok_or("gespeicherte Sitzung ist leer")?;
    if !session.resume() {
        return Err("nichts abspielbar".into());
    }
    println!("Sitzung fortgesetzt: {}", path.display());
    Ok((session, list_id))
}

fn play_loop(session: &mut Session, list_id: PlaylistId) -> Result<(), String> {
    let (tx, rx) = mpsc::channel::<String>();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            if tx.send(line).is_err() {
                break;
            }
        }
    });

    loop {
        while let Ok(line) = rx.try_recv() {
            let mut parts = line.split_whitespace();
            match parts.next() {
                Some("q") => return Ok(()),
                Some("p") => session.toggle_pause(),
                Some("n") => {
                    session.next_track();
                }
                Some("b") => {
                    session.previous_track();
                }
                Some("j") => {
                    let n = parts.next().and_then(|v| v.parse::<usize>().ok());
                    let entry = n.and_then(|n| {
                        session
                            .playlists
                            .get(list_id)?
                            .entries()
                            .get(n.checked_sub(1)?)
                            .map(|e| e.id)
                    });
                    match entry {
                        Some(entry) => {
                            session.play_item(ItemRef {
                                playlist: list_id,
                                entry,
                            });
                        }
                        None => eprintln!("j NUMMER (siehe l)"),
                    }
                }
                Some("s") => match parts.next().and_then(|v| v.parse::<f64>().ok()) {
                    Some(sec) if sec >= 0.0 => session.seek(Duration::from_secs_f64(sec)),
                    _ => eprintln!("s SEKUNDEN"),
                },
                Some("+") => {
                    let p = session.player();
                    p.set_volume((p.volume() + 0.1).min(1.0))
                }
                Some("-") => {
                    let p = session.player();
                    p.set_volume((p.volume() - 0.1).max(0.0))
                }
                Some("l") => print_playlist(session, list_id),
                Some("r") => {
                    let mut m = session.nav.mode();
                    m.repeat = match m.repeat {
                        Repeat::Off => Repeat::Playlist,
                        Repeat::Playlist => Repeat::Track,
                        Repeat::Track => Repeat::Off,
                    };
                    session.nav.set_mode(m);
                    session.refresh();
                    println!("\nWiederholen: {:?}", m.repeat);
                }
                Some("z") => {
                    let mut m = session.nav.mode();
                    m.shuffle = !m.shuffle;
                    session.nav.set_mode(m);
                    session.refresh();
                    println!("\nZufall: {}", if m.shuffle { "an" } else { "aus" });
                }
                Some("k") => {
                    session.nav.stop_after_current = !session.nav.stop_after_current;
                    session.refresh();
                    println!(
                        "\nNach diesem Titel anhalten: {}",
                        if session.nav.stop_after_current {
                            "ja"
                        } else {
                            "nein"
                        }
                    );
                }
                Some("m") if session.add_bookmark(None) => {
                    let b = session.bookmarks.all().last().expect("eben angelegt");
                    println!("\nLesezeichen: {} bei {}", b.name, fmt_time(b.position));
                }
                _ => {}
            }
        }
        while let Some(ev) = session.poll_one() {
            match ev {
                PlayerEvent::Position {
                    position, duration, ..
                } => {
                    let dur = duration.map(fmt_time).unwrap_or_else(|| "?".into());
                    let paused = if session.state() == PlayerState::Paused {
                        "  (Pause)"
                    } else {
                        ""
                    };
                    print!(
                        "\r  {} / {dur}  Lautstärke {:>3} %{paused}   ",
                        fmt_time(position),
                        (session.player().volume() * 100.0).round()
                    );
                    let _ = std::io::stdout().flush();
                }
                PlayerEvent::QueueFinished => {
                    println!();
                    return Ok(());
                }
                ev => print_event(&ev, session),
            }
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Abgefangene Meldungen der ALSA-Bibliothek (BUG-015) nur mit `JAMPLAYER_DEBUG` ausgeben.
fn alsa_diagnostics() {
    let m = jam_audio::take_alsa_messages();
    if skinwin::debug_enabled() && !m.is_empty() {
        eprint!("{m}");
    }
}

#[cfg(test)]
mod arg_tests {
    use super::*;

    fn parse(v: &[&str]) -> Result<Option<Args>, String> {
        parse_args_from(v.iter().map(OsString::from))
    }

    /// BUG-012: `-skin` (ein Bindestrich) ist eine unbekannte Option mit Vorschlag, keine
    /// Eingabe; nichts wird gestartet (Exit 2 in `main`).
    #[test]
    fn unknown_option_with_suggestion() {
        let e = parse(&["-skin", "Galantis.acs3", "musik/"]).err().unwrap();
        assert_eq!(e, "Unbekannte Option „-skin“ – meinten Sie „--skin“?");
        let e = parse(&["--sesion", "x"]).err().unwrap();
        assert!(e.contains("meinten Sie „--session“?"), "{e}");
        let e = parse(&["-TUI"]).err().unwrap();
        assert!(e.contains("„--tui“"), "{e}");
        let e = parse(&["--volum", "50"]).err().unwrap();
        assert!(e.contains("„--volume“"), "{e}");
        // ohne passende Option kein Vorschlag
        let e = parse(&["--xyzzy-plugh"]).err().unwrap();
        assert_eq!(e, "Unbekannte Option „--xyzzy-plugh“");
        let e = parse(&["-x"]).err().unwrap();
        assert!(e.starts_with("Unbekannte Option „-x“"), "{e}");
    }

    /// `-` allein und alles nach `--` sind Eingaben; Werte mit `-` (z. B. `--pitch -3`) bleiben
    /// Werte; bekannte Optionen wie bisher.
    #[test]
    fn dash_inputs_and_values() {
        let a = parse(&["--skin", "S.acs3", "-", "--", "-skin", "--tui"])
            .unwrap()
            .unwrap();
        assert_eq!(a.skin.as_deref(), Some(std::path::Path::new("S.acs3")));
        assert_eq!(a.files, ["-", "-skin", "--tui"].map(OsString::from));
        assert!(!a.tui);
        let a = parse(&["--pitch", "-3", "x.flac"]).unwrap().unwrap();
        assert_eq!(a.playback.pitch_semitones, -3.0);
        assert_eq!(a.files, [OsString::from("x.flac")]);
    }

    /// Jede Option der Hilfe ist bekannt (Vorschläge vollständig).
    #[test]
    fn known_options_cover_help() {
        for word in HELP.split(|c: char| c.is_whitespace() || c == ',' || c == '(' || c == ')') {
            let w = word.trim_end_matches(['.', ':', ';']);
            if w.starts_with("--")
                && w.len() > 2
                && w.chars()
                    .skip(2)
                    .all(|c| c.is_ascii_lowercase() || c == '-')
            {
                assert!(KNOWN_OPTIONS.contains(&w), "{w} fehlt in KNOWN_OPTIONS");
            }
        }
    }
}
