//! S8 (BUG-066): eigenes Equalizer-Fenster für Skins ohne Formular `EqualizerFrame` (etwa
//! Deep Dark, Messa; JamPlayer-Festlegung, Rückfrage 506).
//!
//! Gezeichnet wie die übrigen eigenen Dialoge (Farben und Schrift der Skin-Gruppe `menu` mit
//! Kontrastregel, `jam_ui`). Inhalt: Ein/Aus, Voreinstellung (‹ Name ›), „Zurücksetzen“,
//! Schieber für die Vorverstärkung und die 20 Bänder (±15 dB, wie die Schieber des
//! Skin-Fensters, [`super::eqwin::eq_slider`]), darunter die Frequenzen; „Schließen“ in der
//! Fußleiste. Das Fenster nutzt denselben Schlüssel wie das Equalizer-Fenster des Skins
//! ([`super::eqwin::EQ_KEY`]) und dieselben Schalter (Hauptmenü, `EqualizerFrame.Visible`,
//! gemerkter Zustand).

use jam_dsp::{window_presets, BANDS, BAND_FREQS};
use jam_render::window::{ExtraSpec, PointerButton, PointerEvent, PopupEnv, Reaction};
use jam_render::{Pargb, Rect, Surface};
use jam_skin_engine::text::HAlign;
use jam_ui::{choice, draw_text, field_box, foot_button, foot_line, frame, style};

use super::eqwin::{apply_preset, change_dsp, eq_slider, reset_eq, EQ_KEY};
use super::FormWindow;
use crate::i18n::tr;

/// Größe des Fensters.
pub const OWN_EQ_SIZE: (u32, u32) = (690, 356);

// Maße (Pixel)
const ROW_Y: i32 = 52;
const ROW_H: i32 = 24;
const TRACK_TOP: i32 = 104;
const LABEL_H: i32 = 16;
const COL_W: i32 = 28;
const PREAMP_X: i32 = 30;
const BANDS_X: i32 = 104;
/// Breite der Beschriftung der Vorverstärkung (S6: „Vorverst.“ nicht abgeschnitten).
const PREAMP_LABEL_W: i32 = 88;
const KNOB: (i32, i32) = (18, 8);
const FOOT_BTN: (i32, i32) = (110, 24);

/// Getroffene Stelle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Head,
    Enabled,
    PresetPrev,
    PresetNext,
    Reset,
    Close,
    /// Schieber: 0 = Vorverstärkung, 1…20 = Band 0…19
    Slider(usize),
}

/// Zustand des eigenen Equalizer-Fensters.
#[derive(Debug, Default, Clone)]
pub struct OwnEq {
    pub open: bool,
    pub pos: Option<(i32, i32)>,
    pub generation: u64,
    /// gezogener Schieber
    drag: Option<usize>,
    /// zuletzt gewählte Voreinstellung (Index in [`window_presets`])
    preset: usize,
    /// D0c: Hover/gedrückt der Bedienelemente
    ui: jam_ui::Interact,
}

fn track_bottom(size: (u32, u32)) -> i32 {
    size.1 as i32 - jam_ui::FOOT_H - 8 - 2 * LABEL_H - 6
}

/// Fläche der Beschriftung unter Schieber `k` (S6): Bänder abwechselnd in zwei Zeilen, je zwei
/// Spalten breit, damit lange Frequenzen („11.2k“, „16k“) nicht ineinanderlaufen; die
/// Vorverstärkung hat eine eigene, breite Fläche.
fn label_rect(k: usize, size: (u32, u32)) -> Rect {
    let y = track_bottom(size) + 8;
    let cx = column_x(k) + COL_W / 2;
    if k == 0 {
        return Rect::new(cx - PREAMP_LABEL_W / 2, y, PREAMP_LABEL_W, LABEL_H);
    }
    let row = ((k - 1) % 2) as i32;
    Rect::new(cx - COL_W, y + row * LABEL_H, 2 * COL_W, LABEL_H)
}

/// Spalte (links) des Schiebers `k`.
fn column_x(k: usize) -> i32 {
    if k == 0 {
        PREAMP_X
    } else {
        BANDS_X + (k as i32 - 1) * COL_W
    }
}

fn enabled_rect() -> Rect {
    Rect::new(12, ROW_Y, 120, ROW_H)
}

fn preset_rect() -> Rect {
    Rect::new(144, ROW_Y, 220, ROW_H)
}

fn reset_rect() -> Rect {
    Rect::new(376, ROW_Y, 130, ROW_H)
}

fn close_rect(size: (u32, u32)) -> Rect {
    let (w, h) = (size.0 as i32, size.1 as i32);
    Rect::new(
        w - 12 - FOOT_BTN.0,
        h - jam_ui::FOOT_H + (jam_ui::FOOT_H - FOOT_BTN.1) / 2,
        FOOT_BTN.0,
        FOOT_BTN.1,
    )
}

/// Reglerposition (0…1) zur Höhe `y` im Schieber.
fn slider_p(y: i32, size: (u32, u32)) -> f64 {
    let (top, bottom) = (TRACK_TOP, track_bottom(size));
    1.0 - f64::from((y - top).clamp(0, bottom - top)) / f64::from(bottom - top)
}

/// Getroffene Stelle bei (`x`, `y`).
pub fn hit(x: i32, y: i32, size: (u32, u32)) -> Option<Target> {
    let inside = |r: Rect| r.contains(x, y);
    if y < jam_ui::HEAD_H {
        return Some(Target::Head);
    }
    if inside(enabled_rect()) {
        return Some(Target::Enabled);
    }
    let p = preset_rect();
    if inside(Rect::new(p.x, p.y, jam_ui::ARROW_W, p.h)) {
        return Some(Target::PresetPrev);
    }
    if inside(Rect::new(
        p.right() - jam_ui::ARROW_W,
        p.y,
        jam_ui::ARROW_W,
        p.h,
    )) {
        return Some(Target::PresetNext);
    }
    if inside(reset_rect()) {
        return Some(Target::Reset);
    }
    if inside(close_rect(size)) {
        return Some(Target::Close);
    }
    if y >= TRACK_TOP - KNOB.1 && y <= track_bottom(size) + KNOB.1 {
        return (0..=BANDS)
            .find(|&k| x >= column_x(k) && x < column_x(k) + COL_W)
            .map(Target::Slider);
    }
    None
}

/// Frequenz kurz („31“, „1k“, „22k“).
fn freq_label(f: f32) -> String {
    if f >= 1000.0 {
        let k = f / 1000.0;
        if (k - k.round()).abs() < 0.05 {
            format!("{}k", k.round())
        } else {
            format!("{k:.1}k")
        }
    } else {
        format!("{f}")
    }
}

/// Beschriftung unter Schieber `k`.
fn slider_label(k: usize) -> String {
    if k == 0 {
        tr("eq.preamp").to_owned()
    } else {
        freq_label(BAND_FREQS[k - 1])
    }
}

/// Name des Schiebers `k` für `eq_slider`.
fn slider_pin(k: usize) -> String {
    if k == 0 {
        "Preamp".into()
    } else {
        format!("Band{}", k - 1)
    }
}

impl FormWindow {
    /// Eigenes Equalizer-Fenster statt des Skin-Fensters?
    pub(super) fn own_eq_used(&self) -> bool {
        self.eq.is_none()
    }

    pub(super) fn own_eq_specs(&self, env: &PopupEnv) -> Vec<ExtraSpec> {
        if !self.own_eq_used() || !self.own_eq.open {
            return Vec::new();
        }
        let o = &self.own_eq;
        let origin = self.main_pos.unwrap_or(env.origin);
        let pos = o.pos.unwrap_or((origin.0, origin.1 + self.size.1 as i32));
        vec![ExtraSpec {
            key: EQ_KEY,
            title: format!("{} – {}", tr("title.equalizer"), self.title),
            size: OWN_EQ_SIZE,
            pos: Some(pos),
            generation: o.generation,
            min_size: OWN_EQ_SIZE,
            max_size: (Some(OWN_EQ_SIZE.0), Some(OWN_EQ_SIZE.1)),
            ..ExtraSpec::default()
        }]
    }

    /// Bild des eigenen Equalizer-Fensters.
    pub(super) fn own_eq_render(&mut self, size: (u32, u32)) -> Option<Surface> {
        let (c, look) = jam_ui::palette(&self.form.menu_look());
        let eq = self
            .live
            .as_ref()
            .map(|l| l.session.player().dsp().eq)
            .unwrap_or_default();
        let mut s = Surface::for_ui(size.0, size.1)?;
        let all = s.bounds();
        let ui = &self.own_eq.ui;
        ui.begin();
        frame(&mut s, &look, &c, tr("title.equalizer"));
        // Ein/Aus (markiert, wenn ein), Voreinstellung, Zurücksetzen
        let er = enabled_rect();
        let (fill, fg) = if eq.enabled {
            (c.select, c.select_fg)
        } else {
            (c.field, c.fg)
        };
        jam_ui::ui_button(&mut s, &c, ui, er, fill, true);
        let mut st = style(&look, eq.enabled);
        st.halign = HAlign::Center;
        st.color = fg;
        draw_text(&mut s, &look, &st, tr("menu.eq.enabled"), er);
        // BUG-093: Name der Voreinstellung, deren Werte gelten; von Hand verändert „benutzerdefiniert“
        let name = super::eqwin::preset_of(&eq).unwrap_or(tr("eq.preset.custom"));
        choice(&mut s, &look, &c, ui, preset_rect(), name, true);
        let rr = reset_rect();
        foot_button(
            &mut s,
            &look,
            &c,
            rr,
            tr("menu.eq.reset"),
            false,
            ui.state(rr, true),
        );
        // Schieber
        let (top, bottom) = (TRACK_TOP, track_bottom(size));
        let zero = top + (bottom - top) / 2;
        let mut small = style(&look, false);
        small.halign = HAlign::Center;
        small.color = c.dim;
        for k in 0..=BANDS {
            let db = if k == 0 {
                eq.preamp_db
            } else {
                eq.gains_db[k - 1]
            };
            let x = column_x(k);
            let cx = x + COL_W / 2;
            field_box(
                &mut s,
                Rect::new(cx - 2, top, 4, bottom - top),
                c.field,
                c.border,
            );
            s.fill_rect(
                Rect::new(cx - 6, zero, 12, 1),
                Pargb::from_argb(c.line),
                &all,
            );
            let p = f64::from((db + 15.0) / 30.0).clamp(0.0, 1.0);
            let ky = bottom - (p * f64::from(bottom - top)).round() as i32;
            let knob = Rect::new(cx - KNOB.0 / 2, ky - KNOB.1 / 2, KNOB.0, KNOB.1);
            // Schieber: Hover über der Spalte, gedrückt beim Ziehen
            let col = Rect::new(x, top - KNOB.1, COL_W, bottom - top + 2 * KNOB.1);
            let mut st = ui.state(col, true);
            st.pressed |= self.own_eq.drag == Some(k);
            jam_ui::state_box(
                &mut s,
                &c,
                knob,
                if eq.enabled { c.select } else { c.head },
                st,
            );
            draw_text(&mut s, &look, &small, &slider_label(k), label_rect(k, size));
            // Wert über dem Schieber
            draw_text(
                &mut s,
                &look,
                &small,
                &format!("{db:+.0}"),
                Rect::new(x, top - 20, COL_W, LABEL_H),
            );
        }
        foot_line(&mut s, &c, size);
        let cr = close_rect(size);
        foot_button(
            &mut s,
            &look,
            &c,
            cr,
            tr("set.close"),
            true,
            ui.state(cr, true),
        );
        Some(s)
    }

    /// Mausereignis im eigenen Equalizer-Fenster.
    pub(super) fn own_eq_pointer(&mut self, event: PointerEvent) -> Reaction {
        let size = OWN_EQ_SIZE;
        let mut r = Reaction::default();
        let set = |w: &mut FormWindow, k: usize, y: i32| -> bool {
            let p = slider_p(y, size);
            w.live
                .as_ref()
                .is_some_and(|l| change_dsp(&l.session, |d| eq_slider(d, &slider_pin(k), p)))
        };
        // D0c: Hover und Drücken der Bedienelemente
        if self.own_eq.ui.pointer(&event) {
            self.own_eq.generation += 1;
            r.redraw = true;
        }
        let changed = match event {
            PointerEvent::Pressed(x, y, PointerButton::Left) => match hit(x, y, size) {
                Some(Target::Head) => {
                    r.start_drag = true;
                    false
                }
                Some(Target::Slider(k)) => {
                    self.own_eq.drag = Some(k);
                    set(self, k, y)
                }
                Some(Target::Enabled) => self.run_eq_command("eq.enabled"),
                Some(Target::Reset) => self.live.as_ref().is_some_and(|l| {
                    change_dsp(&l.session, |d| {
                        reset_eq(d);
                        true
                    })
                }),
                Some(t @ (Target::PresetPrev | Target::PresetNext)) => {
                    let n = window_presets().len();
                    let o = &mut self.own_eq;
                    o.preset = if t == Target::PresetNext {
                        (o.preset + 1) % n
                    } else {
                        (o.preset + n - 1) % n
                    };
                    let k = o.preset;
                    self.live
                        .as_ref()
                        .is_some_and(|l| change_dsp(&l.session, |d| apply_preset(d, k)))
                }
                Some(Target::Close) => {
                    r.redraw = self.set_equalizer_open(false);
                    return r;
                }
                None => false,
            },
            // Doppelklick auf einen Schieber: 0 dB
            PointerEvent::DoubleClicked(x, y) => match hit(x, y, size) {
                Some(Target::Slider(k)) => self
                    .live
                    .as_ref()
                    .is_some_and(|l| change_dsp(&l.session, |d| eq_slider(d, &slider_pin(k), 0.5))),
                _ => false,
            },
            PointerEvent::Moved(_, y) => match self.own_eq.drag {
                Some(k) => set(self, k, y),
                None => false,
            },
            PointerEvent::Released(..) | PointerEvent::Left | PointerEvent::Cancel => {
                self.own_eq.drag = None;
                false
            }
            _ => false,
        };
        if changed {
            self.own_eq.generation += 1;
            self.update();
            r.redraw = true;
        }
        r
    }

    /// Lage des eigenen Equalizer-Fensters merken.
    pub(super) fn own_eq_moved(&mut self, pos: (i32, i32)) {
        self.own_eq.pos = Some(pos);
    }

    /// Eigenes Fenster öffnen/schließen; `true` bei Änderung.
    pub(super) fn own_eq_set_open(&mut self, open: bool) -> bool {
        if self.own_eq.open == open {
            return false;
        }
        self.own_eq.open = open;
        self.own_eq.drag = None;
        self.own_eq.generation += 1;
        self.update();
        true
    }
}

/// Punkt im Schieber `k` bei Reglerposition `p` (für Tests).
#[cfg(test)]
pub fn slider_point(k: usize, p: f64) -> (i32, i32) {
    let (top, bottom) = (TRACK_TOP, track_bottom(OWN_EQ_SIZE));
    let y = bottom - (p * f64::from(bottom - top)).round() as i32;
    (column_x(k) + COL_W / 2, y)
}

/// Mitte eines Knopfs (für Tests).
#[cfg(test)]
pub fn target_point(t: Target) -> (i32, i32) {
    let r = match t {
        Target::Enabled => enabled_rect(),
        Target::PresetPrev => Rect::new(preset_rect().x, ROW_Y, jam_ui::ARROW_W, ROW_H),
        Target::PresetNext => Rect::new(
            preset_rect().right() - jam_ui::ARROW_W,
            ROW_Y,
            jam_ui::ARROW_W,
            ROW_H,
        ),
        Target::Reset => reset_rect(),
        Target::Close => close_rect(OWN_EQ_SIZE),
        Target::Head => Rect::new(0, 0, 100, jam_ui::HEAD_H),
        Target::Slider(k) => return slider_point(k, 0.5),
    };
    (r.x + r.w / 2, r.y + r.h / 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Trefferflächen: Kopf, Knöpfe, Schieber 0 (Vorverstärkung) bis 20 (letztes Band).
    #[test]
    fn hit_areas() {
        let s = OWN_EQ_SIZE;
        assert_eq!(hit(300, 10, s), Some(Target::Head));
        assert_eq!(hit(20, ROW_Y + 5, s), Some(Target::Enabled));
        assert_eq!(hit(150, ROW_Y + 5, s), Some(Target::PresetPrev));
        assert_eq!(hit(360, ROW_Y + 5, s), Some(Target::PresetNext));
        assert_eq!(hit(400, ROW_Y + 5, s), Some(Target::Reset));
        let c = close_rect(s);
        assert_eq!(hit(c.x + 5, c.y + 5, s), Some(Target::Close));
        let y = TRACK_TOP + 20;
        assert_eq!(hit(PREAMP_X + 5, y, s), Some(Target::Slider(0)));
        assert_eq!(hit(BANDS_X + 3, y, s), Some(Target::Slider(1)));
        assert_eq!(hit(column_x(BANDS) + 3, y, s), Some(Target::Slider(BANDS)));
        assert!(column_x(BANDS) + COL_W <= s.0 as i32 - 8, "passt");
        assert!((slider_p(TRACK_TOP, s) - 1.0).abs() < 1e-9);
        assert!(slider_p(track_bottom(s), s).abs() < 1e-9);
        assert_eq!(freq_label(31.0), "31");
        assert_eq!(freq_label(1400.0), "1.4k");
        assert_eq!(freq_label(22000.0), "22k");
    }

    /// S6: Beschriftungen überlappen nicht und passen in ihre Fläche (beide Sprachen); alles
    /// innerhalb des Fensters, über der Fußleiste.
    #[test]
    fn labels_do_not_overlap() {
        let s = OWN_EQ_SIZE;
        let look = jam_skin_engine::menu::MenuLook::fallback(Default::default());
        let (_, look) = jam_ui::palette(&look);
        let st = style(&look, false);
        for lang in [crate::i18n::Lang::De, crate::i18n::Lang::En] {
            crate::i18n::set_lang(lang);
            let rects: Vec<Rect> = (0..=BANDS).map(|k| label_rect(k, s)).collect();
            for (k, r) in rects.iter().enumerate() {
                assert!(r.x >= 0 && r.right() <= s.0 as i32, "{k}: {r:?}");
                assert!(r.bottom() <= s.1 as i32 - jam_ui::FOOT_H, "{k}: {r:?}");
                let w = jam_ui::measure(&look, &st, &slider_label(k));
                assert!(w <= r.w, "{k} {:?}: {w} > {}", slider_label(k), r.w);
                for (j, o) in rects.iter().enumerate().skip(k + 1) {
                    assert!(r.intersect(o).w <= 0 || r.intersect(o).h <= 0, "{k}/{j}");
                }
            }
        }
        crate::i18n::set_lang(crate::i18n::Lang::De);
    }
}
