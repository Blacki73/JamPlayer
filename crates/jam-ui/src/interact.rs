//! D0c (BUG-073): Zustände der Bedienelemente eigener Oberflächen – normal, unter der Maus
//! (Hover), gedrückt, deaktiviert, Tastaturfokus.
//!
//! Ein Fenster hält einen [`Interact`] und reicht ihm jedes Mausereignis
//! ([`Interact::pointer`]); beim Zeichnen fragt jedes Bedienelement mit seinem Rechteck nach
//! seinem Zustand ([`Interact::state`]). Das Ergebnis hängt nur an Rechteck und Mauslage, nicht
//! an Kennungen der Elemente – so bleibt es bei einer späteren Skalierung (D1–D4) gültig,
//! solange Zeichnen und Treffertest dieselben (skalierten) Rechtecke benutzen. [`Interact::pointer`]
//! meldet, ob sich der Zustand eines zuletzt gezeichneten Elements geändert hat; nur dann muss
//! neu gezeichnet werden.
//!
//! Farben ([`Palette::state_fill`] usw.): unter der Maus etwas heller bzw. dunkler als die
//! Grundfarbe (weg von der Hintergrundhelligkeit), gedrückt zum Akzent hin gemischt mit
//! Akzentrahmen, deaktiviert zur Hintergrundfarbe hin, Fokus als Akzentring
//! ([`FOCUS_RING`] Pixel) [Festlegung JamPlayer, Rückfrage 515].

use std::cell::RefCell;

use jam_render::window::{PointerButton, PointerEvent};
use jam_render::{Pargb, Rect, Surface};

use crate::{luminance, mix, outline, Palette};

/// Breite des Fokusrings in Pixeln (bei 100 %; mit der Skalierung mitwachsen lassen).
pub const FOCUS_RING: i32 = 2;
/// Anteil der Aufhellung bzw. Abdunklung unter der Maus.
pub const HOVER_MIX: f32 = 0.10;
/// Anteil des Akzents beim Drücken.
pub const PRESSED_MIX: f32 = 0.30;
/// Anteil des Hintergrunds bei deaktivierten Elementen.
pub const DISABLED_MIX: f32 = 0.5;

/// Zustand eines Bedienelements.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CtrlState {
    /// Maus über dem Element (nur wenn verfügbar)
    pub hover: bool,
    /// linke Taste über dem Element gedrückt und Maus noch darüber
    pub pressed: bool,
    /// nicht verfügbar
    pub disabled: bool,
    /// hat den Tastaturfokus
    pub focus: bool,
}

impl CtrlState {
    /// Ruhezustand, verfügbar bzw. nicht.
    pub fn plain(enabled: bool) -> CtrlState {
        CtrlState {
            disabled: !enabled,
            ..CtrlState::default()
        }
    }

    /// Mit Tastaturfokus.
    pub fn focused(mut self, focus: bool) -> CtrlState {
        self.focus = focus && !self.disabled;
        self
    }
}

/// Mauszustand eines Fensters und die zuletzt gezeichneten Bedienelemente.
#[derive(Debug, Default, Clone)]
pub struct Interact {
    mouse: Option<(i32, i32)>,
    press: Option<(i32, i32)>,
    hot: RefCell<Vec<(Rect, bool)>>,
}

impl Interact {
    /// Vor dem Zeichnen: Liste der Bedienelemente leeren.
    pub fn begin(&self) {
        self.hot.borrow_mut().clear();
    }

    /// Zustand des Elements im Rechteck `r` (merkt es für [`Interact::pointer`]).
    pub fn state(&self, r: Rect, enabled: bool) -> CtrlState {
        self.hot.borrow_mut().push((r, enabled));
        self.peek(r, enabled)
    }

    /// Wie [`Interact::state`], ohne das Element zu merken.
    pub fn peek(&self, r: Rect, enabled: bool) -> CtrlState {
        let inside = |p: Option<(i32, i32)>| p.is_some_and(|(x, y)| r.contains(x, y));
        let hover = enabled && inside(self.mouse);
        CtrlState {
            hover,
            pressed: hover && inside(self.press),
            disabled: !enabled,
            focus: false,
        }
    }

    /// Mausereignis übernehmen; `true`, wenn sich der Zustand eines zuletzt gezeichneten
    /// Elements geändert hat (dann neu zeichnen).
    pub fn pointer(&mut self, ev: &PointerEvent) -> bool {
        let before = self.signature();
        match *ev {
            PointerEvent::Moved(x, y) | PointerEvent::Wheel(x, y, _) => self.mouse = Some((x, y)),
            PointerEvent::Pressed(x, y, PointerButton::Left) => {
                self.mouse = Some((x, y));
                self.press = Some((x, y));
            }
            PointerEvent::Pressed(x, y, _) | PointerEvent::DoubleClicked(x, y) => {
                self.mouse = Some((x, y));
            }
            PointerEvent::Released(x, y, _) => {
                self.mouse = Some((x, y));
                self.press = None;
            }
            PointerEvent::Left | PointerEvent::Cancel => {
                self.mouse = None;
                self.press = None;
            }
        }
        self.signature() != before
    }

    /// Mauslage vergessen (etwa nach dem Schließen einer Aufklappliste).
    pub fn reset(&mut self) {
        self.mouse = None;
        self.press = None;
    }

    fn signature(&self) -> Vec<CtrlState> {
        self.hot
            .borrow()
            .iter()
            .map(|&(r, on)| self.peek(r, on))
            .collect()
    }
}

impl Palette {
    /// Akzentfarbe (gedrückt, Fokus): die Auswahlfarbe.
    pub fn accent(&self) -> u32 {
        self.select
    }

    /// Fläche eines Elements mit der Grundfarbe `base` im Zustand `st`.
    pub fn state_fill(&self, base: u32, st: CtrlState) -> u32 {
        if st.disabled {
            return mix(base, self.bg, DISABLED_MIX);
        }
        if st.pressed {
            return mix(base, self.accent(), PRESSED_MIX);
        }
        if st.hover {
            // weg von der Hintergrundhelligkeit: auf hellem Grund dunkler, auf dunklem heller
            let away = if luminance(self.bg) > 0.4 {
                0xFF00_0000
            } else {
                0xFFFF_FFFF
            };
            return mix(base, away, HOVER_MIX);
        }
        base
    }

    /// Rahmen eines Elements im Zustand `st`.
    pub fn state_border(&self, st: CtrlState) -> u32 {
        if !st.disabled && (st.pressed || st.focus) {
            self.accent()
        } else if st.hover {
            mix(self.border, self.fg, 0.35)
        } else {
            self.border
        }
    }

    /// Schrift auf einem Element im Zustand `st`.
    pub fn state_text(&self, st: CtrlState) -> u32 {
        if st.disabled {
            self.dim
        } else {
            self.fg
        }
    }
}

/// Fläche mit Rahmen im Zustand `st`; mit Fokus zusätzlich ein Akzentring innen.
pub fn state_box(s: &mut Surface, c: &Palette, r: Rect, base: u32, st: CtrlState) {
    let all = s.bounds();
    s.fill_rect(r, Pargb::from_argb(c.state_fill(base, st)), &all);
    outline(s, r, c.state_border(st));
    if st.focus || st.pressed {
        for k in 1..FOCUS_RING {
            outline(
                s,
                Rect::new(r.x + k, r.y + k, r.w - 2 * k, r.h - 2 * k),
                c.accent(),
            );
        }
    }
}

/// Knopf `r` mit Grundfarbe `base`: Zustand aus `ui`; liefert ihn (für die Schrift).
pub fn ui_button(
    s: &mut Surface,
    c: &Palette,
    ui: &Interact,
    r: Rect,
    base: u32,
    enabled: bool,
) -> CtrlState {
    let st = ui.state(r, enabled);
    state_box(s, c, r, base, st);
    st
}

/// Eingabefeld `r`: Hover aus `ui`, Tastaturfokus als Akzentring (gedrückt zählt nicht).
pub fn input_box(
    s: &mut Surface,
    c: &Palette,
    ui: &Interact,
    r: Rect,
    enabled: bool,
    focused: bool,
) {
    let st = CtrlState {
        pressed: false,
        ..ui.state(r, enabled)
    }
    .focused(focused);
    state_box(s, c, r, c.field, st);
}

#[cfg(test)]
mod tests {
    use super::*;
    use jam_skin_engine::menu::MenuLook;
    use std::sync::Arc;

    fn pal() -> Palette {
        crate::default_palette(&MenuLook::fallback(Arc::new(Default::default())))
    }

    /// Hover, gedrückt, Loslassen, Verlassen; Neuzeichnen nur bei Änderung.
    #[test]
    fn states_follow_pointer() {
        let mut ui = Interact::default();
        let r = Rect::new(10, 10, 20, 10);
        let off = Rect::new(50, 10, 20, 10);
        ui.begin();
        assert_eq!(ui.state(r, true), CtrlState::default());
        ui.state(off, false);
        assert!(!ui.pointer(&PointerEvent::Moved(0, 0)), "nichts betroffen");
        assert!(ui.pointer(&PointerEvent::Moved(15, 15)));
        assert!(ui.peek(r, true).hover);
        assert!(
            !ui.pointer(&PointerEvent::Moved(16, 15)),
            "gleiches Element"
        );
        assert!(ui.pointer(&PointerEvent::Pressed(16, 15, PointerButton::Left)));
        let st = ui.peek(r, true);
        assert!(st.hover && st.pressed);
        // aus dem Element gezogen: weder Hover noch gedrückt; zurück: wieder gedrückt
        assert!(ui.pointer(&PointerEvent::Moved(40, 15)));
        assert_eq!(ui.peek(r, true), CtrlState::default());
        assert!(ui.pointer(&PointerEvent::Moved(15, 15)));
        assert!(ui.peek(r, true).pressed);
        assert!(ui.pointer(&PointerEvent::Released(15, 15, PointerButton::Left)));
        assert!(!ui.peek(r, true).pressed);
        // deaktiviert: kein Hover
        assert!(!ui.pointer(&PointerEvent::Moved(55, 15)) || !ui.peek(off, false).hover);
        assert!(!ui.peek(off, false).hover && ui.peek(off, false).disabled);
        assert!(ui.pointer(&PointerEvent::Moved(15, 15)));
        assert!(ui.pointer(&PointerEvent::Left));
        assert_eq!(ui.peek(r, true), CtrlState::default());
    }

    /// Farben: jeder Zustand unterscheidbar, Fokus und Drücken mit Akzentrahmen, Schrift
    /// deaktiviert gedämpft; Fokusring im Bild.
    #[test]
    fn state_colors_and_ring() {
        let c = pal();
        let base = c.field;
        let normal = CtrlState::default();
        let hover = CtrlState {
            hover: true,
            ..normal
        };
        let pressed = CtrlState {
            hover: true,
            pressed: true,
            ..normal
        };
        let disabled = CtrlState::plain(false);
        let focus = normal.focused(true);
        let fills = [
            c.state_fill(base, normal),
            c.state_fill(base, hover),
            c.state_fill(base, pressed),
            c.state_fill(base, disabled),
        ];
        for i in 0..fills.len() {
            for j in i + 1..fills.len() {
                assert_ne!(fills[i], fills[j], "{i}/{j}");
            }
        }
        assert_eq!(c.state_border(pressed), c.accent());
        assert_eq!(c.state_border(focus), c.accent());
        assert_ne!(c.state_border(hover), c.border);
        assert_eq!(c.state_text(disabled), c.dim);
        assert!(
            !CtrlState::plain(false).focused(true).focus,
            "deaktiviert ohne Fokus"
        );
        let mut s = Surface::new(30, 20).unwrap();
        state_box(&mut s, &c, Rect::new(0, 0, 30, 20), base, focus);
        let px = |x, y| s.pixel(x, y).unwrap();
        let a = c.accent();
        let argb =
            |p: [u8; 4]| 0xFF00_0000 | (p[2] as u32) << 16 | (p[1] as u32) << 8 | p[0] as u32;
        assert_eq!(argb(px(0, 10)), a, "Rahmen");
        assert_eq!(argb(px(1, 10)), a, "Ring innen");
        assert_eq!(argb(px(15, 10)), base, "Fläche");
    }
}
