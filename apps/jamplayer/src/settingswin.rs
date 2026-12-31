//! Dialog „Einstellungen“ (V5, JamPlayer-Festlegung, Rückfrage 213): eigenes Fenster im Stil
//! der Dateiinfo (Farben und Schrift der Skin-Gruppe `menu` mit Kontrastregel, sonst die
//! Vorgabe), links die Seiten als Liste, rechts die Einstellungen der Seite, unten Meldung und
//! „Schließen“.
//!
//! Seiten:
//! - **Wiedergabe:** Ausgabegerät (wirkt beim nächsten Start), ReplayGain, Überblendung, Pause
//!   zwischen Titeln, Lautstärkeschritt.
//! - **Oberfläche:** Skin (sofort angewandt), Sprache, Skalierung (D2, `ui-scaling.md` §2;
//!   „Eigener Wert“ in einer zweiten Zeile), Schnellinfo, Immer im Vordergrund, Schließen in
//!   den Infobereich.
//! - **Tastenkürzel:** lokale Kürzel; Klick auf die Taste, dann die neue Taste drücken
//!   (Escape bricht ab, Rücktaste entfernt die Taste); Konflikte stehen in der Fußleiste.
//!   Globale Kürzel legt der Desktop fest; der Knopf fragt beim Portal erneut an.
//! - **Bibliothek (W1):** Musikordner (hinzufügen über die Dateiauswahl, entfernen), Einlesen
//!   starten bzw. abbrechen mit Fortschritt, Bewertungen in die Tags schreiben (Vorgabe aus).
//! - **Aufnahme (Y3):** Zielordner (Klick: Ordnerauswahl), Dateinamen (Vorlagen zur Wahl,
//!   eigene in `settings.json`), Format (Original oder ein Format des Konverters), nach Titeln
//!   aufteilen, ersten (unvollständigen) Titel verwerfen.
//! - **Über:** Version, Lizenz, Hinweis zur Cleanroom-Umsetzung.
//!
//! Auswahllisten werden mit den Pfeilknöpfen ‹ › (oder Klick in das Feld: nächster Wert)
//! durchgeschaltet; jede Änderung gilt sofort ([`Change`]). Ausgabegerät, Skin und Sprache
//! sind Aufklapplisten (R6, W5): Klick öffnet die Liste aller Werte unter (bzw. über) dem Feld,
//! Klick auf einen Wert wählt ihn, Klick daneben oder Escape schließt; das Mausrad blättert in
//! der Liste bzw. schaltet über dem geschlossenen Feld weiter.
//!
//! Seite **Podcasts** (R5, R7): Zielordner der Folgen (Klick: Ordnerauswahl, Vorgabe
//! `<Musikordner>/Podcasts`) und Reihenfolge der Playlist „Podcasts“.

use std::path::PathBuf;

use jam_core::{PlaybackSettings, ReplayGainMode};
use jam_net::scrobble::ServiceId;
use jam_render::window::{Key, KeyModifiers, PointerButton, PointerEvent};
use jam_render::{Pargb, Rect, Surface};
use jam_session::settings::{
    FormatSettings, PodcastSettings, PodcastSort, RecordSettings, ScrobbleSettings, DSD_PCM_RATES,
    PODCAST_DELETE_DAYS, PODCAST_REFRESH_HOURS,
};
use jam_skin_engine::menu::MenuLook;
use jam_skin_engine::text::{self, HAlign, TextStyle, VAlign};

use crate::i18n::{tr, trf, Lang};
use crate::infowin::{blit_fit, field_box, outline, palette, Palette};
use crate::keys::{action_label, Bindings, Combo, Conflict, ACTIONS};
use jam_ui::{state_box, ui_button, CtrlState, Interact};

/// Schlüssel des Fensters (weitere Fenster).
pub const SETTINGS_KEY: u64 = 9;
/// Größe des Fensters (passt auf 640 × 480).
pub const SETTINGS_SIZE: (u32, u32) = (580, 450);
/// Abstand zum Hauptfenster beim ersten Öffnen.
pub const SETTINGS_OFFSET: (i32, i32) = (60, 30);

/// W-1: Kennlinien des Lautstärkereglers zur Wahl (logarithmisch ist die Vorgabe).
pub const CURVES: [jam_dsp::VolumeCurve; 3] = [
    jam_dsp::VolumeCurve::Logarithmic,
    jam_dsp::VolumeCurve::Linear,
    jam_dsp::VolumeCurve::Loudness,
];

/// Stelle der Kennlinie `c` in [`CURVES`].
fn curve_index(c: jam_dsp::VolumeCurve) -> usize {
    CURVES.iter().position(|x| *x == c).unwrap_or(0)
}

/// Überblendungen zur Wahl (ms).
pub const CROSSFADES: [u32; 6] = [0, 500, 1000, 2000, 3000, 5000];
/// Pausen zwischen Titeln zur Wahl (ms).
pub const GAPS: [u32; 5] = [0, 500, 1000, 2000, 3000];

// Maße (Pixel)
const HEAD_H: i32 = 40;
const TOP: i32 = 50;
const PAGE_X: i32 = 8;
const PAGE_W: i32 = 140;
const PAGE_H: i32 = 26;
const BODY_X: i32 = 162;
const CTRL_X: i32 = 350;
const ROW_H: i32 = 30;
const FIELD_H: i32 = 22;
const ARROW_W: i32 = 22;
const KEY_ROW: i32 = 18;
/// Zeilenhöhe der Tastenkürzel (Liste mit Bildlauf, Y6)
const SHORTCUT_ROW: i32 = 18;
/// Breite der Bildlaufleiste der Kürzelliste
const SCROLL_W: i32 = 10;
/// Höhe einer Zeile des Hinweises unter den Knöpfen
const HINT_LINE: i32 = 14;
const FOOT_H: i32 = 38;
const FOOT_BTN: (i32, i32) = (96, 24);
/// Sichtbare Zeilen der Ordnerliste (Bibliothek)
const LIB_ROWS: usize = 7;
/// Zeilenhöhe der Aufklappliste (R6)
const DD_ROW: i32 = 20;

/// Reihenfolgen der Playlist „Podcasts“ zur Wahl (R5).
const PODCAST_SORTS: [PodcastSort; 3] = [
    PodcastSort::NewestFirst,
    PodcastSort::OldestFirst,
    PodcastSort::Feed,
];

/// Seite des Dialogs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Playback,
    Interface,
    Shortcuts,
    Library,
    Record,
    Scrobble,
    Podcasts,
    About,
}

impl Page {
    pub const ALL: [Page; 8] = [
        Page::Playback,
        Page::Interface,
        Page::Shortcuts,
        Page::Library,
        Page::Record,
        Page::Scrobble,
        Page::Podcasts,
        Page::About,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Page::Playback => tr("set.page.playback"),
            Page::Interface => tr("set.page.interface"),
            Page::Shortcuts => tr("set.page.shortcuts"),
            Page::Library => tr("set.page.library"),
            Page::Record => tr("set.page.record"),
            Page::Scrobble => tr("set.page.scrobble"),
            Page::Podcasts => tr("set.page.podcasts"),
            Page::About => tr("set.page.about"),
        }
    }
}

/// Einstellbare Zeile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowId {
    Device,
    /// „Alle ALSA-Geräte anzeigen“ (S13)
    DeviceAll,
    ReplayGain,
    Crossfade,
    Gap,
    VolumeStep,
    /// W-1 (0.14.2): Kennlinie des Lautstärkereglers
    VolumeCurve,
    /// Formate (F4): Zielrate DSD → PCM, SoundFont für MIDI
    DsdRate,
    /// „DSD +6 dB“ (F6c)
    DsdBoost,
    DsdDop,
    SoundFont,
    Skin,
    Language,
    /// Skalierung (D2): Automatisch, feste Stufen, „Eigener Wert“
    Scale,
    /// Eigener Wert der Skalierung (100 … 300 % in 5-%-Schritten)
    ScaleCustom,
    QuickInfo,
    OnTop,
    CloseToTray,
    /// Kurzinfos an Knöpfen (F6c)
    Tooltips,
    /// Aufnahme (Y3)
    RecFolder,
    RecTemplate,
    RecFormat,
    RecSplit,
    RecDiscard,
    /// Scrobbling (Y4)
    ScLb,
    ScLbToken,
    ScLastfm,
    ScLastfmKeys,
    ScLastfmLogin,
    ScLibrefm,
    ScLibrefmLogin,
    ScRadio,
    ScQueue,
    ScExclude,
    /// Podcasts (Y5)
    PcFolder,
    PcSort,
    PcRefresh,
    PcAuto,
    PcDelete,
}

/// Bedienung auf der Seite „Scrobbling“, die das Hauptfenster ausführt (Y4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrobbleAction {
    /// ListenBrainz-Token eingeben
    LbToken,
    /// Last.fm: API-Schlüssel und Secret eingeben
    LastfmKeys,
    /// Anmelden, Anmeldung abschließen bzw. abmelden
    Login(ServiceId),
    /// Warteschlange jetzt senden
    Flush,
    /// Ordner aus- bzw. wieder einschließen (Ordnerauswahl)
    Exclude,
}

/// Werte der Seite „Scrobbling“ (Y4): Einstellungen und vom Hauptfenster gebildete
/// Beschriftungen (Zustand der Dienste).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ScrobbleModel {
    pub settings: ScrobbleSettings,
    pub lb: String,
    pub lastfm_keys: String,
    pub lastfm: String,
    pub librefm: String,
    pub queue: String,
    pub exclude: String,
}

/// Vorlagen der Aufnahme zur Wahl (Y3); Beschriftung aus der Sprachdatei.
pub const RECORD_TEMPLATES: [(&str, &str); 4] = [
    (
        "%Station%/%Artist% - %Title%",
        "set.rec.tpl.station_artist_title",
    ),
    ("%Station%/%Title%", "set.rec.tpl.station_title"),
    ("%Station% - %Artist% - %Title%", "set.rec.tpl.flat"),
    ("%Artist% - %Title%", "set.rec.tpl.artist_title"),
];

/// Formate der Aufnahme zur Wahl (Y3): Kennung wie in `settings.json`.
pub const RECORD_FORMATS: [&str; 6] = ["original", "wav", "flac", "vorbis", "mp3", "opus"];

fn record_format_label(id: &str) -> String {
    match id {
        "original" => tr("set.rec.original").to_owned(),
        "wav" => "WAV".into(),
        "flac" => "FLAC".into(),
        "vorbis" => "Ogg Vorbis".into(),
        "mp3" => "MP3".into(),
        "opus" => "Opus".into(),
        o => o.to_owned(),
    }
}

/// Knöpfe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonId {
    Close,
    ResetKeys,
    RebindGlobal,
    /// Bibliothek: Ordner hinzufügen, entfernen, einlesen bzw. abbrechen (W1)
    LibAdd,
    LibRemove,
    LibScan,
}

/// Getroffene Stelle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Page(Page),
    /// Auswahl: vorheriger bzw. nächster Wert
    Prev(RowId),
    Next(RowId),
    Toggle(RowId),
    /// Taste des Kürzels Nr. k (in [`ACTIONS`])
    Key(usize),
    Button(ButtonId),
    /// Aufklappliste öffnen bzw. schließen (R6)
    Dropdown(RowId),
    /// Musikordner Nr. k (Auswahl)
    LibFolder(usize),
    /// „Bewertungen in Dateien schreiben“
    LibWriteRatings,
}

/// Eine Änderung, die sofort gilt.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    /// Ausgabegerät (`None` = Standard), ab dem nächsten Start
    Device(Option<String>),
    /// Alle ALSA-Geräte zeigen (S13)
    DeviceAll(bool),
    Playback(PlaybackSettings),
    VolumeStep(u32),
    /// W-1: Kennlinie des Lautstärkereglers (sofort, in der Sitzung gespeichert)
    VolumeCurve(jam_dsp::VolumeCurve),
    Skin(PathBuf),
    Language(Lang),
    /// Skalierung in Prozent (0 = automatisch, D2)
    Scale(u16),
    QuickInfo(bool),
    OnTop(bool),
    /// Kurzinfos an Knöpfen (F6c)
    Tooltips(bool),
    CloseToTray(bool),
    Shortcuts(Bindings),
    RebindGlobal,
    /// Bibliothek (W1): Dateiauswahl für einen Musikordner öffnen
    LibraryAdd,
    /// Musikordner Nr. k entfernen
    LibraryRemove(usize),
    LibraryRescan,
    LibraryCancel,
    LibraryWriteRatings(bool),
    /// Aufnahme (Y3): Einstellungen geändert
    Record(RecordSettings),
    /// Aufnahme: Ordnerauswahl für den Zielordner öffnen
    RecordFolder,
    /// Scrobbling (Y4): Einstellungen geändert
    Scrobble(ScrobbleSettings),
    /// Scrobbling: Bedienung (Eingabe, Anmeldung, Senden, Ausschluss)
    ScrobbleAction(ScrobbleAction),
    /// Podcasts (Y5)
    Podcasts(PodcastSettings),
    /// Podcasts (R7): Ordnerauswahl für den Zielordner der Folgen öffnen
    PodcastFolder,
    /// Formate (F4): Einstellungen geändert (ab dem nächsten geöffneten Titel)
    Formats(FormatSettings),
    /// Formate: Dateiauswahl für die SoundFont öffnen
    SoundFont,
}

/// Ergebnis einer Bedienung.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    None,
    Redraw,
    /// Fenster am Kopf verschieben
    Drag,
    Close,
    Apply(Change),
}

/// Angezeigte Werte (vom Hauptfenster gefüllt, bei Änderungen nachgeführt).
#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    /// Geräte: Kennung (`None` = Standardgerät) und Name
    pub devices: Vec<(Option<String>, String)>,
    pub device: Option<String>,
    /// Alle ALSA-Geräte statt der kurzen Liste (S13)
    pub device_all: bool,
    /// Übergänge und ReplayGain; `None` ohne Sitzung (ausgegraut)
    pub playback: Option<PlaybackSettings>,
    pub volume_step: u32,
    /// W-1: Kennlinie des Lautstärkereglers (`None` ohne Sitzung)
    pub volume_curve: Option<jam_dsp::VolumeCurve>,
    pub skins: Vec<PathBuf>,
    pub skin: Option<PathBuf>,
    pub lang: Lang,
    /// Skalierung in Prozent (0 = automatisch, D2)
    pub scale: u16,
    /// Schnellinfo an; `None`, wenn der Skin keine hat
    pub quick_info: Option<bool>,
    pub on_top: bool,
    pub close_to_tray: bool,
    /// Kurzinfos an Knöpfen (F6c)
    pub tooltips: bool,
    pub bindings: Bindings,
    /// Bibliothek; `None` = nicht verfügbar (ohne Sitzungsdatei)
    pub library: Option<LibraryModel>,
    /// Aufnahme (Y3) und der Zielordner, der tatsächlich gilt
    pub record: RecordSettings,
    pub record_folder: String,
    /// Scrobbling (Y4)
    pub scrobble: ScrobbleModel,
    /// Podcasts (Y5)
    pub podcasts: PodcastSettings,
    /// R7: Zielordner der Folgen (angezeigt; leer eingestellt = Vorgabe)
    pub podcast_folder: String,
    /// Formate (F4)
    pub formats: FormatSettings,
    /// ohne gewählte SoundFont: automatisch gefundene (F6c)
    pub auto_soundfont: Option<String>,
}

/// Werte der Seite „Bibliothek“ (W1).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LibraryModel {
    pub folders: Vec<PathBuf>,
    /// ausgewählter Ordner
    pub selected: Option<usize>,
    pub write_ratings: bool,
    pub progress: jam_library::Progress,
    /// Titel in der Bibliothek
    pub count: usize,
}

impl LibraryModel {
    /// Zustand als Text für die Seite.
    pub fn status(&self) -> String {
        let p = &self.progress;
        let n = jam_tags::fileinfo::thousands(self.count as u64);
        // H5e: Übernahme der library.json in die Datenbank (Hintergrund)
        if p.importing && !p.running {
            return tr("set.lib.importing").to_owned();
        }
        if p.running && p.searching {
            return tr("set.lib.searching").to_owned();
        }
        if p.running {
            return trf(
                "set.lib.reading",
                &[
                    ("done", &p.done.to_string()),
                    ("total", &p.total.to_string()),
                ],
            );
        }
        let mut s = if p.cancelled {
            trf("set.lib.cancelled", &[("n", &n)])
        } else {
            trf("set.lib.count", &[("n", &n)])
        };
        if p.errors > 0 {
            s.push(' ');
            s.push_str(&trf("set.lib.errors", &[("n", &p.errors.to_string())]));
        }
        s
    }
}

impl Model {
    /// D2: eigener Faktor für die zweite Zeile (bei einer festen Stufe der Startwert).
    fn scale_custom(&self) -> u16 {
        if SCALE_PRESETS.contains(&self.scale) {
            SCALE_CUSTOM_START
        } else {
            self.scale
        }
    }
}

impl Default for Model {
    fn default() -> Self {
        Self {
            devices: Vec::new(),
            device: None,
            device_all: false,
            playback: None,
            volume_step: jam_session::settings::DEFAULT_VOLUME_STEP,
            volume_curve: None,
            skins: Vec::new(),
            skin: None,
            lang: Lang::De,
            scale: 0,
            quick_info: None,
            on_top: false,
            close_to_tray: false,
            tooltips: true,
            bindings: Bindings::default(),
            library: None,
            record: RecordSettings::default(),
            record_folder: String::new(),
            scrobble: ScrobbleModel::default(),
            podcasts: PodcastSettings::default(),
            podcast_folder: String::new(),
            formats: FormatSettings::default(),
            auto_soundfont: None,
        }
    }
}

/// D2: feste Stufen der Skalierung (0 = automatisch); danach folgt „Eigener Wert“.
pub const SCALE_PRESETS: [u16; 6] = [0, 100, 125, 150, 175, 200];
/// D2: Startwert für „Eigener Wert“, wenn noch keiner gewählt ist [Festlegung JamPlayer].
pub const SCALE_CUSTOM_START: u16 = 130;

/// D2: Werte des eigenen Faktors (100 … 300 % in 5-%-Schritten).
fn scale_custom_values() -> Vec<u32> {
    (100..=300).step_by(5).collect()
}

/// Art einer Zeile.
#[derive(Debug, Clone, PartialEq)]
enum Kind {
    Choice {
        options: Vec<String>,
        index: usize,
    },
    /// Aufklappliste (R6): wie `Choice`, Auswahl aus der geöffneten Liste
    Dropdown {
        options: Vec<String>,
        index: usize,
    },
    Toggle(bool),
    /// Feld mit Text; Klick öffnet etwas (Ordnerauswahl)
    Button(String),
}

/// Zeile einer Seite.
#[derive(Debug, Clone, PartialEq)]
struct Row {
    id: RowId,
    label: &'static str,
    kind: Kind,
    enabled: bool,
}

fn ms_label(ms: u32, zero: &'static str) -> String {
    if ms == 0 {
        zero.to_owned()
    } else if ms.is_multiple_of(1000) {
        format!("{} s", ms / 1000)
    } else {
        format!("{ms} ms")
    }
}

/// Rate in kHz mit einer Nachkommastelle („88,2 kHz“; englisch mit Punkt).
fn khz(rate: u32, lang: Lang) -> String {
    let sep = if lang == Lang::En { '.' } else { ',' };
    format!("{}{sep}{} kHz", rate / 1000, rate % 1000 / 100)
}

fn nearest(list: &[u32], v: u32) -> usize {
    list.iter()
        .enumerate()
        .min_by_key(|(_, x)| x.abs_diff(v))
        .map_or(0, |(k, _)| k)
}

fn skin_name(p: &std::path::Path) -> String {
    crate::start::skin_display_name(p)
}

fn same_file(a: &std::path::Path, b: &std::path::Path) -> bool {
    let c = |p: &std::path::Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    c(a) == c(b)
}

/// Direkter Kartenzugang (`hw:`, S13)?
fn is_direct_device(id: &str) -> bool {
    id.strip_prefix("alsa:").unwrap_or(id).starts_with("hw:")
}

impl Model {
    /// Geräteliste mit dem gespeicherten Gerät (auch wenn es gerade fehlt).
    fn device_options(&self) -> Vec<(Option<String>, String)> {
        let mut v = vec![(None, tr("set.device.default").to_owned())];
        v.extend(self.devices.iter().filter(|d| d.0.is_some()).cloned());
        if let Some(d) = &self.device {
            if !v.iter().any(|x| x.0.as_ref() == Some(d)) {
                v.push((Some(d.clone()), trf("set.device.missing", &[("id", d)])));
            }
        }
        v
    }

    /// Zeilen der Seite; Ausgabegerät, Skin und Sprache als Aufklappliste (R6).
    fn rows(&self, page: Page) -> Vec<Row> {
        let mut v = self.rows_plain(page);
        for r in &mut v {
            if matches!(r.id, RowId::Device | RowId::Skin | RowId::Language) {
                if let Kind::Choice { options, index } = &r.kind {
                    r.kind = Kind::Dropdown {
                        options: options.clone(),
                        index: *index,
                    };
                }
            }
        }
        v
    }

    fn rows_plain(&self, page: Page) -> Vec<Row> {
        let pb = self.playback.unwrap_or_default();
        let live = self.playback.is_some();
        match page {
            Page::Playback => {
                let devs = self.device_options();
                let dev_index = devs.iter().position(|d| d.0 == self.device).unwrap_or(0);
                vec![
                    Row {
                        id: RowId::Device,
                        label: tr("set.device"),
                        kind: Kind::Choice {
                            options: devs.into_iter().map(|d| d.1).collect(),
                            index: dev_index,
                        },
                        enabled: true,
                    },
                    Row {
                        id: RowId::ReplayGain,
                        label: tr("set.replaygain"),
                        kind: Kind::Choice {
                            options: vec![
                                tr("set.rg.off").into(),
                                tr("set.rg.track").into(),
                                tr("set.rg.album").into(),
                            ],
                            index: match pb.replay_gain.mode {
                                ReplayGainMode::Off => 0,
                                ReplayGainMode::Track => 1,
                                ReplayGainMode::Album => 2,
                            },
                        },
                        enabled: live,
                    },
                    Row {
                        id: RowId::Crossfade,
                        label: tr("set.crossfade"),
                        kind: Kind::Choice {
                            options: CROSSFADES
                                .iter()
                                .map(|&m| ms_label(m, tr("set.crossfade.off")))
                                .collect(),
                            index: nearest(&CROSSFADES, pb.crossfade_ms),
                        },
                        enabled: live,
                    },
                    Row {
                        id: RowId::Gap,
                        label: tr("set.gap"),
                        kind: Kind::Choice {
                            options: GAPS
                                .iter()
                                .map(|&m| ms_label(m, tr("set.gap.none")))
                                .collect(),
                            index: nearest(&GAPS, pb.gap_ms),
                        },
                        enabled: live,
                    },
                    Row {
                        id: RowId::VolumeStep,
                        label: tr("set.volume_step"),
                        kind: Kind::Choice {
                            options: jam_session::settings::VOLUME_STEPS
                                .iter()
                                .map(|s| format!("{s} %"))
                                .collect(),
                            index: nearest(&jam_session::settings::VOLUME_STEPS, self.volume_step),
                        },
                        enabled: true,
                    },
                    Row {
                        id: RowId::VolumeCurve,
                        label: tr("set.volume_curve"),
                        kind: Kind::Choice {
                            options: vec![
                                tr("set.vc.log").into(),
                                tr("set.vc.linear").into(),
                                tr("set.vc.loudness").into(),
                            ],
                            index: curve_index(self.volume_curve.unwrap_or_default()),
                        },
                        enabled: self.volume_curve.is_some(),
                    },
                    Row {
                        id: RowId::DsdRate,
                        label: tr("set.dsd_rate"),
                        kind: Kind::Choice {
                            options: DSD_PCM_RATES.iter().map(|&r| khz(r, self.lang)).collect(),
                            index: nearest(&DSD_PCM_RATES, self.formats.dsd_pcm_rate),
                        },
                        enabled: true,
                    },
                    Row {
                        id: RowId::DsdBoost,
                        label: tr("set.dsd_boost"),
                        kind: Kind::Toggle(self.formats.dsd_boost),
                        enabled: true,
                    },
                    Row {
                        id: RowId::DsdDop,
                        label: tr("set.dsd_dop"),
                        kind: Kind::Toggle(self.formats.dsd_dop),
                        enabled: true,
                    },
                    Row {
                        id: RowId::SoundFont,
                        label: tr("set.soundfont"),
                        kind: Kind::Button(if !self.formats.soundfont.is_empty() {
                            self.formats.soundfont.clone()
                        } else if let Some(p) = &self.auto_soundfont {
                            trf("set.soundfont.auto", &[("path", p)])
                        } else {
                            tr("set.soundfont.none").to_owned()
                        }),
                        enabled: true,
                    },
                    Row {
                        id: RowId::DeviceAll,
                        label: tr("set.device.all"),
                        kind: Kind::Toggle(self.device_all),
                        enabled: true,
                    },
                ]
            }
            Page::Interface => {
                let (skins, skin_index) = if self.skins.is_empty() {
                    (vec![tr("set.skin.none").to_owned()], 0)
                } else {
                    let names = self.skins.iter().map(|p| skin_name(p)).collect();
                    let k = self
                        .skin
                        .as_deref()
                        .and_then(|s| self.skins.iter().position(|p| same_file(p, s)))
                        .unwrap_or(0);
                    (names, k)
                };
                vec![
                    Row {
                        id: RowId::Skin,
                        label: tr("set.skin"),
                        kind: Kind::Choice {
                            options: skins,
                            index: skin_index,
                        },
                        enabled: self.skins.len() > 1,
                    },
                    Row {
                        id: RowId::Language,
                        label: tr("set.language"),
                        kind: Kind::Choice {
                            options: Lang::ALL.iter().map(|l| l.native_name().into()).collect(),
                            index: Lang::ALL.iter().position(|&l| l == self.lang).unwrap_or(0),
                        },
                        enabled: true,
                    },
                    Row {
                        id: RowId::QuickInfo,
                        label: tr("set.quick_info"),
                        kind: Kind::Toggle(self.quick_info.unwrap_or(false)),
                        enabled: self.quick_info.is_some(),
                    },
                    Row {
                        id: RowId::OnTop,
                        label: tr("set.on_top"),
                        kind: Kind::Toggle(self.on_top),
                        enabled: true,
                    },
                    Row {
                        id: RowId::CloseToTray,
                        label: tr("set.close_to_tray"),
                        kind: Kind::Toggle(self.close_to_tray),
                        enabled: true,
                    },
                    Row {
                        id: RowId::Tooltips,
                        label: tr("set.tooltips"),
                        kind: Kind::Toggle(self.tooltips),
                        enabled: true,
                    },
                    Row {
                        id: RowId::Scale,
                        label: tr("set.scale"),
                        kind: Kind::Choice {
                            options: SCALE_PRESETS
                                .iter()
                                .map(|&p| match p {
                                    0 => tr("set.scale.auto").to_owned(),
                                    p => format!("{p} %"),
                                })
                                .chain(std::iter::once(tr("set.scale.custom").to_owned()))
                                .collect(),
                            index: SCALE_PRESETS
                                .iter()
                                .position(|&p| p == self.scale)
                                .unwrap_or(SCALE_PRESETS.len()),
                        },
                        enabled: true,
                    },
                    Row {
                        id: RowId::ScaleCustom,
                        label: tr("set.scale.custom_value"),
                        kind: Kind::Choice {
                            options: scale_custom_values()
                                .iter()
                                .map(|v| format!("{v} %"))
                                .collect(),
                            index: nearest(&scale_custom_values(), u32::from(self.scale_custom())),
                        },
                        enabled: !SCALE_PRESETS.contains(&self.scale),
                    },
                ]
            }
            Page::Record => {
                let r = &self.record;
                let mut tpls: Vec<String> = RECORD_TEMPLATES
                    .iter()
                    .map(|(_, k)| tr(k).to_owned())
                    .collect();
                let tpl_index = match RECORD_TEMPLATES.iter().position(|(t, _)| *t == r.template) {
                    Some(k) => k,
                    None => {
                        tpls.push(trf("set.rec.tpl.own", &[("template", &r.template)]));
                        tpls.len() - 1
                    }
                };
                vec![
                    Row {
                        id: RowId::RecFolder,
                        label: tr("set.rec.folder"),
                        kind: Kind::Button(self.record_folder.clone()),
                        enabled: true,
                    },
                    Row {
                        id: RowId::RecTemplate,
                        label: tr("set.rec.template"),
                        kind: Kind::Choice {
                            options: tpls,
                            index: tpl_index,
                        },
                        enabled: true,
                    },
                    Row {
                        id: RowId::RecFormat,
                        label: tr("set.rec.format"),
                        kind: Kind::Choice {
                            options: RECORD_FORMATS
                                .iter()
                                .map(|f| record_format_label(f))
                                .collect(),
                            index: RECORD_FORMATS
                                .iter()
                                .position(|f| *f == r.format)
                                .unwrap_or(0),
                        },
                        enabled: true,
                    },
                    Row {
                        id: RowId::RecSplit,
                        label: tr("set.rec.split"),
                        kind: Kind::Toggle(r.split),
                        enabled: true,
                    },
                    Row {
                        id: RowId::RecDiscard,
                        label: tr("set.rec.discard"),
                        kind: Kind::Toggle(r.discard_first),
                        enabled: r.split,
                    },
                ]
            }
            Page::Scrobble => {
                let m = &self.scrobble;
                let s = &m.settings;
                let toggle = |id, label, on| Row {
                    id,
                    label: tr(label),
                    kind: Kind::Toggle(on),
                    enabled: true,
                };
                let button = |id, label, text: &String, enabled| Row {
                    id,
                    label: tr(label),
                    kind: Kind::Button(text.clone()),
                    enabled,
                };
                vec![
                    toggle(RowId::ScLb, "set.sc.listenbrainz", s.listenbrainz),
                    button(RowId::ScLbToken, "set.sc.token", &m.lb, true),
                    toggle(RowId::ScLastfm, "set.sc.lastfm", s.lastfm),
                    button(RowId::ScLastfmKeys, "set.sc.keys", &m.lastfm_keys, true),
                    button(RowId::ScLastfmLogin, "set.sc.account", &m.lastfm, true),
                    toggle(RowId::ScLibrefm, "set.sc.librefm", s.librefm),
                    button(RowId::ScLibrefmLogin, "set.sc.account", &m.librefm, true),
                    toggle(RowId::ScRadio, "set.sc.radio", s.radio),
                    button(RowId::ScQueue, "set.sc.queue", &m.queue, true),
                    button(RowId::ScExclude, "set.sc.exclude", &m.exclude, true),
                ]
            }
            Page::Podcasts => {
                let pc = &self.podcasts;
                vec![
                    // R7: Zielordner (Klick: Ordnerauswahl)
                    Row {
                        id: RowId::PcFolder,
                        label: tr("set.pc.folder"),
                        kind: Kind::Button(self.podcast_folder.clone()),
                        enabled: true,
                    },
                    // R5: Reihenfolge der Playlist „Podcasts“
                    Row {
                        id: RowId::PcSort,
                        label: tr("set.pc.sort"),
                        kind: Kind::Choice {
                            options: vec![
                                tr("set.pc.sort.newest").into(),
                                tr("set.pc.sort.oldest").into(),
                                tr("set.pc.sort.feed").into(),
                            ],
                            index: PODCAST_SORTS
                                .iter()
                                .position(|s| *s == pc.sort)
                                .unwrap_or(0),
                        },
                        enabled: true,
                    },
                    Row {
                        id: RowId::PcRefresh,
                        label: tr("set.pc.refresh"),
                        kind: Kind::Choice {
                            options: PODCAST_REFRESH_HOURS
                                .iter()
                                .map(|&h| match h {
                                    0 => tr("set.pc.refresh.manual").to_owned(),
                                    1 => tr("set.pc.refresh.hour").to_owned(),
                                    h => trf("set.pc.refresh.hours", &[("n", &h.to_string())]),
                                })
                                .collect(),
                            index: nearest(&PODCAST_REFRESH_HOURS, pc.refresh_hours),
                        },
                        enabled: true,
                    },
                    Row {
                        id: RowId::PcAuto,
                        label: tr("set.pc.auto"),
                        kind: Kind::Toggle(pc.auto_download),
                        enabled: true,
                    },
                    Row {
                        id: RowId::PcDelete,
                        label: tr("set.pc.delete"),
                        kind: Kind::Choice {
                            options: PODCAST_DELETE_DAYS
                                .iter()
                                .map(|&d| match d {
                                    0 => tr("set.pc.delete.never").to_owned(),
                                    1 => tr("set.pc.delete.day").to_owned(),
                                    d => trf("set.pc.delete.days", &[("n", &d.to_string())]),
                                })
                                .collect(),
                            index: nearest(&PODCAST_DELETE_DAYS, pc.delete_after_days),
                        },
                        enabled: true,
                    },
                ]
            }
            Page::Shortcuts | Page::Library | Page::About => Vec::new(),
        }
    }

    /// Wert von `id` um `step` weiterschalten (ringsum); `None`, wenn nichts zu ändern ist.
    fn step(&mut self, id: RowId, step: i32) -> Option<Change> {
        let cycle = |len: usize, k: usize| -> usize {
            (k as i64 + i64::from(step)).rem_euclid(len.max(1) as i64) as usize
        };
        let mut pb = self.playback;
        let change = match id {
            RowId::Device => {
                let devs = self.device_options();
                let k = devs.iter().position(|d| d.0 == self.device).unwrap_or(0);
                let d = devs[cycle(devs.len(), k)].0.clone();
                self.device = d.clone();
                Change::Device(d)
            }
            RowId::ReplayGain => {
                let p = pb.as_mut()?;
                let modes = [
                    ReplayGainMode::Off,
                    ReplayGainMode::Track,
                    ReplayGainMode::Album,
                ];
                let k = modes
                    .iter()
                    .position(|m| *m == p.replay_gain.mode)
                    .unwrap_or(0);
                p.replay_gain.mode = modes[cycle(3, k)];
                Change::Playback(*p)
            }
            RowId::Crossfade => {
                let p = pb.as_mut()?;
                p.crossfade_ms =
                    CROSSFADES[cycle(CROSSFADES.len(), nearest(&CROSSFADES, p.crossfade_ms))];
                Change::Playback(*p)
            }
            RowId::Gap => {
                let p = pb.as_mut()?;
                p.gap_ms = GAPS[cycle(GAPS.len(), nearest(&GAPS, p.gap_ms))];
                Change::Playback(*p)
            }
            RowId::VolumeStep => {
                let steps = jam_session::settings::VOLUME_STEPS;
                self.volume_step = steps[cycle(steps.len(), nearest(&steps, self.volume_step))];
                Change::VolumeStep(self.volume_step)
            }
            RowId::VolumeCurve => {
                let c = self.volume_curve?;
                let next = CURVES[cycle(CURVES.len(), curve_index(c))];
                self.volume_curve = Some(next);
                Change::VolumeCurve(next)
            }
            RowId::DsdRate => {
                let k = nearest(&DSD_PCM_RATES, self.formats.dsd_pcm_rate);
                self.formats.dsd_pcm_rate = DSD_PCM_RATES[cycle(DSD_PCM_RATES.len(), k)];
                Change::Formats(self.formats.clone())
            }
            RowId::DsdBoost => {
                self.formats.dsd_boost = !self.formats.dsd_boost;
                Change::Formats(self.formats.clone())
            }
            RowId::DsdDop => {
                self.formats.dsd_dop = !self.formats.dsd_dop;
                Change::Formats(self.formats.clone())
            }
            RowId::SoundFont => Change::SoundFont,
            RowId::Skin => {
                if self.skins.len() < 2 {
                    return None;
                }
                let k = self
                    .skin
                    .as_deref()
                    .and_then(|s| self.skins.iter().position(|p| same_file(p, s)))
                    .unwrap_or(0);
                let p = self.skins[cycle(self.skins.len(), k)].clone();
                self.skin = Some(p.clone());
                Change::Skin(p)
            }
            RowId::Language => {
                let k = Lang::ALL.iter().position(|&l| l == self.lang).unwrap_or(0);
                self.lang = Lang::ALL[cycle(Lang::ALL.len(), k)];
                Change::Language(self.lang)
            }
            RowId::Scale => {
                let n = SCALE_PRESETS.len() + 1;
                let k = SCALE_PRESETS
                    .iter()
                    .position(|&p| p == self.scale)
                    .unwrap_or(SCALE_PRESETS.len());
                let k = cycle(n, k);
                self.scale = match SCALE_PRESETS.get(k) {
                    Some(&p) => p,
                    None => SCALE_CUSTOM_START,
                };
                Change::Scale(self.scale)
            }
            RowId::ScaleCustom => {
                if SCALE_PRESETS.contains(&self.scale) {
                    return None;
                }
                let vals = scale_custom_values();
                self.scale =
                    vals[cycle(vals.len(), nearest(&vals, u32::from(self.scale_custom())))] as u16;
                Change::Scale(self.scale)
            }
            RowId::QuickInfo => {
                let on = !self.quick_info?;
                self.quick_info = Some(on);
                Change::QuickInfo(on)
            }
            RowId::OnTop => {
                self.on_top = !self.on_top;
                Change::OnTop(self.on_top)
            }
            RowId::DeviceAll => {
                self.device_all = !self.device_all;
                Change::DeviceAll(self.device_all)
            }
            RowId::Tooltips => {
                self.tooltips = !self.tooltips;
                Change::Tooltips(self.tooltips)
            }
            RowId::CloseToTray => {
                self.close_to_tray = !self.close_to_tray;
                Change::CloseToTray(self.close_to_tray)
            }
            RowId::RecFolder => Change::RecordFolder,
            RowId::RecTemplate => {
                let n = RECORD_TEMPLATES.len();
                let k = RECORD_TEMPLATES
                    .iter()
                    .position(|(t, _)| *t == self.record.template)
                    // eigene Vorlage: weiter mit der ersten bzw. letzten
                    .unwrap_or(if step > 0 { n - 1 } else { 0 });
                self.record.template = RECORD_TEMPLATES[cycle(n, k)].0.to_owned();
                Change::Record(self.record.clone())
            }
            RowId::RecFormat => {
                let k = RECORD_FORMATS
                    .iter()
                    .position(|f| *f == self.record.format)
                    .unwrap_or(0);
                self.record.format = RECORD_FORMATS[cycle(RECORD_FORMATS.len(), k)].to_owned();
                Change::Record(self.record.clone())
            }
            RowId::RecSplit => {
                self.record.split = !self.record.split;
                Change::Record(self.record.clone())
            }
            RowId::RecDiscard => {
                self.record.discard_first = !self.record.discard_first;
                Change::Record(self.record.clone())
            }
            RowId::ScLb | RowId::ScLastfm | RowId::ScLibrefm | RowId::ScRadio => {
                let s = &mut self.scrobble.settings;
                let v = match id {
                    RowId::ScLb => &mut s.listenbrainz,
                    RowId::ScLastfm => &mut s.lastfm,
                    RowId::ScLibrefm => &mut s.librefm,
                    _ => &mut s.radio,
                };
                *v = !*v;
                Change::Scrobble(s.clone())
            }
            RowId::ScLbToken => Change::ScrobbleAction(ScrobbleAction::LbToken),
            RowId::ScLastfmKeys => Change::ScrobbleAction(ScrobbleAction::LastfmKeys),
            RowId::ScLastfmLogin => {
                Change::ScrobbleAction(ScrobbleAction::Login(ServiceId::LastFm))
            }
            RowId::ScLibrefmLogin => {
                Change::ScrobbleAction(ScrobbleAction::Login(ServiceId::LibreFm))
            }
            RowId::ScQueue => Change::ScrobbleAction(ScrobbleAction::Flush),
            RowId::PcFolder => Change::PodcastFolder,
            RowId::PcSort => {
                let k = PODCAST_SORTS
                    .iter()
                    .position(|s| *s == self.podcasts.sort)
                    .unwrap_or(0);
                self.podcasts.sort = PODCAST_SORTS[cycle(PODCAST_SORTS.len(), k)];
                Change::Podcasts(self.podcasts.clone())
            }
            RowId::PcRefresh => {
                let n = PODCAST_REFRESH_HOURS.len();
                let k = nearest(&PODCAST_REFRESH_HOURS, self.podcasts.refresh_hours);
                self.podcasts.refresh_hours = PODCAST_REFRESH_HOURS[cycle(n, k)];
                Change::Podcasts(self.podcasts.clone())
            }
            RowId::PcAuto => {
                self.podcasts.auto_download = !self.podcasts.auto_download;
                Change::Podcasts(self.podcasts.clone())
            }
            RowId::PcDelete => {
                let n = PODCAST_DELETE_DAYS.len();
                let k = nearest(&PODCAST_DELETE_DAYS, self.podcasts.delete_after_days);
                self.podcasts.delete_after_days = PODCAST_DELETE_DAYS[cycle(n, k)];
                Change::Podcasts(self.podcasts.clone())
            }
            RowId::ScExclude => Change::ScrobbleAction(ScrobbleAction::Exclude),
        };
        self.playback = pb;
        Some(change)
    }
}

/// Geöffneter Dialog.
pub struct SettingsPane {
    pub look: MenuLook,
    pub palette: Palette,
    pub model: Model,
    pub page: Page,
    /// Kürzel, das gerade auf eine Taste wartet (Nr. in [`ACTIONS`])
    pub capture: Option<usize>,
    /// Meldung in der Fußleiste (Text, Fehler)
    pub message: Option<(String, bool)>,
    /// Lage (Bildschirm), soweit bekannt
    pub pos: Option<(i32, i32)>,
    pub generation: u64,
    /// Bildlauf der Kürzelliste: erste sichtbare Zeile (Y6)
    pub keys_scroll: usize,
    /// Ziehen des Schiebers: Mausposition und Bildlauf beim Drücken
    keys_drag: Option<(i32, usize)>,
    /// R6: geöffnete Aufklappliste (Zeile, erste sichtbare Option)
    dropdown: Option<(RowId, usize)>,
    /// BUG-136: Bildlaufleiste der Aufklappliste
    dd_bar: jam_ui::listbar::ListBar,
    /// D0c: Hover/gedrückt der Bedienelemente
    ui: Interact,
}

impl SettingsPane {
    pub fn open(look: MenuLook, model: Model) -> SettingsPane {
        let (palette, look) = palette(&look);
        SettingsPane {
            look,
            palette,
            model,
            page: Page::Playback,
            capture: None,
            message: None,
            pos: None,
            generation: 0,
            keys_scroll: 0,
            keys_drag: None,
            dropdown: None,
            dd_bar: jam_ui::listbar::ListBar::default(),
            ui: Interact::default(),
        }
    }

    /// Geöffnete Aufklappliste: Zeile, Werte, gewählter Wert, Rechteck, sichtbare Zeilen.
    fn dropdown_geometry(
        &self,
        size: (u32, u32),
    ) -> Option<(RowId, Vec<String>, usize, Rect, usize)> {
        let (id, _) = self.dropdown?;
        let rows = self.model.rows(self.page);
        let (k, row) = rows.iter().enumerate().find(|(_, r)| r.id == id)?;
        let Kind::Dropdown { options, index } = &row.kind else {
            return None;
        };
        let r = Self::ctrl_rect(k, size);
        let n = options.len().max(1);
        let below = ((size.1 as i32 - FOOT_H - 4 - r.bottom()) / DD_ROW).max(0) as usize;
        let above = ((r.y - HEAD_H) / DD_ROW).max(0) as usize;
        let (vis, y) = if n <= below || below >= above {
            let v = n.min(below).max(1);
            (v, r.bottom())
        } else {
            let v = n.min(above).max(1);
            (v, r.y - v as i32 * DD_ROW - 2)
        };
        let rect = Rect::new(r.x, y, r.w, vis as i32 * DD_ROW + 2);
        Some((id, options.clone(), *index, rect, vis))
    }

    /// Aufklappliste öffnen bzw. schließen (R6); der gewählte Wert ist sichtbar.
    fn toggle_dropdown(&mut self, id: RowId) -> Action {
        if self.dropdown.is_some_and(|(d, _)| d == id) {
            self.dropdown = None;
            return Action::Redraw;
        }
        self.dropdown = Some((id, 0));
        if let Some((_, options, index, _, vis)) = self.dropdown_geometry(SETTINGS_SIZE) {
            let max = options.len().saturating_sub(vis);
            let first = index.saturating_sub(vis / 2).min(max);
            self.dropdown = Some((id, first));
        }
        Action::Redraw
    }

    /// Maus bei geöffneter Aufklappliste (R6); `None` = keine Liste offen.
    fn dropdown_pointer(&mut self, ev: PointerEvent, size: (u32, u32)) -> Option<Action> {
        let (id, first) = self.dropdown?;
        let Some((_, options, index, rect, vis)) = self.dropdown_geometry(size) else {
            self.dropdown = None;
            return None;
        };
        let max = options.len().saturating_sub(vis);
        // BUG-136: Bildlaufleiste der Liste (Mausrad, Ziehen, Klick in die Bahn)
        let was = self.dd_bar.dragging();
        if let Some(f) = self.dd_bar.pointer(&ev, rect, first, vis, options.len()) {
            if f != first || was != self.dd_bar.dragging() {
                self.dropdown = Some((id, f));
                self.generation += 1;
                return Some(Action::Redraw);
            }
            return Some(Action::None);
        }
        match ev {
            PointerEvent::Pressed(x, y, PointerButton::Left) => {
                self.generation += 1;
                if !rect.contains(x, y) {
                    // Klick daneben schließt (ein Klick auf das eigene Feld ebenso)
                    self.dropdown = None;
                    return Some(Action::Redraw);
                }
                let i = first + ((y - rect.y - 1).max(0) / DD_ROW) as usize;
                self.dropdown = None;
                if i >= options.len() || i == index {
                    return Some(Action::Redraw);
                }
                Some(match self.apply_step(id, i as i32 - index as i32) {
                    Action::None => Action::Redraw,
                    a => a,
                })
            }
            PointerEvent::Wheel(x, y, d) if rect.contains(x, y) => {
                let f = if d > 0.0 {
                    first.saturating_sub(1)
                } else {
                    (first + 1).min(max)
                };
                self.dropdown = Some((id, f));
                self.generation += 1;
                Some(Action::Redraw)
            }
            PointerEvent::Wheel(..) => Some(Action::None),
            _ => None,
        }
    }

    /// Geöffnete Aufklappliste zeichnen (über allem, R6).
    fn render_dropdown(&self, s: &mut Surface, size: (u32, u32)) {
        let Some((_, options, index, rect, vis)) = self.dropdown_geometry(size) else {
            return;
        };
        let first = self.dropdown.map_or(0, |d| d.1);
        let c = &self.palette;
        let all = s.bounds();
        field_box(s, rect, c.field, c.border);
        self.dd_bar.draw(s, c, rect, first, vis, options.len());
        let rw = jam_ui::listbar::rows_width(rect, vis, options.len());
        for (j, text) in options.iter().enumerate().skip(first).take(vis) {
            let y = rect.y + 1 + (j - first) as i32 * DD_ROW;
            let r = Rect::new(rect.x + 1, y, rw - 2, DD_ROW);
            let mut st = self.style(j == index);
            // D0c: Eintrag unter der Maus hervorgehoben, gedrückt zum Akzent
            let hs = self.ui.state(r, true);
            let base = if j == index { c.head } else { c.field };
            let fill = c.state_fill(base, hs);
            if fill != c.field {
                s.fill_rect(r, Pargb::from_argb(fill), &all);
            }
            st.halign = HAlign::Left;
            self.draw_text(s, &st, text, Rect::new(r.x + 6, r.y, r.w - 12, r.h));
        }
        // Bildlaufanzeige, wenn nicht alle Werte passen
        if options.len() > vis {
            let h = (rect.h - 2) * vis as i32 / options.len() as i32;
            let max = (options.len() - vis).max(1) as i32;
            let y = rect.y + 1 + (rect.h - 2 - h) * first as i32 / max;
            s.fill_rect(
                Rect::new(rect.right() - 5, y, 4, h.max(6)),
                Pargb::from_argb(c.border),
                &all,
            );
        }
    }

    /// Neues Aussehen (Skinwechsel).
    pub fn set_look(&mut self, look: MenuLook) {
        let (p, l) = palette(&look);
        self.palette = p;
        self.look = l;
        self.generation += 1;
    }

    fn style(&self, bold: bool) -> TextStyle {
        let mut s = self.look.font.clone();
        s.bold = bold;
        s.halign = HAlign::Left;
        s.valign = VAlign::Center;
        s
    }

    fn draw_text(&self, s: &mut Surface, st: &TextStyle, txt: &str, rect: Rect) {
        if txt.is_empty() || rect.w <= 0 {
            return;
        }
        let clip = rect.intersect(&s.bounds());
        if let Some(l) = text::layout_text_in(&self.look.fonts, st, txt, rect, clip, s.bounds()) {
            text::draw_mask(s, &l.mask, l.color, &clip);
        }
    }

    fn page_rect(k: usize) -> Rect {
        Rect::new(PAGE_X, TOP + k as i32 * (PAGE_H + 4), PAGE_W, PAGE_H)
    }

    fn row_y(k: usize) -> i32 {
        TOP + k as i32 * ROW_H
    }

    fn ctrl_rect(k: usize, size: (u32, u32)) -> Rect {
        Rect::new(CTRL_X, Self::row_y(k), size.0 as i32 - CTRL_X - 12, FIELD_H)
    }

    /// Sichtbarer Bereich der Kürzelliste (mit Bildlaufleiste rechts; Y6, Bildlauf wie
    /// `LayoutScrollView` aus W4: Rad, Schieber ziehen, Klick in die Leiste blättert).
    fn keys_view(size: (u32, u32)) -> Rect {
        let bottom = Self::shortcut_buttons(size)[0].1.y - 6;
        Rect::new(BODY_X, TOP, size.0 as i32 - BODY_X - 12, bottom - TOP)
    }

    /// Ganze sichtbare Zeilen der Kürzelliste.
    fn keys_rows(size: (u32, u32)) -> usize {
        (Self::keys_view(size).h / SHORTCUT_ROW).max(1) as usize
    }

    /// Größter Bildlauf der Kürzelliste.
    fn keys_max_scroll(size: (u32, u32)) -> usize {
        ACTIONS.len().saturating_sub(Self::keys_rows(size))
    }

    /// Bildlaufleiste (Leiste, Schieber); `None`, wenn alles sichtbar ist.
    fn keys_scrollbar(&self, size: (u32, u32)) -> Option<(Rect, Rect)> {
        let max = Self::keys_max_scroll(size);
        if max == 0 {
            return None;
        }
        let v = Self::keys_view(size);
        let track = Rect::new(v.right() - SCROLL_W, v.y, SCROLL_W, v.h);
        let rows = Self::keys_rows(size);
        let h = (track.h * rows as i32 / ACTIONS.len() as i32).max(16);
        let y = track.y + (track.h - h) * self.keys_scroll.min(max) as i32 / max as i32;
        Some((track, Rect::new(track.x, y, track.w, h)))
    }

    /// Feld des Kürzels Nr. `k` an seiner Stelle in der Liste (ohne Bildlauf).
    fn key_rect(k: usize, size: (u32, u32)) -> Rect {
        Rect::new(
            CTRL_X,
            TOP + k as i32 * SHORTCUT_ROW,
            size.0 as i32 - CTRL_X - 12 - SCROLL_W - 6,
            SHORTCUT_ROW - 2,
        )
    }

    /// Feld des Kürzels Nr. `k` im Fenster (mit Bildlauf); `None`, wenn nicht sichtbar.
    fn key_rect_shown(&self, k: usize, size: (u32, u32)) -> Option<Rect> {
        let v = k.checked_sub(self.keys_scroll)?;
        (v < Self::keys_rows(size)).then(|| Self::key_rect(v, size))
    }

    /// Bildlauf der Kürzelliste setzen (begrenzt); `true` bei Änderung.
    pub fn scroll_keys_to(&mut self, s: usize, size: (u32, u32)) -> bool {
        let s = s.min(Self::keys_max_scroll(size));
        if s == self.keys_scroll {
            return false;
        }
        self.keys_scroll = s;
        self.generation += 1;
        true
    }

    /// Kürzel Nr. `k` in den sichtbaren Bereich holen.
    fn reveal_key(&mut self, k: usize, size: (u32, u32)) {
        let rows = Self::keys_rows(size);
        if k < self.keys_scroll {
            self.scroll_keys_to(k, size);
        } else if k >= self.keys_scroll + rows {
            self.scroll_keys_to(k + 1 - rows, size);
        }
    }

    /// „Vorgaben“ und „Globale Kürzel“ nebeneinander unter der Liste, darunter der Hinweis;
    /// fest über der Fußleiste (Y6; die Liste darüber hat einen Bildlauf).
    fn shortcut_buttons(size: (u32, u32)) -> [(ButtonId, Rect); 2] {
        let hint = tr("set.global.hint").lines().count().max(1) as i32 * HINT_LINE;
        let y = size.1 as i32 - FOOT_H - 6 - hint - 3 - FIELD_H;
        let w = size.0 as i32 - BODY_X - 12;
        let half = (w - 8) / 2;
        [
            (ButtonId::ResetKeys, Rect::new(BODY_X, y, half, FIELD_H)),
            (
                ButtonId::RebindGlobal,
                Rect::new(BODY_X + half + 8, y, w - half - 8, FIELD_H),
            ),
        ]
    }

    fn lib_list_rect(size: (u32, u32)) -> Rect {
        Rect::new(
            BODY_X,
            TOP + 22,
            size.0 as i32 - BODY_X - 12,
            LIB_ROWS as i32 * KEY_ROW + 4,
        )
    }

    fn lib_row_rect(k: usize, size: (u32, u32)) -> Rect {
        let l = Self::lib_list_rect(size);
        Rect::new(l.x + 2, l.y + 2 + k as i32 * KEY_ROW, l.w - 4, KEY_ROW)
    }

    fn lib_buttons(size: (u32, u32)) -> [(ButtonId, Rect); 3] {
        let l = Self::lib_list_rect(size);
        let y = l.bottom() + 8;
        let w = (l.w - 16) / 3;
        [
            (ButtonId::LibAdd, Rect::new(l.x, y, w, FIELD_H)),
            (ButtonId::LibRemove, Rect::new(l.x + w + 8, y, w, FIELD_H)),
            (
                ButtonId::LibScan,
                Rect::new(l.x + 2 * (w + 8), y, w, FIELD_H),
            ),
        ]
    }

    fn lib_toggle_rect(size: (u32, u32)) -> Rect {
        let l = Self::lib_list_rect(size);
        Rect::new(l.x, l.bottom() + 8 + FIELD_H + 12, l.w, FIELD_H)
    }

    fn close_rect(size: (u32, u32)) -> Rect {
        let (w, h) = (size.0 as i32, size.1 as i32);
        Rect::new(
            w - FOOT_BTN.0 - 12,
            h - FOOT_H + (FOOT_H - FOOT_BTN.1) / 2,
            FOOT_BTN.0,
            FOOT_BTN.1,
        )
    }

    /// Was liegt bei (`x`, `y`)?
    pub fn hit(&self, x: i32, y: i32, size: (u32, u32)) -> Option<Target> {
        if Self::close_rect(size).contains(x, y) {
            return Some(Target::Button(ButtonId::Close));
        }
        for (k, p) in Page::ALL.iter().enumerate() {
            if Self::page_rect(k).contains(x, y) {
                return Some(Target::Page(*p));
            }
        }
        match self.page {
            Page::Library => {
                let lib = self.model.library.as_ref()?;
                for k in 0..lib.folders.len().min(LIB_ROWS) {
                    if Self::lib_row_rect(k, size).contains(x, y) {
                        return Some(Target::LibFolder(k));
                    }
                }
                if let Some((b, _)) = Self::lib_buttons(size)
                    .into_iter()
                    .find(|(_, r)| r.contains(x, y))
                {
                    return Some(Target::Button(b));
                }
                Self::lib_toggle_rect(size)
                    .contains(x, y)
                    .then_some(Target::LibWriteRatings)
            }
            Page::Shortcuts => {
                for k in 0..ACTIONS.len() {
                    if self
                        .key_rect_shown(k, size)
                        .is_some_and(|r| r.contains(x, y))
                    {
                        return Some(Target::Key(k));
                    }
                }
                Self::shortcut_buttons(size)
                    .into_iter()
                    .find(|(_, r)| r.contains(x, y))
                    .map(|(b, _)| Target::Button(b))
            }
            page => {
                for (k, row) in self.model.rows(page).iter().enumerate() {
                    let r = Self::ctrl_rect(k, size);
                    if !r.contains(x, y) || !row.enabled {
                        continue;
                    }
                    return Some(match row.kind {
                        Kind::Toggle(_) | Kind::Button(_) => Target::Toggle(row.id),
                        Kind::Dropdown { .. } => Target::Dropdown(row.id),
                        Kind::Choice { .. } if x < r.x + ARROW_W => Target::Prev(row.id),
                        Kind::Choice { .. } => Target::Next(row.id),
                    });
                }
                None
            }
        }
    }

    /// Auswirkung eines Ziels.
    pub fn activate(&mut self, t: Target) -> Action {
        self.generation += 1;
        if !matches!(t, Target::Key(_)) {
            self.capture = None;
        }
        if !matches!(t, Target::Dropdown(_)) {
            self.dropdown = None;
        }
        match t {
            Target::Dropdown(id) => self.toggle_dropdown(id),
            Target::Page(p) => {
                self.page = p;
                self.message = None;
                Action::Redraw
            }
            Target::Prev(id) => self.apply_step(id, -1),
            Target::Next(id) | Target::Toggle(id) => self.apply_step(id, 1),
            Target::Key(k) => {
                self.reveal_key(k, SETTINGS_SIZE);
                self.capture = if self.capture == Some(k) {
                    None
                } else {
                    Some(k)
                };
                self.message = self
                    .capture
                    .map(|_| (tr("set.keys.press").to_owned(), false));
                Action::Redraw
            }
            Target::Button(ButtonId::Close) => Action::Close,
            Target::Button(ButtonId::ResetKeys) => {
                self.model.bindings.reset();
                self.message = Some((tr("set.keys.reset_done").to_owned(), false));
                Action::Apply(Change::Shortcuts(self.model.bindings.clone()))
            }
            Target::Button(ButtonId::RebindGlobal) => {
                self.message = Some((tr("set.global.requested").to_owned(), false));
                Action::Apply(Change::RebindGlobal)
            }
            Target::LibFolder(k) => {
                if let Some(l) = self.model.library.as_mut() {
                    l.selected = Some(k);
                }
                Action::Redraw
            }
            Target::LibWriteRatings => match self.model.library.as_mut() {
                Some(l) => {
                    l.write_ratings = !l.write_ratings;
                    Action::Apply(Change::LibraryWriteRatings(l.write_ratings))
                }
                None => Action::None,
            },
            Target::Button(ButtonId::LibAdd) => Action::Apply(Change::LibraryAdd),
            Target::Button(ButtonId::LibRemove) => {
                match self.model.library.as_mut().and_then(|l| l.selected.take()) {
                    Some(k) => Action::Apply(Change::LibraryRemove(k)),
                    None => {
                        self.message = Some((tr("set.lib.select_first").to_owned(), false));
                        Action::Redraw
                    }
                }
            }
            Target::Button(ButtonId::LibScan) => {
                if self
                    .model
                    .library
                    .as_ref()
                    .is_some_and(|l| l.progress.running)
                {
                    Action::Apply(Change::LibraryCancel)
                } else {
                    Action::Apply(Change::LibraryRescan)
                }
            }
        }
    }

    fn apply_step(&mut self, id: RowId, step: i32) -> Action {
        self.message = None;
        match self.model.step(id, step) {
            Some(c) => {
                if let Change::Device(d) = &c {
                    // S13: direkter Kartenzugang – Hinweis auf Sperre und Soundserver
                    let key = if d.as_deref().is_some_and(is_direct_device) {
                        "set.device.direct_note"
                    } else {
                        "set.device.next_start"
                    };
                    self.message = Some((tr(key).to_owned(), false));
                }
                Action::Apply(c)
            }
            None => Action::None,
        }
    }

    /// Bildlauf der Kürzelliste mit der Maus: Rad, Schieber, Leiste. `None`, wenn das
    /// Ereignis nicht dazu gehört.
    fn keys_pointer(&mut self, ev: PointerEvent, size: (u32, u32)) -> Option<Action> {
        if self.page != Page::Shortcuts {
            self.keys_drag = None;
            return None;
        }
        let redraw = |b: bool| if b { Action::Redraw } else { Action::None };
        let rows = Self::keys_rows(size);
        match ev {
            PointerEvent::Wheel(x, y, d) if Self::keys_view(size).contains(x, y) => {
                let s = if d > 0.0 {
                    self.keys_scroll.saturating_sub(3)
                } else {
                    self.keys_scroll + 3
                };
                Some(redraw(self.scroll_keys_to(s, size)))
            }
            PointerEvent::Pressed(x, y, PointerButton::Left) => {
                let (track, thumb) = self.keys_scrollbar(size)?;
                if thumb.contains(x, y) {
                    self.keys_drag = Some((y, self.keys_scroll));
                    return Some(Action::None);
                }
                if !track.contains(x, y) {
                    return None;
                }
                // Klick in die Leiste: eine Seite weiter bzw. zurück
                let s = if y < thumb.y {
                    self.keys_scroll.saturating_sub(rows)
                } else {
                    self.keys_scroll + rows
                };
                Some(redraw(self.scroll_keys_to(s, size)))
            }
            PointerEvent::Moved(_, y) => {
                let (y0, s0) = self.keys_drag?;
                let (track, thumb) = self.keys_scrollbar(size)?;
                let free = (track.h - thumb.h).max(1);
                let max = Self::keys_max_scroll(size) as i32;
                let s = s0 as i32 + ((y - y0) * max + free / 2 * (y - y0).signum()) / free;
                Some(redraw(self.scroll_keys_to(s.max(0) as usize, size)))
            }
            PointerEvent::Released(..) | PointerEvent::Left | PointerEvent::Cancel => {
                self.keys_drag.take().map(|_| Action::None)
            }
            _ => None,
        }
    }

    /// Mausereignis (Koordinaten im Fenster); D0c: Hover und Drücken werden nachgeführt.
    pub fn pointer(&mut self, ev: PointerEvent, size: (u32, u32)) -> Action {
        let changed = self.ui.pointer(&ev);
        let a = self.pointer_inner(ev, size);
        if changed {
            self.generation += 1;
            if matches!(a, Action::None) {
                return Action::Redraw;
            }
        }
        a
    }

    fn pointer_inner(&mut self, ev: PointerEvent, size: (u32, u32)) -> Action {
        if let Some(a) = self.dropdown_pointer(ev, size) {
            return a;
        }
        if let Some(a) = self.keys_pointer(ev, size) {
            return a;
        }
        match ev {
            PointerEvent::Pressed(x, y, PointerButton::Left) => match self.hit(x, y, size) {
                Some(t) => self.activate(t),
                None if y < HEAD_H => Action::Drag,
                None => Action::None,
            },
            PointerEvent::Wheel(x, y, d) => match self.hit(x, y, size) {
                Some(Target::Prev(id) | Target::Next(id) | Target::Dropdown(id)) => {
                    self.apply_step(id, if d > 0.0 { -1 } else { 1 })
                }
                _ => Action::None,
            },
            _ => Action::None,
        }
    }

    /// Taste im Dialog.
    pub fn key(&mut self, k: Option<Key>, m: KeyModifiers) -> Action {
        let Some(k) = k else {
            return Action::None;
        };
        self.generation += 1;
        // R6: Escape schließt eine geöffnete Aufklappliste
        if self.dropdown.is_some() && k == Key::Escape {
            self.dropdown = None;
            return Action::Redraw;
        }
        if let Some(idx) = self.capture {
            let id = ACTIONS[idx].0;
            match k {
                Key::Escape => {
                    self.capture = None;
                    self.message = None;
                    return Action::Redraw;
                }
                Key::Backspace => {
                    self.capture = None;
                    let _ = self.model.bindings.set(id, None);
                    self.message = Some((
                        trf("set.keys.cleared", &[("action", action_label(id))]),
                        false,
                    ));
                    return Action::Apply(Change::Shortcuts(self.model.bindings.clone()));
                }
                _ => {}
            }
            let c = Combo::from_key(k, m);
            return match self.model.bindings.set(id, Some(c)) {
                Ok(()) => {
                    self.capture = None;
                    self.message = Some((
                        trf(
                            "set.keys.assigned",
                            &[("key", &c.label()), ("action", action_label(id))],
                        ),
                        false,
                    ));
                    Action::Apply(Change::Shortcuts(self.model.bindings.clone()))
                }
                Err(e) => {
                    let msg = match e {
                        Conflict::Action(other) => trf(
                            "set.keys.conflict",
                            &[("key", &c.label()), ("action", action_label(other))],
                        ),
                        Conflict::Reserved => trf("set.keys.reserved", &[("key", &c.label())]),
                    };
                    self.message = Some((msg, true));
                    Action::Redraw
                }
            };
        }
        match k {
            Key::Escape => Action::Close,
            Key::Up | Key::Down => {
                let k0 = Page::ALL.iter().position(|p| *p == self.page).unwrap_or(0);
                let n = Page::ALL.len();
                let k1 = if k == Key::Up {
                    (k0 + n - 1) % n
                } else {
                    (k0 + 1) % n
                };
                self.activate(Target::Page(Page::ALL[k1]))
            }
            _ => Action::None,
        }
    }

    /// Bild des Dialogs.
    pub fn render(&self, size: (u32, u32)) -> Option<Surface> {
        let mut s = Surface::for_ui(size.0, size.1)?;
        self.ui.begin();
        let c = &self.palette;
        let all = s.bounds();
        let (w, h) = (size.0 as i32, size.1 as i32);
        s.fill_rect(all, Pargb::from_argb(c.bg), &all);
        outline(&mut s, all, c.border);
        s.fill_rect(
            Rect::new(1, 1, w - 2, HEAD_H - 1),
            Pargb::from_argb(c.head),
            &all,
        );
        if let Some(img) = jam_render::icon::images()
            .into_iter()
            .find(|i| i.size == 32)
        {
            if let Some(icon) = Surface::from_rgba(img.size, img.size, &img.rgba) {
                blit_fit(&mut s, &icon, Rect::new(6, 4, 32, 32));
            }
        }
        self.draw_text(
            &mut s,
            &self.style(true),
            tr("set.title"),
            Rect::new(46, 0, w - 60, HEAD_H),
        );
        // Seitenliste
        for (k, p) in Page::ALL.iter().enumerate() {
            let r = Self::page_rect(k);
            let on = *p == self.page;
            // D0c: Reiter mit Hover/gedrückt; der gewählte trägt den Tastaturfokus (Auf/Ab)
            let st = self
                .ui
                .state(r, true)
                .focused(on && self.dropdown.is_none());
            state_box(&mut s, c, r, if on { c.select } else { c.field }, st);
            let mut st = self.style(on);
            if on {
                st.color = c.select_fg;
            }
            self.draw_text(
                &mut s,
                &st,
                p.label(),
                Rect::new(r.x + 8, r.y, r.w - 12, r.h),
            );
        }
        s.fill_rect(
            Rect::new(BODY_X - 8, TOP, 1, h - FOOT_H - TOP - 8),
            Pargb::from_argb(c.line),
            &all,
        );
        match self.page {
            Page::Shortcuts => self.render_shortcuts(&mut s, size),
            Page::About => self.render_about(&mut s, size),
            Page::Library => self.render_library(&mut s, size),
            page => self.render_rows(&mut s, page, size),
        }
        // Fußleiste
        let foot_y = h - FOOT_H;
        s.fill_rect(
            Rect::new(8, foot_y, w - 16, 1),
            Pargb::from_argb(c.line),
            &all,
        );
        if let Some((m, err)) = &self.message {
            let mut st = self.style(false);
            if *err {
                st.color = c.error;
            }
            self.draw_text(
                &mut s,
                &st,
                m,
                Rect::new(12, foot_y, w - FOOT_BTN.0 - 36, FOOT_H),
            );
        }
        let r = Self::close_rect(size);
        ui_button(&mut s, c, &self.ui, r, c.field, true);
        let mut st = self.style(false);
        st.halign = HAlign::Center;
        self.draw_text(&mut s, &st, tr("set.close"), r);
        self.render_dropdown(&mut s, size);
        Some(s)
    }

    fn render_rows(&self, s: &mut Surface, page: Page, size: (u32, u32)) {
        let c = &self.palette;
        let all = s.bounds();
        for (k, row) in self.model.rows(page).iter().enumerate() {
            let y = Self::row_y(k);
            let mut st = self.style(false);
            if !row.enabled {
                st.color = c.dim;
            }
            self.draw_text(
                s,
                &st,
                row.label,
                Rect::new(BODY_X, y, CTRL_X - BODY_X - 8, FIELD_H),
            );
            let r = Self::ctrl_rect(k, size);
            match &row.kind {
                Kind::Choice { options, index } => {
                    field_box(s, r, c.field, c.border);
                    for (x, glyph) in [(r.x, "‹"), (r.right() - ARROW_W, "›")] {
                        let b = Rect::new(x, r.y, ARROW_W, r.h);
                        ui_button(s, c, &self.ui, b, c.head, row.enabled);
                        let mut g = st.clone();
                        g.halign = HAlign::Center;
                        g.bold = true;
                        self.draw_text(s, &g, glyph, b);
                    }
                    let mut v = st.clone();
                    v.halign = HAlign::Center;
                    let text = options.get(*index).map_or("", String::as_str);
                    self.draw_text(
                        s,
                        &v,
                        text,
                        Rect::new(r.x + ARROW_W + 4, r.y, r.w - 2 * ARROW_W - 8, r.h),
                    );
                }
                Kind::Dropdown { options, index } => {
                    // Feld mit Wert und Knopf ▾ (Dreieck gezeichnet); D0c: Zustand des
                    // ganzen Felds, offen = Fokus
                    let open = self.dropdown.is_some_and(|(d, _)| d == row.id);
                    let fs = self.ui.state(r, row.enabled).focused(open);
                    state_box(s, c, r, c.field, fs);
                    let b = Rect::new(r.right() - ARROW_W, r.y, ARROW_W, r.h);
                    state_box(s, c, b, c.head, CtrlState { focus: false, ..fs });
                    let fg = Pargb::from_argb(if row.enabled { c.fg } else { c.dim });
                    let (cx, cy) = (b.x + b.w / 2, b.y + b.h / 2 - 2);
                    for d in 0..4 {
                        s.fill_rect(Rect::new(cx - 4 + d, cy + d, 9 - 2 * d, 1), fg, &all);
                    }
                    let text = options.get(*index).map_or("", String::as_str);
                    self.draw_text(
                        s,
                        &st,
                        text,
                        Rect::new(r.x + 6, r.y, r.w - ARROW_W - 10, r.h),
                    );
                }
                Kind::Toggle(on) => {
                    let b = Rect::new(r.x, r.y + (r.h - 14) / 2, 14, 14);
                    // D0c: Zustand über die ganze Zeile (Klickfläche), gezeigt am Kästchen
                    let ts = self.ui.state(r, row.enabled);
                    state_box(s, c, b, c.field, ts);
                    if *on {
                        s.fill_rect(
                            Rect::new(b.x + 3, b.y + 3, 8, 8),
                            Pargb::from_argb(if row.enabled { c.fg } else { c.dim }),
                            &all,
                        );
                    }
                    let label = if *on { tr("set.on") } else { tr("set.off") };
                    self.draw_text(s, &st, label, Rect::new(b.right() + 8, r.y, r.w - 24, r.h));
                }
                Kind::Button(text) => {
                    ui_button(s, c, &self.ui, r, c.field, row.enabled);
                    self.draw_text(s, &st, text, Rect::new(r.x + 6, r.y, r.w - 12, r.h));
                }
            }
        }
        // Hinweise unter den Zeilen
        let note = match page {
            Page::Playback if self.model.playback.is_none() => tr("set.playback.no_session"),
            Page::Playback => tr("set.device.next_start"),
            Page::Record => tr("set.rec.note"),
            Page::Scrobble => tr("set.sc.privacy"),
            Page::Podcasts => tr("set.pc.note"),
            _ => "",
        };
        if !note.is_empty() {
            let mut st = self.style(false);
            st.color = c.dim;
            let y = Self::row_y(self.model.rows(page).len()) + 6;
            for (k, line) in note.lines().enumerate() {
                self.draw_text(
                    s,
                    &st,
                    line,
                    Rect::new(
                        BODY_X,
                        y + k as i32 * 18,
                        size.0 as i32 - BODY_X - 12,
                        FIELD_H,
                    ),
                );
            }
        }
    }

    fn render_shortcuts(&self, s: &mut Surface, size: (u32, u32)) {
        let c = &self.palette;
        let w = size.0 as i32;
        if let Some((track, thumb)) = self.keys_scrollbar(size) {
            field_box(s, track, c.field, c.border);
            let fill = if self.keys_drag.is_some() {
                c.select
            } else {
                c.border
            };
            s.fill_rect(
                Rect::new(thumb.x + 2, thumb.y + 2, thumb.w - 4, thumb.h - 4),
                jam_render::Pargb::from_argb(fill),
                &track,
            );
        }
        for (k, (id, _, _)) in ACTIONS.iter().enumerate() {
            let Some(r) = self.key_rect_shown(k, size) else {
                continue;
            };
            let st = self.style(false);
            self.draw_text(
                s,
                &st,
                action_label(id),
                Rect::new(BODY_X, r.y, CTRL_X - BODY_X - 8, r.h),
            );
            let on = self.capture == Some(k);
            let fill = if on { c.select } else { c.field };
            // D0c: wartendes Kürzel trägt den Tastaturfokus
            let ks = self.ui.state(r, true).focused(on);
            state_box(s, c, r, fill, ks);
            let mut v = st.clone();
            v.halign = HAlign::Center;
            if on {
                v.color = c.select_fg;
            }
            let label = if on {
                tr("set.keys.waiting").to_owned()
            } else {
                let l = self.model.bindings.label(id);
                if l.is_empty() {
                    tr("set.keys.none").to_owned()
                } else {
                    l
                }
            };
            if !on && self.model.bindings.combo(id).is_none() {
                v.color = c.dim;
            }
            self.draw_text(s, &v, &label, r);
        }
        let [(_, reset), (_, global)] = Self::shortcut_buttons(size);
        for (r, t) in [
            (reset, tr("set.keys.reset")),
            (global, tr("set.global.rebind")),
        ] {
            ui_button(s, c, &self.ui, r, c.field, true);
            let mut st = self.style(false);
            st.halign = HAlign::Center;
            self.draw_text(s, &st, t, r);
        }
        let mut st = self.style(false);
        st.color = c.dim;
        let y = reset.bottom() + 3;
        for (k, line) in tr("set.global.hint").lines().enumerate() {
            self.draw_text(
                s,
                &st,
                line,
                Rect::new(BODY_X, y + HINT_LINE * k as i32, w - BODY_X - 12, HINT_LINE),
            );
        }
    }

    fn render_library(&self, s: &mut Surface, size: (u32, u32)) {
        let c = &self.palette;
        let all = s.bounds();
        let w = size.0 as i32;
        let Some(lib) = &self.model.library else {
            let mut st = self.style(false);
            st.color = c.dim;
            self.draw_text(
                s,
                &st,
                tr("set.lib.unavailable"),
                Rect::new(BODY_X, TOP, w - BODY_X - 12, FIELD_H),
            );
            return;
        };
        let st = self.style(true);
        self.draw_text(
            s,
            &st,
            tr("set.lib.folders"),
            Rect::new(BODY_X, TOP, w - BODY_X - 12, 20),
        );
        let list = Self::lib_list_rect(size);
        field_box(s, list, c.field, c.border);
        if lib.folders.is_empty() {
            let mut st = self.style(false);
            st.color = c.dim;
            self.draw_text(
                s,
                &st,
                tr("set.lib.no_folders"),
                Rect::new(list.x + 6, list.y + 2, list.w - 12, KEY_ROW),
            );
        }
        for (k, f) in lib.folders.iter().take(LIB_ROWS).enumerate() {
            let r = Self::lib_row_rect(k, size);
            let mut st = self.style(false);
            if lib.selected == Some(k) {
                s.fill_rect(r, Pargb::from_argb(c.select), &all);
                st.color = c.select_fg;
            }
            self.draw_text(
                s,
                &st,
                &f.display().to_string(),
                Rect::new(r.x + 4, r.y, r.w - 8, r.h),
            );
        }
        if lib.folders.len() > LIB_ROWS {
            let mut st = self.style(false);
            st.color = c.dim;
            st.halign = HAlign::Right;
            self.draw_text(
                s,
                &st,
                &format!("+{}", lib.folders.len() - LIB_ROWS),
                Rect::new(list.x, list.bottom() - KEY_ROW, list.w - 6, KEY_ROW),
            );
        }
        let scan = if lib.progress.running {
            tr("set.lib.cancel")
        } else {
            tr("set.lib.rescan")
        };
        for ((_, r), t) in
            Self::lib_buttons(size)
                .into_iter()
                .zip([tr("set.lib.add"), tr("set.lib.remove"), scan])
        {
            ui_button(s, c, &self.ui, r, c.field, true);
            let mut st = self.style(false);
            st.halign = HAlign::Center;
            self.draw_text(s, &st, t, r);
        }
        let r = Self::lib_toggle_rect(size);
        let b = Rect::new(r.x, r.y + (r.h - 14) / 2, 14, 14);
        let ts = self.ui.state(r, true);
        state_box(s, c, b, c.field, ts);
        if lib.write_ratings {
            s.fill_rect(
                Rect::new(b.x + 3, b.y + 3, 8, 8),
                Pargb::from_argb(c.fg),
                &all,
            );
        }
        let st = self.style(false);
        self.draw_text(
            s,
            &st,
            tr("set.lib.write_ratings"),
            Rect::new(b.right() + 8, r.y, r.w - 24, r.h),
        );
        let mut st = self.style(false);
        st.color = c.dim;
        let y = r.bottom() + 10;
        self.draw_text(
            s,
            &st,
            &lib.status(),
            Rect::new(BODY_X, y, w - BODY_X - 12, FIELD_H),
        );
        for (k, line) in tr("set.lib.hint").lines().enumerate() {
            self.draw_text(
                s,
                &st,
                line,
                Rect::new(BODY_X, y + 26 + 16 * k as i32, w - BODY_X - 12, 16),
            );
        }
    }

    fn render_about(&self, s: &mut Surface, size: (u32, u32)) {
        let w = size.0 as i32;
        let mut y = TOP;
        // BUG-080: Logo ganz oben, in Gerätepixeln aus dem hochaufgelösten Bild
        if let Some(logo) = about_logo() {
            let r = about_logo_rect(logo);
            if let Some(v) = jam_render::ImageView::new(logo.width(), logo.height(), logo.data()) {
                let all = s.bounds();
                s.draw_image_at(
                    &v,
                    v.bounds(),
                    ABOUT_LOGO_DENSITY,
                    r,
                    jam_render::FillMode::Stretch,
                    &all,
                );
            }
            y = r.bottom() + 12;
        }
        let mut st = self.style(true);
        self.draw_text(
            s,
            &st,
            &format!("JAM|Player {}", env!("CARGO_PKG_VERSION")),
            Rect::new(BODY_X, y, w - BODY_X - 12, 20),
        );
        y += 26;
        st.bold = false;
        for line in about_lines() {
            if line.is_empty() {
                y += 8;
                continue;
            }
            self.draw_text(s, &st, &line, Rect::new(BODY_X, y, w - BODY_X - 12, 17));
            y += 17;
        }
    }
}

/// Logo der Seite „Über“ (`make icons`, aus `assets/JAMPlayer-Logo.svg`; BUG-080).
const ABOUT_LOGO_PNG: &[u8] = include_bytes!("../../../packaging/common/icons/jamplayer-logo.png");
/// Bildpixel je logischem Pixel: 192 px hoch, gezeigt 40 px hoch (scharf bis 480 %).
const ABOUT_LOGO_DENSITY: f32 = 4.8;

/// Entschlüsseltes Logo (einmal).
fn about_logo() -> Option<&'static Surface> {
    static LOGO: std::sync::OnceLock<Option<Surface>> = std::sync::OnceLock::new();
    LOGO.get_or_init(|| {
        let img = jam_render::decode_png(ABOUT_LOGO_PNG).ok()?;
        Surface::from_rgba(img.width, img.height, &img.data)
    })
    .as_ref()
}

/// Lage des Logos auf der Seite „Über“ (logische Pixel).
fn about_logo_rect(logo: &Surface) -> Rect {
    let w = (logo.width() as f32 / ABOUT_LOGO_DENSITY).round() as i32;
    let h = (logo.height() as f32 / ABOUT_LOGO_DENSITY).round() as i32;
    Rect::new(BODY_X, TOP, w, h)
}

/// Zeilen der Seite „Über“ (ohne Versionszeile).
pub fn about_lines() -> Vec<String> {
    let mut v: Vec<String> = tr("about.description").lines().map(str::to_owned).collect();
    v.push(String::new());
    v.push(tr("about.license").to_owned());
    v.push(String::new());
    v.extend(tr("about.cleanroom").lines().map(str::to_owned));
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n;

    fn pane() -> SettingsPane {
        let model = Model {
            devices: vec![(Some("hw:1".into()), "Karte 1".into())],
            playback: Some(PlaybackSettings::default()),
            skins: vec![PathBuf::from("/s/a.acs5"), PathBuf::from("/s/b.acs5")],
            skin: Some(PathBuf::from("/s/a.acs5")),
            quick_info: Some(true),
            ..Model::default()
        };
        SettingsPane::open(MenuLook::fallback(Default::default()), model)
    }

    fn click(p: &mut SettingsPane, r: Rect) -> Action {
        p.pointer(
            PointerEvent::Pressed(r.x + r.w / 2, r.y + r.h / 2, PointerButton::Left),
            SETTINGS_SIZE,
        )
    }

    /// Y3: Seite „Aufnahme“: Ordner (Auswahl), Vorlage, Format, Aufteilen, Verwerfen.
    #[test]
    fn record_page() {
        let mut p = pane();
        p.model.record_folder = "/musik/Radioaufnahmen".into();
        assert_eq!(click(&mut p, SettingsPane::page_rect(4)), Action::Redraw);
        assert_eq!(p.page, Page::Record);
        assert!(p.render(SETTINGS_SIZE).is_some());
        let next = |k: usize| {
            let r = SettingsPane::ctrl_rect(k, SETTINGS_SIZE);
            Rect::new(r.right() - 10, r.y, 5, r.h)
        };
        let prev = |k: usize| {
            let r = SettingsPane::ctrl_rect(k, SETTINGS_SIZE);
            Rect::new(r.x, r.y, 5, r.h)
        };
        assert_eq!(
            click(&mut p, SettingsPane::ctrl_rect(0, SETTINGS_SIZE)),
            Action::Apply(Change::RecordFolder)
        );
        let rec = |a: Action| match a {
            Action::Apply(Change::Record(r)) => r,
            a => panic!("{a:?}"),
        };
        assert_eq!(rec(click(&mut p, next(1))).template, "%Station%/%Title%");
        assert_eq!(
            rec(click(&mut p, prev(1))).template,
            "%Station%/%Artist% - %Title%"
        );
        assert_eq!(rec(click(&mut p, next(2))).format, "wav");
        assert_eq!(rec(click(&mut p, prev(2))).format, "original");
        // eigene Vorlage aus der Datei: steht als „Eigene: …“ in der Liste
        p.model.record.template = "%Title%".into();
        assert!(p.render(SETTINGS_SIZE).is_some());
        assert_eq!(
            rec(click(&mut p, next(1))).template,
            "%Station%/%Artist% - %Title%"
        );
        // Aufteilen aus: „Ersten Titel verwerfen“ ausgegraut
        assert!(!rec(click(&mut p, SettingsPane::ctrl_rect(3, SETTINGS_SIZE))).split);
        // ausgegraut: keine Änderung (D0c: ggf. neu zeichnen, weil die Maus wechselt)
        assert!(matches!(
            click(&mut p, SettingsPane::ctrl_rect(4, SETTINGS_SIZE)),
            Action::None | Action::Redraw
        ));
        assert!(rec(click(&mut p, SettingsPane::ctrl_rect(3, SETTINGS_SIZE))).split);
        assert!(rec(click(&mut p, SettingsPane::ctrl_rect(4, SETTINGS_SIZE))).discard_first);
        // Tastenkürzel: beide Knöpfe und der Hinweis im Fenster, die Liste darüber
        click(&mut p, SettingsPane::page_rect(2));
        let [(_, reset), (_, global)] = SettingsPane::shortcut_buttons(SETTINGS_SIZE);
        let foot = SETTINGS_SIZE.1 as i32 - FOOT_H;
        let hint = tr("set.global.hint").lines().count() as i32 * HINT_LINE;
        assert!(reset.bottom() + 3 + hint <= foot && global.bottom() <= foot);
        assert_eq!(reset.y, global.y);
        assert!(SettingsPane::keys_view(SETTINGS_SIZE).bottom() < reset.y);
        let rows = SettingsPane::keys_rows(SETTINGS_SIZE);
        assert!(SettingsPane::key_rect(rows - 1, SETTINGS_SIZE).bottom() < reset.y);
    }

    /// Y6: Die Kürzelliste hat einen Bildlauf (Rad, Schieber ziehen, Klick in die Leiste);
    /// jedes Kürzel lässt sich erreichen und belegen, die Knöpfe bleiben stehen.
    #[test]
    fn shortcut_list_scrolls() {
        let mut p = pane();
        let size = SETTINGS_SIZE;
        click(&mut p, SettingsPane::page_rect(2));
        let rows = SettingsPane::keys_rows(size);
        assert!(
            ACTIONS.len() > rows,
            "Liste länger als der sichtbare Bereich"
        );
        let max = SettingsPane::keys_max_scroll(size);
        let last = ACTIONS.len() - 1;
        assert!(p.key_rect_shown(last, size).is_none());
        let (track, thumb) = p.keys_scrollbar(size).unwrap();
        assert_eq!(thumb.y, track.y);
        // Rad nach unten: drei Zeilen, nie über das Ende hinaus
        let v = SettingsPane::keys_view(size);
        let (cx, cy) = (v.x + 20, v.y + 20);
        assert_eq!(
            p.pointer(PointerEvent::Wheel(cx, cy, -1.0), size),
            Action::Redraw
        );
        assert_eq!(p.keys_scroll, 3.min(max));
        for _ in 0..20 {
            p.pointer(PointerEvent::Wheel(cx, cy, -1.0), size);
        }
        assert_eq!(p.keys_scroll, max);
        let r = p.key_rect_shown(last, size).unwrap();
        assert!(r.bottom() <= v.bottom());
        // das letzte Kürzel belegen
        assert_eq!(click(&mut p, r), Action::Redraw);
        assert_eq!(p.capture, Some(last));
        p.key(Some(Key::Escape), KeyModifiers::default());
        // Schieber ganz nach oben ziehen
        let (_, thumb) = p.keys_scrollbar(size).unwrap();
        let (tx, ty) = (thumb.x + thumb.w / 2, thumb.y + thumb.h / 2);
        p.pointer(PointerEvent::Pressed(tx, ty, PointerButton::Left), size);
        assert_eq!(
            p.pointer(PointerEvent::Moved(tx, ty - 400), size),
            Action::Redraw
        );
        p.pointer(
            PointerEvent::Released(tx, ty - 400, PointerButton::Left),
            size,
        );
        assert_eq!(p.keys_scroll, 0);
        // Klick unten in die Leiste: eine Seite weiter
        let (track, thumb) = p.keys_scrollbar(size).unwrap();
        click(&mut p, Rect::new(track.x, thumb.bottom() + 2, track.w, 2));
        assert_eq!(p.keys_scroll, rows.min(max));
        // Rad über den Knöpfen bewegt die Liste nicht
        let [(_, reset), _] = SettingsPane::shortcut_buttons(size);
        let before = p.keys_scroll;
        assert_eq!(
            p.pointer(PointerEvent::Wheel(reset.x + 4, reset.y + 4, 1.0), size),
            Action::None
        );
        assert_eq!(p.keys_scroll, before);
        assert!(p.render(size).is_some());
    }

    /// Wert Nr. `i` der unter dem Feld `r` geöffneten Aufklappliste (R6).
    /// D0c (BUG-073): Rückmeldung unter der Maus und beim Drücken. Überfahren des Knopfs
    /// „Schließen“ zeichnet ihn heller bzw. dunkler (neu gezeichnet nur bei Wechsel des
    /// Elements), Drücken mit Akzent; Verlassen stellt ihn zurück. In der geöffneten
    /// Aufklappliste ist der Eintrag unter der Maus hervorgehoben; der gewählte Reiter trägt
    /// den Fokusring.
    #[test]
    fn hover_press_and_focus_feedback() {
        let mut p = pane();
        let size = SETTINGS_SIZE;
        let at = |s: &Surface, x: i32, y: i32| s.pixel(x, y).unwrap();
        let r = SettingsPane::close_rect(size);
        let (px, py) = (r.x + 4, r.y + 4);
        let normal = p.render(size).unwrap();
        let g = p.generation;
        assert_eq!(p.pointer(PointerEvent::Moved(px, py), size), Action::Redraw);
        assert!(p.generation > g);
        let hover = p.render(size).unwrap();
        assert_ne!(at(&normal, px, py), at(&hover, px, py), "Hover");
        assert_eq!(
            p.pointer(PointerEvent::Moved(px + 1, py), size),
            Action::None,
            "gleiches Element: nicht neu zeichnen"
        );
        // Druck auf eine freie Stelle neben dem Knopf ist kein Drücken des Knopfs
        p.pointer(PointerEvent::Pressed(px, py, PointerButton::Right), size);
        let pressed_state = p.ui.peek(r, true);
        assert!(pressed_state.hover && !pressed_state.pressed);
        assert_eq!(p.pointer(PointerEvent::Left, size), Action::Redraw);
        let left = p.render(size).unwrap();
        assert_eq!(at(&normal, px, py), at(&left, px, py), "zurück");
        // gewählter Reiter: Fokusring in der Akzentfarbe
        let tab = SettingsPane::page_rect(0);
        let argb =
            |q: [u8; 4]| 0xFF00_0000 | (q[2] as u32) << 16 | (q[1] as u32) << 8 | q[0] as u32;
        assert_eq!(
            argb(at(&left, tab.x + 1, tab.y + tab.h / 2)),
            p.palette.accent()
        );
        // Aufklappliste: Eintrag unter der Maus
        p.toggle_dropdown(RowId::Device);
        let (_, _, _, rect, _) = p.dropdown_geometry(size).unwrap();
        let item = Rect::new(rect.x + 1, rect.y + 1 + DD_ROW, rect.w - 2, DD_ROW);
        let (ix, iy) = (item.right() - 8, item.y + 3);
        let closed_hover = p.render(size).unwrap();
        assert_eq!(p.pointer(PointerEvent::Moved(ix, iy), size), Action::Redraw);
        let item_hover = p.render(size).unwrap();
        assert_ne!(
            at(&closed_hover, ix, iy),
            at(&item_hover, ix, iy),
            "Eintrag hervorgehoben"
        );
    }

    fn dd_item(r: Rect, i: i32) -> Rect {
        Rect::new(r.x + 10, r.bottom() + 1 + i * DD_ROW + 5, 5, 5)
    }

    #[test]
    fn pages_and_choices() {
        let mut p = pane();
        assert!(p.render(SETTINGS_SIZE).is_some());
        // Gerät (R6: Aufklappliste): Klick öffnet, Klick auf „Karte 1“ wählt hw:1
        let r = SettingsPane::ctrl_rect(0, SETTINGS_SIZE);
        let next = Rect::new(r.right() - 10, r.y, 5, r.h);
        assert_eq!(click(&mut p, next), Action::Redraw);
        assert!(p.dropdown.is_some());
        assert!(p.render(SETTINGS_SIZE).is_some());
        assert_eq!(
            click(&mut p, dd_item(r, 1)),
            Action::Apply(Change::Device(Some("hw:1".into())))
        );
        assert!(p.dropdown.is_none());
        // erneut öffnen: Escape schließt, ohne zu ändern; Klick daneben ebenso
        assert_eq!(click(&mut p, next), Action::Redraw);
        assert_eq!(
            p.key(Some(Key::Escape), KeyModifiers::default()),
            Action::Redraw
        );
        assert!(p.dropdown.is_none());
        assert_eq!(click(&mut p, next), Action::Redraw);
        assert_eq!(click(&mut p, SettingsPane::page_rect(0)), Action::Redraw);
        assert!(p.dropdown.is_none());
        // Rad über dem geschlossenen Feld: nächster Wert
        assert_eq!(
            p.pointer(PointerEvent::Wheel(r.x + 10, r.y + 5, -1.0), SETTINGS_SIZE),
            Action::Apply(Change::Device(None))
        );
        // ReplayGain: Aus → Album (rückwärts)
        let r = SettingsPane::ctrl_rect(1, SETTINGS_SIZE);
        match click(&mut p, Rect::new(r.x, r.y, 5, r.h)) {
            Action::Apply(Change::Playback(pb)) => {
                assert_eq!(pb.replay_gain.mode, ReplayGainMode::Album)
            }
            a => panic!("{a:?}"),
        }
        // Lautstärkeschritt 2 → 5
        let r = SettingsPane::ctrl_rect(4, SETTINGS_SIZE);
        assert_eq!(
            click(&mut p, Rect::new(r.right() - 5, r.y, 5, r.h)),
            Action::Apply(Change::VolumeStep(5))
        );
        // Seite Oberfläche: Skin b, Sprache Englisch, Schnellinfo aus
        assert_eq!(click(&mut p, SettingsPane::page_rect(1)), Action::Redraw);
        assert_eq!(p.page, Page::Interface);
        let r = SettingsPane::ctrl_rect(0, SETTINGS_SIZE);
        assert_eq!(click(&mut p, r), Action::Redraw);
        assert_eq!(
            click(&mut p, dd_item(r, 1)),
            Action::Apply(Change::Skin(PathBuf::from("/s/b.acs5")))
        );
        let r = SettingsPane::ctrl_rect(1, SETTINGS_SIZE);
        assert_eq!(click(&mut p, r), Action::Redraw);
        let en = Lang::ALL.iter().position(|&l| l == Lang::En).unwrap() as i32;
        assert_eq!(
            click(&mut p, dd_item(r, en)),
            Action::Apply(Change::Language(Lang::En))
        );
        assert_eq!(
            click(&mut p, SettingsPane::ctrl_rect(2, SETTINGS_SIZE)),
            Action::Apply(Change::QuickInfo(false))
        );
        assert_eq!(
            click(&mut p, SettingsPane::ctrl_rect(3, SETTINGS_SIZE)),
            Action::Apply(Change::OnTop(true))
        );
        // D2: Skalierung Automatisch → 100 %; „Eigener Wert“ (rückwärts) → 130 %, dann 135 %
        let r = SettingsPane::ctrl_rect(6, SETTINGS_SIZE);
        assert_eq!(
            click(&mut p, Rect::new(r.right() - 5, r.y, 5, r.h)),
            Action::Apply(Change::Scale(100))
        );
        assert_eq!(
            click(&mut p, Rect::new(r.x, r.y, 5, r.h)),
            Action::Apply(Change::Scale(0))
        );
        assert_eq!(
            click(&mut p, Rect::new(r.x, r.y, 5, r.h)),
            Action::Apply(Change::Scale(SCALE_CUSTOM_START))
        );
        let r = SettingsPane::ctrl_rect(7, SETTINGS_SIZE);
        assert_eq!(
            click(&mut p, Rect::new(r.right() - 5, r.y, 5, r.h)),
            Action::Apply(Change::Scale(135))
        );
        assert!(p.render(SETTINGS_SIZE).is_some());
        // Schließen
        assert_eq!(
            click(&mut p, SettingsPane::close_rect(SETTINGS_SIZE)),
            Action::Close
        );
        assert_eq!(
            p.key(Some(Key::Escape), KeyModifiers::default()),
            Action::Close
        );
    }

    /// R5/R7: Seite „Podcasts“: Zielordner öffnet die Ordnerauswahl, Reihenfolge schaltet
    /// neueste → älteste → Feed.
    #[test]
    fn podcast_folder_and_order() {
        let mut p = pane();
        p.model.podcast_folder = "/musik/Podcasts".into();
        let k = Page::ALL.iter().position(|x| *x == Page::Podcasts).unwrap();
        assert_eq!(click(&mut p, SettingsPane::page_rect(k)), Action::Redraw);
        assert!(p.render(SETTINGS_SIZE).is_some());
        assert_eq!(
            click(&mut p, SettingsPane::ctrl_rect(0, SETTINGS_SIZE)),
            Action::Apply(Change::PodcastFolder)
        );
        let r = SettingsPane::ctrl_rect(1, SETTINGS_SIZE);
        let next = Rect::new(r.right() - 5, r.y, 5, r.h);
        match click(&mut p, next) {
            Action::Apply(Change::Podcasts(pc)) => assert_eq!(pc.sort, PodcastSort::OldestFirst),
            a => panic!("{a:?}"),
        }
        match click(&mut p, next) {
            Action::Apply(Change::Podcasts(pc)) => assert_eq!(pc.sort, PodcastSort::Feed),
            a => panic!("{a:?}"),
        }
    }

    /// S13: Schalter „Alle ALSA-Geräte anzeigen“ auf der Seite Wiedergabe; Wahl eines
    /// direkten Kartenzugangs (`hw:`) meldet Sperre und Soundserver.
    #[test]
    fn device_all_toggle_and_direct_note() {
        let mut p = pane();
        assert!(p
            .model
            .rows(Page::Playback)
            .iter()
            .any(|r| r.id == RowId::DeviceAll && r.kind == Kind::Toggle(false)));
        assert_eq!(
            p.apply_step(RowId::DeviceAll, 1),
            Action::Apply(Change::DeviceAll(true))
        );
        p.model.devices = vec![(
            Some("alsa:hw:CARD=X,DEV=0".into()),
            "X – Y – direkt, bit-genau".into(),
        )];
        p.model.device = None;
        assert_eq!(
            p.apply_step(RowId::Device, 1),
            Action::Apply(Change::Device(Some("alsa:hw:CARD=X,DEV=0".into())))
        );
        assert_eq!(
            p.message.as_ref().map(|m| m.0.as_str()),
            Some(tr("set.device.direct_note"))
        );
    }

    #[test]
    fn without_session_playback_is_disabled() {
        let mut p = pane();
        p.model.playback = None;
        let r = SettingsPane::ctrl_rect(1, SETTINGS_SIZE);
        assert_eq!(click(&mut p, r), Action::None);
        assert!(p.render(SETTINGS_SIZE).is_some());
    }

    /// Kürzel belegen: Taste drücken; Konflikt wird gemeldet und ändert nichts; Rücktaste
    /// entfernt die Taste; Escape bricht ab.
    #[test]
    fn shortcut_capture_and_conflicts() {
        let mut p = pane();
        click(&mut p, SettingsPane::page_rect(2));
        assert!(p.render(SETTINGS_SIZE).is_some());
        let settings = ACTIONS.iter().position(|a| a.0 == "settings").unwrap();
        assert_eq!(
            click(&mut p, SettingsPane::key_rect(settings, SETTINGS_SIZE)),
            Action::Redraw
        );
        assert_eq!(p.capture, Some(settings));
        assert!(p.render(SETTINGS_SIZE).is_some());
        let ctrl = KeyModifiers {
            ctrl: true,
            ..KeyModifiers::default()
        };
        // Strg+F gehört der Schnellsuche
        assert_eq!(p.key(Some(Key::Char('f')), ctrl), Action::Redraw);
        let (msg, err) = p.message.clone().unwrap();
        assert!(err && msg.contains(action_label("quick_search")), "{msg}");
        assert_eq!(p.capture, Some(settings));
        // Entf ist fest
        assert_eq!(
            p.key(Some(Key::Delete), KeyModifiers::default()),
            Action::Redraw
        );
        assert!(p.message.as_ref().unwrap().1);
        // Strg+E ist frei
        match p.key(Some(Key::Char('e')), ctrl) {
            Action::Apply(Change::Shortcuts(b)) => {
                assert_eq!(b.action(Key::Char('e'), ctrl), Some("settings"))
            }
            a => panic!("{a:?}"),
        }
        assert_eq!(p.capture, None);
        // Rücktaste entfernt
        click(&mut p, SettingsPane::key_rect(settings, SETTINGS_SIZE));
        match p.key(Some(Key::Backspace), KeyModifiers::default()) {
            Action::Apply(Change::Shortcuts(b)) => assert_eq!(b.combo("settings"), None),
            a => panic!("{a:?}"),
        }
        assert!(p.render(SETTINGS_SIZE).is_some());
        // Escape bricht nur die Aufnahme ab
        click(&mut p, SettingsPane::key_rect(0, SETTINGS_SIZE));
        assert_eq!(
            p.key(Some(Key::Escape), KeyModifiers::default()),
            Action::Redraw
        );
        assert_eq!(p.capture, None);
        // Vorgaben und globale Kürzel
        let [(_, reset), (_, global)] = SettingsPane::shortcut_buttons(SETTINGS_SIZE);
        match click(&mut p, reset) {
            Action::Apply(Change::Shortcuts(b)) => assert_eq!(b, Bindings::default()),
            a => panic!("{a:?}"),
        }
        assert_eq!(click(&mut p, global), Action::Apply(Change::RebindGlobal));
        click(&mut p, SettingsPane::page_rect(3));
        assert!(p.render(SETTINGS_SIZE).is_some());
    }

    #[test]
    fn about_mentions_license_and_cleanroom() {
        let text = about_lines().join("\n");
        assert!(text.contains("GPL-3.0-or-later"));
        assert!(text.to_lowercase().contains("cleanroom"));
        assert_eq!(i18n::lang(), Lang::De);
    }

    /// BUG-080: Die Seite „Über“ zeigt oben das Logo (orange Pixel), auch bei 150 %.
    #[test]
    fn about_shows_logo() {
        let logo = about_logo().expect("Logo entschlüsselbar");
        let r = about_logo_rect(logo);
        assert_eq!((r.w, r.h), (179, 40));
        assert!(r.right() < SETTINGS_SIZE.0 as i32 - 12);
        let mut p = pane();
        p.page = Page::About;
        let s = p.render(SETTINGS_SIZE).unwrap().flattened();
        let orange = |s: &Surface, x: i32, y: i32| {
            s.pixel(x, y)
                .is_some_and(|[b, g, r, a]| a > 200 && r > 200 && g > 70 && g < 140 && b < 80)
        };
        let hits = (r.y..r.bottom())
            .flat_map(|y| (r.x..r.right()).map(move |x| (x, y)))
            .filter(|&(x, y)| orange(&s, x, y))
            .count();
        assert!(hits > 500, "{hits} orange Pixel");
        let mut big = Surface::new_scaled(SETTINGS_SIZE.0, SETTINGS_SIZE.1, 150).unwrap();
        let all = big.bounds();
        let v = jam_render::ImageView::new(logo.width(), logo.height(), logo.data()).unwrap();
        big.draw_image_at(
            &v,
            v.bounds(),
            ABOUT_LOGO_DENSITY,
            r,
            jam_render::FillMode::Stretch,
            &all,
        );
        let big = big.flattened();
        assert_eq!(big.width(), SETTINGS_SIZE.0 * 3 / 2);
        let hits = (r.y * 3 / 2..r.bottom() * 3 / 2)
            .flat_map(|y| (r.x * 3 / 2..r.right() * 3 / 2).map(move |x| (x, y)))
            .filter(|&(x, y)| orange(&big, x, y))
            .count();
        assert!(hits > 1100, "{hits} orange Pixel bei 150 %");
    }

    /// W1: Seite „Bibliothek“: Ordner wählen und entfernen, hinzufügen, Einlesen bzw.
    /// Abbrechen, Bewertungen in Dateien; ohne Bibliothek nur ein Hinweis.
    #[test]
    fn library_page() {
        let mut p = pane();
        assert_eq!(click(&mut p, SettingsPane::page_rect(3)), Action::Redraw);
        assert_eq!(p.page, Page::Library);
        // ohne Bibliothek: nichts zu bedienen
        let [(_, add), (_, remove), (_, scan)] = SettingsPane::lib_buttons(SETTINGS_SIZE);
        assert_eq!(click(&mut p, add), Action::None);
        assert!(p.render(SETTINGS_SIZE).is_some());
        p.model.library = Some(LibraryModel {
            folders: vec![PathBuf::from("/musik/a"), PathBuf::from("/musik/b")],
            count: 1234,
            ..LibraryModel::default()
        });
        assert!(p.render(SETTINGS_SIZE).is_some());
        assert_eq!(click(&mut p, add), Action::Apply(Change::LibraryAdd));
        // Entfernen ohne Auswahl: Hinweis
        assert_eq!(click(&mut p, remove), Action::Redraw);
        assert!(p.message.is_some());
        assert_eq!(
            click(&mut p, SettingsPane::lib_row_rect(1, SETTINGS_SIZE)),
            Action::Redraw
        );
        assert!(p.render(SETTINGS_SIZE).is_some());
        assert_eq!(
            click(&mut p, remove),
            Action::Apply(Change::LibraryRemove(1))
        );
        assert_eq!(click(&mut p, scan), Action::Apply(Change::LibraryRescan));
        p.model.library.as_mut().unwrap().progress.running = true;
        assert_eq!(click(&mut p, scan), Action::Apply(Change::LibraryCancel));
        assert_eq!(
            click(&mut p, SettingsPane::lib_toggle_rect(SETTINGS_SIZE)),
            Action::Apply(Change::LibraryWriteRatings(true))
        );
        // Zustandstexte
        let mut m = p.model.library.clone().unwrap();
        m.progress.searching = true;
        assert_eq!(m.status(), "Suche Dateien …");
        m.progress.searching = false;
        m.progress.done = 3;
        m.progress.total = 10;
        assert_eq!(m.status(), "Lese ein: 3 von 10");
        m.progress = jam_library::Progress {
            errors: 2,
            ..Default::default()
        };
        assert_eq!(
            m.status(),
            "1.234 Titel in der Bibliothek (2 Dateien nicht lesbar)"
        );
        m.progress.cancelled = true;
        assert!(m.status().starts_with("Einlesen abgebrochen"));
        m.progress.importing = true;
        assert_eq!(m.status(), "Bibliothek wird übernommen …");
        m.progress.importing = false;
        assert!(p.render(SETTINGS_SIZE).is_some());
    }
}
