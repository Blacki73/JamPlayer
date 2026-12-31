//! Wiedergabezustand als Quelle der eingebauten Provider (`skin-data-providers.md` v0.17 §11,
//! Testversion T2).
//!
//! [`PlaybackState`] beschreibt, was der Player gerade tut (Zustand, Position, laufender Titel,
//! Lautstärke, Name der aktiven Playlist). [`PlaybackState::pin_source`] erzeugt daraus die
//! Pin-Tabelle ([`RestState`]); der Ruhezustand (§10) ist der Sonderfall
//! `PlaybackState::default()`: `PlaybackState::default().pin_source() == RestState::default()`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::expr::ExprValue;
use crate::reststate::RestState;
use crate::template::TextValue;

/// Wiedergabe: gestoppt, spielt, pausiert (Werte von `prvPlayerState.State`: 0, 1, 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlayStatus {
    /// gestoppt (0)
    #[default]
    Stopped,
    /// spielt (1)
    Playing,
    /// pausiert (2)
    Paused,
}

impl PlayStatus {
    /// Wert von `prvPlayerState.State`.
    pub fn code(self) -> i64 {
        match self {
            PlayStatus::Stopped => 0,
            PlayStatus::Playing => 1,
            PlayStatus::Paused => 2,
        }
    }
}

/// H3: Einträge einer Playlist, geteilt statt kopiert (Zustand, Pin-Tabelle, Formulare,
/// Zwischenspeicher der Liste). Vergleich zuerst über den Zeiger, dann über den Inhalt;
/// Änderungen über `DerefMut` kopieren nur, wenn die Einträge noch geteilt sind.
#[derive(Debug, Clone, Default)]
pub struct Tracks(Arc<Vec<TrackData>>);

impl Tracks {
    /// Dieselben Einträge (gleicher Speicher)?
    pub fn same(&self, other: &Tracks) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl PartialEq for Tracks {
    fn eq(&self, other: &Tracks) -> bool {
        self.same(other) || *self.0 == *other.0
    }
}

impl std::ops::Deref for Tracks {
    type Target = Vec<TrackData>;
    fn deref(&self) -> &Vec<TrackData> {
        &self.0
    }
}

impl std::ops::DerefMut for Tracks {
    fn deref_mut(&mut self) -> &mut Vec<TrackData> {
        Arc::make_mut(&mut self.0)
    }
}

impl From<Vec<TrackData>> for Tracks {
    fn from(v: Vec<TrackData>) -> Tracks {
        Tracks(Arc::new(v))
    }
}

impl<'a> IntoIterator for &'a Tracks {
    type Item = &'a TrackData;
    type IntoIter = std::slice::Iter<'a, TrackData>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl FromIterator<TrackData> for Tracks {
    fn from_iter<I: IntoIterator<Item = TrackData>>(it: I) -> Tracks {
        Tracks(Arc::new(it.into_iter().collect()))
    }
}

/// Daten des laufenden Titels (Metadaten und technische Daten aus der Datei).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TrackData {
    /// Pfad der Datei.
    pub path: PathBuf,
    /// Titel.
    pub title: Option<String>,
    /// Interpret.
    pub artist: Option<String>,
    /// Album.
    pub album: Option<String>,
    /// Album-Interpret.
    pub album_artist: Option<String>,
    /// Genre.
    pub genre: Option<String>,
    /// Datum bzw. Jahr wie im Tag.
    pub date: Option<String>,
    /// Titelnummer.
    pub track_number: Option<u32>,
    /// Kommentar.
    pub comment: Option<String>,
    /// Dauer in Millisekunden.
    pub duration_ms: u64,
    /// Abtastrate in Hz.
    pub sample_rate: u32,
    /// Kanalzahl.
    pub channels: u16,
    /// Bittiefe (falls bekannt).
    pub bit_depth: Option<u32>,
    /// Dateigröße in Bytes.
    pub file_size: u64,
    /// Position in der Playlist (1-basiert).
    pub index: usize,
    /// J3: Anzahl der Einträge der Playlist (`%Total`; 0 = unbekannt, dann leer).
    pub total: usize,
    /// Bewertung 0–5 aus der Bibliothek (W1); `None` = nicht in der Bibliothek (angezeigt wie
    /// 0, W3).
    pub rating: Option<u8>,
    /// Nicht verfügbar: die Datei fehlt (`skin-list-controls.md` §3.9, X3). Die Liste zeigt dann
    /// den Dateinamen ohne Endung, keine Dauer und als Zeile 2 den Hinweis
    /// [`PlaylistData::missing_text`], gedämpft.
    pub missing: bool,
    /// Deaktiviert (H5d, Antwort zu 470): wird beim Weiterschalten übersprungen und wie
    /// nicht verfügbare Einträge gedämpft gezeichnet (`FontDisabled` bzw. halbe Deckkraft).
    pub disabled: bool,
    /// Radio-Strom (Y1): ohne Länge; die Liste zeigt keine Dauer.
    pub stream: bool,
    /// Bitrate in kbit/s aus dem Strom (`icy-br`, Y1); sonst aus Größe und Dauer berechnet.
    pub bitrate: Option<u32>,
    /// R4 (W1): Hörstand einer Podcast-Folge („30 %“, „gehört“); die Playlist stellt ihn der
    /// Zeile 2 voran (JamPlayer-Festlegung, Rückfrage 493).
    pub progress: Option<String>,
    /// S1 (W7): Podcast-Folge – keine Bewertung (die Playlist lässt den Bereich der Sterne
    /// leer, `…MarkAvailable` = 0).
    pub no_rating: bool,
    /// W-2 (0.14.2): eigene Zeile 2 statt Format, Abtastrate, Bitrate und Größe (Podcast-Folge:
    /// Erscheinungsdatum und Dauer).
    pub second_line: Option<String>,
}

impl TrackData {
    /// Aus den Titelinformationen von `jam-core` (beim Öffnen gelesen) und der Dateigröße.
    pub fn from_core(info: &jam_core::TrackInfo, file_size: u64, index: usize) -> Self {
        TrackData {
            path: info.path.clone(),
            title: info.title.clone(),
            artist: info.artist.clone(),
            album: info.album.clone(),
            album_artist: info.album_artist.clone(),
            genre: info.genre.clone(),
            date: info.date.clone(),
            track_number: info.track_number,
            comment: info.comment.clone(),
            duration_ms: info.duration.map_or(0, |d| d.as_millis() as u64),
            sample_rate: info.source_spec.sample_rate,
            channels: info.source_spec.channels,
            bit_depth: info.bits_per_sample,
            file_size,
            index,
            total: 0,
            rating: None,
            missing: false,
            disabled: false,
            stream: false,
            bitrate: None,
            progress: None,
            no_rating: false,
            second_line: None,
        }
    }

    /// Bitrate in kbit/s: Dateigröße · 8 / Dauer (bei PCM praktisch Abtastrate · Kanäle ·
    /// Bittiefe; 16 758 158 Bytes in 95 s → 1411,2) [UNBESTÄTIGT für komprimierte Formate,
    /// Rückfrage 129].
    pub fn bitrate_kbps(&self) -> f64 {
        if let Some(b) = self.bitrate {
            return f64::from(b);
        }
        if self.duration_ms == 0 {
            return 0.0;
        }
        self.file_size as f64 * 8.0 / self.duration_ms as f64
    }

    /// Dateiname ohne Endung.
    pub fn file_stem(&self) -> String {
        self.path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    /// Endung in Großbuchstaben (`%FileFormat`).
    pub fn format_name(&self) -> String {
        self.path
            .extension()
            .map(|s| s.to_string_lossy().to_uppercase())
            .unwrap_or_default()
    }

    /// Ordner ohne abschließenden Trenner.
    pub fn dir(&self) -> String {
        self.path
            .parent()
            .map(Path::to_string_lossy)
            .map(|s| s.trim_end_matches('/').to_owned())
            .unwrap_or_default()
    }
}

/// Zustand des Players für die Provider.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaybackState {
    /// gestoppt/spielt/pausiert
    pub status: PlayStatus,
    /// Position im laufenden Titel in Millisekunden.
    pub position_ms: u64,
    /// Laufender bzw. zuletzt geöffneter Titel. Gestoppt wird er nicht angezeigt (§11:
    /// `prvPlayingFileInfo` leer, Dauer 0).
    pub track: Option<TrackData>,
    /// Lautstärke 0…1.
    pub volume: f64,
    /// Name der aktiven Playlist.
    pub playlist_name: String,
    /// Zufallswiedergabe an (`acPlayerShuffle.State`, Testversion T3).
    pub shuffle: bool,
    /// Wiederholung an (`acPlayerRepeat.State`: 0 = aus, 1 = an).
    pub repeat: bool,
    /// Stumm (`acPlayerVolumeMute.State`).
    pub mute: bool,
    /// Einträge der aktiven Playlist (Testversion T4, `skin-list-controls.md` §3.6); geteilt
    /// (H3).
    pub playlist: Tracks,
    /// Aktueller Titel der Playlist (Index in `playlist`), auch gestoppt.
    pub playlist_current: Option<usize>,
    /// Equalizer des Players (`skin-data-providers.md` §12); `None` = Ruhewerte (0 dB).
    pub equalizer: Option<EqualizerValues>,
    /// Balance −1 … +1 (`prvBalance.Action`, p = (b + 1) / 2; U5).
    pub balance: f64,
    /// Equalizer-Fenster offen (`EqualizerFrame.Visible`, U5).
    pub equalizer_window: bool,
    /// Weitere offene Formularfenster (`<Formular>.Visible` = 1, V3: `InfoBoxWindow`, `QFI`,
    /// `TrayControl`).
    pub open_forms: Vec<String>,
    /// Verborgene Formularfenster (`<Formular>.Visible` = 0; S2: abgedockte, ausgeblendete
    /// Playlist, deren Ruhewert sonst 1 wäre).
    pub closed_forms: Vec<String>,
    /// Liedtext des laufenden Titels (`prvPlayingFileInfo.LiveLyrics`, V3).
    pub lyrics: Option<String>,
    /// Eintrag der Schnellinfo (`prvQFI`, `skin-forms.md` §3, V3).
    pub qfi: Option<TrackData>,
    /// Umschalter der Tray-Steuerung: `TrayControl.Pin`, `TrayControl.StayOnTop` (V3).
    pub tray_pin: bool,
    /// siehe [`PlaybackState::tray_pin`]
    pub tray_on_top: bool,
    /// Hauptfenster im Vordergrund (`acMainStayOnTop.State`, F6a BUG-036).
    pub on_top: bool,
    /// BUG-112 (`skin-library.md` §3d): der Desktop bevorzugt dunkles Aussehen
    /// (`<Formular>.NightMode` = 1; XDG-Portal `color-scheme`).
    pub night_mode: bool,
    /// Fenster der Musikbibliothek offen (`acUtilsAudioLibrary.State`, F6a BUG-037).
    pub library_window: bool,
    /// Inhalt der Musikbibliothek (W2); `None` = Ruhezustand.
    pub library: Option<crate::library::LibraryView>,
    /// Cover des laufenden Titels (`prvPlayingFileInfo.CoverArt`, W3).
    pub cover: Option<CoverArt>,
    /// Cover des Eintrags der Schnellinfo (`prvQFI.CoverArt`, W3).
    pub qfi_cover: Option<CoverArt>,
    /// Registerkarten der Playlists (`prvPlaylistManager.Action`, W5): Namen und aktive Karte;
    /// leer = Ruhezustand („Default“).
    pub playlist_tabs: Vec<String>,
    /// siehe [`PlaybackState::playlist_tabs`]
    pub playlist_tab: usize,
    /// Zeile 2 nicht verfügbarer Einträge (§3.9), siehe [`PlaylistData::missing_text`].
    pub missing_text: String,
    /// Name der Gruppe der Radio-Einträge, siehe [`PlaylistData::radio_group`] (Y6).
    pub radio_group: String,
    /// siehe [`PlaylistData::group_by_album`] (F6c)
    pub group_by_album: bool,
    /// siehe [`PlaylistData::album_with_artist`] (BUG-106)
    pub album_with_artist: bool,
    /// Zeitplaner (X3): laufende Aufgabe (Name, Restzeit in ms) für `prvScheduler` und
    /// `acOptionShutdown.State`; `None` = aus (Ruhewerte).
    pub scheduler: Option<(String, u64)>,
    /// Stream-Aufnahme (Y3, `acPlayerRadioCapture`); `None` = kein Radiostrom (Aktion nicht
    /// verfügbar, §10).
    pub radio_capture: Option<RadioCapture>,
    /// „Nach dem aktuellen Titel stoppen“ gewählt (R2: `acPlayerStop.Flashing` blinkt,
    /// Katalog `acPlayerStop`).
    pub stop_after_current: bool,
    /// Hauptfenster im Infobereich versteckt (R2: `TrayControl.State` [UNBESTÄTIGT,
    /// Rückfrage 487]).
    pub in_tray: bool,
    /// Sekundentakt für `Flashing` (R2): ungerade Sekunde = 1.
    pub blink: bool,
}

/// Zustand der Stream-Aufnahme für `acPlayerRadioCapture` (Katalog).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RadioCapture {
    /// Aufnahme läuft (`State` = 1)
    pub active: bool,
    /// Dauer in Sekunden (`RecordingDuration`)
    pub secs: u64,
    /// Datei ohne Pfad (`RecordingFileName`), leer = keine
    pub file_name: String,
    /// Größe der Datei in Bytes (`RecordingFileSize`)
    pub file_size: u64,
    /// nur ein Titel (`acPlayerRadioCaptureSingleTrack.State`, Y6)
    pub single: bool,
}

/// Cover für `CoverArtDisplay` (W3); gleich, wenn es dasselbe Bild ist.
#[derive(Debug, Clone)]
pub struct CoverArt(pub std::sync::Arc<jam_render::ScaledImage>);

impl PartialEq for CoverArt {
    fn eq(&self, o: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.0, &o.0)
    }
}

/// Equalizer-Werte für `prvEqualizer` (`skin-data-providers.md` §12, U4).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct EqualizerValues {
    /// Verstärkung je Profilwert in dB (Index = Nummer von `Band<n>`, JamPlayer: 0…19).
    pub gains_db: Vec<f64>,
    /// Vorverstärkung in dB.
    pub preamp_db: f64,
    /// Equalizer eingeschaltet (`prvEqualizer.Enabled`, `acEqualizerSwitch.State`).
    pub enabled: bool,
    /// BUG-093: Name der gewählten Voreinstellung (`prvEqualizer.Preset`); `None` = von Hand
    /// eingestellt ([`EQ_CUSTOM_PRESET`]).
    pub preset: Option<String>,
}

/// Text von `prvEqualizer.Preset` ohne gewählte Voreinstellung (`skin-text.md` §1.2).
pub const EQ_CUSTOM_PRESET: &str = "User defined preset";

/// Inhalt der aktiven Playlist für die Liste `Playlist` (`skin-list-controls.md` §3.6).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlaylistData {
    /// Einträge in Reihenfolge (geteilt, H3).
    pub entries: Tracks,
    /// Aktueller Titel (Index in `entries`).
    pub current: Option<usize>,
    /// Zeile 2 nicht verfügbarer Einträge (§3.9; JamPlayer übersetzt); leer =
    /// [`MISSING_TEXT`].
    pub missing_text: String,
    /// Name der Gruppe der Radio-Einträge (Y6, JamPlayer übersetzt, Antwort 287); leer =
    /// [`RADIO_GROUP`].
    pub radio_group: String,
    /// Gruppen nach Album statt nach Ordner, auch für Netzadressen (Playlist „Podcasts“,
    /// F6c: Gruppe = Titel des Podcasts)
    pub group_by_album: bool,
    /// BUG-106 (Nachtrag): Gruppen nach „Sortieren nach Album“ heißen „Interpret – Album“, ohne
    /// Album „Interpret – (Ordner)“, ohne Interpret „(Ordner)“; der Schlüssel ist dieser Name
    pub album_with_artist: bool,
}

/// Name der Gruppe der Radio-Einträge ohne Übersetzung (Y2, JamPlayer-Festlegung; übersetzt
/// über [`PlaylistData::radio_group`], Y6).
pub const RADIO_GROUP: &str = "Radio";

/// Zeile 2 eines nicht verfügbaren Eintrags ohne Übersetzung (`skin-list-controls.md` §3.9).
pub const MISSING_TEXT: &str = "< not found >";

impl PlaylistData {
    /// Gesamtdauer in Millisekunden (nicht verfügbare Einträge tragen nichts bei, §3.9).
    pub fn total_ms(&self) -> u64 {
        self.entries
            .iter()
            .filter(|t| !t.missing)
            .map(|t| t.duration_ms)
            .sum()
    }

    /// Name der Gruppe der Radio-Einträge.
    pub fn radio_group_name(&self) -> &str {
        if self.radio_group.is_empty() {
            RADIO_GROUP
        } else {
            &self.radio_group
        }
    }

    /// Text der Zeile 2 nicht verfügbarer Einträge.
    pub fn missing_line(&self) -> &str {
        if self.missing_text.is_empty() {
            MISSING_TEXT
        } else {
            &self.missing_text
        }
    }

    /// Gesamtgröße in Bytes.
    pub fn total_size(&self) -> u64 {
        self.entries.iter().map(|t| t.file_size).sum()
    }

    /// Inhaltsangabe `Anzahl / dd:hh:mm:ss / Größe` (`Playlist.ContentInfo`, §3.6).
    pub fn content_info(&self) -> String {
        format!(
            "{} / {} / {}",
            self.entries.len(),
            TextValue::Time {
                ms: self.total_ms(),
                days: true
            }
            .display(),
            format_size(self.total_size())
        )
    }
}

/// Größenangabe: `0 B`, sonst mit zwei Nachkommastellen in KB/MB/GB (Basis 1024;
/// beobachtet nur MB, `87.14 MB`) [UNBESTÄTIGT, Rückfrage 132].
pub fn format_size(bytes: u64) -> String {
    const K: f64 = 1024.0;
    let b = bytes as f64;
    if bytes == 0 {
        "0 B".into()
    } else if b < K {
        format!("{bytes} B")
    } else if b < K * K {
        format!("{:.2} KB", b / K)
    } else if b < K * K * K {
        format!("{:.2} MB", b / (K * K))
    } else {
        format!("{:.2} GB", b / (K * K * K))
    }
}

impl Default for PlaybackState {
    /// Ruhezustand (§10): gestoppt, nichts geladen, Lautstärke 0,8, Playlist `Default`.
    fn default() -> Self {
        PlaybackState {
            status: PlayStatus::Stopped,
            position_ms: 0,
            track: None,
            volume: 0.8,
            playlist_name: "Default".into(),
            shuffle: false,
            repeat: false,
            mute: false,
            playlist: Tracks::default(),
            playlist_current: None,
            equalizer: None,
            balance: 0.0,
            equalizer_window: false,
            open_forms: Vec::new(),
            closed_forms: Vec::new(),
            lyrics: None,
            qfi: None,
            tray_pin: false,
            tray_on_top: false,
            on_top: false,
            night_mode: false,
            library_window: false,
            library: None,
            cover: None,
            qfi_cover: None,
            playlist_tabs: Vec::new(),
            playlist_tab: 0,
            missing_text: String::new(),
            radio_group: String::new(),
            group_by_album: false,
            album_with_artist: false,
            scheduler: None,
            radio_capture: None,
            stop_after_current: false,
            in_tray: false,
            blink: false,
        }
    }
}

/// Prozentwert mit zwei Nachkommastellen (`5.82%`).
pub fn percent(fraction: f64) -> String {
    format!("{:.2}%", (fraction * 100.0).clamp(0.0, 100.0))
}

impl PlaybackState {
    /// Laufender Titel, falls nicht gestoppt.
    pub fn current(&self) -> Option<&TrackData> {
        match self.status {
            PlayStatus::Stopped => None,
            _ => self.track.as_ref(),
        }
    }

    /// Position / Dauer (0…1); 0 ohne laufenden Titel.
    pub fn fraction(&self) -> f64 {
        match self.current() {
            Some(t) if t.duration_ms > 0 => {
                (self.position_ms as f64 / t.duration_ms as f64).clamp(0.0, 1.0)
            }
            _ => 0.0,
        }
    }

    /// Pin-Tabelle zu diesem Zustand (§10 als Grundlage, §11 darüber).
    pub fn pin_source(&self) -> RestState {
        let mut r = RestState::default();
        self.apply(&mut r);
        r
    }

    /// Trägt die Werte dieses Zustands in `r` ein.
    pub fn apply(&self, r: &mut RestState) {
        let cur = self.current();
        let sec = |ms: u64| ms / 1000 * 1000;
        let pos = if cur.is_some() {
            sec(self.position_ms)
        } else {
            0
        };
        let dur = cur.map_or(0, |t| sec(t.duration_ms));
        r.set_builtin(
            "prvPlayerState",
            "State",
            ExprValue::Int(self.status.code()),
        );
        // Wiedergabe-/Pause-Schalter folgt `State` (§11) [UNBESTÄTIGT: Wert 1 nur bei „spielt“]
        r.set_builtin(
            "acPlayerPlayPause",
            "State",
            ExprValue::Int(i64::from(self.status == PlayStatus::Playing)),
        );
        let time = |ms| TextValue::Time { ms, days: false };
        // R2 (BUG-056): auch als Zahl (Katalog: Sekunden), etwa als Eingang eines Providers
        r.set_builtin(
            "prvPlayerState",
            "TrackPosition",
            ExprValue::Int((pos / 1000) as i64),
        );
        r.set_builtin(
            "prvPlayerState",
            "TrackDuration",
            ExprValue::Int((dur / 1000) as i64),
        );
        r.set_display("prvPlayerState", "TrackPosition", time(pos));
        r.set_display("prvPlayerState", "TrackDuration", time(dur));
        r.set_display(
            "prvPlayerState",
            "TrackPositionRemaining",
            TextValue::Remaining {
                ms: dur.saturating_sub(pos),
            },
        );
        r.set_display(
            "prvPlayerState",
            "Progress",
            TextValue::Text(percent(self.fraction())),
        );
        // Playlist (T4, `skin-list-controls.md` §3.6; leer wie `skin-text.md` §1.2)
        let pl = PlaylistData {
            entries: self.playlist.clone(),
            current: self.playlist_current,
            missing_text: self.missing_text.clone(),
            radio_group: self.radio_group.clone(),
            group_by_album: self.group_by_album,
            album_with_artist: self.album_with_artist,
        };
        r.set_display(
            "Playlist",
            "Count",
            TextValue::Number(pl.entries.len() as i64),
        );
        r.set_display(
            "Playlist",
            "Duration",
            TextValue::Time {
                ms: pl.total_ms(),
                days: true,
            },
        );
        r.set_display(
            "Playlist",
            "Size",
            TextValue::Text(format_size(pl.total_size())),
        );
        r.set_display(
            "Playlist",
            "ContentInfo",
            TextValue::Text(pl.content_info()),
        );
        r.set_playlist(pl);
        if !self.playlist_tabs.is_empty() {
            r.set_playlist_tabs(self.playlist_tabs.clone(), self.playlist_tab);
        }
        if let Some(lib) = &self.library {
            r.set_library(lib.clone());
        }
        // Umschalter (Testversion T3; Katalog: 0 = aus, 1 = an)
        for (src, on) in [
            ("acPlayerShuffle", self.shuffle),
            ("acPlayerRepeat", self.repeat),
            ("acPlayerVolumeMute", self.mute),
        ] {
            r.set_builtin(src, "State", ExprValue::Int(i64::from(on)));
        }
        // F6b: Aktionen am fokussierten Eintrag (angebunden seit F6a) sind verfügbar, sobald die
        // Playlist Einträge hat [UNBESTÄTIGT, Rückfrage 416]; Ruhezustand: nicht verfügbar (v0.9)
        if !self.playlist.is_empty() {
            for a in [
                "acPlaylistFocusedItemShowQTE",
                "acPlaylistOpenFolderWithSelectedFile",
            ] {
                r.set_builtin(a, "Action", ExprValue::Int(1));
            }
        }
        // F6a (BUG-036/037): Zustand am Knopf; auch als Aktion `….State` immer verfügbar
        r.set_toggle("acMainStayOnTop", "State", self.on_top);
        // BUG-112: Nachtmodus des Desktops (alle Formulare)
        r.set_form_pin("NightMode", ExprValue::Int(i64::from(self.night_mode)));
        r.set_toggle("acUtilsAudioLibrary", "State", self.library_window);
        r.set_slider("prvPlayerState", "Action", self.fraction());
        // Mausrad an der Position: 5 s je Raste (`SeekInc=5`, Antwort 130 b)
        let dur_ms = cur.map_or(0, |t| t.duration_ms);
        r.set_slider_step(
            "prvPlayerState",
            if dur_ms > 0 {
                (5000.0 / dur_ms as f64).min(1.0)
            } else {
                0.0
            },
        );
        r.set_slider("prvVolume", "Action", self.volume.clamp(0.0, 1.0));
        // Equalizer: Regler p = (v + 15) / 30 (§12)
        if let Some(eq) = &self.equalizer {
            let p = |db: f64| ((db + 15.0) / 30.0).clamp(0.0, 1.0);
            for (k, v) in eq.gains_db.iter().enumerate() {
                r.set_slider("prvEqualizer", &format!("Band{k}"), p(*v));
            }
            r.set_slider("prvEqualizer", "Preamp", p(eq.preamp_db));
            r.set_toggle("prvEqualizer", "Enabled", eq.enabled);
            r.set_toggle("acEqualizerSwitch", "State", eq.enabled);
            r.set_display(
                "prvEqualizer",
                "Preset",
                TextValue::Text(eq.preset.clone().unwrap_or_else(|| EQ_CUSTOM_PRESET.into())),
            );
        }
        // Balance (§12): p = (b + 100) / 200, hier b in −1 … +1
        r.set_slider(
            "prvBalance",
            "Action",
            ((self.balance + 1.0) / 2.0).clamp(0.0, 1.0),
        );
        // Zeitplaner (X3, Katalog `prvScheduler`, `acOptionShutdown`): aktive Aufgabe mit
        // Restzeit; `Flashing` wechselt jede Sekunde [UNBESTÄTIGT: Takt]
        if let Some((task, ms)) = &self.scheduler {
            let t = TextValue::Time {
                ms: ms / 1000 * 1000,
                days: false,
            };
            r.set_builtin("prvScheduler", "State", ExprValue::Int(1));
            r.set_builtin("acOptionShutdown", "State", ExprValue::Int(1));
            r.set_display("prvScheduler", "Time", t.clone());
            r.set_display("prvSleepTime", "Time", t.clone());
            r.set_display("prvScheduler", "Task", TextValue::Text(task.clone()));
            r.set_display(
                "prvScheduler",
                "DisplayValue",
                TextValue::Text(format!("{task} {}", t.display())),
            );
            let blink = i64::from((ms / 1000) % 2 == 1);
            r.set_builtin("prvScheduler", "Flashing", ExprValue::Int(blink));
            r.set_builtin("prvSleepTime", "Flashing", ExprValue::Int(blink));
        }
        // Stream-Aufnahme (Y3, Katalog `acPlayerRadioCapture`): verfügbar bei einem
        // Radiostrom; `Flashing` wechselt jede Sekunde, solange sie läuft [UNBESTÄTIGT: Takt]
        if let Some(c) = &self.radio_capture {
            let src = "acPlayerRadioCapture";
            r.set_builtin(src, "Action", ExprValue::Int(1));
            r.set_builtin(src, "State", ExprValue::Int(i64::from(c.active)));
            // „nur den laufenden Titel“ (Y6, Antwort 295 [UNBESTÄTIGT])
            let one = "acPlayerRadioCaptureSingleTrack";
            r.set_builtin(one, "Action", ExprValue::Int(1));
            r.set_builtin(
                one,
                "State",
                ExprValue::Int(i64::from(c.active && c.single)),
            );
            r.set_builtin(
                src,
                "Flashing",
                ExprValue::Int(i64::from(c.active && c.secs % 2 == 1)),
            );
            r.set_builtin(src, "RecordingDuration", ExprValue::Int(c.secs as i64));
            r.set_builtin(src, "RecordingFileSize", ExprValue::Int(c.file_size as i64));
            r.set_display(
                src,
                "RecordingDuration",
                TextValue::Time {
                    ms: c.secs * 1000,
                    days: false,
                },
            );
            r.set_display(
                src,
                "RecordingFileName",
                TextValue::Text(c.file_name.clone()),
            );
            r.set_builtin(
                src,
                "RecordingFileName",
                ExprValue::Text(c.file_name.clone()),
            );
            r.set_display(
                src,
                "RecordingFileSize",
                TextValue::Text(if c.file_name.is_empty() {
                    String::new()
                } else {
                    format_size(c.file_size)
                }),
            );
        }
        if self.equalizer_window {
            r.set_named_form_pin("EqualizerFrame", "Visible", ExprValue::Int(1));
        }
        // BUG-115: `Active` eigener Fenster = 1, solange sichtbar [UNBESTÄTIGT, Rückfrage 551]
        for f in &self.open_forms {
            r.set_named_form_pin(f, "Visible", ExprValue::Int(1));
            r.set_named_form_pin(f, "Active", ExprValue::Int(1));
        }
        for f in &self.closed_forms {
            r.set_named_form_pin(f, "Visible", ExprValue::Int(0));
            r.set_named_form_pin(f, "Active", ExprValue::Int(0));
        }
        // Umschalter der offenen Tray-Steuerung (Wert und als Aktion verfügbar)
        if self.open_forms.iter().any(|f| {
            f.eq_ignore_ascii_case("TrayControl") || f.eq_ignore_ascii_case("TrayControlFlow")
        }) {
            r.set_toggle("TrayControl", "Pin", self.tray_pin);
            r.set_toggle("TrayControl", "StayOnTop", self.tray_on_top);
            // H5d: `PinChildren` zeigt denselben Zustand [UNBESTÄTIGT, Rückfrage 477]
            r.set_toggle("TrayControl", "PinChildren", self.tray_on_top);
        }
        // Schnellinfo (V3): Daten des Eintrags
        if let Some(t) = &self.qfi {
            r.set_display(
                "prvQFI",
                "FileInfo",
                TextValue::FileInfo(Box::new(t.clone())),
            );
            let name = t
                .path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            r.set_display("prvQFI", "FileName", TextValue::Text(name));
            r.set_display(
                "prvQFI",
                "Duration",
                TextValue::Time {
                    ms: t.duration_ms / 1000 * 1000,
                    days: false,
                },
            );
            // Bewertung (W3, `skin-layout.md` v0.23 §7.20): Wert aus der Bibliothek, für jede
            // Datei verfügbar
            r.set_display(
                "prvQFI",
                "Mark",
                TextValue::Number(if t.no_rating {
                    0
                } else {
                    i64::from(t.rating.unwrap_or(0))
                }),
            );
            // S1 (W7): Podcast-Folgen ohne Bewertung
            r.set_builtin(
                "prvQFI",
                "MarkAvailable",
                ExprValue::Int(i64::from(!t.no_rating)),
            );
            // R1 (Katalog `prvQFI`): weitere Angaben des Eintrags, als Zahl und Text
            let kbps = t.bitrate_kbps().round() as i64;
            let khz = i64::from(t.sample_rate / 1000);
            let bits = t.bit_depth.map_or(0, i64::from);
            let remote = i64::from(t.stream) * 2;
            for (pin, n, text) in [
                ("Bitrate", kbps, kbps.to_string()),
                ("SampleRate", khz, khz.to_string()),
                (
                    "BitDepth",
                    bits,
                    t.bit_depth.map(|b| b.to_string()).unwrap_or_default(),
                ),
                ("Source", remote, remote.to_string()),
            ] {
                r.set_builtin("prvQFI", pin, ExprValue::Int(n));
                r.set_display("prvQFI", pin, TextValue::Text(text));
            }
            r.set_builtin(
                "prvQFI",
                "Duration",
                ExprValue::Int((t.duration_ms / 1000) as i64),
            );
            if let Some(c) = &self.qfi_cover {
                r.set_cover("prvQFI", c.0.clone());
            }
        }
        r.set_display(
            "prvVolume",
            "Progress",
            TextValue::Text(percent(self.volume)),
        );
        r.set_display(
            "prvPlaylistManager",
            "ActivePlaylistName",
            TextValue::Text(self.playlist_name.clone()),
        );
        r.set_builtin(
            "prvPlaylistManager",
            "ActivePlaylistName",
            ExprValue::Text(self.playlist_name.clone()),
        );
        // R2 (Katalog `acPlayerStop`): blinkt, solange „nach dem aktuellen Titel stoppen“
        // gewählt ist [UNBESTÄTIGT: Takt, wie `prvScheduler.Flashing`]
        r.set_builtin(
            "acPlayerStop",
            "Flashing",
            ExprValue::Int(i64::from(self.stop_after_current && self.blink)),
        );
        r.set_builtin(
            "TrayControl",
            "State",
            ExprValue::Int(i64::from(self.in_tray)),
        );
        let (bitrate, khz) = cur.map_or((0, 0), |t| {
            (t.bitrate_kbps().round() as i64, t.sample_rate / 1000)
        });
        r.set_display("prvPlayingFileInfo", "BitRate", TextValue::Number(bitrate));
        r.set_display(
            "prvPlayingFileInfo",
            "SampleRate",
            TextValue::Text(format!("{khz:03}")),
        );
        r.set_display(
            "prvPlayingFileInfo",
            "Mark",
            TextValue::Number(
                cur.filter(|t| !t.no_rating)
                    .map_or(0, |t| i64::from(t.rating.unwrap_or(0))),
            ),
        );
        if let Some(t) = cur {
            // S1 (W7): Podcast-Folgen ohne Bewertung
            r.set_builtin(
                "prvPlayingFileInfo",
                "MarkAvailable",
                ExprValue::Int(i64::from(!t.no_rating)),
            );
            if let Some(c) = &self.cover {
                r.set_cover("prvPlayingFileInfo", c.0.clone());
            }
        }
        match cur {
            Some(t) => {
                r.set_display(
                    "prvPlayingFileInfo",
                    "FileInfo",
                    TextValue::FileInfo(Box::new(t.clone())),
                );
                // ein Titel ist geladen: `acPlayableFile…` verfügbar (§10 v0.9 umgekehrt)
                r.remove_action_prefix_unavailable("acPlayableFile");
                // H5c: A-B-Wiederholung braucht einen Titel (Ruhezustand: nicht verfügbar, v0.9)
                r.set_builtin("acPlayerRepeatPartAB", "Action", ExprValue::Int(1));
                // BUG-123 (M5 `SeekBar3`, Visibility `acPlayerStopAtEnd.Action`): „Stopp
                // nach dem Titel“ ist mit geladenem Titel verfügbar (Ruhezustand: 0)
                r.set_builtin("acPlayerStopAtEnd", "Action", ExprValue::Int(1));
            }
            None => r.remove_display("prvPlayingFileInfo", "FileInfo"),
        }
        // Liedtext (V3): nur mit laufendem Titel
        if let (Some(_), Some(l)) = (cur, self.lyrics.as_ref().filter(|l| !l.is_empty())) {
            r.set_display(
                "prvPlayingFileInfo",
                "LiveLyrics",
                TextValue::Text(l.clone()),
            );
        }
    }
}

/// Zustandsdatei für `skin-render --state` (Prüfhaken für das Spec-Team, Testversion T2).
///
/// Textdatei mit Zeilen `Schlüssel = Wert`; leere Zeilen und Zeilen mit `#` am Anfang werden
/// übergangen, Schlüssel ohne Beachtung der Groß-/Kleinschreibung:
///
/// ```text
/// file = 01 Morning Light.wav   # mehrfach: Playlist in dieser Reihenfolge
/// index = 1                      # laufender Titel, 1-basiert (Vorgabe 1)
/// state = pause                  # stop | play | pause (Vorgabe stop)
/// position = 5.53                # Sekunden (Vorgabe 0)
/// volume = 0.8                   # 0…1 (Vorgabe 0,8)
/// playlist = Default             # Name der aktiven Playlist (Vorgabe Default)
/// ```
///
/// Relative Pfade gelten relativ zum Ordner der Zustandsdatei ([`StateFile::resolve`]).
#[derive(Debug, Clone, PartialEq)]
pub struct StateFile {
    /// Audiodateien der Playlist.
    pub files: Vec<PathBuf>,
    /// Laufender Titel (1-basiert).
    pub index: usize,
    /// Zustand.
    pub status: PlayStatus,
    /// Position in Sekunden.
    pub position: f64,
    /// Lautstärke 0…1.
    pub volume: f64,
    /// Name der aktiven Playlist.
    pub playlist: String,
}

impl StateFile {
    /// Liest den Text einer Zustandsdatei; Fehler nennen die Zeile.
    pub fn parse(text: &str) -> Result<StateFile, String> {
        let d = PlaybackState::default();
        let mut s = StateFile {
            files: Vec::new(),
            index: 1,
            status: PlayStatus::Stopped,
            position: 0.0,
            volume: d.volume,
            playlist: d.playlist_name,
        };
        for (n, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let err = |m: &str| format!("Zeile {}: {m}", n + 1);
            let (k, v) = line
                .split_once('=')
                .ok_or_else(|| err("`Schlüssel = Wert` erwartet"))?;
            let v = v.trim();
            let num = |what: &str| v.parse::<f64>().map_err(|_| err(what));
            match k.trim().to_ascii_lowercase().as_str() {
                "file" => s.files.push(PathBuf::from(v)),
                "index" => s.index = v.parse().map_err(|_| err("Index: Zahl ab 1 erwartet"))?,
                "state" => {
                    s.status = match v.to_ascii_lowercase().as_str() {
                        "stop" | "stopped" => PlayStatus::Stopped,
                        "play" | "playing" => PlayStatus::Playing,
                        "pause" | "paused" => PlayStatus::Paused,
                        _ => return Err(err("state: stop, play oder pause erwartet")),
                    }
                }
                "position" => s.position = num("position: Sekunden erwartet")?.max(0.0),
                "volume" => s.volume = num("volume: Zahl 0…1 erwartet")?.clamp(0.0, 1.0),
                "playlist" => s.playlist = v.to_owned(),
                other => return Err(err(&format!("unbekannter Schlüssel „{other}“"))),
            }
        }
        if s.index == 0 || (!s.files.is_empty() && s.index > s.files.len()) {
            return Err(format!(
                "index {} außerhalb der Playlist (1…{})",
                s.index,
                s.files.len()
            ));
        }
        Ok(s)
    }

    /// Relative Dateipfade auf den Ordner `base` beziehen.
    pub fn resolve(&mut self, base: &Path) {
        for f in &mut self.files {
            if f.is_relative() {
                *f = base.join(&*f);
            }
        }
    }

    /// Pfad des laufenden Titels.
    pub fn current_file(&self) -> Option<&Path> {
        self.files.get(self.index - 1).map(PathBuf::as_path)
    }

    /// Wiedergabezustand mit den Daten `track` des laufenden Titels (aus der Datei gelesen).
    pub fn playback(&self, track: Option<TrackData>) -> PlaybackState {
        PlaybackState {
            status: self.status,
            position_ms: (self.position * 1000.0).round() as u64,
            track,
            volume: self.volume,
            playlist_name: self.playlist.clone(),
            ..PlaybackState::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reststate::PinSource;

    /// Ruhezustand = Sonderfall des Zustandsobjekts.
    #[test]
    fn default_is_rest_state() {
        assert_eq!(PlaybackState::default().pin_source(), RestState::default());
    }

    fn track() -> TrackData {
        TrackData {
            path: "/ref/own/audio/01 Morning Light.wav".into(),
            title: Some("Morning Light".into()),
            duration_ms: 95_000,
            sample_rate: 44_100,
            channels: 2,
            bit_depth: Some(16),
            file_size: 16_758_158,
            index: 1,
            ..TrackData::default()
        }
    }

    /// BUG-093: `prvEqualizer.Preset` = Name der Voreinstellung, ohne „User defined preset“.
    #[test]
    fn eq_preset_display() {
        let mut s = PlaybackState {
            equalizer: Some(EqualizerValues {
                preset: Some("Rock".into()),
                ..EqualizerValues::default()
            }),
            ..PlaybackState::default()
        };
        let d = |s: &PlaybackState| {
            s.pin_source()
                .display_value("prvEqualizer", None, "Preset")
                .unwrap()
                .display()
        };
        assert_eq!(d(&s), "Rock");
        s.equalizer.as_mut().unwrap().preset = None;
        assert_eq!(d(&s), EQ_CUSTOM_PRESET);
        assert_eq!(
            d(&PlaybackState::default()),
            EQ_CUSTOM_PRESET,
            "Ruhezustand"
        );
    }

    /// §11: pausiert bei 5,53 s im 95-s-Titel.
    #[test]
    fn paused_values() {
        let s = PlaybackState {
            status: PlayStatus::Paused,
            position_ms: 5_530,
            track: Some(track()),
            ..PlaybackState::default()
        };
        let r = s.pin_source();
        let d = |src: &str, pin: &str| r.display_value(src, None, pin).unwrap().display();
        assert_eq!(
            r.builtin("prvPlayerState", "State"),
            Some(ExprValue::Int(2))
        );
        assert_eq!(d("prvPlayerState", "TrackPosition"), "00:00:05");
        assert_eq!(d("prvPlayerState", "TrackDuration"), "00:01:35");
        assert_eq!(d("prvPlayerState", "TrackPositionRemaining"), "-00:01:30");
        assert_eq!(d("prvPlayerState", "Progress"), "5.82%");
        assert_eq!(d("prvPlayingFileInfo", "BitRate"), "1411");
        assert_eq!(d("prvPlayingFileInfo", "SampleRate"), "044");
        assert_eq!(d("prvPlayingFileInfo", "Mark"), "0");
        assert_eq!(d("prvPlaylistManager", "ActivePlaylistName"), "Default");
        assert_eq!(d("prvVolume", "Progress"), "80.00%");
        let p = r.slider_position("prvPlayerState", "Action").unwrap();
        assert!((p - 5.53 / 95.0).abs() < 1e-9);
        assert!(r
            .display_value("prvPlayingFileInfo", None, "FileInfo")
            .is_some());
    }

    /// Y3: Stream-Aufnahme an `acPlayerRadioCapture` (verfügbar, Zustand, Dauer, Datei).
    #[test]
    fn radio_capture_values() {
        let s = PlaybackState {
            radio_capture: Some(RadioCapture {
                active: true,
                secs: 3_725,
                file_name: "A - B.mp3".into(),
                file_size: 3 << 20,
                single: false,
            }),
            ..PlaybackState::default()
        };
        let r = s.pin_source();
        let src = "acPlayerRadioCapture";
        let d = |pin: &str| r.display_value(src, None, pin).unwrap().display();
        assert_eq!(r.builtin(src, "Action"), Some(ExprValue::Int(1)));
        assert_eq!(r.builtin(src, "State"), Some(ExprValue::Int(1)));
        assert_eq!(r.builtin(src, "Flashing"), Some(ExprValue::Int(1)));
        assert_eq!(
            r.builtin(src, "RecordingFileSize"),
            Some(ExprValue::Int(3 << 20))
        );
        assert_eq!(d("RecordingDuration"), "01:02:05");
        assert_eq!(d("RecordingFileName"), "A - B.mp3");
        assert_eq!(d("RecordingFileSize"), format_size(3 << 20));
        // „nur ein Titel“ (Y6): verfügbar, Zustand nur bei einer solchen Aufnahme
        let one = "acPlayerRadioCaptureSingleTrack";
        assert_eq!(r.builtin(one, "Action"), Some(ExprValue::Int(1)));
        assert_eq!(r.builtin(one, "State"), Some(ExprValue::Int(0)));
        let mut s1 = s.clone();
        if let Some(c) = s1.radio_capture.as_mut() {
            c.single = true;
        }
        let r1 = s1.pin_source();
        assert_eq!(r1.builtin(one, "State"), Some(ExprValue::Int(1)));
        assert_eq!(r1.builtin(src, "State"), Some(ExprValue::Int(1)));
        // ohne Radiostrom: Ruhezustand (nicht verfügbar)
        for a in [src, one] {
            assert_eq!(
                PlaybackState::default().pin_source().builtin(a, "Action"),
                Some(ExprValue::Int(0)),
                "{a}"
            );
        }
    }

    /// §11: gestoppt mit geladenem Titel → wie leer.
    #[test]
    fn stopped_values() {
        let s = PlaybackState {
            status: PlayStatus::Stopped,
            position_ms: 5_530,
            track: Some(track()),
            ..PlaybackState::default()
        };
        let r = s.pin_source();
        let d = |src: &str, pin: &str| r.display_value(src, None, pin).unwrap().display();
        assert_eq!(
            r.builtin("prvPlayerState", "State"),
            Some(ExprValue::Int(0))
        );
        assert_eq!(d("prvPlayerState", "TrackPosition"), "00:00:00");
        assert_eq!(d("prvPlayerState", "TrackDuration"), "00:00:00");
        assert_eq!(d("prvPlayerState", "TrackPositionRemaining"), "00:00:00");
        assert_eq!(d("prvPlayerState", "Progress"), "0.00%");
        assert_eq!(d("prvPlayingFileInfo", "BitRate"), "0");
        assert_eq!(d("prvPlayingFileInfo", "SampleRate"), "000");
        assert!(r
            .display_value("prvPlayingFileInfo", None, "FileInfo")
            .is_none());
        assert_eq!(s.pin_source(), PlaybackState::default().pin_source());
    }

    #[test]
    fn state_file() {
        let mut f = StateFile::parse(
            "# Probe\nfile = a.wav\nFILE=/abs/b.wav\nindex=2\nstate = Pause\nposition=5.53\nvolume=0.5\n",
        )
        .unwrap();
        f.resolve(Path::new("/x"));
        assert_eq!(
            f.files,
            [PathBuf::from("/x/a.wav"), PathBuf::from("/abs/b.wav")]
        );
        assert_eq!(f.current_file(), Some(Path::new("/abs/b.wav")));
        let p = f.playback(None);
        assert_eq!(p.status, PlayStatus::Paused);
        assert_eq!(p.position_ms, 5530);
        assert_eq!(p.volume, 0.5);
        assert_eq!(p.playlist_name, "Default");
        assert!(StateFile::parse("state = laut").is_err());
        assert!(StateFile::parse("foo = 1").is_err());
        assert!(StateFile::parse("ohne Gleich").is_err());
        assert!(StateFile::parse("file=a\nindex=3").is_err());
        assert_eq!(
            StateFile::parse("").unwrap().playback(None),
            PlaybackState::default()
        );
    }
}
