//! Dialog „Einstellungen“ im Hauptprogramm (V5): Öffnen (Hauptmenü, Strg+P), Änderungen
//! anwenden und speichern. Das Fenster selbst steht in [`crate::settingswin`].
//!
//! Gespeichert wird sofort nach jeder Änderung in `settings.json` (neben der Sitzungsdatei,
//! Rückfrage 213); Skin, Übergänge/ReplayGain, Schnellinfo und Schließen in den Infobereich
//! stehen wie bisher in der Sitzung (beim Beenden geschrieben).

use std::path::PathBuf;

use jam_render::window::{ExtraSpec, Key, PointerEvent, PopupEnv, Reaction};
use jam_render::Surface;
use jam_session::settings::Settings;

use super::FormWindow;
use crate::i18n::{self, tr};
use crate::keys::Bindings;
use crate::settingswin::{
    Action, Change, Model, SettingsPane, SETTINGS_KEY, SETTINGS_OFFSET, SETTINGS_SIZE,
};

impl FormWindow {
    /// Gespeicherte Einstellungen übernehmen (Start): Kürzel, Lautstärkeschritt, Vordergrund.
    /// Die Sprache setzt `main` vorher. `path` = Ort von `settings.json` (`None`: nicht
    /// speichern).
    pub fn set_settings(&mut self, s: Settings, path: Option<PathBuf>) {
        self.bindings = Bindings::from_overrides(&s.shortcuts);
        if s.always_on_top {
            self.on_top = true;
            self.pending_on_top = Some(true);
        }
        // Radio-Browser (Y3b): Logos der Favoriten auch für Einträge der Playlist „Radio“
        crate::rbrowser::register_favorites(&s.radio_browser.favorites);
        self.settings = s;
        self.settings_path = path;
        self.apply_volume_step();
        self.apply_library_folders();
        self.scrob_init();
        self.pc_init();
    }

    /// Aktuelle Einstellungen (zum Speichern beim Beenden).
    pub fn settings(&self) -> Settings {
        let mut s = self.settings.clone();
        s.always_on_top = self.on_top;
        s.shortcuts = self.bindings.overrides();
        s
    }

    /// Lautstärkeschritt (Anteil 0…1).
    pub(super) fn volume_step(&self) -> f64 {
        f64::from(self.settings.volume_step) / 100.0
    }

    fn apply_volume_step(&mut self) {
        let step = self.volume_step();
        if let Some(l) = self.live.as_mut() {
            l.volume_step = step;
        }
        if let Some(d) = self.desktop.as_mut() {
            d.volume_step = step;
        }
    }

    /// Werte für den Dialog.
    fn settings_model(&self) -> Model {
        let devices = jam_audio::list_devices()
            .map(|all| {
                device_options(
                    &all,
                    self.settings.output_device.as_deref(),
                    self.settings.output_device_all,
                )
            })
            .unwrap_or_default();
        Model {
            devices,
            device: self.settings.output_device.clone(),
            device_all: self.settings.output_device_all,
            playback: self.live.as_ref().map(|l| l.session.player().playback()),
            volume_step: self.settings.volume_step,
            volume_curve: self
                .live
                .as_ref()
                .map(|l| l.session.player().dsp().volume_curve),
            skins: self.skin_list(),
            skin: self.skin_path.clone(),
            lang: i18n::lang(),
            scale: self.settings.ui_scale,
            quick_info: self.has_quick_info().then(|| self.quick_info_enabled()),
            on_top: self.on_top,
            close_to_tray: self.close_to_tray(),
            tooltips: self.settings.show_tooltips,
            bindings: self.bindings.clone(),
            library: self.library_model(),
            record: self.settings.record.clone(),
            record_folder: crate::radio::record_folder(&self.settings.record)
                .display()
                .to_string(),
            scrobble: self.scrobble_model(),
            podcasts: self.settings.podcasts.clone(),
            podcast_folder: self.podcast_folder_shown(),
            formats: self.settings.formats.clone(),
            auto_soundfont: jam_audio::formats::soundfont_in(std::path::Path::new(
                jam_audio::formats::SOUNDFONT_DIR,
            ))
            .map(|p| p.display().to_string()),
        }
    }

    /// Dialog öffnen bzw. nach vorn holen.
    pub fn open_settings(&mut self) -> Reaction {
        match self.prefs.as_mut() {
            Some(p) => {
                p.generation += 1;
            }
            None => {
                let pane = SettingsPane::open(self.form.menu_look(), self.settings_model());
                self.prefs = Some(pane);
            }
        }
        Reaction {
            redraw: true,
            ..Reaction::default()
        }
    }

    /// Dialog offen (für Tests).
    #[cfg(test)]
    pub fn settings_pane(&mut self) -> Option<&mut SettingsPane> {
        self.prefs.as_mut()
    }

    pub(super) fn settings_specs(&self, env: &PopupEnv) -> Vec<ExtraSpec> {
        let Some(p) = self.prefs.as_ref() else {
            return Vec::new();
        };
        let origin = self.main_pos.unwrap_or(env.origin);
        let pos = p
            .pos
            .unwrap_or((origin.0 + SETTINGS_OFFSET.0, origin.1 + SETTINGS_OFFSET.1));
        vec![ExtraSpec {
            key: SETTINGS_KEY,
            title: format!("{} – JAM|Player", tr("set.window_title")),
            size: SETTINGS_SIZE,
            pos: Some(pos),
            generation: p.generation,
            min_size: SETTINGS_SIZE,
            max_size: (Some(SETTINGS_SIZE.0), Some(SETTINGS_SIZE.1)),
            ..ExtraSpec::default()
        }]
    }

    pub(super) fn settings_render(&mut self, size: (u32, u32)) -> Option<Surface> {
        self.prefs.as_ref()?.render(size)
    }

    pub(super) fn settings_pointer(&mut self, event: PointerEvent) -> Reaction {
        let Some(p) = self.prefs.as_mut() else {
            return Reaction::default();
        };
        let a = p.pointer(event, SETTINGS_SIZE);
        self.settings_action(a)
    }

    pub(super) fn settings_key(&mut self, k: Option<Key>) -> Reaction {
        let m = self.modifiers;
        let Some(p) = self.prefs.as_mut() else {
            return Reaction::default();
        };
        let a = p.key(k, m);
        self.settings_action(a)
    }

    pub(super) fn settings_moved(&mut self, pos: (i32, i32)) {
        if let Some(p) = self.prefs.as_mut() {
            p.pos = Some(pos);
        }
    }

    pub(super) fn close_settings(&mut self) -> Reaction {
        Reaction {
            redraw: self.prefs.take().is_some(),
            ..Reaction::default()
        }
    }

    /// Bedienung des Dialogs (auch für Tests).
    pub fn settings_action(&mut self, a: Action) -> Reaction {
        match a {
            Action::None => Reaction::default(),
            Action::Redraw => Reaction {
                redraw: true,
                ..Reaction::default()
            },
            Action::Drag => Reaction {
                start_drag: true,
                ..Reaction::default()
            },
            Action::Close => self.close_settings(),
            Action::Apply(c) => {
                let mut r = self.apply_change(c);
                r.redraw = true;
                if let Some(p) = self.prefs.as_mut() {
                    p.generation += 1;
                }
                self.save_settings();
                r
            }
        }
    }

    /// Eine Änderung aus dem Dialog anwenden.
    fn apply_change(&mut self, c: Change) -> Reaction {
        let mut r = Reaction::default();
        match c {
            Change::Device(d) => self.settings.output_device = d,
            Change::DeviceAll(on) => {
                self.settings.output_device_all = on;
                let model = self.settings_model();
                if let Some(p) = self.prefs.as_mut() {
                    p.model.devices = model.devices;
                    p.model.device_all = on;
                }
            }
            Change::Playback(pb) => {
                if let Some(l) = self.live.as_ref() {
                    l.session.player().set_playback(pb);
                }
            }
            Change::VolumeStep(v) => {
                self.settings.volume_step = v;
                self.apply_volume_step();
            }
            // W-1: sofort; gespeichert mit den Klangeinstellungen der Sitzung
            Change::VolumeCurve(c) => {
                if let Some(l) = self.live.as_ref() {
                    let p = l.session.player();
                    let mut d = p.dsp();
                    d.volume_curve = c;
                    p.set_dsp(d);
                }
            }
            Change::Skin(path) => {
                r = self.switch_skin(&path);
                let look = self.form.menu_look();
                let current = self.skin_path.clone();
                if let Some(p) = self.prefs.as_mut() {
                    p.set_look(look);
                    // Fehler: der bisherige Skin bleibt, die Anzeige folgt ihm
                    if current.as_deref() != Some(path.as_path()) {
                        p.model.skin = current;
                        p.message = Some((tr("msg.skin_failed").to_owned(), true));
                    }
                }
            }
            Change::Language(l) => {
                i18n::set_lang(l);
                self.settings.language = Some(l.code().to_owned());
                // Antwort 543: Datum der Podcast-Folgen im Format der Sprache
                self.pc_refresh_progress();
                // Texte des Dialogs neu (Gerätename „Standard“ usw.)
                let model = self.settings_model();
                if let Some(p) = self.prefs.as_mut() {
                    p.model = model;
                }
            }
            Change::QuickInfo(on) => self.set_quick_info(on),
            Change::Scale(v) => {
                // D2: gilt sofort (Fensterschicht übernimmt ihn beim nächsten Ereignis)
                self.settings.ui_scale = jam_session::settings::clamp_ui_scale(v);
                jam_render::set_scale_setting(
                    (self.settings.ui_scale != 0).then_some(self.settings.ui_scale),
                );
                r.redraw = true;
            }
            Change::Tooltips(on) => {
                self.settings.show_tooltips = on;
                if !on {
                    r.redraw |= self.tip_hide();
                }
            }
            Change::OnTop(on) => {
                self.on_top = on;
                r.on_top = Some(on);
            }
            Change::CloseToTray(on) => self.set_close_to_tray(on),
            Change::Shortcuts(b) => self.bindings = b,
            Change::LibraryAdd => self.start_library_chooser(),
            Change::LibraryRemove(k) => self.remove_library_folder(k),
            Change::LibraryRescan => {
                if let Some(l) = &self.library {
                    l.rescan();
                }
            }
            Change::LibraryCancel => {
                if let Some(l) = &self.library {
                    l.request_cancel();
                }
            }
            Change::LibraryWriteRatings(on) => self.settings.library_write_ratings = on,
            // Aufnahme (Y3): gilt für die nächste Aufnahme
            Change::Record(rs) => self.settings.record = rs,
            Change::RecordFolder => self.start_record_chooser(),
            // Scrobbling (Y4): gilt sofort
            Change::Scrobble(s) => {
                self.settings.scrobble = s;
                self.scrob_apply();
            }
            Change::ScrobbleAction(a) => self.scrob_action(a),
            // Podcasts (Y5): gilt sofort (nächstes Aktualisieren nach dem neuen Abstand);
            // geänderte Reihenfolge (R5) sofort in der Playlist
            Change::Podcasts(pc) => {
                let resort = pc.sort != self.settings.podcasts.sort;
                self.settings.podcasts = pc;
                if resort {
                    self.pc_sync_playlist();
                }
            }
            Change::PodcastFolder => self.start_podcast_chooser(),
            // Formate (F4): gilt ab dem nächsten geöffneten Titel
            Change::Formats(f) => {
                f.apply();
                self.settings.formats = f;
            }
            Change::SoundFont => self.start_soundfont_chooser(),
            Change::RebindGlobal => {
                let ok = self
                    .desktop
                    .as_mut()
                    .is_some_and(crate::desktop::Desktop::rebind_shortcuts);
                if !ok {
                    if let Some(p) = self.prefs.as_mut() {
                        p.message = Some((tr("set.global.unavailable").to_owned(), true));
                    }
                }
            }
        }
        r
    }

    /// SoundFont aus der Dateiauswahl (F4): wird geprüft (lesbar, SF2), dann übernommen und
    /// sofort gespeichert; sonst Meldung.
    pub(super) fn set_soundfont(&mut self, file: &std::path::Path) -> bool {
        if let Err(e) = jam_audio::formats::check_soundfont(file) {
            self.notice(tr("msg.soundfont_failed"), &e.to_string());
            return true;
        }
        self.settings.formats.soundfont = file.display().to_string();
        self.settings.formats.apply();
        self.save_settings();
        let model = self.settings_model();
        if let Some(p) = self.prefs.as_mut() {
            p.model = model;
            p.generation += 1;
        }
        true
    }

    /// Angezeigter Zielordner der Podcast-Folgen (R7): Einstellung, sonst die Vorgabe.
    fn podcast_folder_shown(&self) -> String {
        let f = self.settings.podcasts.folder.trim();
        if f.is_empty() {
            super::pcctl::default_folder().display().to_string()
        } else {
            f.to_owned()
        }
    }

    /// Zielordner der Podcast-Folgen aus der Ordnerauswahl (R7); speichert sofort. Schon
    /// geladene Folgen bleiben, wo sie sind.
    pub(super) fn set_podcast_folder(&mut self, dir: &std::path::Path) -> bool {
        self.settings.podcasts.folder = dir.display().to_string();
        self.save_settings();
        let model = self.settings_model();
        if let Some(p) = self.prefs.as_mut() {
            p.model = model;
            p.generation += 1;
        }
        true
    }

    /// Zielordner der Aufnahme aus der Ordnerauswahl (Y3); speichert sofort.
    pub(super) fn set_record_folder(&mut self, dir: &std::path::Path) -> bool {
        self.settings.record.folder = dir.display().to_string();
        self.save_settings();
        let model = self.settings_model();
        if let Some(p) = self.prefs.as_mut() {
            p.model = model;
            p.generation += 1;
        }
        true
    }

    /// `settings.json` schreiben (wenn ein Ort bekannt ist).
    pub(super) fn save_settings(&self) {
        let Some(path) = &self.settings_path else {
            return;
        };
        if let Err(e) = self.settings().save(path) {
            eprintln!(
                "{}",
                i18n::trf(
                    "msg.settings_not_saved",
                    &[
                        ("path", &path.display().to_string()),
                        ("error", &e.to_string())
                    ]
                )
            );
        }
    }
}

/// S13 (BUG-070): Einträge der Geräteauswahl. Kurze Liste (Soundserver, je Kartenausgang ein
/// Eintrag) bzw. mit `all` alle Geräte; das gespeicherte Gerät `saved` bleibt dabei. Der
/// Systemstandard steht im Dialog schon als „Systemstandard“ (`None`) und fehlt hier.
pub(crate) fn device_options(
    all: &[jam_audio::DeviceEntry],
    saved: Option<&str>,
    show_all: bool,
) -> Vec<(Option<String>, String)> {
    use jam_audio::DeviceKind;
    let list = if show_all {
        all.to_vec()
    } else {
        jam_audio::short_list(all, saved)
    };
    list.into_iter()
        .filter(|d| d.kind != DeviceKind::Default)
        .map(|d| {
            let name = device_label(&d);
            (Some(d.id), name)
        })
        .collect()
}

/// Lesbarer Name eines Geräts (Dialog und `--list-devices`).
pub(crate) fn device_label(d: &jam_audio::DeviceEntry) -> String {
    use jam_audio::DeviceKind;
    match d.kind {
        DeviceKind::Default => crate::i18n::tr("set.device.default").to_owned(),
        DeviceKind::Server | DeviceKind::Output => d.name.clone(),
        DeviceKind::Direct => crate::i18n::trf("set.device.direct", &[("name", &d.name)]),
        DeviceKind::Other => {
            let pcm = d.id.strip_prefix("alsa:").unwrap_or(&d.id);
            if d.name.is_empty() || d.name == pcm {
                pcm.to_owned()
            } else {
                format!("{} ({pcm})", d.name)
            }
        }
    }
}

#[cfg(test)]
mod device_tests {
    use super::*;
    use jam_audio::{DeviceEntry, DeviceKind};

    fn e(id: &str, name: &str, kind: DeviceKind) -> DeviceEntry {
        DeviceEntry {
            id: id.into(),
            name: name.into(),
            is_default: false,
            kind,
        }
    }

    /// Kurze Liste ohne Systemstandard (steht als `None` davor), alle mit `hw:` und Rest,
    /// gespeichertes Gerät außerhalb der kurzen Liste bleibt mit lesbarem Namen.
    #[test]
    fn device_options_short_all_and_saved() {
        crate::i18n::set_lang(crate::i18n::Lang::De);
        let all = vec![
            e("alsa:default", "Default ALSA Output", DeviceKind::Default),
            e("alsa:pipewire", "PipeWire", DeviceKind::Server),
            e(
                "alsa:plughw:CARD=Nova7,DEV=0",
                "Arctis Nova 7 – USB Audio",
                DeviceKind::Output,
            ),
            e(
                "alsa:hw:CARD=Nova7,DEV=0",
                "Arctis Nova 7 – USB Audio",
                DeviceKind::Direct,
            ),
            e("alsa:null", "Discard all samples", DeviceKind::Other),
        ];
        let short = device_options(&all, None, false);
        assert_eq!(
            short,
            [
                (Some("alsa:pipewire".into()), "PipeWire".into()),
                (
                    Some("alsa:plughw:CARD=Nova7,DEV=0".into()),
                    "Arctis Nova 7 – USB Audio".into()
                ),
            ]
        );
        let full = device_options(&all, None, true);
        assert_eq!(full.len(), 4);
        assert_eq!(full[2].1, "Arctis Nova 7 – USB Audio – direkt, bit-genau");
        assert_eq!(full[3].1, "Discard all samples (null)");
        let saved = device_options(&all, Some("alsa:hw:CARD=Nova7,DEV=0"), false);
        assert_eq!(saved.len(), 3);
        assert_eq!(saved[2].0.as_deref(), Some("alsa:hw:CARD=Nova7,DEV=0"));
        assert!(is_direct("alsa:hw:CARD=Nova7,DEV=0") && !is_direct("alsa:plughw:CARD=X,DEV=0"));
    }

    fn is_direct(id: &str) -> bool {
        id.strip_prefix("alsa:").unwrap_or(id).starts_with("hw:")
    }
}
