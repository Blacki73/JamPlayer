//! Dialog „Schlaftimer und Wecker“ (X3, JamPlayer-Festlegung): eigenes Fenster im Stil der
//! Einstellungen. Oben der Schlaftimer (ein/aus, wann, Minuten bzw. Uhrzeit, was dann,
//! Ausklingen), unten der Wecker (ein/aus, Uhrzeit, Wochentage, Quelle, Anstieg der
//! Lautstärke). Werte wählt man mit ‹ › wie in den Einstellungen; „OK“ übernimmt (startet
//! bzw. beendet den Timer, speichert die Einstellungen), „Abbrechen“ verwirft.
//! In der Fußleiste steht, was gerade läuft (Restzeit, nächste Weckzeit).

use jam_render::window::{Key, KeyModifiers, PointerButton, PointerEvent};
use jam_render::{Pargb, Rect, Surface};
use jam_session::settings::{AlarmSettings, AlarmSource, SleepAction, SleepSettings, SleepWhen};
use jam_skin_engine::menu::MenuLook;
use jam_skin_engine::text::HAlign;

use crate::i18n::{tr, trf};
use crate::infowin::{field_box, palette, Palette};
use crate::msgwin::{
    choice, draw_text, foot_button, foot_line, frame, style, ARROW_W, FOOT_H, HEAD_H,
};
use jam_ui::Interact;

/// Schlüssel des Fensters (weitere Fenster).
pub const SCHED_KEY: u64 = 13;
/// Größe des Fensters.
pub const SCHED_SIZE: (u32, u32) = (500, 456);
/// Abstand zum Hauptfenster beim ersten Öffnen.
pub const SCHED_OFFSET: (i32, i32) = (70, 40);

const LABEL_X: i32 = 24;
const CTRL_X: i32 = 190;
const ROW_H: i32 = 28;
const FIELD_H: i32 = 22;
const SLEEP_TOP: i32 = HEAD_H + 30;
const ALARM_TOP: i32 = SLEEP_TOP + 5 * ROW_H + 32;
const FOOT_BTN: (i32, i32) = (96, 24);

/// Minuten für „nach N Minuten“.
pub const MINUTES: [u32; 12] = [1, 5, 10, 15, 20, 30, 45, 60, 90, 120, 180, 240];
/// Ausklingen in Sekunden (0 = aus).
pub const FADES: [u32; 8] = [0, 5, 10, 15, 20, 30, 45, 60];
/// Anstieg der Lautstärke beim Wecken in Sekunden (0 = sofort).
pub const RAMPS: [u32; 8] = [0, 5, 10, 15, 30, 60, 120, 300];
const WHENS: [SleepWhen; 4] = [
    SleepWhen::After,
    SleepWhen::At,
    SleepWhen::TrackEnd,
    SleepWhen::PlaylistEnd,
];
const ACTIONS: [SleepAction; 4] = [
    SleepAction::Stop,
    SleepAction::Quit,
    SleepAction::Suspend,
    SleepAction::PowerOff,
];

/// Zeilen des Dialogs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    SleepOn,
    When,
    /// Minuten bzw. Uhrzeit (Teil 0 = Stunde, 1 = Minute)
    Amount,
    Action,
    Fade,
    AlarmOn,
    /// Teil 0 = Stunde, 1 = Minute
    AlarmTime,
    Days,
    Source,
    /// Playlist (Auswahl) bzw. Datei (Knopf)
    SourceValue,
    Ramp,
}

const ROWS: [Row; 11] = [
    Row::SleepOn,
    Row::When,
    Row::Amount,
    Row::Action,
    Row::Fade,
    Row::AlarmOn,
    Row::AlarmTime,
    Row::Days,
    Row::Source,
    Row::SourceValue,
    Row::Ramp,
];

/// Getroffene Stelle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// ‹ in Zeile (Teil)
    Prev(Row, u8),
    /// › in Zeile (Teil)
    Next(Row, u8),
    /// Wochentag 1…7 umschalten
    Day(u8),
    /// Datei für den Wecker wählen
    ChooseFile,
    Ok,
    Cancel,
}

/// Ergebnis einer Bedienung.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    None,
    Redraw,
    Drag,
    Close,
    /// Übernehmen (Werte in [`SchedPane::model`])
    Apply,
    /// Dateiauswahl für den Wecker öffnen
    ChooseFile,
}

/// Werte des Dialogs.
#[derive(Debug, Clone, PartialEq)]
pub struct SchedModel {
    pub sleep: SleepSettings,
    /// Schlaftimer läuft bzw. soll laufen
    pub sleep_on: bool,
    pub alarm: AlarmSettings,
    /// Namen der Playlists (Quelle des Weckers)
    pub playlists: Vec<String>,
}

/// Index des nächsten Werts in `list` zu `v`.
fn nearest(list: &[u32], v: u32) -> usize {
    list.iter()
        .enumerate()
        .min_by_key(|(_, x)| x.abs_diff(v))
        .map_or(0, |(k, _)| k)
}

/// In `list` einen Schritt weiter (`dir` ±1, ohne Umlauf).
fn step_list(list: &[u32], v: u32, dir: i32) -> u32 {
    let k = nearest(list, v) as i32 + dir;
    list[k.clamp(0, list.len() as i32 - 1) as usize]
}

/// Stunde ±1 mit Umlauf.
fn step_hour(h: u8, dir: i32) -> u8 {
    (i32::from(h) + dir).rem_euclid(24) as u8
}

/// Minute in 5er-Schritten mit Umlauf (andere Werte auf den nächsten Schritt).
fn step_minute(m: u8, dir: i32) -> u8 {
    let m = i32::from(m);
    let next = if dir > 0 {
        (m / 5 + 1) * 5
    } else if m % 5 != 0 {
        m / 5 * 5
    } else {
        m - 5
    };
    next.rem_euclid(60) as u8
}

/// Text „N min“ bzw. „N s“/„aus“.
fn secs_label(s: u32, zero: &'static str) -> String {
    if s == 0 {
        tr(zero).to_owned()
    } else {
        trf("sched.n_s", &[("n", &s.to_string())])
    }
}

pub fn when_label(w: SleepWhen) -> &'static str {
    tr(match w {
        SleepWhen::After => "sched.when.after",
        SleepWhen::At => "sched.when.at",
        SleepWhen::TrackEnd => "sched.when.track_end",
        SleepWhen::PlaylistEnd => "sched.when.playlist_end",
    })
}

pub fn action_label(a: SleepAction) -> &'static str {
    tr(match a {
        SleepAction::Stop => "sched.action.stop",
        SleepAction::Quit => "sched.action.quit",
        SleepAction::Suspend => "sched.action.suspend",
        SleepAction::PowerOff => "sched.action.power_off",
    })
}

/// Kurzname des Wochentags 1…7.
pub fn day_label(d: u8) -> &'static str {
    tr(match d {
        1 => "sched.day.1",
        2 => "sched.day.2",
        3 => "sched.day.3",
        4 => "sched.day.4",
        5 => "sched.day.5",
        6 => "sched.day.6",
        _ => "sched.day.7",
    })
}

impl SchedModel {
    /// Zeile bedienbar?
    pub fn enabled(&self, row: Row) -> bool {
        match row {
            Row::Amount => matches!(self.sleep.when, SleepWhen::After | SleepWhen::At),
            Row::Fade => self.sleep.when != SleepWhen::PlaylistEnd,
            _ => true,
        }
    }

    /// Wert einer Zeile ändern (`dir` ±1).
    pub fn step(&mut self, row: Row, part: u8, dir: i32) {
        if !self.enabled(row) {
            return;
        }
        let s = &mut self.sleep;
        let a = &mut self.alarm;
        let cycle = |k: usize, n: usize| (k as i32 + dir).rem_euclid(n as i32) as usize;
        match row {
            Row::SleepOn => self.sleep_on = !self.sleep_on,
            Row::When => {
                let k = WHENS.iter().position(|w| *w == s.when).unwrap_or(0);
                s.when = WHENS[cycle(k, WHENS.len())];
            }
            Row::Amount if s.when == SleepWhen::At => {
                if part == 0 {
                    s.hour = step_hour(s.hour, dir);
                } else {
                    s.minute = step_minute(s.minute, dir);
                }
            }
            Row::Amount => s.minutes = step_list(&MINUTES, s.minutes, dir),
            Row::Action => {
                let k = ACTIONS.iter().position(|w| *w == s.action).unwrap_or(0);
                s.action = ACTIONS[cycle(k, ACTIONS.len())];
            }
            Row::Fade => s.fade_s = step_list(&FADES, s.fade_s, dir),
            Row::AlarmOn => a.enabled = !a.enabled,
            Row::AlarmTime => {
                if part == 0 {
                    a.hour = step_hour(a.hour, dir);
                } else {
                    a.minute = step_minute(a.minute, dir);
                }
            }
            Row::Days => {}
            Row::Source => {
                a.source = match a.source {
                    AlarmSource::Playlist => AlarmSource::File,
                    AlarmSource::File => AlarmSource::Playlist,
                }
            }
            Row::SourceValue => {
                // „“ = aktive Playlist, dann die Namen
                let mut names = vec![String::new()];
                names.extend(self.playlists.iter().cloned());
                let k = names.iter().position(|n| *n == a.playlist).unwrap_or(0);
                a.playlist = names[cycle(k, names.len())].clone();
            }
            Row::Ramp => a.ramp_s = step_list(&RAMPS, a.ramp_s, dir),
        }
    }

    /// Wochentag umschalten.
    pub fn toggle_day(&mut self, d: u8) {
        let days = &mut self.alarm.days;
        if let Some(k) = days.iter().position(|x| *x == d) {
            days.remove(k);
        } else {
            days.push(d);
            days.sort_unstable();
        }
    }

    /// Angezeigter Wert (Teil `part`).
    fn value(&self, row: Row, part: u8) -> String {
        let s = &self.sleep;
        let a = &self.alarm;
        let on = |b: bool| tr(if b { "set.on" } else { "set.off" }).to_owned();
        match row {
            Row::SleepOn => on(self.sleep_on),
            Row::When => when_label(s.when).to_owned(),
            Row::Amount => match s.when {
                SleepWhen::At if part == 0 => format!("{:02}", s.hour),
                SleepWhen::At => format!("{:02}", s.minute),
                SleepWhen::After => trf("sched.n_min", &[("n", &s.minutes.to_string())]),
                _ => "–".to_owned(),
            },
            Row::Action => action_label(s.action).to_owned(),
            Row::Fade => secs_label(s.fade_s, "sched.fade.off"),
            Row::AlarmOn => on(a.enabled),
            Row::AlarmTime if part == 0 => format!("{:02}", a.hour),
            Row::AlarmTime => format!("{:02}", a.minute),
            Row::Days => String::new(),
            Row::Source => tr(match a.source {
                AlarmSource::Playlist => "sched.source.playlist",
                AlarmSource::File => "sched.source.file",
            })
            .to_owned(),
            Row::SourceValue => match a.source {
                AlarmSource::Playlist if a.playlist.is_empty() => {
                    tr("sched.playlist.active").to_owned()
                }
                AlarmSource::Playlist => a.playlist.clone(),
                AlarmSource::File if a.file.is_empty() => tr("sched.file.none").to_owned(),
                AlarmSource::File => std::path::Path::new(&a.file)
                    .file_name()
                    .map_or_else(|| a.file.clone(), |n| n.to_string_lossy().into_owned()),
            },
            Row::Ramp => secs_label(a.ramp_s, "sched.ramp.off"),
        }
    }

    fn label(&self, row: Row) -> &'static str {
        tr(match row {
            Row::SleepOn => "sched.sleep",
            Row::When => "sched.when",
            Row::Amount if self.sleep.when == SleepWhen::At => "sched.time",
            Row::Amount => "sched.minutes",
            Row::Action => "sched.action",
            Row::Fade => "sched.fade",
            Row::AlarmOn => "sched.alarm",
            Row::AlarmTime => "sched.time",
            Row::Days => "sched.days",
            Row::Source => "sched.source",
            Row::SourceValue if self.alarm.source == AlarmSource::File => "sched.file",
            Row::SourceValue => "sched.playlist",
            Row::Ramp => "sched.ramp",
        })
    }

    /// Zeile mit zwei Auswahlfeldern (Stunde, Minute)?
    fn split(&self, row: Row) -> bool {
        row == Row::AlarmTime || (row == Row::Amount && self.sleep.when == SleepWhen::At)
    }
}

/// Zustand des Dialogs.
pub struct SchedPane {
    pub look: MenuLook,
    pub palette: Palette,
    pub model: SchedModel,
    /// Zeile der Fußleiste (laufender Timer, nächster Wecker)
    pub status: String,
    pub pos: Option<(i32, i32)>,
    pub generation: u64,
    /// D0c: Hover/gedrückt der Bedienelemente
    pub ui: Interact,
}

fn row_y(row: Row) -> i32 {
    let k = ROWS.iter().position(|r| *r == row).unwrap_or(0) as i32;
    if k < 5 {
        SLEEP_TOP + k * ROW_H
    } else {
        ALARM_TOP + (k - 5) * ROW_H
    }
}

fn ctrl(row: Row, size: (u32, u32)) -> Rect {
    Rect::new(CTRL_X, row_y(row), size.0 as i32 - CTRL_X - 16, FIELD_H)
}

impl SchedPane {
    pub fn open(look: MenuLook, model: SchedModel) -> SchedPane {
        let (palette, look) = palette(&look);
        SchedPane {
            look,
            palette,
            model,
            status: String::new(),
            pos: None,
            generation: 0,
            ui: Interact::default(),
        }
    }

    /// Neues Aussehen (Skinwechsel).
    pub fn set_look(&mut self, look: MenuLook) {
        let (p, l) = palette(&look);
        self.palette = p;
        self.look = l;
        self.generation += 1;
    }

    /// Fußzeile setzen; `true` bei Änderung.
    pub fn set_status(&mut self, s: String) -> bool {
        if self.status == s {
            return false;
        }
        self.status = s;
        self.generation += 1;
        true
    }

    /// Auswahlfelder einer Zeile (Teil, Rechteck).
    fn fields(&self, row: Row, size: (u32, u32)) -> Vec<(u8, Rect)> {
        let r = ctrl(row, size);
        if self.model.split(row) {
            let w = (r.w - 8) / 2;
            vec![
                (0, Rect::new(r.x, r.y, w, r.h)),
                (1, Rect::new(r.x + w + 8, r.y, w, r.h)),
            ]
        } else {
            vec![(0, r)]
        }
    }

    /// Feld eines Wochentags (1…7).
    fn day_rect(d: u8, size: (u32, u32)) -> Rect {
        let r = ctrl(Row::Days, size);
        let w = (r.w - 6 * 4) / 7;
        Rect::new(r.x + (i32::from(d) - 1) * (w + 4), r.y, w, r.h)
    }

    fn foot_buttons(size: (u32, u32)) -> [(Target, Rect); 2] {
        let (w, h) = (size.0 as i32, size.1 as i32);
        let y = h - FOOT_H + (FOOT_H - FOOT_BTN.1) / 2;
        [
            (
                Target::Ok,
                Rect::new(w - 2 * FOOT_BTN.0 - 20, y, FOOT_BTN.0, FOOT_BTN.1),
            ),
            (
                Target::Cancel,
                Rect::new(w - FOOT_BTN.0 - 12, y, FOOT_BTN.0, FOOT_BTN.1),
            ),
        ]
    }

    /// Stelle unter (`x`, `y`).
    pub fn hit(&self, x: i32, y: i32, size: (u32, u32)) -> Option<Target> {
        if let Some((t, _)) = Self::foot_buttons(size)
            .into_iter()
            .find(|(_, r)| r.contains(x, y))
        {
            return Some(t);
        }
        for row in ROWS {
            if row == Row::Days {
                if let Some(d) = (1..=7).find(|d| Self::day_rect(*d, size).contains(x, y)) {
                    return Some(Target::Day(d));
                }
                continue;
            }
            if row == Row::SourceValue && self.model.alarm.source == AlarmSource::File {
                if ctrl(row, size).contains(x, y) {
                    return Some(Target::ChooseFile);
                }
                continue;
            }
            for (part, r) in self.fields(row, size) {
                if !r.contains(x, y) {
                    continue;
                }
                if x < r.x + ARROW_W {
                    return Some(Target::Prev(row, part));
                }
                if x >= r.right() - ARROW_W {
                    return Some(Target::Next(row, part));
                }
                return None;
            }
        }
        None
    }

    /// Mitte des Ziels `t` (für Tests).
    #[cfg(test)]
    pub fn target_center(&self, t: Target, size: (u32, u32)) -> Option<(i32, i32)> {
        let c = |r: Rect| (r.x + r.w / 2, r.y + r.h / 2);
        match t {
            Target::Ok | Target::Cancel => Self::foot_buttons(size)
                .into_iter()
                .find(|(x, _)| *x == t)
                .map(|(_, r)| c(r)),
            Target::Day(d) => Some(c(Self::day_rect(d, size))),
            Target::ChooseFile => Some(c(ctrl(Row::SourceValue, size))),
            Target::Prev(row, part) | Target::Next(row, part) => {
                let (_, r) = self
                    .fields(row, size)
                    .into_iter()
                    .find(|(p, _)| *p == part)?;
                let x = if matches!(t, Target::Prev(..)) {
                    r.x + ARROW_W / 2
                } else {
                    r.right() - ARROW_W / 2
                };
                Some((x, r.y + r.h / 2))
            }
        }
    }

    /// Ziel ausführen.
    pub fn activate(&mut self, t: Target) -> Action {
        self.generation += 1;
        match t {
            Target::Prev(row, part) => {
                self.model.step(row, part, -1);
                Action::Redraw
            }
            Target::Next(row, part) => {
                self.model.step(row, part, 1);
                Action::Redraw
            }
            Target::Day(d) => {
                self.model.toggle_day(d);
                Action::Redraw
            }
            Target::ChooseFile => Action::ChooseFile,
            Target::Ok => Action::Apply,
            Target::Cancel => Action::Close,
        }
    }

    /// Mausereignis (Koordinaten im Fenster).
    /// Mausereignis (Koordinaten im Fenster); D0c: Hover und Drücken der Bedienelemente
    /// werden nachgeführt und neu gezeichnet, wenn sie sich ändern.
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
        match ev {
            PointerEvent::Pressed(x, y, PointerButton::Left) => match self.hit(x, y, size) {
                Some(t) => self.activate(t),
                None if y < HEAD_H => Action::Drag,
                None => Action::None,
            },
            _ => Action::None,
        }
    }

    /// Taste: Escape schließt, Eingabe übernimmt.
    pub fn key(&mut self, k: Option<Key>, _text: Option<&str>, _m: KeyModifiers) -> Action {
        match k {
            Some(Key::Escape) => Action::Close,
            Some(Key::Enter) => Action::Apply,
            _ => Action::None,
        }
    }

    /// Bild des Dialogs.
    pub fn render(&self, size: (u32, u32)) -> Option<Surface> {
        self.ui.begin();
        let mut s = Surface::for_ui(size.0, size.1)?;
        let c = &self.palette;
        let look = &self.look;
        let (w, h) = (size.0 as i32, size.1 as i32);
        let all = s.bounds();
        frame(&mut s, look, c, tr("sched.title"));
        // Abschnitte
        for (key, y) in [
            ("sched.section.sleep", SLEEP_TOP - 26),
            ("sched.section.alarm", ALARM_TOP - 26),
        ] {
            draw_text(
                &mut s,
                look,
                &style(look, true),
                tr(key),
                Rect::new(12, y, w - 24, FIELD_H),
            );
            s.fill_rect(
                Rect::new(12, y + FIELD_H, w - 24, 1),
                Pargb::from_argb(c.line),
                &all,
            );
        }
        for row in ROWS {
            let enabled = self.model.enabled(row);
            let mut st = style(look, false);
            if !enabled {
                st.color = c.dim;
            }
            draw_text(
                &mut s,
                look,
                &st,
                self.model.label(row),
                Rect::new(LABEL_X, row_y(row), CTRL_X - LABEL_X - 8, FIELD_H),
            );
            match row {
                Row::Days => {
                    for d in 1..=7u8 {
                        let r = Self::day_rect(d, size);
                        let on = self.model.alarm.days.contains(&d);
                        field_box(&mut s, r, if on { c.select } else { c.field }, c.border);
                        let mut t = style(look, on);
                        t.halign = HAlign::Center;
                        if on {
                            t.color = c.select_fg;
                        }
                        draw_text(&mut s, look, &t, day_label(d), r);
                    }
                }
                Row::SourceValue if self.model.alarm.source == AlarmSource::File => {
                    let r = ctrl(row, size);
                    foot_button(
                        &mut s,
                        look,
                        c,
                        r,
                        &self.model.value(row, 0),
                        false,
                        self.ui.state(r, true),
                    );
                }
                _ => {
                    for (part, r) in self.fields(row, size) {
                        choice(
                            &mut s,
                            look,
                            c,
                            &self.ui,
                            r,
                            &self.model.value(row, part),
                            enabled,
                        );
                    }
                }
            }
        }
        foot_line(&mut s, c, size);
        if !self.status.is_empty() {
            let mut st = style(look, false);
            st.color = c.dim;
            draw_text(
                &mut s,
                look,
                &st,
                &self.status,
                Rect::new(12, h - FOOT_H, w - 2 * FOOT_BTN.0 - 44, FOOT_H),
            );
        }
        for (t, r) in Self::foot_buttons(size) {
            let label = if t == Target::Ok {
                tr("sched.ok")
            } else {
                tr("sched.cancel")
            };
            foot_button(
                &mut s,
                look,
                c,
                r,
                label,
                t == Target::Ok,
                self.ui.state(r, true).focused(t == Target::Ok),
            );
        }
        Some(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pane() -> SchedPane {
        SchedPane::open(
            MenuLook::fallback(Default::default()),
            SchedModel {
                sleep: SleepSettings::default(),
                sleep_on: false,
                alarm: AlarmSettings::default(),
                playlists: vec!["Default".into(), "Rock".into()],
            },
        )
    }

    fn click(p: &mut SchedPane, t: Target) -> Action {
        let (x, y) = p.target_center(t, SCHED_SIZE).unwrap();
        assert_eq!(p.hit(x, y, SCHED_SIZE), Some(t), "{t:?}");
        p.pointer(PointerEvent::Pressed(x, y, PointerButton::Left), SCHED_SIZE)
    }

    #[test]
    fn steps_and_limits() {
        assert_eq!(step_list(&MINUTES, 30, -1), 20);
        assert_eq!(step_list(&MINUTES, 1, -1), 1);
        assert_eq!(step_list(&MINUTES, 7, 1), 10, "nächster Wert, dann weiter");
        assert_eq!(step_hour(23, 1), 0);
        assert_eq!(step_hour(0, -1), 23);
        assert_eq!(step_minute(55, 1), 0);
        assert_eq!(step_minute(0, -1), 55);
        assert_eq!(step_minute(7, 1), 10);
        assert_eq!(step_minute(7, -1), 5);
    }

    #[test]
    fn rows_change_values() {
        let mut p = pane();
        // Schlaftimer an, „um Uhrzeit“, 23 → 00, 00 → 05
        assert_eq!(click(&mut p, Target::Next(Row::SleepOn, 0)), Action::Redraw);
        assert!(p.model.sleep_on);
        click(&mut p, Target::Next(Row::When, 0));
        assert_eq!(p.model.sleep.when, SleepWhen::At);
        click(&mut p, Target::Next(Row::Amount, 0));
        click(&mut p, Target::Next(Row::Amount, 1));
        assert_eq!((p.model.sleep.hour, p.model.sleep.minute), (0, 5));
        // „am Ende der Playlist“: Minuten und Ausklingen nicht bedienbar
        click(&mut p, Target::Next(Row::When, 0));
        click(&mut p, Target::Next(Row::When, 0));
        assert_eq!(p.model.sleep.when, SleepWhen::PlaylistEnd);
        let fade = p.model.sleep.fade_s;
        click(&mut p, Target::Next(Row::Fade, 0));
        assert_eq!(p.model.sleep.fade_s, fade);
        click(&mut p, Target::Prev(Row::Action, 0));
        assert_eq!(p.model.sleep.action, SleepAction::PowerOff);
        // Wecker: an, Sa/So ab, Playlist „Rock“, Datei-Knopf
        click(&mut p, Target::Next(Row::AlarmOn, 0));
        click(&mut p, Target::Day(6));
        click(&mut p, Target::Day(7));
        assert_eq!(p.model.alarm.days, [1, 2, 3, 4, 5]);
        click(&mut p, Target::Prev(Row::SourceValue, 0));
        assert_eq!(p.model.alarm.playlist, "Rock");
        click(&mut p, Target::Next(Row::Ramp, 0));
        assert_eq!(p.model.alarm.ramp_s, 60);
        click(&mut p, Target::Next(Row::Source, 0));
        assert_eq!(p.model.alarm.source, AlarmSource::File);
        assert_eq!(click(&mut p, Target::ChooseFile), Action::ChooseFile);
        assert_eq!(click(&mut p, Target::Ok), Action::Apply);
        assert_eq!(click(&mut p, Target::Cancel), Action::Close);
        let m = KeyModifiers::default();
        assert_eq!(p.key(Some(Key::Enter), None, m), Action::Apply);
        assert_eq!(p.key(Some(Key::Escape), None, m), Action::Close);
        assert!(p.set_status("x".into()));
        assert!(!p.set_status("x".into()));
        assert!(p.render(SCHED_SIZE).is_some());
    }
}
