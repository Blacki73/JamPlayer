//! Schlaftimer, Wecker und Meldungsfenster im Hauptfenster (X3, JamPlayer-Festlegung;
//! Rückfragen 244 ff.).
//!
//! - **Dialog** „Schlaftimer und Wecker“ ([`crate::schedwin`]) über das Hauptmenü
//!   („Schlaftimer …“, „Wecker …“) und die Skin-Aktion `acOptionShutdown`.
//! - **Schlaftimer** ([`crate::sched::SleepTimer`]): nach N Minuten, zu einer Uhrzeit, am Ende
//!   des Titels oder der Playlist; dann anhalten (wahlweise ausklingen), JamPlayer beenden,
//!   Ruhezustand oder Herunterfahren über logind – davor 30 s ein Meldungsfenster mit
//!   „Abbrechen“. Der Timer übersteht keinen Neustart.
//! - **Wecker:** startet zur Uhrzeit an den gewählten Tagen eine Playlist von vorn oder eine
//!   Datei, die Lautstärke steigt über N s an; nur solange JamPlayer läuft, nach einem
//!   Neustart wieder (Einstellung).
//! - **Anzeige:** Restzeit bzw. nächste Weckzeit in `prvScheduler` (Tray-Steuerung des Skins,
//!   Anzeigen), im Tooltip des Symbols im Infobereich und in der Fußleiste des Dialogs.
//! - **Meldungsfenster** ([`crate::msgwin`]): auch für die Nachfrage beim Löschen einer
//!   Playlist (X2, Antwort 240).

use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::Duration;

use chrono::{Datelike, NaiveDateTime};
use jam_core::PlayerState;
use jam_desktop::chooser::{self, Choice, ChooseKind};
use jam_desktop::power::PowerAction;
use jam_playlist::{ItemRef, PlaylistId};
use jam_render::window::{ExtraSpec, Key, PointerEvent, PopupEnv, Reaction};
use jam_render::Surface;
use jam_session::settings::{AlarmSource, SleepAction};

use super::{shown_playlist, FormWindow};
use crate::clock::Clock;
use crate::i18n::{tr, trf};
use crate::msgwin::{MsgAction, MsgPane, MSG_KEY, MSG_OFFSET};
use crate::sched::{self, Observe, Ramp, SleepStep, SleepTimer};
use crate::schedwin::{Action, SchedModel, SchedPane, SCHED_KEY, SCHED_OFFSET, SCHED_SIZE};

/// Wartezeit vor Ruhezustand und Herunterfahren.
pub const POWER_DELAY: Duration = Duration::from_secs(30);

/// Aufruf von logind (für Tests austauschbar).
pub type PowerFn = Arc<dyn Fn(PowerAction) -> Result<(), String> + Send + Sync>;

/// Wofür das Meldungsfenster offen ist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MsgPurpose {
    /// Nachfrage vor dem Löschen bzw. Leeren einer Playlist (X2)
    Delete(PlaylistId),
    /// Countdown vor Ruhezustand/Herunterfahren; bis zur Zeit `until` der Uhr
    Power(PowerAction, Duration),
    /// Hinweis mit „OK“ (X6: statt `zenity`/`kdialog`)
    Notice,
    /// Nachfrage „Fehlende Dateien entfernen?“ (`pmMisc`, F6c)
    RemoveMissing(PlaylistId),
    /// H5c: Skin-Datei gibt es schon – ersetzen? (Daten in `FormWindow::addon_pending`)
    AddonReplace,
    /// H5c: Skin installiert – anwenden?
    AddonApply,
}

/// Zustand im Fenster.
pub struct SchedState {
    pub clock: Clock,
    /// laufender Schlaftimer
    pub sleep: Option<SleepTimer>,
    /// Ortszeit der letzten Weckerprüfung
    alarm_prev: Option<NaiveDateTime>,
    /// Lautstärke steigt nach dem Wecken
    ramp: Option<Ramp>,
    /// Dialog
    pub pane: Option<SchedPane>,
    /// Meldungsfenster
    pub msg: Option<(MsgPurpose, MsgPane)>,
    /// logind
    pub power: PowerFn,
    /// JamPlayer beenden (beim nächsten Takt)
    pub quit: bool,
    /// Dateiauswahl für den Wecker
    chooser: Option<Receiver<Choice>>,
}

/// logind im Hintergrund aufrufen; Fehler auf stderr.
fn system_power() -> PowerFn {
    Arc::new(|a| {
        std::thread::spawn(move || {
            if let Err(e) = jam_desktop::power::request(a) {
                eprintln!("{}", trf("msg.power_failed", &[("error", &e)]));
            }
        });
        Ok(())
    })
}

impl Default for SchedState {
    fn default() -> Self {
        SchedState {
            clock: Clock::system(),
            sleep: None,
            alarm_prev: None,
            ramp: None,
            pane: None,
            msg: None,
            power: system_power(),
            quit: false,
            chooser: None,
        }
    }
}

/// `h:mm:ss` bzw. `m:ss`.
pub fn clock_text(d: Duration) -> String {
    let s = d.as_secs();
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

impl FormWindow {
    // ------------------------------------------------------------------ Zustand

    /// Braucht der Zeitplaner den Takt?
    pub(super) fn sched_active(&self) -> bool {
        let s = &self.sched;
        s.sleep.is_some()
            || s.ramp.is_some()
            || s.msg.is_some()
            || s.pane.is_some()
            || s.chooser.is_some()
            || self.settings.alarm.enabled
    }

    /// Restzeit des laufenden Titels.
    fn track_left(&self) -> Option<Duration> {
        let st = &self.state;
        let t = st.current()?;
        (t.duration_ms > 0)
            .then(|| Duration::from_millis(t.duration_ms.saturating_sub(st.position_ms)))
    }

    /// Restzeit der Playlist: laufender Titel und die folgenden Einträge der gezeigten.
    fn playlist_left(&self) -> Option<Duration> {
        let st = &self.state;
        let cur = st.playlist_current?;
        let rest: u64 = st
            .playlist
            .iter()
            .skip(cur + 1)
            .filter(|t| !t.missing)
            .map(|t| t.duration_ms)
            .sum();
        Some(self.track_left().unwrap_or_default() + Duration::from_millis(rest))
    }

    /// Laufende bzw. nächste Aufgabe: Name und Restzeit.
    pub fn sched_view(&self) -> Option<(String, Duration)> {
        let now = self.sched.clock.elapsed();
        if let Some(t) = &self.sched.sleep {
            let left = t
                .remaining(now, self.track_left(), self.playlist_left())
                .unwrap_or_default();
            return Some((tr("sched.task.sleep").to_owned(), left));
        }
        let local = self.sched.clock.local();
        let next = sched::next_alarm(&self.settings.alarm, local)?;
        Some((
            tr("sched.task.alarm").to_owned(),
            (next - local).to_std().unwrap_or_default(),
        ))
    }

    /// Text für Tooltip (Infobereich) und Fußleiste des Dialogs; leer = nichts aktiv.
    pub fn sched_tooltip(&self) -> String {
        let now = self.sched.clock.elapsed();
        if let Some(t) = &self.sched.sleep {
            let left = t.remaining(now, self.track_left(), self.playlist_left());
            return match left {
                Some(l) => trf("sched.tooltip.sleep", &[("time", &clock_text(l))]),
                None => tr("sched.task.sleep").to_owned(),
            };
        }
        let local = self.sched.clock.local();
        match sched::next_alarm(&self.settings.alarm, local) {
            Some(t) => trf(
                "sched.tooltip.alarm",
                &[
                    (
                        "day",
                        crate::schedwin::day_label(t.weekday().number_from_monday() as u8),
                    ),
                    ("time", &sched::hhmm(t)),
                ],
            ),
            None => String::new(),
        }
    }

    // ------------------------------------------------------------------ Takt

    /// Timer, Wecker, Anstieg und Countdown weiterführen; `true` bei Änderungen.
    pub(super) fn sched_tick(&mut self) -> bool {
        let mut changed = self.sched_poll_chooser();
        let now = self.sched.clock.elapsed();
        let local = self.sched.clock.local();
        // Schlaftimer
        if let Some(mut t) = self.sched.sleep.take() {
            let track_left = self.track_left();
            let mut fire = None;
            if let Some(live) = self.live.as_mut() {
                let s = &mut live.session;
                if t.stops_after_track() && !s.nav.stop_after_current {
                    s.nav.stop_after_current = true;
                    s.refresh();
                }
                let o = Observe {
                    playing: s.state() != PlayerState::Stopped,
                    volume: s.player().volume(),
                    track_left,
                };
                match t.step(now, o) {
                    SleepStep::Idle => {}
                    SleepStep::Volume(v) => {
                        s.player().set_volume(v);
                        changed = true;
                    }
                    SleepStep::Fire { restore } => fire = Some(restore),
                }
            } else if let SleepStep::Fire { restore } = t.step(
                now,
                Observe {
                    playing: false,
                    volume: 1.0,
                    track_left: None,
                },
            ) {
                fire = Some(restore);
            }
            match fire {
                Some(restore) => {
                    self.sleep_fire(t.cfg.action, restore);
                    changed = true;
                }
                None => self.sched.sleep = Some(t),
            }
        }
        // Wecker
        // verpasste Weckzeiten (Ruhezustand) nur bis eine Minute zurück nachholen
        let prev = (*self.sched.alarm_prev.get_or_insert(local))
            .max(local - chrono::Duration::seconds(60));
        if sched::alarm_between(&self.settings.alarm, prev, local) {
            self.alarm_fire();
            changed = true;
        }
        self.sched.alarm_prev = Some(local);
        // Anstieg der Lautstärke
        if let Some(r) = self.sched.ramp {
            let (v, done) = r.volume(now);
            if let Some(live) = self.live.as_ref() {
                live.session.player().set_volume(v);
            }
            if done {
                self.sched.ramp = None;
            }
            changed = true;
        }
        // Countdown vor Ruhezustand/Herunterfahren
        changed |= self.power_countdown(now);
        // Fußleiste des Dialogs
        let status = self.sched_tooltip();
        if let Some(p) = self.sched.pane.as_mut() {
            changed |= p.set_status(status);
        }
        changed
    }

    /// Der Schlaftimer löst aus.
    fn sleep_fire(&mut self, action: SleepAction, restore: Option<f32>) {
        if super::debug_enabled() {
            eprintln!(
                "Schlaftimer ausgelöst: {}",
                crate::schedwin::action_label(action)
            );
        }
        if let Some(live) = self.live.as_mut() {
            let s = &mut live.session;
            if s.state() != PlayerState::Stopped {
                s.stop();
            }
            s.nav.stop_after_current = false;
            if let Some(v) = restore {
                s.player().set_volume(v);
            }
        }
        match action {
            SleepAction::Stop => {}
            SleepAction::Quit => self.sched.quit = true,
            SleepAction::Suspend => self.power_ask(PowerAction::Suspend),
            SleepAction::PowerOff => self.power_ask(PowerAction::PowerOff),
        }
        self.update();
    }

    /// Meldungsfenster mit Countdown vor `a` öffnen.
    fn power_ask(&mut self, a: PowerAction) {
        let until = self.sched.clock.elapsed() + POWER_DELAY;
        let title = tr(match a {
            PowerAction::Suspend => "power.title.suspend",
            PowerAction::PowerOff => "power.title.power_off",
        });
        let pane = MsgPane::open(
            self.form.menu_look(),
            title,
            &power_text(a, POWER_DELAY),
            vec![
                ("now".into(), tr("power.now").into()),
                ("cancel".into(), tr("power.cancel").into()),
            ],
            1,
        );
        self.msg_show(MsgPurpose::Power(a, until), pane);
    }

    fn power_countdown(&mut self, now: Duration) -> bool {
        let Some((MsgPurpose::Power(a, until), p)) = self.sched.msg.as_mut() else {
            return false;
        };
        let (a, until) = (*a, *until);
        if now >= until {
            self.sched.msg = None;
            self.power_now(a);
            return true;
        }
        p.set_text(&power_text(a, until - now))
    }

    /// Ruhezustand bzw. Herunterfahren jetzt (beim Herunterfahren endet JamPlayer, damit die
    /// Sitzung gespeichert ist).
    fn power_now(&mut self, a: PowerAction) {
        if let Err(e) = (self.sched.power)(a) {
            eprintln!("{}", trf("msg.power_failed", &[("error", &e)]));
        }
        if a == PowerAction::PowerOff {
            self.sched.quit = true;
        }
    }

    /// Der Wecker weckt: Quelle abspielen, Lautstärke steigt an.
    fn alarm_fire(&mut self) {
        if !self.ensure_live() {
            return;
        }
        let cfg = self.settings.alarm.clone();
        let item = match cfg.source {
            AlarmSource::Playlist => self.alarm_playlist(&cfg.playlist),
            AlarmSource::File => self.alarm_file(&cfg.file),
        };
        let Some(item) = item else {
            eprintln!("{}", trf("msg.alarm_failed", &[("error", &cfg.file)]));
            return;
        };
        let Some(live) = self.live.as_mut() else {
            return;
        };
        let s = &mut live.session;
        let target = s.player().volume();
        let target = if target > 0.0 { target } else { 1.0 };
        if cfg.ramp_s > 0 {
            s.player().set_volume(0.0);
        }
        let _ = s.playlists.set_active(item.playlist);
        s.play_item(item);
        self.sched.ramp = Some(Ramp {
            start: self.sched.clock.elapsed(),
            len: Duration::from_secs(u64::from(cfg.ramp_s)),
            target,
        });
        self.update();
    }

    /// Erster Eintrag der Playlist `name` (leer bzw. unbekannt: die gezeigte).
    fn alarm_playlist(&mut self, name: &str) -> Option<ItemRef> {
        let s = &self.live.as_ref()?.session;
        let list = s
            .playlists
            .all()
            .iter()
            .find(|p| !name.is_empty() && p.name == name)
            .map(|p| p.id)
            .or_else(|| shown_playlist(s))?;
        let p = s.playlists.get(list)?;
        let e = p.entries().first()?;
        Some(ItemRef {
            playlist: list,
            entry: e.id,
        })
    }

    /// Eintrag der Datei `file`: in einer Playlist schon vorhanden, sonst an die gezeigte
    /// angehängt.
    fn alarm_file(&mut self, file: &str) -> Option<ItemRef> {
        if file.is_empty() {
            return None;
        }
        let path = std::path::PathBuf::from(file);
        let find = |w: &FormWindow| {
            let s = &w.live.as_ref()?.session;
            s.playlists.all().iter().find_map(|p| {
                p.entries()
                    .iter()
                    .find(|e| e.location.as_ref().and_then(|l| l.as_path()) == Some(path.as_path()))
                    .map(|e| ItemRef {
                        playlist: p.id,
                        entry: e.id,
                    })
            })
        };
        if let Some(i) = find(self) {
            return Some(i);
        }
        if self.add_paths(std::slice::from_ref(&path)) == 0 {
            return None;
        }
        find(self)
    }

    // ------------------------------------------------------------------ Dialog

    /// Dialog „Schlaftimer und Wecker“ öffnen.
    pub fn sched_open(&mut self) -> bool {
        let playlists = self
            .live
            .as_ref()
            .map(|l| {
                l.session
                    .playlists
                    .all()
                    .iter()
                    .map(|p| p.name.clone())
                    .collect()
            })
            .unwrap_or_default();
        let running = self.sched.sleep.as_ref();
        let model = SchedModel {
            sleep: running.map_or_else(|| self.settings.sleep.clone(), |t| t.cfg.clone()),
            sleep_on: running.is_some(),
            alarm: self.settings.alarm.clone(),
            playlists,
        };
        let pos = self.sched.pane.as_ref().and_then(|p| p.pos);
        let generation = self.sched.pane.as_ref().map_or(0, |p| p.generation + 1);
        let mut pane = SchedPane::open(self.form.menu_look(), model);
        pane.pos = pos;
        pane.generation = generation;
        pane.status = self.sched_tooltip();
        self.sched.pane = Some(pane);
        true
    }

    /// Werte des Dialogs übernehmen: Timer starten bzw. beenden, Einstellungen speichern.
    pub fn sched_apply(&mut self, mut m: SchedModel) {
        m.sleep.clamp();
        m.alarm.clamp();
        self.settings.sleep = m.sleep.clone();
        self.settings.alarm = m.alarm.clone();
        self.save_settings();
        let now = self.sched.clock.elapsed();
        let local = self.sched.clock.local();
        match (m.sleep_on, self.sched.sleep.as_ref()) {
            (true, Some(t)) if t.cfg == m.sleep => {}
            (true, _) => {
                self.sleep_cancel();
                self.sched.sleep = Some(SleepTimer::arm(m.sleep, now, local));
            }
            (false, _) => self.sleep_cancel(),
        }
        // Weckzeiten ab jetzt
        self.sched.alarm_prev = Some(local);
    }

    /// Laufenden Schlaftimer beenden (Lautstärke und „nach dem Titel anhalten“ zurück).
    pub fn sleep_cancel(&mut self) {
        let Some(t) = self.sched.sleep.take() else {
            return;
        };
        if let Some(live) = self.live.as_mut() {
            let s = &mut live.session;
            if t.stops_after_track() && s.nav.stop_after_current {
                s.nav.stop_after_current = false;
                s.refresh();
            }
            if let Some(v) = t.faded_from() {
                s.player().set_volume(v);
            }
        }
    }

    pub(super) fn sched_specs(&self, env: &PopupEnv) -> Vec<ExtraSpec> {
        let origin = self.main_pos.unwrap_or(env.origin);
        let mut v = Vec::new();
        if let Some(p) = self.sched.pane.as_ref() {
            v.push(ExtraSpec {
                key: SCHED_KEY,
                title: format!("{} – JAM|Player", tr("sched.title")),
                size: SCHED_SIZE,
                pos: Some(
                    p.pos
                        .unwrap_or((origin.0 + SCHED_OFFSET.0, origin.1 + SCHED_OFFSET.1)),
                ),
                generation: p.generation,
                min_size: SCHED_SIZE,
                max_size: (Some(SCHED_SIZE.0), Some(SCHED_SIZE.1)),
                ..ExtraSpec::default()
            });
        }
        if let Some((_, p)) = self.sched.msg.as_ref() {
            v.push(ExtraSpec {
                key: MSG_KEY,
                title: format!("{} – JAM|Player", p.title),
                size: p.size(),
                pos: Some(
                    p.pos
                        .unwrap_or((origin.0 + MSG_OFFSET.0, origin.1 + MSG_OFFSET.1)),
                ),
                generation: p.generation,
                min_size: p.size(),
                max_size: (Some(p.size().0), Some(p.size().1)),
                // auch bei verstecktem Hauptfenster (Schlaftimer)
                standalone: true,
                on_top: true,
                ..ExtraSpec::default()
            });
        }
        v
    }

    pub(super) fn sched_render(&mut self, size: (u32, u32)) -> Option<Surface> {
        self.sched.pane.as_ref()?.render(size)
    }

    pub(super) fn sched_pointer(&mut self, event: PointerEvent) -> Reaction {
        let Some(p) = self.sched.pane.as_mut() else {
            return Reaction::default();
        };
        let a = p.pointer(event, SCHED_SIZE);
        self.sched_action(a)
    }

    pub(super) fn sched_key(&mut self, k: Option<Key>, text: Option<&str>) -> Reaction {
        let m = self.modifiers;
        let Some(p) = self.sched.pane.as_mut() else {
            return Reaction::default();
        };
        let a = p.key(k, text, m);
        self.sched_action(a)
    }

    pub(super) fn sched_moved(&mut self, pos: (i32, i32)) {
        if let Some(p) = self.sched.pane.as_mut() {
            p.pos = Some(pos);
        }
    }

    pub(super) fn sched_close(&mut self) -> Reaction {
        Reaction {
            redraw: self.sched.pane.take().is_some(),
            ..Reaction::default()
        }
    }

    /// Bedienung des Dialogs (auch für Tests).
    pub fn sched_action(&mut self, a: Action) -> Reaction {
        let redraw = |b| Reaction {
            redraw: b,
            ..Reaction::default()
        };
        match a {
            Action::None => Reaction::default(),
            Action::Redraw => redraw(true),
            Action::Drag => Reaction {
                start_drag: true,
                ..Reaction::default()
            },
            Action::Close => self.sched_close(),
            Action::Apply => {
                let Some(p) = self.sched.pane.take() else {
                    return Reaction::default();
                };
                self.sched_apply(p.model);
                self.update();
                redraw(true)
            }
            Action::ChooseFile => {
                if self.sched.chooser.is_none() {
                    let (tx, rx) = channel();
                    std::thread::spawn(move || {
                        let _ = tx.send(chooser::choose(ChooseKind::Files, tr("chooser.alarm")));
                    });
                    self.sched.chooser = Some(rx);
                }
                Reaction::default()
            }
        }
    }

    fn sched_poll_chooser(&mut self) -> bool {
        let Some(rx) = &self.sched.chooser else {
            return false;
        };
        let c = match rx.try_recv() {
            Ok(c) => c,
            Err(std::sync::mpsc::TryRecvError::Empty) => return false,
            Err(_) => {
                self.sched.chooser = None;
                return false;
            }
        };
        self.sched.chooser = None;
        match c {
            Choice::Chosen(p) if !p.is_empty() => {
                let Some(pane) = self.sched.pane.as_mut() else {
                    return false;
                };
                pane.model.alarm.file = p[0].to_string_lossy().into_owned();
                pane.generation += 1;
                true
            }
            Choice::Unavailable(m) => {
                self.notice(tr("msg.no_chooser"), &m);
                true
            }
            _ => false,
        }
    }

    /// Dialog offen (für Tests).
    #[cfg(test)]
    pub fn sched_pane(&mut self) -> Option<&mut SchedPane> {
        self.sched.pane.as_mut()
    }

    // ------------------------------------------------------------------ Meldungsfenster

    /// Meldungsfenster zeigen (ersetzt ein offenes; Lage bleibt).
    pub(super) fn msg_show(&mut self, purpose: MsgPurpose, mut pane: MsgPane) {
        if let Some((_, old)) = self.sched.msg.as_ref() {
            pane.pos = old.pos;
            pane.generation = old.generation + 1;
        }
        self.sched.msg = Some((purpose, pane));
    }

    /// Hinweis mit „OK“ im eigenen Meldungsfenster (X6, statt `zenity`/`kdialog`); der Text
    /// geht auch auf stderr. Eine offene Nachfrage (Löschen, Countdown) wird nicht ersetzt.
    pub(super) fn notice(&mut self, title: &str, text: &str) {
        eprintln!("{title}: {text}");
        if self
            .sched
            .msg
            .as_ref()
            .is_some_and(|(p, _)| *p != MsgPurpose::Notice)
        {
            return;
        }
        let pane = MsgPane::open(
            self.form.menu_look(),
            title,
            text,
            vec![("ok".into(), tr("msg.ok").into())],
            0,
        );
        self.msg_show(MsgPurpose::Notice, pane);
    }

    /// Wofür das Meldungsfenster offen ist (Tests).
    #[cfg(test)]
    pub fn msg_purpose(&self) -> Option<MsgPurpose> {
        self.sched.msg.as_ref().map(|(p, _)| *p)
    }

    pub(super) fn msg_render(&mut self, size: (u32, u32)) -> Option<Surface> {
        self.sched.msg.as_ref()?.1.render(size)
    }

    pub(super) fn msg_pointer(&mut self, event: PointerEvent) -> Reaction {
        let Some((_, p)) = self.sched.msg.as_mut() else {
            return Reaction::default();
        };
        let size = p.size();
        let a = p.pointer(event, size);
        self.msg_action(a)
    }

    pub(super) fn msg_key(&mut self, k: Option<Key>, text: Option<&str>) -> Reaction {
        let m = self.modifiers;
        let Some((_, p)) = self.sched.msg.as_mut() else {
            return Reaction::default();
        };
        let a = p.key(k, text, m);
        self.msg_action(a)
    }

    pub(super) fn msg_moved(&mut self, pos: (i32, i32)) {
        if let Some((_, p)) = self.sched.msg.as_mut() {
            p.pos = Some(pos);
        }
    }

    pub(super) fn msg_open_now(&self) -> bool {
        self.sched.msg.is_some()
    }

    /// Bedienung des Meldungsfensters (auch für Tests).
    pub fn msg_action(&mut self, a: MsgAction) -> Reaction {
        let redraw = |b| Reaction {
            redraw: b,
            ..Reaction::default()
        };
        match a {
            MsgAction::None => Reaction::default(),
            MsgAction::Redraw => redraw(true),
            MsgAction::Drag => Reaction {
                start_drag: true,
                ..Reaction::default()
            },
            MsgAction::Close => redraw(self.sched.msg.take().is_some()),
            MsgAction::Button(id) => {
                let Some((purpose, _)) = self.sched.msg.take() else {
                    return Reaction::default();
                };
                match (purpose, id.as_str()) {
                    (MsgPurpose::Delete(pid), "yes") => {
                        self.pl_delete(pid);
                    }
                    (MsgPurpose::Power(a, _), "now") => self.power_now(a),
                    (MsgPurpose::RemoveMissing(pid), "yes") => {
                        self.remove_missing(pid);
                    }
                    (p @ (MsgPurpose::AddonReplace | MsgPurpose::AddonApply), id) => {
                        return self.addon_answer(p, id);
                    }
                    _ => {}
                }
                redraw(true)
            }
        }
    }

    /// Schließen durch die Fensterverwaltung.
    pub(super) fn msg_close(&mut self) -> Reaction {
        self.msg_action(MsgAction::Close)
    }

    /// Fensterverwaltung oder Quit-Auftrag des Schlaftimers: beenden?
    pub(super) fn sched_take_quit(&mut self) -> bool {
        std::mem::take(&mut self.sched.quit)
    }
}

/// Countdown-Text.
fn power_text(a: PowerAction, left: Duration) -> String {
    let s = left.as_secs() + u64::from(left.subsec_nanos() > 0);
    trf(
        match a {
            PowerAction::Suspend => "power.ask.suspend",
            PowerAction::PowerOff => "power.ask.power_off",
        },
        &[("s", &s.to_string())],
    )
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Mutex;

    use jam_audio::Player;
    use jam_core::AudioSpec;
    use jam_render::window::WindowContent;
    use jam_session::settings::{AlarmSettings, Settings, SleepSettings, SleepWhen};
    use jam_session::Session;

    use super::super::tests_support::wav;
    use super::super::{load_skin, Command, MAIN_FORM};
    use super::*;
    use crate::schedwin::{Row, Target};
    use crate::testskin;

    /// Montag, 21.12.2026, `h`:`m`:`s`.
    fn monday(h: u32, m: u32, s: u32) -> NaiveDateTime {
        chrono::NaiveDate::from_ymd_opt(2026, 12, 21)
            .unwrap()
            .and_hms_opt(h, m, s)
            .unwrap()
    }

    /// Fenster mit Sitzung und stehender Uhr (`wall0`): Playlist „Default“ mit drei WAVs
    /// (je 60 s), Lautstärke 0,8; logind als Attrappe (Aufrufe in `calls`).
    fn window(
        tag: &str,
        wall0: NaiveDateTime,
    ) -> (FormWindow, PathBuf, Arc<Mutex<Vec<PowerAction>>>) {
        let dir = std::env::temp_dir().join(format!("jam-x3-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (player, pipe) = Player::offline(AudioSpec::new(8000, 1));
        std::mem::forget(pipe);
        player.set_volume(0.8);
        let mut session = Session::new(player, 1);
        let id = session.playlists.create("Default");
        let files: Vec<_> = (1..=3)
            .map(|n| {
                let p = dir.join(format!("{n}.wav"));
                wav(&p, 8000, 600, &format!("Lied {n}"));
                jam_playlist::Entry::file(p)
            })
            .collect();
        session.playlists.get_mut(id).unwrap().add(files).unwrap();
        let (skin, _) = load_skin(&testskin::acs5_forms()).unwrap();
        let mut win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        win.attach(session);
        win.set_settings(Settings::default(), Some(dir.join("settings.json")));
        win.sched.clock = Clock::manual(wall0);
        let calls = Arc::new(Mutex::new(Vec::new()));
        let c = calls.clone();
        win.sched.power = Arc::new(move |a| {
            c.lock().unwrap().push(a);
            Ok(())
        });
        win.render((120, 250));
        (win, dir, calls)
    }

    fn state_is(win: &mut FormWindow, want: PlayerState) {
        for _ in 0..200 {
            win.tick();
            if win.session().unwrap().state() == want {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(win.session().unwrap().state(), want);
    }

    fn play(win: &mut FormWindow, k: usize) {
        win.commands().push(Command::PlayEntry(k));
        let mut r = Reaction::default();
        win.run_commands(&mut r);
        state_is(win, PlayerState::Playing);
    }

    fn arm(win: &mut FormWindow, sleep: SleepSettings) {
        let alarm = win.settings.alarm.clone();
        win.sched_apply(SchedModel {
            sleep,
            sleep_on: true,
            alarm,
            playlists: Vec::new(),
        });
    }

    fn advance(win: &mut FormWindow, s: u64) {
        win.sched.clock.advance(Duration::from_secs(s));
        win.tick();
    }

    fn volume(win: &mut FormWindow) -> f32 {
        win.session().unwrap().player().volume()
    }

    /// „Nach 1 Minute“ mit 10 s Ausklingen: Lautstärke sinkt ab 50 s, nach 60 s ist die
    /// Wiedergabe gestoppt und die Lautstärke wieder wie vorher; `prvScheduler` zeigt die
    /// Restzeit, der Tooltip ebenso.
    #[test]
    fn sleep_after_one_minute_fades_and_stops() {
        let (mut win, dir, _) = window("after", monday(22, 0, 0));
        play(&mut win, 0);
        arm(
            &mut win,
            SleepSettings {
                minutes: 1,
                fade_s: 10,
                ..SleepSettings::default()
            },
        );
        advance(&mut win, 20);
        assert_eq!(
            win.state().scheduler,
            Some(("Schlaftimer".to_owned(), 40_000))
        );
        assert_eq!(win.sched_tooltip(), "Schlaftimer: noch 0:40");
        assert!(win
            .main_menu()
            .iter()
            .any(|i| i.id == "sched.sleep" && i.mark == jam_skin_engine::menu::Mark::Check));
        advance(&mut win, 30);
        assert!(
            (volume(&mut win) - 0.8).abs() < 1e-3,
            "Beginn des Ausklingens"
        );
        advance(&mut win, 5);
        assert!(
            (volume(&mut win) - 0.4).abs() < 0.02,
            "{}",
            volume(&mut win)
        );
        assert_eq!(win.session().unwrap().state(), PlayerState::Playing);
        advance(&mut win, 5);
        state_is(&mut win, PlayerState::Stopped);
        assert!((volume(&mut win) - 0.8).abs() < 1e-3, "Lautstärke zurück");
        assert!(win.sched.sleep.is_none());
        assert_eq!(win.state().scheduler, None);
        assert_eq!(win.sched_tooltip(), "");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// „Am Ende des Titels“: die Sitzung hält nach dem Titel an; danach löst der Timer aus.
    /// Abschalten im Dialog nimmt „nach dem Titel anhalten“ zurück.
    #[test]
    fn sleep_at_end_of_track() {
        let (mut win, dir, _) = window("track", monday(22, 0, 0));
        play(&mut win, 0);
        let cfg = SleepSettings {
            when: SleepWhen::TrackEnd,
            ..SleepSettings::default()
        };
        arm(&mut win, cfg.clone());
        win.tick();
        assert!(win.session().unwrap().nav.stop_after_current);
        let alarm = win.settings.alarm.clone();
        win.sched_apply(SchedModel {
            sleep: cfg.clone(),
            sleep_on: false,
            alarm,
            playlists: Vec::new(),
        });
        assert!(!win.session().unwrap().nav.stop_after_current);
        arm(&mut win, cfg);
        win.tick();
        // Ende des Titels: die Sitzung stoppt
        win.session().unwrap().stop();
        state_is(&mut win, PlayerState::Stopped);
        win.tick();
        assert!(win.sched.sleep.is_none(), "ausgelöst");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// „JamPlayer beenden“: der nächste Takt schließt; Ruhezustand: 30 s Meldungsfenster mit
    /// Countdown, dann logind; Herunterfahren abbrechen bzw. sofort.
    #[test]
    fn sleep_quit_and_power() {
        let (mut win, dir, calls) = window("power", monday(22, 0, 0));
        play(&mut win, 0);
        arm(
            &mut win,
            SleepSettings {
                minutes: 1,
                action: SleepAction::Quit,
                ..SleepSettings::default()
            },
        );
        advance(&mut win, 60);
        assert!(win.external().close, "beendet");
        assert!(!win.external().close, "nur einmal");
        // Ruhezustand
        arm(
            &mut win,
            SleepSettings {
                minutes: 1,
                action: SleepAction::Suspend,
                ..SleepSettings::default()
            },
        );
        advance(&mut win, 60);
        assert_eq!(
            win.msg_purpose()
                .map(|p| matches!(p, MsgPurpose::Power(PowerAction::Suspend, _))),
            Some(true)
        );
        assert_eq!(
            win.sched.msg.as_ref().unwrap().1.text,
            "Der Rechner geht in 30 s in den Ruhezustand."
        );
        advance(&mut win, 29);
        assert_eq!(
            win.sched.msg.as_ref().unwrap().1.text,
            "Der Rechner geht in 1 s in den Ruhezustand."
        );
        assert!(calls.lock().unwrap().is_empty());
        advance(&mut win, 1);
        assert_eq!(*calls.lock().unwrap(), [PowerAction::Suspend]);
        assert!(win.msg_purpose().is_none());
        assert!(!win.external().close, "Ruhezustand beendet nicht");
        // Herunterfahren: Abbrechen
        arm(
            &mut win,
            SleepSettings {
                minutes: 1,
                action: SleepAction::PowerOff,
                ..SleepSettings::default()
            },
        );
        advance(&mut win, 60);
        assert_eq!(win.sched.msg.as_ref().unwrap().1.title, "Herunterfahren");
        win.msg_action(MsgAction::Button("cancel".into()));
        advance(&mut win, 40);
        assert_eq!(calls.lock().unwrap().len(), 1);
        // … und sofort: logind, dann Ende
        arm(
            &mut win,
            SleepSettings {
                minutes: 1,
                action: SleepAction::PowerOff,
                ..SleepSettings::default()
            },
        );
        advance(&mut win, 60);
        win.msg_action(MsgAction::Button("now".into()));
        assert_eq!(
            *calls.lock().unwrap(),
            [PowerAction::Suspend, PowerAction::PowerOff]
        );
        assert!(win.external().close);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Wecker 07:00 an Werktagen mit Playlist „Wecker“: spielt deren ersten Eintrag, die
    /// Lautstärke steigt in 10 s auf den vorigen Wert; nicht zweimal; Samstag nicht.
    #[test]
    fn alarm_plays_playlist_with_ramp() {
        let (mut win, dir, _) = window("alarm", monday(6, 59, 50));
        let s = win.session().unwrap();
        let id = s.playlists.create("Wecker");
        let p = dir.join("weck.wav");
        wav(&p, 8000, 600, "Weckruf");
        s.playlists
            .get_mut(id)
            .unwrap()
            .add([jam_playlist::Entry::file(p)])
            .unwrap();
        win.settings.alarm = AlarmSettings {
            enabled: true,
            hour: 7,
            minute: 0,
            days: vec![1, 2, 3, 4, 5],
            playlist: "Wecker".into(),
            ramp_s: 10,
            ..AlarmSettings::default()
        };
        win.tick();
        assert_eq!(win.sched_tooltip(), "Wecker: Mo 07:00");
        assert_eq!(win.state().scheduler, Some(("Wecker".to_owned(), 10_000)));
        advance(&mut win, 9);
        assert_eq!(win.session().unwrap().state(), PlayerState::Stopped);
        advance(&mut win, 1);
        state_is(&mut win, PlayerState::Playing);
        let s = win.session().unwrap();
        assert_eq!(s.nav.current().map(|i| i.playlist), Some(id));
        assert!(volume(&mut win) < 0.1, "leise beginnen");
        advance(&mut win, 5);
        assert!(
            (volume(&mut win) - 0.4).abs() < 0.02,
            "{}",
            volume(&mut win)
        );
        advance(&mut win, 5);
        assert!((volume(&mut win) - 0.8).abs() < 1e-3);
        assert!(win.sched.ramp.is_none());
        // nächster: Dienstag
        assert_eq!(win.sched_tooltip(), "Wecker: Di 07:00");
        // Ruhezustand über die Weckzeit hinweg (bis Di 07:02): nicht nachgeholt
        win.session().unwrap().stop();
        state_is(&mut win, PlayerState::Stopped);
        advance(&mut win, 24 * 3600 + 110);
        assert_eq!(win.session().unwrap().state(), PlayerState::Stopped);
        assert_eq!(win.sched_tooltip(), "Wecker: Mi 07:00");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Wecker mit einer Datei, die in keiner Playlist steht: angehängt und gespielt.
    #[test]
    fn alarm_plays_file() {
        let (mut win, dir, _) = window("alarmfile", monday(6, 59, 59));
        let p = dir.join("datei.wav");
        wav(&p, 8000, 600, "Datei");
        win.settings.alarm = AlarmSettings {
            enabled: true,
            source: AlarmSource::File,
            file: p.to_string_lossy().into_owned(),
            ramp_s: 0,
            ..AlarmSettings::default()
        };
        win.tick();
        advance(&mut win, 1);
        state_is(&mut win, PlayerState::Playing);
        let s = win.session().unwrap();
        let list = &s.playlists.all()[0];
        assert_eq!(list.len(), 4);
        assert_eq!(s.nav.current().map(|i| i.entry), Some(list.entries()[3].id));
        assert!((volume(&mut win) - 0.8).abs() < 1e-3, "ohne Anstieg");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Dialog über das Hauptmenü: Werte ändern, OK startet den Timer und speichert; nach einem
    /// Neustart läuft der Wecker wieder, der Timer nicht.
    #[test]
    fn dialog_saves_settings_and_restart() {
        let (mut win, dir, _) = window("dialog", monday(21, 0, 0));
        win.run_menu_command("sched.sleep");
        let p = win.sched_pane().expect("Dialog");
        assert!(!p.model.sleep_on);
        for t in [
            Target::Next(Row::SleepOn, 0),
            Target::Prev(Row::Amount, 0),
            Target::Next(Row::AlarmOn, 0),
            Target::Day(7),
        ] {
            p.activate(t);
        }
        let r = win.sched_action(crate::schedwin::Action::Apply);
        assert!(r.redraw);
        assert!(win.sched_pane().is_none());
        assert_eq!(win.sched.sleep.as_ref().unwrap().cfg.minutes, 20);
        let text = std::fs::read_to_string(dir.join("settings.json")).unwrap();
        let saved = Settings::from_json(&text).unwrap();
        assert_eq!(saved.sleep.minutes, 20);
        assert!(saved.alarm.enabled);
        assert_eq!(saved.alarm.days, [1, 2, 3, 4, 5, 6]);
        // Dialog zeigt den laufenden Timer
        win.run_menu_command("sched.alarm");
        assert!(win.sched_pane().unwrap().model.sleep_on);
        win.sched_action(crate::schedwin::Action::Close);
        // Neustart: Einstellungen wie gespeichert
        let (mut win2, dir2, _) = window("dialog2", monday(21, 0, 0));
        win2.set_settings(saved, None);
        assert!(win2.sched.sleep.is_none());
        assert!(win2.sched_active(), "Wecker läuft");
        assert_eq!(win2.sched_tooltip(), "Wecker: Di 07:00");
        // Skin-Aktion `acOptionShutdown` öffnet den Dialog
        win2.commands()
            .push(Command::Action("acOptionShutdown".into()));
        let mut r = Reaction::default();
        win2.run_commands(&mut r);
        assert!(win2.sched_pane().is_some());
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&dir2);
    }

    /// §3.9: fehlende Dateien sind nicht verfügbar (Hinweis übersetzt); beim Abspielen
    /// übersprungen und dann ebenso gezeigt.
    #[test]
    fn missing_entries_shown_and_skipped() {
        let (mut win, dir, _) = window("missing", monday(12, 0, 0));
        let s = win.session().unwrap();
        let id = s.playlists.all()[0].id;
        s.playlists
            .get_mut(id)
            .unwrap()
            .add([jam_playlist::Entry::file(dir.join("fehlt.wav"))])
            .unwrap();
        win.tick();
        let st = win.state();
        assert_eq!(st.missing_text, "< nicht gefunden >");
        assert!(st.playlist[3].missing);
        assert!(!st.playlist[0].missing);
        // Datei 1 verschwindet: erst beim Abspielen erkannt, übersprungen
        std::fs::remove_file(dir.join("1.wav")).unwrap();
        assert!(!win.state().playlist[0].missing);
        play(&mut win, 0);
        let s = win.session().unwrap();
        assert_eq!(
            s.nav.current().map(|i| i.entry),
            Some(s.playlists.all()[0].entries()[1].id)
        );
        win.tick();
        assert!(win.state().playlist[0].missing);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
