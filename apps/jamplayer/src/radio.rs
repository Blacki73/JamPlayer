//! Internetradio im Hauptprogramm (Y1): ein [`Radio`] für alle Player, die Anzeige des
//! laufenden ICY-Titels (Hauptfenster, Infobox, Infobereich, MPRIS) und „Adresse öffnen …“.
//!
//! Stream-Aufnahme (Y3): Einstellungen → [`RecordOptions`], Starten/Beenden für den hörbaren
//! Sender, Zustand für Skin (`acPlayerRadioCapture`) und Infobereich.

use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use jam_audio::Player;
use jam_core::TrackInfo;
use jam_net::{
    Client, Radio, RadioSettings, RecordFormat, RecordOptions, RecordStatus, StreamStatus,
};
use jam_session::settings::{ConvertSettings, RecordSettings};
use jam_skin_engine::{RadioCapture, TrackData};

static RADIO: OnceLock<Arc<Radio>> = OnceLock::new();

/// Das gemeinsame Radio (beim ersten Aufruf angelegt).
pub fn radio() -> &'static Arc<Radio> {
    RADIO.get_or_init(|| Arc::new(Radio::new(Client::new())))
}

/// Player für Radio-Adressen ausrüsten; Puffer in Sekunden und HLS-Grenze (kbit/s, 0 =
/// keine) aus den Einstellungen.
pub fn attach(player: &Player, buffer_secs: u32, max_kbps: u32) {
    let r = radio();
    r.set_settings(RadioSettings {
        buffer_secs,
        max_kbps: (max_kbps > 0).then_some(max_kbps),
        ..r.settings()
    });
    player.set_stream_opener(r.clone());
}

/// Zustand des Stroms zu einem geöffneten Titel (nur Radio).
pub fn status_of(info: &TrackInfo) -> Option<StreamStatus> {
    if !jam_audio::is_stream_url(&info.path) {
        return None;
    }
    RADIO.get()?.status(info.tag)
}

/// Kennung des laufenden Titels für MPRIS (`mpris:trackid`) und Scrobbling (Y6, Antworten
/// 278/311): bei Dateien die Kennung der Quelle, bei Radio (ICY und HLS) je Titel im Strom
/// eine neue – aus der Quelle und der Zahl der Titelwechsel.
pub fn title_id(info: &TrackInfo) -> u64 {
    title_id_with(info, status_of(info).as_ref())
}

/// Wie [`title_id`] mit bereits gelesenem Stromzustand: Kennung und Titel aus derselben
/// Ablesung (BUG-025).
pub fn title_id_with(info: &TrackInfo, status: Option<&StreamStatus>) -> u64 {
    match status {
        Some(st) if st.stream_title.is_some() => stream_title_id(info.tag, st.title_changes),
        _ => info.tag,
    }
}

/// Kennung des `changes`-ten Titels im Strom der Quelle `tag` (höchstens 2^24 Titel je
/// Quelle; Quelle in den oberen Bits, damit keine Datei-Kennung getroffen wird).
pub fn stream_title_id(tag: u64, changes: u64) -> u64 {
    (1 << 63) | (tag & 0x7F_FFFF_FFFF) << 24 | (changes & 0xFF_FFFF)
}

/// Eigener ICY-Server auf 127.0.0.1 für Tests (Sender „Testsender“, stille WAV-Daten 8 kHz
/// mono in Echtzeit, 20 s; `StreamTitle` zuerst „Band - Eins“, nach 5 s „Band - Zwei“).
/// Liefert die Adresse.
#[cfg(test)]
pub fn test_icy_server() -> String {
    use std::io::{Read, Write};
    use std::time::Duration;
    // WAV 8 kHz mono, 20 s Stille, Kopf mit „unbegrenzter“ Länge
    let mut audio = b"RIFF\xff\xff\xff\xffWAVEfmt ".to_vec();
    audio.extend_from_slice(&16u32.to_le_bytes());
    audio.extend_from_slice(&[1, 0, 1, 0]);
    audio.extend_from_slice(&8000u32.to_le_bytes());
    audio.extend_from_slice(&16000u32.to_le_bytes());
    audio.extend_from_slice(&[2, 0, 16, 0]);
    audio.extend_from_slice(b"data\xff\xff\xff\xff");
    audio.resize(audio.len() + 16000 * 20, 0);
    const METAINT: usize = 8000;
    let mut body = Vec::new();
    for (k, c) in audio.chunks(METAINT).enumerate() {
        body.extend_from_slice(c);
        if c.len() == METAINT {
            let t = if k < 10 { "Band - Eins" } else { "Band - Zwei" };
            let text = format!("StreamTitle='{t}';");
            let n = text.len().div_ceil(16);
            body.push(n as u8);
            let mut b = text.into_bytes();
            b.resize(n * 16, 0);
            body.extend(b);
        }
    }
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/live", l.local_addr().unwrap());
    std::thread::spawn(move || {
        for s in l.incoming() {
            let Ok(mut s) = s else { continue };
            let mut head = Vec::new();
            let mut b = [0u8; 1];
            while !head.ends_with(b"\r\n\r\n") {
                if s.read(&mut b).unwrap_or(0) == 0 {
                    break;
                }
                head.push(b[0]);
            }
            let _ = write!(
                s,
                "ICY 200 OK\r\nicy-name: Testsender\r\nicy-metaint: {METAINT}\r\n\
                 content-type: audio/wav\r\n\r\n"
            );
            // in Echtzeit (16 000 Byte/s)
            for c in body.chunks(4000) {
                if s.write_all(c).is_err() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(250));
            }
        }
    });
    url
}

/// Sitzung mit stummem Offline-Player (8 kHz mono) und Radio für Tests; ein Faden zieht die
/// Ausgabe ab (etwa 30 s). Die Sperre hält, solange der Test läuft: Das Radio ist gemeinsam
/// und kennt Ströme nach der Kennung der Quelle, die jeder Player von vorn zählt.
#[cfg(test)]
pub fn test_radio_session() -> (jam_session::Session, std::sync::MutexGuard<'static, ()>) {
    use std::time::Duration;
    let guard = TEST_RADIO_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (p, mut pipe) = Player::offline(jam_core::AudioSpec::new(8000, 1));
    p.set_volume(0.0);
    attach(&p, 1, 0);
    std::thread::spawn(move || {
        let mut buf = vec![0f32; 80];
        for _ in 0..3000 {
            pipe.pull(&mut buf);
            std::thread::sleep(Duration::from_millis(10));
        }
    });
    (jam_session::Session::new(p, 1), guard)
}

/// Sperre für Tests, die Ströme über das gemeinsame Radio abspielen.
#[cfg(test)]
pub static TEST_RADIO_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Titeldaten mit den Angaben des Stroms: Titel/Interpret aus `StreamTitle`, sonst der
/// Sendername; Sender als Album, Genre und Bitrate aus den Kopfzeilen.
pub fn apply(t: &mut TrackData, st: &StreamStatus) {
    t.stream = true;
    t.duration_ms = 0;
    if st.stream_title.is_some() {
        t.title = st.title.clone();
        t.artist = st.artist.clone();
    } else if t.title.is_none() {
        t.title = Some(st.station.clone().unwrap_or_else(|| st.url.clone()));
    }
    if st.station.is_some() {
        t.album = st.station.clone();
    }
    if st.genre.is_some() {
        t.genre = st.genre.clone();
    }
    t.bitrate = st.bitrate_kbps;
}

/// Zeile für den Tooltip im Infobereich: Sender und Füllstand des Puffers.
pub fn tooltip_line(st: &StreamStatus) -> String {
    let name = st.station.clone().unwrap_or_else(|| st.url.clone());
    crate::i18n::trf(
        "radio.tooltip",
        &[("station", &name), ("fill", &st.buffer_percent.to_string())],
    )
}

/// Musikordner: `XDG_MUSIC_DIR` (Umgebung oder `user-dirs.dirs`), sonst `~/Music`.
pub fn music_dir() -> PathBuf {
    music_dir_with(&|k| std::env::var_os(k))
}

/// Wie [`music_dir`] mit den Umgebungsvariablen aus `env` (Tests ohne echte Umgebung, R7).
pub fn music_dir_with(env: &dyn Fn(&str) -> Option<std::ffi::OsString>) -> PathBuf {
    let home = env("HOME").map_or_else(|| PathBuf::from("/"), PathBuf::from);
    let expand = |v: &str| -> PathBuf {
        let v = v.trim().trim_matches('"');
        match v.strip_prefix("$HOME") {
            Some(rest) => home.join(rest.trim_start_matches('/')),
            None => PathBuf::from(v),
        }
    };
    if let Some(v) = env("XDG_MUSIC_DIR").filter(|v| !v.is_empty()) {
        return expand(&v.to_string_lossy());
    }
    let config = env("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map_or_else(|| home.join(".config"), PathBuf::from);
    if let Ok(text) = std::fs::read_to_string(config.join("user-dirs.dirs")) {
        for line in text.lines() {
            if let Some(v) = line.trim().strip_prefix("XDG_MUSIC_DIR=") {
                let p = expand(v);
                if p.is_absolute() && p != home {
                    return p;
                }
            }
        }
    }
    home.join("Music")
}

/// Zielordner der Aufnahme (leer: „Radioaufnahmen“ im Musikordner).
pub fn record_folder(r: &RecordSettings) -> PathBuf {
    let f = r.folder.trim();
    if f.is_empty() {
        music_dir().join("Radioaufnahmen")
    } else {
        PathBuf::from(f)
    }
}

/// Aufnahme-Einstellungen für `jam-net`; neu kodiert wird mit den Stufen des Konverters.
pub fn record_options(
    r: &RecordSettings,
    conv: &ConvertSettings,
    station: Option<String>,
) -> RecordOptions {
    let mut o = RecordOptions::new(record_folder(r));
    o.template = r.template.clone();
    o.split = r.split;
    o.discard_first = r.discard_first;
    o.station = station;
    o.unknown = crate::i18n::tr("conv.unknown").to_owned();
    if r.format != "original" {
        let c = ConvertSettings {
            format: r.format.clone(),
            ..conv.clone()
        };
        o.format = RecordFormat::Convert(crate::convwin::format_of(&c));
        o.external = crate::convwin::external_of(&c);
        o.encoders = jam_convert::Encoders::detect();
    }
    o
}

/// Alle laufenden Aufnahmen abschließen (Beenden von JamPlayer).
pub fn finish_recordings() {
    if let Some(r) = RADIO.get() {
        r.stop_all_recordings();
    }
}

/// Aufnahme des Stroms zu `info` (nur Radio).
pub fn recording_of(info: &TrackInfo) -> Option<RecordStatus> {
    if !jam_audio::is_stream_url(&info.path) {
        return None;
    }
    RADIO.get()?.recording(info.tag)
}

/// Aufnahme für `info` starten bzw. beenden; `Ok(true)` = läuft jetzt.
pub fn toggle_recording(info: &TrackInfo, opts: RecordOptions) -> Result<bool, String> {
    let r = RADIO.get().ok_or("kein Radio")?;
    // läuft eine Aufnahme (auch „nur ein Titel“), beenden beide Aktionen sie
    if r.is_recording(info.tag) {
        r.stop_recording(info.tag);
        return Ok(false);
    }
    if let RecordFormat::Convert(f) = opts.format {
        if !opts.encoders.available(f) {
            return Err(crate::i18n::trf(
                "rec.encoder_missing",
                &[
                    ("program", f.program().unwrap_or("")),
                    ("package", f.package().unwrap_or("")),
                ],
            ));
        }
    }
    r.start_recording(info.tag, opts)?;
    Ok(true)
}

/// Zustand für den Skin (`acPlayerRadioCapture`): bei einem Radiostrom immer verfügbar.
pub fn capture_of(info: &TrackInfo) -> Option<RadioCapture> {
    status_of(info)?;
    let rec = recording_of(info).unwrap_or_default();
    let name = |p: &Path| {
        p.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    Some(RadioCapture {
        active: rec.active,
        secs: rec.elapsed.as_secs(),
        file_name: rec
            .file
            .as_deref()
            .or(rec.finished.last().map(PathBuf::as_path))
            .map(name)
            .unwrap_or_default(),
        file_size: rec.file_bytes,
        single: rec.single,
    })
}

/// Datei der Aufnahme (laufend, sonst zuletzt fertig) – für „Ordner öffnen“.
pub fn recording_file(info: &TrackInfo) -> Option<PathBuf> {
    let rec = recording_of(info)?;
    rec.file.or_else(|| rec.finished.last().cloned())
}

/// Dauer als „0:01:23“.
fn hms(secs: u64) -> String {
    format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
}

/// Zeile für den Tooltip im Infobereich, solange eine Aufnahme läuft.
pub fn record_tooltip_line(st: &RecordStatus) -> Option<String> {
    st.active.then(|| {
        crate::i18n::trf(
            "rec.tooltip",
            &[
                ("time", &hms(st.elapsed.as_secs())),
                ("size", &jam_skin_engine::format_size(st.bytes)),
            ],
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Y6: je Titel im Strom eine eigene Kennung, verschieden von Datei-Kennungen.
    #[test]
    fn stream_title_ids_differ() {
        let a = stream_title_id(7, 1);
        let b = stream_title_id(7, 2);
        let c = stream_title_id(8, 1);
        assert!(a != b && a != c && b != c);
        assert_eq!(a, stream_title_id(7, 1));
        for tag in [0, 1, 7, 1 << 30] {
            assert_ne!(stream_title_id(7, 1), tag);
        }
    }

    #[test]
    fn record_options_and_tooltip() {
        let mut r = RecordSettings {
            folder: "/ziel".into(),
            split: false,
            ..RecordSettings::default()
        };
        let o = record_options(&r, &ConvertSettings::default(), Some("S".into()));
        assert_eq!(o.folder, PathBuf::from("/ziel"));
        assert!(!o.split);
        assert_eq!(o.format, RecordFormat::Raw);
        assert_eq!(o.template, "%Station%/%Artist% - %Title%");
        r.format = "vorbis".into();
        let c = ConvertSettings {
            vorbis_quality: 3,
            ..ConvertSettings::default()
        };
        assert_eq!(
            record_options(&r, &c, None).format,
            RecordFormat::Convert(jam_convert::Format::Vorbis { quality: 3 })
        );
        r.folder.clear();
        assert!(record_folder(&r).ends_with("Radioaufnahmen"));
        let st = RecordStatus {
            active: true,
            elapsed: std::time::Duration::from_secs(3723),
            bytes: 2048,
            ..RecordStatus::default()
        };
        let line = record_tooltip_line(&st).unwrap();
        assert!(line.contains("1:02:03"), "{line}");
        assert!(record_tooltip_line(&RecordStatus::default()).is_none());
    }

    /// R7: Musikordner (und damit `<Musikordner>/Podcasts`) mit und ohne `XDG_MUSIC_DIR`,
    /// aus `user-dirs.dirs`, sonst `~/Music` – nur mit erfundener Umgebung.
    #[test]
    fn music_dir_sources() {
        let dir = std::env::temp_dir().join(format!("jam-r7-music-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cfg = dir.join("cfg");
        std::fs::create_dir_all(&cfg).unwrap();
        let home = dir.join("home");
        let env = |music: Option<&str>| {
            let home = home.clone();
            let cfg = cfg.clone();
            let music = music.map(str::to_owned);
            move |k: &str| -> Option<std::ffi::OsString> {
                match k {
                    "HOME" => Some(home.clone().into_os_string()),
                    "XDG_CONFIG_HOME" => Some(cfg.clone().into_os_string()),
                    "XDG_MUSIC_DIR" => music.clone().map(Into::into),
                    _ => None,
                }
            }
        };
        // ohne alles: ~/Music
        assert_eq!(music_dir_with(&env(None)), home.join("Music"));
        // aus user-dirs.dirs ($HOME wird ersetzt)
        std::fs::write(
            cfg.join("user-dirs.dirs"),
            "XDG_DESKTOP_DIR=\"$HOME/Desktop\"\nXDG_MUSIC_DIR=\"$HOME/Musik\"\n",
        )
        .unwrap();
        assert_eq!(music_dir_with(&env(None)), home.join("Musik"));
        // Umgebung geht vor
        assert_eq!(
            music_dir_with(&env(Some("/srv/lieder"))),
            PathBuf::from("/srv/lieder")
        );
        assert_eq!(
            music_dir_with(&env(Some("/srv/lieder"))).join("Podcasts"),
            PathBuf::from("/srv/lieder/Podcasts")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn apply_prefers_stream_title() {
        let mut t = TrackData {
            title: Some("Eintrag".into()),
            duration_ms: 1,
            ..TrackData::default()
        };
        let mut st = StreamStatus {
            station: Some("Sender".into()),
            bitrate_kbps: Some(96),
            ..StreamStatus::default()
        };
        apply(&mut t, &st);
        assert_eq!(t.title.as_deref(), Some("Eintrag"));
        assert_eq!(t.album.as_deref(), Some("Sender"));
        assert_eq!(t.bitrate_kbps(), 96.0);
        assert!(t.stream && t.duration_ms == 0);
        st.stream_title = Some("A - B".into());
        st.artist = Some("A".into());
        st.title = Some("B".into());
        apply(&mut t, &st);
        assert_eq!(
            (t.artist.as_deref(), t.title.as_deref()),
            (Some("A"), Some("B"))
        );
        // ohne „ - “: alles als Titel
        st.artist = None;
        st.title = Some("Nur Text".into());
        apply(&mut t, &st);
        assert_eq!(
            (t.artist.as_deref(), t.title.as_deref()),
            (None, Some("Nur Text"))
        );
    }
}
