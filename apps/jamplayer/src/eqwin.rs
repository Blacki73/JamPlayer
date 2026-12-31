//! Equalizer-Fenster des Skins (U5): Formular `EqualizerFrame` als eigenes Fenster, Schieber
//! nach `skin-data-providers.md` v0.18 §12, Voreinstellungen und Ein/Aus.
//!
//! - Öffnen/Schließen: Knopf mit `EqualizerFrame.Visible` an `Action`
//!   (`skin-legacy-aimp2-katalog.md`, z. B. `AnalogEQ_DSP`), `acMainDSPManager`/`…EQ`
//!   [Festlegung U5, Rückfrage 175], Hauptmenü „Equalizer“.
//! - Lage: eigenes randloses Fenster direkt unter dem Hauptfenster, sofern das Hauptformular
//!   `EqualizerFrame` nicht selbst in einen Dock-Bereich einbettet (Rückfrage 175).
//! - Schieber: `prvEqualizer.Band<n>` (n = 0…19, ±15 dB, p = (v + 15)/30, auf 0,1 dB
//!   gerundet), `Preamp` ebenso, `prvBalance` (−100 … +100, p = (b + 100)/200, ganze Schritte);
//!   `acEqualizerSwitch`/`prvEqualizer.Enabled` schalten ein/aus. Ein Band- oder
//!   Vorverstärkungsregler schaltet den Equalizer ein (Rückfrage 176).

use jam_dsp::{window_presets, DspSettings};
use jam_render::window::{ExtraSpec, PointerEvent, PopupEnv, Reaction};
use jam_render::Surface;
use jam_session::Session;
use jam_skin_engine::menu::{Mark, MenuItem};
use jam_skin_engine::{ActionHandler, Form, FormLoader, PopupMenu};
use std::sync::Arc;

use super::{form_pointer, FormWindow};

/// Name des Formulars.
pub const EQ_FORM: &str = "EqualizerFrame";

/// Schlüssel des Fensters für [`jam_render::window::WindowContent::extra_windows`].
pub const EQ_KEY: u64 = 1;

/// Equalizer-Formular und sein Fensterzustand.
pub struct EqPane {
    pub form: Form,
    pub open: bool,
    /// Bildzähler (erhöht bei jeder Änderung des Bildes).
    pub generation: u64,
    /// Letzte bekannte Lage (Bildschirm); beim Wiederöffnen dort.
    pub pos: Option<(i32, i32)>,
    /// Durchsichtiger Rand des letzten Bilds (Einrasten, U6).
    pub insets: jam_render::dock::Insets,
}

/// BUG-143 (`skin-kompatibilitaet.md` §5, K12, Antwort 580 gemessen): erste Lage nach
/// `Placement` des Formulars relativ zum Hauptfenster (`main` = Lage, `size` = Größe).
/// `value` 2 = rechts daneben: x = x(Haupt) + Breite − `margins` rechts, y = y(Haupt) +
/// `margins` oben. Andere Werte: `None` (Vorgabe des Players).
pub(super) fn placement_pos(form: &Form, main: (i32, i32), size: (u32, u32)) -> Option<(i32, i32)> {
    let value = form
        .form_property("Placement")?
        .trim()
        .parse::<i32>()
        .ok()?;
    let m = form
        .form_property_attr("Placement", "margins")
        .and_then(|v| {
            let n: Vec<i32> = v
                .split(',')
                .map(|x| x.trim().parse::<i32>().unwrap_or(0))
                .collect();
            (n.len() == 4).then(|| [n[0], n[1], n[2], n[3]])
        })
        .unwrap_or([0; 4]);
    match value {
        2 => Some((main.0 + size.0 as i32 - m[2], main.1 + m[1])),
        _ => None,
    }
}

/// Lädt `EqualizerFrame`, falls der Skin es hat und das Hauptformular es nicht einbettet.
pub fn load_pane(
    loader: &mut FormLoader<'_>,
    main: &Form,
    handler: Arc<dyn ActionHandler>,
) -> Option<EqPane> {
    if main.embeds_form(EQ_FORM) {
        return None;
    }
    let mut form = loader.load(EQ_FORM).ok()?;
    form.set_action_handler(handler);
    Some(EqPane {
        form,
        open: false,
        generation: 0,
        pos: None,
        insets: jam_render::dock::Insets::default(),
    })
}

/// Bandwert in dB aus der Reglerposition p (0…1): v = 30p − 15, auf 0,1 dB gerundet.
pub fn slider_db(p: f64) -> f32 {
    let v = (p.clamp(0.0, 1.0) * 30.0 - 15.0).clamp(-15.0, 15.0);
    ((v * 10.0).round() / 10.0) as f32
}

/// Balance (−1 … +1) aus der Reglerposition p: b = 200p − 100 in ganzen Schritten, / 100.
pub fn slider_balance(p: f64) -> f32 {
    ((p.clamp(0.0, 1.0) * 200.0 - 100.0).round() / 100.0) as f32
}

/// Schieber `prvEqualizer.<pin>` auf p setzen (Band0…19, Preamp); `false` bei unbekanntem Pin.
pub fn eq_slider(d: &mut DspSettings, pin: &str, p: f64) -> bool {
    let pin = pin.trim().to_ascii_lowercase();
    let db = slider_db(p);
    if pin == "preamp" {
        d.eq.preamp_db = db;
    } else if let Some(n) = pin
        .strip_prefix("band")
        .and_then(|n| n.parse::<usize>().ok())
        .filter(|&n| n < d.eq.gains_db.len())
    {
        d.eq.gains_db[n] = db;
    } else {
        return false;
    }
    d.eq.enabled = true;
    true
}

/// Voreinstellung `k` aus [`window_presets`] übernehmen (schaltet ein).
pub fn apply_preset(d: &mut DspSettings, k: usize) -> bool {
    let Some(p) = window_presets().into_iter().nth(k) else {
        return false;
    };
    d.eq.gains_db = p.gains_db;
    d.eq.preamp_db = p.preamp_db;
    d.eq.enabled = true;
    true
}

/// BUG-093: Name der Voreinstellung aus [`window_presets`], deren Werte der Equalizer gerade
/// hat (nach der Wahl im Menü, auch nach dem Neustart); von Hand verändert `None`.
pub fn preset_of(eq: &jam_dsp::EqSettings) -> Option<&'static str> {
    window_presets()
        .into_iter()
        .find(|p| p.gains_db == eq.gains_db && p.preamp_db == eq.preamp_db)
        .map(|p| p.name)
}

/// Alle Bänder und die Vorverstärkung auf 0 dB.
pub fn reset_eq(d: &mut DspSettings) {
    d.eq.gains_db = [0.0; jam_dsp::BANDS];
    d.eq.preamp_db = 0.0;
}

/// Änderung der Klangeinstellungen an die Sitzung.
pub fn change_dsp(s: &Session, f: impl FnOnce(&mut DspSettings) -> bool) -> bool {
    let mut d = s.player().dsp();
    if !f(&mut d) {
        return false;
    }
    s.player().set_dsp(d);
    true
}

impl FormWindow {
    /// Hat der Skin ein Equalizer-Fenster?
    pub fn has_equalizer_window(&self) -> bool {
        // S8 (BUG-066): ohne Formular im Skin das eigene Fenster
        true
    }

    /// Hat der Skin ein eigenes Equalizer-Formular (`EqualizerFrame`)?
    #[cfg(test)]
    pub fn skin_has_equalizer(&self) -> bool {
        self.eq.is_some()
    }

    /// Ist das Equalizer-Fenster offen?
    pub fn equalizer_open(&self) -> bool {
        match self.eq.as_ref() {
            Some(e) => e.open,
            None => self.own_eq.open,
        }
    }

    /// Equalizer-Fenster öffnen/schließen; `true` bei Änderung.
    pub fn set_equalizer_open(&mut self, open: bool) -> bool {
        let Some(e) = self.eq.as_mut() else {
            return self.own_eq_set_open(open);
        };
        if e.open == open {
            return false;
        }
        e.open = open;
        e.generation += 1;
        self.update();
        true
    }

    /// Equalizer-Formular (für Tests).
    #[cfg(test)]
    pub fn eq_form(&self) -> Option<&Form> {
        self.eq.as_ref().map(|e| &e.form)
    }

    /// Fensterliste: das Equalizer-Fenster, wenn offen; zuerst unter dem Hauptfenster.
    pub(super) fn eq_specs(&self, env: &PopupEnv) -> Vec<ExtraSpec> {
        if self.own_eq_used() {
            return self.own_eq_specs(env);
        }
        let Some(e) = self.eq.as_ref().filter(|e| e.open) else {
            return Vec::new();
        };
        // gemerkte Lage hat Vorrang; sonst `Placement` (BUG-143), sonst unter dem Hauptfenster
        let pos = e.pos.unwrap_or_else(|| {
            placement_pos(&e.form, env.origin, self.window_size_now())
                .unwrap_or((env.origin.0, env.origin.1 + self.size.1 as i32))
        });
        let size = e.form.initial_size();
        vec![ExtraSpec {
            key: EQ_KEY,
            title: format!("{} – {}", crate::i18n::tr("title.equalizer"), self.title),
            size,
            pos: Some(pos),
            generation: e.generation,
            min_size: size,
            max_size: (Some(size.0), Some(size.1)),
            ..ExtraSpec::default()
        }]
    }

    /// Bild des Equalizer-Fensters.
    pub(super) fn eq_render(&mut self, size: (u32, u32)) -> Option<Surface> {
        if self.own_eq_used() {
            return self.own_eq_render(size);
        }
        let e = self.eq.as_mut()?;
        e.form.layout(size);
        let mut s = Surface::for_ui(size.0, size.1)?;
        e.form.render(&mut s);
        e.insets = jam_render::dock::visible_insets(&s);
        Some(s)
    }

    /// Mausereignis im Equalizer-Fenster.
    pub(super) fn eq_pointer(&mut self, event: PointerEvent) -> Reaction {
        if self.menu.is_some() {
            match event {
                PointerEvent::Pressed(..) | PointerEvent::DoubleClicked(..) => {
                    self.menu = None;
                    return Reaction::default();
                }
                PointerEvent::Left | PointerEvent::Released(..) => {}
                _ => return Reaction::default(),
            }
        }
        if self.own_eq_used() {
            return self.own_eq_pointer(event);
        }
        let Some(e) = self.eq.as_mut() else {
            return Reaction::default();
        };
        let resp = form_pointer(&mut e.form, event);
        if resp.redraw {
            e.generation += 1;
        }
        let mut r = Reaction {
            start_drag: resp.window_drag_started,
            move_by: resp.move_window,
            ..Reaction::default()
        };
        if resp.acted {
            self.run_commands(&mut r);
            r.redraw |= self.update();
        }
        if let Some(req) = resp.menu {
            self.menu_request = Some((req, Some(EQ_KEY)));
            r.start_drag = false;
        }
        for err in self
            .eq
            .as_mut()
            .map(|e| e.form.take_script_errors())
            .unwrap_or_default()
        {
            eprintln!("Skriptfehler: {err}");
        }
        r
    }

    /// Lage des Equalizer-Fensters merken.
    pub(super) fn eq_moved(&mut self, pos: (i32, i32)) {
        if self.own_eq_used() {
            self.own_eq_moved(pos);
        }
        if let Some(e) = self.eq.as_mut() {
            e.pos = Some(pos);
        }
    }

    /// Hat der Skin einen Knopf für das Equalizer-Menü (`pmEqualizer`, `pmEQPresets`)?
    pub fn skin_has_eq_menu(&self) -> bool {
        let has = |f: &Form| {
            f.has_popup_menu(PopupMenu::Equalizer) || f.has_popup_menu(PopupMenu::EqPresets)
        };
        has(&self.form) || self.eq.as_ref().is_some_and(|e| has(&e.form))
    }

    /// Menü „Equalizer“: Ein/Aus, Voreinstellungen, Zurücksetzen (U5).
    pub fn eq_menu(&self) -> Vec<MenuItem> {
        let live = self.live.is_some();
        let on = self.state.equalizer.as_ref().is_some_and(|e| e.enabled);
        let mut v = vec![
            MenuItem::new("eq.enabled", crate::i18n::tr("menu.eq.enabled"))
                .mark(Mark::Check, on)
                .enabled(live),
            MenuItem::separator(),
        ];
        for (k, p) in window_presets().iter().enumerate() {
            v.push(MenuItem::new(&format!("eq.preset:{k}"), p.name).enabled(live));
        }
        v.push(MenuItem::separator());
        v.push(MenuItem::new("eq.reset", crate::i18n::tr("menu.eq.reset")).enabled(live));
        v
    }

    /// Befehl aus dem Equalizer-Menü; `true` bei Änderung.
    pub fn run_eq_command(&mut self, id: &str) -> bool {
        if id == "eq.window" {
            let open = !self.equalizer_open();
            return self.set_equalizer_open(open);
        }
        let Some(live) = self.live.as_ref() else {
            return false;
        };
        let s = &live.session;
        let changed = match id {
            "eq.enabled" => change_dsp(s, |d| {
                d.eq.enabled = !d.eq.enabled;
                true
            }),
            "eq.reset" => change_dsp(s, |d| {
                reset_eq(d);
                true
            }),
            _ => match id.strip_prefix("eq.preset:").and_then(|k| k.parse().ok()) {
                Some(k) => change_dsp(s, |d| apply_preset(d, k)),
                None => false,
            },
        };
        if changed {
            self.update();
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::super::{load_skin, MAIN_FORM};
    use super::*;
    use crate::testskin;
    use jam_render::window::{PointerButton, WindowContent};

    const ENV: PopupEnv = PopupEnv {
        origin: (100, 100),
        screen: (0, 0, 1000, 800),
        positions: false,
        pointer: None,
    };

    /// BUG-143 (`skin-kompatibilitaet.md` §5, K12): ACS3-Skin mit `EqualizerFrame` ohne
    /// `InitialVisible` und `Placement` value 2 (margins 14,11,14,0): beim ersten Start offen,
    /// rechts neben dem Hauptfenster – Oberkante + 11, x + Breite − 14 (Antwort 580). Mit
    /// `InitialVisible` = False zu; eine gespeicherte Lage hat Vorrang. `Placement` übersteht
    /// die Umwandlung ACS3 → ACS5 unverändert.
    #[test]
    fn acs3_equalizer_placement_at_first_start() {
        use jam_session::state::{WindowGeom, WindowLayout};
        let open = |iv: Option<&str>, layout: &WindowLayout| {
            let (skin, _) = load_skin(&testskin::acs3_eq_placement(iv)).unwrap();
            let mut w = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
            w.set_skin(std::path::Path::new("/nirgends/EqNebenan.acs3"), None);
            w.restore_layout(layout);
            w
        };
        let w = open(None, &WindowLayout::default());
        // BUG-145: 168 + 307 (Mindestgröße des eingebetteten Formulars), nicht 168 + 333
        assert_eq!(
            testskin::EQP_MAIN.1,
            testskin::EQP_TOP_H + testskin::EQP_PL_MIN_H
        );
        assert_eq!(w.size, testskin::EQP_MAIN, "wie NewSkin 353×475");
        assert_eq!(w.form.docked_shown("PlaylistFrame"), Some(true));
        assert!(w.has_equalizer_window());
        assert!(
            w.equalizer_open(),
            "ohne InitialVisible beim ersten Start offen"
        );
        let f = w.eq_form().unwrap();
        assert_eq!(f.form_property("Placement"), Some("2"));
        assert_eq!(
            f.form_property_attr("Placement", "margins"),
            Some("14,11,14,0")
        );
        let spec = w.eq_specs(&ENV).pop().expect("Fenster");
        assert_eq!(spec.size, testskin::EQP_EQ);
        let [_, t, r, _] = testskin::EQP_MARGINS;
        let want = (
            ENV.origin.0 + testskin::EQP_MAIN.0 as i32 - r,
            ENV.origin.1 + t,
        );
        assert_eq!(want, (100 + 339, 100 + 11), "gemessen: + 339, + 11");
        assert_eq!(spec.pos, Some(want), "rechts neben dem Hauptfenster");
        // `InitialVisible` = False: zu
        let w = open(Some("False"), &WindowLayout::default());
        assert!(!w.equalizer_open());
        // gespeicherte Lage hat Vorrang (kein erster Start: Fensterzustand bleibt)
        let saved = WindowLayout {
            main: Some(WindowGeom {
                x: 100,
                y: 100,
                w: 353,
                h: 475,
            }),
            equalizer: Some(WindowGeom {
                x: 7,
                y: 9,
                w: 282,
                h: 144,
            }),
            ..WindowLayout::default()
        };
        let mut w = open(None, &saved);
        assert!(!w.equalizer_open(), "gespeicherter Zustand: zu");
        w.set_equalizer_open(true);
        assert_eq!(w.eq_specs(&ENV).pop().unwrap().pos, Some((7, 9)));
    }

    fn eq_window(dsp: Option<DspSettings>) -> FormWindow {
        use jam_audio::Player;
        use jam_core::AudioSpec;
        let (player, pipe) = Player::offline(AudioSpec::new(8000, 2));
        std::mem::forget(pipe);
        if let Some(d) = dsp {
            player.set_dsp(d);
        }
        let session = Session::new(player, 1);
        let (skin, _) = load_skin(&testskin::acs5_equalizer()).unwrap();
        let mut win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        win.attach(session);
        win
    }

    fn click(win: &mut FormWindow, eq: bool, (x, y, w, h): (i32, i32, i32, i32), dy: i32) {
        let (cx, cy) = (x + w / 2, y + dy.clamp(0, h - 1));
        // Layout entsteht beim Zeichnen
        if eq {
            win.render_extra(EQ_KEY, testskin::EQ_SIZE);
        } else {
            win.frame(testskin::SIZE);
        }
        for ev in [
            PointerEvent::Moved(cx, cy),
            PointerEvent::Pressed(cx, cy, PointerButton::Left),
            PointerEvent::Released(cx, cy, PointerButton::Left),
        ] {
            if eq {
                win.extra_pointer(EQ_KEY, ev);
            } else {
                win.pointer(ev);
            }
        }
    }

    fn dsp(win: &mut FormWindow) -> DspSettings {
        win.session().unwrap().player().dsp()
    }

    fn slider_pos(win: &FormWindow, name: &str) -> f64 {
        let f = win.eq_form().unwrap();
        let i = f
            .nodes()
            .iter()
            .position(|n| n.name.as_deref() == Some(name))
            .unwrap();
        f.slider_position(i)
    }

    fn curve(win: &mut FormWindow) -> Vec<u32> {
        let s = win.render_extra(EQ_KEY, testskin::EQ_SIZE).unwrap();
        let f = s.to_frame();
        let (x0, y0, w, h) = testskin::EQ_CURVE;
        let mut v = Vec::new();
        for y in y0..y0 + h {
            for x in x0..x0 + w {
                v.push(f[(y as u32 * testskin::EQ_SIZE.0 + x as u32) as usize]);
            }
        }
        v
    }

    /// U5: Knopf öffnet das Fenster unter dem Hauptfenster; Schieber wirken auf den Equalizer
    /// der Sitzung und die Kurve; Ein/Aus, Voreinstellungen, Schließen.
    #[test]
    fn equalizer_window_controls_session() {
        let mut win = eq_window(None);
        assert!(win.has_equalizer_window());
        assert!(!win.equalizer_open());
        assert!(win.extra_windows(&ENV).is_empty());
        click(&mut win, false, testskin::EQ_BUTTON, 7);
        assert!(win.equalizer_open(), "Knopf öffnet");
        let specs = win.extra_windows(&ENV);
        assert_eq!(specs.len(), 1);
        assert_eq!(specs[0].pos, Some((100, 100 + testskin::SIZE.1 as i32)));
        assert_eq!(specs[0].size, testskin::EQ_SIZE);
        assert!(win.state().equalizer_window);
        let idle = curve(&mut win);
        let red = u32::from_le_bytes(testskin::EQ_CURVE_COLOR);
        assert!(idle.contains(&red), "Kurve in Ruhe sichtbar");
        // Band 1 oben anklicken: +15 dB (begrenzt), Equalizer an
        let g0 = specs[0].generation;
        click(&mut win, true, testskin::EQ_BAND1, 0);
        let d = dsp(&mut win);
        assert!(d.eq.gains_db[1] > 10.0, "{:?}", d.eq.gains_db);
        assert!(d.eq.enabled);
        assert_eq!(d.eq.gains_db[2], 0.0);
        assert!(win.extra_windows(&ENV)[0].generation > g0, "neu zeichnen");
        assert_ne!(curve(&mut win), idle, "Kurve ändert sich");
        let p = slider_pos(&win, "B1");
        assert!((p - (f64::from(d.eq.gains_db[1]) + 15.0) / 30.0).abs() < 1e-6);
        // Balance links
        click(&mut win, true, (testskin::EQ_BALANCE.0, 50, 4, 8), 4);
        assert!(dsp(&mut win).balance < -0.5, "{}", dsp(&mut win).balance);
        // Ein/Aus
        click(&mut win, true, testskin::EQ_SWITCH, 7);
        assert!(!dsp(&mut win).eq.enabled);
        assert!(!win.state().equalizer.as_ref().unwrap().enabled);
        // Voreinstellungsmenü am Knopf des Skins (relativ zum Equalizer-Fenster)
        win.extra_moved(EQ_KEY, (100, 158));
        click(&mut win, true, testskin::EQ_PRESETS, 7);
        // mit Fensterlagen (X11); unter Wayland hängt das Menü relativ am Fenster (V6)
        let menu = win.popups(&PopupEnv {
            positions: true,
            ..ENV
        });
        assert_eq!(menu.len(), 1);
        assert!(
            menu[0].pos.0 >= 190 && menu[0].pos.1 >= 158 + 34,
            "{:?}",
            menu[0].pos
        );
        assert!(win.skin_has_eq_menu());
        let m = win.main_menu();
        assert!(
            m.iter().all(|i| i.id != "eq"),
            "kein Untermenü im Hauptmenü"
        );
        let w = m.iter().find(|i| i.id == "eq.window").unwrap();
        assert_eq!(w.mark, Mark::Check);
        win.popups_dismissed();
        assert!(win.run_menu_command("eq.preset:1").redraw);
        let d = dsp(&mut win);
        assert_eq!(d.eq.gains_db, window_presets()[1].gains_db);
        assert!(d.eq.enabled);
        assert!(win.run_menu_command("eq.reset").redraw);
        assert_eq!(dsp(&mut win).eq.gains_db, [0.0; jam_dsp::BANDS]);
        // Fensterverwaltung schließt; Hauptmenü öffnet wieder
        win.extra_closed(EQ_KEY);
        assert!(!win.equalizer_open());
        assert!(win.extra_windows(&ENV).is_empty());
        win.run_menu_command("eq.window");
        assert!(win.equalizer_open());
        assert_eq!(
            win.extra_windows(&ENV)[0].pos,
            Some((100, 158)),
            "alte Lage"
        );
    }

    /// BUG-093: `prvEqualizer.Preset` zeigt den Namen der gewählten Voreinstellung; erst ein
    /// Regler von Hand macht daraus „User defined preset“.
    #[test]
    fn preset_name_until_slider_moved() {
        let mut win = eq_window(None);
        click(&mut win, false, testskin::EQ_BUTTON, 7);
        let preset = |w: &FormWindow| w.state().equalizer.clone().unwrap().preset;
        assert_eq!(preset(&win).as_deref(), Some("Flat"), "Anfang: alles 0 dB");
        assert!(win.run_menu_command("eq.preset:1").redraw);
        assert_eq!(preset(&win).as_deref(), Some(window_presets()[1].name));
        assert!(win.run_menu_command("eq.preset:4").redraw);
        assert_eq!(preset(&win).as_deref(), Some(window_presets()[4].name));
        click(&mut win, true, testskin::EQ_BAND1, 0);
        assert_eq!(preset(&win), None, "von Hand verändert");
        assert!(win.run_menu_command("eq.reset").redraw);
        assert_eq!(preset(&win).as_deref(), Some("Flat"));
    }

    /// U5: Neustart mit gespeicherten Werten: Schieber und Kurve zeigen sie.
    #[test]
    fn restored_values_show_in_window() {
        let mut d = DspSettings::default();
        d.eq.gains_db[1] = 6.0;
        d.eq.preamp_db = -3.0;
        d.eq.enabled = true;
        d.balance = -0.5;
        let mut win = eq_window(Some(d));
        assert!(win.set_equalizer_open(true));
        assert!((slider_pos(&win, "B1") - 0.7).abs() < 1e-9);
        assert!((slider_pos(&win, "Pre") - 0.4).abs() < 1e-9);
        assert!((slider_pos(&win, "Bal") - 0.25).abs() < 1e-9);
        assert!(win.state().equalizer.as_ref().unwrap().enabled);
        // ohne EqualizerFrame: S8 (BUG-066) eigenes Fenster, Menüeintrag verfügbar
        let (skin, _) = load_skin(&testskin::acs5()).unwrap();
        let mut plain = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        assert!(!plain.skin_has_equalizer());
        assert!(plain.has_equalizer_window());
        assert!(plain.set_equalizer_open(true));
        let m = plain.main_menu();
        assert!(m.iter().find(|i| i.id == "eq.window").unwrap().enabled);
        assert!(m.iter().any(|i| i.id == "eq"), "Einstellungen im Hauptmenü");
    }

    #[test]
    fn slider_values_round() {
        assert_eq!(slider_db(0.5), 0.0);
        assert_eq!(slider_db(0.7), 6.0);
        assert_eq!(slider_db(0.0), -15.0);
        assert_eq!(slider_db(1.0), 15.0);
        assert_eq!(slider_db(0.5 + 0.123 / 30.0), 0.1);
        assert_eq!(slider_db(2.0), 15.0);
        assert_eq!(slider_balance(0.25), -0.5);
        assert_eq!(slider_balance(0.5), 0.0);
        assert_eq!(slider_balance(0.503), 0.01);
        let mut d = DspSettings::default();
        assert!(!d.eq.enabled);
        assert!(eq_slider(&mut d, "Band3", 0.7));
        assert_eq!(d.eq.gains_db[3], 6.0);
        assert!(d.eq.enabled);
        assert!(eq_slider(&mut d, "preamp", 0.3));
        assert_eq!(d.eq.preamp_db, -6.0);
        assert!(!eq_slider(&mut d, "Band20", 0.7));
        assert!(!eq_slider(&mut d, "Curve", 0.7));
        assert!(apply_preset(&mut d, 5));
        assert_eq!(d.eq.gains_db[0], 7.0);
        reset_eq(&mut d);
        assert_eq!(d.eq.gains_db, [0.0; jam_dsp::BANDS]);
        assert_eq!(d.eq.preamp_db, 0.0);
    }
}
