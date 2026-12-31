//! Skin-Oberfläche (Testversion T1/T2): Das Hauptformular `AIMPMainForm` eines Skins erscheint als
//! randloses Fenster, mit angedockten Formularen wie bei `skin-render`. Mit einer Sitzung folgen
//! die Provider live der Wiedergabe (T2, Takt 10 Hz, neu gezeichnet nur bei Änderung). Maus-Eingabe
//! (T3, `ui-behaviour.md`): Knöpfe und Schieberegler lösen über [`Commands`] Aktionen der Sitzung
//! aus; freie Flächen verschieben das Fenster.
//! U3: Menüs ([`menus`]) und Tastenkürzel (Rückfrage 167).

#[path = "addonctl.rs"]
pub mod addonctl;
#[path = "bmctl.rs"]
pub mod bmctl;
#[path = "convctl.rs"]
pub mod convctl;
#[path = "eqwin.rs"]
pub mod eqwin;
#[path = "extractl.rs"]
pub mod extractl;
#[path = "filterctl.rs"]
pub mod filterctl;
#[path = "formwins.rs"]
pub mod formwins;
#[path = "infoctl.rs"]
pub mod infoctl;
#[path = "libctl.rs"]
pub mod libctl;
#[path = "menus.rs"]
pub mod menus;
#[path = "mlwin.rs"]
pub mod mlwin;
#[path = "owneq.rs"]
pub mod owneq;
#[path = "pcctl.rs"]
pub mod pcctl;
#[path = "plclip.rs"]
pub mod plclip;
#[path = "plmanage.rs"]
pub mod plmanage;
#[path = "plmisc.rs"]
pub mod plmisc;
#[path = "qsearch.rs"]
mod qsearch;
#[path = "rbctl.rs"]
pub mod rbctl;
#[path = "schedctl.rs"]
pub mod schedctl;
#[path = "scrobctl.rs"]
pub mod scrobctl;
#[path = "settingsctl.rs"]
pub mod settingsctl;
#[path = "skinforms.rs"]
pub mod skinforms;
#[path = "skinreport.rs"]
pub mod skinreport;
#[path = "smartctl.rs"]
pub mod smartctl;
#[path = "themectl.rs"]
pub mod themectl;
#[path = "tipctl.rs"]
pub mod tipctl;
#[path = "undockwin.rs"]
pub mod undockwin;
#[path = "winlayout.rs"]
pub mod winlayout;
#[path = "winvis.rs"]
pub mod winvis;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use jam_core::PlayerState;
use jam_playlist::Repeat;
use jam_render::window::{
    self, ExtraSpec, Key, KeyModifiers, PointerButton, PointerEvent, PopupEnv, PopupSpec, Reaction,
    WindowContent,
};
use jam_render::Surface;
use jam_session::Session;
use jam_skin_engine::menu::{MenuKey, MenuOutcome, MenuStack};
use jam_skin_engine::{
    ActionHandler, EqualizerValues, Form, ListKey, MenuRequest, Modifiers, MouseButton, PlayStatus,
    PlaybackState, PointerResponse, TrackData, Tracks, VisualInput,
};
use jam_skin_format::migrate::migrate_skin;
use jam_skin_format::{read_skin, Skin};

/// Name des Hauptformulars.
pub const MAIN_FORM: &str = "AIMPMainForm";

/// Takt der Live-Werte (Zeitanzeigen mit 10 Hz).
pub const TICK: Duration = Duration::from_millis(100);

/// Liest eine Skin-Datei und wandelt sie in das ACS5-Modell um (wie `skin-render`). Warnungen
/// der Umwandlung kommen zurück.
pub fn load_skin(data: &[u8]) -> Result<(Skin, Vec<String>), String> {
    // H2: Panik beim Lesen eines fremden Skins → Fehlermeldung „Skin nicht ladbar“
    jam_core::guard_result("Skin lesen", || load_skin_unguarded(data))
}

fn load_skin_unguarded(data: &[u8]) -> Result<(Skin, Vec<String>), String> {
    let loaded = read_skin(data).map_err(|e| e.to_string())?;
    let m = migrate_skin(&loaded.skin).map_err(|e| e.to_string())?;
    let warnings = m.warnings.iter().map(|w| w.to_string()).collect();
    Ok((m.skin, warnings))
}

/// Skin-Datei öffnen (alle Formate: ACS5, ACS4, ACS3 Variante B umgewandelt, ACS3 Variante A
/// über die AIMP2-Stufe 1) und das Hauptformular laden. Fehler nennen Datei und Grund
/// (BUG-012); es gibt keinen Rückfall auf einen anderen Skin.
pub fn open_skin(path: &Path) -> Result<(FormWindow, Vec<String>), String> {
    let shown = path.display().to_string();
    let err = |key: &'static str, e: &dyn std::fmt::Display| {
        crate::i18n::trf(key, &[("skin", &shown), ("error", &e.to_string())])
    };
    let data = std::fs::read(path).map_err(|e| err("msg.skin_unreadable", &e))?;
    let (skin, warnings) = load_skin(&data).map_err(|e| err("msg.skin_unloadable", &e))?;
    let name = skin
        .info
        .as_ref()
        .map(|i| i.name.trim().to_owned())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| {
            path.file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default()
        });
    let title = format!("JAM|Player – {name}");
    let content = jam_core::guard("Skin laden", || FormWindow::load(&skin, MAIN_FORM, title))
        .map_err(|m| err("msg.skin_unloadable", &m))?
        .map_err(|e| err("msg.skin_no_main_form", &e))?;
    Ok((content, warnings))
}

/// Titeldaten eines Playlist-Eintrags (Kopf der Datei, Größe), je Pfad einmal gelesen. Ist
/// die Datei nicht lesbar, gelten die Daten des Eintrags (Titel, Interpret, Dauer).
/// Mausereignis des Fensters an ein Formular.
fn form_pointer(form: &mut Form, event: PointerEvent) -> PointerResponse {
    let button = |b| match b {
        PointerButton::Left => MouseButton::Left,
        PointerButton::Right => MouseButton::Right,
        PointerButton::Middle => MouseButton::Middle,
    };
    match event {
        PointerEvent::Moved(x, y) => form.pointer_move(x, y),
        PointerEvent::Pressed(x, y, b) => form.pointer_down(x, y, button(b)),
        PointerEvent::Released(x, y, b) => form.pointer_up(x, y, button(b)),
        PointerEvent::Left => form.pointer_leave(),
        PointerEvent::DoubleClicked(x, y) => form.pointer_double_click(x, y),
        PointerEvent::Cancel => form.pointer_cancel(),
        PointerEvent::Wheel(x, y, n) => form.wheel(x, y, n),
    }
}

fn entry_track(entry: &jam_playlist::Entry, cache: &mut HashMap<PathBuf, TrackData>) -> TrackData {
    let Some(path) = entry
        .location
        .as_ref()
        .and_then(|l| l.as_path())
        .map(Path::to_path_buf)
    else {
        return TrackData {
            title: entry.title.clone(),
            artist: entry.artist.clone(),
            // Podcast-Folgen (F6c): Album = Titel des Podcasts (Gruppe)
            album: entry.album.clone(),
            date: entry.date.clone(),
            duration_ms: entry.duration.map_or(0, |d| d.as_millis() as u64),
            ..TrackData::default()
        };
    };
    cache
        .entry(path.clone())
        .or_insert_with(|| {
            // nicht verfügbar (X3, `skin-list-controls.md` §3.9): Datei fehlt
            if !path.exists() {
                return TrackData {
                    path: path.clone(),
                    title: entry.title.clone(),
                    artist: entry.artist.clone(),
                    album: entry.album.clone(),
                    album_artist: entry.album_artist.clone(),
                    genre: entry.genre.clone(),
                    date: entry.date.clone(),
                    track_number: entry.track_number,
                    missing: true,
                    ..TrackData::default()
                };
            }
            let size = std::fs::metadata(&path).map_or(0, |m| m.len());
            match jam_audio::FileDecoder::open(&path, jam_core::TrackId(0)) {
                Ok((_, info)) => TrackData::from_core(&info, size, 0),
                Err(_) => TrackData {
                    path: path.clone(),
                    title: entry.title.clone(),
                    artist: entry.artist.clone(),
                    album: entry.album.clone(),
                    album_artist: entry.album_artist.clone(),
                    genre: entry.genre.clone(),
                    date: entry.date.clone(),
                    track_number: entry.track_number,
                    duration_ms: entry.duration.map_or(0, |d| d.as_millis() as u64),
                    file_size: size,
                    ..TrackData::default()
                },
            }
        })
        .clone()
}

/// Zeilen der angezeigten Playlist, zwischengespeichert (H3): neu aufgebaut nur, wenn sich
/// Playlist, ihr Inhalt (Revision) oder die Titeldaten (`gen`) ändern; Radio-Zeilen (hörbarer
/// Sender, Verbindungsaufbau) werden aufgesetzt, Bewertungen nach dem Stand der Bibliothek.
#[derive(Debug, Default)]
pub struct RowCache {
    /// Zähler der Titeldaten; bei jedem Entfernen aus `tracks` erhöhen.
    pub gen: u64,
    key: Option<(jam_playlist::PlaylistId, u64, u64)>,
    base: Tracks,
    patch: Vec<(usize, TrackData)>,
    patched: Tracks,
    rated: Option<(Tracks, u64, Tracks)>,
    /// R4: Hörstand der Podcast-Folgen (Zeilen, Stand, Ergebnis)
    progressed: Option<(Tracks, u64, Tracks)>,
}

impl RowCache {
    /// Titeldaten zu `path` verwerfen (neu lesen).
    pub fn forget(&mut self, tracks: &mut HashMap<PathBuf, TrackData>, path: &Path) {
        if tracks.remove(path).is_some() {
            self.gen += 1;
        }
    }

    /// Bewertungen (W3) eintragen; kopiert die Zeilen nur, wenn sich Zeilen oder Bibliothek
    /// (`generation`) geändert haben.
    pub fn rated(
        &mut self,
        rows: &Tracks,
        generation: u64,
        rating: impl Fn(&Path) -> Option<u8>,
    ) -> Tracks {
        if let Some((src, g, out)) = &self.rated {
            if src.same(rows) && *g == generation {
                return out.clone();
            }
        }
        let mut out = rows.clone();
        let changed: Vec<(usize, Option<u8>)> = rows
            .iter()
            .enumerate()
            .filter_map(|(k, t)| {
                let r = rating(&t.path);
                (r != t.rating).then_some((k, r))
            })
            .collect();
        if !changed.is_empty() {
            let v: &mut Vec<TrackData> = &mut out;
            for (k, r) in changed {
                v[k].rating = r;
            }
        }
        self.rated = Some((rows.clone(), generation, out.clone()));
        out
    }

    /// Hörstand der Podcast-Folgen eintragen (R4); wie [`RowCache::rated`] nur bei
    /// geänderten Zeilen oder geändertem Stand (`generation`).
    pub fn with_progress(
        &mut self,
        rows: &Tracks,
        generation: u64,
        progress: impl Fn(&Path) -> (Option<String>, bool, Option<String>),
    ) -> Tracks {
        if let Some((src, g, out)) = &self.progressed {
            if src.same(rows) && *g == generation {
                return out.clone();
            }
        }
        // S1 (W7): Folgen ohne Bewertung
        // W-2: Folgen mit Erscheinungsdatum und Dauer als Zeile 2
        type Change = (usize, Option<String>, bool, Option<String>);
        let changed: Vec<Change> = rows
            .iter()
            .enumerate()
            .filter_map(|(k, t)| {
                let (p, pod, line) = progress(&t.path);
                (p != t.progress || pod != t.no_rating || line != t.second_line)
                    .then_some((k, p, pod, line))
            })
            .collect();
        let mut out = rows.clone();
        if !changed.is_empty() {
            let v: &mut Vec<TrackData> = &mut out;
            for (k, p, pod, line) in changed {
                v[k].progress = p;
                v[k].no_rating = pod;
                v[k].second_line = line;
            }
        }
        self.progressed = Some((rows.clone(), generation, out.clone()));
        out
    }
}

/// Zeile eines Playlist-Eintrags ohne Laufzeitzustand (Radio: Adresse, keine Dauer).
fn base_row(
    e: &jam_playlist::Entry,
    k: usize,
    tracks: &mut HashMap<PathBuf, TrackData>,
) -> TrackData {
    let mut t = entry_track(e, tracks);
    t.index = k + 1;
    // H5d: deaktiviert (grau gezeichnet)
    t.disabled = e.disabled;
    if let Some(jam_playlist::Location::Url(u)) = &e.location {
        t.stream = true;
        t.duration_ms = 0;
        t.path = PathBuf::from(u);
        if t.title.is_none() {
            t.title = Some(u.clone());
        }
    }
    t
}

/// Wiedergabezustand einer Sitzung für die Provider (`skin-data-providers.md` §11) mit der
/// Playlist (T4). `tracks` merkt sich die Titeldaten je Pfad.
#[cfg(test)]
pub fn playback_state(
    session: &Session,
    tracks: &mut HashMap<PathBuf, TrackData>,
) -> PlaybackState {
    playback_state_cached(session, tracks, &mut RowCache::default())
}

/// Wie [`playback_state`], die Zeilen der Playlist aus `rows` (H3).
pub fn playback_state_cached(
    session: &Session,
    tracks: &mut HashMap<PathBuf, TrackData>,
    rows: &mut RowCache,
) -> PlaybackState {
    let status = match session.state() {
        PlayerState::Stopped => PlayStatus::Stopped,
        PlayerState::Playing => PlayStatus::Playing,
        PlayerState::Paused => PlayStatus::Paused,
    };
    let mut playlist_name = None;
    // Verbindungsaufbau zu einem Sender (Y2, Antwort 273): „Verbinde …“
    let connecting = session.connecting();
    let track = session.now_playing().map(|(item, info)| {
        let list = session.playlists.get(item.playlist);
        playlist_name = list.map(|l| l.name.clone());
        let index = list
            .and_then(|l| l.index_of(item.entry))
            .map_or(0, |i| i + 1);
        let size = tracks
            .get(&info.path)
            .map(|t| t.file_size)
            .unwrap_or_else(|| std::fs::metadata(&info.path).map_or(0, |m| m.len()));
        let mut t = TrackData::from_core(info, size, index);
        t.total = list.map_or(0, |l| l.entries().len());
        // Internetradio (Y1): Titel, Sender und Bitrate aus dem Strom
        if let Some(st) = crate::radio::status_of(info) {
            if t.title.is_none() {
                t.title = session.now_playing_entry().and_then(|e| e.title.clone());
            }
            crate::radio::apply(&mut t, &st);
        }
        // BUG-103: Podcast-Folge (Playlist „Podcasts“) – Titel der Folge, Podcast als
        // Interpret bzw. Album aus dem Eintrag (Datei-Tags bzw. Strom nennen oft nur den Podcast)
        if list.is_some_and(|l| l.name == pcctl::PODCAST_PLAYLIST && l.smart.is_none()) {
            if let Some(e) = session.now_playing_entry() {
                let some = |v: &Option<String>| v.clone().filter(|s| !s.trim().is_empty());
                t.title = some(&e.title).or(t.title.take());
                t.artist = some(&e.artist).or(t.artist.take());
                t.album = some(&e.album).or(t.album.take());
            }
        }
        t
    });
    let track = match connecting {
        Some(c) => Some(TrackData {
            path: session
                .playlists
                .get(c.playlist)
                .and_then(|l| l.entries().iter().find(|e| e.id == c.entry))
                .and_then(|e| match &e.location {
                    Some(jam_playlist::Location::Url(u)) => Some(PathBuf::from(u)),
                    _ => None,
                })
                .unwrap_or_default(),
            title: Some(crate::i18n::tr("radio.connecting").to_owned()),
            stream: true,
            ..TrackData::default()
        }),
        None => track,
    };
    // Playlist: die des hörbaren Titels, sonst die aktive; aktueller Titel auch gestoppt
    let current_item = session
        .now_playing()
        .map(|(i, _)| *i)
        .or(session.nav.current());
    let list_id = shown_playlist(session);
    let mut playlist = Tracks::default();
    let mut playlist_current = None;
    if let Some(list) = list_id.and_then(|id| session.playlists.get(id)) {
        let key = (list.id, list.revision(), rows.gen);
        if rows.key != Some(key) {
            let total = list.entries().len();
            rows.base = list
                .entries()
                .iter()
                .enumerate()
                .map(|(k, e)| TrackData {
                    total,
                    ..base_row(e, k, tracks)
                })
                .collect();
            rows.key = Some(key);
            rows.patch.clear();
            rows.patched = rows.base.clone();
        }
        playlist_current = current_item
            .filter(|c| c.playlist == list.id)
            .and_then(|c| list.index_of(c.entry));
        // Radio-Eintrag (Y1): beim Verbindungsaufbau „Verbinde …“, der hörbare zeigt den
        // ICY-Titel – nur diese Zeilen werden aufgesetzt
        let mut patch: Vec<(usize, TrackData)> = Vec::new();
        let is_url = |k: usize| {
            matches!(
                list.entries()[k].location,
                Some(jam_playlist::Location::Url(_))
            )
        };
        let mut row = |k: usize, f: &dyn Fn(&mut TrackData)| {
            if let Some(p) = patch.iter_mut().find(|p| p.0 == k) {
                f(&mut p.1);
            } else {
                let mut t = rows.base[k].clone();
                f(&mut t);
                patch.push((k, t));
            }
        };
        if let Some(k) = connecting
            .filter(|c| c.playlist == list.id)
            .and_then(|c| list.index_of(c.entry))
            .filter(|&k| is_url(k))
        {
            row(k, &|t| {
                t.title = Some(crate::i18n::tr("radio.connecting").to_owned());
                t.artist = None;
            });
        }
        if let Some((item, info)) = session.now_playing() {
            if item.playlist == list.id {
                if let (Some(k), Some(st)) =
                    (list.index_of(item.entry), crate::radio::status_of(info))
                {
                    if is_url(k) {
                        row(k, &|t| crate::radio::apply(t, &st));
                    }
                }
            }
        }
        if patch != rows.patch {
            rows.patched = if patch.is_empty() {
                rows.base.clone()
            } else {
                let mut v = (*rows.base).clone();
                for (k, t) in &patch {
                    v[*k] = t.clone();
                }
                v.into()
            };
            rows.patch = patch;
        }
        playlist = rows.patched.clone();
    }
    let d = PlaybackState::default();
    let playlist_name = playlist_name
        .or_else(|| {
            let id = session.playlists.active()?;
            Some(session.playlists.get(id)?.name.clone())
        })
        .unwrap_or(d.playlist_name);
    let mode = session.nav.mode();
    let dsp = session.player().dsp();
    let eq = dsp.eq;
    PlaybackState {
        status,
        position_ms: session.position().as_millis() as u64,
        track,
        volume: f64::from(session.player().volume()),
        playlist_name,
        shuffle: mode.shuffle,
        repeat: mode.repeat != Repeat::Off,
        mute: false,
        playlist,
        playlist_current,
        equalizer: Some(EqualizerValues {
            gains_db: eq.gains_db.iter().map(|&v| f64::from(v)).collect(),
            preamp_db: f64::from(eq.preamp_db),
            enabled: eq.enabled,
            preset: eqwin::preset_of(&eq).map(str::to_owned),
        }),
        balance: f64::from(dsp.balance),
        equalizer_window: false,
        // Registerkarten der Playlists (W5)
        playlist_tabs: session
            .playlists
            .all()
            .iter()
            .map(smartctl::tab_name)
            .collect(),
        playlist_tab: list_id
            .and_then(|id| session.playlists.all().iter().position(|p| p.id == id))
            .unwrap_or(0),
        missing_text: crate::i18n::tr("pl.missing").to_owned(),
        // Gruppe der Radio-Einträge (Y6, Antwort 287)
        radio_group: crate::i18n::tr("pl.group.radio").to_owned(),
        // Playlist „Podcasts“ (F6c): Gruppen nach Album (Titel des Podcasts); BUG-106: nach
        // „Sortieren nach Album“ ebenso
        group_by_album: list_id
            .and_then(|id| session.playlists.get(id))
            .is_some_and(|p| {
                p.group_by_album || (p.name == pcctl::PODCAST_PLAYLIST && p.smart.is_none())
            }),
        // BUG-106 (Nachtrag): „Interpret – Album“ nach „Sortieren nach Album“
        album_with_artist: list_id
            .and_then(|id| session.playlists.get(id))
            .is_some_and(|p| p.group_by_album),
        // Stream-Aufnahme (Y3): bei einem hörbaren Radiostrom
        radio_capture: session
            .now_playing()
            .and_then(|(_, i)| crate::radio::capture_of(i)),
        ..PlaybackState::default()
    }
}

/// Aktionen, die JamPlayer an Knöpfen unterstützt (`skin-data-providers-katalog.md`).
pub const ACTIONS: &[&str] = &[
    "acPlayerPlay",
    "acPlayerPause",
    "acPlayerPlayPause",
    "acPlayerStop",
    "acPlayerNextTrack",
    "acPlayerPrevTrack",
    "acPlayerSeekForward",
    "acPlayerSeekBackward",
    "acPlayerVolumeUp",
    "acPlayerVolumeDown",
    "acPlayerVolumeMute",
    "acPlayerShuffle",
    "acPlayerRepeat",
    "acMainExit",
    "acMainMinimize",
    // Zeitplaner (X3): Dialog „Schlaftimer und Wecker“
    "acOptionShutdown",
    // Equalizer (U5): Fenster öffnen/schließen, Ein/Aus
    "EqualizerFrame.Visible",
    "acMainDSPManager",
    "acMainDSPManagerEQ",
    "acEqualizerSwitch",
    "acEqualizerSwitch.State",
    "prvEqualizer.Enabled",
    // Stream-Aufnahme (Y3): ein/aus, Ordner der Datei öffnen
    "acPlayerRadioCapture",
    "acPlayerRadioCapture.RecordingFileName",
    // Y6: nur den laufenden Titel aufnehmen (Antwort 295)
    "acPlayerRadioCaptureSingleTrack",
    // H5c (Antwort 451 Nr. 3): A-B-Wiederholung, Visualisierung, Playlist-Verwaltung,
    // Hinweis zu DSP-Plugins (`extractl`)
    "acPlayerRepeatPartAB",
    "acVisualNext",
    "acVisualPrev",
    "acPlaylistManager",
    "DSPPluginInfo",
];

/// Aktionen des Katalogs, die einen Menübefehl ausführen (F6a; `skin-data-providers-katalog.md`):
/// (Aktion, Befehl in [`FormWindow::run_menu_command`]).
pub const MENU_ACTIONS: &[(&str, &str)] = &[
    ("acOptions", "settings"),
    ("acOptionSkins", "settings"),
    ("acOptionHotkeys", "settings"),
    ("acOptionLangs", "settings"),
    ("acOptionPlugins", "settings"),
    ("acMainStayOnTop", "ontop"),
    ("acUtilsAudioLibrary", "library"),
    ("acMainOpenFiles", "open.files"),
    ("acMainOpenFolder", "open.folder"),
    ("acMainAddFiles", "add.files"),
    ("acMainAddFolder", "add.folder"),
    ("acMainAddURL", "open.url"),
    ("acMainAbout", "about"),
    ("acUtilsAudioConverter", "convert"),
    ("acSendToAudioConverter", "convert"),
    ("acPlaylistDeleteSelected", "remove.selected"),
    ("acPlaylistDeleteNonSelected", "remove.nonselected"),
    ("acPlaylistDeleteDuplicates", "remove.duplicates"),
    ("acPlaylistDeleteNonExists", "remove.missing"),
    ("acPlaylistDeleteAll", "remove.all"),
    ("acPlaylistSortByTitle", "sort.title"),
    ("acPlaylistSortByArtist", "sort.artist"),
    ("acPlaylistSortByFileName", "sort.filename"),
    ("acPlaylistSortByDuration", "sort.duration"),
    ("acPlaylistSortRandomize", "sort.shuffle"),
    ("acPlaylistReverse", "sort.reverse"),
    ("acPlaylistNew", "plm.new"),
    ("acPlaylistRename", "playlist.rename"),
    ("acPlaylistNext", "playlist.next"),
    ("acPlaylistPrev", "playlist.prev"),
    ("acPlaylistPlayFocusedItem", "play"),
    ("acPlaylistOpenFolderWithSelectedFile", "locate"),
    ("acPlayableFileFolder", "locate"),
    ("acPlaylistFocusedItemShowQTE", "info"),
    ("acSearchQuick", "search.quick"),
    ("acSearchAdvanced", "search.advanced"),
    ("acPlayableFileAddBookmark", "bookmark.add"),
    ("acPlaylistAddSelectedToBookmarks", "bookmark.add"),
    ("acPlaylistCopySelectedToClipboard", "pl.copy"),
    ("acMainOpenPlaylist", "plm.import"),
    ("acMainAddPlaylist", "plm.import"),
    ("acPlaylistClose", "playlist.close"),
    ("acPlaylistSave", "playlist.export"),
    ("acUtilsTagEditor", "info"),
    ("acSendToTagEditor", "info"),
    ("acHelp", "about"),
];

/// Menübefehl einer Katalog-Aktion ([`MENU_ACTIONS`]); `<Aktion>.State` bzw. `.Action` wie
/// die Aktion (Umschalter, deren Knopf an den Zustand gebunden ist).
pub fn menu_action(name: &str) -> Option<&'static str> {
    let name = name.trim();
    let base = match name.rsplit_once('.') {
        Some((a, p)) if p.eq_ignore_ascii_case("State") || p.eq_ignore_ascii_case("Action") => a,
        _ => name,
    };
    MENU_ACTIONS
        .iter()
        .find(|(a, _)| a.eq_ignore_ascii_case(base))
        .map(|(_, id)| *id)
}

/// Eigener Name einer Skin-Aktion für Meldungen (BUG-036, F6c: zentrale Tabelle).
pub use crate::actnames::own_action_name;

/// Aktionen, die das Equalizer-Fenster öffnen/schließen (U5, Rückfrage 175).
pub const EQ_WINDOW_ACTIONS: &[&str] = &[
    "EqualizerFrame.Visible",
    "acMainDSPManager",
    "acMainDSPManagerEQ",
];

/// Schieberegler, die JamPlayer unterstützt: (Quelle, Pin).
pub const SLIDERS: &[(&str, &str)] = &[
    ("prvVolume", "Action"),
    ("prvPlayerState", "Action"),
    ("prvBalance", "Action"),
];

/// Spulschritt für `acPlayerSeekForward`/`Backward` (`[Player] SeekInc=5`, Antwort 130 b).
pub const SEEK_STEP: Duration = Duration::from_secs(5);

/// Bildtakt der Spektrumanzeige (`skin-visual.md` §5: 25 Bilder/s).
pub const VIS_TICK: Duration = Duration::from_millis(40);

/// Ohne neue Ausgabedaten seit dieser Zeit gilt die Ausgabe als still (Pause, Leerlauf).
const VIS_STALE: Duration = Duration::from_millis(120);

/// Takt und Puffer der Visualisierung (U4).
#[derive(Default)]
struct VisClock {
    /// Zeitpunkt des letzten Bilds.
    last: Option<Instant>,
    /// Zählerstand des Abgriffs beim letzten Bild und wann er sich zuletzt änderte.
    written: u64,
    seen: Option<Instant>,
    buf: Vec<[f32; 2]>,
}

/// Bildtakt, solange eine Laufschrift läuft (`skin-displays.md` §4.3: 20-ms-Schritte).
pub const MARQUEE_TICK: Duration = Duration::from_millis(20);

/// Auftrag aus der Oberfläche an die Sitzung.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// Aktion (Name aus [`ACTIONS`]).
    Action(String),
    /// Schieberegler (Quelle, Wert 0…1).
    Slider(String, f64),
    /// Eintrag der angezeigten Playlist abspielen (0-basiert; Doppelklick, T4).
    PlayEntry(usize),
    /// Einträge der angezeigten Playlist entfernen (0-basiert, aufsteigend; Entf, U2).
    RemoveEntries(Vec<usize>),
    /// Einträge vor die Stelle `to` verschieben (Ziehen, U2).
    MoveEntries(Vec<usize>, usize),
    /// Bewertung (0…5) der Datei einer Quelle (`prvPlayingFileInfo`, `prvQFI`; `Rating`, W3).
    Rate(String, u8),
    /// Bewertung (0…5) von Einträgen der angezeigten Playlist (0-basiert; `ItemMarks`, W3).
    RateEntries(Vec<usize>, u8),
    /// Playlist Nr. k zeigen (Klick auf ihre Registerkarte, W5).
    SelectTab(usize),
    /// Registerkarte von Stelle `from` nach `to` ziehen (X2).
    MoveTab(usize, usize),
    /// Einträge der angezeigten Playlist auf Registerkarte k gezogen; `true` = kopieren
    /// (F6a, BUG-032).
    DropOnTab(usize, Vec<usize>, bool),
    /// Pin eines Elements in einem anderen Fenster schreiben (Quelle, Pin, Wert; H5c,
    /// Antwort 451 Nr. 1).
    SetPin(String, String, jam_skin_engine::ExprValue),
    /// BUG-135: Skript `ApplySkin(Name)` – installierten Skin suchen und wechseln.
    ApplySkin(String),
}

/// Ergebnis `b` in `a` übernehmen (F6a: Menübefehle aus Aktionen).
pub fn merge_reaction(a: &mut Reaction, b: Reaction) {
    a.redraw |= b.redraw;
    a.start_drag |= b.start_drag;
    a.close |= b.close;
    a.minimize |= b.minimize;
    a.maximize |= b.maximize;
    a.raise |= b.raise;
    a.move_by = b.move_by.or(a.move_by);
    a.on_top = b.on_top.or(a.on_top);
    a.resize = b.resize.or(a.resize);
    a.drag_extra = b.drag_extra.or(a.drag_extra);
    a.visible = b.visible.or(a.visible);
}

/// Playlist, die das Fenster zeigt: die aktive (Playlist-Liste, U3), sonst die des aktuellen
/// Titels.
pub fn shown_playlist(session: &Session) -> Option<jam_playlist::PlaylistId> {
    session.playlists.active().or_else(|| {
        session
            .now_playing()
            .map(|(i, _)| *i)
            .or(session.nav.current())
            .map(|i| i.playlist)
    })
}

/// Startwert für Zufallsfolgen (Zeit und Prozess).
pub fn seed_now() -> u64 {
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(1);
    (t ^ u64::from(std::process::id())) | 1
}

/// Takt, solange ein Menü offen ist oder eine Dateiauswahl läuft (U3).
pub const MENU_TICK: Duration = Duration::from_millis(50);

/// Warteschlange der Aufträge: Die Engine ruft die Aktions-Schnittstelle auf, das Fenster
/// arbeitet die Aufträge danach mit der Sitzung ab (die Sitzung bleibt im Fenster-Thread).
/// Unbekannte Aktionen werden ignoriert und je Name einmal gemeldet.
#[derive(Debug, Default)]
pub struct Commands {
    queue: Mutex<Vec<Command>>,
    unknown: Mutex<HashSet<String>>,
}

impl Commands {
    fn push(&self, c: Command) {
        self.queue.lock().unwrap_or_else(|e| e.into_inner()).push(c);
    }

    /// Wartende Aufträge entnehmen.
    pub fn take(&self) -> Vec<Command> {
        std::mem::take(&mut *self.queue.lock().unwrap_or_else(|e| e.into_inner()))
    }

    /// Bisher gemeldete unbekannte Aktionen.
    #[cfg(test)]
    pub fn unknown(&self) -> Vec<String> {
        let mut v: Vec<String> = self
            .unknown
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .cloned()
            .collect();
        v.sort();
        v
    }

    /// Druck auf einen gesperrten Knopf: je Aktion einmal melden (F6b).
    fn report_unavailable(&self, name: &str) {
        let new = self
            .unknown
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(format!("gesperrt:{name}"));
        if new {
            eprintln!("Hinweis: Aktion „{name}“ ist gerade nicht verfügbar");
        }
    }

    fn report_unknown(&self, what: String) {
        let new = self
            .unknown
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(what.clone());
        if new {
            eprintln!("Hinweis: {what} wird noch nicht unterstützt (ignoriert)");
        }
    }
}

/// Aktions-Schnittstelle der Engine für ein Fenster.
#[derive(Debug, Clone)]
struct Handler(Arc<Commands>);

impl ActionHandler for Handler {
    fn execute(&self, name: &str) -> bool {
        let name = name.trim();
        // H5c: eigene Namen `cmd.…` wie `ac…` (Berichte nennen die eigenen Namen)
        let own;
        let name = match name.get(..4).filter(|p| p.eq_ignore_ascii_case("cmd.")) {
            Some(_) => {
                own = format!("ac{}", &name[4..]);
                own.as_str()
            }
            None => name,
        };
        // H5d: `TrayControl.PinChildren` wie „Immer im Vordergrund“ der Tray-Steuerung
        // [UNBESTÄTIGT, Rückfrage 477]
        if name.eq_ignore_ascii_case("TrayControl.PinChildren")
            || name.eq_ignore_ascii_case("TrayControlFlow.PinChildren")
        {
            self.0
                .push(Command::Action("TrayControl.StayOnTop".to_owned()));
            return true;
        }
        // H5c: Knopf an `prvVolume` schaltet stumm [UNBESTÄTIGT, Rückfrage 458]
        if name.eq_ignore_ascii_case("prvVolume") || name.eq_ignore_ascii_case("prvVolume.Action") {
            self.0
                .push(Command::Action("acPlayerVolumeMute".to_owned()));
            return true;
        }
        match ACTIONS
            .iter()
            .chain(formwins::FORM_ACTIONS)
            .chain(mlwin::ML_ACTIONS)
            .find(|a| a.eq_ignore_ascii_case(name))
        {
            Some(a) => {
                self.0.push(Command::Action((*a).to_owned()));
                true
            }
            None => {
                if menu_action(name).is_some() {
                    self.0.push(Command::Action(name.to_owned()));
                    return true;
                }
                // `<Formular>.Minimize` (Titelleiste, BUG-036): Fenster minimieren;
                // `.Maximize` (H5c, Antwort 451 Nr. 1): maximieren bzw. zurück
                if let Some((_, pin)) = name.rsplit_once('.') {
                    if pin.eq_ignore_ascii_case("Minimize") {
                        self.0.push(Command::Action("acMainMinimize".to_owned()));
                        return true;
                    }
                    if pin.eq_ignore_ascii_case("Maximize") {
                        self.0.push(Command::Action("acMainMaximize".to_owned()));
                        return true;
                    }
                }
                // BUG-119: Klick ins Suchfeld des Baums bzw. der Playlist
                // (`<Liste>.QuickSearch`; `MLTable.QuickSearch` steht in `ML_ACTIONS`)
                if let Some((list, pin)) = name.rsplit_once('.') {
                    let canonical = match jam_skin_engine::SearchTarget::of_list(list) {
                        Some(jam_skin_engine::SearchTarget::Tree) => "MLGroupingTree.QuickSearch",
                        Some(jam_skin_engine::SearchTarget::Playlist) => "Playlist.QuickSearch",
                        _ => "",
                    };
                    if !canonical.is_empty() && pin.trim().eq_ignore_ascii_case("QuickSearch") {
                        self.0.push(Command::Action(canonical.to_owned()));
                        return true;
                    }
                }
                // H5d: `<Formular>.Visible`/`.Pin` als Fensterbefehl (ACS4, `winvis`)
                if winvis::is_window_command(name) {
                    self.0.push(Command::Action(name.to_owned()));
                    return true;
                }
                // Bewertung des laufenden Titels (`acPlayableFileSetMark0` … `5`)
                if let Some(n) = name
                    .get(..21)
                    .filter(|p| p.eq_ignore_ascii_case("acPlayableFileSetMark"))
                    .and_then(|_| name[21..].parse::<u8>().ok())
                    .filter(|n| *n <= 5)
                {
                    self.0
                        .push(Command::Rate("prvPlayingFileInfo".to_owned(), n));
                    return true;
                }
                self.0
                    .report_unknown(format!("Aktion „{}“", own_action_name(name)));
                false
            }
        }
    }

    fn apply_skin(&self, name: &str) -> bool {
        self.0.push(Command::ApplySkin(name.to_owned()));
        true
    }

    fn open_url(&self, url: &str) -> bool {
        // BUG-127: Verweis `[url=…]` in einer Textanzeige des Skins
        if url.starts_with("http://") || url.starts_with("https://") {
            menus::open_url(url);
            return true;
        }
        false
    }

    fn unknown_menu(&self, name: &str) {
        self.0.report_unknown(format!("Menü „{name}“"));
    }

    fn set_pin(&self, source: &str, pin: &str, value: &jam_skin_engine::ExprValue) -> bool {
        // das Fenster mit dem Element sucht `FormWindow::write_pin_anywhere`
        self.0.push(Command::SetPin(
            source.trim().to_owned(),
            pin.trim().to_owned(),
            value.clone(),
        ));
        true
    }

    fn unavailable_pressed(&self, name: &str) {
        self.0.report_unavailable(&own_action_name(name.trim()));
    }

    fn no_effect(&self, element: &str) {
        self.0
            .report_unknown(format!("Knopf „{element}“ ohne Aktion"));
    }

    fn set_slider(&self, source: &str, pin: &str, value: f64) -> bool {
        // Equalizer (U5): Bänder und Vorverstärkung als „prvEqualizer.<Pin>“
        if source.trim().eq_ignore_ascii_case("prvEqualizer") {
            let mut probe = jam_dsp::DspSettings::default();
            if eqwin::eq_slider(&mut probe, pin, 0.5) {
                let pin = pin.trim();
                self.0
                    .push(Command::Slider(format!("prvEqualizer.{pin}"), value));
                return true;
            }
        }
        match SLIDERS.iter().find(|(s, p)| {
            s.eq_ignore_ascii_case(source.trim()) && p.eq_ignore_ascii_case(pin.trim())
        }) {
            Some((s, _)) => {
                self.0.push(Command::Slider((*s).to_owned(), value));
                true
            }
            None => {
                self.0
                    .report_unknown(format!("Schieberegler „{source}.{pin}“"));
                false
            }
        }
    }

    fn play_entry(&self, index: usize) -> bool {
        self.0.push(Command::PlayEntry(index));
        true
    }

    fn remove_entries(&self, indices: &[usize]) -> bool {
        self.0.push(Command::RemoveEntries(indices.to_vec()));
        true
    }

    fn set_rating(&self, source: &str, value: u8) -> bool {
        let source = source.trim();
        match ["prvPlayingFileInfo", "prvQFI"]
            .iter()
            .find(|s| s.eq_ignore_ascii_case(source))
        {
            Some(s) => {
                self.0.push(Command::Rate((*s).to_owned(), value));
                true
            }
            None => {
                self.0.report_unknown(format!("Bewertung „{source}“"));
                false
            }
        }
    }

    fn rate_entries(&self, indices: &[usize], value: u8) -> bool {
        self.0.push(Command::RateEntries(indices.to_vec(), value));
        true
    }

    fn move_entries(&self, indices: &[usize], to: usize) -> bool {
        self.0.push(Command::MoveEntries(indices.to_vec(), to));
        true
    }

    fn select_tab(&self, source: &str, pin: &str, index: usize) -> bool {
        let ok = source.trim().eq_ignore_ascii_case("prvPlaylistManager")
            && pin.trim().eq_ignore_ascii_case("Action");
        if ok {
            self.0.push(Command::SelectTab(index));
        }
        ok
    }

    fn move_tab(&self, source: &str, pin: &str, from: usize, to: usize) -> bool {
        let ok = source.trim().eq_ignore_ascii_case("prvPlaylistManager")
            && pin.trim().eq_ignore_ascii_case("Action");
        if ok {
            self.0.push(Command::MoveTab(from, to));
        }
        ok
    }

    fn drop_on_tab(
        &self,
        source: &str,
        pin: &str,
        tab: usize,
        entries: &[usize],
        copy: bool,
    ) -> bool {
        let ok = source.trim().eq_ignore_ascii_case("prvPlaylistManager")
            && pin.trim().eq_ignore_ascii_case("Action")
            && !entries.is_empty();
        if ok {
            self.0.push(Command::DropOnTab(tab, entries.to_vec(), copy));
        }
        ok
    }
}

/// Laufende Sitzung hinter einem Fenster.
struct Live {
    session: Session,
    tracks: HashMap<PathBuf, TrackData>,
    /// Zeilen der angezeigten Playlist (H3).
    rows: RowCache,
    /// Lautstärke vor dem Stummschalten (`acPlayerVolumeMute`).
    muted: Option<f32>,
    /// Lautstärkeschritt (Einstellung, V5)
    volume_step: f64,
}

/// Öffnet bei Bedarf eine Sitzung (Audiogerät), z. B. beim ersten Drag & Drop (T5).
pub type SessionOpener = Box<dyn FnMut() -> Result<Session, String>>;

/// Sichern beim Beenden und bei einer Panik im Oberflächen-Thread (Antwort 437): Sitzung
/// (Playlists), Skin, Fenster und Einstellungen; atomar geschrieben.
/// Letztes Argument: Notfall (Panik) – dann bleibt die vorige Fassung als `.bak` (Antwort 443).
pub type SaveFn = std::rc::Rc<dyn Fn(Option<&Session>, &Path, &Windows, bool)>;

/// Einmaliges Sichern bei einer Panik (siehe [`FormWindow::set_emergency_save`]).
type EmergencySave = Box<dyn FnOnce(&FormWindow)>;

/// Hängt Einträge an die angezeigte Playlist an; ohne Playlist entsteht `Default` (aktiv).
/// Liefert die Anzahl der neuen Einträge. Die Wiedergabe ändert sich nicht [Festlegung T5,
/// Rückfrage 135].
pub fn append_entries(session: &mut Session, entries: Vec<jam_playlist::Entry>) -> usize {
    if entries.is_empty() {
        return 0;
    }
    let id = match shown_playlist(session) {
        Some(id) => id,
        None => {
            let id = session.playlists.create("Default");
            let _ = session.playlists.set_active(id);
            id
        }
    };
    match session.playlists.get_mut(id) {
        Ok(list) => list.add(entries).map_or(0, |ids| ids.len()),
        Err(_) => 0,
    }
}

/// Inhalt eines Formularfensters.
pub struct FormWindow {
    /// Öffnet eine Sitzung, wenn noch keine verbunden ist (Drag & Drop).
    opener: Option<SessionOpener>,
    /// Sichern bei einer Panik (Antwort 437); wird einmal ausgeführt.
    emergency: Option<EmergencySave>,
    form: Form,
    title: String,
    live: Option<Live>,
    /// Zuletzt angewandter Zustand.
    state: PlaybackState,
    /// Aufträge aus Knöpfen und Schiebereglern.
    commands: Arc<Commands>,
    /// Beginn des laufenden Titels für die Laufschrift (`skin-displays.md` §4.3); `None` =
    /// gestoppt.
    marquee_start: Option<Instant>,
    /// Laden des Formulars: Nullpunkt des Zeittakts (Timer, Animatoren; T6).
    loaded: Instant,
    /// MPRIS und Übergabe einer zweiten Instanz (U1).
    desktop: Option<crate::desktop::Desktop>,
    /// Umschalt/Strg (U2).
    modifiers: KeyModifiers,
    /// Offene Menüs (U3).
    menu: Option<MenuStack>,
    /// Gewünschtes Menü, geöffnet bei der nächsten Abfrage der Menüfenster; `true` = aus dem
    /// Equalizer-Fenster (Lage relativ zu ihm).
    menu_request: Option<(MenuRequest, Option<u64>)>,
    /// Fenster, aus dem das offene Menü kam (`None` = Hauptfenster; Wayland-Popups, V6).
    menu_parent: Option<u64>,
    /// Testzugang (V6): Kontextmenü an dieser Stelle des Hauptfensters öffnen, sobald es
    /// gezeichnet ist (`JAMPLAYER_TEST_MENU=x,y`; ohne Eingabegerät unter weston).
    test_menu: Option<(i32, i32)>,
    /// BUG-091: Testzugang – Menübefehl nach dem ersten Bild (`JAMPLAYER_TEST_COMMAND`,
    /// z. B. `about` oder `settings.about`; ohne Eingabegerät unter weston). BUG-099: mehrere
    /// durch `;` getrennt, je Takt einer; `click:x,y` klickt ins Hauptfenster (logisch),
    /// `wait` tut nichts, `sleep:ms` wartet (BUG-113). Die Reaktion (z. B. Größenänderung)
    /// geht an die Fensterschicht.
    test_command: Option<String>,
    /// Testzugang: nächster Befehl erst ab diesem Zeitpunkt (`sleep:ms`)
    test_wait: Option<Instant>,
    /// Hauptfenster schon einmal gezeichnet.
    rendered: bool,
    /// Immer im Vordergrund.
    on_top: bool,
    /// Laufender Skin (Menü „Skins“, Speichern).
    skin_path: Option<PathBuf>,
    /// Skin-Ordner (Menü „Skins“).
    skins_dir: Option<PathBuf>,
    /// H5d: weitere Skin-Ordner (bisheriger Ort)
    extra_skin_dirs: Vec<PathBuf>,
    /// Laufende Dateiauswahl.
    chooser: Option<menus::ChooserRx>,
    /// Spektrumanzeige (U4).
    vis: VisClock,
    /// Equalizer-Fenster des Skins (U5).
    eq: Option<eqwin::EqPane>,
    /// S8 (BUG-066): eigenes Equalizer-Fenster, wenn der Skin keines hat.
    own_eq: owneq::OwnEq,
    /// Zuletzt gezeichnete Größe des Hauptfensters.
    size: (u32, u32),
    /// Ablösbares eingebettetes Formular (U6).
    pl: Option<winlayout::PlPane>,
    /// Lage des Hauptfensters (Bildschirm), soweit bekannt (U6).
    main_pos: Option<(i32, i32)>,
    /// D2: gespeicherter Faktor, Lage in Gerätepixeln und logische Lage des Hauptfensters;
    /// bis zur ersten Lagemeldung (dann werden die übrigen Lagen mitverschoben).
    scale_restore: Option<ScaleRestore>,
    /// Fensterlagen steuerbar (X11, U6).
    positions: bool,
    /// D0a: Druck auf den Kopf (Reiter) bzw. eine freie Fläche des eingebetteten Formulars;
    /// verlässt die Maus mit gedrückter Taste das Hauptfenster, wird abgedockt.
    detach_press: Option<(i32, i32)>,
    /// BUG-083: abgelöste Playlist bündig an ihre Andockseite gezogen – im nächsten Takt
    /// andocken
    redock_pending: bool,
    /// Durchsichtiger Rand des letzten Bilds des Hauptfensters (U6).
    insets: jam_render::dock::Insets,
    /// Gespeicherte Größe des Hauptfensters (Start, U6).
    saved_size: Option<(u32, u32)>,
    /// R2c (BUG-058): Die Höhe des Hauptfensters folgt den Dock-Bereichen (auf-/zuklappen,
    /// ab-/andocken, Zustand je Skin): Skin aus ACS4 umgewandelt (bzw. `CompatibilityMode` 4)
    /// oder `.jamps` (`jamps-format.md` v0.3 §6, Rückfrage 521).
    fold_docks: bool,
    /// R2c (BUG-058): gemerkter Zustand der ACS4-Skins (aus dem Fensterzustand).
    skin_frames: std::collections::BTreeMap<String, jam_session::state::SkinFrames>,
    /// BUG-112 (§3d): Positionen der Zähler je Skin (Farbschema …; Schlüssel wie `skin_frames`).
    skin_counters: themectl::SkinCounters,
    /// BUG-115: eigene Fenster je Skin
    skin_windows: skinforms::SkinWindows,
    /// R2c (BUG-058): Platz der eingeklappten Formulare (Name klein → Breite, Höhe).
    folds: std::collections::HashMap<String, (u32, u32)>,
    /// Alle Fenster versteckt (Infobereich, V1).
    hidden: bool,
    /// Schließen versteckt die Fenster im Infobereich (Einstellung, V1).
    close_to_tray: bool,
    /// Dateiinfo-Fenster (V2).
    info: Option<crate::infowin::InfoPane>,
    /// Infobox, Schnellinfo, Tray-Steuerung (V3)
    forms: formwins::Panes,
    /// Text der Schnellsuche mit Schreibmarke (V4)
    search: crate::textedit::TextEdit,
    /// Ablage für Strg+C/X/V in der Schnellsuche (V4)
    search_clip: jam_desktop::clipboard::Clipboard,
    /// Ablage der Playlist (Strg+C/X/V, F6a BUG-032)
    pl_clip: plclip::PlClip,
    /// Lokale Tastenkürzel (V5)
    bindings: crate::keys::Bindings,
    /// Einstellungen aus `settings.json` (V5)
    settings: jam_session::settings::Settings,
    /// Ort von `settings.json`; `None` = nicht speichern (V5)
    settings_path: Option<PathBuf>,
    /// Dialog „Einstellungen“ (V5)
    prefs: Option<crate::settingswin::SettingsPane>,
    /// Intelligente Playlists und ihr Dialog (W5)
    smart: smartctl::SmartState,
    /// Playlists verwalten: Dialog „Umbenennen“, Export/Import (X2)
    plm: plmanage::PlState,
    /// Schlaftimer, Wecker, Meldungsfenster (X3)
    sched: schedctl::SchedState,
    /// Konverter (X4)
    conv: convctl::ConvState,
    /// Radio-Browser (Y3b)
    rb: rbctl::RbState,
    /// Scrobbling (Y4)
    scrob: scrobctl::ScrobState,
    /// Podcasts (Y5)
    pc: pcctl::PcState,
    /// Kurzinfos an Knöpfen (F6c)
    tips: tipctl::TipState,
    /// „Immer im Vordergrund“ beim nächsten Takt anwenden (Start, V5)
    pending_on_top: Option<bool>,
    /// BUG-137: Größe des Hauptfensters nach Ab-/Andocken per Skript (beim nächsten Takt)
    pending_resize: Option<(u32, u32)>,
    /// BUG-142: Layout per Skript geändert (Zähler, Ab-/Andocken) – beim nächsten Takt prüfen,
    /// ob das Fenster kleiner als die neue Mindestgröße ist
    min_check: bool,
    /// BUG-142 (Antwort 578): Größe des Hauptfensters laut Fenstersystem (`None` ohne
    /// Fensterschicht, etwa in Tests: dann gilt die zuletzt gezeichnete Größe)
    confirmed_size: Option<(u32, u32)>,
    /// BUG-142: angeforderte Größe, noch nicht bestätigt (Größe, Takte seit der Anforderung)
    resize_wait: Option<((u32, u32), u32)>,
    /// BUG-137 Teil 2: Fenster der per Skript abgedockten Formulare (außer der Playlist)
    undock_wins: Vec<undockwin::UndockWin>,
    /// Musikbibliothek (W1)
    library: Option<Arc<jam_library::LibraryService>>,
    /// Zählt Wiedergaben für die Bibliothek (W1)
    plays: jam_library::PlayTracker,
    /// A-B-Wiederholung (H5c)
    ab: extractl::AbRepeat,
    /// Wartende Entscheidung beim Installieren eines Add-on-Pakets (H5c)
    addon_pending: Option<addonctl::AddonPending>,
    /// Cover (W3), geteilt mit MPRIS
    covers: Arc<Mutex<crate::covers::CoverStore>>,
}

impl FormWindow {
    /// Lädt das Formular `name` aus einem (umgewandelten) Skin. `title` ist der Fenstertitel.
    pub fn load(skin: &Skin, name: &str, title: String) -> Result<Self, String> {
        // H5b: ein Lader für Haupt- und Nebenformulare (Hauptformular nur einmal berechnet)
        let mut loader = jam_skin_engine::FormLoader::new(skin);
        let mut form = loader.load(name).map_err(|e| e.to_string())?;
        let commands = Arc::new(Commands::default());
        form.set_action_handler(Arc::new(Handler(commands.clone())));
        let eq = eqwin::load_pane(&mut loader, &form, Arc::new(Handler(commands.clone())));
        let forms = formwins::Panes::load(&mut loader, &form, Arc::new(Handler(commands.clone())));
        let size = form.initial_size();
        let pl = winlayout::pane_of(&form);
        Ok(FormWindow {
            opener: None,
            emergency: None,
            form,
            title,
            live: None,
            state: PlaybackState::default(),
            commands,
            marquee_start: None,
            loaded: Instant::now(),
            desktop: None,
            modifiers: KeyModifiers::default(),
            menu: None,
            menu_request: None,
            menu_parent: None,
            test_menu: test_menu_from_env(),
            test_command: std::env::var(TEST_COMMAND_ENV)
                .ok()
                .filter(|v| !v.is_empty()),
            test_wait: None,
            rendered: false,
            on_top: false,
            skin_path: None,
            skins_dir: None,
            extra_skin_dirs: Vec::new(),
            chooser: None,
            vis: VisClock::default(),
            eq,
            own_eq: owneq::OwnEq::default(),
            size,
            pl,
            main_pos: None,
            scale_restore: None,
            positions: false,
            detach_press: None,
            redock_pending: false,
            insets: jam_render::dock::Insets::default(),
            saved_size: None,
            // Formatgrenze (`skin-kompatibilitaet.md` §1): bewusst nach Format – R2c (BUG-058,
            // Rückfragen 499–501) für Skins aus ACS4 (`compatibility_mode` 4, gesetzt von der
            // Umwandlung) und `jamps-format.md` §6; widerspricht K2 (BlissLite, Rückfrage 560)
            fold_docks: skin.compatibility_mode == Some(4)
                || matches!(skin.format, jam_skin_format::ContainerFormat::Jamps { .. }),
            skin_frames: Default::default(),
            skin_counters: Default::default(),
            skin_windows: Default::default(),
            folds: Default::default(),
            hidden: false,
            close_to_tray: false,
            info: None,
            forms,
            search: crate::textedit::TextEdit::default(),
            search_clip: jam_desktop::clipboard::Clipboard::default(),
            pl_clip: plclip::PlClip::default(),
            bindings: crate::keys::Bindings::default(),
            settings: jam_session::settings::Settings::default(),
            settings_path: None,
            prefs: None,
            smart: smartctl::SmartState::default(),
            plm: plmanage::PlState::default(),
            sched: schedctl::SchedState::default(),
            conv: convctl::ConvState::default(),
            rb: rbctl::RbState::default(),
            scrob: scrobctl::ScrobState::default(),
            pc: pcctl::PcState::default(),
            tips: tipctl::TipState::default(),
            pending_on_top: None,
            pending_resize: None,
            min_check: false,
            confirmed_size: None,
            resize_wait: None,
            undock_wins: Vec::new(),
            library: None,
            covers: Arc::default(),
            plays: jam_library::PlayTracker::default(),
            ab: extractl::AbRepeat::default(),
            addon_pending: None,
        }
        .with_shared_element_names(skin))
    }

    /// BUG-129: Elementnamen aller Formulare des Skins an jedes Formular (für `FindObject`
    /// aus Skripten der Schema-Provider über Fenstergrenzen). Rest (K11): auch Layout-Elemente
    /// und Formulare, die nicht geladen sind ([`jam_skin_engine::skin_element_names`]).
    fn with_shared_element_names(mut self, skin: &Skin) -> Self {
        let mut names = jam_skin_engine::skin_element_names(skin);
        names.extend(
            self.form
                .element_names()
                .into_iter()
                .map(|n| n.to_ascii_lowercase()),
        );
        if let Some(e) = &self.eq {
            names.extend(
                e.form
                    .element_names()
                    .into_iter()
                    .map(|n| n.to_ascii_lowercase()),
            );
        }
        for p in self.forms.forms_mut() {
            names.extend(
                p.form
                    .element_names()
                    .into_iter()
                    .map(|n| n.to_ascii_lowercase()),
            );
        }
        let names = Arc::new(names);
        self.form.set_foreign_elements(names.clone());
        if let Some(e) = self.eq.as_mut() {
            e.form.set_foreign_elements(names.clone());
        }
        for p in self.forms.forms_mut() {
            p.form.set_foreign_elements(names.clone());
        }
        self
    }

    /// Schreibt den Pin `source.pin` des Elements im ersten Fenster, das es hat (Haupt-,
    /// Equalizer-, Infobox-, Schnellinfo- und Tray-Formular; H5c, Antwort 451 Nr. 1).
    /// Liefert, ob es eines gab.
    fn write_pin_anywhere(
        &mut self,
        source: &str,
        pin: &str,
        value: &jam_skin_engine::ExprValue,
    ) -> bool {
        if self.form.write_pin(source, pin, value) {
            return true;
        }
        if let Some(e) = self.eq.as_mut() {
            if e.form.write_pin(source, pin, value) {
                e.generation += 1;
                return true;
            }
        }
        for p in [
            self.forms.infobox.as_mut(),
            self.forms.qfi.as_mut(),
            self.forms.tray.as_mut(),
        ]
        .into_iter()
        .flatten()
        {
            if p.form.write_pin(source, pin, value) {
                p.generation += 1;
                return true;
            }
        }
        self.commands
            .report_unknown(format!("Element „{source}“ (Pin {pin})"));
        false
    }

    /// Spektrumanzeigen: braucht das Formular den 25-Hz-Takt? Nur bei Wiedergabe oder solange
    /// noch Säulen fallen (im Stillstand kein Takt, `skin-visual.md` §6).
    fn visual_running(&self) -> bool {
        self.live.is_some()
            && self.has_visual_forms()
            && (self.state.status != PlayStatus::Stopped || self.visual_active())
    }

    /// Klick auf eine `VisualDisplay` (V4): Darstellung in allen Formularen gleich; sie wird
    /// mit der Sitzung gespeichert.
    fn visual_mode_changed(&mut self, mode: Option<jam_skin_engine::VisualMode>) {
        if let Some(m) = mode {
            self.form.set_visual_mode(m);
            if let Some(p) = self.pl.as_mut() {
                p.generation += 1;
            }
        }
    }

    /// Braucht ein Formular Daten der Ausgabe (Spektrum, Pegel; V3: auch Tray-Steuerung)?
    fn has_visual_forms(&self) -> bool {
        self.form.has_visual() || self.tray_has_gauges()
    }

    /// Zeigt eine Anzeige noch etwas (fallende Säulen bzw. Pegel)?
    fn visual_active(&self) -> bool {
        self.form.visual_active()
            || self
                .forms
                .tray
                .as_ref()
                .is_some_and(|p| p.open && p.form.visual_active())
    }

    /// Ein Bild der Spektrumanzeigen (höchstens alle 40 ms); `true` bei Änderung.
    fn visual_tick(&mut self) -> bool {
        if self.live.is_none() || !self.has_visual_forms() {
            return false;
        }
        let now = Instant::now();
        if self.state.status == PlayStatus::Stopped {
            self.vis.last = None;
            if !self.visual_active() {
                return false;
            }
            let input = VisualInput {
                frames: None,
                sample_rate: 0,
                stopped: true,
            };
            let a = self.form.visual_step(&input);
            return self.tray_visual_step(&input) || a;
        }
        let Some(live) = self.live.as_ref() else {
            return false;
        };
        let v = &mut self.vis;
        // fällige Bilder seit dem letzten (Takt bleibt gleichmäßig, höchstens 3 nachholen)
        let steps = match v.last {
            None => 1,
            Some(t) => {
                let due = (now.duration_since(t).as_millis() / VIS_TICK.as_millis()) as u32;
                if due == 0 {
                    return false;
                }
                due
            }
        };
        v.last = match v.last {
            Some(t) if steps <= 3 => Some(t + VIS_TICK * steps),
            _ => Some(now),
        };
        let player = live.session.player();
        let written = player
            .visual()
            .latest(jam_skin_engine::visual::FFT_SIZE, &mut v.buf);
        // nur Daten, die seit dem letzten Bild (bzw. vor kurzem) kamen; alte Reste nach Pause
        // oder Stopp zählen nicht
        if written != v.written {
            v.written = written;
            v.seen = Some(now);
        }
        let fresh = v.seen.is_some_and(|t| now.duration_since(t) < VIS_STALE);
        let input = VisualInput {
            frames: fresh.then_some(v.buf.as_slice()),
            sample_rate: player.output_spec().sample_rate,
            stopped: false,
        };
        let mut changed = false;
        let tray = self.forms.tray.as_mut().filter(|p| p.open);
        let mut tray_changed = false;
        for _ in 0..steps.min(3) {
            changed |= self.form.visual_step(&input);
        }
        if let Some(p) = tray {
            for _ in 0..steps.min(3) {
                tray_changed |= p.form.visual_step(&input);
            }
            if tray_changed {
                p.generation += 1;
            }
        }
        changed || tray_changed
    }

    /// Laufender Skin und Skin-Ordner (Menü „Skins“, U3; H5d: Ziel von „Skin installieren“).
    pub fn set_skin(&mut self, path: &Path, dir: Option<PathBuf>) {
        self.skin_path = Some(path.to_path_buf());
        self.skins_dir = dir;
    }

    /// H5d: weitere Skin-Ordner (nach dem Skin-Ordner gelistet; gleicher Name: der frühere).
    pub fn set_extra_skin_dirs(&mut self, dirs: Vec<PathBuf>) {
        self.extra_skin_dirs = dirs;
    }

    /// BUG-135: `ApplySkin(Name)` aus einem Skript: Skin in allen Skin-Ordnern suchen
    /// ([`crate::start::find_skin_by_name`]) und wechseln; nicht installiert → Hinweis. Liefert,
    /// ob gewechselt wurde.
    fn apply_skin_named(&mut self, name: &str, r: &mut Reaction) -> bool {
        match crate::start::find_skin_by_name(&self.skin_list(), name) {
            Some(p) if self.skin_path.as_deref() == Some(p.as_path()) => false,
            Some(p) => {
                let rr = self.switch_skin(&p);
                merge_reaction(r, rr);
                true
            }
            None => {
                let shown = if name.trim().is_empty() {
                    crate::start::DEFAULT_SKIN_FILE
                } else {
                    name.trim()
                };
                self.notice(
                    crate::i18n::tr("msg.skin_not_installed"),
                    &crate::i18n::trf("msg.skin_not_installed.text", &[("skin", shown)]),
                );
                r.redraw = true;
                false
            }
        }
    }

    /// Skins aller Skin-Ordner (Menü „Skins“, Einstellungen).
    pub fn skin_list(&self) -> Vec<PathBuf> {
        let mut dirs: Vec<PathBuf> = self.skins_dir.iter().cloned().collect();
        dirs.extend(self.extra_skin_dirs.iter().cloned());
        // J3: mitgelieferte Skins zuerst
        crate::start::bundled_first(
            crate::start::skins_in_all(&dirs),
            &crate::start::bundled_skin_dirs(),
        )
    }

    /// Laufender Skin (nach einem Wechsel über das Menü der neue).
    pub fn skin_path(&self) -> Option<&Path> {
        self.skin_path.as_deref()
    }

    /// Offene Menüs (für Tests).
    #[cfg(test)]
    pub fn menu(&self) -> Option<&MenuStack> {
        self.menu.as_ref()
    }

    /// Verbindet das Fenster mit dem Desktop (MPRIS, U1).
    /// Schließen in den Infobereich ein/aus (V1).
    pub fn set_close_to_tray(&mut self, on: bool) {
        self.close_to_tray = on;
    }

    /// Schließen in den Infobereich eingestellt (V1).
    pub fn close_to_tray(&self) -> bool {
        self.close_to_tray
    }

    /// Fenster versteckt (V1; für Tests).
    #[cfg(test)]
    pub fn hidden(&self) -> bool {
        self.hidden
    }

    /// Schließen versteckt statt zu beenden: eingestellt und ein Infobereich ist da (V1).
    fn hide_on_close(&self) -> bool {
        self.close_to_tray && self.desktop.as_ref().is_some_and(|d| d.tray_available())
    }

    /// Alle Fenster zeigen bzw. verstecken (V1); offene Menüs schließen beim Verstecken.
    fn set_hidden(&mut self, hidden: bool, r: &mut Reaction) {
        if hidden {
            self.menu = None;
            self.menu_request = None;
        }
        self.hidden = hidden;
        r.visible = Some(!hidden);
    }

    /// Schließen (Fensterverwaltung, `acMainExit`): beenden bzw. verstecken (V1).
    fn close_or_hide(&mut self, r: &mut Reaction) {
        if self.hide_on_close() {
            self.set_hidden(true, r);
        } else {
            r.close = true;
        }
    }

    pub fn set_desktop(&mut self, mut desktop: crate::desktop::Desktop) {
        desktop.tray_control = self.has_tray_control();
        desktop.library = self.library.clone();
        self.desktop = Some(desktop);
    }

    /// Dateien anhängen und den ersten neuen Eintrag abspielen (zweite Instanz, `OpenUri`;
    /// Rückfrage 151).
    pub fn open_paths(&mut self, paths: &[PathBuf]) -> bool {
        let n = self.add_paths(paths);
        if n == 0 {
            return false;
        }
        if let Some(live) = self.live.as_mut() {
            crate::desktop::play_last_added(&mut live.session, n);
        }
        self.update();
        true
    }

    /// Verbindet das Fenster mit einer Sitzung: Die Provider folgen ihr ab jetzt.
    pub fn attach(&mut self, session: Session) {
        self.live = Some(Live {
            session,
            tracks: HashMap::new(),
            rows: RowCache::default(),
            muted: None,
            volume_step: self.volume_step(),
        });
        // BUG-100/101: ältere Lesezeichen mit Adressnamen benennen
        self.improve_bookmarks();
        self.update();
    }

    /// Legt fest, wie beim ersten Drag & Drop ohne Sitzung eine Sitzung entsteht.
    pub fn set_opener(&mut self, opener: SessionOpener) {
        self.opener = Some(opener);
    }

    /// Gibt die Sitzung zurück (beim Beenden, zum Speichern).
    pub fn into_session(self) -> Option<Session> {
        self.live.map(|l| l.session)
    }

    /// Fensterzustand zum Speichern; Orte aus `base`.
    pub fn windows_now(&self, base: &Windows) -> Windows {
        Windows {
            equalizer: self.equalizer_open(),
            layout: self.window_layout(),
            close_to_tray: self.close_to_tray(),
            settings: self.settings(),
            settings_path: base.settings_path.clone(),
            library_file: base.library_file.clone(),
            library_legacy: base.library_legacy.clone(),
            podcast_db: base.podcast_db.clone(),
            cover_dir: base.cover_dir.clone(),
            startup_notice: None,
        }
    }

    /// Sichern bei einer Panik festlegen (Antwort 437): `save` mit Sitzung, Skin (sonst
    /// `skin`) und Fensterzustand (Orte aus `base`).
    pub fn set_emergency_save(&mut self, save: SaveFn, skin: PathBuf, base: Windows) {
        self.emergency = Some(Box::new(move |w: &FormWindow| {
            let skin = w.skin_path().map_or(skin, Path::to_path_buf);
            save(
                w.live.as_ref().map(|l| &l.session),
                &skin,
                &w.windows_now(&base),
                true,
            );
        }));
    }

    /// Sitzung bei Bedarf öffnen (Drag & Drop, intelligente Playlist); liefert, ob eine da ist.
    pub(super) fn ensure_live(&mut self) -> bool {
        if self.live.is_some() {
            return true;
        }
        let Some(open) = self.opener.as_mut() else {
            eprintln!("Fehler: keine Sitzung");
            return false;
        };
        match open() {
            Ok(s) => {
                self.attach(s);
                true
            }
            Err(e) => {
                eprintln!("Fehler: {e}");
                false
            }
        }
    }

    /// Dateien/Ordner an die Playlist anhängen (Drag & Drop, T5): Ordner rekursiv, natürlich
    /// sortiert; ohne Sitzung wird eine geöffnet. Liefert die Anzahl der neuen Einträge.
    pub fn add_paths(&mut self, paths: &[PathBuf]) -> usize {
        let c = jam_session::collect::collect(paths, jam_playlist::text::DEFAULT_FALLBACK);
        for (p, e) in &c.errors {
            eprintln!("✗ {}: {e}", p.display());
        }
        if c.entries.is_empty() || !self.ensure_live() {
            return 0;
        }
        let Some(live) = self.live.as_mut() else {
            return 0;
        };
        let n = append_entries(&mut live.session, c.entries);
        self.update();
        n
    }

    /// Sitzung (falls verbunden).
    #[cfg(test)]
    pub fn session(&mut self) -> Option<&mut Session> {
        self.live.as_mut().map(|l| &mut l.session)
    }

    /// Zuletzt angewandter Wiedergabezustand.
    #[cfg(test)]
    pub fn state(&self) -> &PlaybackState {
        &self.state
    }

    /// Setzt einen Wiedergabezustand; `true`, wenn er sich geändert hat (dann sind Bindings,
    /// Ausdrücke, Vorlagen und Sichtbarkeit neu berechnet).
    pub fn set_state(&mut self, mut state: PlaybackState) -> bool {
        if state == self.state {
            return false;
        }
        let pins = Arc::new(state.pin_source());
        self.form.set_pin_source(pins.clone());
        // Bibliothek nur neu zeichnen, wenn sich mehr als die Position innerhalb einer Sekunde
        // geändert hat (F6b, BUG-042)
        // (ohne Kopie: Positionen kurz auf Sekunden runden)
        let (now, before) = (state.position_ms, self.state.position_ms);
        state.position_ms = now / 1000 * 1000;
        self.state.position_ms = before / 1000 * 1000;
        let library_dirty = state != self.state;
        state.position_ms = now;
        self.state.position_ms = before;
        self.forms_set_pins(&pins, library_dirty);
        if let Some(e) = self.eq.as_mut() {
            e.form.set_pin_source(pins);
            e.generation += 1;
        }
        // Laufschrift beginnt mit jedem Titel und nach dem Stopp neu (§4.3 [UNBESTÄTIGT]);
        // Pause hält sie nicht an
        let key = |s: &PlaybackState| s.track.as_ref().map(|t| (t.path.clone(), t.index));
        if state.status == PlayStatus::Stopped {
            self.marquee_start = None;
        } else if self.state.status == PlayStatus::Stopped || key(&self.state) != key(&state) {
            self.marquee_start = Some(Instant::now());
        }
        self.state = state;
        true
    }

    /// Ereignisse der Sitzung verarbeiten und den Zustand übernehmen; `true` bei Änderung.
    fn update(&mut self) -> bool {
        // BUG-112: Farbschema und Zähler des Skins zwischen den Formularen abgleichen
        let shared = self.sync_shared();
        self.update_state() | shared
    }

    fn update_state(&mut self) -> bool {
        // intelligente Playlists der Bibliothek nachführen (W5)
        self.smart_sync(false);
        let eq_open = self.equalizer_open();
        // Zeitplaner (X3): `prvScheduler`
        let scheduler = self.sched_view().map(|(t, d)| (t, d.as_millis() as u64));
        let Some(live) = self.live.as_mut() else {
            let mut st = PlaybackState {
                open_forms: Vec::new(),
                closed_forms: Vec::new(),
                qfi: None,
                ..self.state.clone()
            };
            st.scheduler = scheduler;
            st.equalizer_window = eq_open;
            self.forms_apply(&mut st);
            return self.set_state(st);
        };
        live.session.poll();
        // beim Abspielen als fehlend erkannt (X3): neu prüfen; der hörbare Titel ist da
        for p in live.session.take_missing() {
            live.rows.forget(&mut live.tracks, &p);
        }
        if let Some((_, info)) = live.session.now_playing() {
            if live.tracks.get(&info.path).is_some_and(|t| t.missing) {
                let p = info.path.clone();
                live.rows.forget(&mut live.tracks, &p);
            }
        }
        let mut st = playback_state_cached(&live.session, &mut live.tracks, &mut live.rows);
        // Radio (Y1): angezeigten Titel protokollieren (Fehlersuche, Xvfb-Test)
        if st.track.as_ref().is_some_and(|t| t.stream) && debug_enabled() {
            let show = |s: &PlaybackState| {
                s.track
                    .as_ref()
                    .map(|t| (t.artist.clone(), t.title.clone(), t.bitrate))
            };
            if show(&st) != show(&self.state) {
                if let Some((a, t, b)) = show(&st) {
                    eprintln!(
                        "Anzeige Radio: „{}“ – „{}“, {} kbit/s",
                        a.unwrap_or_default(),
                        t.unwrap_or_default(),
                        b.unwrap_or(0)
                    );
                }
            }
        }
        st.scheduler = scheduler;
        // R2 (BUG-056): `acPlayerStop.Flashing` blinkt im Sekundentakt, solange „nach dem
        // aktuellen Titel stoppen“ gewählt ist; `TrayControl.State` = im Infobereich
        st.stop_after_current = live.session.nav.stop_after_current;
        st.blink = st.stop_after_current
            && std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .is_ok_and(|d| d.as_secs() % 2 == 1);
        st.in_tray = self.hidden;
        if let Some(v) = live.muted {
            st.mute = true;
            st.volume = f64::from(v);
        }
        st.equalizer_window = eq_open;
        // Bibliothek (W1): Wiedergaben zählen, Bewertung des laufenden Titels
        self.library_observe(Instant::now());
        // Bewertungen des laufenden Titels und der Playlist-Einträge (W3)
        if let (Some(lib), Some(live)) = (&self.library, self.live.as_mut()) {
            lib.read(|l| {
                if let Some(t) = st.track.as_mut() {
                    t.rating = l.rating(&t.path);
                }
                // H3: nur bei geänderten Zeilen oder geänderter Bibliothek
                st.playlist = live
                    .rows
                    .rated(&st.playlist, l.generation(), |p| l.rating(p));
            });
        }
        // R4: Hörstand der Podcast-Folgen vor Zeile 2
        if let Some(live) = self.live.as_mut() {
            let (map, eps, lines) = (&self.pc.progress, &self.pc.episodes, &self.pc.lines);
            st.playlist = live
                .rows
                .with_progress(&st.playlist, self.pc.progress_gen, |p| {
                    (map.get(p).cloned(), eps.contains(p), lines.get(p).cloned())
                });
        }
        // S1 (W7): laufende Podcast-Folge ohne Bewertung
        if let Some(t) = st.track.as_mut() {
            t.no_rating = self.pc.episodes.contains(&t.path);
        }
        // Cover des laufenden Titels (W3); bei Sendern aus dem Radio-Browser das Logo (Y3b)
        st.cover = st.track.as_ref().and_then(|t| {
            if t.stream {
                crate::rbrowser::stream_logo(&t.path).map(jam_skin_engine::CoverArt)
            } else {
                self.cover_for(&t.path)
            }
        });
        self.forms_apply(&mut st);
        self.set_state(st)
    }

    /// Neue Laufzeitfehler der Skripte ins Protokoll (stderr), je Skript und Ort einmal (T6).
    fn report_script_errors(&mut self) {
        for e in self.form.take_script_errors() {
            eprintln!("Skriptfehler: {e}");
        }
    }

    /// Formular (für Tests).
    #[cfg(test)]
    pub fn form(&self) -> &Form {
        &self.form
    }

    /// Aufträge (für Tests).
    #[cfg(test)]
    pub fn commands(&self) -> &Commands {
        &self.commands
    }

    /// Wartende Aufträge mit der Sitzung ausführen; Schließen/Minimieren in `r`.
    fn run_commands(&mut self, r: &mut Reaction) {
        for c in self.commands.take() {
            match c {
                Command::Action(a) if a == "acMainExit" => self.close_or_hide(r),
                Command::Action(a) if a == "acMainMinimize" => r.minimize = true,
                Command::Action(a) if a == "acMainMaximize" => r.maximize = true,
                Command::Action(a) if a == "acOptionShutdown" => r.redraw |= self.sched_open(),
                Command::Action(a) if a == "acPlayerRadioCapture" => {
                    r.redraw |= self.toggle_recording();
                }
                Command::Action(a) if a == "acPlayerRadioCaptureSingleTrack" => {
                    r.redraw |= self.toggle_recording_single();
                }
                Command::Action(a) if a == "acPlayerRadioCapture.RecordingFileName" => {
                    self.open_recording_folder();
                }
                Command::Action(a) if EQ_WINDOW_ACTIONS.contains(&a.as_str()) => {
                    let open = !self.equalizer_open();
                    r.redraw |= self.set_equalizer_open(open);
                }
                Command::Action(a) if menu_action(&a).is_some() => {
                    let id = menu_action(&a).unwrap_or_default();
                    let rr = self.run_menu_command(id);
                    merge_reaction(r, rr);
                }
                Command::Action(a) if self.extra_command(&a, r) => {}
                Command::Action(a) if self.forms_command(&a, r) => {}
                Command::Action(a) if self.ml_command(&a, r) => {}
                Command::Action(a) if self.window_command(&a, r) => {}
                Command::Rate(src, v) => {
                    let t = if src == "prvQFI" {
                        self.state.qfi.as_ref()
                    } else {
                        self.state.track.as_ref()
                    };
                    if let Some(p) = t.map(|t| t.path.clone()) {
                        r.redraw |= self.rate_paths(&[p], v);
                    }
                }
                Command::SelectTab(k) => r.redraw |= self.show_playlist(k),
                Command::MoveTab(from, to) => r.redraw |= self.pl_move(from, to),
                Command::DropOnTab(k, ks, copy) => {
                    let rr = self.pl_drop_on_tab(k, &ks, copy);
                    merge_reaction(r, rr);
                }
                Command::SetPin(source, pin, value) => {
                    r.redraw |= self.write_pin_anywhere(&source, &pin, &value);
                }
                Command::ApplySkin(name) => {
                    // BUG-135: übrige Aufträge gehören zum bisherigen Skin
                    if self.apply_skin_named(&name, r) {
                        break;
                    }
                }
                // intelligente Playlist (W5): Entf blendet aus, Verschieben geht nicht
                Command::RemoveEntries(ks) if self.shown_smart().is_some() => {
                    r.redraw |= self.smart_hide(&ks);
                }
                Command::MoveEntries(..) if self.shown_smart().is_some() => {
                    eprintln!("{}", crate::i18n::tr("smart.locked"));
                }
                Command::RateEntries(ks, v) => {
                    let paths: Vec<PathBuf> = ks
                        .iter()
                        .filter_map(|&k| self.state.playlist.get(k).map(|t| t.path.clone()))
                        .collect();
                    r.redraw |= self.rate_paths(&paths, v);
                }
                c => {
                    if let Some(live) = self.live.as_mut() {
                        live.run(&c);
                    }
                }
            }
        }
    }

    /// Hinweise der Engine beim Laden.
    pub fn warnings(&self) -> Vec<String> {
        self.form.warnings()
    }

    /// Rahmen in der Größe `size`, wie ihn das Fenster an softbuffer übergibt
    /// ([`window`]: `render` → `Surface::to_frame`, bei gleicher Fenstergröße unverändert).
    #[cfg(test)]
    pub fn frame(&mut self, size: (u32, u32)) -> Option<Vec<u32>> {
        self.render(size).map(|s| s.to_frame())
    }
}

impl FormWindow {
    fn extra_pointer_inner(&mut self, key: u64, event: PointerEvent) -> Reaction {
        if let Some(r) = self.filter_close_on(event) {
            return r;
        }
        match key {
            tipctl::TIP_KEY => Reaction {
                redraw: self.tip_hide(),
                ..Reaction::default()
            },
            eqwin::EQ_KEY => self.eq_pointer(event),
            winlayout::PL_KEY => self.pl_pointer(event),
            crate::infowin::INFO_KEY => self.info_pointer(event),
            crate::settingswin::SETTINGS_KEY => self.settings_pointer(event),
            crate::smartwin::SMART_KEY => self.smart_pointer(event),
            crate::namewin::NAME_KEY => self.pl_name_pointer(event),
            crate::schedwin::SCHED_KEY => self.sched_pointer(event),
            crate::msgwin::MSG_KEY => self.msg_pointer(event),
            crate::convwin::CONV_KEY => self.conv_pointer(event),
            crate::rbwin::RB_KEY => self.rb_pointer(event),
            crate::pcwin::PC_KEY => self.pc_pointer(event),
            crate::pcsearch::PCS_KEY => self.pcs_pointer(event),
            mlwin::ML_KEY => self.ml_pointer(event),
            k if undockwin::is_undock_key(k) => self.undock_pointer(k, event),
            k => self.forms_pointer(k, event),
        }
    }
}

impl WindowContent for FormWindow {
    fn title(&self) -> String {
        self.title.clone()
    }

    /// Antwort 437: Playlists und Einstellungen sichern (einmal).
    fn emergency_save(&mut self) {
        if let Some(f) = self.emergency.take() {
            f(self);
        }
    }

    fn initial_size(&self) -> (u32, u32) {
        self.saved_size.unwrap_or_else(|| self.form.initial_size())
    }

    fn initial_position(&self) -> Option<(i32, i32)> {
        self.restored_main_pos().or(self.main_pos)
    }

    fn window_state(&mut self, maximized: bool) {
        // BUG-137: auch die Formulare der übrigen Fenster (Skripte dort fragen das
        // Hauptformular ab)
        self.form.set_window_state(maximized);
        if let Some(e) = self.eq.as_mut() {
            e.form.set_window_state(maximized);
        }
        for p in self.forms.forms_mut() {
            p.form.set_window_state(maximized);
        }
    }

    fn moved(&mut self, pos: (i32, i32)) {
        self.apply_scale_restore();
        // BUG-113: Verschieben des Hauptfensters schließt das Aufklappfeld
        if self.main_pos.is_some_and(|p| p != pos) {
            self.filter_close();
        }
        self.main_pos = Some(pos);
    }

    fn edge_hit(&self, key: Option<u64>, x: i32, y: i32) -> Option<jam_render::dock::EdgeHit> {
        self.edge_hit_at(key, x, y)
    }

    fn cursor_hint(
        &self,
        key: Option<u64>,
        x: i32,
        y: i32,
    ) -> Option<jam_render::window::CursorHint> {
        self.ml_cursor_hint(key, x, y)
    }

    fn visible_insets(&self, key: Option<u64>) -> jam_render::dock::Insets {
        self.insets_of(key)
    }

    fn min_size(&self) -> (u32, u32) {
        self.form.min_size()
    }

    fn max_size(&self) -> (Option<u32>, Option<u32>) {
        self.form.max_size()
    }

    fn surface_resized(&mut self, size: (u32, u32)) {
        self.confirmed_size = Some(size);
    }

    fn render(&mut self, size: (u32, u32)) -> Option<Surface> {
        self.rendered = true;
        // BUG-113: Größenänderung schließt das Aufklappfeld am Hauptfenster
        if self.size != size && self.filter_parent() == Some(None) {
            self.filter_close();
        }
        self.size = size;
        self.form.layout(size);
        let mut s = Surface::for_ui(size.0, size.1)?;
        self.form.render(&mut s);
        self.insets = jam_render::dock::visible_insets(&s);
        Some(s)
    }

    fn tick_interval(&self) -> Option<Duration> {
        let base = if self.form.has_running_text() {
            Some(MARQUEE_TICK)
        } else if self.visual_running() {
            Some(VIS_TICK)
        } else if self.menu.is_some()
            // BUG-083: anstehendes Wiederandocken auch ohne sonstigen Takt
            || self.redock_pending
            // BUG-137: Größenwunsch eines Skripts bzw. Ab-/Andocken per Skript
            || self.form.has_size_request()
            || self.pending_resize.is_some()
            || self.min_check
            || self.resize_wait.is_some()
            || self.chooser.is_some()
            || self.qfi_waiting()
            || self.tip_waiting()
            || self.forms.lyrics_follow.moving()
            || self.info.as_ref().is_some_and(|p| p.lyrics_moving())
        {
            Some(MENU_TICK)
        } else {
            // offene Musikbibliothek (W2): Änderungen der Bibliothek nachführen
            (self.live.is_some()
                || self.desktop.is_some()
                || self.library_busy()
                || self.library_open()
                // N0: eingebettete Bibliothek nachführen
                || self.ml_embedded()
                || self.sched_active()
                || self.conv_active()
                || self.rb_active()
                || self.scrob_active()
                || self.pc_active())
            .then_some(TICK)
        };
        // Zeittakt (T6): bis zum nächsten fälligen Timer/Bildwechsel, mindestens 5 ms
        let clock = self.form.next_wakeup().map(|t| {
            let now = self.loaded.elapsed().as_millis() as u64;
            Duration::from_millis(t.saturating_sub(now).max(5))
        });
        // R3: mit Signalbehandlung immer ein Takt (die Marke wird in `external` geprüft)
        let base = base.or_else(|| crate::signals::installed().then_some(TICK));
        match (base, clock) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    fn tick(&mut self) -> bool {
        self.menu_tick();
        // BUG-112: Farbschema des Desktops (übernimmt `update`)
        if let Some(d) = self.desktop.as_mut() {
            d.appearance.poll();
        }
        let mut changed = self.poll_chooser();
        changed |= self.pl_poll_chooser();
        changed |= self.update();
        // Schlaftimer, Wecker, Countdown (X3)
        if self.sched_active() && self.sched_tick() {
            changed = true;
            self.update();
        }
        // Konverter: Ordnerauswahl, Fortschritt (X4)
        changed |= self.conv_tick();
        // Radio-Browser: Antworten und Logos (Y3b)
        if self.rb_active() {
            changed |= self.rb_tick();
        }
        // Scrobbling: Hörzeit, Meldungen, Anmeldung (Y4)
        changed |= self.scrob_tick();
        // Podcasts: Abrufe, Downloads, Position der laufenden Folge (Y5)
        changed |= self.pc_tick();
        // Zeittakt: Timer, Verzögerer, Animatoren (T6); Aufträge der Timer ausführen
        if self.form.has_clock_work() {
            changed |= self
                .form
                .advance_clock(self.loaded.elapsed().as_millis() as u64);
            let mut r = Reaction::default();
            self.run_commands(&mut r);
            changed |= self.update();
        }
        changed |= self.visual_tick();
        // A-B-Wiederholung (H5c)
        changed |= self.ab_tick();
        changed |= self.qfi_tick_at(Instant::now());
        changed |= self.tip_tick_at(Instant::now());
        changed |= self.library_tick();
        self.report_script_errors();
        if self.form.has_running_text() {
            let ms = self.marquee_start.map(|t| t.elapsed().as_millis() as u64);
            self.form.set_running_time(ms);
            return true;
        }
        changed
    }

    fn pointer(&mut self, event: PointerEvent) -> Reaction {
        // BUG-113: Druck außerhalb schließt das Aufklappfeld eines Bibliotheksfilters
        if let Some(r) = self.filter_close_on(event) {
            return r;
        }
        // Menü offen (U3): Druck im Hauptfenster schließt es (ohne weitere Wirkung), Escape
        // schließt das oberste; Bewegungen gehen nicht ans Formular
        if let Some(st) = self.menu.as_mut() {
            match event {
                PointerEvent::Pressed(..) | PointerEvent::DoubleClicked(..) => {
                    self.menu = None;
                    return Reaction::default();
                }
                PointerEvent::Cancel => {
                    let o = st.key(MenuKey::Escape);
                    return self.menu_outcome(o);
                }
                PointerEvent::Left | PointerEvent::Released(..) => {}
                _ => return Reaction::default(),
            }
        }
        // D0a (BUG-061): Kopf der eingebetteten Playlist aus dem Hauptfenster ziehen dockt ab
        if let Some(r) = self.detach_gesture(event) {
            return r;
        }
        // N0 (BUG-082): eingebettete Bibliothek (Baum, Tabelle, Reiter, Teiler, Leisten)
        if let Some(r) = self.ml_embedded_pointer(event) {
            return r;
        }
        let qfi = self.qfi_hover(None, event);
        let tip = self.tip_pointer(None, event);
        let resp = form_pointer(&mut self.form, event);
        // N0: `ScrollBar` der eingebetteten Bibliothek
        let ml_scrolled = self.ml_embedded_scroll();
        // Schnellsuche und Visualisierung (V4)
        // BUG-119: Suchen der eingebetteten Bibliothek (z. B. nach `<Edit>.Cancel`)
        let ml_search = self.ml_embedded() && self.ml_sync_search();
        let search = self.sync_search() | ml_scrolled | ml_search;
        self.visual_mode_changed(resp.visual_mode);
        // Ablösen (U6): Ziehen an einer freien Fläche des eingebetteten Formulars
        if let PointerEvent::Pressed(x, y, PointerButton::Left) = event {
            if resp.window_drag_started && self.positions && self.in_detachable(x, y) {
                self.form.pointer_cancel();
                return self.detach_playlist(true);
            }
        }
        let mut r = Reaction {
            redraw: resp.redraw || qfi || search || tip,
            start_drag: resp.window_drag_started,
            move_by: resp.move_window,
            ..Reaction::default()
        };
        if resp.acted {
            self.run_commands(&mut r);
            r.redraw |= self.update();
        }
        if let Some(req) = resp.menu {
            self.menu_request = Some((req, None));
            r.start_drag = false;
        }
        self.report_script_errors();
        r
    }

    fn popups(&mut self, env: &PopupEnv) -> Vec<PopupSpec> {
        self.note_env(env);
        if self.rendered && self.menu.is_none() {
            if let Some((x, y)) = self.test_menu.take() {
                self.menu_request = Some((MenuRequest::PlaylistContext(x, y), None));
            }
        }
        if self.menu.is_none() || self.forms.ml.menu_request.is_some() {
            self.ml_open_menu(env);
        }
        // Nachfrage vor dem Löschen einer Playlist (X2)
        if let Some((req, from)) = self.menu_request.take() {
            let mut env = *env;
            let pos = match from {
                Some(eqwin::EQ_KEY) => self.eq.as_ref().and_then(|e| e.pos),
                Some(winlayout::PL_KEY) => self.pl.as_ref().and_then(|p| p.pos),
                Some(mlwin::ML_KEY) => self.forms.library.as_ref().and_then(|p| p.pos),
                // BUG-115: eigenes Fenster des Skins
                Some(k) => skinforms::index_of(k)
                    .and_then(|k| self.forms.custom.get(k))
                    .and_then(|p| p.pos),
                None => None,
            };
            // Wayland: Lagen relativ zum Elternfenster (V6), Wunschlagen gelten nicht
            if let (true, Some(p)) = (env.positions, pos) {
                env.origin = p;
            }
            self.open_menu(req, &env, from);
        }
        let mut v = self.popup_specs();
        if v.is_empty() {
            v.extend(self.filter_popup_spec(env));
        }
        v
    }

    fn extra_windows(&mut self, env: &PopupEnv) -> Vec<ExtraSpec> {
        self.note_env(env);
        let mut v = self.pl_specs();
        v.extend(self.eq_specs(env));
        v.extend(self.info_specs(env));
        v.extend(self.settings_specs(env));
        v.extend(self.smart_specs(env));
        v.extend(self.plm_specs(env));
        v.extend(self.sched_specs(env));
        v.extend(self.conv_specs(env));
        v.extend(self.rb_specs(env));
        v.extend(self.pc_specs(env));
        v.extend(self.pcs_specs(env));
        v.extend(self.forms_specs(env));
        v.extend(self.ml_spec(env.screen));
        v.extend(self.undock_specs());
        v.extend(self.tip_specs());
        v
    }

    fn render_extra(&mut self, key: u64, size: (u32, u32)) -> Option<Surface> {
        match key {
            eqwin::EQ_KEY => self.eq_render(size),
            winlayout::PL_KEY => self.pl_render(size),
            crate::infowin::INFO_KEY => self.info_render(size),
            crate::settingswin::SETTINGS_KEY => self.settings_render(size),
            crate::smartwin::SMART_KEY => self.smart_render(size),
            crate::namewin::NAME_KEY => self.pl_name_render(size),
            crate::schedwin::SCHED_KEY => self.sched_render(size),
            crate::msgwin::MSG_KEY => self.msg_render(size),
            crate::convwin::CONV_KEY => self.conv_render(size),
            crate::rbwin::RB_KEY => self.rb_render(size),
            crate::pcwin::PC_KEY => self.pc_render(size),
            crate::pcsearch::PCS_KEY => self.pcs_render(size),
            tipctl::TIP_KEY => self.tip_render(size),
            mlwin::ML_KEY => self.ml_render(size),
            k if undockwin::is_undock_key(k) => self.undock_render(k, size),
            k => self.forms_render(k, size),
        }
    }

    // BUG-096: Strg+Ziehen der abgelösten Playlist auf das Hauptfenster dockt sie an
    fn dock_drag_source(&self, key: u64) -> bool {
        key == winlayout::PL_KEY && self.playlist_detached()
    }

    fn dock_dropped(&mut self, key: u64) -> Reaction {
        if self.dock_drag_source(key) {
            self.dock_playlist()
        } else {
            Reaction::default()
        }
    }

    fn extra_pointer(&mut self, key: u64, event: PointerEvent) -> Reaction {
        // Kurzinfos (F6c) in abgelöster Playlist und Bibliothek
        let tip =
            matches!(key, winlayout::PL_KEY | mlwin::ML_KEY) && self.tip_pointer(Some(key), event);
        let mut r = self.extra_pointer_inner(key, event);
        r.redraw |= tip;
        r
    }

    fn extra_wants_keys(&self, key: u64) -> bool {
        (key == crate::infowin::INFO_KEY && self.info.is_some())
            || (key == crate::settingswin::SETTINGS_KEY && self.prefs.is_some())
            || (key == crate::smartwin::SMART_KEY && self.smart_open_now())
            || (key == crate::namewin::NAME_KEY && self.pl_name_open_now())
            || (key == crate::schedwin::SCHED_KEY && self.sched.pane.is_some())
            || (key == crate::msgwin::MSG_KEY && self.msg_open_now())
            || (key == crate::convwin::CONV_KEY && self.conv.pane.is_some())
            || (key == crate::rbwin::RB_KEY && self.rb.pane.is_some())
            || (key == crate::pcwin::PC_KEY && self.pc.pane.is_some())
            || (key == crate::pcsearch::PCS_KEY && self.pc.search.is_some())
            // Tray-Steuerung: Fokus beim Öffnen, damit ein Verlust sie schließt (V3)
            || (key == formwins::TRAY_KEY && self.has_tray_control())
            // Musikbibliothek (W2): Tabelle und Schnellsuche
            || (key == mlwin::ML_KEY && self.library_open())
            // BUG-137 Nachtrag (b): per Skript abgedockte Bibliothek
            || (undockwin::is_undock_key(key) && self.ml_window_key() == Some(key))
            // Liedtext der Infobox nach Klick hinein (W4)
            || self.forms_wants_keys(key)
    }

    fn extra_key(&mut self, key: u64, k: Option<Key>, text: Option<&str>) -> Reaction {
        if key == crate::infowin::INFO_KEY {
            return self.info_key(k, text);
        }
        if key == crate::settingswin::SETTINGS_KEY {
            return self.settings_key(k);
        }
        if key == crate::smartwin::SMART_KEY {
            return self.smart_key(k, text);
        }
        if key == crate::namewin::NAME_KEY {
            return self.pl_name_key(k, text);
        }
        // BUG-113: offenes Aufklappfeld eines Bibliotheksfilters bekommt alle Tasten
        if self.filter_open_now() {
            return self.filter_key(k, text);
        }
        if key == crate::schedwin::SCHED_KEY {
            return self.sched_key(k, text);
        }
        if key == crate::msgwin::MSG_KEY {
            return self.msg_key(k, text);
        }
        if key == crate::convwin::CONV_KEY {
            return self.conv_key(k, text);
        }
        if key == crate::rbwin::RB_KEY {
            return self.rb_key(k, text);
        }
        if key == crate::pcwin::PC_KEY {
            return self.pc_key(k, text);
        }
        if key == crate::pcsearch::PCS_KEY {
            return self.pcs_key(k, text);
        }
        if key == mlwin::ML_KEY
            || (undockwin::is_undock_key(key) && self.ml_window_key() == Some(key))
        {
            return self.ml_key(k, text);
        }
        if let Some(r) = self.forms_key(key, k) {
            return r;
        }
        k.map_or_else(Reaction::default, |k| self.key(k))
    }

    fn extra_closed(&mut self, key: u64) -> Reaction {
        match key {
            eqwin::EQ_KEY => Reaction {
                redraw: self.set_equalizer_open(false),
                ..Reaction::default()
            },
            winlayout::PL_KEY => self.dock_playlist(),
            crate::infowin::INFO_KEY => self.info_close_requested(),
            crate::settingswin::SETTINGS_KEY => self.close_settings(),
            crate::smartwin::SMART_KEY => self.close_smart(),
            crate::namewin::NAME_KEY => self.pl_name_close(),
            crate::schedwin::SCHED_KEY => self.sched_close(),
            crate::msgwin::MSG_KEY => self.msg_close(),
            crate::convwin::CONV_KEY => self.conv_close(),
            crate::rbwin::RB_KEY => self.rb_close(),
            crate::pcwin::PC_KEY => self.pc_close(),
            crate::pcsearch::PCS_KEY => self.pcs_close(),
            tipctl::TIP_KEY => Reaction {
                redraw: self.tip_hide(),
                ..Reaction::default()
            },
            mlwin::ML_KEY => Reaction {
                redraw: self.set_library_open(false),
                ..Reaction::default()
            },
            k if undockwin::is_undock_key(k) => self.undock_window_closed(k),
            k => self.forms_closed(k),
        }
    }

    fn extra_moved(&mut self, key: u64, pos: (i32, i32)) {
        // BUG-113: Verschieben des Bibliotheksfensters schließt das Aufklappfeld
        if key == mlwin::ML_KEY {
            self.filter_close();
        }
        match key {
            eqwin::EQ_KEY => self.eq_moved(pos),
            winlayout::PL_KEY => self.pl_moved(pos),
            crate::infowin::INFO_KEY => self.info_moved(pos),
            crate::settingswin::SETTINGS_KEY => self.settings_moved(pos),
            crate::smartwin::SMART_KEY => self.smart_moved(pos),
            crate::namewin::NAME_KEY => self.pl_name_moved(pos),
            crate::schedwin::SCHED_KEY => self.sched_moved(pos),
            crate::msgwin::MSG_KEY => self.msg_moved(pos),
            crate::convwin::CONV_KEY => self.conv_moved(pos),
            crate::rbwin::RB_KEY => self.rb_moved(pos),
            crate::pcwin::PC_KEY => self.pc_moved(pos),
            crate::pcsearch::PCS_KEY => self.pcs_moved(pos),
            k if undockwin::is_undock_key(k) => self.undock_moved(k, pos),
            k => self.forms_moved(k, pos),
        }
    }

    fn extra_focus(&mut self, key: u64, focused: bool) -> Reaction {
        self.forms_focus(key, focused)
    }

    fn wants_screen_pointer(&self) -> bool {
        self.forms.tray_request
    }

    fn render_popup(&mut self, i: usize) -> Option<Surface> {
        match self.menu.as_ref() {
            Some(m) => m.render(i),
            // BUG-113: Aufklappfeld eines Bibliotheksfilters
            None => self.filter_render(),
        }
    }

    fn popup_pointer(&mut self, i: usize, event: PointerEvent) -> Reaction {
        let Some(st) = self.menu.as_mut() else {
            return self.filter_pointer(event);
        };
        let o = match event {
            PointerEvent::Moved(x, y) => st.pointer_move(i, x, y, Instant::now()),
            PointerEvent::Left => st.pointer_leave(i),
            PointerEvent::Pressed(x, y, _) => st.press(i, x, y),
            PointerEvent::Released(x, y, _) => st.release(i, x, y),
            _ => MenuOutcome::Nothing,
        };
        self.menu_outcome(o)
    }

    fn popups_dismissed(&mut self) -> Reaction {
        self.menu = None;
        self.menu_request = None;
        self.filter_close()
    }

    fn external(&mut self) -> Reaction {
        // R3 (BUG-057): Signal beendet wie das Schließen (nicht in den Infobereich);
        // gespeichert wird nach dem Ende der Ereignisschleife
        if crate::signals::requested() {
            return Reaction {
                close: true,
                ..Reaction::default()
            };
        }
        // BUG-083: abgelöste Playlist an ihrer Andockseite eingerastet
        if let Some(r) = self.take_redock() {
            return r;
        }
        // BUG-137: Größe nach der Layout-Umschaltung per Skript
        if let Some(r) = self.take_script_resize() {
            return r;
        }
        if let Some(r) = self.next_test_command() {
            return r;
        }
        // gespeichertes „Immer im Vordergrund“ (V5)
        let on_top = self.pending_on_top.take();
        // Schlaftimer „JamPlayer beenden“ (X3)
        if self.sched_take_quit() {
            return Reaction {
                close: true,
                ..Reaction::default()
            };
        }
        let tip = self.sched_tooltip();
        let Some(desktop) = self.desktop.as_mut() else {
            return Reaction {
                on_top,
                ..Reaction::default()
            };
        };
        desktop.sched_tip = tip;
        let out = desktop.pump(self.live.as_mut().map(|l| &mut l.session), !self.hidden);
        let mut redraw = out.changed;
        if !out.open.is_empty() {
            // J1: Doppelklick auf eine Skin-Datei (zweite Instanz) installiert und wendet an
            let (skins, files): (Vec<PathBuf>, Vec<PathBuf>) = out
                .open
                .iter()
                .cloned()
                .partition(|p| addonctl::is_skin_file(p));
            if let Some(s) = skins.last() {
                let r = self.install_and_apply(s);
                redraw |= r.redraw;
            }
            if !files.is_empty() {
                redraw |= self.open_paths(&files);
            }
        }
        if redraw {
            self.update();
        }
        let mut r = Reaction {
            redraw,
            raise: out.raise || out.show_window,
            close: out.quit,
            on_top,
            ..Reaction::default()
        };
        if out.show_control {
            r.redraw |= self.show_tray_control();
        }
        if out.toggle_window {
            let h = !self.hidden;
            self.set_hidden(h, &mut r);
        } else if self.hidden && (out.raise || out.show_window) {
            self.set_hidden(false, &mut r);
        }
        r
    }

    fn close_requested(&mut self) -> Reaction {
        let mut r = Reaction::default();
        self.close_or_hide(&mut r);
        r
    }

    fn key(&mut self, key: Key) -> Reaction {
        // Taste schließt die Schnellinfo (V3)
        let qfi = self.qfi_key();
        let mut r = self.key_inner(key);
        r.redraw |= qfi;
        r
    }

    fn wants_text(&self) -> bool {
        self.menu.is_none()
            && (self.filter_open_now() || self.search_focused() || self.ml_embedded_search())
    }

    fn text_key(&mut self, k: Option<Key>, text: Option<&str>) -> Reaction {
        // BUG-113: Tasten an das Aufklappfeld eines Bibliotheksfilters (auch Esc)
        if self.menu.is_none() && self.filter_open_now() {
            return self.filter_key(k, text);
        }
        let qfi = self.qfi_key();
        // BUG-119: Suchfeld der eingebetteten Bibliothek (Tabelle bzw. Baum)
        if let Some(t) = self
            .ml_embedded_search()
            .then(|| self.ml_search_focused())
            .flatten()
        {
            let mut r = self.ml_search_key(t, k, text);
            r.redraw |= qfi;
            return r;
        }
        let mut r = if self.wants_text() {
            self.search_key(k, text)
        } else {
            k.map_or_else(Reaction::default, |k| self.key_inner(k))
        };
        r.redraw |= qfi;
        r
    }

    fn modifiers(&mut self, m: KeyModifiers) {
        self.modifiers = m;
        self.form.set_modifiers(Modifiers {
            shift: m.shift,
            ctrl: m.ctrl,
        });
    }

    fn focus_changed(&mut self, focused: bool) -> Reaction {
        Reaction {
            redraw: self.list_form_mut().set_list_active(focused),
            ..Reaction::default()
        }
    }

    fn dropped(&mut self, paths: Vec<PathBuf>) -> Reaction {
        // H5c: Add-on-Pakete installieren (`addon-package.md` §2)
        // J1: auch Skin-Dateien (`.jamps`, `.acs5` …) direkt
        let (addons, paths): (Vec<PathBuf>, Vec<PathBuf>) =
            paths.into_iter().partition(|p| addonctl::is_installable(p));
        let mut installed = false;
        for a in &addons {
            installed |= self.install_addon(a);
        }
        // Feed-Adressen abonnieren (Y5), der Rest wie bisher
        let (feeds, rest): (Vec<PathBuf>, Vec<PathBuf>) = paths
            .into_iter()
            .partition(|p| p.to_str().is_some_and(pcctl::looks_like_feed));
        for f in &feeds {
            self.pc_subscribe(&f.to_string_lossy());
        }
        let n = if rest.is_empty() {
            0
        } else {
            self.add_paths(&rest)
        };
        Reaction {
            redraw: n > 0 || !feeds.is_empty() || installed,
            ..Reaction::default()
        }
    }

    fn dropped_at(&mut self, paths: Vec<PathBuf>, at: (i32, i32)) -> Reaction {
        // auf die Registerleiste: als neue Playlists importieren (X2)
        self.pl_dropped_at(paths, at)
    }
}

impl FormWindow {
    /// Taste im Hauptfenster (ohne Schnellinfo).
    fn key_inner(&mut self, key: Key) -> Reaction {
        // Menü offen: Pfeile und Eingabe bedienen es (§4)
        if let Some(st) = self.menu.as_mut() {
            let k = match key {
                Key::Up => MenuKey::Up,
                Key::Down => MenuKey::Down,
                Key::Left => MenuKey::Left,
                Key::Right => MenuKey::Right,
                Key::Enter => MenuKey::Enter,
                // N0 (BUG-082): Escape schließt das oberste Menü auch als Taste (Fenster mit
                // eigener Tastatur, Bibliotheksfenster)
                Key::Escape => MenuKey::Escape,
                _ => return Reaction::default(),
            };
            let o = st.key(k);
            return self.menu_outcome(o);
        }
        // Tastenkürzel (Rückfrage 167; belegbar seit V5, Rückfrage 215)
        if let Some(id) = self.bindings.action(key, self.modifiers) {
            return self.key_action(id);
        }
        // Titel kopieren, ausschneiden, einfügen (F6a, BUG-032)
        if self.modifiers.ctrl && !self.modifiers.alt {
            match key {
                Key::Char('c') => return self.pl_copy(false),
                Key::Char('x') => return self.pl_copy(true),
                Key::Char('v') => return self.pl_paste(),
                _ => {}
            }
        }
        let k = match key {
            Key::Up => ListKey::Up,
            Key::Down => ListKey::Down,
            Key::PageUp => ListKey::PageUp,
            Key::PageDown => ListKey::PageDown,
            Key::Home => ListKey::Home,
            Key::End => ListKey::End,
            Key::Enter => ListKey::Enter,
            Key::Delete => ListKey::Delete,
            Key::Char('a') if self.modifiers.ctrl => ListKey::SelectAll,
            _ => return Reaction::default(),
        };
        let resp = self.list_form_mut().key_down(k);
        let mut r = Reaction {
            redraw: resp.redraw,
            ..Reaction::default()
        };
        if resp.acted {
            self.run_commands(&mut r);
            r.redraw |= self.update();
        }
        self.report_script_errors();
        r
    }
}

impl FormWindow {
    /// Aktion eines lokalen Tastenkürzels (Kennungen aus [`crate::keys::ACTIONS`]).
    pub fn key_action(&mut self, id: &str) -> Reaction {
        let stopped = self
            .live
            .as_ref()
            .is_none_or(|l| l.session.state() == PlayerState::Stopped);
        let action = match id {
            // gestoppt: abspielen, sonst Pause/Fortsetzen
            "play_pause" if stopped => "acPlayerPlay",
            "play_pause" => "acPlayerPlayPause",
            "next" => "acPlayerNextTrack",
            "previous" => "acPlayerPrevTrack",
            "seek_forward" => "acPlayerSeekForward",
            "seek_backward" => "acPlayerSeekBackward",
            "volume_up" => "acPlayerVolumeUp",
            "volume_down" => "acPlayerVolumeDown",
            "add_files" => return self.run_menu_command("add.files"),
            "add_folder" => return self.run_menu_command("add.folder"),
            "locate" => return self.run_menu_command("locate"),
            "info" => return self.run_menu_command("info"),
            "settings" => return self.open_settings(),
            "library" => return self.run_menu_command("library"),
            "open_url" => return self.run_menu_command("open.url"),
            "record" => return self.run_menu_command("radio.record"),
            "radio_browser" => return self.run_menu_command("radio.browser"),
            "podcasts" => return self.run_menu_command("podcasts"),
            "podcast_subscribe" => return self.run_menu_command("podcast.subscribe"),
            // H4: Playlist Rückgängig/Wiederholen
            "undo" => return self.run_menu_command("misc.undo"),
            "redo" => return self.run_menu_command("misc.redo"),
            "toggle_disabled" => return self.run_menu_command("entries.toggle_disabled"),
            // Schnellsuche (V4, JamPlayer-Festlegung)
            "quick_search" => {
                return Reaction {
                    redraw: self.focus_search(),
                    ..Reaction::default()
                };
            }
            // Playlists verwalten (X2)
            _ => return self.pl_key_action(id).unwrap_or_default(),
        };
        self.commands.push(Command::Action(action.to_owned()));
        let mut r = Reaction::default();
        self.run_commands(&mut r);
        r.redraw |= self.update();
        r
    }
}

impl Live {
    /// Ein Auftrag an die Sitzung.
    fn run(&mut self, c: &Command) {
        let s = &mut self.session;
        match c {
            Command::PlayEntry(k) => {
                let item = shown_playlist(s).and_then(|p| {
                    let e = s.playlists.get(p)?.entries().get(*k)?.id;
                    Some(jam_playlist::ItemRef {
                        playlist: p,
                        entry: e,
                    })
                });
                if let Some(item) = item {
                    s.play_item(item);
                }
            }
            // Bewertungen und Registerkarten erledigt das Fenster (`FormWindow::run_commands`)
            Command::Rate(..)
            | Command::RateEntries(..)
            | Command::SelectTab(_)
            | Command::MoveTab(..)
            | Command::DropOnTab(..)
            | Command::SetPin(..)
            | Command::ApplySkin(_) => {}
            Command::RemoveEntries(ks) | Command::MoveEntries(ks, _) => {
                let Some(id) = shown_playlist(s) else {
                    return;
                };
                let Ok(list) = s.playlists.get_mut(id) else {
                    return;
                };
                let ids: Vec<_> = ks
                    .iter()
                    .filter_map(|&k| list.entries().get(k).map(|e| e.id))
                    .collect();
                let res = match c {
                    Command::MoveEntries(_, to) => list.move_entries(&ids, *to),
                    _ => list.remove(&ids).map(|_| ()),
                };
                if let Err(e) = res {
                    eprintln!("Playlist nicht geändert: {e}");
                }
                // eingereihten Nachfolger neu bestimmen
                s.refresh();
            }
            Command::Action(a) => match a.as_str() {
                "acPlayerPlay" => {
                    // nach dem Wiederherstellen ab der gespeicherten Position (T5)
                    if s.state() == PlayerState::Stopped && !s.resume_position().is_zero() {
                        s.resume();
                    } else {
                        s.play();
                    }
                }
                "acPlayerPause" => {
                    if s.state() != PlayerState::Stopped {
                        s.toggle_pause();
                    }
                }
                "acPlayerPlayPause" => s.toggle_pause(),
                "acPlayerStop" => s.stop(),
                "acPlayerNextTrack" => {
                    s.next_track();
                }
                "acPlayerPrevTrack" => {
                    s.previous_track();
                }
                "acPlayerSeekForward" | "acPlayerSeekBackward" => {
                    if s.state() != PlayerState::Stopped {
                        let pos = s.position();
                        let to = if a == "acPlayerSeekForward" {
                            let to = pos + SEEK_STEP;
                            match s.now_playing().and_then(|(_, i)| i.duration) {
                                Some(d) => to.min(d),
                                None => to,
                            }
                        } else {
                            pos.saturating_sub(SEEK_STEP)
                        };
                        s.seek(to);
                    }
                }
                "acPlayerVolumeUp" | "acPlayerVolumeDown" => {
                    let d = if a == "acPlayerVolumeUp" {
                        self.volume_step
                    } else {
                        -self.volume_step
                    };
                    let v = f64::from(self.muted.take().unwrap_or(s.player().volume()));
                    s.player().set_volume((v + d).clamp(0.0, 1.0) as f32);
                }
                "acPlayerVolumeMute" => match self.muted.take() {
                    Some(v) => s.player().set_volume(v),
                    None => {
                        self.muted = Some(s.player().volume());
                        s.player().set_volume(0.0);
                    }
                },
                "acPlayerShuffle" => {
                    let mut m = s.nav.mode();
                    m.shuffle = !m.shuffle;
                    s.set_mode(m);
                }
                "acEqualizerSwitch" | "acEqualizerSwitch.State" | "prvEqualizer.Enabled" => {
                    eqwin::change_dsp(s, |d| {
                        d.eq.enabled = !d.eq.enabled;
                        true
                    });
                }
                "acPlayerRepeat" => {
                    // „Titelwiederholung umschalten“ (Katalog)
                    let mut m = s.nav.mode();
                    m.repeat = if m.repeat == Repeat::Off {
                        Repeat::Track
                    } else {
                        Repeat::Off
                    };
                    s.set_mode(m);
                }
                _ => {}
            },
            Command::Slider(src, v) if src == "prvVolume" => {
                self.muted = None;
                s.player().set_volume(v.clamp(0.0, 1.0) as f32);
            }
            Command::Slider(src, v) if src == "prvBalance" => {
                let b = eqwin::slider_balance(*v);
                eqwin::change_dsp(s, |d| {
                    d.balance = b;
                    true
                });
            }
            Command::Slider(src, v) if src.starts_with("prvEqualizer.") => {
                let pin = &src["prvEqualizer.".len()..];
                eqwin::change_dsp(s, |d| eqwin::eq_slider(d, pin, *v));
            }
            Command::Slider(_, v) => {
                // Wiedergabeposition: Anteil der Titeldauer
                let dur = s.now_playing().and_then(|(_, i)| i.duration);
                if let (Some(d), true) = (dur, s.state() != PlayerState::Stopped) {
                    s.seek(d.mul_f64(v.clamp(0.0, 1.0)));
                }
            }
        }
    }
}

/// `jamplayer --skin <datei>`: Fenster öffnen, bis es geschlossen wird. Mit `session` folgen
/// die Anzeigen der Wiedergabe.
/// Zeigt das Hauptformular des Skins `path`, bis das Fenster geschlossen wird; liefert die
/// Sitzung, den Skin und den Fensterzustand zurück (zum Speichern). `windows`: gespeicherter
/// Fensterzustand (Equalizer offen, U5; Lagen, Größen, Andocken, U6).
pub fn run(
    path: &Path,
    session: Option<Session>,
    opener: Option<SessionOpener>,
    desktop: Option<crate::desktop::Desktop>,
    windows: Windows,
    save: Option<SaveFn>,
) -> Result<(Option<Session>, PathBuf, Windows), String> {
    let debug = debug_enabled();
    let (mut content, warnings) = open_skin(path)?;
    for w in warnings.iter().filter(|_| debug) {
        eprintln!("Warnung (Umwandlung): {w}");
    }
    // Skin-Hinweise (z. B. noch nicht angebotene Quellen) nur zur Fehlersuche, je Hinweis
    // einmal (Rückfrage 142)
    for w in content.warnings().iter().filter(|_| debug) {
        eprintln!("Warnung: {w}");
    }
    if let Some(s) = session {
        content.attach(s);
    }
    if let Some(o) = opener {
        content.set_opener(o);
    }
    if let Some(mut d) = desktop {
        d.enable_shell();
        content.set_desktop(d);
    }
    // H5d: installiert wird nach ~/.config/jamplayer/skins, gelistet werden beide Ordner
    content.set_skin(path, crate::start::skins_dir());
    content.set_extra_skin_dirs(crate::start::skin_dirs());
    content.set_equalizer_open(windows.equalizer);
    content.restore_layout(&windows.layout);
    content.set_close_to_tray(windows.close_to_tray);
    // H5d: vor den Einstellungen (sie laden die Podcasts)
    content.pc.db = windows.podcast_db.clone();
    content.set_settings(windows.settings.clone(), windows.settings_path.clone());
    content.set_cover_dir(windows.cover_dir.clone());
    // Bibliothek (W1): öffnen, Musikordner aus den Einstellungen einlesen
    let library = windows.library_file.clone().map(|f| {
        let (lib, warning) =
            jam_library::LibraryService::open_importing(Some(f), windows.library_legacy.as_deref());
        if let Some(w) = warning {
            eprintln!(
                "{}",
                crate::i18n::trf("msg.library_failed", &[("error", &w)])
            );
        }
        Arc::new(lib)
    });
    if let Some(l) = &library {
        content.set_library(l.clone());
    }
    if let Some((title, text)) = &windows.startup_notice {
        content.notice(title, text);
    }
    if let Some(save) = save {
        content.set_emergency_save(save, path.to_path_buf(), windows.clone());
    }
    let mut content = match window::run(content) {
        Ok(c) => c,
        Err(e) => {
            // auch nach einer Panik (Antwort 437): Bibliothek sichern und beenden
            if let Some(l) = &library {
                l.shutdown();
            }
            return Err(e.to_string());
        }
    };
    // Podcasts (Y5): Position der laufenden Folge speichern, Downloads abbrechen
    content.pc_shutdown();
    if let Some(l) = &library {
        l.shutdown();
    }
    let skin = content
        .skin_path()
        .map_or_else(|| path.to_path_buf(), Path::to_path_buf);
    let windows = content.windows_now(&windows);
    Ok((content.into_session(), skin, windows))
}

/// Gespeicherter Fensterzustand der Skin-Oberfläche.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Windows {
    /// Equalizer-Fenster offen (U5)
    pub equalizer: bool,
    /// Lagen, Größen, Andocken (U6)
    pub layout: jam_session::state::WindowLayout,
    /// Schließen in den Infobereich (V1)
    pub close_to_tray: bool,
    /// Einstellungen (V5)
    pub settings: jam_session::settings::Settings,
    /// Ort von `settings.json` (V5); `None` = nicht speichern
    pub settings_path: Option<PathBuf>,
    /// Ort der Bibliothek (W1); `None` = keine Bibliothek
    pub library_file: Option<PathBuf>,
    /// H5d: bisherige `library.json`, beim ersten Start in die Datenbank übernommen
    pub library_legacy: Option<PathBuf>,
    /// H5d: Datenbank der Podcasts; `None` = Standardort
    pub podcast_db: Option<PathBuf>,
    /// Ordner des Cover-Speichers auf der Platte (W3); `None` = nur im Speicher
    pub cover_dir: Option<PathBuf>,
    /// H5e: Hinweis beim Start (Titel, Text), etwa „Datenbank beschädigt“
    pub startup_notice: Option<(String, String)>,
}

/// D2: gespeicherter Faktor (Prozent), Gerätelage und logische Lage des Hauptfensters.
type ScaleRestore = (u16, (i32, i32), (i32, i32));

/// Umgebungsvariable für Hinweise zur Fehlersuche (Skin-Warnungen auf stderr).
pub const DEBUG_ENV: &str = "JAMPLAYER_DEBUG";

/// `JAMPLAYER_DEBUG` gesetzt und weder leer noch `0`.
pub fn debug_enabled() -> bool {
    std::env::var_os(DEBUG_ENV).is_some_and(|v| !v.is_empty() && v != "0")
}

impl FormWindow {
    /// Testzugang (BUG-091, BUG-099): nächsten Befehl aus [`TEST_COMMAND_ENV`] ausführen,
    /// sobald das Hauptfenster gezeichnet ist und kein Menü offen ist.
    fn next_test_command(&mut self) -> Option<Reaction> {
        if !self.rendered || self.menu.is_some() {
            return None;
        }
        if self.test_wait.is_some_and(|t| Instant::now() < t) {
            return None;
        }
        self.test_wait = None;
        let all = self.test_command.take()?;
        let (c, rest) = all.split_once(';').unwrap_or((all.as_str(), ""));
        let c = c.trim().to_owned();
        self.test_command = Some(rest.to_owned()).filter(|r| !r.trim().is_empty());
        let mut r = match c.as_str() {
            "settings.about" => {
                self.open_settings();
                if let Some(p) = self.prefs.as_mut() {
                    p.page = crate::settingswin::Page::About;
                }
                Reaction::default()
            }
            "" | "wait" => Reaction::default(),
            c if c.starts_with("sleep:") => {
                let ms = c["sleep:".len()..].trim().parse().unwrap_or(0);
                self.test_wait = Some(Instant::now() + Duration::from_millis(ms));
                Reaction::default()
            }
            // BUG-113: Aufklappfeld eines Filters der Bibliothek
            c if c.starts_with("ml.filter:") => {
                let k = c["ml.filter:".len()..].trim().parse::<usize>().ok();
                match self.ml_test_filter(k) {
                    Some(k) => eprintln!("Testbefehl {c}: Filter der Spalte {k} offen"),
                    None => eprintln!("Testbefehl {c}: kein Filterknopf"),
                }
                Reaction::default()
            }
            c if c.starts_with("click:") => match parse_test_menu(&c["click:".len()..]) {
                Some((x, y)) => {
                    use jam_render::window::PointerButton;
                    let a = self.pointer(PointerEvent::Pressed(x, y, PointerButton::Left));
                    let b = self.pointer(PointerEvent::Released(x, y, PointerButton::Left));
                    Reaction {
                        resize: b.resize.or(a.resize),
                        ..b
                    }
                }
                None => Reaction::default(),
            },
            c => self.run_menu_command(c),
        };
        r.redraw = true;
        if std::env::var_os("JAMPLAYER_DEBUG").is_some() {
            eprintln!("Testbefehl {c}: Größe {:?} → {:?}", self.size, r.resize);
        }
        Some(r)
    }
}

/// Umgebungsvariable des Testzugangs für Menübefehle (BUG-091, Wayland-Test ohne Eingabegerät).
pub const TEST_COMMAND_ENV: &str = "JAMPLAYER_TEST_COMMAND";

/// Umgebungsvariable des Testzugangs für Menüs (V6, Wayland-Test ohne Eingabegerät).
pub const TEST_MENU_ENV: &str = "JAMPLAYER_TEST_MENU";

/// `x,y` (Pixel im Hauptfenster) → Lage.
pub fn parse_test_menu(v: &str) -> Option<(i32, i32)> {
    let (x, y) = v.split_once(',')?;
    Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
}

/// Testzugang aus [`TEST_MENU_ENV`].
fn test_menu_from_env() -> Option<(i32, i32)> {
    parse_test_menu(&std::env::var(TEST_MENU_ENV).ok()?)
}

/// H3: Messungen (`make bench`).
#[cfg(test)]
#[path = "bench.rs"]
mod bench;

#[cfg(test)]
pub mod tests_support {
    /// PCM-WAV (16 Bit, Stille) mit RIFF-INFO-Titel hinter den Audiodaten.
    pub fn wav(path: &std::path::Path, rate: u32, secs_tenths: u32, title: &str) {
        wav_tone(path, rate, secs_tenths, title, 0.0, 0.0);
    }

    /// Wie [`wav`], mit einem Sinus `freq` Hz der Amplitude `amp` (1 = voll).
    pub fn wav_tone(
        path: &std::path::Path,
        rate: u32,
        secs_tenths: u32,
        title: &str,
        freq: f64,
        amp: f64,
    ) {
        let chunk = |id: &[u8; 4], data: &[u8]| {
            let mut v = id.to_vec();
            v.extend_from_slice(&(data.len() as u32).to_le_bytes());
            v.extend_from_slice(data);
            if data.len() % 2 == 1 {
                v.push(0);
            }
            v
        };
        let mut fmt = Vec::new();
        for v in [1u16, 1] {
            fmt.extend_from_slice(&v.to_le_bytes());
        }
        fmt.extend_from_slice(&rate.to_le_bytes());
        fmt.extend_from_slice(&(rate * 2).to_le_bytes());
        fmt.extend_from_slice(&2u16.to_le_bytes());
        fmt.extend_from_slice(&16u16.to_le_bytes());
        let data: Vec<u8> = (0..rate * secs_tenths / 10)
            .flat_map(|k| {
                let t = f64::from(k) / f64::from(rate);
                let s = (amp * (std::f64::consts::TAU * freq * t).sin() * 32767.0) as i16;
                s.to_le_bytes()
            })
            .collect();
        let mut t = title.as_bytes().to_vec();
        t.push(0);
        let mut list = b"INFO".to_vec();
        list.extend(chunk(b"INAM", &t));
        let body = [
            chunk(b"fmt ", &fmt),
            chunk(b"data", &data),
            chunk(b"LIST", &list),
        ]
        .concat();
        let mut f = b"RIFF".to_vec();
        f.extend_from_slice(&((body.len() + 4) as u32).to_le_bytes());
        f.extend_from_slice(b"WAVE");
        f.extend_from_slice(&body);
        std::fs::write(path, f).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::tests_support::wav;
    use super::*;
    use crate::testskin;
    use jam_render::decode_png;

    /// Archiv aus (Name, Daten) für ACS3/ACS4.
    fn archive_of(res: &[(&str, &[u8])]) -> Vec<u8> {
        let mut area = Vec::new();
        let mut entries = Vec::new();
        for (n, d) in res {
            entries.push((*n, area.len() as u32, d.len() as u32));
            area.extend_from_slice(d);
        }
        crate::skin_bytes::archive(&entries, &area)
    }

    fn utf16(text: &str) -> Vec<u8> {
        let mut v = vec![0xFF, 0xFE];
        for u in text.encode_utf16() {
            v.extend_from_slice(&u.to_le_bytes());
        }
        v
    }

    /// BUG-012 (4): ACS3-Skins über `--skin` (Datei im Skin-Ordner): Variante A (AIMP2,
    /// Stufe 1) und Variante B (umgewandelt) öffnen mit Hauptformular; kaputte Datei und ACS2
    /// ergeben eine Meldung mit Dateiname und Grund.
    #[test]
    fn acs3_skins_open_via_skin_arg() {
        use crate::skin_bytes::{acs3_file, info_block, legacy_img, zlib, Variant};
        let dir = std::env::temp_dir().join(format!("jam-fix2-acs3-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // Variante A: main.ini, Layout-XML, MySknImg (skin-legacy-aimp2.md)
        let img = |fw: u32, h: u32, n: u16| {
            let w = fw * u32::from(n);
            let px: Vec<u8> = (0..w * h).flat_map(|_| [0u8, 0, 255, 255]).collect();
            legacy_img(b"MySknImg", w, h, n, 0, [0; 4], 0, [0; 4], 0, &px, &[])
        };
        let ini = "[FILE]\r\nSkinName=Probe\r\n[Parents]\r\nPlayBtn=MainFrame\r\n[PlayBtn]\r\n\
                   PlaceAnchors=1,1,0,0\r\nPlaceMargins=5,5,0,0\r\nPlaceWidth=10\r\n\
                   PlaceHeight=10\r\nZOrder=1\r\n";
        let layout = r#"<?xml version="1.0" encoding="UTF-8"?>
<Layout>
  <Item Class="TAIMPLayoutContainerItem" Name="MainFrame" Align="client" ClipChildrens="False" AlignLevel="1">
    <Item Class="TAIMPLayoutDockSiteItem" Name="Playlist" Align="client" ControlName="PlaylistFrame"/>
  </Item>
</Layout>"#;
        let arc = archive_of(&[
            ("main.ini", &utf16(ini)),
            ("MainFrame.xml", layout.as_bytes()),
            ("MainFrame.myimg", &img(60, 40, 1)),
            ("PlayBtn.myimg", &img(10, 10, 4)),
        ]);
        let a = dir.join("Galantis.acs3");
        std::fs::write(&a, acs3_file(Variant::A, 11, None, 0, &zlib(&arc))).unwrap();
        // Variante B: Stufe 2, Formular und Schema als XML
        let main = br#"<layout><items><item class="LayoutContainer" name="M"><properties><property name="Alignment" value="laClient"/><property name="SizeMinimal" value="50,20"/></properties></item></items></layout>"#;
        let schema = br#"<skin><forms><form name="AIMPMainForm"/></forms></skin>"#;
        let arc = archive_of(&[("AIMPMainForm.xml", main), ("Schema.xml", schema)]);
        let info = info_block("Bee", "Ich", "", None);
        let b = dir.join("Bee.acs3");
        std::fs::write(
            &b,
            acs3_file(Variant::B, 5, Some(&info), arc.len() as u32, &zlib(&arc)),
        )
        .unwrap();
        // kaputt
        let bad = dir.join("Kaputt.acs3");
        std::fs::write(&bad, b"ACS3 kein Skin").unwrap();

        // über --skin NAME im Skin-Ordner
        for (arg, file) in [("Galantis.acs3", &a), ("galantis", &a), ("Bee", &b)] {
            let p =
                crate::start::choose_skin(Some(Path::new(arg)), None, std::slice::from_ref(&dir))
                    .unwrap();
            assert_eq!(&p, file);
            let (win, _) = open_skin(&p).unwrap_or_else(|e| panic!("{arg}: {e}"));
            let (w, h) = win.initial_size();
            assert!(w > 0 && h > 0, "{arg}: {w}x{h}");
        }
        let e = open_skin(&bad).err().unwrap();
        assert!(
            e.contains("Kaputt.acs3") && e.contains("nicht ladbar"),
            "{e}"
        );
        let e = open_skin(&dir.join("Fehlt.acs3")).err().unwrap();
        assert!(
            e.contains("Fehlt.acs3") && e.contains("nicht lesbar"),
            "{e}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// BUG-010: Testskin mit nur einseitigem Maximum (`SizeMaximal` 400,0 am oberen
    /// Container): Das Formular begrenzt nur die Breite; an winit gehen nur Größen in
    /// 1 ..= 16384 (keine `u32::MAX` für die freie Seite).
    #[test]
    fn one_sided_max_gives_valid_window_limits() {
        let (skin, _) = load_skin(&testskin::acs5_with_top_max("400,0")).unwrap();
        let win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        let max = win.max_size();
        assert_eq!(max, (Some(400), None));
        let l = jam_render::window::window_limits(win.initial_size(), win.min_size(), max);
        assert_eq!(l.max, Some((400, jam_render::window::MAX_WINDOW_SIDE)));
        assert_eq!(l.inner, testskin::SIZE);
        // wie Fantasy: Breite fest (AllowResizeByWidth=False), Höhe frei
        let (skin, _) = load_skin(&testskin::acs5_fixed("Width")).unwrap();
        let win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        let (min, max) = (win.min_size(), win.max_size());
        assert_eq!(max, (Some(min.0), None));
        let l = jam_render::window::window_limits(win.initial_size(), min, max);
        assert_eq!(l.max, Some((min.0, jam_render::window::MAX_WINDOW_SIDE)));
        // Höhe fest, Breite frei
        let (skin, _) = load_skin(&testskin::acs5_fixed("Height")).unwrap();
        let win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        let (min, max) = (win.min_size(), win.max_size());
        assert_eq!(max, (None, Some(min.1)));
        // ohne Maximum: keine Höchstgröße
        let (skin, _) = load_skin(&testskin::acs5()).unwrap();
        let win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        let l =
            jam_render::window::window_limits(win.initial_size(), win.min_size(), win.max_size());
        assert!(
            l.max.is_none_or(|(w, h)| w <= 16_384 && h <= 16_384),
            "{l:?}"
        );
    }

    /// Der an softbuffer übergebene Rahmen ist pixelgleich zur Ausgabe von `skin-render`
    /// (Datei lesen, umwandeln, Formular laden, Anfangsgröße, Layout, Zeichnen, PNG).
    #[test]
    fn frame_matches_skin_render() {
        let file = testskin::acs5();
        // wie skin-render
        let skin = migrate_skin(&read_skin(&file).unwrap().skin).unwrap().skin;
        let mut form = Form::load(&skin, MAIN_FORM).unwrap();
        let size = form.initial_size();
        assert_eq!(size, testskin::SIZE);
        form.layout(size);
        let mut s = Surface::new(size.0, size.1).unwrap();
        form.render(&mut s);
        let png = decode_png(&s.to_png().unwrap()).unwrap();

        // Fensterpfad
        let (skin2, warnings) = load_skin(&file).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        let mut win = FormWindow::load(&skin2, MAIN_FORM, "t".into()).unwrap();
        assert_eq!(win.initial_size(), size);
        let frame = win.frame(size).unwrap();
        assert_eq!(frame.len(), (size.0 * size.1) as usize);
        // Rahmen = vormultiplizierte Pixel von skin-render …
        assert_eq!(frame, s.to_frame());
        // … und nach Rückrechnung gleich dem PNG.
        let back = Surface::from_data(
            size.0,
            size.1,
            frame.iter().flat_map(|p| p.to_le_bytes()).collect(),
        )
        .unwrap();
        assert_eq!((png.width, png.height), size);
        assert_eq!(back.to_rgba(), png.data);
        // Stichproben: durchsichtig, halbdurchsichtig, grau, Knopf, eingebettete Playlist
        let at = |x: u32, y: u32| frame[(y * size.0 + x) as usize];
        assert_eq!(at(2, 2), 0);
        assert_eq!(at(12, 2), 0x8064_0000);
        assert_eq!(at(5, 40), 0xFF80_8080);
        assert_eq!(at(35, 15), 0xFF00_A000);
        assert_eq!(at(60, 54), 0xFF00_00FF);
    }

    /// Größenänderung: neues Layout in der neuen Größe; begrenzt auf Mindestgröße.
    #[test]
    fn resize_relayouts() {
        let (skin, _) = load_skin(&testskin::acs5()).unwrap();
        let mut win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        let big = win.frame((200, 150)).unwrap();
        assert_eq!(big.len(), 200 * 150);
        // Playlist füllt den Rest bis unten rechts
        assert_eq!(big[149 * 200 + 199], 0xFF00_00FF);
        let min = win.min_size();
        assert_eq!(
            window::clamp_size((10, 10), min, win.max_size()),
            (min.0.max(1), min.1.max(1))
        );
    }

    /// U4: Die Spektrumanzeige des Test-Skins folgt der Ausgabe (Abgriff vor der Lautstärke):
    /// Ton → Säule 1 (437…1504 Hz bei 5 Säulen) steigt, auch bei Lautstärke 0; Takt 40 ms nur
    /// während der Wiedergabe; Stopp leert sofort, danach kein Takt der Anzeige mehr.
    #[test]
    fn spectrum_follows_output() {
        use jam_audio::Player;
        use jam_core::AudioSpec;

        let dir = std::env::temp_dir().join(format!("jam-u4-vis-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("tone.wav");
        super::tests_support::wav_tone(&a, 44_100, 40, "Ton", 1000.0, 0.5);
        let spec = AudioSpec::new(44_100, 2);
        let (player, mut pipe) = Player::offline(spec);
        player.set_volume(0.0);
        let mut session = Session::new(player, 1);
        let id = session.playlists.create("Default");
        session
            .playlists
            .get_mut(id)
            .unwrap()
            .add([jam_playlist::Entry::file(&a)])
            .unwrap();
        assert!(session.play());
        let (skin, _) = load_skin(&testskin::acs5()).unwrap();
        let mut win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        assert!(win.form().has_spectrum());
        win.attach(session);
        win.frame(testskin::SIZE).unwrap(); // Layout wie im Fenster
        let spec_idx = win
            .form()
            .nodes()
            .iter()
            .position(|n| n.name.as_deref() == Some("Spec"))
            .unwrap();
        let mut buf = vec![0f32; 2 * 441];
        let start = Instant::now();
        let heights = |win: &FormWindow| {
            win.form()
                .spectrum_frame(spec_idx)
                .map(|f| f.heights)
                .unwrap_or_default()
        };
        loop {
            let w = win.session().unwrap().player().visual().written();
            assert!(
                start.elapsed().as_secs() < 30,
                "{:?} {:?} {w}",
                heights(&win),
                win.state().status,
            );
            pipe.pull(&mut buf);
            std::thread::sleep(Duration::from_millis(10));
            win.tick();
            let h = heights(&win);
            if h.get(1).is_some_and(|&v| v >= 15) {
                assert_eq!(h[0], 0, "{h:?}");
                assert_eq!(h[3], 0, "{h:?}");
                break;
            }
        }
        assert_eq!(win.state().status, PlayStatus::Playing);
        assert_eq!(win.tick_interval(), Some(VIS_TICK));
        // im Bild: Säule 1 in der Säulenfarbe, unten im Rechteck
        let (x, y, _, h) = testskin::SPECTRUM;
        let frame = win.frame(testskin::SIZE).unwrap();
        let px = frame[((y + h - 1) as u32 * testskin::SIZE.0 + (x + 6) as u32) as usize];
        assert_eq!(px.to_le_bytes(), testskin::SPECTRUM_COLOR);
        // Stopp: sofort leer, danach kein Takt der Anzeige
        win.session().unwrap().stop();
        let start = Instant::now();
        while win.state().status != PlayStatus::Stopped {
            assert!(start.elapsed().as_secs() < 10);
            pipe.pull(&mut buf);
            std::thread::sleep(Duration::from_millis(5));
            win.tick();
        }
        assert!(heights(&win).iter().all(|&v| v == 0));
        assert!(!win.form().spectrum_active());
        assert_eq!(win.tick_interval(), Some(TICK));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Live-Provider: Die Sitzung spielt zwei Titel nacheinander (Offline-Ausgabe), das
    /// Fenster übernimmt Zustand, Position, Titel aus RIFF-INFO und den nächsten Titel am
    /// Dateiende; ohne Änderung meldet der Takt nichts (kein Neuzeichnen).
    #[test]
    fn live_session_drives_providers() {
        use jam_audio::Player;
        use jam_core::AudioSpec;
        use std::time::Instant;

        let dir = std::env::temp_dir().join(format!("jam-t2-live-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (a, b) = (dir.join("a.wav"), dir.join("b.wav"));
        wav(&a, 8000, 15, "Erster");
        wav(&b, 8000, 10, "Zweiter");
        let spec = AudioSpec::new(8000, 1);
        let (player, mut pipe) = Player::offline(spec);
        let mut session = Session::new(player, 1);
        let id = session.playlists.create("Default");
        session
            .playlists
            .get_mut(id)
            .unwrap()
            .add([jam_playlist::Entry::file(&a), jam_playlist::Entry::file(&b)])
            .unwrap();
        assert!(session.play());

        let (skin, _) = load_skin(&testskin::acs5()).unwrap();
        let mut win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        assert_eq!(win.tick_interval(), None);
        win.attach(session);
        // U4: während der Wiedergabe Takt der Spektrumanzeige (Test-Skin hat eine)
        let want = match win.state().status {
            PlayStatus::Stopped => TICK,
            _ => VIS_TICK,
        };
        assert_eq!(win.tick_interval(), Some(want));

        let mut buf = vec![0f32; 400];
        let start = Instant::now();
        let mut wait = |win: &mut FormWindow, cond: &dyn Fn(&PlaybackState) -> bool| {
            while !cond(win.state()) {
                assert!(start.elapsed().as_secs() < 30, "{:?}", win.state());
                pipe.pull(&mut buf);
                std::thread::sleep(Duration::from_millis(5));
                win.tick();
            }
        };
        wait(&mut win, &|s| {
            s.status == PlayStatus::Playing && s.position_ms >= 500 && s.track.is_some()
        });
        let t = win.state().track.clone().unwrap();
        assert_eq!(t.title.as_deref(), Some("Erster"));
        assert_eq!(t.index, 1);
        assert_eq!(t.total, 2, "%Total (J3)");
        assert_eq!(t.sample_rate, 8000);
        assert_eq!(win.state().playlist_name, "Default");
        // Playlist mit Einträgen (T4): beide Dateien, aktueller Titel 1
        let titles: Vec<_> = win
            .state()
            .playlist
            .iter()
            .map(|t| t.title.clone().unwrap_or_default())
            .collect();
        assert_eq!(titles, ["Erster", "Zweiter"]);
        assert_eq!(win.state().playlist_current, Some(0));
        assert_eq!(win.state().playlist[1].index, 2);
        assert_eq!(win.state().playlist[1].total, 2);
        assert!(win.state().playlist[1].file_size > 0);
        let r = win.state().pin_source();
        use jam_skin_engine::PinSource;
        assert_eq!(
            r.builtin("prvPlayerState", "State"),
            Some(jam_skin_engine::ExprValue::Int(1))
        );
        // ohne neue Ereignisse: keine Änderung, nichts neu zeichnen
        while win.tick() {}
        assert!(!win.tick());
        // Dateiende → nächster Titel
        wait(&mut win, &|s| {
            s.track.as_ref().and_then(|t| t.title.as_deref()) == Some("Zweiter")
        });
        assert_eq!(win.state().track.as_ref().unwrap().index, 2);
        assert_eq!(win.state().playlist_current, Some(1));
        // Doppelklick-Auftrag: Eintrag 1 abspielen
        win.live.as_mut().unwrap().run(&Command::PlayEntry(0));
        wait(&mut win, &|s| {
            s.track.as_ref().and_then(|t| t.title.as_deref()) == Some("Erster")
        });
        assert_eq!(win.state().playlist_current, Some(0));
        // Pause
        win.session().unwrap().pause();
        wait(&mut win, &|s| s.status == PlayStatus::Paused);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Maus (T3): Knopfbilder, Aktion an die Sitzung beim Loslassen, unbekannte Aktion
    /// einmal gemeldet, Schließen, Verschieben auf freier Fläche.
    #[test]
    fn pointer_drives_session() {
        use jam_audio::Player;
        use jam_core::AudioSpec;
        use std::time::Instant;

        let dir = std::env::temp_dir().join(format!("jam-t3-ptr-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("a.wav");
        wav(&a, 8000, 30, "Eins");
        let (player, mut pipe) = Player::offline(AudioSpec::new(8000, 1));
        let mut session = Session::new(player, 1);
        let id = session.playlists.create("Default");
        session
            .playlists
            .get_mut(id)
            .unwrap()
            .add([jam_playlist::Entry::file(&a)])
            .unwrap();
        session.playlists.set_active(id).unwrap();

        let (skin, _) = load_skin(&testskin::acs5()).unwrap();
        let mut win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        win.attach(session);
        let size = testskin::SIZE;
        let look = |win: &mut FormWindow, x: u32, y: u32| {
            let f = win.frame(size).unwrap();
            let p = f[(y * size.0 + x) as usize];
            let c = testskin::PLAY_LOOK
                .iter()
                .position(|l| p == u32::from_le_bytes(*l));
            c.unwrap_or_else(|| panic!("{p:08x}"))
        };
        assert_eq!(look(&mut win, 35, 15), 0);
        assert!(win.pointer(PointerEvent::Moved(35, 15)).redraw);
        assert_eq!(look(&mut win, 35, 15), 1);
        win.pointer(PointerEvent::Pressed(35, 15, PointerButton::Left));
        assert_eq!(look(&mut win, 35, 15), 2);
        assert_eq!(win.state().status, PlayStatus::Stopped);
        let r = win.pointer(PointerEvent::Released(35, 15, PointerButton::Left));
        assert!(!r.close && r.redraw);
        assert_eq!(look(&mut win, 35, 15), 1);
        // Wiedergabe startet (Offline-Ausgabe)
        let mut buf = vec![0f32; 400];
        let start = Instant::now();
        while win.state().status != PlayStatus::Playing {
            assert!(start.elapsed().as_secs() < 30, "{:?}", win.state());
            pipe.pull(&mut buf);
            std::thread::sleep(Duration::from_millis(5));
            win.tick();
        }
        // unbekannte Aktion: ignoriert, einmal gemeldet
        for _ in 0..2 {
            win.pointer(PointerEvent::Moved(95, 15));
            win.pointer(PointerEvent::Pressed(95, 15, PointerButton::Left));
            let r = win.pointer(PointerEvent::Released(95, 15, PointerButton::Left));
            assert!(!r.close);
        }
        assert_eq!(
            win.commands().unknown(),
            ["Aktion „cmd.QueueManager“"],
            "eigener Name (F6c)"
        );
        assert!(win
            .form()
            .script_log()
            .iter()
            .any(|l| l.contains("acQueueManager")));
        // freie Fläche: Fenster folgt der Maus
        let r = win.pointer(PointerEvent::Pressed(5, 40, PointerButton::Left));
        assert!(r.start_drag);
        let r = win.pointer(PointerEvent::Moved(15, 45));
        assert_eq!(r.move_by, Some((10, 5)));
        win.pointer(PointerEvent::Released(15, 45, PointerButton::Left));
        // Schließen
        win.pointer(PointerEvent::Pressed(65, 15, PointerButton::Left));
        let r = win.pointer(PointerEvent::Released(65, 15, PointerButton::Left));
        assert!(r.close);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Laufschrift-Uhr (T2b, `skin-displays.md` §4.3): beginnt mit dem Titel, läuft in der
    /// Pause weiter, beginnt beim Titelwechsel neu, gestoppt keine.
    #[test]
    fn marquee_clock_follows_track() {
        let (skin, _) = load_skin(&testskin::acs5()).unwrap();
        let mut win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        assert!(win.marquee_start.is_none());
        let track = |index| TrackData {
            path: "/own/a.wav".into(),
            duration_ms: 10_000,
            index,
            ..TrackData::default()
        };
        let playing = PlaybackState {
            status: PlayStatus::Playing,
            track: Some(track(1)),
            ..PlaybackState::default()
        };
        win.set_state(playing.clone());
        let t0 = win.marquee_start.unwrap();
        win.set_state(PlaybackState {
            status: PlayStatus::Paused,
            position_ms: 500,
            ..playing.clone()
        });
        assert_eq!(win.marquee_start, Some(t0));
        std::thread::sleep(Duration::from_millis(2));
        win.set_state(PlaybackState {
            track: Some(track(2)),
            ..playing.clone()
        });
        assert!(win.marquee_start.unwrap() > t0);
        win.set_state(PlaybackState::default());
        assert!(win.marquee_start.is_none());
        // ohne Laufschrift im Skin: kein schneller Takt
        assert_eq!(win.tick_interval(), None);
    }

    /// Drag & Drop (T5): ohne Sitzung wird eine geöffnet, Ordner rekursiv (natürlich sortiert)
    /// an die Playlist `Default` angehängt; weitere Ablagen hängen an; die Wiedergabe startet
    /// nicht; unbrauchbare Pfade ändern nichts.
    #[test]
    fn drop_appends_to_playlist() {
        use jam_audio::Player;
        use jam_core::AudioSpec;

        let dir = std::env::temp_dir().join(format!("jam-t5-dnd-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("alben/x")).unwrap();
        wav(&dir.join("alben/x/2.wav"), 8000, 5, "Zwei");
        wav(&dir.join("alben/x/10.wav"), 8000, 5, "Zehn");
        wav(&dir.join("alben/1.wav"), 8000, 5, "Eins");
        wav(&dir.join("lose.wav"), 8000, 5, "Lose");
        std::fs::write(dir.join("text.txt"), b"kein Audio").unwrap();

        let (skin, _) = load_skin(&testskin::acs5()).unwrap();
        let mut win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        let opened = std::rc::Rc::new(std::cell::Cell::new(0));
        let o = opened.clone();
        win.set_opener(Box::new(move || {
            o.set(o.get() + 1);
            let (p, pipe) = Player::offline(AudioSpec::new(8000, 1));
            std::mem::forget(pipe);
            Ok(Session::new(p, 1))
        }));
        // nichts Brauchbares: keine Sitzung
        let r = win.dropped(vec![dir.join("fehlt.wav")]);
        assert!(!r.redraw);
        assert_eq!(opened.get(), 0);
        assert!(win.session().is_none());
        // Ordner
        let r = win.dropped(vec![dir.join("alben")]);
        assert!(r.redraw);
        assert_eq!(opened.get(), 1);
        let titles = |w: &FormWindow| -> Vec<String> {
            w.state()
                .playlist
                .iter()
                .map(|t| t.title.clone().unwrap_or_default())
                .collect()
        };
        assert_eq!(titles(&win), ["Eins", "Zwei", "Zehn"]);
        assert_eq!(win.state().status, PlayStatus::Stopped);
        assert_eq!(win.state().playlist_name, "Default");
        // weitere Datei hängt an, keine neue Sitzung
        assert!(win.dropped(vec![dir.join("lose.wav")]).redraw);
        assert_eq!(opened.get(), 1);
        assert_eq!(titles(&win), ["Eins", "Zwei", "Zehn", "Lose"]);
        // Playlist-Pins folgen
        use jam_skin_engine::PinSource;
        let ps = win.state().pin_source();
        assert_eq!(
            ps.display_value("Playlist", None, "Count")
                .map(|v| v.display())
                .as_deref(),
            Some("4")
        );
        // Sitzung kommt beim Beenden zurück
        let s = win.into_session().unwrap();
        assert_eq!(s.playlists.all().len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
    /// U2: Entfernen und Umsortieren aus der Playlist ändern die Sitzung (und damit die
    /// gespeicherte Sitzung beim Beenden).
    #[test]
    fn remove_and_move_change_session() {
        use jam_audio::Player;
        use jam_core::AudioSpec;

        let dir = std::env::temp_dir().join(format!("jam-u2-edit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for (n, t) in ["Eins", "Zwei", "Drei", "Vier", "Fünf"].iter().enumerate() {
            wav(&dir.join(format!("{}.wav", n + 1)), 8000, 5, t);
        }
        let (skin, _) = load_skin(&testskin::acs5()).unwrap();
        let mut win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        win.set_opener(Box::new(|| {
            let (p, pipe) = Player::offline(AudioSpec::new(8000, 1));
            std::mem::forget(pipe);
            Ok(Session::new(p, 1))
        }));
        win.dropped(vec![dir.clone()]);
        let titles = |w: &FormWindow| -> Vec<String> {
            w.state()
                .playlist
                .iter()
                .map(|t| t.title.clone().unwrap_or_default())
                .collect()
        };
        assert_eq!(titles(&win), ["Eins", "Zwei", "Drei", "Vier", "Fünf"]);
        let live = win.live.as_mut().unwrap();
        live.run(&Command::MoveEntries(vec![0], 4));
        live.run(&Command::RemoveEntries(vec![0, 4]));
        win.update();
        assert_eq!(titles(&win), ["Drei", "Vier", "Eins"]);
        let s = win.into_session().unwrap();
        let st = s.snapshot();
        let json = st.to_json();
        let drei = json.find("3.wav").unwrap();
        let eins = json.find("1.wav").unwrap();
        assert!(drei < eins, "Reihenfolge gespeichert");
        assert!(!json.contains("2.wav") && !json.contains("5.wav"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Fenster mit Playlist-Testskin und fünf Titeln „Eins“ … „Fünf“ (U3).
    fn playlist_window(tag: &str) -> (FormWindow, PathBuf) {
        use jam_audio::Player;
        use jam_core::AudioSpec;

        let dir = std::env::temp_dir().join(format!("jam-u3-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("lieder")).unwrap();
        for (n, t) in ["Eins", "Zwei", "Drei", "Vier", "Fünf"].iter().enumerate() {
            wav(&dir.join(format!("lieder/{}.wav", n + 1)), 8000, 5, t);
        }
        let (skin, _) = load_skin(&testskin::acs5_playlist()).unwrap();
        let mut win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        let alive = std::sync::Arc::new(());
        win.set_opener(Box::new(move || {
            let (p, pipe) = Player::offline(AudioSpec::new(8000, 1));
            idle_output(pipe, std::sync::Arc::downgrade(&alive));
            Ok(Session::new(p, 1))
        }));
        win.dropped(vec![dir.join("lieder")]);
        win.render((120, 250));
        (win, dir)
    }

    /// BUG-140 (M5 Modern): Nach dem Wechsel per Klick in „Skin Settings“ docken die Skripte
    /// die Playlist (vorher abgedockt) wieder an; sie zeigt die Einträge der aktiven Playlist
    /// und zählt sie (vorher „0 / 00:00:00:00 / 0 B“).
    #[test]
    fn m5_redocked_playlist_shows_entries() {
        use jam_audio::Player;
        use jam_core::AudioSpec;
        let dir = std::env::temp_dir().join(format!("jam-b140-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("lieder")).unwrap();
        for (n, t) in ["Eins", "Zwei", "Drei", "Vier", "Fünf"].iter().enumerate() {
            wav(&dir.join(format!("lieder/{}.wav", n + 1)), 8000, 5, t);
        }
        let (skin, _) = load_skin(&testskin::acs5_m5_dock_switch()).unwrap();
        let mut win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        win.set_skin(std::path::Path::new("/nirgends/M5.acs5"), None);
        let alive = std::sync::Arc::new(());
        let a2 = alive.clone();
        win.set_opener(Box::new(move || {
            let (p, pipe) = Player::offline(AudioSpec::new(8000, 1));
            idle_output(pipe, std::sync::Arc::downgrade(&a2));
            Ok(Session::new(p, 1))
        }));
        win.dropped(vec![dir.join("lieder")]);
        win.render(win.size);
        win.update();
        assert!(win.playlist_detached(), "Standard: Playlist abgedockt");
        let k = win.skin_window_index("opt").unwrap();
        win.set_skin_window_open(k, true);
        let key = skinforms::key_of(k);
        win.render_extra(key, (80, 40));
        let (x, y) = (60, 20);
        win.extra_pointer(key, PointerEvent::Moved(x, y));
        win.extra_pointer(key, PointerEvent::Pressed(x, y, PointerButton::Left));
        win.extra_pointer(key, PointerEvent::Released(x, y, PointerButton::Left));
        win.update();
        let r = win.external();
        win.render(r.resize.unwrap_or(win.size));
        win.update();
        win.render(win.size);
        assert!(!win.playlist_detached(), "Modern: angedockt");
        assert!(win.form.undock_restricted("playlistframe"));
        let f = win
            .form
            .docked_form_named("playlistframe")
            .expect("Playlist im Dock-Bereich");
        let i = f
            .nodes()
            .iter()
            .position(|n| n.name.as_deref() == Some("PLList"))
            .unwrap();
        let (rows, _) = f.playlist_rows(i);
        assert_eq!(
            rows.iter()
                .filter(|r| matches!(r.kind, jam_skin_engine::PlRowKind::Item(_)))
                .count(),
            5,
            "Einträge der aktiven Playlist"
        );
        let info = f
            .nodes()
            .iter()
            .position(|n| n.name.as_deref() == Some("PLInfo"))
            .and_then(|k| f.text_of(k))
            .unwrap_or_default();
        assert!(info.starts_with('5'), "Statuszeile: {info}");
        drop(alive);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// BUG-140 (Antwort 573): Wie M5 liegt die Playlist in Standard und Modern im selben
    /// Dock-Bereich; das Layout-Skript ruft für das schon angedockte Formular `Dock`,
    /// `Set('Visible', True)` und `Set('RegisterInMenu', True)`. Danach zeigt die Playlist alle
    /// Einträge und zählt sie (Statuszeile).
    #[test]
    fn m5_dock_on_docked_playlist_keeps_entries() {
        use jam_audio::Player;
        use jam_core::AudioSpec;
        let dir = std::env::temp_dir().join(format!("jam-b140b-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("lieder")).unwrap();
        for (n, t) in ["Eins", "Zwei", "Drei", "Vier", "Fünf"].iter().enumerate() {
            wav(&dir.join(format!("lieder/{}.wav", n + 1)), 8000, 5, t);
        }
        let (skin, _) = load_skin(&testskin::acs5_m5_dock_on_docked()).unwrap();
        let mut win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        win.set_skin(std::path::Path::new("/nirgends/M5.acs5"), None);
        let alive = std::sync::Arc::new(());
        let a2 = alive.clone();
        win.set_opener(Box::new(move || {
            let (p, pipe) = Player::offline(AudioSpec::new(8000, 1));
            idle_output(pipe, std::sync::Arc::downgrade(&a2));
            Ok(Session::new(p, 1))
        }));
        win.dropped(vec![dir.join("lieder")]);
        win.render(win.size);
        win.update();
        let entries = |w: &FormWindow| {
            let f = w
                .form
                .docked_form_named("playlistframe")
                .expect("Playlist angedockt");
            let i = f
                .nodes()
                .iter()
                .position(|n| n.name.as_deref() == Some("PLList"))
                .unwrap();
            let rows = f
                .playlist_rows(i)
                .0
                .iter()
                .filter(|r| matches!(r.kind, jam_skin_engine::PlRowKind::Item(_)))
                .count();
            let info = f
                .nodes()
                .iter()
                .position(|n| n.name.as_deref() == Some("PLInfo"))
                .and_then(|k| f.text_of(k))
                .unwrap_or_default();
            (rows, info)
        };
        let (rows, info) = entries(&win);
        assert_eq!(rows, 5, "Standard");
        assert!(info.starts_with('5'), "Standard: {info}");
        assert!(!win.playlist_detached());
        let k = win.skin_window_index("opt").unwrap();
        win.set_skin_window_open(k, true);
        let key = skinforms::key_of(k);
        win.render_extra(key, (80, 40));
        for (x, y) in [(60, 20), (20, 20), (60, 20)] {
            win.extra_pointer(key, PointerEvent::Moved(x, y));
            win.extra_pointer(key, PointerEvent::Pressed(x, y, PointerButton::Left));
            win.extra_pointer(key, PointerEvent::Released(x, y, PointerButton::Left));
            win.update();
            let r = win.external();
            win.render(r.resize.unwrap_or(win.size));
            win.update();
            win.render(win.size);
            let (rows, info) = entries(&win);
            assert_eq!(rows, 5, "nach Klick bei x {x}");
            assert!(info.starts_with('5'), "nach Klick bei x {x}: {info}");
            assert!(!win.playlist_detached(), "bleibt angedockt");
        }
        assert!(win.form.undock_restricted("playlistframe"), "Modern");
        drop(alive);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// N4: Ausgabe ohne Gerät, die nichts abspielt, aber wie ein Gerät die nach Laden/Spulen/
    /// Weiter veralteten Samples verwirft. Ohne sie wird nach dem ersten vollen Puffer kein
    /// neuer Titel mehr hörbar (`TrackStarted`), und ob ein Sprung ankommt, hinge davon ab,
    /// wie weit die Engine bis dahin geschrieben hat. Läuft, bis `alive` wegfällt (Fenster weg).
    fn idle_output(mut pipe: jam_audio::OutputPipe, alive: std::sync::Weak<()>) {
        std::thread::spawn(move || {
            while alive.strong_count() > 0 {
                pipe.pull(&mut []);
                std::thread::sleep(Duration::from_millis(1));
            }
        });
    }

    /// BUG-054 (H5e) / N4: der aktuelle Titel ist der hörbare – bis die Engine den Wechsel
    /// meldet, heißt er noch wie der vorige. Wartet bis zu 5 s auf Titel `k` (Zeile der Playlist).
    fn current_becomes(w: &mut FormWindow, k: usize) {
        let start = std::time::Instant::now();
        w.update();
        while w.state().playlist_current != Some(k) && start.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(10));
            w.update();
        }
        assert_eq!(w.state().playlist_current, Some(k));
    }

    fn titles(w: &FormWindow) -> Vec<String> {
        w.state()
            .playlist
            .iter()
            .map(|t| t.title.clone().unwrap_or_default())
            .collect()
    }

    const ENV: PopupEnv = PopupEnv {
        origin: (100, 100),
        screen: (0, 0, 1000, 800),
        positions: false,
        pointer: None,
    };

    /// Mitte des Eintrags `text` im Menü `level` (relativ zum Menü).
    fn row_of(w: &FormWindow, level: usize, text: &str) -> (i32, i32) {
        let m = &w.menu().unwrap().levels()[level];
        let k = m.items.iter().position(|i| i.text == text).unwrap();
        let (y, h) = m.layout.rows[k];
        (40, y + h / 2)
    }

    /// V6: unter Wayland (Ursprung (0, 0), Bildschirm unbegrenzt) hängt das Kontextmenü am
    /// Mauspunkt des Hauptfensters, das Untermenü rechts am Eintrag; Testzugang
    /// `JAMPLAYER_TEST_MENU` öffnet erst nach dem ersten Bild.
    #[test]
    fn wayland_menu_anchors_and_test_hook() {
        use jam_render::window::{Anchor, AnchorSide, MAX_WINDOW_SIDE};
        let wl = PopupEnv {
            origin: (0, 0),
            screen: (0, 0, MAX_WINDOW_SIDE, MAX_WINDOW_SIDE),
            positions: false,
            pointer: None,
        };
        let (mut win, dir) = playlist_window("wlctx");
        win.pointer(PointerEvent::Pressed(50, 155, PointerButton::Right));
        win.pointer(PointerEvent::Released(50, 155, PointerButton::Right));
        let specs = win.popups(&wl);
        assert_eq!(specs[0].pos, (50, 155));
        assert_eq!(specs[0].anchor, Anchor::point((50, 155)));
        win.key(Key::Down);
        win.key(Key::Down);
        win.key(Key::Right);
        let specs = win.popups(&wl);
        let a = specs[1].anchor;
        assert_eq!(a.side, AnchorSide::Right);
        assert_eq!(a.parent, None);
        assert_eq!(
            (a.rect.0 + a.rect.2 as i32, a.rect.1),
            specs[1].pos,
            "rechts am Eintrag wie unter X11"
        );
        win.pointer(PointerEvent::Cancel);
        win.pointer(PointerEvent::Cancel);
        assert!(win.popups(&wl).is_empty());
        // Testzugang: erst nach dem ersten Bild
        assert_eq!(parse_test_menu("20, 30"), Some((20, 30)));
        assert_eq!(parse_test_menu("20"), None);
        win.rendered = false;
        win.test_menu = Some((20, 30));
        assert!(win.popups(&wl).is_empty());
        win.render((120, 250));
        let specs = win.popups(&wl);
        assert_eq!(specs.len(), 1);
        assert_eq!(specs[0].pos, (20, 30));
        assert!(win.test_menu.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// BUG-106: „Sortieren nach Album“ gruppiert nach dem Album aus den Tags (nicht nach dem
    /// Ordner); eine andere Sortierung kehrt zu den Ordnern zurück; die Einstellung übersteht
    /// das Sichern und Wiederherstellen der Sitzung.
    #[test]
    fn sort_by_album_groups_by_album() {
        let (mut win, dir) = playlist_window("bug106");
        // Album-Tags der Dateien (Titeldaten je Pfad): 1, 3, 5 „Beta“, 2, 4 „Alpha“
        for (p, t) in win.live.as_mut().unwrap().tracks.iter_mut() {
            let n: u32 = p.file_stem().unwrap().to_str().unwrap().parse().unwrap();
            t.album = Some(if n % 2 == 1 { "Beta" } else { "Alpha" }.to_owned());
            t.artist = Some("Band".to_owned());
        }
        let groups = |w: &FormWindow| {
            let st = w.state();
            let data = jam_skin_engine::PlaylistData {
                entries: st.playlist.clone(),
                group_by_album: st.group_by_album,
                album_with_artist: st.album_with_artist,
                ..Default::default()
            };
            jam_skin_engine::playlist_groups(&data)
                .into_iter()
                .map(|(n, e)| (n, e.len()))
                .collect::<Vec<_>>()
        };
        win.update();
        assert_eq!(groups(&win), [("lieder".to_owned(), 5)], "vorher: Ordner");
        win.run_menu_command("sort.album");
        assert_eq!(
            groups(&win),
            [
                ("Band – Alpha".to_owned(), 2),
                ("Band – Beta".to_owned(), 3)
            ],
            "nach Album: Interpret – Album (BUG-106 Nachtrag)"
        );
        // Sitzung sichern und wiederherstellen: Gruppen nach Album bleiben
        {
            let s = &mut win.live.as_mut().unwrap().session;
            let json = s.snapshot().to_json();
            assert!(json.contains("group_by_album"), "{json}");
            s.restore(&jam_session::state::SessionState::from_json(&json).unwrap());
        }
        win.update();
        assert_eq!(groups(&win).len(), 2, "nach Wiederherstellen");
        win.run_menu_command("sort.title");
        assert_eq!(
            groups(&win),
            [("lieder".to_owned(), 5)],
            "andere Sortierung"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// W-6: Kontextmenü der Playlist „Alle Gruppen einklappen“ / „Alle Gruppen ausklappen“;
    /// verfügbar je nach Zustand, ein Fokus auf einem verborgenen Eintrag geht an den Kopf.
    #[test]
    fn playlist_menu_collapses_and_expands_all_groups() {
        let (mut win, dir) = playlist_window("w6");
        std::fs::create_dir_all(dir.join("andere")).unwrap();
        wav(&dir.join("andere/6.wav"), 8000, 5, "Sechs");
        win.dropped(vec![dir.join("andere")]);
        win.render((120, 250));
        let item = |w: &FormWindow, id: &str| {
            w.playlist_menu()
                .into_iter()
                .find(|m| m.id == id)
                .unwrap_or_else(|| panic!("{id} fehlt"))
        };
        let collapsed = |w: &FormWindow| w.list_form().key_playlist_ui().unwrap().collapsed;
        assert_eq!(collapsed(&win), [false, false]);
        assert_eq!(
            item(&win, "groups.collapse").text,
            "Alle Gruppen einklappen"
        );
        assert!(item(&win, "groups.collapse").enabled);
        assert!(!item(&win, "groups.expand").enabled);
        // Fokus auf Eintrag 2 (Gruppe 0)
        assert!(win.list_form_mut().key_playlist_select(&[1]));
        assert!(win.run_menu_command("groups.collapse").redraw);
        assert_eq!(collapsed(&win), [true, true]);
        let ui = win.list_form().key_playlist_ui().unwrap();
        assert_eq!(ui.focus, Some(jam_skin_engine::PlRowKind::Header(0)));
        assert!(!item(&win, "groups.collapse").enabled);
        assert_eq!(item(&win, "groups.expand").text, "Alle Gruppen ausklappen");
        assert!(item(&win, "groups.expand").enabled);
        assert!(win.render((120, 250)).is_some());
        assert!(win.run_menu_command("groups.expand").redraw);
        assert_eq!(collapsed(&win), [false, false]);
        assert!(!win.run_menu_command("groups.expand").redraw, "schon offen");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// U3: Rechtsklick in die Playlist öffnet das Kontextmenü an der Maus; Untermenü per
    /// Tastatur, Escape schließt das oberste, Klick außerhalb alle; ein Eintrag führt seinen
    /// Befehl aus.
    #[test]
    fn playlist_context_menu() {
        let (mut win, dir) = playlist_window("ctx");
        assert_eq!(titles(&win), ["Eins", "Zwei", "Drei", "Vier", "Fünf"]);
        // Eintrag 3: y = 50 + 25 + 2·32 + 16
        win.pointer(PointerEvent::Pressed(50, 155, PointerButton::Right));
        win.pointer(PointerEvent::Released(50, 155, PointerButton::Right));
        let specs = win.popups(&ENV);
        assert_eq!(specs.len(), 1);
        assert_eq!(specs[0].pos, (150, 255));
        let texts: Vec<&str> = win.menu().unwrap().levels()[0]
            .items
            .iter()
            .map(|i| i.text.as_str())
            .collect();
        assert_eq!(
            texts,
            [
                "Abspielen",
                "",
                "Hinzufügen",
                "",
                "Dateiinfo",
                "Dateiordner öffnen",
                "Bewertung",
                // H5d (Antwort zu 470)
                "Deaktivieren",
                // X4
                "Konvertieren …",
                // Y2
                "Sender speichern",
                // Y3 (ohne Radiostrom ausgegraut)
                "Aufnahme starten",
                "",
                // F6a (BUG-027): Untermenü „Entfernen“ (`ui-menus.md` §5: Removal ▸)
                "Entfernen",
                "Ausgewählte entfernen",
                "",
                "Sortieren",
                // W-6
                "",
                "Alle Gruppen einklappen",
                "Alle Gruppen ausklappen"
            ]
        );
        let h = specs[0].size.1 as i32;
        assert_eq!(h, 2 + 14 * 20 + 5 * 5 + 2);
        // ↓ ↓ → : Untermenü „Hinzufügen“ neben dem Eintrag
        win.key(Key::Down);
        win.key(Key::Down);
        win.key(Key::Right);
        let specs = win.popups(&ENV);
        assert_eq!(specs.len(), 2);
        let w0 = specs[0].size.0 as i32;
        assert_eq!(specs[1].pos, (150 + w0 - 2, 255 + 27 - 2));
        // Escape: oberstes zu, dann alle
        win.pointer(PointerEvent::Cancel);
        assert_eq!(win.popups(&ENV).len(), 1);
        win.pointer(PointerEvent::Cancel);
        assert!(win.popups(&ENV).is_empty());
        // Klick außerhalb schließt, ohne zu wirken
        win.pointer(PointerEvent::Pressed(50, 155, PointerButton::Right));
        win.popups(&ENV);
        let r = win.pointer(PointerEvent::Pressed(70, 20, PointerButton::Left));
        assert!(!r.close);
        assert!(win.popups(&ENV).is_empty());
        // „Ausgewählte entfernen“ per Maus
        win.pointer(PointerEvent::Pressed(50, 155, PointerButton::Right));
        win.popups(&ENV);
        let (x, y) = row_of(&win, 0, "Ausgewählte entfernen");
        win.popup_pointer(0, PointerEvent::Moved(x, y));
        win.popup_pointer(0, PointerEvent::Pressed(x, y, PointerButton::Left));
        win.popup_pointer(0, PointerEvent::Released(x, y, PointerButton::Left));
        assert!(win.popups(&ENV).is_empty());
        assert_eq!(titles(&win), ["Eins", "Zwei", "Vier", "Fünf"]);
        // Sortieren nach Titel, umkehren
        win.run_menu_command("sort.title");
        assert_eq!(titles(&win), ["Eins", "Fünf", "Vier", "Zwei"]);
        win.run_menu_command("sort.reverse");
        assert_eq!(titles(&win), ["Zwei", "Vier", "Fünf", "Eins"]);
        // Doppelte und nicht vorhandene entfernen
        win.add_paths(&[dir.join("lieder/2.wav")]);
        assert_eq!(titles(&win).len(), 5);
        win.run_menu_command("remove.duplicates");
        assert_eq!(titles(&win), ["Zwei", "Vier", "Fünf", "Eins"]);
        std::fs::remove_file(dir.join("lieder/4.wav")).unwrap();
        win.run_menu_command("remove.missing");
        assert_eq!(titles(&win), ["Zwei", "Fünf", "Eins"]);
        // Playlist-Liste: ein Radio-Eintrag, die Verwaltung der angezeigten Playlist (X2),
        // dann „Neue intelligente Playlist …“ (W5; ohne Bibliothek nicht verfügbar)
        let list = win.playlist_list_menu();
        assert_eq!(list.len(), 10);
        assert_eq!(list[0].mark, jam_skin_engine::menu::Mark::Radio);
        assert_eq!(list[2].id, "plm.new");
        assert_eq!(list[3].id, "plm.rename:0");
        assert_eq!(list[9].id, "smart.new");
        assert!(!list[9].enabled);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// V1: „Beim Schließen in den Infobereich“ schaltet um (Haken); ohne Infobereich beenden
    /// Schließen und `acMainExit` trotzdem (Rückfrage 193).
    #[test]
    fn close_to_tray_needs_tray() {
        let (mut win, dir) = playlist_window("tray");
        assert!(!win.close_to_tray());
        win.run_menu_command("tray.close");
        assert!(win.close_to_tray());
        let m = win.main_menu();
        let item = m.iter().find(|i| i.id == "tray.close").unwrap();
        assert_eq!(item.mark, jam_skin_engine::menu::Mark::Check);
        let r = win.close_requested();
        assert!(r.close && r.visible.is_none(), "ohne Infobereich beenden");
        assert!(!win.hidden());
        win.run_menu_command("tray.close");
        assert!(!win.close_to_tray());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// U3: Hauptmenü am Knopf `MenuBtn` (60, 34, 20, 14) → unter dem Knopf; „Immer im
    /// Vordergrund“ schaltet um und trägt einen Haken; Skinwechsel zur Laufzeit.
    #[test]
    fn main_menu_on_top_and_skins() {
        let (mut win, dir) = playlist_window("main");
        win.pointer(PointerEvent::Pressed(70, 40, PointerButton::Left));
        win.pointer(PointerEvent::Released(70, 40, PointerButton::Left));
        let specs = win.popups(&ENV);
        assert_eq!(specs[0].pos, (160, 148));
        let (x, y) = row_of(&win, 0, "Immer im Vordergrund");
        win.popup_pointer(0, PointerEvent::Moved(x, y));
        let r = win.popup_pointer(0, PointerEvent::Released(x, y, PointerButton::Left));
        assert_eq!(r.on_top, Some(true));
        let m = win.main_menu();
        let top = m.iter().find(|i| i.id == "ontop").unwrap();
        assert_eq!(top.mark, jam_skin_engine::menu::Mark::Check);
        // „Beenden“
        assert!(win.run_menu_command("quit").close);
        // Skins: zwei im Ordner, Radio am laufenden; Wechsel → neue Größe und Titel
        let skins = dir.join("skins");
        std::fs::create_dir_all(&skins).unwrap();
        std::fs::write(skins.join("A.acs5"), testskin::acs5_playlist()).unwrap();
        std::fs::write(skins.join("B.acs5"), testskin::acs5()).unwrap();
        win.set_skin(&skins.join("A.acs5"), Some(skins.clone()));
        let m = win.main_menu();
        let sub = m
            .iter()
            .find(|i| i.id == "skins")
            .unwrap()
            .submenu
            .clone()
            .unwrap();
        // H5c: zwei Skins, Trenner, „Skin installieren …“
        assert_eq!(sub.len(), 4);
        assert_eq!(sub[3].id, "skin.install");
        assert_eq!(sub[0].mark, jam_skin_engine::menu::Mark::Radio);
        assert_eq!(sub[1].mark, jam_skin_engine::menu::Mark::None);
        let r = win.run_menu_command(&sub[1].id);
        assert_eq!(r.resize, Some(testskin::SIZE));
        assert!(win.title().contains('B'), "{}", win.title());
        assert_eq!(win.skin_path(), Some(skins.join("B.acs5").as_path()));
        assert_eq!(titles(&win).len(), 5, "Sitzung bleibt");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// V5: Dialog „Einstellungen“ über Strg+P und das Hauptmenü; Sprache Englisch wirkt sofort
    /// auf die Menüs, Skinwechsel aus dem Dialog, Lautstärkeschritt, neu belegtes Kürzel;
    /// alles steht danach in `settings.json`.
    #[test]
    fn settings_dialog_applies_and_saves() {
        use crate::i18n::{self, Lang};
        use crate::settingswin::{Page, RowId, Target, SETTINGS_KEY, SETTINGS_SIZE};
        let (mut win, dir) = playlist_window("settings");
        let skins = dir.join("skins");
        std::fs::create_dir_all(&skins).unwrap();
        std::fs::write(skins.join("A.acs5"), testskin::acs5_playlist()).unwrap();
        std::fs::write(skins.join("B.acs5"), testskin::acs5()).unwrap();
        win.set_skin(&skins.join("A.acs5"), Some(skins.clone()));
        let file = dir.join("settings.json");
        win.set_settings(
            jam_session::settings::Settings::default(),
            Some(file.clone()),
        );
        let ctrl = KeyModifiers {
            ctrl: true,
            ..KeyModifiers::default()
        };
        // Strg+P öffnet
        win.modifiers(ctrl);
        assert!(win.key(Key::Char('p')).redraw);
        win.modifiers(KeyModifiers::default());
        let spec = win
            .extra_windows(&ENV)
            .into_iter()
            .find(|s| s.key == SETTINGS_KEY)
            .expect("Dialog offen");
        assert_eq!(spec.size, SETTINGS_SIZE);
        assert!(spec.title.starts_with("Einstellungen"));
        assert!(win.render_extra(SETTINGS_KEY, SETTINGS_SIZE).is_some());
        // Lautstärkeschritt 2 → 5 %
        let a = win
            .settings_pane()
            .unwrap()
            .activate(Target::Next(RowId::VolumeStep));
        win.settings_action(a);
        win.session().unwrap().player().set_volume(0.5);
        win.key(Key::Char('+'));
        let vol = win.session().unwrap().player().volume();
        assert!((vol - 0.55).abs() < 1e-4, "{vol}");
        // W-1: Lautstärkeregler logarithmisch → linear → gehörrichtig, sofort und in der Sitzung
        let curve = |w: &mut FormWindow| w.session().unwrap().player().dsp().volume_curve;
        assert_eq!(curve(&mut win), jam_dsp::VolumeCurve::Logarithmic);
        for want in [jam_dsp::VolumeCurve::Linear, jam_dsp::VolumeCurve::Loudness] {
            let a = win
                .settings_pane()
                .unwrap()
                .activate(Target::Next(RowId::VolumeCurve));
            win.settings_action(a);
            assert_eq!(curve(&mut win), want);
        }
        let json = win.session().unwrap().snapshot().to_json();
        assert!(json.contains("Loudness"), "{json}");
        // Oberfläche: Sprache Englisch → Menüs englisch
        let a = win
            .settings_pane()
            .unwrap()
            .activate(Target::Page(Page::Interface));
        win.settings_action(a);
        assert_eq!(win.playlist_menu()[0].text, "Abspielen");
        let a = win
            .settings_pane()
            .unwrap()
            .activate(Target::Next(RowId::Language));
        win.settings_action(a);
        assert_eq!(i18n::lang(), Lang::En);
        assert_eq!(win.playlist_menu()[0].text, "Play");
        assert!(win.main_menu().iter().any(|i| i.text == "Settings …"));
        assert!(win.render_extra(SETTINGS_KEY, SETTINGS_SIZE).is_some());
        // Skin B sofort
        let a = win
            .settings_pane()
            .unwrap()
            .activate(Target::Next(RowId::Skin));
        let r = win.settings_action(a);
        assert_eq!(r.resize, Some(testskin::SIZE));
        assert_eq!(win.skin_path(), Some(skins.join("B.acs5").as_path()));
        assert_eq!(
            win.settings_pane().unwrap().model.skin.as_deref(),
            Some(skins.join("B.acs5").as_path())
        );
        // Kürzel „Einstellungen“ auf Strg+E
        let k = crate::keys::ACTIONS
            .iter()
            .position(|a| a.0 == "settings")
            .unwrap();
        let p = win.settings_pane().unwrap();
        p.activate(Target::Page(Page::Shortcuts));
        p.activate(Target::Key(k));
        let a = p.key(Some(Key::Char('e')), ctrl);
        win.settings_action(a);
        // gespeichert
        let saved = jam_session::settings::Settings::load(&file).unwrap();
        assert_eq!(saved.language.as_deref(), Some("en"));
        assert_eq!(saved.volume_step, 5);
        assert_eq!(
            saved.shortcuts.get("settings").map(String::as_str),
            Some("Ctrl+e")
        );
        // schließen (Escape), Strg+E öffnet wieder, Strg+P nicht mehr
        let a = win
            .settings_pane()
            .unwrap()
            .key(Some(Key::Escape), KeyModifiers::default());
        win.settings_action(a);
        assert!(win.settings_pane().is_none());
        win.modifiers(ctrl);
        win.key(Key::Char('p'));
        assert!(win.settings_pane().is_none());
        win.key(Key::Char('e'));
        assert!(win.settings_pane().is_some());
        win.modifiers(KeyModifiers::default());
        // über das Hauptmenü
        win.close_settings();
        win.run_menu_command("settings");
        assert!(win.settings_pane().is_some());
        i18n::set_lang(Lang::De);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// BUG-103: Eine Podcast-Folge zeigt im Player den Titel der Folge, den Podcast als Album
    /// und den Autor als Interpret – auch wenn die Datei-Tags nur den Podcast nennen. Andere
    /// Playlists behalten die Angaben der Datei.
    #[test]
    fn podcast_episode_shows_episode_title() {
        use jam_audio::Player;
        use jam_core::AudioSpec;
        let dir = std::env::temp_dir().join(format!("jam-bug103-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("folge-7.wav");
        wav(&f, 8000, 5, "Mein Podcast");
        let (p, pipe) = Player::offline(AudioSpec::new(8000, 1));
        let alive = std::sync::Arc::new(());
        idle_output(pipe, std::sync::Arc::downgrade(&alive));
        let mut s = Session::new(p, 1);
        let mut shown = |name: &str| {
            let id = s.playlists.create(name);
            let e = s
                .playlists
                .get_mut(id)
                .unwrap()
                .add([jam_playlist::Entry {
                    location: Some(jam_playlist::Location::File(f.clone())),
                    title: Some("Folge 7: Neues".into()),
                    artist: Some("Autorin".into()),
                    album: Some("Mein Podcast".into()),
                    ..Default::default()
                }])
                .unwrap()[0];
            s.play_item(jam_playlist::ItemRef {
                playlist: id,
                entry: e,
            });
            let start = std::time::Instant::now();
            while s.now_playing().is_none_or(|(i, _)| i.playlist != id)
                && start.elapsed() < Duration::from_secs(5)
            {
                s.poll();
                std::thread::sleep(Duration::from_millis(5));
            }
            let t = playback_state(&s, &mut HashMap::new()).track.unwrap();
            (t.title, t.artist, t.album)
        };
        let some = |v: &str| Some(v.to_owned());
        assert_eq!(
            shown(pcctl::PODCAST_PLAYLIST),
            (
                some("Folge 7: Neues"),
                some("Autorin"),
                some("Mein Podcast")
            )
        );
        // gewöhnliche Playlist: Titel aus der Datei
        assert_eq!(shown("Default").0, some("Mein Podcast"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// U3: Tastenkürzel (Rückfrage 167): Leertaste, Strg+→, →/←, +/−.
    #[test]
    fn playback_shortcuts() {
        let (mut win, dir) = playlist_window("keys");
        let vol = |w: &mut FormWindow| w.session().unwrap().player().volume();
        win.session().unwrap().player().set_volume(0.5);
        win.key(Key::Char('+'));
        assert!((vol(&mut win) - 0.52).abs() < 1e-4);
        win.key(Key::Char('-'));
        win.key(Key::Char('-'));
        assert!((vol(&mut win) - 0.48).abs() < 1e-4);
        // Leertaste im Stopp: abspielen, der erste Titel wird hörbar. N4: geprüft wird der
        // hörbare Titel mit Wartehilfe – die Navigation folgt dem Decoder, der Titel vorausliest
        // (in make ci war sie schon zwei weiter, „nächster“ landete wieder dort)
        assert_eq!(win.state().playlist_current, None);
        win.key(Key::Space);
        current_becomes(&mut win, 0);
        win.modifiers(KeyModifiers {
            ctrl: true,
            ..KeyModifiers::default()
        });
        win.key(Key::Right);
        current_becomes(&mut win, 1);
        win.modifiers(KeyModifiers::default());
        win.key(Key::Right);
        win.key(Key::Left);
        // Menü offen: Pfeile gehen ans Menü, nicht an die Wiedergabe
        win.pointer(PointerEvent::Pressed(50, 155, PointerButton::Right));
        win.popups(&ENV);
        win.key(Key::Char('+'));
        assert!((vol(&mut win) - 0.48).abs() < 1e-4);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Fenster mit dem Such-Testskin (V4) und fünf eigenen Titeln.
    fn search_window(tag: &str) -> (FormWindow, PathBuf) {
        use jam_audio::Player;
        use jam_core::AudioSpec;

        let dir = std::env::temp_dir().join(format!("jam-v4-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("lieder")).unwrap();
        let titles = [
            "Morning Light",
            "Quiet River",
            "Night Drive",
            "Open Road",
            "Last Call",
        ];
        for (n, t) in titles.iter().enumerate() {
            wav(&dir.join(format!("lieder/{}.wav", n + 1)), 8000, 5, t);
        }
        let (skin, _) = load_skin(&testskin::acs5_search()).unwrap();
        let mut win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        win.search_clip.local_only = true;
        win.set_opener(Box::new(|| {
            let (p, pipe) = Player::offline(AudioSpec::new(8000, 1));
            std::mem::forget(pipe);
            Ok(Session::new(p, 1))
        }));
        win.dropped(vec![dir.join("lieder")]);
        win.render((120, 250));
        (win, dir)
    }

    /// Zeilen der Playlist und ausgewählte Einträge.
    fn rows_and_selection(w: &FormWindow) -> (usize, Vec<usize>) {
        let f = w.list_form();
        let (forms, node) = f.key_playlist().unwrap();
        let f = f.target_form(&forms).unwrap();
        (
            f.playlist_rows(node).0.len(),
            f.playlist_ui(node).selected_items(),
        )
    }

    fn type_text(w: &mut FormWindow, s: &str) {
        for c in s.chars() {
            let t = c.to_string();
            w.text_key(Some(Key::Char(c.to_ascii_lowercase())), Some(&t));
        }
    }

    /// V4 (`skin-list-controls.md` §3.8): Strg+F bzw. Klick ins Feld, Tippen filtert und wählt
    /// den ersten Treffer, Escape leert (Auswahl bleibt), zweites Escape nimmt den Fokus;
    /// ↵ spielt den Treffer; Klick in die Playlist nimmt den Fokus.
    #[test]
    fn quick_search_keys() {
        let (mut win, dir) = search_window("keys");
        assert_eq!(rows_and_selection(&win).0, 6);
        assert!(!win.wants_text());
        win.modifiers(KeyModifiers {
            ctrl: true,
            ..KeyModifiers::default()
        });
        assert!(win.key(Key::Char('f')).redraw);
        win.modifiers(KeyModifiers::default());
        assert!(win.wants_text());
        type_text(&mut win, "Riv");
        assert_eq!(win.form.quick_search().text, "Riv");
        assert_eq!(rows_and_selection(&win), (3, vec![1]));
        // Rücktaste, ←, Einfügen in der Mitte
        win.text_key(Some(Key::Backspace), None);
        assert_eq!(win.form.quick_search().text, "Ri");
        win.text_key(Some(Key::Left), None);
        type_text(&mut win, "x");
        assert_eq!(win.form.quick_search().text, "Rxi");
        assert_eq!(rows_and_selection(&win).0, 0);
        // Escape: leer, alles sichtbar, Auswahl bleibt, Fokus bleibt
        win.text_key(Some(Key::Escape), None);
        assert_eq!(win.form.quick_search().text, "");
        assert_eq!(rows_and_selection(&win), (6, vec![1]));
        assert!(win.wants_text());
        win.text_key(Some(Key::Escape), None);
        assert!(!win.wants_text());
        // Klick ins Feld (Fenster: Playlist ab y 50)
        let (x, y, _, h) = testskin::SEARCH_EDIT;
        win.pointer(PointerEvent::Pressed(
            x + 20,
            50 + y + h / 2,
            PointerButton::Left,
        ));
        win.pointer(PointerEvent::Released(
            x + 20,
            50 + y + h / 2,
            PointerButton::Left,
        ));
        assert!(win.wants_text());
        type_text(&mut win, "ROAD");
        assert_eq!(rows_and_selection(&win), (2, vec![3]));
        // Leertaste ist Text, keine Wiedergabe
        type_text(&mut win, " ");
        assert_eq!(win.form.quick_search().text, "ROAD ");
        win.text_key(Some(Key::Backspace), None);
        win.text_key(Some(Key::Enter), None);
        win.update();
        assert_eq!(win.state().playlist_current, Some(3));
        // Klick in die Playlist: Fokus weg, Filter bleibt
        win.pointer(PointerEvent::Pressed(50, 80, PointerButton::Left));
        win.pointer(PointerEvent::Released(50, 80, PointerButton::Left));
        assert!(!win.wants_text());
        assert_eq!(win.form.quick_search().text, "ROAD");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// V4: Klick auf die `VisualDisplay` schaltet aus → Spektrum → Oszilloskop → aus; die
    /// Wahl wird in der Sitzung gespeichert und beim Start übernommen.
    #[test]
    fn visual_display_mode_in_session() {
        use jam_skin_engine::VisualMode;
        let (mut win, dir) = search_window("vis");
        assert!(win.form.has_visual(), "Wellenform braucht den Takt");
        let (x, y, w, h) = testskin::VIS;
        let click = |win: &mut FormWindow| {
            win.pointer(PointerEvent::Pressed(
                x + w / 2,
                50 + y + h / 2,
                PointerButton::Left,
            ));
            win.pointer(PointerEvent::Released(
                x + w / 2,
                50 + y + h / 2,
                PointerButton::Left,
            ));
        };
        assert_eq!(win.window_layout().visualization, None);
        click(&mut win);
        assert_eq!(win.form.visual_mode(), VisualMode::Spectrum);
        click(&mut win);
        assert_eq!(win.form.visual_mode(), VisualMode::Scope);
        let l = win.window_layout();
        assert_eq!(l.visualization.as_deref(), Some("scope"));
        let (mut other, dir2) = search_window("vis2");
        other.restore_layout(&l);
        assert_eq!(other.form.visual_mode(), VisualMode::Scope);
        click(&mut win);
        assert_eq!(win.form.visual_mode(), VisualMode::Off);
        assert_eq!(win.window_layout().visualization, None);
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&dir2);
    }

    /// W1: Bibliothek im Hauptprogramm: Musikordner aus den Einstellungen, Einlesen, gezählte
    /// Wiedergabe (ab der Hälfte), Bewertung im Zustand der Oberfläche; Seite „Bibliothek“ im
    /// Dialog: Ordner entfernen und über die Dateiauswahl wieder hinzufügen.
    #[test]
    fn library_counts_plays_and_shows_rating() {
        use crate::settingswin::{Action, Change, Page, Target};
        use jam_audio::Player;
        use jam_core::AudioSpec;
        use jam_desktop::chooser::Choice;
        use jam_library::{Library, LibraryService};

        let dir = std::env::temp_dir().join(format!("jam-w1-lib-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let music = dir.join("m");
        std::fs::create_dir_all(&music).unwrap();
        let a = music.join("a.wav");
        wav(&a, 8000, 10, "Eins");
        let (player, mut pipe) = Player::offline(AudioSpec::new(8000, 1));
        player.set_volume(0.0);
        let mut session = Session::new(player, 1);
        let id = session.playlists.create("Default");
        session
            .playlists
            .get_mut(id)
            .unwrap()
            .add([jam_playlist::Entry::file(&a)])
            .unwrap();
        let (skin, _) = load_skin(&testskin::acs5()).unwrap();
        let mut win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        win.attach(session);
        let settings_file = dir.join("settings.json");
        let settings = jam_session::settings::Settings {
            library_folders: vec![music.to_str().unwrap().into()],
            ..Default::default()
        };
        win.set_settings(settings, Some(settings_file.clone()));
        let (lib, warn) = LibraryService::open(Some(dir.join("library/library.json")));
        assert_eq!(warn, None);
        let lib = Arc::new(lib);
        win.set_library(lib.clone());
        assert!(win.library().is_some());
        assert!(lib.wait_idle(Duration::from_secs(30)));
        assert_eq!(lib.read(Library::len), 1);
        assert_eq!(lib.set_rating(&a, 4, false), Ok(true));
        // abspielen, bis die Wiedergabe gezählt ist (1 s Titel: nach 0,5 s)
        assert!(win.session().unwrap().play());
        let plays = || lib.read(|l| l.get(&a).map_or(0, |t| t.stats.play_count));
        let mut buf = vec![0f32; 80];
        let mut shown = None;
        let start = Instant::now();
        while plays() == 0 {
            assert!(start.elapsed() < Duration::from_secs(20), "nicht gezählt");
            pipe.pull(&mut buf);
            std::thread::sleep(Duration::from_millis(10));
            win.tick();
            if let Some(t) = &win.state().track {
                shown = shown.or(t.rating);
            }
        }
        assert_eq!(shown, Some(4));
        assert_eq!(plays(), 1);
        assert!(lib.read(|l| l.get(&a).unwrap().stats.last_played.is_some()));
        // Dialog, Seite „Bibliothek“
        win.open_settings();
        let p = win.settings_pane().unwrap();
        assert_eq!(p.activate(Target::Page(Page::Library)), Action::Redraw);
        let m = p.model.library.clone().unwrap();
        assert_eq!((m.folders.len(), m.count), (1, 1));
        assert!(p.render(crate::settingswin::SETTINGS_SIZE).is_some());
        // Ordner entfernen: Bibliothek leer, Einstellung gespeichert
        win.settings_action(Action::Apply(Change::LibraryRemove(0)));
        assert!(lib.wait_idle(Duration::from_secs(30)));
        assert_eq!(lib.read(Library::len), 0);
        let saved = std::fs::read_to_string(&settings_file).unwrap();
        assert!(!saved.contains("library_folders"), "{saved}");
        // über die Dateiauswahl wieder hinzufügen: Statistik kommt zurück
        assert!(win.chosen(
            menus::AfterChoose::LibraryFolder,
            Choice::Chosen(vec![music.clone()])
        ));
        assert!(lib.wait_idle(Duration::from_secs(30)));
        assert_eq!(plays(), 1);
        assert_eq!(lib.rating(&a), Some(4));
        let saved = std::fs::read_to_string(&settings_file).unwrap();
        assert!(saved.contains("library_folders"), "{saved}");
        win.tick();
        let m = win.settings_pane().unwrap().model.library.clone().unwrap();
        assert_eq!((m.folders.len(), m.count), (1, 1));
        lib.shutdown();
        assert!(dir.join("library/library.json").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// BUG-092: Wiederholen und Zufall wirken sofort – Knopfzustand und der schon vorab
    /// eingereihte nächste Titel (Ende des laufenden Titels); „Weiter“ folgt dem neuen Plan.
    #[test]
    fn repeat_and_shuffle_apply_at_once() {
        let (mut win, dir) = playlist_window("bug092");
        act(&mut win, "acPlayerPlayPause");
        use jam_playlist::ItemRef;
        let sess = |w: &FormWindow| -> (Option<ItemRef>, Option<ItemRef>) {
            let s = &w.live.as_ref().unwrap().session;
            (s.nav.current(), s.enqueued())
        };
        // N4: die Navigation folgt dem Decoder, der ohne Abnehmer der Ausgabe noch Titel
        // vorausliest – verglichen wird daher je mit dem Stand nach der Aktion, nicht mit
        // einem früher gelesenen (in make ci war der Decoder dazwischen einen weiter)
        let planned = |w: &mut FormWindow| {
            let s = &mut w.live.as_mut().unwrap().session;
            s.nav.peek(jam_playlist::Advance::Auto, &s.playlists)
        };
        let (cur, next) = sess(&win);
        let cur = cur.expect("spielt");
        assert!(next.is_some_and(|n| n != cur), "{next:?}");
        act(&mut win, "acPlayerRepeat");
        assert!(win.state().repeat, "Knopf sofort an");
        let (cur, next) = sess(&win);
        assert!(cur.is_some());
        assert_eq!(next, cur, "Titelwiederholung gilt am Ende dieses Titels");
        act(&mut win, "acPlayerRepeat");
        assert!(!win.state().repeat);
        let (cur, next) = sess(&win);
        assert!(next.is_some() && next != cur, "{next:?}");
        assert_eq!(next, planned(&mut win));
        act(&mut win, "acPlayerShuffle");
        assert!(win.state().shuffle, "Knopf sofort an");
        let p = planned(&mut win);
        assert_eq!(sess(&win).1, p, "eingereiht nach dem neuen Modus");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// H5c (Antwort 451 Nr. 3): A-B-Wiederholung, Visualisierung, eigene Namen `cmd.…`,
    /// `prvVolume` als Knopf, DSP-Hinweis.
    #[test]
    fn extra_commands_ab_visual_and_names() {
        let (mut win, dir) = playlist_window("h5c-ab");
        // gestoppt: A-B tut nichts
        act(&mut win, "acPlayerRepeatPartAB");
        assert_eq!(win.ab_repeat().a, None);
        act(&mut win, "cmd.PlayerRepeatPartAB");
        assert!(win.commands.unknown().is_empty());
        // Visualisierung vor und zurück
        let m0 = win.form.visual_mode();
        act(&mut win, "acVisualNext");
        assert_eq!(win.form.visual_mode(), m0.next());
        act(&mut win, "cmd.VisualPrev");
        assert_eq!(win.form.visual_mode(), m0);
        // `prvVolume` als Knopf: stumm und wieder laut
        let vol = |w: &FormWindow| w.live.as_ref().unwrap().session.player().volume();
        let v0 = vol(&win);
        act(&mut win, "prvVolume");
        assert_eq!(vol(&win), 0.0);
        act(&mut win, "prvVolume");
        assert_eq!(vol(&win), v0);
        act(&mut win, "DSPPluginInfo");
        assert!(
            win.commands.unknown().is_empty(),
            "{:?}",
            win.commands.unknown()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// H5c (Antwort 451 Nr. 4): eigene Inhalte für die noch unbekannten Menüs.
    #[test]
    fn extra_menus_have_items() {
        use jam_skin_engine::{MenuRequest, PopupMenu};
        let (mut win, dir) = playlist_window("h5c-menus");
        for m in jam_skin_engine::EXTRA_MENUS {
            assert!(
                matches!(PopupMenu::parse(m), Some(PopupMenu::Extra(_))),
                "{m}"
            );
            let items = win.menu_items(MenuRequest::Button(PopupMenu::parse(m).unwrap(), 0, 0));
            assert!(!items.is_empty(), "{m}");
        }
        let jump = win.extra_menu_items("pmJump").unwrap();
        assert!(jump.iter().any(|i| i.id == "search.quick"));
        // Darstellung über das Menü wählen
        assert!(win.run_menu_command("vis:scope").redraw);
        assert_eq!(win.form.visual_mode(), jam_skin_engine::VisualMode::Scope);
        assert!(win.extra_menu_items("pmUnbekannt").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// H5c (Antwort 451 Nr. 1): Pins von Elementen anderer Formulare erreichen das Fenster,
    /// das sie hat; unbekannte Elemente ändern nichts.
    #[test]
    fn set_pin_reaches_window_with_element() {
        let skin = testskin::skin_with_forms();
        let mut win = FormWindow::load(&skin, "AIMPMainForm", "t".into()).unwrap();
        let h = Handler(win.commands.clone());
        assert!(win.form.find("MainCover").unwrap().visible);
        assert!(h.set_pin("MainCover", "Visible", &jam_skin_engine::ExprValue::Int(0)));
        let mut r = Reaction::default();
        win.run_commands(&mut r);
        assert!(r.redraw);
        assert!(!win.form.find("MainCover").unwrap().visible);
        assert!(h.set_pin("Nirgends", "Visible", &jam_skin_engine::ExprValue::Int(0)));
        let mut r = Reaction::default();
        win.run_commands(&mut r);
        assert!(!r.redraw);
    }

    fn act(w: &mut FormWindow, name: &str) -> Reaction {
        assert!(Handler(w.commands.clone()).execute(name), "{name}");
        let mut r = Reaction::default();
        w.run_commands(&mut r);
        w.update();
        r
    }

    fn menu_texts(items: &[jam_skin_engine::menu::MenuItem]) -> Vec<String> {
        items.iter().map(|i| i.text.clone()).collect()
    }

    /// F6a: Aktionen des Katalogs an Knöpfen führen den passenden Menübefehl aus (Sortieren,
    /// Entfernen, Playlists wechseln, Vordergrund, Bibliothek, Minimieren); unbekannte werden
    /// mit dem eigenen Namen gemeldet (BUG-036).
    #[test]
    fn catalog_actions_run_menu_commands() {
        let (mut win, dir) = playlist_window("f6a-actions");
        act(&mut win, "acPlaylistSortByTitle");
        assert_eq!(titles(&win), ["Drei", "Eins", "Fünf", "Vier", "Zwei"]);
        act(&mut win, "acPlaylistReverse");
        assert_eq!(titles(&win), ["Zwei", "Vier", "Fünf", "Eins", "Drei"]);
        // BUG-028: nach Ordner (Pfad 1.wav … 5.wav)
        assert!(win.run_menu_command("sort.folder").redraw);
        assert_eq!(titles(&win), ["Eins", "Zwei", "Drei", "Vier", "Fünf"]);
        // Umschalter mit Zustand am Knopf (`State`)
        let r = act(&mut win, "acMainStayOnTop");
        assert_eq!(r.on_top, Some(true));
        assert_eq!(
            win.form
                .pin_value("acMainStayOnTop", "State")
                .map(|v| v.is_true()),
            Some(true)
        );
        assert_eq!(act(&mut win, "acMainStayOnTop").on_top, Some(false));
        assert!(act(&mut win, "AIMPMainForm.Minimize").minimize);
        // H5c: `<Formular>.Maximize` schaltet Maximieren um
        assert!(act(&mut win, "AIMPMainForm.Maximize").maximize);
        // Entfernen: nicht ausgewählte, dann alle
        win.list_form_mut().key_down(ListKey::End);
        let sel = win.list_form().key_playlist_ui().unwrap().selected_items();
        assert_eq!(sel, [4]);
        act(&mut win, "acPlaylistDeleteNonSelected");
        assert_eq!(titles(&win), ["Fünf"]);
        act(&mut win, "acPlaylistDeleteAll");
        assert!(titles(&win).is_empty());
        // unbekannt: eigener Name in der Meldung
        assert!(!Handler(win.commands.clone()).execute("AIMPMainForm.Gibts"));
        assert_eq!(
            win.commands.unknown(),
            ["Aktion „JAMPMainForm.Gibts“".to_owned()]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// H5d (Antwort zu 453–472): `<Formular>.Visible` blendet ein eingebettetes Formular aus
    /// und wieder ein; `AIMPMainForm.Pin` schaltet „Immer im Vordergrund“; unbekannte Fenster
    /// werden gemeldet.
    #[test]
    fn window_visible_and_pin_on_form_names() {
        let (mut win, dir) = playlist_window("h5d-winvis");
        let shown = |w: &FormWindow| {
            w.form
                .pin_value("PlaylistFrame", "Visible")
                .map(|v| v.is_true())
        };
        assert_eq!(shown(&win), Some(true));
        assert!(act(&mut win, "PlaylistFrame.Visible").redraw);
        assert_eq!(shown(&win), Some(false));
        act(&mut win, "playlistframe.visible");
        assert_eq!(shown(&win), Some(true));
        assert_eq!(act(&mut win, "AIMPMainForm.Pin").on_top, Some(true));
        assert_eq!(act(&mut win, "JAMPMainForm.Pin").on_top, Some(false));
        act(&mut win, "Visualizer.Visible");
        assert_eq!(
            win.commands.unknown(),
            ["Fenster „Visualizer.Visible“".to_owned()]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// F6a (BUG-027/028/033): Inhalt der Menüs „Entfernen“, „Sortieren“ und „Lesezeichen“;
    /// ein Lesezeichen wird angelegt und wieder abgespielt.
    #[test]
    fn delete_sort_and_bookmark_menus() {
        let (mut win, dir) = playlist_window("f6a-menus");
        let del = win.menu_items(MenuRequest::Button(
            jam_skin_engine::PopupMenu::Delete,
            0,
            0,
        ));
        assert_eq!(
            menu_texts(&del),
            [
                "Ausgewählte entfernen",
                "Nicht ausgewählte entfernen",
                "Doppelte entfernen",
                "Nicht vorhandene entfernen",
                "",
                "Alle entfernen"
            ]
        );
        let sort = win.menu_items(MenuRequest::Button(
            jam_skin_engine::PopupMenu::Sorting,
            0,
            0,
        ));
        let st = menu_texts(&sort);
        assert!(st.iter().any(|t| t == "nach Album"), "{st:?}");
        assert!(st.iter().any(|t| t == "nach Ordner"), "{st:?}");
        let bm = win.menu_items(MenuRequest::Button(
            jam_skin_engine::PopupMenu::Bookmarks,
            0,
            0,
        ));
        assert_eq!(
            menu_texts(&bm),
            [
                "(keine Lesezeichen)",
                "",
                "Lesezeichen hinzufügen",
                "Lesezeichen entfernen"
            ]
        );
        // ohne laufenden Titel nicht verfügbar; ohne Lesezeichen nichts zu entfernen
        assert!(!bm[2].enabled);
        assert!(!bm[3].enabled);
        // Lesezeichen auf Titel 3 (wie von „Lesezeichen hinzufügen“ angelegt); N4: in der
        // Mitte des 0,5 s langen Titels – hinter dem Ende ginge es zum nächsten weiter
        let session = &mut win.live.as_mut().unwrap().session;
        session.bookmarks.add(jam_playlist::Bookmark {
            name: "Mitte von Drei".into(),
            location: jam_playlist::Location::File(dir.join("lieder/3.wav")),
            range: None,
            position: Duration::from_millis(250),
            kind: Default::default(),
        });
        let bm = win.menu_items(MenuRequest::Button(
            jam_skin_engine::PopupMenu::Bookmarks,
            0,
            0,
        ));
        assert_eq!(
            menu_texts(&bm),
            [
                "Mitte von Drei",
                "",
                "Lesezeichen hinzufügen",
                "Lesezeichen entfernen"
            ]
        );
        assert_eq!(bm[0].id, "bookmark:0");
        // W-3: Art als Kennzeichen
        assert_eq!(bm[0].shortcut.as_deref(), Some("Datei"));
        // BUG-102: Untermenü „Lesezeichen entfernen“ mit je einem Eintrag
        assert!(bm[3].enabled);
        let sub = bm[3].submenu.as_ref().expect("Untermenü");
        assert_eq!(menu_texts(sub), ["Mitte von Drei"]);
        assert_eq!(sub[0].id, "bookmark.del:0");
        // BUG-054 (H5e, R8): jede Prüfung des aktuellen Titels wartet auf die Meldung
        // (`current_becomes`); anderen Titel spielen, dann das Lesezeichen
        win.commands.push(Command::PlayEntry(0));
        let mut r = Reaction::default();
        win.run_commands(&mut r);
        current_becomes(&mut win, 0);
        assert!(win.run_menu_command("bookmark:0").redraw);
        current_becomes(&mut win, 2);
        // Datei in keiner Playlist: wird angehängt
        let session = &mut win.live.as_mut().unwrap().session;
        session.bookmarks.add(jam_playlist::Bookmark {
            name: "Neu".into(),
            location: jam_playlist::Location::File(
                dir.join("lieder/1.wav").with_file_name("x.wav"),
            ),
            range: None,
            position: Duration::ZERO,
            kind: Default::default(),
        });
        std::fs::copy(dir.join("lieder/1.wav"), dir.join("lieder/x.wav")).unwrap();
        assert!(win.run_menu_command("bookmark:1").redraw);
        assert_eq!(win.state().playlist.len(), 6);
        current_becomes(&mut win, 5);
        // BUG-102: Entfernen über das Menü; das andere bleibt
        assert!(win.run_menu_command("bookmark.del:0").redraw);
        let names = |w: &mut FormWindow| -> Vec<String> {
            w.session()
                .unwrap()
                .bookmarks
                .all()
                .iter()
                .map(|b| b.name.clone())
                .collect()
        };
        assert_eq!(names(&mut win), ["Neu"]);
        assert!(win.run_menu_command("bookmark.del:0").redraw);
        assert!(names(&mut win).is_empty());
        assert!(!win.run_menu_command("bookmark.del:0").redraw);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// F6a (BUG-036/037): `acMainStayOnTop` und `acUtilsAudioLibrary` schalten um, ihr Pin
    /// `State` folgt dem Zustand (Knopf zeigt ihn).
    #[test]
    fn library_action_and_state() {
        // F6b (Bedienprobe 414, Titelleiste Knopf 2): `acOptions` öffnet das
        // Einstellungsfenster als weiteres Fenster mit Bild
        {
            let (skin, _) = load_skin(&testskin::acs5()).unwrap();
            let mut win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
            win.render((300, 300));
            act(&mut win, "acOptions");
            let specs = win.extra_windows(&ENV);
            let s = specs
                .iter()
                .find(|s| s.key == crate::settingswin::SETTINGS_KEY)
                .expect("Einstellungsfenster");
            assert!(win.render_extra(s.key, s.size).is_some(), "ohne Bild");
        }
        let (skin, _) = load_skin(&testskin::acs5_forms()).unwrap();
        let mut win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        win.render((300, 300));
        assert!(!win.library_open());
        act(&mut win, "acUtilsAudioLibrary");
        assert!(win.library_open());
        let st = |w: &FormWindow, a: &str| w.form.pin_value(a, "State").map(|v| v.is_true());
        assert_eq!(st(&win, "acUtilsAudioLibrary"), Some(true));
        act(&mut win, "acUtilsAudioLibrary");
        assert!(!win.library_open());
        assert_eq!(st(&win, "acUtilsAudioLibrary"), Some(false));
        assert_eq!(st(&win, "acMainStayOnTop"), Some(false));
        act(&mut win, "acMainStayOnTop");
        assert_eq!(st(&win, "acMainStayOnTop"), Some(true));
        // Knopf an den Zustand gebunden (`….State` als Aktion): ebenso
        act(&mut win, "acUtilsAudioLibrary.State");
        assert!(win.library_open());
    }

    /// F6a (BUG-029): `acSearchQuick` fokussiert die Schnellsuche, ein zweites Mal geht es zum
    /// nächsten Treffer; `acSearchAdvanced` öffnet den Dialog, der alle Playlists durchsucht.
    /// BUG-030: die Markierung im Suchfeld ist in `SelectionColor` (Vorgabe) zu sehen.
    #[test]
    fn search_actions_and_selection() {
        let (mut win, dir) = search_window("f6a");
        act(&mut win, "acSearchQuick");
        assert!(win.wants_text());
        type_text(&mut win, "o");
        let (_, sel) = rows_and_selection(&win);
        act(&mut win, "acSearchQuick");
        let (_, sel2) = rows_and_selection(&win);
        assert_ne!(sel, sel2, "nächster Treffer");
        // Markierung: Umschalt+Pos1
        let blue = |w: &mut FormWindow| {
            w.frame((120, 250))
                .unwrap()
                .iter()
                .any(|p| p & 0xFF_FFFF == jam_ui::TEXT_SELECTION & 0xFF_FFFF)
        };
        assert!(!blue(&mut win));
        win.modifiers(KeyModifiers {
            shift: true,
            ..KeyModifiers::default()
        });
        win.text_key(Some(Key::Home), None);
        win.modifiers(KeyModifiers::default());
        assert_eq!(win.form.quick_search().anchor, Some(1));
        assert!(blue(&mut win), "Markierung nicht sichtbar");
        // erweiterte Suche
        win.text_key(Some(Key::Escape), None);
        win.text_key(Some(Key::Escape), None);
        act(&mut win, "acSearchAdvanced");
        let p = win.pl_name_pane().expect("Dialog");
        assert_eq!(p.purpose, crate::namewin::Purpose::Search);
        p.edit = crate::textedit::TextEdit::new("river", false);
        let a = p.key(Some(Key::Enter), None, KeyModifiers::default());
        win.pl_name_action(a);
        assert_eq!(win.form.quick_search().text, "river");
        assert_eq!(rows_and_selection(&win), (2, vec![1]));
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn ctrl_key(w: &mut FormWindow, c: char) -> Reaction {
        w.modifiers(KeyModifiers {
            ctrl: true,
            ..KeyModifiers::default()
        });
        let r = w.key(Key::Char(c));
        w.modifiers(KeyModifiers::default());
        r
    }

    fn shown_k(w: &FormWindow) -> usize {
        w.shown_index().unwrap().0
    }

    /// F6a (BUG-032): Strg+C/X/V kopieren bzw. verschieben Titel zwischen Playlists (eigene
    /// Ablage, Dateiliste `text/uri-list`); Ziehen auf eine Registerkarte verschiebt bzw.
    /// kopiert (Strg).
    #[test]
    fn copy_cut_paste_and_drop_between_playlists() {
        let (mut win, dir) = playlist_window("f6a-clip");
        win.search_clip.local_only = true;
        // Vier und Fünf wählen, kopieren
        win.list_form_mut().key_down(ListKey::End);
        let shift = jam_skin_engine::Modifiers {
            shift: true,
            ctrl: false,
        };
        win.list_form_mut().set_modifiers(shift);
        win.list_form_mut().key_down(ListKey::Up);
        win.list_form_mut()
            .set_modifiers(jam_skin_engine::Modifiers::default());
        ctrl_key(&mut win, 'c');
        assert_eq!(win.pl_clip.entries.len(), 2);
        assert!(
            win.pl_clip.text.contains("/lieder/4.wav\r\n"),
            "{}",
            win.pl_clip.text
        );
        assert!(win.pl_clip.text.starts_with("file://"));
        // neue Playlist, einfügen
        win.run_menu_command("plm.new");
        assert_eq!(shown_k(&win), 1);
        assert!(titles(&win).is_empty());
        assert!(ctrl_key(&mut win, 'v').redraw);
        assert_eq!(titles(&win), ["Vier", "Fünf"]);
        // ausschneiden: weg aus Playlist 2, einfügen in Playlist 1 (ohne Fokus am Ende)
        win.list_form_mut().key_down(ListKey::SelectAll);
        ctrl_key(&mut win, 'x');
        assert!(titles(&win).is_empty());
        win.show_playlist(0);
        ctrl_key(&mut win, 'v');
        assert_eq!(
            titles(&win),
            ["Eins", "Zwei", "Drei", "Vier", "Fünf", "Vier", "Fünf"]
        );
        // Ziehen auf Karte 2: verschieben, mit Strg kopieren
        let h = Handler(win.commands.clone());
        assert!(h.drop_on_tab("prvPlaylistManager", "Action", 1, &[2, 3], false));
        let mut r = Reaction::default();
        win.run_commands(&mut r);
        assert!(r.redraw);
        assert_eq!(titles(&win), ["Eins", "Zwei", "Fünf", "Vier", "Fünf"]);
        assert!(h.drop_on_tab("prvPlaylistManager", "Action", 1, &[2], true));
        win.run_commands(&mut r);
        assert_eq!(titles(&win).len(), 5);
        win.show_playlist(1);
        assert_eq!(titles(&win), ["Drei", "Vier", "Fünf"]);
        // auf die eigene Karte: nichts
        assert!(h.drop_on_tab("prvPlaylistManager", "Action", 1, &[0], false));
        win.run_commands(&mut r);
        assert_eq!(titles(&win), ["Drei", "Vier", "Fünf"]);
        // Antwort 413: mit Fokus nach dem fokussierten Eintrag einfügen
        win.list_form_mut().key_down(ListKey::End);
        win.list_form_mut().key_down(ListKey::Up);
        ctrl_key(&mut win, 'c');
        assert_eq!(win.pl_clip.entries.len(), 1);
        ctrl_key(&mut win, 'v');
        assert_eq!(titles(&win), ["Drei", "Vier", "Vier", "Fünf"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
