//! Einstellungen der Oberfläche (V5, JamPlayer-Festlegung, Rückfrage 213): eigene Datei
//! `settings.json` **neben der Sitzungsdatei**, also im Standardfall
//! `$XDG_CONFIG_HOME/jamplayer/settings.json` (sonst `~/.config/jamplayer/settings.json`).
//!
//! Hier stehen Vorlieben, die nicht zum Wiedergabestand gehören: Sprache, Ausgabegerät,
//! Lautstärkeschritt, „Immer im Vordergrund“ und geänderte Tastenkürzel. Was schon in der
//! Sitzung steht (Skin, ReplayGain und Übergänge, Schnellinfo, Schließen in den Infobereich),
//! bleibt dort. Fehlende Felder bekommen ihre Vorgabe, unbekannte werden überlesen.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::state::Error;

/// Aktuelle Version der Einstellungsdatei.
pub const SETTINGS_VERSION: u32 = 1;
/// Name der Datei neben der Sitzungsdatei.
pub const SETTINGS_FILE: &str = "settings.json";
/// Vorgabe des Lautstärkeschritts in Prozent (`[Player] VolumeInc=2`).
pub const DEFAULT_VOLUME_STEP: u32 = 2;
/// Erlaubte Lautstärkeschritte in Prozent.
pub const VOLUME_STEPS: [u32; 5] = [1, 2, 5, 10, 20];

/// Gespeicherte Einstellungen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub version: u32,
    /// Sprache der Oberfläche (`de`, `en`); fehlt = aus `LANG`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// Ausgabegerät (Kennung aus `jam_audio::list_devices`); fehlt = Standardgerät. Wirkt
    /// beim nächsten Start; `--device` hat Vorrang.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output_device: Option<String>,
    /// Lautstärkeschritt in Prozent (Tasten +/−, Mausrad am Symbol, Skin-Aktionen).
    pub volume_step: u32,
    /// Hauptfenster immer im Vordergrund.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub always_on_top: bool,
    /// Kurzinfos (Tooltips) an Knöpfen zeigen (F6c, Vorgabe an).
    #[serde(skip_serializing_if = "is_true")]
    pub show_tooltips: bool,
    /// Geänderte lokale Tastenkürzel: Aktion → Taste (z. B. `"settings": "Ctrl+P"`, leer =
    /// keine Taste); nicht genannte Aktionen haben ihre Vorgabe.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub shortcuts: BTreeMap<String, String>,
    /// Musikordner der Bibliothek (W1); als Text, Ordner ohne UTF-8-Namen nimmt der Dialog
    /// nicht an.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub library_folders: Vec<String>,
    /// Bewertungen auch in die Tags der Dateien schreiben (W1, Vorgabe aus).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub library_write_ratings: bool,
    /// S12 (BUG-069): als AppImage ohne installierte Desktop-Datei eine eigene unter
    /// `~/.local/share/applications` anlegen (Symbol in der Anwendungsleiste unter Wayland;
    /// Vorgabe an, `false` entfernt die eigene wieder).
    #[serde(skip_serializing_if = "is_true")]
    pub appimage_desktop_integration: bool,
    /// S13 (BUG-070): Geräteauswahl zeigt alle ALSA-Geräte statt der kurzen Liste.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub output_device_all: bool,
    /// D2 (`ui-scaling.md` §2): Skalierung der Oberfläche in Prozent (100 … 300 in
    /// 5-%-Schritten); 0 = automatisch (Vorgabe). `--scale` hat Vorrang.
    #[serde(skip_serializing_if = "is_zero_u16")]
    pub ui_scale: u16,
    /// Zuletzt gewählte Einstellungen des Schlaftimers (X3). Ein laufender Timer übersteht
    /// keinen Neustart.
    #[serde(skip_serializing_if = "SleepSettings::is_default")]
    pub sleep: SleepSettings,
    /// Wecker (X3); eingeschaltet wirkt er auch nach einem Neustart.
    #[serde(skip_serializing_if = "AlarmSettings::is_default")]
    pub alarm: AlarmSettings,
    /// Konverter (X4): zuletzt gewähltes Format, Ziel und Vorlage
    #[serde(skip_serializing_if = "ConvertSettings::is_default")]
    pub convert: ConvertSettings,
    /// Puffer für Internetradio in Sekunden (Y1, Vorgabe 5, 1–60).
    #[serde(skip_serializing_if = "is_default_radio_buffer")]
    pub radio_buffer_secs: u32,
    /// HLS: höchste Bandbreite der Variante in kbit/s (Y2); 0 = die höchste.
    #[serde(skip_serializing_if = "is_zero")]
    pub radio_max_kbps: u32,
    /// Zuletzt geöffnete Adressen, neueste zuerst (Y2, höchstens [`RECENT_URLS`]).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub recent_urls: Vec<String>,
    /// Stream-Aufnahme (Y3): Zielordner, Vorlage, Aufteilen, Format
    #[serde(skip_serializing_if = "RecordSettings::is_default")]
    pub record: RecordSettings,
    /// Radio-Browser (Y3b): Klickzählung und Favoriten
    #[serde(skip_serializing_if = "RadioBrowserSettings::is_default")]
    pub radio_browser: RadioBrowserSettings,
    /// Scrobbling (Y4): Dienste, Radio, Ausschlüsse; Zugangsdaten stehen getrennt in
    /// `scrobble-credentials.json` (0600)
    #[serde(skip_serializing_if = "ScrobbleSettings::is_default")]
    pub scrobble: ScrobbleSettings,
    /// Podcasts (Y5): Aktualisieren, automatisch laden, aufräumen; die Abos selbst stehen in
    /// der gemeinsamen Datenbank (H5d; bisher `$XDG_DATA_HOME/jamplayer/podcasts.json`)
    #[serde(skip_serializing_if = "PodcastSettings::is_default")]
    pub podcasts: PodcastSettings,
    /// Formate (F4): Zielrate der DSD-Wandlung, SoundFont für MIDI
    #[serde(skip_serializing_if = "FormatSettings::is_default")]
    pub formats: FormatSettings,
}

/// Wählbare Zielraten der DSD → PCM-Wandlung in Hz (für DSD auf 48-kHz-Basis entsprechend
/// 96 bzw. 192 kHz).
pub const DSD_PCM_RATES: [u32; 2] = [88_200, 176_400];

/// Einstellungen der Formate (F4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FormatSettings {
    /// DSD → PCM: 88 200 oder 176 400 Hz
    pub dsd_pcm_rate: u32,
    /// DSD um +6 dB anheben, mit Begrenzer (F6c, Vorgabe aus)
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub dsd_boost: bool,
    /// DSD als DoP ausgeben (H5, Vorgabe aus): nur ohne Klangbearbeitung, bei 100 % Lautstärke,
    /// ohne Blenden und mit einem Gerät, das 32 Bit Ganzzahl in der DoP-Rate annimmt
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub dsd_dop: bool,
    /// SoundFont (SF2) für MIDI; leer = automatisch aus `/usr/share/sounds/sf2/` (F6c,
    /// Antwort 396), ohne Fund wird MIDI mit Meldung abgelehnt
    #[serde(skip_serializing_if = "String::is_empty")]
    pub soundfont: String,
}

impl Default for FormatSettings {
    fn default() -> Self {
        FormatSettings {
            dsd_pcm_rate: DSD_PCM_RATES[0],
            dsd_boost: false,
            dsd_dop: false,
            soundfont: String::new(),
        }
    }
}

impl FormatSettings {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub fn clamp(&mut self) {
        if !DSD_PCM_RATES.contains(&self.dsd_pcm_rate) {
            self.dsd_pcm_rate = DSD_PCM_RATES[0];
        }
    }

    /// An die Dekoder weitergeben (gilt ab dem nächsten geöffneten Titel).
    pub fn apply(&self) {
        use jam_audio::formats::{set_options, DsdRate, FormatOptions};
        set_options(FormatOptions {
            dsd_rate: if self.dsd_pcm_rate >= 176_400 {
                DsdRate::X4
            } else {
                DsdRate::X2
            },
            dsd_boost: self.dsd_boost,
            dsd_dop: self.dsd_dop,
            soundfont: Some(PathBuf::from(self.soundfont.trim()))
                .filter(|p| !p.as_os_str().is_empty()),
        });
    }
}

/// Wählbare Abstände des Aktualisierens in Stunden (0 = nur von Hand).
pub const PODCAST_REFRESH_HOURS: [u32; 7] = [0, 1, 2, 3, 6, 12, 24];
/// Wählbare Tage bis zum Löschen gehörter, geladener Folgen (0 = nie).
pub const PODCAST_DELETE_DAYS: [u32; 6] = [0, 1, 3, 7, 14, 30];

/// Einstellungen der Podcasts (Y5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PodcastSettings {
    /// Aktualisieren beim Start und alle N Stunden (0 = nur von Hand)
    pub refresh_hours: u32,
    /// neueste Folge eines Abos automatisch laden, wenn sie neu ist
    pub auto_download: bool,
    /// geladene, gehörte Folgen nach N Tagen löschen (0 = nie)
    pub delete_after_days: u32,
    /// Land der Podcast-Suche (ISO 3166, zwei Buchstaben; leer = aus dem Gebietsschema, F6c)
    pub search_country: String,
    /// R7 (W6): Zielordner neuer Folgen (Unterordner je Abo); leer = `<Musikordner>/Podcasts`
    pub folder: String,
    /// R5 (W3): Reihenfolge der Playlist „Podcasts“
    pub sort: PodcastSort,
}

/// Reihenfolge der Playlist „Podcasts“ (R5).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PodcastSort {
    /// je Abo in Feed-Reihenfolge (bis 0.10)
    Feed,
    /// nach Veröffentlichung, neueste zuerst (Vorgabe)
    #[default]
    NewestFirst,
    /// nach Veröffentlichung, älteste zuerst
    OldestFirst,
}

impl Default for PodcastSettings {
    fn default() -> Self {
        PodcastSettings {
            refresh_hours: 6,
            auto_download: false,
            delete_after_days: 0,
            search_country: String::new(),
            folder: String::new(),
            sort: PodcastSort::default(),
        }
    }
}

impl PodcastSettings {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub fn clamp(&mut self) {
        self.refresh_hours = self.refresh_hours.min(24 * 7);
        self.delete_after_days = self.delete_after_days.min(365);
        let c = self.search_country.trim().to_ascii_uppercase();
        self.search_country = if c.len() == 2 && c.chars().all(|c| c.is_ascii_alphabetic()) {
            c
        } else {
            String::new()
        };
    }
}

/// Einstellungen des Scrobblings (Y4); Vorgabe: alles aus.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScrobbleSettings {
    pub listenbrainz: bool,
    pub lastfm: bool,
    pub librefm: bool,
    /// Radio scrobbeln (je ICY-Titel)
    pub radio: bool,
    /// Ordner, deren Titel nicht gemeldet werden
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub exclude: Vec<String>,
}

impl ScrobbleSettings {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Ist `path` ausgeschlossen (liegt in einem der Ordner)?
    pub fn excluded(&self, path: &Path) -> bool {
        self.exclude
            .iter()
            .any(|d| !d.trim().is_empty() && path.starts_with(Path::new(d.trim())))
    }

    /// Ordner aus- bzw. wieder einschließen; `true` = jetzt ausgeschlossen.
    pub fn toggle_exclude(&mut self, dir: &str) -> bool {
        let d = dir.trim().trim_end_matches('/').to_owned();
        if d.is_empty() {
            return false;
        }
        if self.exclude.contains(&d) {
            self.exclude.retain(|e| *e != d);
            false
        } else {
            self.exclude.push(d);
            true
        }
    }
}

/// Höchstzahl der Favoriten im Radio-Browser (Y3b).
pub const MAX_RADIO_FAVORITES: usize = 500;

/// Ein Favorit des Radio-Browsers (Y3b): auch ohne Netz anzeig- und abspielbar.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct RadioFavorite {
    /// `stationuuid` des Dienstes
    pub uuid: String,
    pub name: String,
    /// Adresse zum Abspielen (`url_resolved`, sonst `url`)
    pub url: String,
    /// Adresse des Senderlogos (leer = keins)
    #[serde(skip_serializing_if = "String::is_empty")]
    pub favicon: String,
    /// Land (ISO 3166-1, zwei Buchstaben), Codec, Bitrate und Tags für die Anzeige
    #[serde(skip_serializing_if = "String::is_empty")]
    pub countrycode: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub codec: String,
    #[serde(skip_serializing_if = "is_zero")]
    pub bitrate: u32,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub tags: String,
}

/// Einstellungen des Radio-Browsers (Y3b).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RadioBrowserSettings {
    /// Abrufe für die Beliebtheitsstatistik melden (`/json/url/…`, Vorgabe an)
    pub report_clicks: bool,
    /// Favoriten in der gewählten Reihenfolge
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub favorites: Vec<RadioFavorite>,
}

impl Default for RadioBrowserSettings {
    fn default() -> Self {
        Self {
            report_clicks: true,
            favorites: Vec::new(),
        }
    }
}

impl RadioBrowserSettings {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Favoriten ohne Kennung oder Adresse und Doppelte entfernen, Anzahl begrenzen.
    pub fn clamp(&mut self) {
        let mut seen = Vec::new();
        self.favorites.retain(|f| {
            let ok =
                !f.uuid.trim().is_empty() && !f.url.trim().is_empty() && !seen.contains(&f.uuid);
            if ok {
                seen.push(f.uuid.clone());
            }
            ok
        });
        self.favorites.truncate(MAX_RADIO_FAVORITES);
    }

    /// Ist `uuid` ein Favorit?
    pub fn is_favorite(&self, uuid: &str) -> bool {
        self.favorites.iter().any(|f| f.uuid == uuid)
    }

    /// Favorit an- oder abwählen; `true` = jetzt Favorit.
    pub fn toggle_favorite(&mut self, fav: RadioFavorite) -> bool {
        if self.is_favorite(&fav.uuid) {
            self.favorites.retain(|f| f.uuid != fav.uuid);
            false
        } else {
            self.favorites.push(fav);
            self.clamp();
            true
        }
    }
}

/// Vorgabe-Vorlage der Stream-Aufnahme (Y3).
pub const DEFAULT_RECORD_TEMPLATE: &str = "%Station%/%Artist% - %Title%";

/// Einstellungen der Stream-Aufnahme (Y3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RecordSettings {
    /// Zielordner (leer = „Radioaufnahmen“ im Musikordner)
    pub folder: String,
    /// Vorlage für Ordner und Namen (wie beim Konverter, zusätzlich `%Station%`)
    pub template: String,
    /// eine Datei je Titel
    pub split: bool,
    /// ersten, unvollständigen Titel verwerfen
    pub discard_first: bool,
    /// `original` (Rohdaten) oder ein Format des Konverters (`wav`, `flac`, `vorbis`, `mp3`,
    /// `opus`; Stufe/Qualität wie im Konverter eingestellt)
    pub format: String,
}

impl Default for RecordSettings {
    fn default() -> Self {
        Self {
            folder: String::new(),
            template: DEFAULT_RECORD_TEMPLATE.into(),
            split: true,
            discard_first: false,
            format: "original".into(),
        }
    }
}

impl RecordSettings {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Werte in ihre Grenzen bringen.
    pub fn clamp(&mut self) {
        if !["original", "wav", "flac", "vorbis", "mp3", "opus"].contains(&self.format.as_str()) {
            self.format = "original".into();
        }
        if self.template.trim().is_empty() {
            self.template = DEFAULT_RECORD_TEMPLATE.into();
        }
    }
}

/// Länge der Liste „letzte Adressen“ (Y2, Antwort 279).
pub const RECENT_URLS: usize = 10;

fn is_zero(v: &u32) -> bool {
    *v == 0
}

impl Settings {
    /// Adresse vorne in die Liste der letzten Adressen (ohne Doppelte, gekürzt).
    pub fn remember_url(&mut self, url: &str) {
        self.recent_urls.retain(|u| u != url);
        self.recent_urls.insert(0, url.to_owned());
        self.recent_urls.truncate(RECENT_URLS);
    }
}

/// Vorgabe des Radio-Puffers in Sekunden (Y1).
pub const DEFAULT_RADIO_BUFFER_SECS: u32 = 5;

fn is_default_radio_buffer(v: &u32) -> bool {
    *v == DEFAULT_RADIO_BUFFER_SECS
}

/// Wann der Schlaftimer auslöst (X3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SleepWhen {
    /// nach [`SleepSettings::minutes`] Minuten
    #[default]
    After,
    /// zur Uhrzeit [`SleepSettings::hour`]:[`SleepSettings::minute`] (nächstes Vorkommen)
    At,
    /// am Ende des laufenden Titels
    TrackEnd,
    /// am Ende der Playlist
    PlaylistEnd,
}

/// Was der Schlaftimer dann tut (X3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SleepAction {
    /// Wiedergabe anhalten
    #[default]
    Stop,
    /// JamPlayer beenden
    Quit,
    /// Ruhezustand (logind `Suspend`)
    Suspend,
    /// Herunterfahren (logind `PowerOff`)
    PowerOff,
}

/// Einstellungen des Schlaftimers (X3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SleepSettings {
    pub when: SleepWhen,
    /// Minuten für [`SleepWhen::After`]
    pub minutes: u32,
    /// Uhrzeit für [`SleepWhen::At`]
    pub hour: u8,
    pub minute: u8,
    pub action: SleepAction,
    /// Ausklingen vor dem Anhalten in Sekunden (0 = aus, sonst 5–60)
    pub fade_s: u32,
}

impl Default for SleepSettings {
    fn default() -> Self {
        Self {
            when: SleepWhen::After,
            minutes: 30,
            hour: 23,
            minute: 0,
            action: SleepAction::Stop,
            fade_s: 0,
        }
    }
}

impl SleepSettings {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Werte in ihre Grenzen bringen.
    pub fn clamp(&mut self) {
        self.minutes = self.minutes.clamp(1, 24 * 60);
        self.hour = self.hour.min(23);
        self.minute = self.minute.min(59);
        if self.fade_s != 0 {
            self.fade_s = self.fade_s.clamp(5, 60);
        }
    }
}

/// Quelle des Weckers (X3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlarmSource {
    /// Playlist [`AlarmSettings::playlist`] von vorn
    #[default]
    Playlist,
    /// Datei [`AlarmSettings::file`]
    File,
}

/// Zielformate des Konverters (Kurznamen, Reihenfolge der Auswahl).
pub const CONVERT_FORMATS: [&str; 8] = [
    "wav", "aiff", "flac", "wavpack", "ape", "vorbis", "mp3", "opus",
];
/// Zielraten des Konverters (0 = wie die Quelle).
pub const CONVERT_RATES: [u32; 5] = [0, 44100, 48000, 88200, 96000];

/// Einstellungen des Konverters (X4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ConvertSettings {
    /// `wav`, `aiff`, `flac`, `wavpack`, `ape`, `vorbis`, `mp3` oder `opus`
    pub format: String,
    /// WAV und AIFF: 16 oder 24
    pub wav_bits: u8,
    /// FLAC: Stufe 0…8
    pub flac_level: u8,
    /// WavPack: 0 schnell, 1 normal, 2 hoch, 3 sehr hoch (F5)
    pub wavpack_level: u8,
    /// Monkey's Audio: Stufe 1…5 (F5)
    pub ape_level: u8,
    /// Bit-Tiefe für FLAC, WavPack, Monkey's Audio: 0 = wie die Quelle, 16, 24 (F5)
    pub bits: u8,
    /// TPDF-Dither, wenn die Bit-Tiefe sinkt (F5)
    pub dither: bool,
    /// Formate (Kurznamen), die das externe Programm statt des eingebauten Encoders nehmen
    /// (F5; leer = überall eingebaut, wo vorhanden)
    pub external: Vec<String>,
    /// Ogg Vorbis: Qualität −1…10
    pub vorbis_quality: i8,
    /// MP3: variable (`true`) oder feste Bitrate
    pub mp3_vbr: bool,
    /// MP3 CBR: kbit/s (128…320)
    pub mp3_bitrate: u16,
    /// MP3 VBR: V0…V9
    pub mp3_quality: u8,
    /// Opus: kbit/s
    pub opus_kbps: u16,
    /// Zielrate in Hz (0 = wie die Quelle; sonst 44100, 48000, 88200 oder 96000)
    pub sample_rate: u32,
    /// Gleichzeitige Aufträge (0 = Anzahl der Prozessoren)
    pub jobs: u32,
    /// Zielordner (leer = Unterordner „konvertiert“ neben der ersten Quelle)
    pub folder: String,
    /// Vorlage für Ordner und Namen
    pub template: String,
}

impl Default for ConvertSettings {
    fn default() -> Self {
        Self {
            format: "flac".into(),
            wav_bits: 16,
            flac_level: 5,
            wavpack_level: 1,
            ape_level: 2,
            bits: 0,
            dither: true,
            external: Vec::new(),
            vorbis_quality: 6,
            mp3_vbr: true,
            mp3_bitrate: 320,
            mp3_quality: 2,
            opus_kbps: 128,
            sample_rate: 0,
            jobs: 0,
            folder: String::new(),
            template: "%Artist%/%Album%/%TrackNumber% - %Title%".into(),
        }
    }
}

impl ConvertSettings {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Werte in ihre Grenzen bringen.
    pub fn clamp(&mut self) {
        if !CONVERT_FORMATS.contains(&self.format.as_str()) {
            self.format = "flac".into();
        }
        self.wav_bits = if self.wav_bits > 16 { 24 } else { 16 };
        self.flac_level = self.flac_level.min(8);
        self.wavpack_level = self.wavpack_level.min(3);
        self.ape_level = self.ape_level.clamp(1, 5);
        self.bits = match self.bits {
            0 => 0,
            1..=16 => 16,
            _ => 24,
        };
        self.external
            .retain(|f| CONVERT_FORMATS.contains(&f.as_str()));
        self.external.sort();
        self.external.dedup();
        self.vorbis_quality = self.vorbis_quality.clamp(-1, 10);
        self.mp3_bitrate = self.mp3_bitrate.clamp(128, 320);
        self.mp3_quality = self.mp3_quality.min(9);
        self.opus_kbps = self.opus_kbps.clamp(6, 512);
        if !CONVERT_RATES.contains(&self.sample_rate) {
            self.sample_rate = 0;
        }
        self.jobs = self.jobs.min(64);
        if self.template.trim().is_empty() {
            self.template = Self::default().template;
        }
    }
}

/// Einstellungen des Weckers (X3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AlarmSettings {
    pub enabled: bool,
    pub hour: u8,
    pub minute: u8,
    /// Wochentage (1 = Montag … 7 = Sonntag); alle sieben = täglich
    pub days: Vec<u8>,
    pub source: AlarmSource,
    /// Name der Playlist (leer = die aktive)
    pub playlist: String,
    /// Datei
    pub file: String,
    /// Lautstärke steigt über so viele Sekunden an (0 = sofort)
    pub ramp_s: u32,
}

impl Default for AlarmSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            hour: 7,
            minute: 0,
            days: (1..=7).collect(),
            source: AlarmSource::Playlist,
            playlist: String::new(),
            file: String::new(),
            ramp_s: 30,
        }
    }
}

impl AlarmSettings {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Werte in ihre Grenzen bringen (Tage sortiert, ohne Doppelte).
    pub fn clamp(&mut self) {
        self.hour = self.hour.min(23);
        self.minute = self.minute.min(59);
        self.days.retain(|d| (1..=7).contains(d));
        self.days.sort_unstable();
        self.days.dedup();
        self.ramp_s = self.ramp_s.min(600);
    }
}

fn is_true(v: &bool) -> bool {
    *v
}

fn is_zero_u16(v: &u16) -> bool {
    *v == 0
}

/// D2: Skalierung auf 0 (automatisch) bzw. 100 … 300 % in 5-%-Schritten bringen.
pub fn clamp_ui_scale(v: u16) -> u16 {
    if v == 0 {
        return 0;
    }
    let v = (u32::from(v) + 2) / 5 * 5;
    v.clamp(100, 300) as u16
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION,
            language: None,
            output_device: None,
            volume_step: DEFAULT_VOLUME_STEP,
            always_on_top: false,
            show_tooltips: true,
            shortcuts: BTreeMap::new(),
            library_folders: Vec::new(),
            library_write_ratings: false,
            appimage_desktop_integration: true,
            output_device_all: false,
            ui_scale: 0,
            sleep: SleepSettings::default(),
            alarm: AlarmSettings::default(),
            convert: ConvertSettings::default(),
            radio_buffer_secs: DEFAULT_RADIO_BUFFER_SECS,
            radio_max_kbps: 0,
            recent_urls: Vec::new(),
            record: RecordSettings::default(),
            radio_browser: RadioBrowserSettings::default(),
            scrobble: ScrobbleSettings::default(),
            podcasts: PodcastSettings::default(),
            formats: FormatSettings::default(),
        }
    }
}

impl Settings {
    /// Als JSON (eingerückt).
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    /// Aus JSON; ein ungültiger Lautstärkeschritt fällt auf die Vorgabe zurück.
    pub fn from_json(text: &str) -> Result<Self, Error> {
        let mut s: Settings =
            serde_json::from_str(text).map_err(|e| Error::Format(e.to_string()))?;
        if !(1..=50).contains(&s.volume_step) {
            s.volume_step = DEFAULT_VOLUME_STEP;
        }
        s.ui_scale = clamp_ui_scale(s.ui_scale);
        s.sleep.clamp();
        s.alarm.clamp();
        s.convert.clamp();
        s.record.clamp();
        s.radio_browser.clamp();
        s.podcasts.clamp();
        s.formats.clamp();
        if !(1..=60).contains(&s.radio_buffer_secs) {
            s.radio_buffer_secs = DEFAULT_RADIO_BUFFER_SECS;
        }
        s.recent_urls.retain(|u| !u.trim().is_empty());
        s.recent_urls.truncate(RECENT_URLS);
        Ok(s)
    }

    /// Schreibt die Datei atomar (Ordner anlegen, erst in eine Zwischendatei, `fsync`).
    pub fn save(&self, path: &Path) -> Result<(), Error> {
        crate::state::write_atomic(path, self.to_json().as_bytes())
    }

    /// Liest die Datei; ohne Datei die Vorgaben.
    pub fn load(path: &Path) -> Result<Self, Error> {
        match std::fs::read_to_string(path) {
            Ok(text) => Self::from_json(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(Error::Io(e)),
        }
    }
}

/// Ort der Einstellungen zur Sitzungsdatei `session` (gleicher Ordner).
pub fn path_for(session: &Path) -> PathBuf {
    session
        .parent()
        .map_or_else(|| PathBuf::from(SETTINGS_FILE), |d| d.join(SETTINGS_FILE))
}

/// Standardort: neben der Standard-Sitzungsdatei.
pub fn default_path() -> Option<PathBuf> {
    crate::state::default_path().map(|p| path_for(&p))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_round_trip() {
        let d = Settings::default();
        assert_eq!(d.volume_step, 2);
        // Vorgaben bleiben knapp
        let json = d.to_json();
        assert!(!json.contains("language") && !json.contains("shortcuts"));
        assert!(!json.contains("library"));
        let mut s = d.clone();
        s.language = Some("en".into());
        s.output_device = Some("hw:1".into());
        s.volume_step = 5;
        s.always_on_top = true;
        s.shortcuts.insert("settings".into(), "Ctrl+Comma".into());
        s.library_folders = vec!["/home/u/Musik".into()];
        s.library_write_ratings = true;
        assert_eq!(Settings::from_json(&s.to_json()).unwrap(), s);
        assert!(!json.contains("sleep") && !json.contains("alarm"));
        assert!(!json.contains("formats"));
    }

    /// D2: Skalierung – Vorgabe automatisch (nicht gespeichert), Werte in 5-%-Schritten.
    #[test]
    fn ui_scale_setting() {
        assert!(!Settings::default().to_json().contains("ui_scale"));
        let s = Settings::from_json(r#"{"ui_scale": 130}"#).unwrap();
        assert_eq!(s.ui_scale, 130);
        assert_eq!(Settings::from_json(&s.to_json()).unwrap().ui_scale, 130);
        for (v, want) in [(0, 0), (50, 100), (132, 130), (133, 135), (999, 300)] {
            assert_eq!(clamp_ui_scale(v), want, "{v}");
        }
    }

    /// F4: Format-Einstellungen; unbekannte DSD-Rate fällt auf 88,2 kHz zurück.
    #[test]
    fn format_settings() {
        let s = Settings::from_json(
            r#"{"formats": {"dsd_pcm_rate": 176400, "soundfont": "/sf/gm.sf2"}}"#,
        )
        .unwrap();
        assert_eq!(s.formats.dsd_pcm_rate, 176_400);
        assert_eq!(s.formats.soundfont, "/sf/gm.sf2");
        assert_eq!(Settings::from_json(&s.to_json()).unwrap(), s);
        let s = Settings::from_json(r#"{"formats": {"dsd_pcm_rate": 5}}"#).unwrap();
        assert_eq!(s.formats, FormatSettings::default());
    }

    /// X3: Schlaftimer und Wecker; Werte außerhalb der Grenzen werden angepasst.
    #[test]
    fn sleep_and_alarm() {
        let s = Settings {
            sleep: SleepSettings {
                when: SleepWhen::At,
                minutes: 15,
                hour: 22,
                minute: 45,
                action: SleepAction::Suspend,
                fade_s: 30,
            },
            alarm: AlarmSettings {
                enabled: true,
                hour: 6,
                minute: 30,
                days: vec![1, 2, 3, 4, 5],
                source: AlarmSource::File,
                playlist: String::new(),
                file: "/m/wecker.ogg".into(),
                ramp_s: 60,
            },
            ..Settings::default()
        };
        let json = s.to_json();
        assert!(json.contains(r#""when": "at""#), "{json}");
        assert!(json.contains(r#""action": "suspend""#), "{json}");
        assert!(json.contains(r#""source": "file""#), "{json}");
        assert_eq!(Settings::from_json(&json).unwrap(), s);
        let t = Settings::from_json(
            r#"{"sleep": {"minutes": 0, "hour": 30, "fade_s": 2},
                "alarm": {"enabled": true, "days": [9, 3, 1, 3], "minute": 75}}"#,
        )
        .unwrap();
        assert_eq!(t.sleep.minutes, 1);
        assert_eq!(t.sleep.hour, 23);
        assert_eq!(t.sleep.fade_s, 5);
        assert_eq!(t.sleep.when, SleepWhen::After);
        assert_eq!(t.alarm.days, [1, 3]);
        assert_eq!(t.alarm.minute, 59);
        assert_eq!(t.alarm.ramp_s, 30);
    }

    #[test]
    fn tolerant_reading() {
        let s = Settings::from_json(r#"{"volume_step": 0, "future": 1}"#).unwrap();
        assert_eq!(s.volume_step, DEFAULT_VOLUME_STEP);
        assert_eq!(Settings::from_json("{}").unwrap(), Settings::default());
        assert!(Settings::from_json("[").is_err());
    }

    #[test]
    fn file_next_to_session() {
        assert_eq!(
            path_for(Path::new("/x/jamplayer/session.json")),
            PathBuf::from("/x/jamplayer/settings.json")
        );
        let dir = std::env::temp_dir().join(format!("jam-settings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let p = dir.join("a/settings.json");
        assert_eq!(Settings::load(&p).unwrap(), Settings::default());
        let s = Settings {
            language: Some("de".into()),
            ..Settings::default()
        };
        s.save(&p).unwrap();
        assert_eq!(Settings::load(&p).unwrap(), s);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// X4: Konverter; Vorgaben werden nicht geschrieben, Grenzen gelten beim Lesen.
    #[test]
    fn record_settings() {
        assert!(!Settings::default().to_json().contains("record"));
        let t = Settings::from_json(
            r#"{"record": {"format": "ape", "template": " ", "split": false, "folder": "/x"}}"#,
        )
        .unwrap();
        assert_eq!(
            t.record,
            RecordSettings {
                folder: "/x".into(),
                split: false,
                ..RecordSettings::default()
            }
        );
        assert_eq!(Settings::from_json(&t.to_json()).unwrap(), t);
    }

    /// Y5: Podcasts – alle 6 h, nichts automatisch; Werte begrenzt.
    #[test]
    fn podcast_settings() {
        let d = Settings::default();
        assert_eq!(d.podcasts.refresh_hours, 6);
        assert!(!d.podcasts.auto_download);
        assert_eq!(d.podcasts.delete_after_days, 0);
        assert!(!d.to_json().contains("podcasts"));
        let s = Settings::from_json(
            r#"{"podcasts":{"refresh_hours":9999,"auto_download":true,"delete_after_days":7}}"#,
        )
        .unwrap();
        assert_eq!(s.podcasts.refresh_hours, 24 * 7);
        assert!(s.podcasts.auto_download);
        assert_eq!(Settings::from_json(&s.to_json()).unwrap(), s);
    }

    /// Y4: Scrobbling ist aus; Ausschlüsse nach Ordner.
    #[test]
    fn scrobble_settings() {
        let d = Settings::default();
        assert!(!d.scrobble.listenbrainz && !d.scrobble.lastfm && !d.scrobble.librefm);
        assert!(!d.scrobble.radio);
        assert!(!d.to_json().contains("scrobble"));
        let mut s = Settings::default();
        s.scrobble.lastfm = true;
        assert!(s.scrobble.toggle_exclude("/musik/hörbuch/"));
        assert!(s.scrobble.excluded(Path::new("/musik/hörbuch/a.mp3")));
        assert!(!s.scrobble.excluded(Path::new("/musik/hörbuch2/a.mp3")));
        assert_eq!(Settings::from_json(&s.to_json()).unwrap(), s);
        assert!(!s.scrobble.toggle_exclude("/musik/hörbuch"));
        assert!(!s.scrobble.excluded(Path::new("/musik/hörbuch/a.mp3")));
    }

    /// Y3b: Favoriten speichern und laden; Klickzählung an als Vorgabe.
    #[test]
    fn radio_browser_settings() {
        let d = Settings::default();
        assert!(d.radio_browser.report_clicks);
        assert!(!d.to_json().contains("radio_browser"));
        let mut s = Settings::default();
        let fav = |u: &str| RadioFavorite {
            uuid: u.into(),
            name: format!("Sender {u}"),
            url: format!("http://127.0.0.1/{u}"),
            ..RadioFavorite::default()
        };
        assert!(s.radio_browser.toggle_favorite(fav("a")));
        assert!(s.radio_browser.toggle_favorite(fav("b")));
        assert!(!s.radio_browser.toggle_favorite(fav("a")));
        assert!(s.radio_browser.toggle_favorite(fav("a")));
        s.radio_browser.report_clicks = false;
        let t = Settings::from_json(&s.to_json()).unwrap();
        assert_eq!(t, s);
        let uuids: Vec<&str> = t
            .radio_browser
            .favorites
            .iter()
            .map(|f| f.uuid.as_str())
            .collect();
        assert_eq!(uuids, ["b", "a"]);
        // ohne Adresse bzw. doppelt: entfernt
        let u = Settings::from_json(
            r#"{"radio_browser": {"favorites": [{"uuid": "x", "name": "X"},
                {"uuid": "y", "url": "http://h/y"}, {"uuid": "y", "url": "http://h/z"}]}}"#,
        )
        .unwrap();
        assert!(u.radio_browser.report_clicks);
        assert_eq!(u.radio_browser.favorites.len(), 1);
        assert_eq!(u.radio_browser.favorites[0].url, "http://h/y");
    }

    #[test]
    fn convert_settings() {
        assert!(!Settings::default().to_json().contains("convert"));
        let t = Settings::from_json(
            r#"{"convert": {"format": "aac", "flac_level": 12, "vorbis_quality": -5,
                "mp3_bitrate": 64, "sample_rate": 22050, "template": " ", "folder": "/z",
                "wavpack_level": 7, "ape_level": 0, "bits": 20,
                "external": ["mp3", "flac", "aac", "flac"]}}"#,
        )
        .unwrap();
        let c = &t.convert;
        assert_eq!(c.format, "flac");
        assert_eq!(
            (c.flac_level, c.vorbis_quality, c.mp3_bitrate),
            (8, -1, 128)
        );
        assert_eq!(c.sample_rate, 0);
        assert_eq!((c.wavpack_level, c.ape_level, c.bits), (3, 1, 24));
        assert_eq!(c.external, ["flac", "mp3"]);
        assert!(c.dither);
        assert_eq!(c.template, ConvertSettings::default().template);
        assert_eq!(c.folder, "/z");
        assert!(t.to_json().contains(r#""folder": "/z""#));
    }
}
