//! Spektrumanzeige (`skin-visual.md` §2–§6): FFT, Frequenzbänder, Pegel, Abfall und Spitzen.
//!
//! Reine Rechnung ohne Zeichnen; die Anbindung an das Formular steht in `form/visual.rs`.

/// Punkte der FFT (Hann-Fenster).
pub const FFT_SIZE: usize = 2048;

/// Bildtakt der Anzeige in Bildern je Sekunde (§5 [UNBESTÄTIGT]).
pub const FRAME_RATE: u32 = 25;

/// Dauer eines Bilds in Sekunden.
pub const FRAME_SECONDS: f32 = 1.0 / FRAME_RATE as f32;

/// Kleinste berücksichtigte Amplitude (−100 dBFS).
const NOISE_FLOOR: f64 = 1e-5;

/// Bezugshöhe der Messungen (Pandemic, §3).
const REF_HEIGHT: f32 = 44.0;

/// Kanalwahl `Source` (§1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Source {
    /// `ssCommon`: Mittel aus links und rechts [UNBESTÄTIGT].
    #[default]
    Common,
    /// `ssLeft`.
    Left,
    /// `ssRight`.
    Right,
}

impl Source {
    /// Liest den Aufzählungswert; Unbekanntes gilt als `ssCommon`.
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "ssleft" => Source::Left,
            "ssright" => Source::Right,
            _ => Source::Common,
        }
    }

    /// Wert eines Frames nach der Quelle.
    pub fn sample(self, f: [f32; 2]) -> f32 {
        match self {
            Source::Common => 0.5 * (f[0] + f[1]),
            Source::Left => f[0],
            Source::Right => f[1],
        }
    }
}

/// Bänder für n = 18 (§4, Tabelle), lückenlos fortgesetzt: Liegt zwischen zwei Bändern eine
/// Lücke, reicht das untere bis zum Beginn des nächsten (Abweichung zugelassen, Rückfrage 169).
/// Säule 17 reicht bis 20 kHz.
const BANDS_18: [(f32, f32); 18] = [
    (0.0, 125.0),
    (100.0, 250.0),
    (250.0, 415.0),
    (415.0, 590.0),
    (590.0, 800.0),
    (800.0, 1040.0),
    (1040.0, 1380.0),
    (1380.0, 1720.0),
    (1720.0, 2200.0),
    (2200.0, 2750.0),
    (2750.0, 3450.0),
    (3450.0, 4400.0),
    (4400.0, 5500.0),
    (5500.0, 7000.0),
    (7000.0, 8800.0),
    (8800.0, 11800.0),
    (11800.0, 14000.0),
    (14000.0, 20000.0),
];

/// Frequenzbänder (untere, obere Grenze in Hz) für `n` Säulen (§4): für n = 18 die Tabelle,
/// sonst die allgemeine Regel e(u) = 395 · (41,5^u − 1) mit u = (c + 1) / n [UNBESTÄTIGT].
pub fn bands(n: usize) -> Vec<(f32, f32)> {
    if n == 18 {
        return BANDS_18.to_vec();
    }
    let e = |u: f32| 395.0 * (41.5f32.powf(u) - 1.0);
    (0..n)
        .map(|c| (e(c as f32 / n as f32), e((c + 1) as f32 / n as f32)))
        .collect()
}

/// Säulenhöhe in Pixeln (mit Spitzenmarke) für die Amplitude `a` (1 = Vollaussteuerung) bei
/// der Höhe `h` (§3): min(H, H · ln(1 + 720 · A) / 3,975), gerundet.
pub fn level_height(a: f32, h: u32) -> u32 {
    let hf = h as f32;
    let v = hf * (1.0 + 720.0 * a.max(0.0)).ln() / 3.975;
    v.min(hf).round().max(0.0) as u32
}

/// Säulenbreite und -zahl (§2): w = ⌊(Breite − (n − 1) · Abstand) / n⌋. Ohne `ColumnsCount`
/// n = ⌊(Breite + Abstand) / (Bildbreite + Abstand)⌋ aus der Breite von `PeakColumns`
/// [UNBESTÄTIGT]; ohne beides 18 [Festlegung U4].
pub fn column_layout(
    width: i32,
    count: Option<i32>,
    indent: i32,
    image_width: Option<i32>,
) -> (usize, i32) {
    let indent = indent.max(0);
    let n = match (count.filter(|&c| c > 0), image_width.filter(|&w| w > 0)) {
        (Some(c), _) => c,
        (None, Some(iw)) => ((width + indent) / (iw + indent)).max(1),
        (None, None) => 18,
    };
    let w = (width - (n - 1) * indent) / n;
    (n as usize, w.max(0))
}

/// Gefundene Spektralspitze: Frequenz (Hz) und geschätzte Amplitude (1 = Vollaussteuerung).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Peak {
    /// Frequenz in Hz.
    pub freq: f32,
    /// Amplitude (1 = Vollaussteuerung).
    pub amp: f32,
}

/// FFT mit 2048 Punkten und Hann-Fenster; liefert die Spitzen des Betragsspektrums.
#[derive(Debug, Clone)]
pub struct Analyzer {
    window: Vec<f64>,
    cos: Vec<f64>,
    sin: Vec<f64>,
    rev: Vec<usize>,
    re: Vec<f64>,
    im: Vec<f64>,
    mag: Vec<f64>,
}

impl Default for Analyzer {
    fn default() -> Self {
        Self::new()
    }
}

impl Analyzer {
    /// Neue FFT (Fenster und Tabellen vorberechnet).
    pub fn new() -> Self {
        let n = FFT_SIZE;
        let tau = std::f64::consts::TAU;
        let window = (0..n)
            .map(|k| 0.5 - 0.5 * (tau * k as f64 / n as f64).cos())
            .collect();
        let cos = (0..n / 2)
            .map(|k| (tau * k as f64 / n as f64).cos())
            .collect();
        let sin = (0..n / 2)
            .map(|k| -(tau * k as f64 / n as f64).sin())
            .collect();
        let bits = n.trailing_zeros();
        let rev = (0..n)
            .map(|k| k.reverse_bits() >> (usize::BITS - bits))
            .collect();
        Self {
            window,
            cos,
            sin,
            rev,
            re: vec![0.0; n],
            im: vec![0.0; n],
            mag: vec![0.0; n / 2 + 1],
        }
    }

    /// Spitzen (lokale Maxima des Betragsspektrums) der letzten [`FFT_SIZE`] Frames von
    /// `frames` (fehlende vorn als Stille). Amplitude und Frequenz werden aus den Nachbarwerten
    /// interpoliert (Parabel über den Logarithmus), damit ein Sinus zwischen zwei Bins seine
    /// volle Höhe erreicht. Nur lokale Maxima zählen, so dass die Ausläufer eines starken Tons
    /// keine Nachbarsäulen füllen (§4: „ein Sinus irgendwo im Band gibt volle Höhe“).
    pub fn peaks(&mut self, frames: &[[f32; 2]], source: Source, sample_rate: u32) -> Vec<Peak> {
        let n = FFT_SIZE;
        let take = frames.len().min(n);
        let pad = n - take;
        let src = &frames[frames.len() - take..];
        for k in 0..n {
            let x = if k < pad {
                0.0
            } else {
                f64::from(source.sample(src[k - pad]))
            };
            let j = self.rev[k];
            self.re[j] = x * self.window[k];
            self.im[j] = 0.0;
        }
        self.fft();
        for k in 0..=n / 2 {
            self.mag[k] = self.re[k].hypot(self.im[k]);
        }
        let bin = sample_rate as f64 / n as f64;
        let scale = 4.0 / n as f64; // Hann: Sinus der Amplitude A ergibt A · N / 4
        let mut out = Vec::new();
        let m = &self.mag;
        // Grundrauschen der Abtastwerte (f32) unter −100 dBFS zählt nicht (Höhe < 0,5 px)
        let floor = NOISE_FLOOR / scale;
        for k in 1..n / 2 {
            let b = m[k];
            if b < floor || b < m[k - 1] || b <= m[k + 1] {
                continue;
            }
            let ln = |v: f64| v.max(1e-30).ln();
            let (la, lb, lc) = (ln(m[k - 1]), ln(b), ln(m[k + 1]));
            let den = la - 2.0 * lb + lc;
            let d = if den < 0.0 {
                (0.5 * (la - lc) / den).clamp(-0.5, 0.5)
            } else {
                0.0
            };
            let peak = (lb - 0.25 * (la - lc) * d).exp();
            out.push(Peak {
                freq: ((k as f64 + d) * bin) as f32,
                amp: (peak * scale) as f32,
            });
        }
        out
    }

    /// Größte Amplitude je Band (§4). Eine Spitze zählt für ein Band, wenn sie bis zu einer
    /// halben Bin-Breite außerhalb seiner Grenzen liegt (Nachbarsäulen überlappen am Rand).
    pub fn band_amplitudes(peaks: &[Peak], bands: &[(f32, f32)], sample_rate: u32) -> Vec<f32> {
        let tol = sample_rate as f32 / FFT_SIZE as f32 / 2.0;
        bands
            .iter()
            .map(|&(lo, hi)| {
                peaks
                    .iter()
                    .filter(|p| p.freq >= lo - tol && p.freq <= hi + tol)
                    .map(|p| p.amp)
                    .fold(0.0, f32::max)
            })
            .collect()
    }

    /// Zielhöhen (Pixel, mit Spitzenmarke) für `n` Säulen der Höhe `h`.
    pub fn heights(
        &mut self,
        frames: &[[f32; 2]],
        source: Source,
        sample_rate: u32,
        n: usize,
        h: u32,
    ) -> Vec<u32> {
        let peaks = self.peaks(frames, source, sample_rate);
        Self::band_amplitudes(&peaks, &bands(n), sample_rate)
            .into_iter()
            .map(|a| level_height(a, h))
            .collect()
    }

    /// Radix-2-FFT an Ort (Eingabe bereits bitumgekehrt einsortiert).
    fn fft(&mut self) {
        let n = FFT_SIZE;
        let mut len = 2;
        while len <= n {
            let step = n / len;
            for start in (0..n).step_by(len) {
                for k in 0..len / 2 {
                    let (wr, wi) = (self.cos[k * step], self.sin[k * step]);
                    let a = start + k;
                    let b = a + len / 2;
                    let tr = self.re[b] * wr - self.im[b] * wi;
                    let ti = self.re[b] * wi + self.im[b] * wr;
                    self.re[b] = self.re[a] - tr;
                    self.im[b] = self.im[a] - ti;
                    self.re[a] += tr;
                    self.im[a] += ti;
                }
            }
            len *= 2;
        }
    }
}

/// Zeitverhalten der Säulen und Spitzen einer Anzeige (§5).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Columns {
    /// Höhe je Säule in Pixeln (mit Spitzenmarke, ungerundet).
    pub level: Vec<f32>,
    /// Lage der Spitzenmarke je Säule (Höhe in Pixeln, ungerundet).
    pub peak: Vec<f32>,
    /// Fallgeschwindigkeit der Spitze in Pixeln je Sekunde.
    speed: Vec<f32>,
}

impl Columns {
    /// Ein Bild weiter: Anstieg sofort, Abfall je Bild um max(4, 0,15 · H) px; die Spitze
    /// sinkt ohne Haltezeit mit 30 px/s, beschleunigt um 30 px/s², beides auf H = 44
    /// bezogen und proportional skaliert [UNBESTÄTIGT]. `targets` = Zielhöhen.
    pub fn step(&mut self, targets: &[u32], h: u32) {
        let n = targets.len();
        if self.level.len() != n {
            self.level.resize(n, 0.0);
            self.peak.resize(n, 0.0);
            self.speed.resize(n, 0.0);
        }
        let hf = h as f32;
        let fall = (0.15 * hf).max(4.0);
        let v0 = 30.0 * hf / REF_HEIGHT;
        let acc = 30.0 * hf / REF_HEIGHT;
        for c in 0..n {
            let t = (targets[c] as f32).min(hf);
            let l = &mut self.level[c];
            *l = if t >= *l { t } else { (*l - fall).max(t) };
            let (p, v) = (&mut self.peak[c], &mut self.speed[c]);
            if *l >= *p {
                *p = *l;
                *v = v0;
            } else {
                *p -= *v * FRAME_SECONDS;
                *v += acc * FRAME_SECONDS;
                if *p < *l {
                    *p = *l;
                }
                if *p < 0.5 {
                    *p = 0.0;
                }
            }
        }
    }

    /// Alles leer (Stopp, §6).
    pub fn clear(&mut self) {
        self.level.iter_mut().for_each(|v| *v = 0.0);
        self.peak.iter_mut().for_each(|v| *v = 0.0);
    }

    /// Nichts mehr zu zeigen (alle Säulen und Spitzen unten).
    pub fn is_idle(&self) -> bool {
        self.level
            .iter()
            .chain(&self.peak)
            .all(|&v| v.round() < 1.0)
    }

    /// Gerundete Höhe der Säule `c` (mit Spitzenmarke).
    pub fn height(&self, c: usize) -> u32 {
        self.level.get(c).map_or(0, |v| v.round().max(0.0) as u32)
    }

    /// Gerundete Lage der Spitze von Säule `c`.
    pub fn peak_height(&self, c: usize) -> u32 {
        self.peak.get(c).map_or(0, |v| v.round().max(0.0) as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fft_finds_bin_centred_sine() {
        let mut a = Analyzer::new();
        let rate = 44_100;
        let f = 100.0 * rate as f32 / FFT_SIZE as f32;
        let frames: Vec<[f32; 2]> = (0..FFT_SIZE)
            .map(|k| {
                let s = 0.25 * (std::f32::consts::TAU * f * k as f32 / rate as f32).sin();
                [s, s]
            })
            .collect();
        let p = a.peaks(&frames, Source::Common, rate);
        assert_eq!(p.len(), 1, "{p:?}");
        assert!((p[0].freq - f).abs() < 0.5);
        assert!((p[0].amp - 0.25).abs() < 0.005, "{p:?}");
    }

    #[test]
    fn column_layout_rules() {
        assert_eq!(column_layout(90, Some(18), 1, None), (18, 4));
        assert_eq!(column_layout(293, None, 5, Some(9)), (21, 9));
        assert_eq!(column_layout(90, None, 1, None).0, 18);
    }

    #[test]
    fn general_band_rule_is_contiguous() {
        let b = bands(10);
        assert_eq!(b.len(), 10);
        assert!(b[0].0.abs() < 1e-3);
        assert!((b[9].1 - 395.0 * 40.5).abs() < 1.0);
        for w in b.windows(2) {
            assert_eq!(w[0].1, w[1].0);
        }
    }
}
