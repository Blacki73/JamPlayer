//! Menüs von JamPlayer (U3, `docs/spec/ui-menus.md` v0.1): Inhalt und Befehle sind eine
//! Festlegung von JamPlayer (Rückfrage 164), Aussehen und Bedienung kommen aus der Skin-Engine
//! ([`jam_skin_engine::menu`]).
//!
//! - **Kontextmenü der Playlist** (Rechtsklick): Abspielen (fett) · Hinzufügen ▸ (Dateien,
//!   Ordner) · Dateiinfo (noch nicht verfügbar) · Dateiordner öffnen · Ausgewählte entfernen ·
//!   Doppelte entfernen · Nicht vorhandene entfernen · Sortieren ▸.
//! - **Hauptmenü** (Knopf mit `PopupMenu = pmMainMenu`): Über · Dateien öffnen · Ordner öffnen
//!   · Skins ▸ · Immer im Vordergrund · Beenden.
//! - **Playlist-Liste** (`pmPlaylistList`): je Playlist ein Eintrag, Radio-Punkt an der
//!   angezeigten.
//! - `pmAdd` und `pmSorting` zeigen die Untermenüs „Hinzufügen“ bzw. „Sortieren“ allein.
//! - Equalizer (U5): „Equalizer“ (Haken = Fenster offen) im Hauptmenü; `pmEqualizer` und
//!   `pmEQPresets` zeigen Ein/Aus, die Voreinstellungen und „Zurücksetzen“. Hat der Skin keinen
//!   solchen Knopf, steht dieses Menü im Hauptmenü unter „Equalizer-Einstellungen ▸“
//!   (Rückfrage 177).
//!
//! Symbole aus `Glyphs` nur für Befehle, die denen in §5 gleichen: Abspielen 4, Hinzufügen 17,
//! Dateiinfo 3, Dateiordner öffnen 5, Ausgewählte entfernen 15, Skins 39.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::Instant;

use jam_desktop::chooser::{self, Choice, ChooseKind};
use jam_playlist::SortKey;
use jam_render::window::{Anchor, AnchorSide, Key, PopupEnv, PopupSpec, Reaction};
use jam_render::Rect;
use jam_skin_engine::menu::{Mark, MenuItem, MenuOutcome, MenuStack};
use jam_skin_engine::{ListKey, MenuRequest, PopupMenu};

use super::{open_skin, shown_playlist, Command, FormWindow};
use crate::i18n::{tr, trf};

/// Was mit gewählten Dateien geschieht.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterChoose {
    /// an die Playlist anhängen (Hinzufügen)
    Add,
    /// anhängen und den ersten neuen Titel abspielen (Öffnen)
    Open,
    /// Musikordner der Bibliothek (Einstellungen, W1)
    LibraryFolder,
    /// Zielordner der Stream-Aufnahme (Einstellungen, Y3)
    RecordFolder,
    /// R7: Zielordner der Podcast-Folgen
    PodcastFolder,
    /// Ordner vom Scrobbling aus- bzw. wieder einschließen (Einstellungen, Y4)
    ScrobbleExclude,
    /// SoundFont für MIDI (Einstellungen, F4)
    SoundFont,
    /// Skin aus Add-on-Paket bzw. Skin-Datei installieren (H5c)
    InstallSkin,
}

/// Laufende Dateiauswahl (eigener Thread).
pub type ChooserRx = Receiver<(AfterChoose, Choice)>;

/// Text von „Über“ (V5: mit Lizenz und Cleanroom-Hinweis, wie die Seite „Über“ der
/// Einstellungen).
pub fn about_text() -> String {
    format!(
        "JAM|Player {}\n{}",
        env!("CARGO_PKG_VERSION"),
        crate::settingswin::about_lines().join("\n")
    )
}

/// Tastenkürzel in Menüs: nur wenn belegt.
pub(super) fn with_key(item: MenuItem, label: String) -> MenuItem {
    if label.is_empty() {
        item
    } else {
        item.shortcut(&label)
    }
}

fn add_items(keys: &crate::keys::Bindings) -> Vec<MenuItem> {
    vec![
        with_key(
            MenuItem::new("add.files", tr("menu.add.files")),
            keys.label("add_files"),
        ),
        with_key(
            MenuItem::new("add.folder", tr("menu.add.folder")),
            keys.label("add_folder"),
        ),
        // R5 (W4): dieselben Dialoge wie im Hauptmenü
        MenuItem::separator(),
        MenuItem::new("podcast.subscribe", tr("menu.add.podcast")),
        MenuItem::new("radio.browser", tr("menu.add.radio")),
    ]
}

fn sort_items(any: bool) -> Vec<MenuItem> {
    [
        ("sort.title", tr("menu.sort.title")),
        ("sort.artist", tr("menu.sort.artist")),
        // BUG-028: Album (darin Titelnummer) und Ordner (vollständiger Pfad)
        ("sort.album", tr("menu.sort.album")),
        ("sort.folder", tr("menu.sort.folder")),
        ("sort.filename", tr("menu.sort.filename")),
        ("sort.duration", tr("menu.sort.duration")),
        // R5 (W3): Veröffentlichung bzw. Datum
        ("sort.date_desc", tr("menu.sort.date_desc")),
        ("sort.date_asc", tr("menu.sort.date_asc")),
        ("sort.reverse", tr("menu.sort.reverse")),
        ("sort.shuffle", tr("menu.sort.shuffle")),
    ]
    .into_iter()
    .map(|(id, t)| MenuItem::new(id, t).enabled(any))
    .collect()
}

/// Name der Playlist für gespeicherte Sender (Y2).
pub const RADIO_PLAYLIST: &str = "Radio";

/// Ist `name` der Name der Playlist „Radio“? Übersetzt (Y6, Antwort 287) oder wie bis 0.7-Y5
/// unübersetzt.
pub fn is_radio_playlist(name: &str) -> bool {
    name == tr("pl.radio") || name == RADIO_PLAYLIST
}

impl FormWindow {
    /// Pfad des Eintrags `k` der angezeigten Playlist.
    fn entry_path(&self, k: usize) -> Option<PathBuf> {
        let s = &self.live.as_ref()?.session;
        let list = s.playlists.get(shown_playlist(s)?)?;
        Some(
            list.entries()
                .get(k)?
                .location
                .as_ref()?
                .as_path()?
                .to_path_buf(),
        )
    }

    pub(super) fn shown_len(&self) -> usize {
        self.live
            .as_ref()
            .and_then(|l| {
                let s = &l.session;
                Some(s.playlists.get(shown_playlist(s)?)?.len())
            })
            .unwrap_or(0)
    }

    /// Einträge, auf die das Kontextmenü wirkt: ausgewählte, sonst der fokussierte (Pfade).
    fn playlist_menu_paths(&self) -> Vec<PathBuf> {
        let ui = self.list_form().key_playlist_ui().unwrap_or_default();
        let mut ks = ui.selected_items();
        if ks.is_empty() {
            ks.extend(ui.focused_item());
        }
        ks.into_iter().filter_map(|k| self.entry_path(k)).collect()
    }

    /// Quellen der Einträge, auf die das Kontextmenü wirkt (Datei bzw. Adresse als Pfad; R4).
    pub(super) fn playlist_menu_locations(&self) -> Vec<PathBuf> {
        let ui = self.list_form().key_playlist_ui().unwrap_or_default();
        let mut ks = ui.selected_items();
        if ks.is_empty() {
            ks.extend(ui.focused_item());
        }
        let Some(s) = self.live.as_ref().map(|l| &l.session) else {
            return Vec::new();
        };
        let Some(list) = shown_playlist(s).and_then(|id| s.playlists.get(id)) else {
            return Vec::new();
        };
        ks.into_iter()
            .filter_map(|k| match &list.entries().get(k)?.location {
                Some(jam_playlist::Location::File(p)) => Some(p.clone()),
                Some(jam_playlist::Location::Url(u)) => Some(PathBuf::from(u)),
                None => None,
            })
            .collect()
    }

    /// Radio-Einträge, auf die das Kontextmenü wirkt (markierte, sonst der fokussierte; Y2).
    fn playlist_menu_stations(&self) -> Vec<jam_playlist::Entry> {
        let ui = self.list_form().key_playlist_ui().unwrap_or_default();
        let mut ks = ui.selected_items();
        if ks.is_empty() {
            ks.extend(ui.focused_item());
        }
        let Some(s) = self.live.as_ref().map(|l| &l.session) else {
            return Vec::new();
        };
        let Some(list) = shown_playlist(s).and_then(|id| s.playlists.get(id)) else {
            return Vec::new();
        };
        ks.into_iter()
            .filter_map(|k| list.entries().get(k))
            .filter(|e| matches!(e.location, Some(jam_playlist::Location::Url(_))))
            .cloned()
            .collect()
    }

    /// „Sender speichern“ (Y2): Radio-Einträge an die Playlist „Radio“ hängen (wird bei Bedarf
    /// angelegt; schon enthaltene Adressen nicht doppelt). Liefert die Zahl neuer Einträge.
    pub fn save_stations(&mut self, stations: Vec<jam_playlist::Entry>) -> usize {
        let Some(live) = self.live.as_mut() else {
            return 0;
        };
        let lists = &mut live.session.playlists;
        let id = match lists
            .all()
            .iter()
            .find(|p| is_radio_playlist(&p.name) && p.smart.is_none())
        {
            Some(p) => p.id,
            None => lists.create(tr("pl.radio")),
        };
        let Ok(list) = lists.get_mut(id) else {
            return 0;
        };
        let have: Vec<String> = list
            .entries()
            .iter()
            .filter_map(|e| match &e.location {
                Some(jam_playlist::Location::Url(u)) => Some(u.clone()),
                _ => None,
            })
            .collect();
        let mut seen = have;
        let new: Vec<jam_playlist::Entry> = stations
            .into_iter()
            .filter(|e| match &e.location {
                Some(jam_playlist::Location::Url(u)) if !seen.contains(u) => {
                    seen.push(u.clone());
                    true
                }
                _ => false,
            })
            .collect();
        let n = list.add(new).map_or(0, |ids| ids.len());
        self.update();
        n
    }

    /// Hörbarer Radiostrom und Name des Senders aus der Playlist (Y3).
    fn playing_stream(&self) -> Option<(jam_core::TrackInfo, Option<String>)> {
        let live = self.live.as_ref()?;
        let (_, info) = live.session.now_playing()?;
        if !jam_audio::is_stream_url(&info.path) {
            return None;
        }
        let station = live
            .session
            .now_playing_entry()
            .and_then(|e| e.title.clone())
            .filter(|t| !t.trim().is_empty() && !jam_audio::is_stream_url(Path::new(t)));
        Some((info.clone(), station))
    }

    /// Läuft eine Stream-Aufnahme (Y3)?
    pub fn recording_active(&self) -> bool {
        self.playing_stream()
            .and_then(|(i, _)| crate::radio::recording_of(&i))
            .is_some_and(|s| s.active)
    }

    /// Menüpunkt „Aufnahme starten/beenden“ (Y3): nur bei einem hörbaren Radiostrom.
    fn record_item(&self) -> MenuItem {
        let label = if self.recording_active() {
            tr("menu.rec.stop")
        } else {
            tr("menu.rec.start")
        };
        with_key(
            MenuItem::new("radio.record", label),
            self.bindings.label("record"),
        )
        .enabled(self.playing_stream().is_some())
    }

    /// Stream-Aufnahme des hörbaren Senders starten bzw. beenden (Y3); `true`, wenn es einen
    /// gibt.
    pub fn toggle_recording(&mut self) -> bool {
        self.toggle_recording_mode(false)
    }

    /// `acPlayerRadioCaptureSingleTrack` (Y6, Antwort 295 [UNBESTÄTIGT]): nur den laufenden
    /// Titel aufnehmen und beim nächsten Titelwechsel selbst beenden; eine laufende Aufnahme
    /// beendet es.
    pub fn toggle_recording_single(&mut self) -> bool {
        self.toggle_recording_mode(true)
    }

    fn toggle_recording_mode(&mut self, single: bool) -> bool {
        let Some((info, station)) = self.playing_stream() else {
            return false;
        };
        let mut opts =
            crate::radio::record_options(&self.settings.record, &self.settings.convert, station);
        if single {
            opts.single = true;
            opts.split = true;
            opts.discard_first = false;
        }
        let folder = opts.folder.clone();
        match crate::radio::toggle_recording(&info, opts) {
            Ok(on) => {
                if super::debug_enabled() {
                    eprintln!(
                        "Aufnahme {}: {}",
                        if on { "gestartet" } else { "beendet" },
                        folder.display()
                    );
                }
            }
            Err(e) => self.notice(tr("rec.title"), &trf("rec.failed", &[("error", &e)])),
        }
        self.update();
        true
    }

    /// Ordner der Aufnahme öffnen (`acPlayerRadioCapture.RecordingFileName`).
    pub fn open_recording_folder(&self) {
        let file = self
            .playing_stream()
            .and_then(|(i, _)| crate::radio::recording_file(&i));
        if let Some(f) = file {
            open_folder(&f);
        }
    }

    /// Bewertung des ersten Eintrags, auf den das Kontextmenü wirkt (Radiopunkt).
    fn playlist_menu_rating(&self) -> u8 {
        self.playlist_menu_paths()
            .first()
            .and_then(|p| self.library_rating(p))
            .unwrap_or(0)
    }

    /// Kontextmenü der Playlist.
    pub fn playlist_menu(&self) -> Vec<MenuItem> {
        let ui = self.list_form().key_playlist_ui().unwrap_or_default();
        let focus = ui.focused_item().filter(|&k| k < self.shown_len());
        let any = self.shown_len() > 0;
        let selected = !ui.selected_items().is_empty();
        let keys = &self.bindings;
        let mut v = vec![
            MenuItem::new("play", tr("menu.play"))
                .shortcut(tr("key.enter"))
                .bold()
                .glyph(4)
                .enabled(focus.is_some()),
            MenuItem::separator(),
            MenuItem::submenu("add", tr("menu.add"), add_items(keys)).glyph(17),
            MenuItem::separator(),
            with_key(MenuItem::new("info", tr("menu.info")), keys.label("info"))
                .glyph(3)
                .enabled(focus.and_then(|k| self.entry_path(k)).is_some() || selected),
            with_key(
                MenuItem::new("locate", tr("menu.locate")),
                keys.label("locate"),
            )
            .glyph(5)
            .enabled(focus.and_then(|k| self.entry_path(k)).is_some()),
            // Bewertung (W3): ausgewählte Einträge, sonst der fokussierte; S1 (W7): fehlt, wenn
            // nur Podcast-Folgen betroffen sind
            MenuItem::submenu(
                "rating",
                tr("ml.menu.rating"),
                super::libctl::rating_items("rate:", self.playlist_menu_rating()),
            )
            .enabled(self.library.is_some() && (selected || focus.is_some())),
            // H5d (Antwort zu 470): Deaktivieren/Aktivieren
            self.disable_item(),
            // X4: Konverter für die gewählten Einträge
            MenuItem::new("convert", tr("menu.convert"))
                .enabled(self.playlist_menu_paths().iter().any(|p| p.is_file())),
            // Y2: Senderliste
            MenuItem::new("radio.save", tr("menu.radio.save"))
                .enabled(!self.playlist_menu_stations().is_empty()),
            // Y3: Aufnahme des hörbaren Senders
            self.record_item(),
            MenuItem::separator(),
            // F6a (BUG-027): „Entfernen ▸“ vor „Ausgewählte entfernen“ (`ui-menus.md` §5)
            MenuItem::submenu("remove", tr("menu.remove"), self.delete_items())
                .glyph(18)
                .enabled(any),
            MenuItem::new("remove.selected", tr("menu.remove.selected"))
                .shortcut(tr("key.delete"))
                .glyph(15)
                .enabled(selected),
            MenuItem::separator(),
            MenuItem::submenu("sort", tr("menu.sort"), sort_items(any)).enabled(any),
            // W-6: alle Gruppen zu- bzw. aufklappen
            MenuItem::separator(),
            MenuItem::new("groups.collapse", tr("menu.groups.collapse"))
                .enabled(ui.collapsed.iter().any(|c| !c)),
            MenuItem::new("groups.expand", tr("menu.groups.expand"))
                .enabled(ui.collapsed.iter().any(|&c| c)),
        ];
        // R4 (W2): Podcast-Folgen als gehört bzw. nicht gehört markieren
        let eps = self.pc_menu_episodes();
        if !eps.is_empty() {
            let at = v
                .iter()
                .position(|m| m.id == "radio.save")
                .unwrap_or(v.len());
            v.insert(
                at,
                MenuItem::new("pc.mark_unplayed", tr("menu.pc.mark_unplayed"))
                    .enabled(eps.iter().any(|e| e.2)),
            );
            v.insert(
                at,
                MenuItem::new("pc.mark_played", tr("menu.pc.mark_played"))
                    .enabled(eps.iter().any(|e| !e.3)),
            );
        }
        // S1 (W7): nur Podcast-Folgen betroffen → keine „Bewertung“
        let paths = self.playlist_menu_locations();
        if !paths.is_empty() && paths.iter().all(|p| self.pc.episodes.contains(p)) {
            v.retain(|m| m.id != "rating");
        }
        v
    }

    /// Menü „Entfernen“ (`pmDelete`, BUG-027; Aktionen `acPlaylistDelete*` des Katalogs).
    pub fn delete_items(&self) -> Vec<MenuItem> {
        let any = self.shown_len() > 0;
        let selected = self
            .list_form()
            .key_playlist_ui()
            .is_some_and(|u| !u.selected_items().is_empty());
        vec![
            MenuItem::new("remove.selected", tr("menu.remove.selected"))
                .shortcut(tr("key.delete"))
                .glyph(15)
                .enabled(selected),
            MenuItem::new("remove.nonselected", tr("menu.remove.nonselected")).enabled(selected),
            MenuItem::new("remove.duplicates", tr("menu.remove.duplicates")).enabled(any),
            MenuItem::new("remove.missing", tr("menu.remove.missing")).enabled(any),
            MenuItem::separator(),
            MenuItem::new("remove.all", tr("menu.remove.all")).enabled(any),
        ]
    }

    /// Schnelleinstellungen (`pmQuickOptions`, F6a) [UNBESTÄTIGT, Rückfrage 411]: Vordergrund,
    /// Wiederholung, Zufall, Schließen in den Infobereich.
    pub fn quick_options_items(&self) -> Vec<MenuItem> {
        vec![
            MenuItem::new("ontop", tr("menu.ontop")).mark(Mark::Check, self.on_top),
            MenuItem::new("action:acPlayerRepeat", tr("menu.repeat"))
                .mark(Mark::Check, self.state.repeat),
            MenuItem::new("action:acPlayerShuffle", tr("menu.shuffle"))
                .mark(Mark::Check, self.state.shuffle),
            MenuItem::new("tray.close", tr("menu.tray.close"))
                .mark(Mark::Check, self.close_to_tray()),
        ]
    }

    /// Werkzeuge (`pmUtilities`, F6a) [UNBESTÄTIGT, Rückfrage 411].
    pub fn utilities_items(&self) -> Vec<MenuItem> {
        vec![
            MenuItem::new("convert", tr("menu.convert")),
            MenuItem::new("radio.browser", tr("menu.radio_browser")),
            MenuItem::new("podcasts", tr("menu.podcasts")),
            MenuItem::separator(),
            MenuItem::new("sched.sleep", tr("menu.sleep")),
            MenuItem::new("sched.alarm", tr("menu.alarm")),
        ]
    }

    /// Lesezeichen (`prvBookmarks.ContextMenu`, BUG-033): je Lesezeichen ein Eintrag, dann
    /// „Lesezeichen hinzufügen“.
    pub fn bookmark_items(&self) -> Vec<MenuItem> {
        let mut v: Vec<MenuItem> = self
            .live
            .as_ref()
            .map(|l| {
                l.session
                    .bookmarks
                    .all()
                    .iter()
                    .enumerate()
                    .map(|(k, b)| {
                        // W-3: Art als Kennzeichen rechts (wie ein Tastenkürzel)
                        MenuItem::new(&format!("bookmark:{k}"), &b.name)
                            .shortcut(super::bmctl::kind_label(b.kind))
                    })
                    .collect()
            })
            .unwrap_or_default();
        // BUG-102: je Lesezeichen ein Eintrag im Untermenü „Lesezeichen entfernen“
        let remove: Vec<MenuItem> = v
            .iter()
            .enumerate()
            .map(|(k, i)| MenuItem::new(&format!("bookmark.del:{k}"), &i.text))
            .collect();
        if v.is_empty() {
            v.push(MenuItem::new("bookmark.none", tr("menu.bookmark.none")).enabled(false));
        }
        v.push(MenuItem::separator());
        v.push(
            MenuItem::new("bookmark.add", tr("menu.bookmark.add"))
                .enabled(self.state.track.is_some()),
        );
        let any = !remove.is_empty();
        v.push(
            MenuItem::submenu("bookmark.remove", tr("menu.bookmark.remove"), remove).enabled(any),
        );
        v
    }

    /// Untermenü „Skins“: Skins im Skin-Ordner, Radio-Punkt am laufenden.
    fn skins_items(&self) -> Vec<MenuItem> {
        let current = self.skin_path.as_deref().map(canonical);
        let skins = self.skin_list();
        // H5c: Add-on-Paket installieren (`addon-package.md` §2)
        let install = MenuItem::new("skin.install", tr("menu.skins.install"));
        if skins.is_empty() {
            return vec![
                MenuItem::new("skin.none", tr("menu.skins.none")).enabled(false),
                MenuItem::separator(),
                install,
            ];
        }
        let mut v: Vec<MenuItem> = skins
            .iter()
            .map(|p| {
                let name = crate::start::skin_display_name(p);
                let on = current.as_deref() == Some(canonical(p).as_path());
                MenuItem::new(&format!("skin:{}", p.display()), &name).mark(Mark::Radio, on)
            })
            .collect();
        v.push(MenuItem::separator());
        v.push(install);
        v
    }

    /// Hauptmenü.
    pub fn main_menu(&self) -> Vec<MenuItem> {
        let mut v = vec![
            MenuItem::new("about", tr("menu.about")),
            // V5: Dialog „Einstellungen“
            with_key(
                MenuItem::new("settings", tr("menu.settings")),
                self.bindings.label("settings"),
            ),
            MenuItem::separator(),
            MenuItem::new("open.files", tr("menu.open.files")),
            MenuItem::new("open.folder", tr("menu.open.folder")),
            // Y1: Internetradio
            with_key(
                MenuItem::new("open.url", tr("menu.open.url")),
                self.bindings.label("open_url"),
            ),
            // Y3b: Radio-Browser
            with_key(
                MenuItem::new("radio.browser", tr("menu.radio_browser")),
                self.bindings.label("radio_browser"),
            ),
            // Y5: Podcasts
            with_key(
                MenuItem::new("podcasts", tr("menu.podcasts")),
                self.bindings.label("podcasts"),
            ),
            with_key(
                MenuItem::new("podcast.subscribe", tr("menu.podcast.subscribe")),
                self.bindings.label("podcast_subscribe"),
            ),
            // Y3: Stream-Aufnahme
            self.record_item(),
            MenuItem::separator(),
            // X3: Dialog „Schlaftimer und Wecker“ (Haken = läuft bzw. eingeschaltet; Symbol
            // „Scheduler“ 2, `ui-menus.md`)
            MenuItem::new("sched.sleep", tr("menu.sleep"))
                .glyph(2)
                .mark(Mark::Check, self.sched.sleep.is_some()),
            MenuItem::new("sched.alarm", tr("menu.alarm"))
                .mark(Mark::Check, self.settings.alarm.enabled),
            MenuItem::separator(),
            MenuItem::submenu("skins", tr("menu.skins"), self.skins_items()).glyph(39),
            MenuItem::new("ontop", tr("menu.ontop")).mark(Mark::Check, self.on_top),
            // V1 (Rückfrage 193): wirkt nur, wenn ein Infobereich das Symbol angenommen hat
            MenuItem::new("tray.close", tr("menu.tray.close"))
                .mark(Mark::Check, self.close_to_tray()),
            MenuItem::separator(),
        ];
        // BUG-121: ein entsprechendes eigenes Fenster des Skins ersetzt die festen Einträge
        v.push(
            self.replace_fixed_entry(
                "eq.window",
                MenuItem::new("eq.window", tr("menu.eq.window"))
                    .mark(Mark::Check, self.equalizer_open())
                    .enabled(self.has_equalizer_window()),
            ),
        );
        // V3: weitere Formulare des Skins; ohne Formular ausgegraut (Schnellinfo unter Wayland
        // als Popup, V6)
        // W2: Musikbibliothek (Haken = Fenster offen); S8 (BUG-066): eingebettet der Bereich
        // `MusicLibraryFrame` (Haken = sichtbar)
        let docked_lib = self.form.docked_shown(&self.ml_docked_name());
        v.push(
            self.replace_fixed_entry(
                "library",
                with_key(
                    MenuItem::new("library", tr("menu.library")),
                    self.bindings.label("library"),
                )
                .mark(
                    Mark::Check,
                    docked_lib.unwrap_or_else(|| self.library_open()),
                )
                .enabled(docked_lib.is_some() || self.has_library_window()),
            ),
        );
        v.push(
            self.replace_fixed_entry(
                "infobox",
                MenuItem::new("infobox", tr("menu.infobox"))
                    .mark(Mark::Check, self.infobox_open())
                    .enabled(self.has_infobox()),
            ),
        );
        // BUG-115: eigene Fenster des Skins mit `RegisterInMenu`
        v.extend(self.skin_window_menu_items());
        v.push(
            MenuItem::new("qfi", tr("menu.qfi"))
                .mark(
                    Mark::Check,
                    self.quick_info_enabled() && self.has_quick_info(),
                )
                .enabled(self.has_quick_info()),
        );
        if !self.skin_has_eq_menu() {
            v.push(MenuItem::submenu("eq", tr("menu.eq"), self.eq_menu()));
        }
        // Ablösen/Andocken (U6, Rückfrage 183)
        if self.has_detachable() {
            v.push(if self.playlist_detached() {
                MenuItem::new("pl.dock", tr("menu.pl.dock"))
            } else {
                MenuItem::new("pl.detach", tr("menu.pl.detach"))
            });
        }
        v.push(MenuItem::separator());
        v.push(MenuItem::new("quit", tr("menu.quit")));
        v
    }

    /// Playlist-Liste: je Playlist ein Radio-Eintrag.
    pub fn playlist_list_menu(&self) -> Vec<MenuItem> {
        let Some(live) = self.live.as_ref() else {
            return vec![MenuItem::new("playlist.none", tr("menu.playlist.none")).enabled(false)];
        };
        let s = &live.session;
        let shown = shown_playlist(s);
        let all = s.playlists.all();
        if all.is_empty() {
            return vec![MenuItem::new("playlist.none", tr("menu.playlist.none")).enabled(false)];
        }
        let mut v: Vec<MenuItem> = all
            .iter()
            .enumerate()
            .map(|(k, p)| {
                MenuItem::new(&format!("playlist:{k}"), &super::smartctl::tab_name(p))
                    .mark(Mark::Radio, Some(p.id) == shown)
            })
            .collect();
        // Verwaltung der angezeigten Playlist (X2), intelligente Playlists (W5)
        v.push(MenuItem::separator());
        let k = shown.and_then(|id| all.iter().position(|p| p.id == id));
        v.extend(self.pl_items(k));
        v.push(MenuItem::separator());
        v.push(MenuItem::new("smart.new", tr("smart.menu.new")).enabled(self.smart_available()));
        v
    }

    /// Einträge eines gewünschten Menüs.
    pub fn menu_items(&self, req: MenuRequest) -> Vec<MenuItem> {
        match req {
            MenuRequest::PlaylistContext(..) => self.playlist_menu(),
            MenuRequest::TabContext(k, ..) => self.tab_menu(k),
            MenuRequest::Button(m, ..) => match m {
                PopupMenu::Main => self.main_menu(),
                PopupMenu::PlaylistList => self.playlist_list_menu(),
                PopupMenu::Add => add_items(&self.bindings),
                PopupMenu::Sorting => sort_items(self.shown_len() > 0),
                PopupMenu::Equalizer | PopupMenu::EqPresets => self.eq_menu(),
                PopupMenu::Delete => self.delete_items(),
                PopupMenu::ManagePlaylist => {
                    let s = self.live.as_ref().map(|l| &l.session);
                    let k = s.and_then(|s| {
                        let id = shown_playlist(s)?;
                        s.playlists.all().iter().position(|p| p.id == id)
                    });
                    self.pl_items(k)
                }
                PopupMenu::QuickOptions => self.quick_options_items(),
                PopupMenu::Utilities => self.utilities_items(),
                PopupMenu::GroupingPresets => self.ml_menu_items(&super::mlwin::MlMenu::Grouping),
                PopupMenu::Bookmarks => self.bookmark_items(),
                PopupMenu::Misc => self.misc_items(),
                // H5c: eigene Inhalte bis zur Beobachtung (Antwort 451 Nr. 4)
                PopupMenu::Extra(n) => self.extra_menu_items(n).unwrap_or_default(),
            },
        }
    }

    /// Öffnet ein gewünschtes Menü (Lage nach §3 in Bildschirmkoordinaten) aus dem Fenster
    /// `from` (`None` = Hauptfenster, sonst weiteres Fenster; Elternfenster unter Wayland).
    pub(super) fn open_menu(&mut self, req: MenuRequest, env: &PopupEnv, from: Option<u64>) {
        self.menu_parent = from;
        let at = match req {
            MenuRequest::PlaylistContext(x, y)
            | MenuRequest::Button(_, x, y)
            | MenuRequest::TabContext(_, x, y) => (env.origin.0 + x, env.origin.1 + y),
        };
        let (sx, sy, sw, sh) = env.screen;
        let screen = Rect::new(sx, sy, sw as i32, sh as i32);
        let items = self.menu_items(req);
        let above = matches!(req, MenuRequest::Button(PopupMenu::Misc, ..));
        self.menu = Some(MenuStack::open_at(
            self.form.menu_look(),
            items,
            at,
            above,
            screen,
        ));
        // Nachfrage eines Befehls daraus an derselben Stelle (X2)
    }

    /// Offene Menüs als Fensterliste.
    pub(super) fn popup_specs(&self) -> Vec<PopupSpec> {
        let Some(st) = &self.menu else {
            return Vec::new();
        };
        st.levels()
            .iter()
            .enumerate()
            .map(|(k, l)| {
                let (r, sub) = st
                    .anchor(k)
                    .unwrap_or((Rect::new(l.rect.x, l.rect.y, 0, 0), false));
                PopupSpec {
                    pos: (l.rect.x, l.rect.y),
                    size: (l.rect.w.max(1) as u32, l.rect.h.max(1) as u32),
                    generation: st.generation(),
                    anchor: Anchor {
                        parent: self.menu_parent,
                        rect: (r.x, r.y, r.w.max(0) as u32, r.h.max(0) as u32),
                        side: if sub {
                            AnchorSide::Right
                        } else {
                            AnchorSide::Below
                        },
                    },
                }
            })
            .collect()
    }

    /// Ergebnis eines Ereignisses an die Menüs umsetzen.
    pub(super) fn menu_outcome(&mut self, o: MenuOutcome) -> Reaction {
        match o {
            MenuOutcome::Nothing | MenuOutcome::Redraw => Reaction::default(),
            MenuOutcome::Closed => {
                self.menu = None;
                Reaction::default()
            }
            MenuOutcome::Chosen(id) => {
                // N6: angehakte Kästchen (Filter der Bibliothek) vor dem Schließen merken
                self.forms.ml.menu_checked = self
                    .menu
                    .as_mut()
                    .map(|m| m.take_checked())
                    .unwrap_or_default();
                self.menu = None;
                self.run_menu_command(&id)
            }
        }
    }

    /// Takt der Menüs (Untermenü nach Verweilen).
    pub(super) fn menu_tick(&mut self) {
        if let Some(st) = self.menu.as_mut() {
            st.tick(Instant::now());
        }
    }

    /// Einen Menübefehl ausführen (auch über Tastenkürzel).
    pub fn run_menu_command(&mut self, id: &str) -> Reaction {
        if let Some(r) = self.extra_menu_command(id) {
            return r;
        }
        if let Some(changed) = self.skin_window_command(id) {
            return Reaction {
                redraw: changed,
                ..Reaction::default()
            };
        }
        let mut r = Reaction::default();
        match id {
            "play" => return self.list_key(ListKey::Enter),
            "remove.selected" => return self.list_key(ListKey::Delete),
            "add.files" => self.start_chooser(ChooseKind::Files, AfterChoose::Add),
            "add.folder" => self.start_chooser(ChooseKind::Folder, AfterChoose::Add),
            "open.files" => self.start_chooser(ChooseKind::Files, AfterChoose::Open),
            "open.folder" => self.start_chooser(ChooseKind::Folder, AfterChoose::Open),
            "open.url" => r.redraw = self.url_open(),
            "radio.browser" => r.redraw = self.rb_open(),
            "skin.install" => self.start_chooser(ChooseKind::Files, AfterChoose::InstallSkin),
            "podcasts" => r.redraw = self.pc_open(),
            m if m.starts_with("misc.") => return self.misc_command(m).unwrap_or_default(),
            "podcast.subscribe" => r.redraw = self.pc_subscribe_dialog(),
            "pc.mark_played" => r.redraw = self.pc_mark_menu(true),
            "pc.mark_unplayed" => r.redraw = self.pc_mark_menu(false),
            "sort.date_desc" | "sort.date_asc" => {
                r.redraw = self.sort_by_date(id == "sort.date_desc");
            }
            "locate" => self.locate(),
            "entries.toggle_disabled" => r.redraw = self.toggle_disabled(),
            "info" => return self.open_info(),
            "about" => {
                self.notice(tr("menu.about"), &about_text());
                r.redraw = true;
            }
            "settings" => return self.open_settings(),
            "sched.sleep" | "sched.alarm" => r.redraw = self.sched_open(),
            "convert" => r.redraw = self.conv_open(self.playlist_menu_paths()),
            "radio.save" => {
                let st = self.playlist_menu_stations();
                self.save_stations(st);
                r.redraw = true;
            }
            "radio.record" => r.redraw = self.toggle_recording(),
            "ontop" => {
                self.on_top = !self.on_top;
                r.on_top = Some(self.on_top);
            }
            "tray.close" => {
                let on = !self.close_to_tray();
                self.set_close_to_tray(on);
            }
            "infobox" => {
                let open = !self.infobox_open();
                r.redraw = self.set_infobox_open(open);
            }
            "library" => {
                // S8 (BUG-066): eingebettete Bibliothek wie der Knopf `MusicLibraryFrame.Visible`
                let name = self.ml_docked_name();
                if self.form.docked_shown(&name).is_some() {
                    let a = format!("{name}.Visible");
                    self.window_command(&a, &mut r);
                } else {
                    let open = !self.library_open();
                    r.redraw = self.set_library_open(open);
                }
            }
            "qfi" => {
                let on = !self.quick_info_enabled();
                self.set_quick_info(on);
                r.redraw = true;
            }
            "quit" => r.close = true,
            // W-6
            "groups.collapse" | "groups.expand" => {
                r.redraw = self
                    .list_form_mut()
                    .key_playlist_collapse_all(id == "groups.collapse");
            }
            "remove.duplicates" | "remove.missing" | "sort.title" | "sort.artist"
            | "sort.album" | "sort.folder" | "sort.filename" | "sort.duration" | "sort.reverse"
            | "sort.shuffle" => {
                r.redraw = self.edit_playlist(id);
            }
            "remove.nonselected" | "remove.all" => {
                let n = self.shown_len();
                let sel = self
                    .list_form()
                    .key_playlist_ui()
                    .map(|u| u.selected_items())
                    .unwrap_or_default();
                let ks: Vec<usize> = (0..n)
                    .filter(|k| id == "remove.all" || !sel.contains(k))
                    .collect();
                if !ks.is_empty() {
                    self.commands.push(Command::RemoveEntries(ks));
                    self.run_commands(&mut r);
                    r.redraw |= self.update();
                }
            }
            "playlist.next" | "playlist.prev" => {
                if let Some((k, n)) = self.shown_index() {
                    let to = if id == "playlist.next" {
                        (k + 1) % n
                    } else {
                        (k + n - 1) % n
                    };
                    r.redraw = self.show_playlist(to);
                }
            }
            "playlist.rename" | "playlist.close" | "playlist.export" => {
                if let Some((k, _)) = self.shown_index() {
                    let what = match id {
                        "playlist.rename" => "rename",
                        "playlist.close" => "delete",
                        _ => "export",
                    };
                    return self.pl_menu_command(&format!("plm.{what}:{k}"));
                }
            }
            "search.quick" => {
                // Katalog: Fokus in die Schnellsuche; ist er schon dort, zum nächsten Treffer
                if self.search_focused() {
                    return self.key_inner(Key::Down);
                }
                r.redraw = self.focus_search();
            }
            "search.advanced" => r.redraw = self.search_dialog(),
            "pl.copy" => return self.pl_copy(false),
            "pl.cut" => return self.pl_copy(true),
            "pl.paste" => return self.pl_paste(),
            "bookmark.add" => r.redraw = self.add_bookmark_here(),
            _ if id.starts_with("eq.") => r.redraw = self.run_eq_command(id),
            _ if id.starts_with("ml.") => return self.ml_menu_command(id),
            _ if id.starts_with("smart.") => return self.smart_menu_command(id),
            _ if id.starts_with("plm.") => return self.pl_menu_command(id),
            _ if id.starts_with("bookmark.del:") => {
                if let Some(k) = id
                    .strip_prefix("bookmark.del:")
                    .and_then(|k| k.parse().ok())
                {
                    r.redraw = self.remove_bookmarks(&[k]) > 0;
                }
            }
            _ if id.starts_with("bookmark:") => {
                if let Some(k) = id.strip_prefix("bookmark:").and_then(|k| k.parse().ok()) {
                    r.redraw = self.play_bookmark(k);
                }
            }
            _ if id.starts_with("action:") => {
                let a = &id["action:".len()..];
                self.commands.push(Command::Action(a.to_owned()));
                self.run_commands(&mut r);
                r.redraw |= self.update();
            }
            _ if id.starts_with("rate:") => {
                if let Some(n) = id.strip_prefix("rate:").and_then(|n| n.parse::<u8>().ok()) {
                    let paths = self.playlist_menu_paths();
                    r.redraw |= self.rate_paths(&paths, n);
                }
            }
            "pl.detach" => return self.detach_playlist(false),
            "pl.dock" => return self.dock_playlist(),
            _ => {
                if let Some(p) = id.strip_prefix("skin:") {
                    return self.switch_skin(Path::new(p));
                }
                if let Some(k) = id.strip_prefix("playlist:").and_then(|k| k.parse().ok()) {
                    r.redraw = self.show_playlist(k);
                }
            }
        }
        r
    }

    /// Taste an die Playlist (wie Eingabe/Entf).
    pub(super) fn list_key(&mut self, k: ListKey) -> Reaction {
        let resp = self.list_form_mut().key_down(k);
        let mut r = Reaction {
            redraw: resp.redraw,
            ..Reaction::default()
        };
        if resp.acted {
            self.run_commands(&mut r);
            r.redraw |= self.update();
        }
        r
    }

    /// Playlist `k` (Reihenfolge der Sitzung) anzeigen.
    pub(super) fn show_playlist(&mut self, k: usize) -> bool {
        let Some(live) = self.live.as_mut() else {
            return false;
        };
        let Some(id) = live.session.playlists.all().get(k).map(|p| p.id) else {
            return false;
        };
        let _ = live.session.playlists.set_active(id);
        // intelligente Playlist: neu berechnen, wenn ihr Stand älter als ein Tag ist (W7)
        self.smart_sync(false);
        self.update();
        true
    }

    /// Doppelte/nicht vorhandene entfernen, sortieren.
    fn edit_playlist(&mut self, id: &str) -> bool {
        // S7 (BUG-064): Sortierung der Playlist „Podcasts“ merken
        self.pc_note_sort(id);
        let Some(live) = self.live.as_mut() else {
            return false;
        };
        let s = &mut live.session;
        let Some(pid) = shown_playlist(s) else {
            return false;
        };
        let mut seed = super::seed_now();
        let Ok(list) = s.playlists.get_mut(pid) else {
            return false;
        };
        // Sortieren nach Titel/Interpret/Dauer: fehlende Angaben aus dem Dateikopf übernehmen
        // (wie angezeigt)
        if matches!(
            id,
            "sort.title" | "sort.artist" | "sort.duration" | "sort.album"
        ) {
            let known: Vec<_> = list
                .entries()
                .iter()
                .map(|e| super::entry_track(e, &mut live.tracks))
                .collect();
            // H3: in einem Durchgang (je Kennung suchen war quadratisch)
            list.update_all(|k, e| {
                if let Some(t) = known.get(k) {
                    if e.title.is_none() {
                        e.title = t.title.clone();
                    }
                    if e.artist.is_none() {
                        e.artist = t.artist.clone();
                    }
                    if e.album.is_none() {
                        e.album = t.album.clone();
                    }
                    if e.track_number.is_none() {
                        e.track_number = t.track_number;
                    }
                    if e.duration.is_none() && t.duration_ms > 0 {
                        e.duration = Some(std::time::Duration::from_millis(t.duration_ms));
                    }
                }
            });
        }
        let res = match id {
            "remove.duplicates" => list.remove_duplicates().map(|_| ()),
            "remove.missing" => list
                .remove_where(|e| {
                    e.location
                        .as_ref()
                        .and_then(|l| l.as_path())
                        .is_some_and(|p| !p.exists())
                })
                .map(|_| ()),
            "sort.title" => list.sort(SortKey::Title, false),
            "sort.artist" => list.sort(SortKey::Artist, false),
            "sort.album" => list.sort(SortKey::Album, false),
            "sort.folder" => list.sort(SortKey::Path, false),
            "sort.filename" => list.sort(SortKey::FileName, false),
            "sort.duration" => list.sort(SortKey::Duration, false),
            "sort.reverse" => list.reverse(),
            _ => list.shuffle(|| {
                // xorshift64
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                seed
            }),
        };
        if let Err(e) = res {
            eprintln!("Playlist nicht geändert: {e}");
        } else if id.starts_with("sort.") && id != "sort.reverse" {
            // BUG-106: nach Album sortiert → Gruppen nach Album; andere Sortierung → Ordner
            list.group_by_album = id == "sort.album";
        }
        s.refresh();
        self.update();
        true
    }

    /// Stelle der angezeigten Playlist und Anzahl der Playlists.
    pub(super) fn shown_index(&self) -> Option<(usize, usize)> {
        let s = &self.live.as_ref()?.session;
        let id = shown_playlist(s)?;
        let all = s.playlists.all();
        let k = all.iter().position(|p| p.id == id)?;
        Some((k, all.len()))
    }

    /// Lesezeichen `k` abspielen (BUG-033): Eintrag mit der Datei in der angezeigten bzw.
    /// einer anderen Playlist suchen, sonst an die angezeigte anhängen; dann an die Position.
    pub fn play_bookmark(&mut self, k: usize) -> bool {
        let Some(live) = self.live.as_mut() else {
            return false;
        };
        let s = &mut live.session;
        let Some(b) = s.bookmarks.all().get(k).cloned() else {
            return false;
        };
        let shown = shown_playlist(s);
        let find = |s: &jam_session::Session| {
            let mut lists: Vec<_> = s.playlists.all().iter().collect();
            lists.sort_by_key(|p| Some(p.id) != shown);
            lists.into_iter().find_map(|p| {
                p.entries()
                    .iter()
                    .find(|e| e.location.as_ref() == Some(&b.location) && e.range == b.range)
                    .map(|e| jam_playlist::ItemRef {
                        playlist: p.id,
                        entry: e.id,
                    })
            })
        };
        let item = match find(s) {
            Some(i) => Some(i),
            None => {
                let pid = shown.or_else(|| s.playlists.all().first().map(|p| p.id));
                if let Some(list) = pid.and_then(|p| s.playlists.get_mut(p).ok()) {
                    let mut e = jam_playlist::Entry {
                        location: Some(b.location.clone()),
                        range: b.range,
                        ..Default::default()
                    };
                    e.title = Some(b.name.clone());
                    let _ = list.add([e]);
                }
                find(s)
            }
        };
        let Some(item) = item else {
            return false;
        };
        if s.play_item(item) {
            s.seek(b.position);
        }
        self.update();
        true
    }

    /// Ordner des fokussierten Eintrags im Dateimanager öffnen (`xdg-open`).
    fn locate(&self) {
        let ui = self.list_form().key_playlist_ui().unwrap_or_default();
        let Some(path) = ui.focused_item().and_then(|k| self.entry_path(k)) else {
            return;
        };
        open_folder(&path);
    }

    /// Dateiauswahl für einen Musikordner (Einstellungen, Seite „Bibliothek“, W1).
    pub(super) fn start_library_chooser(&mut self) {
        self.start_chooser(ChooseKind::Folder, AfterChoose::LibraryFolder);
    }

    /// Dateiauswahl für den Zielordner der Aufnahme (Einstellungen, Y3).
    pub(super) fn start_record_chooser(&mut self) {
        self.start_chooser(ChooseKind::Folder, AfterChoose::RecordFolder);
    }

    /// Dateiauswahl für den Zielordner der Podcast-Folgen (Einstellungen, R7).
    pub(super) fn start_podcast_chooser(&mut self) {
        self.start_chooser(ChooseKind::Folder, AfterChoose::PodcastFolder);
    }

    pub(super) fn start_scrobble_exclude_chooser(&mut self) {
        self.start_chooser(ChooseKind::Folder, AfterChoose::ScrobbleExclude);
    }

    /// Dateiauswahl für die SoundFont (Einstellungen, F4).
    pub(super) fn start_soundfont_chooser(&mut self) {
        self.start_chooser(ChooseKind::Files, AfterChoose::SoundFont);
    }

    /// Dateiauswahl in einem eigenen Thread starten (eine zur Zeit).
    fn start_chooser(&mut self, kind: ChooseKind, after: AfterChoose) {
        if self.chooser.is_some() {
            return;
        }
        let title = match (kind, after) {
            (_, AfterChoose::LibraryFolder) => tr("chooser.library.folder"),
            (_, AfterChoose::RecordFolder) => tr("chooser.record.folder"),
            (_, AfterChoose::PodcastFolder) => tr("chooser.podcast.folder"),
            (_, AfterChoose::ScrobbleExclude) => tr("chooser.scrobble.exclude"),
            (_, AfterChoose::SoundFont) => tr("chooser.soundfont"),
            (_, AfterChoose::InstallSkin) => tr("chooser.install_skin"),
            (ChooseKind::Files, AfterChoose::Add) => tr("chooser.add.files"),
            (ChooseKind::Folder, AfterChoose::Add) => tr("chooser.add.folder"),
            (ChooseKind::Files, AfterChoose::Open) => tr("chooser.open.files"),
            (ChooseKind::Folder, AfterChoose::Open) => tr("chooser.open.folder"),
        };
        // Dateien hinzufügen/öffnen: Filter Audio und Playlists, dazu „Alle Dateien“ (F2)
        let filters = match (kind, after) {
            (ChooseKind::Files, AfterChoose::Add | AfterChoose::Open) => audio_filters(),
            (_, AfterChoose::SoundFont) => vec![
                chooser::FileFilter::extensions(tr("chooser.filter.soundfont"), &["sf2"]),
                chooser::FileFilter::all(tr("chooser.filter.all")),
            ],
            (_, AfterChoose::InstallSkin) => vec![
                chooser::FileFilter::extensions(
                    tr("chooser.filter.addons"),
                    &super::addonctl::INSTALL_EXTENSIONS,
                ),
                chooser::FileFilter::all(tr("chooser.filter.all")),
            ],
            _ => Vec::new(),
        };
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let _ = tx.send((after, chooser::choose_filtered(kind, title, &filters)));
        });
        self.chooser = Some(rx);
    }

    /// Ergebnis der Dateiauswahl übernehmen; `true`, wenn sich die Playlist geändert hat.
    pub(super) fn poll_chooser(&mut self) -> bool {
        let Some(rx) = &self.chooser else {
            return false;
        };
        let (after, choice) = match rx.try_recv() {
            Ok(v) => v,
            Err(std::sync::mpsc::TryRecvError::Empty) => return false,
            Err(_) => {
                self.chooser = None;
                return false;
            }
        };
        self.chooser = None;
        self.chosen(after, choice)
    }

    /// Gewählte Dateien übernehmen.
    pub fn chosen(&mut self, after: AfterChoose, choice: Choice) -> bool {
        match choice {
            Choice::Chosen(paths) if !paths.is_empty() => match after {
                AfterChoose::Add => self.add_paths(&paths) > 0,
                AfterChoose::Open => self.open_paths(&paths),
                AfterChoose::LibraryFolder => {
                    // erneut aufgenommene Ordner: entfernte Titel wieder zulassen (W2)
                    self.ml_include_folders(&paths);
                    self.add_library_folders(&paths)
                }
                AfterChoose::RecordFolder => self.set_record_folder(&paths[0]),
                AfterChoose::PodcastFolder => self.set_podcast_folder(&paths[0]),
                AfterChoose::ScrobbleExclude => self.scrob_exclude(&paths[0]),
                AfterChoose::SoundFont => self.set_soundfont(&paths[0]),
                AfterChoose::InstallSkin => self.install_addon(&paths[0]),
            },
            Choice::Unavailable(msg) => {
                self.notice(tr("msg.no_chooser"), &msg);
                true
            }
            _ => false,
        }
    }

    /// Skin zur Laufzeit wechseln: neues Formular, Fenstergröße und Titel neu; die Sitzung
    /// bleibt (Rückfrage 164). Fehler: Meldung, der bisherige Skin bleibt.
    pub fn switch_skin(&mut self, path: &Path) -> Reaction {
        let new = match open_skin(path) {
            Ok((w, _)) => w,
            Err(e) => {
                self.notice(tr("msg.skin_failed"), &e);
                return Reaction {
                    redraw: true,
                    ..Reaction::default()
                };
            }
        };
        let eq_open = self.equalizer_open();
        let visual = self.form.visual_mode();
        // R2c (BUG-058): Zustand des bisherigen ACS4-Skins merken
        if let Some((k, e)) = self.frame_state_now() {
            self.skin_frames.insert(k, e);
        }
        // BUG-112: Zähler des bisherigen Skins merken
        self.skin_counters = self.skin_counters_now();
        self.skin_windows = self.skin_windows_now();
        // BUG-137 Teil 2: Fenster abgedockter Formulare gehören zum bisherigen Skin
        self.undock_wins.clear();
        self.fold_docks = new.fold_docks;
        self.folds.clear();
        self.form = new.form;
        // BUG-083: ablösbares Formular des neuen Skins (vorher blieb das des bisherigen, nach
        // einem Wechsel mit abgelöster Playlist war die neue nicht mehr abdockbar)
        self.pl = new.pl;
        self.detach_press = None;
        self.redock_pending = false;
        self.form.set_visual_mode(visual);
        self.search = crate::textedit::TextEdit::default();
        self.eq = new.eq;
        let mut forms = new.forms;
        forms.take_over(std::mem::replace(&mut self.forms, forms_placeholder()));
        self.forms = forms;
        let tray = self.has_tray_control();
        if let Some(d) = self.desktop.as_mut() {
            d.tray_control = tray;
        }
        if let Some(e) = self.eq.as_mut() {
            e.open = eq_open;
            e.form.set_pin_source(Arc::new(self.state.pin_source()));
        }
        self.title = new.title;
        self.commands = new.commands;
        self.loaded = new.loaded;
        self.skin_path = Some(path.to_path_buf());
        self.menu = None;
        self.restore_skin_counters();
        self.restore_skin_windows();
        self.form.set_pin_source(Arc::new(self.state.pin_source()));
        self.form.set_modifiers(jam_skin_engine::Modifiers {
            shift: self.modifiers.shift,
            ctrl: self.modifiers.ctrl,
        });
        // Dialog „Einstellungen“ folgt dem neuen Skin (V5)
        let look = self.form.menu_look();
        if let Some(p) = self.prefs.as_mut() {
            p.set_look(look.clone());
            p.model.skin = Some(path.to_path_buf());
        }
        if let Some(p) = self.smart.pane.as_mut() {
            p.set_look(look.clone());
        }
        if let Some(p) = self.plm.rename.as_mut() {
            p.set_look(look.clone());
        }
        // W-7: Dialog „Filter“
        self.filter_set_look();
        if let Some(p) = self.sched.pane.as_mut() {
            p.set_look(look.clone());
        }
        if let Some((_, p)) = self.sched.msg.as_mut() {
            p.set_look(look.clone());
        }
        if let Some(p) = self.conv.pane.as_mut() {
            p.set_look(look.clone());
        }
        if let Some(p) = self.rb.pane.as_mut() {
            p.set_look(look.clone());
        }
        if let Some(p) = self.pc.pane.as_mut() {
            p.set_look(look.clone());
        }
        if let Some(p) = self.pc.search.as_mut() {
            p.set_look(look);
        }
        let size = self
            .apply_frame_state()
            .unwrap_or_else(|| self.form.initial_size());
        self.update();
        Reaction {
            redraw: true,
            resize: Some(size),
            ..Reaction::default()
        }
    }
}

/// Leerer Platzhalter beim Austausch der weiteren Formulare (Skinwechsel).
fn forms_placeholder() -> super::formwins::Panes {
    super::formwins::Panes::empty()
}

/// Pfad ohne Verweise (zum Vergleichen), sonst wie gegeben.
fn canonical(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}

/// Netzadresse (`http(s)://`) im Browser öffnen (`xdg-open`; Podcast-Seite, F6c).
pub fn open_url(url: &str) {
    let l = url.to_ascii_lowercase();
    if !(l.starts_with("http://") || l.starts_with("https://")) || cfg!(test) {
        return;
    }
    match std::process::Command::new("xdg-open").arg(url).spawn() {
        Ok(mut c) => {
            std::thread::spawn(move || c.wait());
        }
        Err(e) => eprintln!("xdg-open {url}: {e}"),
    }
}

/// Ordner der Datei `path` im Dateimanager öffnen (`xdg-open`).
pub fn open_folder(path: &Path) {
    let dir = path.parent().unwrap_or(Path::new("/")).to_path_buf();
    match std::process::Command::new("xdg-open").arg(&dir).spawn() {
        Ok(mut c) => {
            std::thread::spawn(move || c.wait());
        }
        Err(e) => eprintln!(
            "{}",
            trf(
                "msg.folder_failed",
                &[
                    ("dir", &dir.display().to_string()),
                    ("error", &e.to_string())
                ]
            )
        ),
    }
}

/// Filter der Dialoge „Dateien hinzufügen/öffnen“ (F2, Rückfrage 382): alle Audio-Endungen
/// und Playlists, dazu „Alle Dateien“.
/// Einzelne Formatgruppen der Dateiauswahl (F6c): Name (fest, Formatnamen) und Endungen.
/// Zusammen genau [`jam_core::track::AUDIO_EXTENSIONS`] (Test).
pub const FORMAT_GROUPS: &[(&str, &[&str])] = &[
    ("MPEG Audio (MP1, MP2, MP3)", &["mp1", "mp2", "mp3"]),
    ("FLAC", &["flac"]),
    ("Ogg Vorbis / Opus", &["ogg", "oga", "opus"]),
    (
        "WAV / AIFF / CAF",
        &["wav", "wave", "aif", "aiff", "aifc", "caf"],
    ),
    ("MP4 / AAC / ALAC", &["m4a", "m4b", "mp4"]),
    ("Matroska / WebM", &["mka", "mkv", "webm"]),
    ("WavPack", &["wv"]),
    ("TTA", &["tta"]),
    ("Monkey's Audio", &["ape"]),
    ("Musepack", &["mpc"]),
    ("AC-3 / E-AC-3 / DTS", &["ac3", "eac3", "ec3", "dts"]),
    ("DSD (DSF, DSDIFF)", &["dsf", "dff"]),
    ("Tracker (MOD, S3M, XM, IT)", &["mod", "s3m", "xm", "it"]),
    ("MIDI", &["mid", "midi", "kar", "rmi"]),
];

/// Endungen der Playlists in der Dateiauswahl.
pub const PLAYLIST_EXTENSIONS: [&str; 5] = ["m3u", "m3u8", "pls", "xspf", "cue"];

pub fn audio_filters() -> Vec<chooser::FileFilter> {
    let mut exts: Vec<&str> = jam_core::track::AUDIO_EXTENSIONS.to_vec();
    exts.extend(PLAYLIST_EXTENSIONS);
    let mut v = vec![chooser::FileFilter::extensions(
        tr("chooser.filter.audio"),
        &exts,
    )];
    // F6c: vollständige Liste, je Formatgruppe ein Filter
    for (name, e) in FORMAT_GROUPS {
        let label = format!(
            "{name} ({})",
            e.iter()
                .map(|x| format!("*.{x}"))
                .collect::<Vec<_>>()
                .join(" ")
        );
        v.push(chooser::FileFilter::extensions(&label, e));
    }
    v.push(chooser::FileFilter::extensions(
        tr("chooser.filter.playlists"),
        &PLAYLIST_EXTENSIONS,
    ));
    v.push(chooser::FileFilter::all(tr("chooser.filter.all")));
    v
}

#[cfg(test)]
mod filter_tests {
    #[test]
    fn audio_filter_lists_lossless_formats_and_playlists() {
        let f = super::audio_filters();
        assert_eq!(f.len(), super::FORMAT_GROUPS.len() + 3);
        for p in [
            "*.wv", "*.WV", "*.tta", "*.ape", "*.flac", "*.m3u8", "*.cue", "*.opus", "*.dsf",
            "*.dff", "*.mod", "*.xm", "*.it", "*.s3m", "*.mid", "*.kar",
        ] {
            assert!(f[0].patterns.iter().any(|x| x == p), "{p} fehlt");
        }
        assert!(!f[0].patterns.iter().any(|x| x == "*.wvc"));
        assert_eq!(f.last().unwrap().patterns, ["*"]);
        assert!(f[f.len() - 2].patterns.iter().any(|x| x == "*.xspf"));
    }

    /// F6c: Die Gruppen decken genau die Audio-Endungen ab, jede einmal.
    #[test]
    fn format_groups_complete() {
        let mut all: Vec<&str> = super::FORMAT_GROUPS
            .iter()
            .flat_map(|(_, e)| e.iter().copied())
            .collect();
        let n = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), n, "doppelt");
        let mut want = jam_core::track::AUDIO_EXTENSIONS.to_vec();
        want.sort_unstable();
        assert_eq!(all, want);
        let f = super::audio_filters();
        assert!(f[8].name.starts_with("TTA (*.tta)"), "{}", f[8].name);
    }
}
