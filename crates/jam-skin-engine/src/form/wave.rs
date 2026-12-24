//! Wellenform und eingebaute Visualisierung (Testversion 0.4, V4).
//!
//! **`WaveformDisplay`** (`skin-visual.md` v0.3 §9, Zeichenregel Vorschlag, Rückfrage 210):
//! Echtzeit-Wellenform der Ausgabe. Je Bildspalte x ein Bereich der letzten [`FFT_SIZE`]
//! Frames (über die Breite verteilt); senkrechte Linie von min bis max um die Mittellinie
//! c = (H − 1)/2 mit Ausschlag a = H/2 − 1: oben ⌈c − max · a⌉, unten ⌊c − min · a⌋; weniger
//! als eine Zeile: eine Zeile, zur Mitte hin gerundet. Stille und Pause: Mittellinie (Zeile
//! ⌈c⌉); gestoppt: leer; vor dem ersten Bild nur `Skin`. Farbe
//! `ColorContent`, sonst die Einfärbung von `Skin`, sonst Weiß; `ColorBackground` (Alpha > 0)
//! als Fläche über `Skin`.
//!
//! **`VisualDisplay`** (JamPlayer-Festlegung, Rückfrage 211): Klick schaltet um zwischen
//! „aus“ (nur `Skin`), Spektrum und Oszilloskop; die Wahl gilt für alle Anzeigen und wird vom
//! Player in der Sitzung gespeichert. Eingeschaltet: schwarze Fläche über dem Element, darauf
//! das Spektrum als Fläche (Bänder wie `SpectrumDisplay` §4, Zeitverhalten §5) mit Farbverlauf
//! von [`VIS_LOW`] unten nach [`VIS_HIGH`] oben bzw. die Wellenform wie oben in [`VIS_HIGH`].
//! Takt und Stopp-Regeln wie U4 (25 Bilder/s, gestoppt leer).

use jam_render::{Pargb, Rect, Surface};

use super::visual::VisualInput;
use super::Form;
use crate::props;
use crate::visual::{Analyzer, Columns, Source, FFT_SIZE};

/// Farbe unten im Spektrum der eingebauten Visualisierung.
pub const VIS_LOW: u32 = 0xFF1A4F9C;
/// Farbe oben im Spektrum bzw. der Wellenform der eingebauten Visualisierung.
pub const VIS_HIGH: u32 = 0xFF8FE3FF;
/// Hintergrund der eingebauten Visualisierung.
pub const VIS_BACKGROUND: u32 = 0xFF000000;

/// Darstellung der eingebauten Visualisierung (`VisualDisplay`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VisualMode {
    /// aus: nur `Skin`
    #[default]
    Off,
    /// Spektrum als Fläche
    Spectrum,
    /// Oszilloskop
    Scope,
}

impl VisualMode {
    /// Nächste Darstellung beim Klick: aus → Spektrum → Oszilloskop → aus.
    pub fn next(self) -> Self {
        match self {
            VisualMode::Off => VisualMode::Spectrum,
            VisualMode::Spectrum => VisualMode::Scope,
            VisualMode::Scope => VisualMode::Off,
        }
    }

    /// Vorige Darstellung (H5c, `acVisualPrev`): aus → Oszilloskop → Spektrum → aus.
    pub fn prev(self) -> Self {
        self.next().next()
    }

    /// Name in der Sitzungsdatei.
    pub fn name(self) -> &'static str {
        match self {
            VisualMode::Off => "off",
            VisualMode::Spectrum => "spectrum",
            VisualMode::Scope => "scope",
        }
    }

    /// Aus dem Namen der Sitzungsdatei; Unbekanntes = aus.
    pub fn from_name(s: &str) -> Self {
        match s {
            "spectrum" => VisualMode::Spectrum,
            "scope" => VisualMode::Scope,
            _ => VisualMode::Off,
        }
    }
}

/// Senkrechte Linie je Bildspalte (oben, unten; einschließlich).
pub type WaveShape = Vec<(i32, i32)>;

/// Zustand einer Anzeige.
#[derive(Debug, Clone, Default)]
struct WaveView {
    node: usize,
    /// Wellenform; `None` = leer (gestoppt).
    shape: Option<WaveShape>,
    /// Säulen des Spektrums (`VisualDisplay`).
    columns: Columns,
}

/// Zustand der Wellenform- und Visualisierungsanzeigen eines Formulars.
#[derive(Debug, Clone, Default)]
pub(super) struct WaveState {
    views: Vec<WaveView>,
    analyzer: Option<Box<Analyzer>>,
    mode: VisualMode,
}

/// Mittellinie einer Anzeige der Höhe `h`.
fn mid_row(h: i32) -> i32 {
    ((h - 1) as f32 / 2.0).ceil() as i32
}

/// Nur die Mittellinie (Stille, Pause).
pub fn flat_wave(w: i32, h: i32) -> WaveShape {
    let m = mid_row(h);
    vec![(m, m); w.max(0) as usize]
}

/// Wellenform (siehe Modulbeschreibung) für eine Fläche `w`×`h` aus den letzten
/// [`FFT_SIZE`] Frames.
pub fn wave_shape(frames: &[[f32; 2]], source: Source, w: i32, h: i32) -> WaveShape {
    let take = frames.len().min(FFT_SIZE);
    if take == 0 || w <= 0 || h <= 0 {
        return flat_wave(w, h);
    }
    let src = &frames[frames.len() - take..];
    let c = (h - 1) as f32 / 2.0;
    let amp = (h as f32 / 2.0 - 1.0).max(0.0);
    let w = w as usize;
    (0..w)
        .map(|x| {
            let a = x * take / w;
            let b = ((x + 1) * take / w).max(a + 1).min(take);
            let (mut lo, mut hi) = (f32::MAX, f32::MIN);
            for f in &src[a..b] {
                let v = source.sample(*f).clamp(-1.0, 1.0);
                lo = lo.min(v);
                hi = hi.max(v);
            }
            let top = (c - hi * amp).ceil() as i32;
            let bottom = (c - lo * amp).floor() as i32;
            if top > bottom {
                // weniger als eine Zeile: zur Mittellinie hin runden
                let y = c - hi * amp;
                let row = if y > c { y.floor() } else { y.ceil() } as i32;
                let row = row.clamp(0, h - 1);
                return (row, row);
            }
            (top.clamp(0, h - 1), bottom.clamp(0, h - 1))
        })
        .collect()
}

/// Mischung zweier ARGB-Farben (`t` = Anteil von `b`), deckend.
fn mix(a: u32, b: u32, t: f32) -> u32 {
    let ch = |s: u32| {
        let (x, y) = (((a >> s) & 255) as f32, ((b >> s) & 255) as f32);
        ((x + (y - x) * t).round().clamp(0.0, 255.0) as u32) << s
    };
    0xFF00_0000 | ch(16) | ch(8) | ch(0)
}

impl Form {
    /// Ist `i` eine `WaveformDisplay`?
    pub fn is_waveform(&self, i: usize) -> bool {
        self.is_class(i, "WaveformDisplay")
    }

    /// Ist `i` eine `VisualDisplay`?
    pub fn is_visual_display(&self, i: usize) -> bool {
        self.is_class(i, "VisualDisplay")
    }

    fn wave_nodes(&self) -> Vec<usize> {
        (0..self.nodes.len())
            .filter(|&i| {
                self.is_waveform(i)
                    || (self.is_visual_display(i) && self.wave.mode != VisualMode::Off)
            })
            .collect()
    }

    /// Darstellung der eingebauten Visualisierung.
    pub fn visual_mode(&self) -> VisualMode {
        self.wave.mode
    }

    /// Setzt die Darstellung (auch in eingebetteten Formularen); `true` bei Änderung.
    pub fn set_visual_mode(&mut self, mode: VisualMode) -> bool {
        let mut changed = self.wave.mode != mode;
        for d in self.docked.iter_mut().chain(self.undocked.iter_mut()) {
            changed |= d.form.set_visual_mode(mode);
        }
        if self.wave.mode != mode {
            self.wave.mode = mode;
            self.wave.views.clear();
        }
        changed
    }

    /// Gibt es eine `VisualDisplay` (auch eingebettet)?
    pub fn has_visual_display(&self) -> bool {
        (0..self.nodes.len()).any(|i| self.is_visual_display(i))
            || self
                .docked
                .iter()
                .chain(&self.undocked)
                .any(|d| d.form.has_visual_display())
    }

    /// Braucht eine Wellenform oder die eingeschaltete Visualisierung Daten der Ausgabe?
    pub fn has_wave(&self) -> bool {
        !self.wave_nodes().is_empty()
            || self
                .docked
                .iter()
                .chain(&self.undocked)
                .any(|d| d.form.has_wave())
    }

    /// Zeigt eine Wellenform oder die Visualisierung noch Bewegung (Takt im Stillstand)?
    pub fn wave_active(&self) -> bool {
        self.wave.views.iter().any(|v| {
            !v.columns.is_idle()
                || v.shape
                    .as_ref()
                    .is_some_and(|s| s.iter().any(|&(a, b)| a != b))
        }) || self
            .docked
            .iter()
            .chain(&self.undocked)
            .any(|d| d.form.wave_active())
    }

    /// Wellenform der Anzeige `i` (für Tests): `None` = leer oder noch nie gelaufen.
    pub fn wave_frame(&self, i: usize) -> Option<&WaveShape> {
        self.wave
            .views
            .iter()
            .find(|v| v.node == i)
            .and_then(|v| v.shape.as_ref())
    }

    /// Säulenhöhen der eingebauten Spektrumdarstellung der Anzeige `i` (für Tests).
    pub fn visual_display_heights(&self, i: usize) -> Option<Vec<u32>> {
        let v = self.wave.views.iter().find(|v| v.node == i)?;
        Some(
            (0..v.columns.level.len())
                .map(|c| v.columns.height(c))
                .collect(),
        )
    }

    /// Bänder der eingebauten Spektrumdarstellung bei Breite `w`.
    fn visual_bands(w: i32) -> usize {
        (w / 4).clamp(1, 48) as usize
    }

    /// Ein Bild weiter (dieses Formular); `true` bei Änderung.
    pub(super) fn wave_step(&mut self, input: &VisualInput<'_>) -> bool {
        let nodes = self.wave_nodes();
        if nodes.is_empty() {
            let had = !self.wave.views.is_empty();
            self.wave.views.clear();
            return had;
        }
        if self
            .wave
            .views
            .iter()
            .map(|v| v.node)
            .ne(nodes.iter().copied())
        {
            self.wave.views = nodes
                .iter()
                .map(|&node| WaveView {
                    node,
                    ..Default::default()
                })
                .collect();
        }
        let mut changed = false;
        for (k, &i) in nodes.iter().enumerate() {
            let r = self.nodes[i].rect;
            let (w, h) = (r.w.max(0), r.h.max(0));
            let source = props::value(&self.nodes[i].properties, "Source")
                .map(Source::parse)
                .unwrap_or_default();
            let frames = input.frames.filter(|f| !f.is_empty());
            let spectrum = self.is_visual_display(i) && self.wave.mode == VisualMode::Spectrum;
            if spectrum {
                let n = Self::visual_bands(w);
                let before = self.wave.views[k].columns.clone();
                let targets = match frames {
                    Some(f) if !input.stopped => {
                        let a = self.wave.analyzer.get_or_insert_with(Default::default);
                        a.heights(f, source, input.sample_rate, n, h as u32)
                    }
                    _ => vec![0; n],
                };
                let cols = &mut self.wave.views[k].columns;
                if input.stopped {
                    *cols = Columns::default();
                }
                cols.step(&targets, h as u32);
                changed |= *cols != before;
            } else {
                let shape = if input.stopped {
                    None
                } else {
                    Some(match frames {
                        Some(f) => wave_shape(f, source, w, h),
                        None => flat_wave(w, h),
                    })
                };
                let v = &mut self.wave.views[k];
                changed |= v.shape != shape;
                v.shape = shape;
            }
        }
        changed
    }

    /// Druck auf eine `VisualDisplay`: nächste Darstellung (auch in eingebetteten
    /// Formularen gleich). Liefert die neue Darstellung.
    pub(super) fn cycle_visual_mode(&mut self) -> VisualMode {
        let m = self.wave.mode.next();
        self.set_visual_mode(m);
        m
    }

    /// `WaveformDisplay` bzw. eingeschaltete `VisualDisplay` zeichnen (nach `Skin`).
    pub(super) fn render_wave(&self, i: usize, s: &mut Surface, clip: &Rect) {
        let r = self.nodes[i].rect;
        let clip = clip.intersect(&r);
        if clip.is_empty() {
            return;
        }
        let view = self.wave.views.iter().find(|v| v.node == i);
        if self.is_visual_display(i) {
            if self.wave.mode == VisualMode::Off {
                return;
            }
            s.fill_rect(r, Pargb::from_argb(VIS_BACKGROUND), &clip);
            let Some(v) = view else {
                return;
            };
            if self.wave.mode == VisualMode::Spectrum {
                let n = v.columns.level.len();
                if n == 0 || r.w <= 0 || r.h <= 0 {
                    return;
                }
                for x in 0..r.w {
                    let c = (x as usize * n / r.w as usize).min(n - 1);
                    let hgt = (v.columns.height(c) as i32).min(r.h);
                    for dy in 0..hgt {
                        let t = if r.h > 1 {
                            dy as f32 / (r.h - 1) as f32
                        } else {
                            0.0
                        };
                        let y = r.bottom() - 1 - dy;
                        let col = Pargb::from_argb(mix(VIS_LOW, VIS_HIGH, t));
                        s.fill_rect(Rect::new(r.x + x, y, 1, 1), col, &clip);
                    }
                }
            } else if let Some(shape) = &v.shape {
                draw_shape(s, r, shape, VIS_HIGH, &clip);
            }
            return;
        }
        // WaveformDisplay
        if let Some(bg) = self.wave_color(i, "ColorBackground") {
            s.fill_rect(r, Pargb::from_argb(bg), &clip);
        }
        let Some(shape) = view.and_then(|v| v.shape.as_ref()) else {
            return;
        };
        let color = self
            .wave_color(i, "ColorContent")
            .or_else(|| {
                self.texture_of(i)
                    .and_then(|t| self.tint_color(&t))
                    .map(|(_, c)| c | 0xFF00_0000)
            })
            .unwrap_or(0xFFFF_FFFF);
        draw_shape(s, r, shape, color, &clip);
    }

    /// Farbeigenschaft mit Alpha > 0.
    fn wave_color(&self, i: usize, name: &str) -> Option<u32> {
        let p = props::find(&self.nodes[i].properties, name)?;
        let c = crate::resources::ColorRef::parse_property(p, &mut Vec::new())?;
        self.resources.resolve_color(&c).filter(|c| c >> 24 != 0)
    }
}

fn draw_shape(s: &mut Surface, r: Rect, shape: &WaveShape, color: u32, clip: &Rect) {
    let c = Pargb::from_argb(color);
    for (x, &(top, bottom)) in shape.iter().enumerate() {
        let x = r.x + x as i32;
        s.fill_rect(Rect::new(x, r.y + top, 1, bottom - top + 1), c, clip);
    }
}
