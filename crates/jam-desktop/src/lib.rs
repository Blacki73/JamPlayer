//! Desktop-Einbindung (Testversion 0.3, Schritt U1; eigene Festlegungen, Rückfragen 149 ff.):
//!
//! - **MPRIS 2** über den Session-Bus unter `org.mpris.MediaPlayer2.jamplayer`
//!   (Schnittstellen `org.mpris.MediaPlayer2` und `org.mpris.MediaPlayer2.Player`). Die
//!   Oberfläche liefert ihren Zustand als [`Snapshot`] an [`Mpris::update`]; Aufträge der
//!   Gegenstelle (Desktop, Medientasten, `playerctl`) holt sie mit [`Mpris::take_commands`].
//! - **Eine Instanz:** Der Busname gehört der ersten Instanz. Ein zweiter Aufruf übergibt
//!   Dateien über die eigene Schnittstelle `io.github.blacki73.JamPlayer` ([`hand_over`]) und
//!   endet. Mit `--new-instance` meldet sich eine weitere Instanz unter
//!   `org.mpris.MediaPlayer2.jamplayer.instance<PID>` an (MPRIS-Konvention).
//!
//! Der Bus läuft in einem eigenen Thread von zbus; die Oberfläche fragt im Takt ab.

#![forbid(unsafe_code)]

pub mod appearance;
pub mod chooser;
pub mod clipboard;
pub mod power;
pub mod shortcuts;
pub mod tray;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use zbus::blocking::connection::Builder;
use zbus::blocking::Connection;
use zbus::fdo::RequestNameFlags;
use zbus::fdo::RequestNameReply;
use zbus::interface;
use zbus::object_server::SignalEmitter;
use zbus::zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value};

/// Busname der ersten Instanz.
pub const BUS_NAME: &str = "org.mpris.MediaPlayer2.jamplayer";
/// Objektpfad (MPRIS).
pub const OBJECT_PATH: &str = "/org/mpris/MediaPlayer2";
/// Eigene Schnittstelle für die Übergabe zwischen Instanzen.
pub const JAM_INTERFACE: &str = "io.github.blacki73.JamPlayer";
/// Name der Desktop-Datei (ohne `.desktop`) und Anwendungskennung.
pub const DESKTOP_ENTRY: &str = "io.github.blacki73.JamPlayer";
/// Präfix der Titelkennungen (`mpris:trackid`).
pub const TRACK_PREFIX: &str = "/io/github/blacki73/JamPlayer/track/";

/// Wiedergabezustand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Status {
    Playing,
    Paused,
    #[default]
    Stopped,
}

impl Status {
    fn as_str(self) -> &'static str {
        match self {
            Status::Playing => "Playing",
            Status::Paused => "Paused",
            Status::Stopped => "Stopped",
        }
    }
}

/// Aktueller Titel (`Metadata`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Track {
    /// Eindeutige Kennung innerhalb der Sitzung (wird zu `mpris:trackid`).
    pub id: u64,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    /// `file://…`-URL der Datei.
    pub url: Option<String>,
    /// Länge in Mikrosekunden.
    pub length_us: Option<i64>,
    /// `file://…`-URL eines Coverbilds.
    pub art_url: Option<String>,
    /// Bewertung 0…1 aus der Bibliothek (W1, `xesam:userRating`); `None` = nicht in der
    /// Bibliothek.
    pub rating: Option<f64>,
}

impl Track {
    /// `mpris:trackid` dieses Titels.
    pub fn track_id(&self) -> String {
        format!("{TRACK_PREFIX}{}", self.id)
    }
}

/// Zustand für MPRIS, von der Oberfläche geliefert.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Snapshot {
    pub status: Status,
    pub track: Option<Track>,
    /// Lautstärke 0…1.
    pub volume: f64,
    /// Position in Mikrosekunden.
    pub position_us: i64,
    pub can_play: bool,
    pub can_go_next: bool,
    pub can_go_previous: bool,
}

/// Auftrag der Gegenstelle.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Play,
    Pause,
    PlayPause,
    Stop,
    Next,
    Previous,
    /// Relativ springen (Mikrosekunden).
    Seek(i64),
    /// Absolut springen, nur wenn `track_id` der aktuelle Titel ist (Mikrosekunden).
    SetPosition {
        track_id: String,
        position_us: i64,
    },
    /// Lautstärke 0…1.
    SetVolume(f64),
    /// Ort öffnen (`OpenUri`); nur `file://` und Pfade.
    OpenUri(String),
    /// Dateien einer zweiten Instanz: anhängen und den ersten neuen Titel abspielen.
    Open(Vec<PathBuf>),
    /// Fenster nach vorn.
    Raise,
    /// Beenden.
    Quit,
}

/// Fehler beim Anmelden am Bus.
#[derive(Debug)]
pub enum Error {
    /// Kein Session-Bus (z. B. ohne Desktop-Sitzung).
    NoBus(String),
    /// Busname schon vergeben (eine andere Instanz läuft).
    NameTaken,
    /// Sonstiger D-Bus-Fehler.
    Bus(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NoBus(e) => write!(f, "kein Session-Bus: {e}"),
            Error::NameTaken => write!(f, "Busname {BUS_NAME} schon vergeben"),
            Error::Bus(e) => write!(f, "D-Bus: {e}"),
        }
    }
}

impl std::error::Error for Error {}

type Shared = Arc<Mutex<Snapshot>>;

fn lock(s: &Shared) -> std::sync::MutexGuard<'_, Snapshot> {
    s.lock().unwrap_or_else(|e| e.into_inner())
}

/// `org.mpris.MediaPlayer2`
struct Root {
    tx: Sender<Command>,
}

#[interface(name = "org.mpris.MediaPlayer2")]
impl Root {
    fn raise(&self) {
        let _ = self.tx.send(Command::Raise);
    }
    fn quit(&self) {
        let _ = self.tx.send(Command::Quit);
    }
    #[zbus(property(emits_changed_signal = "const"))]
    fn can_quit(&self) -> bool {
        true
    }
    #[zbus(property(emits_changed_signal = "const"))]
    fn can_raise(&self) -> bool {
        true
    }
    #[zbus(property(emits_changed_signal = "const"))]
    fn has_track_list(&self) -> bool {
        false
    }
    #[zbus(property(emits_changed_signal = "const"))]
    fn identity(&self) -> String {
        "JAM|Player".into()
    }
    #[zbus(property(emits_changed_signal = "const"))]
    fn desktop_entry(&self) -> String {
        DESKTOP_ENTRY.into()
    }
    #[zbus(property(emits_changed_signal = "const"))]
    fn supported_uri_schemes(&self) -> Vec<String> {
        vec!["file".into()]
    }
    #[zbus(property(emits_changed_signal = "const"))]
    fn supported_mime_types(&self) -> Vec<String> {
        [
            "audio/mpeg",
            "audio/flac",
            "audio/ogg",
            "audio/x-wav",
            "audio/wav",
            "audio/x-mpegurl",
            "audio/x-scpls",
        ]
        .map(String::from)
        .to_vec()
    }
}

/// `org.mpris.MediaPlayer2.Player`
struct PlayerIface {
    tx: Sender<Command>,
    shared: Shared,
}

/// `Metadata` aus einem Titel.
pub fn metadata(track: Option<&Track>) -> HashMap<String, OwnedValue> {
    let mut m = HashMap::new();
    let mut put = |k: &str, v: Value<'_>| {
        if let Ok(o) = OwnedValue::try_from(v) {
            m.insert(k.to_owned(), o);
        }
    };
    let Some(t) = track else {
        // ohne Titel: nur die Kennung „kein Titel“ (MPRIS)
        if let Ok(p) = ObjectPath::try_from("/org/mpris/MediaPlayer2/TrackList/NoTrack") {
            put("mpris:trackid", Value::from(p));
        }
        return m;
    };
    if let Ok(p) = ObjectPath::try_from(t.track_id()) {
        put("mpris:trackid", Value::from(p));
    }
    if let Some(l) = t.length_us {
        put("mpris:length", Value::from(l));
    }
    if let Some(s) = &t.title {
        put("xesam:title", Value::from(s.clone()));
    }
    if let Some(s) = &t.artist {
        put("xesam:artist", Value::from(vec![s.clone()]));
    }
    if let Some(s) = &t.album {
        put("xesam:album", Value::from(s.clone()));
    }
    if let Some(s) = &t.url {
        put("xesam:url", Value::from(s.clone()));
    }
    if let Some(s) = &t.art_url {
        put("mpris:artUrl", Value::from(s.clone()));
    }
    if let Some(r) = t.rating {
        put("xesam:userRating", Value::from(r.clamp(0.0, 1.0)));
    }
    m
}

#[interface(name = "org.mpris.MediaPlayer2.Player")]
impl PlayerIface {
    fn next(&self) {
        let _ = self.tx.send(Command::Next);
    }
    fn previous(&self) {
        let _ = self.tx.send(Command::Previous);
    }
    fn pause(&self) {
        let _ = self.tx.send(Command::Pause);
    }
    fn play_pause(&self) {
        let _ = self.tx.send(Command::PlayPause);
    }
    fn stop(&self) {
        let _ = self.tx.send(Command::Stop);
    }
    fn play(&self) {
        let _ = self.tx.send(Command::Play);
    }
    fn seek(&self, offset: i64) {
        let _ = self.tx.send(Command::Seek(offset));
    }
    fn set_position(&self, track_id: OwnedObjectPath, position: i64) {
        let _ = self.tx.send(Command::SetPosition {
            track_id: track_id.as_str().to_owned(),
            position_us: position,
        });
    }
    fn open_uri(&self, uri: String) {
        let _ = self.tx.send(Command::OpenUri(uri));
    }

    #[zbus(signal)]
    async fn seeked(emitter: &SignalEmitter<'_>, position: i64) -> zbus::Result<()>;

    #[zbus(property)]
    fn playback_status(&self) -> String {
        lock(&self.shared).status.as_str().into()
    }
    #[zbus(property)]
    fn rate(&self) -> f64 {
        1.0
    }
    #[zbus(property)]
    fn set_rate(&mut self, _rate: f64) {}
    #[zbus(property(emits_changed_signal = "const"))]
    fn minimum_rate(&self) -> f64 {
        1.0
    }
    #[zbus(property(emits_changed_signal = "const"))]
    fn maximum_rate(&self) -> f64 {
        1.0
    }
    #[zbus(property)]
    fn metadata(&self) -> HashMap<String, OwnedValue> {
        metadata(lock(&self.shared).track.as_ref())
    }
    #[zbus(property)]
    fn volume(&self) -> f64 {
        lock(&self.shared).volume
    }
    #[zbus(property)]
    fn set_volume(&mut self, volume: f64) {
        let _ = self.tx.send(Command::SetVolume(volume.clamp(0.0, 1.0)));
    }
    /// Position: ändert sich laufend, daher ohne `PropertiesChanged` (MPRIS).
    #[zbus(property(emits_changed_signal = "false"))]
    fn position(&self) -> i64 {
        lock(&self.shared).position_us
    }
    #[zbus(property)]
    fn can_go_next(&self) -> bool {
        lock(&self.shared).can_go_next
    }
    #[zbus(property)]
    fn can_go_previous(&self) -> bool {
        lock(&self.shared).can_go_previous
    }
    #[zbus(property)]
    fn can_play(&self) -> bool {
        lock(&self.shared).can_play
    }
    #[zbus(property)]
    fn can_pause(&self) -> bool {
        lock(&self.shared).can_play
    }
    #[zbus(property)]
    fn can_seek(&self) -> bool {
        lock(&self.shared)
            .track
            .as_ref()
            .is_some_and(|t| t.length_us.is_some())
    }
    #[zbus(property(emits_changed_signal = "const"))]
    fn can_control(&self) -> bool {
        true
    }
}

/// `io.github.blacki73.JamPlayer`: Übergabe zwischen Instanzen.
struct JamIface {
    tx: Sender<Command>,
}

#[interface(name = "io.github.blacki73.JamPlayer")]
impl JamIface {
    /// Dateien/Ordner (absolute Pfade) anhängen und den ersten neuen Titel abspielen; ohne
    /// Pfade nur das Fenster nach vorn.
    fn open(&self, paths: Vec<String>) {
        if paths.is_empty() {
            let _ = self.tx.send(Command::Raise);
        } else {
            let _ = self.tx.send(Command::Open(
                paths.into_iter().map(PathBuf::from).collect(),
            ));
            let _ = self.tx.send(Command::Raise);
        }
    }
}

/// Verbindung zum Session-Bus mit den MPRIS-Objekten.
pub struct Mpris {
    conn: Connection,
    name: String,
    rx: Receiver<Command>,
    shared: Shared,
    last: Snapshot,
    last_at: Instant,
}

impl Mpris {
    /// Am Session-Bus anmelden. Ist der Busname vergeben, liefert das [`Error::NameTaken`] –
    /// außer mit `extra_instance`: dann unter `…jamplayer.instance<PID>`.
    pub fn start(extra_instance: bool) -> Result<Mpris, Error> {
        let (tx, rx) = channel();
        let shared: Shared = Arc::default();
        let conn = Builder::session()
            .map_err(|e| Error::NoBus(e.to_string()))?
            .serve_at(OBJECT_PATH, Root { tx: tx.clone() })
            .and_then(|b| {
                b.serve_at(
                    OBJECT_PATH,
                    PlayerIface {
                        tx: tx.clone(),
                        shared: shared.clone(),
                    },
                )
            })
            .and_then(|b| b.serve_at(OBJECT_PATH, JamIface { tx }))
            .map_err(|e| Error::Bus(e.to_string()))?
            .build()
            .map_err(|e| Error::NoBus(e.to_string()))?;
        // zbus meldet einen vergebenen Namen als Fehler `NameTaken` (statt Antwort `Exists`)
        let request = |name: &str| -> Result<bool, Error> {
            match conn.request_name_with_flags(name, RequestNameFlags::DoNotQueue.into()) {
                Ok(RequestNameReply::PrimaryOwner | RequestNameReply::AlreadyOwner) => Ok(true),
                Ok(_) | Err(zbus::Error::NameTaken) => Ok(false),
                Err(e) => Err(Error::Bus(e.to_string())),
            }
        };
        let name = if request(BUS_NAME)? {
            BUS_NAME.to_owned()
        } else if extra_instance {
            let n = format!("{BUS_NAME}.instance{}", std::process::id());
            if !request(&n)? {
                return Err(Error::NameTaken);
            }
            n
        } else {
            return Err(Error::NameTaken);
        };
        Ok(Mpris {
            conn,
            name,
            rx,
            shared,
            last: Snapshot::default(),
            last_at: Instant::now(),
        })
    }

    /// Angemeldeter Busname.
    pub fn bus_name(&self) -> &str {
        &self.name
    }

    /// Wartende Aufträge der Gegenstelle.
    pub fn take_commands(&self) -> Vec<Command> {
        self.rx.try_iter().collect()
    }

    /// Neuen Zustand übernehmen: Eigenschaften für Abfragen setzen, bei Änderung
    /// `PropertiesChanged` senden; springt die Position (mehr als 1 s gegenüber dem
    /// erwarteten Lauf) oder wechselt sie beim selben Titel nach einem Stopp, `Seeked`.
    pub fn update(&mut self, snap: Snapshot) {
        let now = Instant::now();
        let elapsed = now.duration_since(self.last_at).as_micros() as i64;
        let expected = if self.last.status == Status::Playing {
            self.last.position_us + elapsed
        } else {
            self.last.position_us
        };
        let same_track =
            self.last.track.as_ref().map(|t| t.id) == snap.track.as_ref().map(|t| t.id);
        let seeked =
            same_track && snap.track.is_some() && (snap.position_us - expected).abs() > 1_000_000;
        let old = std::mem::replace(&mut self.last, snap.clone());
        self.last_at = now;
        *lock(&self.shared) = snap.clone();
        let Ok(iface) = self
            .conn
            .object_server()
            .interface::<_, PlayerIface>(OBJECT_PATH)
        else {
            return;
        };
        let em = iface.signal_emitter();
        let guard = iface.get();
        let p = &*guard;
        let _ = zbus::block_on(async {
            if old.status != snap.status {
                p.playback_status_changed(em).await?;
            }
            if old.track != snap.track {
                p.metadata_changed(em).await?;
                p.can_seek_changed(em).await?;
            }
            if old.volume != snap.volume {
                p.volume_changed(em).await?;
            }
            if old.can_go_next != snap.can_go_next {
                p.can_go_next_changed(em).await?;
            }
            if old.can_go_previous != snap.can_go_previous {
                p.can_go_previous_changed(em).await?;
            }
            if old.can_play != snap.can_play {
                p.can_play_changed(em).await?;
                p.can_pause_changed(em).await?;
            }
            if seeked {
                PlayerIface::seeked(em, snap.position_us).await?;
            }
            zbus::Result::Ok(())
        });
    }
}

/// Ergebnis von [`hand_over`].
#[derive(Debug, PartialEq, Eq)]
pub enum HandOver {
    /// An die laufende Instanz übergeben.
    Delivered,
    /// Keine laufende Instanz (dieser Aufruf wird die erste).
    NoInstance,
    /// Kein Session-Bus oder Fehler bei der Übergabe (Grund); dieser Aufruf startet selbst.
    Failed(String),
}

/// Übergibt `paths` (werden absolut gemacht) an eine laufende Instanz: anhängen und den ersten
/// neuen Titel abspielen; ohne Pfade nur das Fenster nach vorn.
pub fn hand_over(paths: &[PathBuf]) -> HandOver {
    let conn = match Connection::session() {
        Ok(c) => c,
        Err(e) => return HandOver::Failed(e.to_string()),
    };
    let dbus = match zbus::blocking::fdo::DBusProxy::new(&conn) {
        Ok(p) => p,
        Err(e) => return HandOver::Failed(e.to_string()),
    };
    let Ok(name) = zbus::names::BusName::try_from(BUS_NAME) else {
        return HandOver::Failed("Busname".into());
    };
    match dbus.name_has_owner(name) {
        Ok(true) => {}
        Ok(false) => return HandOver::NoInstance,
        Err(e) => return HandOver::Failed(e.to_string()),
    }
    let list: Vec<String> = paths
        .iter()
        .map(|p| absolute(p).to_string_lossy().into_owned())
        .collect();
    match conn.call_method(
        Some(BUS_NAME),
        OBJECT_PATH,
        Some(JAM_INTERFACE),
        "Open",
        &(list,),
    ) {
        Ok(_) => HandOver::Delivered,
        Err(e) => HandOver::Failed(e.to_string()),
    }
}

/// Pfad absolut machen (ohne Prüfung, ob er existiert).
pub fn absolute(p: &Path) -> PathBuf {
    std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf())
}

/// `file://`-URL eines Pfads (Prozentkodierung nach RFC 3986 für alles außer unreservierten
/// Zeichen und `/`).
pub fn file_url(p: &Path) -> String {
    let mut s = String::from("file://");
    for b in absolute(p).to_string_lossy().bytes() {
        if b.is_ascii_alphanumeric() || b"/-._~".contains(&b) {
            s.push(b as char);
        } else {
            s.push_str(&format!("%{b:02X}"));
        }
    }
    s
}

/// Pfad aus einer `file://`-URL oder einem Pfad (`OpenUri`); `None` für andere Schemata.
pub fn path_of_uri(uri: &str) -> Option<PathBuf> {
    let rest = match uri.strip_prefix("file://") {
        Some(r) => r,
        None if uri.starts_with('/') => uri,
        None => return None,
    };
    // optionaler Rechnername (`file://localhost/…`)
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Some(v) = std::str::from_utf8(&bytes[i + 1..i + 3])
                .ok()
                .and_then(|h| u8::from_str_radix(h, 16).ok())
            {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    Some(PathBuf::from(String::from_utf8_lossy(&out).into_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls() {
        assert_eq!(
            file_url(Path::new("/a b/Ä.wav")),
            "file:///a%20b/%C3%84.wav"
        );
        assert_eq!(
            path_of_uri("file:///a%20b/%C3%84.wav"),
            Some(PathBuf::from("/a b/Ä.wav"))
        );
        assert_eq!(
            path_of_uri("file://localhost/x.flac"),
            Some(PathBuf::from("/x.flac"))
        );
        assert_eq!(path_of_uri("/x.flac"), Some(PathBuf::from("/x.flac")));
        assert_eq!(path_of_uri("http://x/y.mp3"), None);
        assert_eq!(path_of_uri("file:///bad%2"), Some(PathBuf::from("/bad%2")));
    }

    #[test]
    fn metadata_fields() {
        let t = Track {
            id: 3,
            title: Some("Titel".into()),
            artist: Some("Künstler".into()),
            album: None,
            url: Some("file:///x.wav".into()),
            length_us: Some(2_000_000),
            art_url: None,
            rating: Some(0.8),
        };
        let m = metadata(Some(&t));
        let get = |k: &str| m.get(k).map(|v| format!("{v:?}"));
        assert!(get("mpris:trackid").unwrap().contains("/track/3"));
        assert!(get("xesam:title").unwrap().contains("Titel"));
        assert!(get("xesam:artist").unwrap().contains("Künstler"));
        assert!(get("mpris:length").unwrap().contains("2000000"));
        assert!(!m.contains_key("xesam:album"));
        assert!(get("xesam:userRating").unwrap().contains("0.8"));
        let m = metadata(None);
        assert_eq!(m.len(), 1);
    }
}
