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

mod actnames;
mod clock;
mod convwin;
mod covers;
mod deskint;
mod desktop;
mod i18n;
mod infowin;
mod keys;
mod lyricsync;
mod msgwin;
mod namewin;
mod pcsearch;
mod pcwin;
mod pwprops;
mod radio;
mod rbrowser;
mod rbwin;
mod sched;
mod schedwin;
mod settingswin;
mod signals;
mod skinwin;
mod smartwin;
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

/// Hilfetext (`lang/help.*.txt`, V5).
fn help() -> &'static str {
    i18n::help()
}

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
    /// D2: `--scale <Prozent|auto>`: `Some(None)` = automatisch; hat Vorrang vor der Einstellung
    scale: Option<Option<u16>>,
    given: Given,
    session_file: Option<PathBuf>,
    mode: PlayMode,
    codepage: &'static encoding_rs::Encoding,
    save_playlist: Option<PathBuf>,
    device: Option<String>,
    volume: f32,
    list_devices: bool,
    /// `--list-devices --all` (S13)
    list_all: bool,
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
    "--action-names",
    "--skin-report",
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
    "--scale",
    "--tui",
    "--line",
    "--new-instance",
    "--list-presets",
    "--list-devices",
    "--all",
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
        Some((_, o)) => i18n::trf("cli.unknown_option_hint", &[("arg", arg), ("option", o)]),
        None => i18n::trf("cli.unknown_option", &[("arg", arg)]),
    }
}

/// Meldung `key` zur Option `option` (V7: übersetzt).
fn opt_err(key: &'static str, option: &str) -> String {
    i18n::trf(key, &[("option", option)])
}

/// Meldung `key` zur Option `option` mit dem Wert `value`.
fn value_err(key: &'static str, option: &str, value: &str) -> String {
    i18n::trf(key, &[("option", option), ("value", value)])
}

/// an/aus im Zeilenmodus.
fn on_off(on: bool) -> &'static str {
    i18n::tr(if on { "line.on" } else { "line.off" })
}

/// Wiederholen im Zeilenmodus.
fn repeat_text(r: Repeat) -> &'static str {
    i18n::tr(match r {
        Repeat::Off => "line.repeat.off",
        Repeat::Track => "line.repeat.track",
        Repeat::Playlist => "line.repeat.all",
    })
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
        scale: None,
        given: Given::default(),
        session_file: jam_session::state::default_path(),
        mode: PlayMode::default(),
        codepage: jam_playlist::text::DEFAULT_FALLBACK,
        save_playlist: None,
        device: None,
        volume: 1.0,
        list_devices: false,
        list_all: false,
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
        let mut value = |name: &str| it.next().ok_or_else(|| opt_err("cli.needs_value", name));
        match s.as_str() {
            "-h" | "--help" => {
                print!("{}", help());
                return Ok(None);
            }
            "-V" | "--version" => {
                println!("JAM|Player {}", env!("CARGO_PKG_VERSION"));
                return Ok(None);
            }
            // eigene Aktionsnamen als Markdown (F6c)
            "--action-names" => {
                print!("{}", actnames::table_markdown());
                return Ok(None);
            }
            // H5b: Bericht zur Bedienbarkeit eines Skins (Markdown)
            "--skin-report" => {
                let f = value("--skin-report")?;
                print!(
                    "{}",
                    skinwin::skinreport::skin_report(std::path::Path::new(&f))?
                );
                return Ok(None);
            }
            "--list-devices" => a.list_devices = true,
            "--all" => a.list_all = true,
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
                    .map_err(|_| opt_err("cli.expects_ms", "--crossfade"))?
            }
            "--gap" => {
                a.playback.gap_ms = value("--gap")?
                    .to_string_lossy()
                    .parse()
                    .map_err(|_| opt_err("cli.expects_ms", "--gap"))?
            }
            "--replaygain" => {
                a.playback.replay_gain.mode =
                    match value("--replaygain")?.to_string_lossy().as_ref() {
                        "off" => ReplayGainMode::Off,
                        "track" => ReplayGainMode::Track,
                        "album" => ReplayGainMode::Album,
                        other => return Err(value_err("cli.unknown_value", "--replaygain", other)),
                    }
            }
            "--tempo" | "--pitch" | "--speed" => {
                let name = s.clone();
                let v: f32 = value(&name)?
                    .to_string_lossy()
                    .parse()
                    .map_err(|_| opt_err("cli.expects_number", &name))?;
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
                        .map_err(|_| opt_err("cli.expects_db", "--rg-preamp"))?
            }
            "--curve" => {
                a.dsp.volume_curve = match value("--curve")?.to_string_lossy().as_ref() {
                    "linear" => VolumeCurve::Linear,
                    "log" => VolumeCurve::Logarithmic,
                    "loudness" => VolumeCurve::Loudness,
                    other => return Err(value_err("cli.unknown_value", "--curve", other)),
                }
            }
            "--eq-preset" => {
                let name = value("--eq-preset")?.to_string_lossy().into_owned();
                let p = builtin_presets()
                    .into_iter()
                    .find(|p| p.name.eq_ignore_ascii_case(&name))
                    .ok_or_else(|| value_err("cli.unknown_value", "--eq-preset", &name))?;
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
                    .map_err(|_| opt_err("cli.expects_db_list", "--eq"))?;
                if gains.len() != BANDS {
                    return Err(i18n::trf(
                        "cli.eq_count",
                        &[
                            ("option", "--eq"),
                            ("n", &BANDS.to_string()),
                            ("got", &gains.len().to_string()),
                        ],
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
                    .map_err(|_| opt_err("cli.expects_db", "--preamp"))?;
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
                        other => return Err(value_err("cli.unknown_effect", "--fx", other)),
                    }
                }
            }
            "--device" => a.device = Some(value("--device")?.to_string_lossy().into_owned()),
            "--render" => a.render = Some(value("--render")?.into()),
            "--volume" => {
                let v: f32 = value("--volume")?
                    .to_string_lossy()
                    .parse()
                    .map_err(|_| opt_err("cli.expects_volume", "--volume"))?;
                a.volume = (v / 100.0).clamp(0.0, 1.0);
            }
            "--rate" => {
                a.rate = value("--rate")?
                    .to_string_lossy()
                    .parse()
                    .map_err(|_| opt_err("cli.expects_number", "--rate"))?
            }
            "--channels" => {
                a.channels = value("--channels")?
                    .to_string_lossy()
                    .parse()
                    .map_err(|_| opt_err("cli.expects_number", "--channels"))?
            }
            "--shuffle" => a.mode.shuffle = true,
            "--repeat" => {
                a.mode.repeat = match value("--repeat")?.to_string_lossy().as_ref() {
                    "off" => Repeat::Off,
                    "track" => Repeat::Track,
                    "all" => Repeat::Playlist,
                    v => return Err(value_err("cli.unknown_mode", "--repeat", v)),
                }
            }
            "--codepage" => {
                let v = value("--codepage")?;
                a.codepage = encoding_rs::Encoding::for_label(v.to_string_lossy().as_bytes())
                    .ok_or_else(|| {
                        value_err("cli.unknown_codepage", "--codepage", &v.to_string_lossy())
                    })?;
            }
            "--save-playlist" => a.save_playlist = Some(value("--save-playlist")?.into()),
            "--session" => a.session_file = Some(value("--session")?.into()),
            "--no-session" => a.session_file = None,
            "--line" => a.line = true,
            "--tui" => a.tui = true,
            "--new-instance" => a.new_instance = true,
            "--skin" => a.skin = Some(value("--skin")?.into()),
            "--scale" => a.scale = Some(parse_scale(&value("--scale")?.to_string_lossy())?),
            _ if s.starts_with('-') && s != "-" => return Err(unknown_option(&s)),
            _ => a.files.push(arg),
        }
    }
    Ok(Some(a))
}

/// D2: Wert von `--scale`: `auto` oder Prozent 100 … 300 (auf 5-%-Schritte gerundet).
fn parse_scale(v: &str) -> Result<Option<u16>, String> {
    let v = v.trim().trim_end_matches('%').trim();
    if v.eq_ignore_ascii_case("auto") {
        return Ok(None);
    }
    match v.parse::<u16>() {
        Ok(p) if (100..=300).contains(&p) => Ok(Some(jam_session::settings::clamp_ui_scale(p))),
        _ => Err(opt_err("cli.expects_scale", "--scale")),
    }
}

fn fmt_time(d: Duration) -> String {
    let s = d.as_secs();
    format!("{}:{:02}", s / 60, s % 60)
}

/// D2: gewählter Faktor: `--scale` vor der Einstellung (0 = automatisch).
fn scale_choice(cli: Option<Option<u16>>, setting: u16) -> Option<u16> {
    cli.unwrap_or((setting != 0).then_some(setting))
}

/// Einstellungen zur Sitzungsdatei (V5); Fehler: Meldung, dann die Vorgaben.
fn load_settings(session_file: Option<&std::path::Path>) -> jam_session::settings::Settings {
    let Some(path) = session_file.map(jam_session::settings::path_for) else {
        return jam_session::settings::Settings::default();
    };
    let s = jam_session::settings::Settings::load(&path).unwrap_or_else(|e| {
        eprintln!(
            "{}",
            i18n::trf(
                "msg.settings_not_loaded",
                &[
                    ("path", &path.display().to_string()),
                    ("error", &e.to_string())
                ]
            )
        );
        jam_session::settings::Settings::default()
    });
    // F4: DSD-Zielrate und SoundFont an die Dekoder
    s.formats.apply();
    s
}

fn main() -> ExitCode {
    // S11 (BUG-068): Name, Symbol und Rolle des Stroms in PipeWire (einmaliger Neustart mit
    // `PIPEWIRE_ALSA`, vor allen Fäden)
    pwprops::restart_with_properties(jam_render::icon::APP_ID);
    // Sprache (V5): Einstellung am Standardort, sonst LANG; nach den Optionen die Einstellung
    // neben der gewählten Sitzungsdatei
    let default_lang = jam_session::settings::default_path()
        .and_then(|p| jam_session::settings::Settings::load(&p).ok())
        .and_then(|s| s.language);
    i18n::set_lang(i18n::resolve(default_lang.as_deref()));
    let args = match parse_args() {
        Ok(Some(a)) => a,
        Ok(None) => return ExitCode::SUCCESS,
        Err(e) => {
            // nichts starten; kurze Meldung statt der ganzen Hilfe (BUG-012)
            eprintln!(
                "{}",
                i18n::trf("cli.error_help", &[("error", &e.to_string())])
            );
            return ExitCode::from(2);
        }
    };
    let settings = load_settings(args.session_file.as_deref());
    i18n::set_lang(i18n::resolve(settings.language.as_deref()));
    // Standard: Skin-Oberfläche (T5)
    if !args.tui && !args.line && args.render.is_none() && !args.list_devices && !args.list_presets
    {
        return match run_skin(&args, settings) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("{}", i18n::trf("cli.error", &[("error", &e.to_string())]));
                ExitCode::FAILURE
            }
        };
    }
    let result = if args.list_presets {
        run_list_presets();
        Ok(())
    } else if args.list_devices {
        run_list(args.list_all, settings.output_device.as_deref())
    } else if args.files.is_empty() && (args.render.is_some() || args.session_file.is_none()) {
        eprint!("{}\n\n{}", i18n::tr("cli.no_files"), help());
        return ExitCode::from(2);
    } else if let Some(out) = &args.render {
        run_render(&args, out)
    } else {
        run_play(&args)
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{}", i18n::trf("cli.error", &[("error", &e.to_string())]));
            ExitCode::FAILURE
        }
    }
}

/// `--list-devices` (S13, BUG-070): kurze Liste, mit `--all` alle ALSA-Geräte; ein
/// gespeichertes Gerät erscheint auch außerhalb der kurzen Liste.
fn run_list(all: bool, saved: Option<&str>) -> Result<(), String> {
    let full = list_devices().map_err(|e| e.to_string())?;
    let list = if all {
        full
    } else {
        jam_audio::short_list(&full, saved)
    };
    let mut direct = false;
    for d in &list {
        let mark = if d.is_default { "*" } else { " " };
        direct |= d.kind == jam_audio::DeviceKind::Direct;
        println!(
            "{mark} {:<36} {}",
            d.id,
            skinwin::settingsctl::device_label(d)
        );
    }
    if direct {
        println!("\n{}", i18n::tr("set.device.direct_note"));
    } else if !all {
        println!("\n{}", i18n::tr("cli.list_all_hint"));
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
            let bits = i.bits_per_sample.map_or("?".into(), |b| b.to_string());
            println!(
                "\n▶ {name}  [{dur}, {}, {}]",
                i.source_spec,
                i18n::trf("line.bits", &[("bits", &bits)])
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
        return Err(i18n::tr("msg.nothing_playable_found").into());
    }
    let id = session.playlists.create(i18n::tr("line.default_playlist"));
    let list = session.playlists.get_mut(id).map_err(|e| e.to_string())?;
    list.add(c.entries).map_err(|e| e.to_string())?;
    if let Some(out) = &args.save_playlist {
        formats::write(out, list.entries()).map_err(|e| format!("{}: {e}", out.display()))?;
        println!(
            "{}",
            i18n::trf(
                "line.playlist_saved",
                &[("path", &out.display().to_string())]
            )
        );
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

fn run_skin(args: &Args, settings: jam_session::settings::Settings) -> Result<(), String> {
    // D2 (`ui-scaling.md` §2): `--scale` vor der Einstellung „Skalierung“
    jam_render::set_scale_setting(scale_choice(args.scale, settings.ui_scale));
    // S12 (BUG-069): AppImage ohne Desktop-Datei – eigene anlegen (abschaltbar)
    deskint::on_start(settings.appimage_desktop_integration);
    // R3 (BUG-057): SIGTERM/SIGINT/SIGHUP beenden geordnet (zweites Signal sofort); S5
    // (BUG-060): im AppImage auch das Ende der Laufzeit
    signals::install();
    signals::watch_appimage_parent();
    let Some(desk) = desktop_or_hand_over(args) else {
        return Ok(());
    };
    // H5e: Datenbank prüfen, bevor ein Teil sie öffnet
    let startup_notice = check_database(args.session_file.as_deref());
    adopt_legacy_files(args.session_file.as_deref());
    let saved = match &args.session_file {
        Some(p) => match jam_session::state::SessionState::load(p) {
            Ok(s) => s,
            Err(e) => {
                eprintln!(
                    "{}",
                    i18n::trf(
                        "msg.session_not_loaded",
                        &[
                            ("path", &p.display().to_string()),
                            ("error", &e.to_string())
                        ]
                    )
                );
                None
            }
        },
        None => None,
    };
    let dirs = start::skin_dirs();
    // J1 (`jamps-format.md` §5): Skin-Dateien unter den Eingaben (Doppelklick) installieren
    // und anwenden; der Rest sind Titel
    let (skin_files, files): (Vec<std::ffi::OsString>, Vec<std::ffi::OsString>) = args
        .files
        .iter()
        .cloned()
        .partition(|f| skinwin::addonctl::is_skin_file(std::path::Path::new(f)));
    let installed = skin_files.last().and_then(|f| {
        let dir = start::skins_dir()?;
        match skinwin::addonctl::copy_skin_into(std::path::Path::new(f), &dir) {
            Ok(p) => Some(p),
            Err(e) => {
                eprintln!("✗ {}: {e}", std::path::Path::new(f).display());
                None
            }
        }
    });
    let skin = start::choose_skin(
        installed.as_deref().or(args.skin.as_deref()),
        saved.as_ref().and_then(|s| s.skin.as_deref()),
        &dirs,
    )?;
    let mut entries = Vec::new();
    if !files.is_empty() {
        let c = collect(&files, args.codepage);
        for (p, e) in &c.errors {
            eprintln!("✗ {}: {e}", p.display());
        }
        if c.entries.is_empty() {
            return Err(i18n::tr("msg.nothing_playable_found").into());
        }
        entries = c.entries;
    }
    // --device hat Vorrang vor dem Gerät aus den Einstellungen (V5)
    let device = args
        .device
        .clone()
        .or_else(|| settings.output_device.clone());
    let mode = args.mode;
    let dsp = args.given.dsp.then_some(args.dsp);
    let playback = args.given.playback.then_some(args.playback);
    let radio_buffer = settings.radio_buffer_secs;
    let radio_max = settings.radio_max_kbps;
    let player = move || -> Result<Player, String> {
        // Ohne Audiogerät: stummer Ausgabeweg, Meldung einmal (Rückfrage 138)
        let p = match Player::open_device(device.as_deref()) {
            Ok(p) => p,
            Err(e) => {
                static WARNED: std::sync::atomic::AtomicBool =
                    std::sync::atomic::AtomicBool::new(false);
                if !WARNED.swap(true, std::sync::atomic::Ordering::Relaxed) {
                    eprintln!(
                        "{}",
                        i18n::trf("msg.no_audio", &[("error", &e.to_string())])
                    );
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
        // Internetradio (Y1)
        radio::attach(&p, radio_buffer, radio_max);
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
        settings,
        settings_path: args
            .session_file
            .as_deref()
            .map(jam_session::settings::path_for),
        library_file: library_file(args.session_file.as_deref()),
        library_legacy: library_legacy(args.session_file.as_deref()),
        podcast_db: podcast_db(args.session_file.as_deref()),
        cover_dir: cover_dir(args.session_file.as_deref()),
        startup_notice,
    };
    // Sichern beim Beenden und bei einer Panik im Oberflächen-Thread (Antwort 437)
    let session_file = args.session_file.clone();
    let save: skinwin::SaveFn = std::rc::Rc::new(move |session, skin, windows, emergency| {
        save_all(
            session_file.as_deref(),
            saved.clone(),
            session,
            skin,
            windows,
            emergency,
        );
    });
    let (session, skin, windows) = skinwin::run(
        &skin,
        session,
        Some(opener),
        desk,
        windows,
        Some(save.clone()),
    )?;
    // Stream-Aufnahme (Y3): laufende Dateien abschließen
    radio::finish_recordings();
    save(session.as_ref(), &skin, &windows, false);
    Ok(())
}

/// Einstellungen und Sitzung (Playlists, Skin, Fenster) speichern, je atomar; Fehler auf
/// stderr. `emergency` (Panik, Antwort 443): vorher die bisherigen Dateien als `.bak`
/// behalten (eine Generation).
fn save_all(
    session_file: Option<&std::path::Path>,
    saved: Option<jam_session::state::SessionState>,
    session: Option<&Session>,
    skin: &std::path::Path,
    windows: &skinwin::Windows,
    emergency: bool,
) {
    if emergency {
        for p in windows
            .settings_path
            .as_deref()
            .into_iter()
            .chain(session_file)
        {
            if let Err(e) = jam_session::state::keep_backup(p) {
                eprintln!("Sicherungskopie von {} nicht angelegt: {e}", p.display());
            }
        }
    }
    if let Some(p) = &windows.settings_path {
        if let Err(e) = windows.settings.save(p) {
            eprintln!(
                "{}",
                i18n::trf(
                    "msg.settings_not_saved",
                    &[
                        ("path", &p.display().to_string()),
                        ("error", &e.to_string())
                    ]
                )
            );
        }
    }
    if let Some(path) = session_file {
        let mut st = start::state_to_save(session, saved, skin);
        st.equalizer_window = windows.equalizer;
        st.windows = windows.layout.clone();
        st.close_to_tray = windows.close_to_tray;
        if let Err(e) = st.save(path) {
            eprintln!(
                "{}",
                i18n::trf(
                    "msg.session_not_saved",
                    &[
                        ("path", &path.display().to_string()),
                        ("error", &e.to_string())
                    ]
                )
            );
        }
        // H5d: Datenbank auf den Stand bringen (WAL übertragen), auch nach einer Panik
        jam_session::state::finish(path);
    }
    // H5e: beim Beenden höchstens einmal je 24 h sichern (nicht nach einer Panik)
    if !emergency {
        daily_backup(session_file);
    }
}

/// H5e (Antwort 474): Datenbank der Sitzung beim Beenden sichern, höchstens einmal je 24 h.
fn daily_backup(session_file: Option<&std::path::Path>) {
    let Some(db) = podcast_db(session_file) else {
        return;
    };
    if let Err(e) = jam_store::backup_daily(&db) {
        eprintln!(
            "{}",
            i18n::trf(
                "msg.db_backup_failed",
                &[
                    ("path", &db.display().to_string()),
                    ("error", &e.to_string())
                ]
            )
        );
    }
}

/// H5e (Antwort 474): Datenbank beim Start prüfen (`quick_check`). Eine beschädigte liegt
/// danach als `jamplayer.db.defekt-<Zeit>` daneben und ist aus der Sicherung zurückgeholt
/// (sonst beginnt sie leer); geliefert wird der Hinweis für das Meldungsfenster (Titel, Text).
fn check_database(session_file: Option<&std::path::Path>) -> Option<(String, String)> {
    let db = podcast_db(session_file)?;
    match jam_store::check(&db) {
        Ok(None) => None,
        Ok(Some(r)) => Some((
            i18n::tr("msg.db_damaged_title").to_owned(),
            damaged_text(&db, &r),
        )),
        Err(e) => {
            eprintln!(
                "{}",
                i18n::trf(
                    "msg.db_not_checked",
                    &[
                        ("path", &db.display().to_string()),
                        ("error", &e.to_string())
                    ]
                )
            );
            None
        }
    }
}

fn damaged_text(db: &std::path::Path, r: &jam_store::Recovery) -> String {
    let mut text = i18n::trf(
        "msg.db_damaged",
        &[
            ("path", &db.display().to_string()),
            ("problem", &r.problem),
            ("moved", &r.moved.display().to_string()),
        ],
    );
    text.push('\n');
    if r.restored {
        text.push_str(&i18n::trf(
            "msg.db_restored",
            &[("backup", &jam_store::backup_file(db).display().to_string())],
        ));
    } else {
        text.push_str(i18n::tr("msg.db_empty"));
    }
    text
}

/// Ort der Bibliothek (W1, Rückfrage 219; H5d): ist die Sitzung eine Datenbank (Standard
/// `~/.config/jamplayer/jamplayer.db`), liegt die Bibliothek darin; zu einer eigenen
/// JSON-Sitzungsdatei (`--session x.json`) wie bisher daneben in `library/library.json`;
/// ohne Sitzungsdatei keine Bibliothek.
fn library_file(session_file: Option<&std::path::Path>) -> Option<PathBuf> {
    let s = session_file?;
    if jam_store::is_db(s) {
        Some(s.to_path_buf())
    } else {
        Some(
            s.parent()?
                .join("library")
                .join(jam_library::service::LIBRARY_FILE),
        )
    }
}

/// H5d: bisherige Bibliotheksdatei, die beim ersten Start in die Datenbank übernommen wird:
/// zur Standard-Sitzung `$XDG_DATA_HOME/jamplayer/library/library.json`, sonst
/// `library/library.json` neben der Sitzungsdatei.
fn library_legacy(session_file: Option<&std::path::Path>) -> Option<PathBuf> {
    let s = session_file?;
    if !jam_store::is_db(s) {
        return None;
    }
    if Some(s) == jam_session::state::default_path().as_deref() {
        jam_library::service::legacy_file()
    } else {
        Some(
            s.parent()?
                .join("library")
                .join(jam_library::service::LIBRARY_FILE),
        )
    }
}

/// H5d: Datenbank der Podcasts – die Sitzungsdatenbank bzw. `jamplayer.db` neben einer
/// JSON-Sitzungsdatei; ohne Sitzungsdatei keine (nur im Speicher).
fn podcast_db(session_file: Option<&std::path::Path>) -> Option<PathBuf> {
    let s = session_file?;
    if jam_store::is_db(s) {
        Some(s.to_path_buf())
    } else {
        Some(s.parent()?.join(jam_store::DB_FILE))
    }
}

/// H5d: Zustandsdateien vom bisherigen Ort (`~/.local/share/jamplayer`) einmalig nach
/// `~/.config/jamplayer` übernehmen (Original bleibt). Nur zur Standard-Sitzung; Bibliothek,
/// Podcasts und Sitzung liest die Datenbank selbst ein.
fn adopt_legacy_files(session_file: Option<&std::path::Path>) {
    let Some(s) = session_file else {
        return;
    };
    let adopted = if Some(s) == jam_session::state::default_path().as_deref() {
        jam_store::paths::adopt_legacy()
    } else if jam_store::is_db(s) {
        // eigene Datenbank-Sitzung: Definitionen der intelligenten Playlists aus `library/`
        // daneben übernehmen (wie die Bibliothek selbst)
        s.parent()
            .map(|d| jam_store::paths::adopt_files(d, d))
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    for p in adopted {
        eprintln!(
            "{}",
            i18n::trf("msg.adopted", &[("path", &p.display().to_string())])
        );
    }
}

/// Plattenspeicher der Cover (W3): zur Standard-Sitzung `$XDG_CACHE_HOME/jamplayer/covers`,
/// zu einer eigenen Sitzungsdatei daneben im Ordner `covers`; ohne Sitzungsdatei keiner.
fn cover_dir(session_file: Option<&std::path::Path>) -> Option<PathBuf> {
    let s = session_file?;
    if Some(s) == jam_session::state::default_path().as_deref() {
        covers::default_dir()
    } else {
        Some(s.parent()?.join("covers"))
    }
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
        return Err(i18n::tr("msg.nothing_playable").into());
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
                return Err(i18n::tr("line.render_timeout").into());
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    let frames = writer.duration();
    writer.finalize().map_err(|e| e.to_string())?;
    println!(
        "\n{}",
        i18n::trf(
            "line.written",
            &[
                ("path", &out.display().to_string()),
                (
                    "duration",
                    &fmt_time(spec.duration_of_frames(u64::from(frames)))
                ),
                ("spec", &spec.to_string()),
            ]
        )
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
        "  {}",
        i18n::trf(
            "line.summary",
            &[
                ("n", &list.len().to_string()),
                ("duration", &fmt_time(list.total_duration())),
                ("repeat", repeat_text(mode.repeat)),
                ("shuffle", on_off(mode.shuffle)),
            ]
        )
    );
}

fn run_play(args: &Args) -> Result<(), String> {
    use std::io::IsTerminal;
    // R3 (BUG-057): wie in der Skin-Oberfläche
    signals::install();
    signals::watch_appimage_parent();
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
    // H5e: Datenbank prüfen (der Hinweis steht auf stderr)
    if let Some((title, text)) = check_database(args.session_file.as_deref()) {
        eprintln!("{title}: {text}");
    }
    let player = match Player::open_device(args.device.as_deref()) {
        Ok(p) => p,
        // Terminal-Oberfläche ohne Audiogerät wie die Skin-Oberfläche: ohne Ton (Rückfrage 138;
        // U1, Steuerung per MPRIS auch ohne Gerät)
        Err(e) if use_tui => {
            eprintln!(
                "{}",
                i18n::trf("msg.no_audio", &[("error", &e.to_string())])
            );
            alsa_diagnostics();
            Player::open_silent(AudioSpec::new(44_100, 2))
        }
        Err(e) => return Err(e.to_string()),
    };
    let st = load_settings(args.session_file.as_deref());
    radio::attach(&player, st.radio_buffer_secs, st.radio_max_kbps);
    println!(
        "{}",
        i18n::trf(
            "line.output",
            &[("spec", &player.output_spec().to_string())]
        )
    );
    let (mut session, list_id) = if args.files.is_empty() {
        restore_session(args, player)?
    } else {
        let mut s = build_session(args, player)?;
        if !s.0.play() {
            return Err(i18n::tr("msg.nothing_playable").into());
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
        let shown = path.display().to_string();
        let saved = st.save(path);
        // R3: Datenbank abschließen (WAL übertragen) wie in der Skin-Oberfläche
        jam_session::state::finish(path);
        match saved {
            Ok(()) => println!("{}", i18n::trf("line.session_saved", &[("path", &shown)])),
            Err(e) => eprintln!(
                "{}",
                i18n::trf(
                    "msg.session_not_saved",
                    &[("path", &shown), ("error", &e.to_string())]
                )
            ),
        }
    }
    daily_backup(args.session_file.as_deref());
    result
}

/// Letzte Sitzung laden; ausdrücklich angegebene Einstellungen gelten zusätzlich.
fn restore_session(args: &Args, player: Player) -> Result<(Session, PlaylistId), String> {
    let path = args
        .session_file
        .as_ref()
        .ok_or_else(|| i18n::tr("line.no_session_file").to_owned())?;
    let state = jam_session::state::SessionState::load(path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .ok_or_else(|| {
            i18n::trf(
                "line.no_saved_session",
                &[("path", &path.display().to_string())],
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
        .ok_or_else(|| i18n::tr("line.session_empty").to_owned())?;
    if !session.resume() {
        return Err(i18n::tr("msg.nothing_playable").into());
    }
    println!(
        "{}",
        i18n::trf(
            "line.session_resumed",
            &[("path", &path.display().to_string())]
        )
    );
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
        // R3 (BUG-057): Signal wie `q`
        if signals::requested() {
            println!();
            return Ok(());
        }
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
                        None => eprintln!("{}", i18n::tr("line.usage_jump")),
                    }
                }
                Some("s") => match parts.next().and_then(|v| v.parse::<f64>().ok()) {
                    Some(sec) if Duration::try_from_secs_f64(sec).is_ok() => {
                        session.seek(Duration::from_secs_f64(sec))
                    }
                    _ => eprintln!("{}", i18n::tr("line.usage_seek")),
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
                    println!(
                        "\n{}",
                        i18n::trf("line.repeat", &[("repeat", repeat_text(m.repeat))])
                    );
                }
                Some("z") => {
                    let mut m = session.nav.mode();
                    m.shuffle = !m.shuffle;
                    session.nav.set_mode(m);
                    session.refresh();
                    println!(
                        "\n{}",
                        i18n::trf("line.shuffle", &[("shuffle", on_off(m.shuffle))])
                    );
                }
                Some("k") => {
                    session.nav.stop_after_current = !session.nav.stop_after_current;
                    session.refresh();
                    let v = i18n::tr(if session.nav.stop_after_current {
                        "line.yes"
                    } else {
                        "line.no"
                    });
                    println!("\n{}", i18n::trf("line.stop_after", &[("value", v)]));
                }
                Some("m") if session.add_bookmark(None) => {
                    let b = session.bookmarks.all().last().expect("eben angelegt");
                    println!(
                        "\n{}",
                        i18n::trf(
                            "line.bookmark",
                            &[("name", &b.name), ("position", &fmt_time(b.position))]
                        )
                    );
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
                        format!("  ({})", i18n::tr("line.paused"))
                    } else {
                        String::new()
                    };
                    let volume = format!("{:>3}", (session.player().volume() * 100.0).round());
                    print!(
                        "\r  {} / {dur}  {}{paused}   ",
                        fmt_time(position),
                        i18n::trf("line.volume", &[("volume", &volume)])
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

    /// V7: Meldungen zu Optionen auf Englisch.
    #[test]
    fn option_errors_in_english() {
        i18n::set_lang(i18n::Lang::En);
        let e = parse(&["-skin"]).err().unwrap();
        assert_eq!(e, "Unknown option \"-skin\" – did you mean \"--skin\"?");
        let e = parse(&["--volume"]).err().unwrap();
        assert_eq!(e, "--volume expects a value");
        let e = parse(&["--repeat", "nie"]).err().unwrap();
        assert_eq!(e, "--repeat: unknown mode \"nie\"");
        let e = parse(&["--eq", "1,2"]).err().unwrap();
        assert_eq!(e, format!("--eq: {BANDS} values expected, 2 given"));
        assert_eq!(repeat_text(Repeat::Track), "track");
        assert_eq!(on_off(true), "on");
        i18n::set_lang(i18n::Lang::De);
        let e = parse(&["--volume", "laut"]).err().unwrap();
        assert_eq!(e, "--volume: Zahl 0-100 erwartet");
    }

    /// D6 (`ui-scaling.md` §7 Testfall 7): `--scale` nimmt Prozent oder `auto` und hat Vorrang
    /// vor der gespeicherten Einstellung.
    #[test]
    fn scale_option() {
        let a = parse(&["--scale", "150"]).unwrap().unwrap();
        assert_eq!(a.scale, Some(Some(150)));
        assert_eq!(scale_choice(a.scale, 125), Some(150));
        let a = parse(&["--scale", "auto"]).unwrap().unwrap();
        assert_eq!(scale_choice(a.scale, 125), None);
        let a = parse(&["--scale", "133%"]).unwrap().unwrap();
        assert_eq!(a.scale, Some(Some(135)));
        // ohne Option: die Einstellung (0 = automatisch)
        let a = parse(&[]).unwrap().unwrap();
        assert_eq!(scale_choice(a.scale, 125), Some(125));
        assert_eq!(scale_choice(a.scale, 0), None);
        for bad in ["99", "301", "gross"] {
            assert!(parse(&["--scale", bad]).is_err(), "{bad}");
        }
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
        for word in help().split(|c: char| c.is_whitespace() || c == ',' || c == '(' || c == ')') {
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

#[cfg(test)]
mod db_tests {
    use super::*;

    /// H5e: beschädigte Datenbank zur Sitzung – beiseitegelegt, aus der Sicherung zurück,
    /// Hinweis mit Pfaden; gesunde Datei: kein Hinweis. Nur im Testordner (nie `~/.config`).
    #[test]
    fn damaged_database_notice() {
        // ohne set_lang (gilt für alle gleichzeitig laufenden Tests): Prüfung über die Pfade
        let dir = std::env::temp_dir().join(format!("jam-dbcheck-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let db = dir.join("jamplayer.db");
        {
            let c = jam_store::open(&db).unwrap();
            jam_store::meta_set(&c, "x", "1").unwrap();
        }
        assert_eq!(check_database(Some(&db)), None);
        assert!(jam_store::backup_daily(&db).unwrap());
        std::fs::write(&db, b"kaputt, keine Datenbank").unwrap();
        let (title, text) = check_database(Some(&db)).unwrap();
        assert!(!title.is_empty());
        let bak = jam_store::backup_file(&db).display().to_string();
        assert!(text.contains("jamplayer.db.defekt-"), "{text}");
        assert!(text.contains(&bak), "{text}");
        let c = jam_store::open(&db).unwrap();
        assert_eq!(jam_store::meta_get(&c, "x").unwrap().as_deref(), Some("1"));
        drop(c);
        // ohne Sicherung: leer weiter
        std::fs::remove_file(jam_store::backup_file(&db)).unwrap();
        std::fs::write(&db, b"wieder kaputt").unwrap();
        let (_, text) = check_database(Some(&db)).unwrap();
        assert!(
            text.contains("jamplayer.db.defekt-") && !text.contains(&bak),
            "{text}"
        );
        assert!(!db.exists());
        // JSON-Sitzung: geprüft wird jamplayer.db daneben
        assert_eq!(check_database(Some(&dir.join("state.json"))), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
