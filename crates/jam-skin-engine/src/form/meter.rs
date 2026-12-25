//! J1/J3: Erweiterung `jam.LevelMeter` (`jamps-format.md` §3.1, optional): Pegel je Kanal in
//! dBFS aus den Ausgabeframes (nach Lautstärke und Equalizer), Anstieg sofort, Abfall
//! [`METER_FALL_DB_PER_S`], Spitzenmarke hält `PeakHold` und fällt dann ebenso. Takt wie
//! `SpectrumDisplay` (1/25 s). Gestoppt: sofort leer; Pause (keine neuen Daten): fällt auf null.
//!
//! Zeichnen (eigene Festlegung, Rückfrage 517): vertikal von unten bzw. waagerecht von links;
//! Stereo = zwei Balken nebeneinander (bzw. untereinander) mit `SegmentGap` (mindestens 1 px)
//! dazwischen, Mono = ein Balken mit dem höheren Pegel. `Segments` > 0: gleich große Stufen mit
//! `SegmentGap` Abstand; eine Stufe leuchtet, wenn ihre Mitte unter dem Pegel liegt, Farbe nach
//! dem dB-Wert ihrer Mitte. `Segments` = 0: durchgehend, jede Pixelzeile in der Farbe ihres
//! dB-Werts. Unbeleuchtet: `ColorBackground`. Spitzenmarke: 1 px (bzw. eine Stufe) in
//! `PeakColor`. `Texture`: statt der Farben gezeigt, je Balken bis zur Pegelhöhe.

use jam_render::{Pargb, Rect, Surface};

use super::{draw_skin_image, Form};
use crate::props;

use super::visual::{peak_levels, VisualInput};

/// Klasse der Pegelanzeige.
pub const LEVEL_METER_CLASS: &str = "jam.LevelMeter";
/// Abfall von Pegel und Spitzenmarke in dB je Sekunde (§3.1).
pub const METER_FALL_DB_PER_S: f32 = 20.0;
/// Dauer eines Bildschritts (Takt wie `SpectrumDisplay`).
const STEP_S: f32 = 1.0 / 25.0;

/// Vorgabefarben (eigene Festlegung): grün, orange, rot, durchsichtig, weiß.
const DEFAULT_LOW: u32 = 0xFF2D_8D6C;
const DEFAULT_MID: u32 = 0xFFF5_622D;
const DEFAULT_HIGH: u32 = 0xFFE0_443A;
const DEFAULT_PEAK: u32 = 0xFFDA_DADA;

/// Zustand einer Pegelanzeige.
#[derive(Debug, Clone, Default)]
pub(super) struct MeterView {
    node: usize,
    /// Pegel je Kanal in dBFS (≤ 0; `None` = leer)
    level: [Option<f32>; 2],
    /// Spitzenmarke je Kanal in dBFS
    peak: [Option<f32>; 2],
    /// verbleibende Haltezeit der Spitzenmarke in s
    hold: [f32; 2],
}

/// Einstellungen einer Pegelanzeige.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeterProps {
    /// waagerecht statt senkrecht
    pub horizontal: bool,
    /// ein Balken statt zwei
    pub mono: bool,
    /// Stufen (0 = durchgehend)
    pub segments: u32,
    /// Abstand der Stufen bzw. Balken in px
    pub gap: i32,
    /// Schwelle Mitte (dBFS)
    pub mid_from: f32,
    /// Schwelle hoch (dBFS)
    pub high_from: f32,
    /// Haltezeit der Spitzenmarke in s
    pub peak_hold: f32,
    /// Anzeigebereich in dB (unterer Rand = −Range)
    pub range: f32,
}

impl Default for MeterProps {
    fn default() -> Self {
        MeterProps {
            horizontal: false,
            mono: false,
            segments: 0,
            gap: 1,
            mid_from: -12.0,
            high_from: -3.0,
            peak_hold: 1.0,
            range: 48.0,
        }
    }
}

/// Spitzenwert 0…1 → dBFS (`None` = Stille).
pub fn to_dbfs(peak: f32) -> Option<f32> {
    (peak > 0.0)
        .then(|| 20.0 * peak.log10())
        .map(|d| d.min(0.0))
}

impl Form {
    /// Objekte der Klasse `jam.LevelMeter` (dieses Formular).
    fn meter_nodes(&self) -> Vec<usize> {
        (0..self.nodes.len())
            .filter(|&i| self.is_meter(i))
            .collect()
    }

    /// Ist `i` eine Pegelanzeige `jam.LevelMeter`?
    pub fn is_meter(&self, i: usize) -> bool {
        let n = &self.nodes[i];
        n.kind == super::NodeKind::Control && n.class.eq_ignore_ascii_case(LEVEL_METER_CLASS)
    }

    /// Hat das Formular (oder ein eingebettetes) eine `jam.LevelMeter`?
    pub fn has_level_meter(&self) -> bool {
        !self.meter_nodes().is_empty()
            || self
                .docked
                .iter()
                .chain(&self.undocked)
                .any(|d| d.form.has_level_meter())
    }

    /// Zeigt eine Pegelanzeige noch etwas?
    pub(super) fn meter_active(&self) -> bool {
        self.visual
            .meters
            .iter()
            .any(|m| m.level.iter().chain(&m.peak).any(Option::is_some))
    }

    /// Einstellungen der Pegelanzeige `i`.
    pub fn meter_props(&self, i: usize) -> MeterProps {
        let p = &self.nodes[i].properties;
        let d = MeterProps::default();
        let text = |n| props::value(p, n).map(str::trim);
        let num = |n, def: f32| {
            text(n)
                .and_then(|v| v.parse::<f32>().ok())
                .filter(|v| v.is_finite())
                .unwrap_or(def)
        };
        MeterProps {
            horizontal: text("Orientation").is_some_and(|v| v.eq_ignore_ascii_case("Horizontal")),
            mono: text("Channels").is_some_and(|v| v.eq_ignore_ascii_case("Mono")),
            segments: num("Segments", 0.0).clamp(0.0, 512.0) as u32,
            gap: num("SegmentGap", d.gap as f32).clamp(0.0, 64.0) as i32,
            mid_from: num("MidFrom", d.mid_from),
            high_from: num("HighFrom", d.high_from),
            peak_hold: num("PeakHold", 1000.0).max(0.0) / 1000.0,
            range: num("Range", d.range).clamp(1.0, 200.0),
        }
    }

    /// Pegel (links, rechts) der Pegelanzeige `i` in dBFS, `None` = leer.
    pub fn meter_levels(&self, i: usize) -> Option<[Option<f32>; 2]> {
        self.visual
            .meters
            .iter()
            .find(|m| m.node == i)
            .map(|m| m.level)
    }

    /// Spitzenmarken (links, rechts) der Pegelanzeige `i` in dBFS.
    pub fn meter_peaks(&self, i: usize) -> Option<[Option<f32>; 2]> {
        self.visual
            .meters
            .iter()
            .find(|m| m.node == i)
            .map(|m| m.peak)
    }

    /// Ein Bild der Pegelanzeigen weiter; `true` bei Änderung.
    pub(super) fn meter_step(&mut self, input: &VisualInput<'_>) -> bool {
        let nodes = self.meter_nodes();
        if nodes.is_empty() {
            return false;
        }
        if self.visual.meters.len() != nodes.len()
            || self
                .visual
                .meters
                .iter()
                .zip(&nodes)
                .any(|(m, &n)| m.node != n)
        {
            self.visual.meters = nodes
                .iter()
                .map(|&node| MeterView {
                    node,
                    ..Default::default()
                })
                .collect();
        }
        let peaks = match input.frames {
            Some(f) if !input.stopped && !f.is_empty() => {
                let n = (input.sample_rate as usize / 25).max(1);
                Some(peak_levels(f, n))
            }
            _ => None,
        };
        let fall = METER_FALL_DB_PER_S * STEP_S;
        let mut changed = false;
        for k in 0..nodes.len() {
            let mp = self.meter_props(nodes[k]);
            let floor = -mp.range;
            let m = &mut self.visual.meters[k];
            let before = (m.level, m.peak);
            for c in 0..2 {
                if input.stopped {
                    m.level[c] = None;
                    m.peak[c] = None;
                    m.hold[c] = 0.0;
                    continue;
                }
                let target = peaks.and_then(|p| to_dbfs(p[c])).filter(|&d| d > floor);
                // Pegel: sofort hoch, sonst um `fall` herab (nicht unter das Ziel)
                m.level[c] = match (m.level[c], target) {
                    (Some(l), Some(t)) if t < l => Some((l - fall).max(t)),
                    (_, Some(t)) => Some(t),
                    (Some(l), None) => Some(l - fall).filter(|&v| v > floor),
                    (None, None) => None,
                };
                // Spitzenmarke: neuer Höchstwert hält `PeakHold`, dann fällt sie
                match (m.peak[c], m.level[c]) {
                    (p, Some(l)) if p.is_none_or(|p| l >= p) => {
                        m.peak[c] = Some(l);
                        m.hold[c] = mp.peak_hold;
                    }
                    (Some(p), l) => {
                        if m.hold[c] > 0.0 {
                            m.hold[c] = (m.hold[c] - STEP_S).max(0.0);
                        } else {
                            let v = (p - fall).max(l.unwrap_or(f32::NEG_INFINITY));
                            m.peak[c] = Some(v).filter(|&v| v > floor);
                        }
                    }
                    (None, None) => {}
                    (None, Some(_)) => unreachable!("oben behandelt"),
                }
            }
            changed |= (m.level, m.peak) != before;
        }
        changed
    }

    /// Pegelanzeige `i` zeichnen (siehe Modulbeschreibung).
    pub(super) fn render_meter(&self, i: usize, s: &mut Surface, clip: &Rect) {
        let r = self.nodes[i].rect;
        if r.w <= 0 || r.h <= 0 {
            return;
        }
        let mp = self.meter_props(i);
        let color = |name: &str, def: u32| {
            if props::find(&self.nodes[i].properties, name).is_some() {
                self.color_prop(i, name).unwrap_or(0)
            } else {
                def
            }
        };
        let low = color("ColorLow", DEFAULT_LOW);
        let mid = color("ColorMid", DEFAULT_MID);
        let high = color("ColorHigh", DEFAULT_HIGH);
        let bg = color("ColorBackground", 0);
        let peak_c = color("PeakColor", DEFAULT_PEAK);
        let texture = self
            .texture_prop(i, "Texture")
            .and_then(|t| self.tinted_image(&t));
        let (levels, peaks) = self
            .visual
            .meters
            .iter()
            .find(|m| m.node == i)
            .map_or(([None; 2], [None; 2]), |m| (m.level, m.peak));
        let max = |a: Option<f32>, b: Option<f32>| match (a, b) {
            (Some(x), Some(y)) => Some(x.max(y)),
            (x, None) => x,
            (None, y) => y,
        };
        let bars: Vec<(Option<f32>, Option<f32>)> = if mp.mono {
            vec![(max(levels[0], levels[1]), max(peaks[0], peaks[1]))]
        } else {
            vec![(levels[0], peaks[0]), (levels[1], peaks[1])]
        };
        let gap = mp.gap.max(1);
        let n = bars.len() as i32;
        // quer zur Wuchsrichtung aufteilen
        let across = if mp.horizontal { r.h } else { r.w };
        let len = if mp.horizontal { r.w } else { r.h };
        let thick = ((across - gap * (n - 1)) / n).max(1);
        // Länge (px ab Anfang) → dB und umgekehrt
        let frac = |db: f32| ((db + mp.range) / mp.range).clamp(0.0, 1.0);
        let zone = |db: f32| {
            if db >= mp.high_from {
                high
            } else if db >= mp.mid_from {
                mid
            } else {
                low
            }
        };
        // Rechteck zum Abschnitt [a, b) der Wuchsrichtung im Balken k
        let part = |k: i32, a: i32, b: i32| -> Rect {
            let off = k * (thick + gap);
            if mp.horizontal {
                Rect::new(r.x + a, r.y + off, b - a, thick)
            } else {
                Rect::new(r.x + off, r.bottom() - b, thick, b - a)
            }
        };
        let fill = |s: &mut Surface, rect: Rect, c: u32| {
            if c >> 24 != 0 && !rect.is_empty() {
                s.fill_rect(rect, Pargb::from_argb(c), clip);
            }
        };
        for (k, (level, peak)) in bars.iter().enumerate() {
            let k = k as i32;
            let lit = level.map_or(0, |l| (frac(l) * len as f32).round() as i32);
            if mp.segments > 0 {
                let segs = mp.segments as i32;
                for j in 0..segs {
                    let a = j * len / segs;
                    let b = ((j + 1) * len / segs - mp.gap).max(a + 1);
                    let centre_db = -mp.range + (j as f32 + 0.5) / segs as f32 * mp.range;
                    let on = level.is_some_and(|l| frac(l) * len as f32 >= (a + b) as f32 / 2.0);
                    let is_peak = peak.is_some_and(|p| {
                        let pp = frac(p) * len as f32;
                        pp >= a as f32 && pp < ((j + 1) * len / segs) as f32 && p > -mp.range
                    });
                    let rect = part(k, a, b);
                    if is_peak && !on {
                        fill(s, rect, peak_c);
                    } else if on {
                        match &texture {
                            Some(img) => {
                                draw_skin_image(s, img, 0, part(k, 0, len), &rect.intersect(clip))
                            }
                            None => fill(s, rect, zone(centre_db)),
                        }
                    } else {
                        fill(s, rect, bg);
                    }
                }
            } else {
                fill(s, part(k, lit, len), bg);
                match &texture {
                    Some(img) if lit > 0 => draw_skin_image(
                        s,
                        img,
                        0,
                        part(k, 0, len),
                        &part(k, 0, lit).intersect(clip),
                    ),
                    Some(_) => {}
                    None => {
                        // Zonen am Stück zeichnen: Grenzen der Schwellen in Pixeln
                        let px = |db: f32| (frac(db) * len as f32).round() as i32;
                        let edges = [0, px(mp.mid_from), px(mp.high_from), len];
                        for (z, c) in [low, mid, high].into_iter().enumerate() {
                            let (a, b) = (edges[z].min(lit), edges[z + 1].min(lit));
                            if b > a {
                                fill(s, part(k, a, b), c);
                            }
                        }
                    }
                }
                if let Some(p) = peak.filter(|&p| p > -mp.range) {
                    let at = ((frac(p) * len as f32).round() as i32).clamp(1, len);
                    fill(s, part(k, at - 1, at), peak_c);
                }
            }
        }
    }
}
