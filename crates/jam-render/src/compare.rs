//! Bildvergleich (`skin-layout.md` §6): Pixel mit einer Abweichung über der Schwelle in einem
//! Kanal zählen als verschieden; Maskenrechtecke werden nicht verglichen.

use crate::png_io::RgbaImage;
use crate::Rect;

/// Ergebnis eines Bildvergleichs.
#[derive(Debug, Clone, PartialEq)]
pub struct CompareResult {
    /// Verglichene Pixel (ohne Masken).
    pub compared: u64,
    /// Davon verschieden.
    pub different: u64,
    /// Differenzbild (RGBA): verschiedene Pixel rot, gleiche abgeschwächt grau, Masken blau.
    pub diff: RgbaImage,
}

impl CompareResult {
    /// Anteil verschiedener Pixel (0 … 1).
    pub fn ratio(&self) -> f64 {
        if self.compared == 0 {
            0.0
        } else {
            self.different as f64 / self.compared as f64
        }
    }
}

/// Vergleicht zwei gleich große RGBA-Bilder. `fuzz_percent`: erlaubte Abweichung je Kanal in
/// Prozent von 255 (z. B. 6). Fehler bei unterschiedlicher Größe.
pub fn compare(
    a: &RgbaImage,
    b: &RgbaImage,
    fuzz_percent: f64,
    masks: &[Rect],
) -> Result<CompareResult, String> {
    if a.width != b.width || a.height != b.height {
        return Err(format!(
            "Größen verschieden: {}×{} und {}×{}",
            a.width, a.height, b.width, b.height
        ));
    }
    let limit = (fuzz_percent.max(0.0) / 100.0) * 255.0;
    let mut compared = 0u64;
    let mut different = 0u64;
    let mut diff = Vec::with_capacity(a.data.len());
    for (i, (pa, pb)) in a
        .data
        .as_chunks::<4>()
        .0
        .iter()
        .zip(b.data.as_chunks::<4>().0)
        .enumerate()
    {
        let x = (i % a.width as usize) as i32;
        let y = (i / a.width as usize) as i32;
        if masks.iter().any(|m| m.contains(x, y)) {
            diff.extend_from_slice(&[0, 0, 160, 255]);
            continue;
        }
        compared += 1;
        let differs = pa
            .iter()
            .zip(pb)
            .any(|(&u, &v)| f64::from(u.abs_diff(v)) > limit);
        if differs {
            different += 1;
            diff.extend_from_slice(&[255, 0, 0, 255]);
        } else {
            let g = (u16::from(pa[0]) + u16::from(pa[1]) + u16::from(pa[2])) / 6 + 64;
            let g = g.min(255) as u8;
            diff.extend_from_slice(&[g, g, g, 255]);
        }
    }
    Ok(CompareResult {
        compared,
        different,
        diff: RgbaImage {
            width: a.width,
            height: a.height,
            data: diff,
        },
    })
}
