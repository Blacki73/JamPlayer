//! Kurzinfos (Tooltips) an Knöpfen der Skin-Fenster (F6c, Wunsch des Projektinhabers).
//!
//! - Text: `Hint` des Elements aus dem Skin, sonst die übersetzte Bezeichnung der Aktion aus
//!   der eigenen Tabelle ([`crate::actnames`]), sonst deren eigener Name.
//! - Erscheint nach [`TIP_DELAY`] Verweilen über demselben Element, rechts unterhalb der Maus
//!   ([`TIP_OFFSET`]); verschwindet beim Verlassen, bei Druck, Mausrad und nach
//!   [`TIP_TIMEOUT`]. Nach einem Druck erst wieder, wenn die Maus das Element verlassen hat.
//! - Aussehen: Schrift und Farben des Skin-Menüs (Feldfarbe, Rahmen), 1 px Rahmen, Abstand
//!   [`TIP_PAD`]. Verzögerung und Aussehen stehen nicht in der Spec [UNBESTÄTIGT,
//!   Rückfrage 425].
//! - Einstellung „Kurzinfos an Knöpfen anzeigen“ (Seite „Oberfläche“, Vorgabe an).
//! - Fenster: Hauptfenster, abgelöste Playlist, Musikbibliothek.

use std::time::{Duration, Instant};

use jam_render::window::{Anchor, AnchorSide, ExtraSpec, PointerEvent};
use jam_render::{Pargb, Rect, Surface};
use jam_skin_engine::text::{HAlign, VAlign};
use jam_skin_engine::{Form, HitTarget, Tooltip};

use super::{mlwin, winlayout, FormWindow};
use crate::actnames::{action_label, own_action_name};

/// Schlüssel des Fensters der Kurzinfo.
pub const TIP_KEY: u64 = 18;
/// Verweilen bis zur Anzeige.
pub const TIP_DELAY: Duration = Duration::from_millis(600);
/// Längste Anzeigedauer.
pub const TIP_TIMEOUT: Duration = Duration::from_secs(8);
/// Abstand rechts unterhalb der Maus.
pub const TIP_OFFSET: (i32, i32) = (12, 20);
/// Innenabstand.
pub const TIP_PAD: (i32, i32) = (6, 3);
/// Größte Breite.
const TIP_MAX_W: i32 = 420;

/// Text der Kurzinfo: `Hint`, sonst Bezeichnung bzw. eigener Name der Aktion.
pub fn tip_text(t: &Tooltip) -> Option<String> {
    if let Some(h) = &t.hint {
        return Some(h.clone());
    }
    let a = t.action.as_deref()?;
    Some(action_label(a).map_or_else(|| own_action_name(a), str::to_owned))
}

/// Verweilen bzw. gezeigte Kurzinfo.
#[derive(Debug, Clone)]
struct Tip {
    window: Option<u64>,
    target: HitTarget,
    text: String,
    /// Maus (Bildschirm) und im Fenster
    mouse: (i32, i32),
    local: (i32, i32),
    since: Instant,
}

/// Zustand der Kurzinfos.
#[derive(Debug, Default)]
pub struct TipState {
    pending: Option<Tip>,
    shown: Option<(Tip, Instant)>,
    /// nach Druck: kein Verweilen über diesem Element
    blocked: Option<(Option<u64>, HitTarget)>,
    generation: u64,
}

impl FormWindow {
    /// Formular des Fensters `window` (Hauptfenster, abgelöste Playlist, Bibliothek).
    fn tip_form(&self, window: Option<u64>) -> Option<&Form> {
        match window {
            None => Some(&self.form),
            Some(winlayout::PL_KEY) => {
                let name = &self.pl.as_ref()?.name;
                self.form.undocked_form(name)
            }
            Some(mlwin::ML_KEY) => self.forms.library.as_ref().map(|p| &p.form),
            _ => None,
        }
    }

    /// Ursprung des Fensters `window` (Bildschirm).
    fn tip_origin(&self, window: Option<u64>) -> (i32, i32) {
        match window {
            None => self.main_pos.unwrap_or(self.forms.origin),
            Some(winlayout::PL_KEY) => self.pl.as_ref().and_then(|p| p.pos).unwrap_or_default(),
            Some(mlwin::ML_KEY) => self
                .forms
                .library
                .as_ref()
                .and_then(|p| p.pos)
                .unwrap_or_default(),
            _ => (0, 0),
        }
    }

    /// Mausereignis im Fenster `window`; `true`, wenn sich die Anzeige änderte.
    pub(super) fn tip_pointer(&mut self, window: Option<u64>, event: PointerEvent) -> bool {
        if !self.settings.show_tooltips {
            return self.tip_hide();
        }
        match event {
            PointerEvent::Moved(x, y) => {
                let Some(form) = self.tip_form(window) else {
                    return false;
                };
                let tip = form.tooltip_at(x, y);
                let text = tip.as_ref().and_then(tip_text);
                let o = self.tip_origin(window);
                let st = &mut self.tips;
                if st.blocked.as_ref().is_some_and(|(w, t)| {
                    *w != window || tip.as_ref().map(|x| &x.target) != Some(t)
                }) {
                    st.blocked = None;
                }
                let (Some(tip), Some(text)) = (tip, text) else {
                    st.pending = None;
                    return self.tip_hide();
                };
                if st
                    .blocked
                    .as_ref()
                    .is_some_and(|(w, t)| *w == window && *t == tip.target)
                {
                    return false;
                }
                let same = |t: &Tip| t.window == window && t.target == tip.target;
                if st.shown.as_ref().is_some_and(|(t, _)| same(t)) {
                    return false;
                }
                let changed = st.shown.take().is_some();
                if changed {
                    st.generation += 1;
                }
                let mouse = (o.0 + x, o.1 + y);
                match st.pending.as_mut().filter(|t| same(t)) {
                    Some(p) => {
                        p.mouse = mouse;
                        p.local = (x, y);
                    }
                    None => {
                        st.pending = Some(Tip {
                            window,
                            target: tip.target,
                            text,
                            mouse,
                            local: (x, y),
                            since: Instant::now(),
                        })
                    }
                }
                changed
            }
            PointerEvent::Pressed(x, y, _) | PointerEvent::DoubleClicked(x, y) => {
                let target = self
                    .tip_form(window)
                    .and_then(|f| f.tooltip_at(x, y))
                    .map(|t| t.target);
                self.tips.blocked = target.map(|t| (window, t));
                self.tips.pending = None;
                self.tip_hide()
            }
            PointerEvent::Wheel(..) | PointerEvent::Left | PointerEvent::Cancel => {
                self.tips.pending = None;
                self.tip_hide()
            }
            PointerEvent::Released(..) => false,
        }
    }

    /// Kurzinfo schließen; `true`, wenn eine offen war.
    pub(super) fn tip_hide(&mut self) -> bool {
        let was = self.tips.shown.take().is_some();
        if was {
            self.tips.generation += 1;
        }
        was
    }

    /// Wartet die Kurzinfo auf den Takt?
    pub(super) fn tip_waiting(&self) -> bool {
        self.tips.pending.is_some() || self.tips.shown.is_some()
    }

    /// Takt zum Zeitpunkt `now`: zeigen nach [`TIP_DELAY`], schließen nach [`TIP_TIMEOUT`].
    pub(super) fn tip_tick_at(&mut self, now: Instant) -> bool {
        let st = &mut self.tips;
        if st
            .shown
            .as_ref()
            .is_some_and(|(_, t)| now.duration_since(*t) >= TIP_TIMEOUT)
        {
            st.shown = None;
            st.generation += 1;
            return true;
        }
        if st
            .pending
            .as_ref()
            .is_some_and(|p| now.duration_since(p.since) >= TIP_DELAY)
            && self.menu.is_none()
        {
            let p = self.tips.pending.take().expect("geprüft");
            self.tips.shown = Some((p, now));
            self.tips.generation += 1;
            return true;
        }
        false
    }

    /// Gezeigter Text (Tests).
    #[cfg(test)]
    pub(super) fn tip_shown(&self) -> Option<&str> {
        self.tips.shown.as_ref().map(|(t, _)| t.text.as_str())
    }

    fn tip_size(&self, text: &str) -> (u32, u32) {
        let look = self.form.menu_look();
        let st = jam_ui::style(&look, false);
        let w = jam_ui::measure(&look, &st, text).min(TIP_MAX_W) + 2 * TIP_PAD.0 + 2;
        let h = look.row_height().max(16) + 2 * TIP_PAD.1;
        (w.max(16) as u32, h as u32)
    }

    /// Fenster der Kurzinfo.
    pub(super) fn tip_specs(&self) -> Vec<ExtraSpec> {
        let Some((t, _)) = &self.tips.shown else {
            return Vec::new();
        };
        let size = self.tip_size(&t.text);
        let pos = super::formwins::qfi_position(t.mouse, size, self.forms.screen);
        let (ox, oy) = TIP_OFFSET;
        vec![ExtraSpec {
            key: TIP_KEY,
            title: "Kurzinfo – JAM|Player".to_owned(),
            size,
            pos: Some(pos),
            generation: self.tips.generation,
            min_size: size,
            max_size: (Some(size.0), Some(size.1)),
            on_top: true,
            passive: true,
            anchor: Some(Anchor {
                parent: t.window,
                rect: (t.local.0 - ox, t.local.1 - oy, 2 * ox as u32, 2 * oy as u32),
                side: AnchorSide::BelowRight,
            }),
            ..ExtraSpec::default()
        }]
    }

    /// Bild der Kurzinfo.
    pub(super) fn tip_render(&self, size: (u32, u32)) -> Option<Surface> {
        let (t, _) = self.tips.shown.as_ref()?;
        let look = self.form.menu_look();
        let (c, look) = jam_ui::palette(&look);
        let mut s = Surface::for_ui(size.0, size.1)?;
        let all = s.bounds();
        s.fill_rect(all, Pargb::from_argb(c.field), &all);
        jam_ui::outline(&mut s, all, c.border);
        let mut st = jam_ui::style(&look, false);
        st.halign = HAlign::Left;
        st.valign = VAlign::Center;
        st.color = c.fg;
        let r = Rect::new(
            TIP_PAD.0 + 1,
            1,
            size.0 as i32 - 2 * TIP_PAD.0 - 2,
            size.1 as i32 - 2,
        );
        jam_ui::draw_text(&mut s, &look, &st, &t.text, r);
        Some(s)
    }
}

#[cfg(test)]
mod tests {
    use jam_render::window::{PointerButton, WindowContent};
    use jam_session::settings::Settings;

    use super::super::{load_skin, MAIN_FORM};
    use super::*;
    use crate::testskin;

    #[test]
    fn text_from_hint_label_or_own_name() {
        let t = |hint: Option<&str>, action: Option<&str>| Tooltip {
            hint: hint.map(str::to_owned),
            action: action.map(str::to_owned),
            target: HitTarget {
                forms: Vec::new(),
                node: 0,
            },
        };
        assert_eq!(
            tip_text(&t(Some("Eigen"), Some("acPlayerPlay"))).unwrap(),
            "Eigen"
        );
        assert_eq!(
            tip_text(&t(None, Some("acPlayerPlay"))).unwrap(),
            crate::i18n::tr("act.player.play")
        );
        assert_eq!(tip_text(&t(None, Some("acNeu"))).unwrap(), "cmd.Neu");
        assert!(tip_text(&t(None, None)).is_none());
    }

    /// Verweilen über einem Knopf zeigt die Kurzinfo; Druck schließt und sperrt sie bis zum
    /// Verlassen; ausgeschaltet keine.
    #[test]
    fn hover_shows_and_press_hides() {
        let (skin, _) = load_skin(&testskin::acs5_forms()).unwrap();
        let mut win = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        win.render((120, 250));
        let mut at = None;
        'find: for y in 0..250 {
            for x in 0..120 {
                if let Some(t) = win.form.tooltip_at(x, y) {
                    if t.action.is_some() {
                        at = Some((x, y, tip_text(&t).unwrap()));
                        break 'find;
                    }
                }
            }
        }
        let (x, y, text) = at.expect("Testskin hat einen Knopf mit Aktion");
        let t0 = Instant::now();
        win.pointer(PointerEvent::Moved(x, y));
        assert!(win.tip_waiting());
        assert!(!win.tip_tick_at(t0));
        assert!(win.tip_tick_at(t0 + TIP_DELAY + Duration::from_millis(5)));
        assert_eq!(win.tip_shown(), Some(text.as_str()));
        assert_eq!(win.tip_specs().len(), 1);
        assert!(win.tip_render(win.tip_specs()[0].size).is_some());
        // Druck: weg und gesperrt, solange die Maus auf dem Knopf bleibt
        win.pointer(PointerEvent::Pressed(x, y, PointerButton::Left));
        win.pointer(PointerEvent::Released(x, y, PointerButton::Left));
        assert!(win.tip_shown().is_none());
        win.pointer(PointerEvent::Moved(x, y));
        assert!(!win.tip_waiting(), "gesperrt");
        // Zeitüberschreitung
        win.pointer(PointerEvent::Left);
        win.tips.blocked = None;
        win.pointer(PointerEvent::Moved(x, y));
        let t1 = Instant::now();
        win.tip_tick_at(t1 + TIP_DELAY);
        assert!(win.tip_shown().is_some());
        assert!(win.tip_tick_at(t1 + TIP_DELAY + TIP_TIMEOUT));
        assert!(win.tip_shown().is_none());
        // ausgeschaltet
        let s = Settings {
            show_tooltips: false,
            ..Settings::default()
        };
        win.set_settings(s, None);
        win.pointer(PointerEvent::Left);
        win.pointer(PointerEvent::Moved(x, y));
        assert!(!win.tip_waiting());
    }
}
