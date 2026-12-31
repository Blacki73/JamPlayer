//! Sitzungszustand speichern und wiederherstellen (eigenes JSON-Format, Version 1).
//!
//! Gespeichert werden Playlists (mit Sperre und zwischengespeicherten Metadaten), aktive
//! Playlist, aktueller Titel mit Position, Wiedergabemodus, Warteschlange, Lesezeichen,
//! Lautstärke sowie DSP- und Wiedergabeeinstellungen. Pfade, die kein gültiges UTF-8 sind,
//! werden als Bytefolge gespeichert und bleiben so verlustfrei.
//!
//! H5d: Endet der Pfad auf `.db`, liegt die Sitzung in der gemeinsamen SQLite-Datenbank
//! ([`sessdb`]; nur geänderte Zeilen werden geschrieben). Standardort ist jetzt
//! `$XDG_CONFIG_HOME/jamplayer/jamplayer.db`; eine `session.json` daneben wird beim ersten
//! Lesen übernommen.

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use jam_core::PlaybackSettings;
use jam_dsp::DspSettings;
use jam_playlist::{Bookmark, Entry, ItemRef, Location, PlayMode, PlaylistSet, Range, Repeat};
use serde::{Deserialize, Serialize};

use crate::Session;

#[path = "sessdb.rs"]
pub mod sessdb;

pub const VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
enum PathRepr {
    Text(String),
    Bytes(Vec<u8>),
}

impl From<&Path> for PathRepr {
    fn from(p: &Path) -> Self {
        match p.to_str() {
            Some(s) => PathRepr::Text(s.to_owned()),
            None => PathRepr::Bytes(p.as_os_str().as_bytes().to_vec()),
        }
    }
}

impl PathRepr {
    fn to_path(&self) -> PathBuf {
        match self {
            PathRepr::Text(s) => PathBuf::from(s),
            PathRepr::Bytes(b) => PathBuf::from(OsStr::from_bytes(b)),
        }
    }
}

fn ns(d: Duration) -> u64 {
    u64::try_from(d.as_nanos()).unwrap_or(u64::MAX)
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
struct EntryState {
    #[serde(skip_serializing_if = "Option::is_none")]
    file: Option<PathRepr>,
    #[serde(skip_serializing_if = "Option::is_none")]
    url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    start_ns: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    end_ns: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    artist: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    album: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    genre: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    track: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    album_artist: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    disc: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    composer: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    publisher: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    duration_ns: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cue_sheet: Option<PathRepr>,
    /// H5c: Texter, Stimmung, deaktiviert (aus `.aimppl4`/XSPF)
    #[serde(skip_serializing_if = "Option::is_none")]
    lyricist: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    mood: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    disabled: bool,
}

impl From<&Entry> for EntryState {
    fn from(e: &Entry) -> Self {
        let (file, url) = match &e.location {
            Some(Location::File(p)) => (Some(PathRepr::from(p.as_path())), None),
            Some(Location::Url(u)) => (None, Some(u.clone())),
            None => (None, None),
        };
        Self {
            file,
            url,
            start_ns: e.range.map(|r| ns(r.start)),
            end_ns: e.range.and_then(|r| r.end).map(ns),
            title: e.title.clone(),
            artist: e.artist.clone(),
            album: e.album.clone(),
            genre: e.genre.clone(),
            date: e.date.clone(),
            track: e.track_number,
            album_artist: e.album_artist.clone(),
            disc: e.disc_number,
            composer: e.composer.clone(),
            publisher: e.publisher.clone(),
            duration_ns: e.duration.map(ns),
            cue_sheet: e.cue_sheet.as_deref().map(PathRepr::from),
            lyricist: e.lyricist.clone(),
            mood: e.mood.clone(),
            disabled: e.disabled,
        }
    }
}

impl EntryState {
    fn location(&self) -> Option<Location> {
        match (&self.file, &self.url) {
            (Some(f), _) => Some(Location::File(f.to_path())),
            (None, Some(u)) => Some(Location::Url(u.clone())),
            _ => None,
        }
    }

    fn range(&self) -> Option<Range> {
        self.start_ns.map(|s| Range {
            start: Duration::from_nanos(s),
            end: self.end_ns.map(Duration::from_nanos),
        })
    }

    fn to_entry(&self) -> Entry {
        Entry {
            location: self.location(),
            range: self.range(),
            title: self.title.clone(),
            artist: self.artist.clone(),
            album: self.album.clone(),
            genre: self.genre.clone(),
            date: self.date.clone(),
            track_number: self.track,
            album_artist: self.album_artist.clone(),
            disc_number: self.disc,
            composer: self.composer.clone(),
            publisher: self.publisher.clone(),
            duration: self.duration_ns.map(Duration::from_nanos),
            cue_sheet: self.cue_sheet.as_ref().map(PathRepr::to_path),
            lyricist: self.lyricist.clone(),
            mood: self.mood.clone(),
            disabled: self.disabled,
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
struct PlaylistState {
    name: String,
    locked: bool,
    /// Kennung der Definition einer intelligenten Playlist (W5)
    #[serde(skip_serializing_if = "Option::is_none")]
    smart: Option<u64>,
    /// BUG-106: Gruppen nach Album
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    group_by_album: bool,
    entries: Vec<EntryState>,
}

/// Verweis über Positionen (Kennungen werden beim Laden neu vergeben).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Slot {
    playlist: usize,
    entry: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum RepeatState {
    #[default]
    Off,
    Track,
    Playlist,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct BookmarkState {
    name: String,
    #[serde(flatten)]
    source: EntryState,
    position_ns: u64,
    /// W-3 (0.14.2): Art (`podcast`, `radio`); fehlt bei Dateien und in älteren Dateien
    #[serde(default, skip_serializing_if = "Option::is_none")]
    kind: Option<String>,
}

/// Gesamter gespeicherter Zustand.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SessionState {
    pub version: u32,
    playlists: Vec<PlaylistState>,
    active: Option<usize>,
    current: Option<Slot>,
    position_ns: u64,
    repeat: RepeatState,
    shuffle: bool,
    queue: Vec<Slot>,
    bookmarks: Vec<BookmarkState>,
    pub volume: f32,
    pub dsp: DspSettings,
    pub playback: PlaybackSettings,
    /// Zuletzt benutzter Skin (Fenster-Oberfläche, T5); fehlt in älteren Dateien.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skin: Option<PathBuf>,
    /// Equalizer-Fenster des Skins offen (U5); fehlt in älteren Dateien.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub equalizer_window: bool,
    /// Lage und Größe der Fenster, Andockzustand (U6); fehlt in älteren Dateien.
    #[serde(skip_serializing_if = "WindowLayout::is_empty")]
    pub windows: WindowLayout,
    /// Schließen versteckt die Fenster im Infobereich statt zu beenden (V1); Vorgabe aus,
    /// fehlt in älteren Dateien.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub close_to_tray: bool,
}

/// Lage (Inhalt oben links, Bildschirm) und Größe eines Fensters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct WindowGeom {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

/// Fenster der Skin-Oberfläche (U6): Hauptfenster, abgelöste Playlist, Equalizer. `None` =
/// unbekannt (die Fensterverwaltung wählt).
/// N6: Sortierung (Spalte, absteigend) und abgewählte Werte je Spalte einer Ansicht der
/// Bibliothek.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LibraryColumns {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sort: Option<(usize, bool)>,
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub hidden: std::collections::BTreeMap<usize, Vec<String>>,
    /// BUG-090: gezogene Spaltenbreiten (Spalte → Breite in Pixeln).
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub widths: std::collections::BTreeMap<usize, i32>,
    /// W-7 (`skin-library.md` v0.3 §3c): Textfilter je Spalte (Album, Interpret, Titel).
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub text: std::collections::BTreeMap<usize, LibraryTextFilter>,
    /// W-7: Bereichsfilter je Spalte (Jahr, Zuletzt gespielt).
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub ranges: std::collections::BTreeMap<usize, LibraryRangeFilter>,
}

/// W-7 (`skin-library.md` v0.3 §3c Nr. 1): Textfilter einer Spalte; ein Wert passt, wenn er
/// einem Eintrag gleicht (ohne Rücksicht auf Groß-/Kleinschreibung), einen „enthält“-Eintrag
/// enthält oder leer ist und „(leer)“ gewählt ist (ODER innerhalb der Spalte).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LibraryTextFilter {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub contains: Vec<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub empty: bool,
}

impl LibraryTextFilter {
    /// Kein Eintrag (= „alle“)?
    pub fn is_empty(&self) -> bool {
        self.values.is_empty() && self.contains.is_empty() && !self.empty
    }
}

/// W-7 (§3c Nr. 2): Bereichsfilter einer Spalte, Grenzen eingeschlossen (Jahr als Zahl, Datum
/// als `JJJJMMTT`); fehlt eine Grenze, ist der Bereich dort offen. `empty`: auch Zeilen ohne
/// Wert.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LibraryRangeFilter {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<i64>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub empty: bool,
}

impl LibraryRangeFilter {
    /// Keine Grenze und kein „(leer)“ (= „alle“)?
    pub fn is_empty(&self) -> bool {
        self.from.is_none() && self.to.is_none() && !self.empty
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowLayout {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub main: Option<WindowGeom>,
    /// Die angedockte Playlist ist als eigenes Fenster abgelöst.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub playlist_detached: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub playlist: Option<WindowGeom>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub equalizer: Option<WindowGeom>,
    /// Lage der Infobox (V3; Größe = Formular).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub infobox: Option<WindowGeom>,
    /// Infobox offen (V3).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub infobox_open: bool,
    /// Schnellinfo abgeschaltet (V3; Vorgabe an).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub quick_info_off: bool,
    /// Tray-Steuerung angeheftet bzw. im Vordergrund (V3).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub tray_pinned: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub tray_on_top: bool,
    /// Darstellung der eingebauten Visualisierung (`VisualDisplay`, V4): `spectrum` oder
    /// `scope`; fehlt = aus.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub visualization: Option<String>,
    /// Fenster der Musikbibliothek (W2): Lage und Größe, offen, Lage des Teilers (Größe des
    /// Baums in Pixeln), gewählte Gruppierung (Index der Vorlage).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub library: Option<WindowGeom>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub library_open: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub library_split: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub library_grouping: Option<usize>,
    /// N6 (`skin-library.md` v0.2 §3a): Sortierung und Spaltenfilter der Bibliothek je Ansicht
    /// (Schlüssel „Quelle:Gruppierung“).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub library_columns: std::collections::BTreeMap<String, LibraryColumns>,
    /// R2c (BUG-058): Zustand je ACS4-Skin (Schlüssel: Dateiname in Kleinbuchstaben) –
    /// eingebettete Playlist und Musikbibliothek sichtbar, Größe des Hauptfensters. Fehlt ein
    /// Eintrag, startet der Skin kompakt.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub skin_frames: std::collections::BTreeMap<String, SkinFrames>,
    /// BUG-112 (`skin-library.md` §3d): Positionen der Zähler, die die Bedienung setzt
    /// (`LogicalOperatorCounter` …, etwa das Farbschema), je Skin (Schlüssel: Dateiname in
    /// Kleinbuchstaben) und Zähler.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub skin_counters: std::collections::BTreeMap<String, std::collections::BTreeMap<String, i64>>,
    /// BUG-115: eigene Fenster des Skins (Formulare mit `master`) je Skin (Schlüssel wie
    /// `skin_counters`) und Formular: sichtbar und Lage.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub skin_windows:
        std::collections::BTreeMap<String, std::collections::BTreeMap<String, SkinWindow>>,
    /// D2 (`ui-scaling.md` §4): Faktor in Prozent beim Speichern (fehlt = 100). Lagen und
    /// Größen oben sind logisch (Skin-Pixel).
    #[serde(default, skip_serializing_if = "scale_is_default")]
    pub scale: u16,
    /// D2: Lage des Hauptfensters in Gerätepixeln (nur bei einem Faktor ≠ 100 %).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub main_screen: Option<(i32, i32)>,
}

fn scale_is_default(v: &u16) -> bool {
    *v <= 100
}

/// BUG-115: gemerkter Zustand eines eigenen Fensters des Skins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SkinWindow {
    /// sichtbar
    pub open: bool,
    /// Lage (Bildschirm), falls bekannt
    pub pos: Option<(i32, i32)>,
    /// BUG-137 Teil 2: Größe (Fenster eines per Skript abgedockten Formulars); ältere
    /// Versionen übergehen das Feld
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<(u32, u32)>,
}

/// R2c (BUG-058): gemerkter Zustand eines ACS4-Skins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SkinFrames {
    /// `PlaylistFrame` sichtbar
    pub playlist: bool,
    /// `MusicLibraryFrame` sichtbar (eingebettet bzw. Fenster offen)
    pub library: bool,
    /// Größe des Hauptfensters
    pub w: u32,
    pub h: u32,
}

impl WindowLayout {
    /// Nichts bekannt?
    pub fn is_empty(&self) -> bool {
        *self == WindowLayout::default()
    }
}

impl Default for SessionState {
    fn default() -> Self {
        Self {
            version: VERSION,
            playlists: Vec::new(),
            active: None,
            current: None,
            position_ns: 0,
            repeat: RepeatState::Off,
            shuffle: false,
            queue: Vec::new(),
            bookmarks: Vec::new(),
            volume: 1.0,
            dsp: DspSettings::default(),
            playback: PlaybackSettings::default(),
            skin: None,
            equalizer_window: false,
            windows: WindowLayout::default(),
            close_to_tray: false,
        }
    }
}

#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    Format(String),
    /// Neuere Version, die diese Ausgabe nicht kennt.
    Version(u32),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Io(e) => write!(f, "{e}"),
            Error::Format(e) => write!(f, "Sitzungsdatei fehlerhaft: {e}"),
            Error::Version(v) => write!(f, "Sitzungsdatei hat unbekannte Version {v}"),
        }
    }
}

impl std::error::Error for Error {}

fn slot(set: &PlaylistSet, item: ItemRef) -> Option<Slot> {
    let playlist = set.all().iter().position(|p| p.id == item.playlist)?;
    let entry = set.all()[playlist].index_of(item.entry)?;
    Some(Slot { playlist, entry })
}

fn item(set: &PlaylistSet, s: Slot) -> Option<ItemRef> {
    let p = set.all().get(s.playlist)?;
    let e = p.entries().get(s.entry)?;
    Some(ItemRef {
        playlist: p.id,
        entry: e.id,
    })
}

impl SessionState {
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("Zustand ist immer serialisierbar")
    }

    pub fn from_json(text: &str) -> Result<Self, Error> {
        let s: SessionState =
            serde_json::from_str(text).map_err(|e| Error::Format(e.to_string()))?;
        if s.version > VERSION {
            return Err(Error::Version(s.version));
        }
        Ok(s)
    }

    /// Schreibt atomar (temporäre Datei, dann umbenennen); H5d: `.db` → Datenbank, nur
    /// Änderungen, eine Transaktion.
    pub fn save(&self, path: &Path) -> Result<(), Error> {
        if jam_store::is_db(path) {
            return sessdb::save(path, self);
        }
        write_atomic(path, self.to_json().as_bytes())
    }

    /// Liest den Zustand; `Ok(None)`, wenn es noch keine Datei gibt. H5d: `.db` → Datenbank
    /// (beim ersten Mal mit Übernahme von `session.json` daneben).
    pub fn load(path: &Path) -> Result<Option<Self>, Error> {
        if jam_store::is_db(path) {
            return sessdb::load(path);
        }
        match std::fs::read_to_string(path) {
            Ok(text) => Self::from_json(&text).map(Some),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(Error::Io(e)),
        }
    }

    pub fn position(&self) -> Duration {
        Duration::from_nanos(self.position_ns)
    }

    /// Keine Playlist gespeichert (z. B. nur der Skin).
    pub fn is_empty(&self) -> bool {
        self.playlists.is_empty()
    }

    /// Playlists ersetzen (Name, Einträge; Messungen und Tests, H5d).
    #[doc(hidden)]
    pub fn set_playlists(&mut self, lists: Vec<(String, Vec<Entry>)>) {
        self.playlists = lists
            .into_iter()
            .map(|(name, entries)| PlaylistState {
                name,
                entries: entries.iter().map(EntryState::from).collect(),
                ..PlaylistState::default()
            })
            .collect();
    }

    /// Einträge der Playlist `k` (Messungen und Tests, H5d).
    #[doc(hidden)]
    pub fn playlist_entries(&self, k: usize) -> Vec<Entry> {
        self.playlists
            .get(k)
            .map(|p| p.entries.iter().map(EntryState::to_entry).collect())
            .unwrap_or_default()
    }
}

/// Standardort (H5d): die gemeinsame Datenbank `$XDG_CONFIG_HOME/jamplayer/jamplayer.db`,
/// sonst `~/.config/jamplayer/jamplayer.db` (bisher `session.json` im selben Ordner).
pub fn default_path() -> Option<PathBuf> {
    jam_store::paths::db_file()
}

/// Nach dem Speichern beim Beenden bzw. bei einer Panik: Datenbank auf den Stand bringen
/// (WAL übertragen); bei einer JSON-Datei nichts.
pub fn finish(path: &Path) {
    if jam_store::is_db(path) {
        sessdb::checkpoint(path);
    }
}

impl Session {
    /// Aktuellen Zustand erfassen (Position = hörbare Position).
    pub fn snapshot(&self) -> SessionState {
        let set = &self.playlists;
        let current_item = self
            .now_playing()
            .map(|n| n.0)
            .or_else(|| self.nav.current());
        let mode = self.nav.mode();
        SessionState {
            version: VERSION,
            playlists: set
                .all()
                .iter()
                .map(|p| PlaylistState {
                    name: p.name.clone(),
                    locked: p.is_locked(),
                    smart: p.smart,
                    group_by_album: p.group_by_album,
                    entries: p.entries().iter().map(EntryState::from).collect(),
                })
                .collect(),
            active: set
                .active()
                .and_then(|a| set.all().iter().position(|p| p.id == a)),
            current: current_item.and_then(|i| slot(set, i)),
            // gestoppt nach dem Wiederherstellen: die noch nicht eingelöste Position (T5)
            position_ns: if self.now_playing().is_some() {
                ns(self.position())
            } else {
                ns(self.resume_position)
            },
            repeat: match mode.repeat {
                Repeat::Off => RepeatState::Off,
                Repeat::Track => RepeatState::Track,
                Repeat::Playlist => RepeatState::Playlist,
            },
            shuffle: mode.shuffle,
            queue: self.nav.queue().filter_map(|q| slot(set, *q)).collect(),
            bookmarks: self
                .bookmarks
                .all()
                .iter()
                .map(|b| BookmarkState {
                    name: b.name.clone(),
                    source: EntryState::from(&Entry {
                        location: Some(b.location.clone()),
                        range: b.range,
                        ..Default::default()
                    }),
                    position_ns: ns(b.position),
                    kind: b.kind.key().map(str::to_owned),
                })
                .collect(),
            volume: self.player().volume(),
            dsp: self.player().dsp(),
            playback: self.player().playback(),
            skin: None,
            equalizer_window: false,
            windows: WindowLayout::default(),
            close_to_tray: false,
        }
    }

    /// Position, ab der [`Session::resume`] spielen würde (nach dem Wiederherstellen).
    pub fn resume_position(&self) -> Duration {
        self.resume_position
    }

    /// Zustand übernehmen (ersetzt Playlists, Warteschlange, Lesezeichen und Einstellungen).
    /// Startet keine Wiedergabe; danach z. B. [`Session::resume`].
    pub fn restore(&mut self, state: &SessionState) {
        self.stop();
        self.playlists = PlaylistSet::new();
        for p in &state.playlists {
            let id = self.playlists.create(p.name.clone());
            if let Ok(list) = self.playlists.get_mut(id) {
                let _ = list.add(p.entries.iter().map(EntryState::to_entry));
                // H4: Wiederherstellen ist kein Schritt (Verlauf nicht über einen Neustart)
                list.clear_history();
                list.set_locked(p.locked);
                list.smart = p.smart;
                list.group_by_album = p.group_by_album;
            }
        }
        if let Some(a) = state.active.and_then(|i| self.playlists.all().get(i)) {
            let id = a.id;
            let _ = self.playlists.set_active(id);
        }
        self.nav = jam_playlist::Navigator::new(self.next_tag ^ 0x9E37_79B9_7F4A_7C15);
        self.nav.set_mode(PlayMode {
            repeat: match state.repeat {
                RepeatState::Off => Repeat::Off,
                RepeatState::Track => Repeat::Track,
                RepeatState::Playlist => Repeat::Playlist,
            },
            shuffle: state.shuffle,
        });
        for q in &state.queue {
            if let Some(i) = item(&self.playlists, *q) {
                self.nav.enqueue(i);
            }
        }
        if let Some(cur) = state.current.and_then(|c| item(&self.playlists, c)) {
            self.nav.resync(cur, &self.playlists);
        }
        self.resume_position = state.position();
        self.bookmarks = Default::default();
        for b in &state.bookmarks {
            if let Some(location) = b.source.location() {
                self.bookmarks.add(Bookmark {
                    name: b.name.clone(),
                    range: b.source.range(),
                    position: Duration::from_nanos(b.position_ns),
                    kind: jam_playlist::BookmarkKind::from_key(b.kind.as_deref(), &location),
                    location,
                });
            }
        }
        let p = self.player();
        p.set_volume(state.volume);
        p.set_dsp(state.dsp);
        p.set_playback(state.playback);
    }

    /// Wiedergabe des wiederhergestellten Titels ab der gespeicherten Position.
    pub fn resume(&mut self) -> bool {
        let pos = std::mem::take(&mut self.resume_position);
        if !self.play() {
            return false;
        }
        if pos > Duration::ZERO {
            self.seek(pos);
        }
        true
    }
}

/// Schreibt `data` atomar nach `path`: Ordner anlegen, Zwischendatei `<name>.json.tmp`
/// schreiben und auf die Platte bringen (`fsync`), dann umbenennen. Ein Absturz oder
/// Stromausfall hinterlässt die alte oder die neue Datei, nie eine halbe (Antwort 437).
pub fn write_atomic(path: &Path, data: &[u8]) -> Result<(), Error> {
    use std::io::Write;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(Error::Io)?;
    }
    let tmp = path.with_extension("json.tmp");
    let mut f = std::fs::File::create(&tmp).map_err(Error::Io)?;
    f.write_all(data).map_err(Error::Io)?;
    f.sync_all().map_err(Error::Io)?;
    drop(f);
    std::fs::rename(&tmp, path).map_err(Error::Io)
}

/// Antwort 443: die bisherige Fassung von `path` als `<name>.bak` behalten (eine Generation,
/// ersetzt eine ältere); ohne Datei nichts. Atomar wie [`write_atomic`].
pub fn keep_backup(path: &Path) -> Result<(), Error> {
    // H5d: die Datenbank schreibt jede Änderung als Transaktion (alt oder neu, nie halb)
    if jam_store::is_db(path) {
        return Ok(());
    }
    let data = match std::fs::read(path) {
        Ok(d) => d,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(Error::Io(e)),
    };
    let mut name = path.as_os_str().to_owned();
    name.push(".bak");
    write_atomic(Path::new(&name), &data)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// H5c: Texter, Stimmung und „deaktiviert“ überstehen das Speichern; Vorgabe fehlt im JSON.
    #[test]
    fn entry_flags_roundtrip() {
        let e = Entry {
            lyricist: Some("T".into()),
            mood: Some("ruhig".into()),
            disabled: true,
            ..Entry::file("/m/a.wav")
        };
        let s = EntryState::from(&e);
        let json = serde_json::to_string(&s).unwrap();
        let back: EntryState = serde_json::from_str(&json).unwrap();
        assert_eq!(back.to_entry(), e);
        let plain = serde_json::to_string(&EntryState::from(&Entry::file("/m/b.wav"))).unwrap();
        assert!(
            !plain.contains("disabled") && !plain.contains("mood"),
            "{plain}"
        );
    }
}
