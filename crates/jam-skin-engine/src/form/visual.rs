//! Visualisierung im Skin (`skin-visual.md`, U4): `SpectrumDisplay` (§1–§6) und
//! `EqualizerDisplay` (§8). `WaveformDisplay` (§9) und `VisualDisplay`: `wave.rs` (V4).
//!
//! Pegel (`Gauge` an `prvVisual.LevelL`/`LevelR`, V3, Vorschlag JamPlayer, Rückfrage 205):
//! Spitzenwert je Kanal der letzten 1/25 s der Ausgabe, 0…1 (1 = Vollaussteuerung); steigt
//! sofort, fällt höchstens um [`LEVEL_FALL`] je Bild. `Kind` = `gkSequence`: Einzelbild
//! round(p · (n − 1)); sonst (waagerecht): Einzelbild 0 ganz, Einzelbild 1 links über ⌊p · W⌋.
//! Ruhezustand p = 0: nur Einzelbild 0.

use jam_render::{Pargb, Rect, Surface};

use super::{draw_skin_image, Form, NodeKind};
use crate::props;
use crate::resources::ColorRef;
use crate::visual::{column_layout, Analyzer, Columns, Source};

/// Eingabe eines Bildschritts der Visualisierung.
#[derive(Debug, Clone, Copy)]
pub struct VisualInput<'a> {
    /// Letzte Ausgabeframes (links, rechts), älteste zuerst; `None` = Stille (keine neuen
    /// Daten, z. B. nach der Pause).
    pub frames: Option<&'a [[f32; 2]]>,
    /// Abtastrate der Frames.
    pub sample_rate: u32,
    /// Wiedergabe gestoppt: alles sofort leer (§6).
    pub stopped: bool,
}

/// Zustand einer Spektrumanzeige.
#[derive(Debug, Clone, Default)]
pub(super) struct SpectrumView {
    node: usize,
    columns: Columns,
}

/// Visualisierungszustand eines Formulars.
#[derive(Debug, Clone, Default)]
pub(super) struct VisualState {
    views: Vec<SpectrumView>,
    analyzer: Option<Box<Analyzer>>,
    /// Pegel links, rechts (0…1) für `Gauge` (V3)
    levels: [f32; 2],
    /// J1: Pegelanzeigen `jam.LevelMeter`
    pub(super) meters: Vec<super::meter::MeterView>,
}

/// Größter Abfall des Pegels je Bild (1/25 s): von voll auf 0 in 0,5 s (V3, Rückfrage 205).
pub const LEVEL_FALL: f32 = 0.08;

/// Spitzenwerte (links, rechts) der letzten `n` Frames, je 0…1.
pub fn peak_levels(frames: &[[f32; 2]], n: usize) -> [f32; 2] {
    let tail = &frames[frames.len().saturating_sub(n)..];
    let mut out = [0f32; 2];
    for f in tail {
        for (o, v) in out.iter_mut().zip(f) {
            *o = o.max(v.abs());
        }
    }
    out.map(|v| v.min(1.0))
}

/// Gezeichnete Säulen einer Spektrumanzeige (für Tests und Bildvergleich).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpectrumFrame {
    /// Höhe je Säule in Pixeln (mit Spitzenmarke).
    pub heights: Vec<u32>,
    /// Lage der Spitzenmarke je Säule.
    pub peaks: Vec<u32>,
}

impl Form {
    fn is_control(&self, i: usize, class: &str) -> bool {
        let n = &self.nodes[i];
        n.kind == NodeKind::Control && n.class.eq_ignore_ascii_case(class)
    }

    /// Objekte der Klasse `SpectrumDisplay` (dieses Formular).
    fn spectrum_nodes(&self) -> Vec<usize> {
        (0..self.nodes.len())
            .filter(|&i| self.is_control(i, "SpectrumDisplay"))
            .collect()
    }

    /// Pegelanzeigen (`Gauge` an `prvVisual.LevelL`/`LevelR`) dieses Formulars.
    fn gauge_nodes(&self) -> Vec<usize> {
        (0..self.nodes.len())
            .filter(|&i| self.gauge_channel(i).is_some())
            .collect()
    }

    /// Kanal (0 links, 1 rechts) einer Pegelanzeige `i`; `None` für andere Objekte.
    pub fn gauge_channel(&self, i: usize) -> Option<usize> {
        if !self.is_control(i, "Gauge") {
            return None;
        }
        self.nodes[i]
            .bindings
            .iter()
            .filter(|b| b.source.trim().eq_ignore_ascii_case("prvVisual"))
            .find_map(
                |b| match b.source_pin.trim().to_ascii_lowercase().as_str() {
                    "levell" => Some(0),
                    "levelr" => Some(1),
                    _ => None,
                },
            )
    }

    /// Hat das Formular (oder ein eingebettetes) eine Pegelanzeige (V3)?
    pub fn has_level_gauge(&self) -> bool {
        !self.gauge_nodes().is_empty()
            || self
                .docked
                .iter()
                .chain(&self.undocked)
                .any(|d| d.form.has_level_gauge())
    }

    /// Braucht das Formular Daten der Ausgabe (Spektrum oder Pegel)?
    pub fn has_visual(&self) -> bool {
        self.has_spectrum() || self.has_level_gauge() || self.has_wave() || self.has_level_meter()
    }

    /// Zeigt eine Spektrum- oder Pegelanzeige noch etwas (Takt im Stillstand)?
    pub fn visual_active(&self) -> bool {
        self.spectrum_active()
            || self.wave_active()
            || self.visual.levels.iter().any(|&l| l > 0.0)
            || self.meter_active()
            || self
                .docked
                .iter()
                .chain(&self.undocked)
                .any(|d| d.form.visual_active())
    }

    /// Aktuelle Pegel (links, rechts), 0…1.
    pub fn levels(&self) -> [f32; 2] {
        self.visual.levels
    }

    /// Ein Bild der Pegel weiter; `true` bei Änderung.
    fn level_step(&mut self, input: &VisualInput<'_>) -> bool {
        if self.gauge_nodes().is_empty() {
            return false;
        }
        let target = match input.frames {
            Some(f) if !input.stopped && !f.is_empty() => {
                let n = (input.sample_rate as usize / 25).max(1);
                peak_levels(f, n)
            }
            _ => [0.0; 2],
        };
        let before = self.visual.levels;
        for (l, t) in self.visual.levels.iter_mut().zip(target) {
            *l = if input.stopped {
                0.0
            } else if t >= *l {
                t
            } else {
                (*l - LEVEL_FALL).max(t)
            };
        }
        self.visual.levels != before
    }

    /// Pegelanzeige `i` zeichnen (siehe Modulbeschreibung).
    pub(super) fn render_gauge(&self, i: usize, s: &mut Surface, clip: &Rect) {
        let Some(img) = self.texture_of(i).and_then(|t| self.tinted_image(&t)) else {
            return;
        };
        let r = self.nodes[i].rect;
        let p =
            f64::from(self.gauge_channel(i).map_or(0.0, |c| self.visual.levels[c])).clamp(0.0, 1.0);
        let n = img.frame_count().max(1);
        let kind = props::value(&self.nodes[i].properties, "Kind").unwrap_or("");
        if kind.trim().eq_ignore_ascii_case("gkSequence") {
            let k = (p * f64::from(n - 1)).round() as u32;
            draw_skin_image(s, &img, k.min(n - 1), r, clip);
            return;
        }
        draw_skin_image(s, &img, 0, r, clip);
        let w = (p * f64::from(r.w.max(0))).floor() as i32;
        if n >= 2 && w > 0 {
            let part = Rect::new(r.x, r.y, w, r.h).intersect(clip);
            draw_skin_image(s, &img, 1, r, &part);
        }
    }

    /// Hat das Formular (oder ein eingebettetes) eine Spektrumanzeige?
    pub fn has_spectrum(&self) -> bool {
        !self.spectrum_nodes().is_empty()
            || self
                .docked
                .iter()
                .chain(&self.undocked)
                .any(|d| d.form.has_spectrum())
    }

    /// Zeigt eine Spektrumanzeige noch Säulen oder Spitzen?
    pub fn spectrum_active(&self) -> bool {
        self.visual.views.iter().any(|v| !v.columns.is_idle())
            || self
                .docked
                .iter()
                .chain(&self.undocked)
                .any(|d| d.form.spectrum_active())
    }

    /// Ein Bild (1/25 s) der Spektrumanzeigen weiter (§5); `true`, wenn sich das Bild ändert.
    pub fn visual_step(&mut self, input: &VisualInput<'_>) -> bool {
        let mut changed = false;
        for d in self.docked.iter_mut().chain(self.undocked.iter_mut()) {
            changed |= d.form.visual_step(input);
        }
        changed |= self.level_step(input);
        changed |= self.meter_step(input);
        changed |= self.wave_step(input);
        let nodes = self.spectrum_nodes();
        if nodes.is_empty() {
            return changed;
        }
        if self.visual.views.len() != nodes.len() {
            self.visual.views = nodes
                .iter()
                .map(|&node| SpectrumView {
                    node,
                    ..Default::default()
                })
                .collect();
        }
        for k in 0..nodes.len() {
            let i = nodes[k];
            let before = self.spectrum_frame(i);
            let (count, h) = (
                self.spectrum_columns(i).0,
                self.nodes[i].rect.h.max(0) as u32,
            );
            if input.stopped {
                self.visual.views[k].columns = Columns::default();
                self.visual.views[k].columns.step(&vec![0; count], h);
            } else {
                let targets = match input.frames {
                    Some(f) if !f.is_empty() => {
                        let source = props::value(&self.nodes[i].properties, "Source")
                            .map(Source::parse)
                            .unwrap_or_default();
                        let a = self.visual.analyzer.get_or_insert_with(Default::default);
                        a.heights(f, source, input.sample_rate, count, h)
                    }
                    _ => vec![0; count],
                };
                self.visual.views[k].columns.step(&targets, h);
            }
            changed |= self.spectrum_frame(i) != before;
        }
        changed
    }

    /// Säulen der Spektrumanzeige `i` (`None`, wenn `i` keine ist oder noch nie lief).
    pub fn spectrum_frame(&self, i: usize) -> Option<SpectrumFrame> {
        let v = self.visual.views.iter().find(|v| v.node == i)?;
        let n = v.columns.level.len();
        Some(SpectrumFrame {
            heights: (0..n).map(|c| v.columns.height(c)).collect(),
            peaks: (0..n).map(|c| v.columns.peak_height(c)).collect(),
        })
    }

    /// (Säulenzahl, Säulenbreite, Abstand) der Spektrumanzeige `i` (§2).
    pub fn spectrum_columns(&self, i: usize) -> (usize, i32, i32) {
        let p = &self.nodes[i].properties;
        let int = |name| props::value(p, name).and_then(props::parse_int);
        let indent = int("ColumnsIndent").unwrap_or(1);
        let image_w = self
            .texture_prop(i, "PeakColumns")
            .and_then(|t| self.image_named(&t.image))
            .and_then(|im| im.frame_rect(0))
            .map(|f| f.width as i32);
        let (n, w) = column_layout(self.nodes[i].rect.w, int("ColumnsCount"), indent, image_w);
        (n, w, indent.max(0))
    }

    pub(super) fn color_prop(&self, i: usize, name: &str) -> Option<u32> {
        let p = props::find(&self.nodes[i].properties, name)?;
        let c = ColorRef::parse_property(p, &mut Vec::new())?;
        self.resources.resolve_color(&c)
    }

    /// Säulen und Spitzen (§2): `PeakColumns` je Säule von unten bis zur Säulenhöhe an
    /// derselben Stelle des Bilds, ohne Bild ein Rechteck in `Color`; die Spitzenmarke
    /// (1 px) liegt in der Zeile über der Säule, in `PeakColor` oder aus `PeakLimits`
    /// [UNBESTÄTIGT]. `FlipVertically` spiegelt die Wuchsrichtung [UNBESTÄTIGT].
    pub(super) fn render_spectrum(&self, i: usize, s: &mut Surface, clip: &Rect) {
        let Some(frame) = self.spectrum_frame(i) else {
            return;
        };
        let r = self.nodes[i].rect;
        let p = &self.nodes[i].properties;
        let flag = |name| {
            props::value(p, name)
                .and_then(props::parse_bool)
                .unwrap_or(false)
        };
        let peaks_on = !flag("DisablePeaks");
        let flip = flag("FlipVertically");
        let (n, w, indent) = self.spectrum_columns(i);
        let columns = self
            .texture_prop(i, "PeakColumns")
            .and_then(|t| self.tinted_image(&t));
        let limits = self
            .texture_prop(i, "PeakLimits")
            .and_then(|t| self.tinted_image(&t));
        let color = self.color_prop(i, "Color").filter(|c| c >> 24 != 0);
        let peak_color = self.color_prop(i, "PeakColor").filter(|c| c >> 24 != 0);
        // Zeilen von unten (bzw. oben bei FlipVertically) als Rechteck
        let rows = |x: i32, from: i32, len: i32| {
            if flip {
                Rect::new(x, r.y + from, w, len)
            } else {
                Rect::new(x, r.bottom() - from - len, w, len)
            }
        };
        for c in 0..n.min(frame.heights.len()) {
            let x = r.x + c as i32 * (w + indent);
            let total = frame.heights[c].min(r.h.max(0) as u32) as i32;
            let col = if peaks_on { (total - 1).max(0) } else { total };
            if col > 0 {
                let area = rows(x, 0, col).intersect(clip);
                if !area.is_empty() {
                    match (&columns, color) {
                        (Some(img), _) => draw_skin_image(s, img, 0, r, &area),
                        (None, Some(c)) => s.fill_rect(area, Pargb::from_argb(c), clip),
                        (None, None) => {}
                    }
                }
            }
            let pk = frame.peaks[c].min(r.h.max(0) as u32) as i32;
            if peaks_on && pk >= 1 {
                let area = rows(x, pk - 1, 1).intersect(clip);
                if !area.is_empty() {
                    match (&limits, peak_color) {
                        (Some(img), _) => draw_skin_image(s, img, 0, r, &area),
                        (None, Some(c)) => s.fill_rect(area, Pargb::from_argb(c), clip),
                        (None, None) => {}
                    }
                }
            }
        }
    }

    /// Equalizer-Werte für `EqualizerDisplay` (§8): Bänder 1…18 und Vorverstärkung in dB
    /// aus den Reglerpositionen von `prvEqualizer` (p = (v + 15) / 30,
    /// `skin-data-providers.md` §12).
    pub fn equalizer_values(&self) -> ([f64; 18], f64) {
        let db = |pin: &str| {
            self.pin_source
                .slider_position("prvEqualizer", pin)
                .map_or(0.0, |p| p.clamp(0.0, 1.0) * 30.0 - 15.0)
        };
        let mut bands = [0.0; 18];
        for (k, b) in bands.iter_mut().enumerate() {
            *b = db(&format!("Band{}", k + 1));
        }
        (bands, db("Preamp"))
    }

    /// Equalizer-Kurve (§8): Mittellinie y_m = ⌊H / 2⌋, k = (H − 1) / 30 px je dB; Punkte
    /// x_i = 2 + i · W / 18, y_i = y_m − v_i · k (auf 1 … H − 2 begrenzt), verbunden, rechts
    /// bis zum Rand waagerecht. Vorverstärkung gestrichelt (3 an, 1 aus) bei y_m + Preamp · k′
    /// mit k′ = 7/8 · k (positiv nach unten) [UNBESTÄTIGT]. Die gestrichelte Linie liegt über
    /// der Kurve [UNBESTÄTIGT: Reihenfolge]; `ColorCurveArea1`/`2` füllen unter/über der
    /// Kurve, wenn ihr Alpha > 0 ist [UNBESTÄTIGT].
    pub(super) fn render_equalizer(&self, i: usize, s: &mut Surface, clip: &Rect) {
        let r = self.nodes[i].rect;
        if r.w <= 0 || r.h <= 2 {
            return;
        }
        let (bands, preamp) = self.equalizer_values();
        let ys = equalizer_curve(r.w, r.h, &bands);
        let below = self
            .color_prop(i, "ColorCurveArea1")
            .filter(|c| c >> 24 != 0);
        let above = self
            .color_prop(i, "ColorCurveArea2")
            .filter(|c| c >> 24 != 0);
        for (x, &y) in ys.iter().enumerate() {
            let x = r.x + x as i32;
            if let Some(c) = below {
                s.fill_rect(
                    Rect::new(x, r.y + y + 1, 1, r.h - y - 1),
                    Pargb::from_argb(c),
                    clip,
                );
            }
            if let Some(c) = above {
                s.fill_rect(Rect::new(x, r.y, 1, y), Pargb::from_argb(c), clip);
            }
        }
        if let Some(c) = self.color_prop(i, "ColorCurve").filter(|c| c >> 24 != 0) {
            let px = Pargb::from_argb(c);
            let mut prev: Option<i32> = None;
            for (x, &y) in ys.iter().enumerate() {
                let x = r.x + x as i32;
                // senkrecht verbinden, damit Sprünge geschlossen sind
                let (a, b) = match prev {
                    Some(p) if (p - y).abs() > 1 => {
                        if p < y {
                            (p + 1, y)
                        } else {
                            (y, p - 1)
                        }
                    }
                    _ => (y, y),
                };
                s.fill_rect(Rect::new(x, r.y + a, 1, b - a + 1), px, clip);
                prev = Some(y);
            }
        }
        if let Some(c) = self.color_prop(i, "ColorPreamp").filter(|c| c >> 24 != 0) {
            let y = preamp_line(r.h, preamp);
            let px = Pargb::from_argb(c);
            for x in (0..r.w).filter(|x| x % 4 < 3) {
                s.fill_rect(Rect::new(r.x + x, r.y + y, 1, 1), px, clip);
            }
        }
    }
}

/// Zeile der Equalizer-Kurve je Spalte 0…W − 1 (§8). Zwischen den Bandpunkten linear; vor
/// dem ersten Punkt (x < 2) und hinter dem letzten waagerecht.
pub fn equalizer_curve(w: i32, h: i32, bands: &[f64; 18]) -> Vec<i32> {
    let ym = f64::from(h / 2);
    let k = f64::from(h - 1) / 2.0 / 15.0;
    let pts: Vec<(f64, f64)> = bands
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let x = 2.0 + i as f64 * f64::from(w) / 18.0;
            let y = (ym - v * k).clamp(1.0, f64::from(h - 2));
            (x, y)
        })
        .collect();
    (0..w)
        .map(|x| {
            let xf = f64::from(x);
            let y = if xf <= pts[0].0 {
                pts[0].1
            } else if xf >= pts[17].0 {
                pts[17].1
            } else {
                let j = pts.windows(2).position(|p| xf <= p[1].0).unwrap_or(16);
                let (a, b) = (pts[j], pts[j + 1]);
                a.1 + (b.1 - a.1) * (xf - a.0) / (b.0 - a.0)
            };
            y.round() as i32
        })
        .collect()
}

/// Zeile der gestrichelten Vorverstärkungslinie (§8): y_m + Preamp · k′, k′ = 7/8 · k,
/// begrenzt auf die Fläche [UNBESTÄTIGT: Maßstab, Vorzeichen].
pub fn preamp_line(h: i32, preamp_db: f64) -> i32 {
    let k = f64::from(h - 1) / 2.0 / 15.0 * 7.0 / 8.0;
    (f64::from(h / 2) + preamp_db * k)
        .round()
        .clamp(0.0, f64::from(h - 1)) as i32
}
