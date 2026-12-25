//! Bilder in eine Fläche einpassen (W3, Cover): Seitenverhältnis halten, mittig, mit
//! Filterung. Verkleinern mittelt über die überdeckten Pixel (Dreiecksfilter mit der Breite
//! des Maßstabs), Vergrößern ist bilinear. Gerechnet wird mit den vormultiplizierten Werten
//! (richtig für durchsichtige Ränder).

use std::sync::{Arc, Mutex};

use crate::{Rect, Surface};

/// Rechteck, in das ein Bild `iw`×`ih` in `dst` passt: Seitenverhältnis bleibt, mittig, so
/// groß wie möglich (mindestens 1×1). Leer, wenn Bild oder Fläche leer sind.
pub fn fit_rect(iw: u32, ih: u32, dst: Rect) -> Rect {
    if iw == 0 || ih == 0 || dst.w <= 0 || dst.h <= 0 {
        return Rect::new(dst.x, dst.y, 0, 0);
    }
    let (iw, ih) = (u64::from(iw), u64::from(ih));
    let (dw, dh) = (dst.w as u64, dst.h as u64);
    // Breite oder Höhe bestimmt den Maßstab (ganzzahlig gerechnet, gerundet)
    let (w, h) = if dw * ih <= dh * iw {
        (dw, ((ih * dw + iw / 2) / iw).clamp(1, dh))
    } else {
        (((iw * dh + ih / 2) / ih).clamp(1, dw), dh)
    };
    let (w, h) = (w as i32, h as i32);
    Rect::new(dst.x + (dst.w - w) / 2, dst.y + (dst.h - h) / 2, w, h)
}

/// Gewichte je Zielpixel entlang einer Achse: (erstes Quellpixel, Gewichte; Summe 1).
fn weights(src: u32, dst: u32) -> Vec<(usize, Vec<f32>)> {
    let ratio = src as f32 / dst as f32;
    // Trägerbreite: beim Verkleinern der Maßstab, beim Vergrößern 1 (bilinear)
    let support = ratio.max(1.0);
    (0..dst)
        .map(|o| {
            let c = (o as f32 + 0.5) * ratio;
            let lo = ((c - support).floor().max(0.0)) as usize;
            let hi = ((c + support).ceil() as usize).min(src as usize);
            let mut w: Vec<f32> = (lo..hi)
                .map(|i| (1.0 - ((i as f32 + 0.5) - c).abs() / support).max(0.0))
                .collect();
            let sum: f32 = w.iter().sum();
            if sum > 0.0 {
                for v in &mut w {
                    *v /= sum;
                }
            } else {
                // Rand ohne Überdeckung: nächstes Pixel
                let k = (c as usize).min(src as usize - 1);
                return (k, vec![1.0]);
            }
            (lo, w)
        })
        .collect()
}

/// `src` auf `w`×`h` umrechnen (gefiltert, getrennt nach Achsen). `None` bei leerer
/// Zielgröße oder leerem Bild.
pub fn resample(src: &Surface, w: u32, h: u32) -> Option<Surface> {
    let (sw, sh) = (src.width(), src.height());
    if w == 0 || h == 0 || sw == 0 || sh == 0 {
        return None;
    }
    if (sw, sh) == (w, h) {
        return Some(src.clone());
    }
    let data = src.data();
    // waagerecht: sh Zeilen × w Spalten
    let wx = weights(sw, w);
    let mut tmp = vec![0f32; sh as usize * w as usize * 4];
    for y in 0..sh as usize {
        let row = &data[y * sw as usize * 4..(y + 1) * sw as usize * 4];
        for (x, (lo, ws)) in wx.iter().enumerate() {
            let mut acc = [0f32; 4];
            for (k, wt) in ws.iter().enumerate() {
                let p = &row[(lo + k) * 4..(lo + k) * 4 + 4];
                for c in 0..4 {
                    acc[c] += f32::from(p[c]) * wt;
                }
            }
            let o = (y * w as usize + x) * 4;
            tmp[o..o + 4].copy_from_slice(&acc);
        }
    }
    // senkrecht
    let wy = weights(sh, h);
    let mut out = vec![0u8; w as usize * h as usize * 4];
    for (y, (lo, ws)) in wy.iter().enumerate() {
        for x in 0..w as usize {
            let mut acc = [0f32; 4];
            for (k, wt) in ws.iter().enumerate() {
                let i = ((lo + k) * w as usize + x) * 4;
                for c in 0..4 {
                    acc[c] += tmp[i + c] * wt;
                }
            }
            let o = (y * w as usize + x) * 4;
            let a = acc[3].round().clamp(0.0, 255.0);
            out[o + 3] = a as u8;
            for c in 0..3 {
                // vormultipliziert: Farbe nie über Alpha
                out[o + c] = acc[c].round().clamp(0.0, a) as u8;
            }
        }
    }
    Surface::from_data(w, h, out)
}

/// Umgerechnete Größen (Breite, Höhe) mit Bild, zuletzt benutzte zuerst.
type SizeCache = Vec<((u32, u32), Arc<Surface>)>;

/// Bild mit zwischengespeicherten Größen (Cover): das Umrechnen geschieht je Größe einmal.
#[derive(Debug)]
pub struct ScaledImage {
    src: Surface,
    cache: Mutex<SizeCache>,
}

/// So viele Größen hält ein [`ScaledImage`] vor (verschiedene Anzeigen desselben Covers).
const SIZES: usize = 4;

impl ScaledImage {
    /// Neu aus dem Originalbild.
    pub fn new(src: Surface) -> Self {
        ScaledImage {
            src,
            cache: Mutex::new(Vec::new()),
        }
    }

    /// Originalbild.
    pub fn source(&self) -> &Surface {
        &self.src
    }

    /// Bild in `w`×`h` (aus dem Zwischenspeicher oder neu gerechnet).
    pub fn scaled(&self, w: u32, h: u32) -> Option<Arc<Surface>> {
        let mut c = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(k) = c.iter().position(|(s, _)| *s == (w, h)) {
            let e = c.remove(k);
            let img = e.1.clone();
            c.insert(0, e);
            return Some(img);
        }
        let img = Arc::new(resample(&self.src, w, h)?);
        c.insert(0, ((w, h), img.clone()));
        c.truncate(SIZES);
        Some(img)
    }

    /// In `dst` einpassen ([`fit_rect`]) und „source over“ zeichnen, beschnitten auf `clip`.
    pub fn draw_fit(&self, s: &mut Surface, dst: Rect, clip: &Rect) {
        if s.is_scaled() {
            // D3: in Gerätepixeln einpassen und umrechnen (scharf statt vergrößert)
            let d = s.to_device(dst);
            let r = fit_rect(self.src.width(), self.src.height(), d);
            if r.w <= 0 || r.h <= 0 {
                return;
            }
            let Some(img) = self.scaled(r.w as u32, r.h as u32) else {
                return;
            };
            let c = s.to_device(*clip).intersect(&r);
            for y in c.y..c.bottom() {
                for x in c.x..c.right() {
                    if let Some(p) = img.device_pixel(x - r.x, y - r.y) {
                        s.blend_device_pixel(x, y, p, &c);
                    }
                }
            }
            return;
        }
        let r = fit_rect(self.src.width(), self.src.height(), dst);
        if r.w <= 0 || r.h <= 0 {
            return;
        }
        let Some(img) = self.scaled(r.w as u32, r.h as u32) else {
            return;
        };
        let c = clip.intersect(&r);
        for y in c.y..c.bottom() {
            for x in c.x..c.right() {
                if let Some(p) = img.pixel(x - r.x, y - r.y) {
                    s.blend_pixel(x, y, p, &c);
                }
            }
        }
    }

    /// Ungefährer Speicherbedarf in Bytes (Original und vorgehaltene Größen).
    pub fn bytes(&self) -> usize {
        let c = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        self.src.data().len() + c.iter().map(|(_, s)| s.data().len()).sum::<usize>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(w: u32, h: u32, px: [u8; 4]) -> Surface {
        let mut s = Surface::new(w, h).unwrap();
        for y in 0..h as i32 {
            for x in 0..w as i32 {
                s.set_pixel(x, y, px);
            }
        }
        s
    }

    #[test]
    fn fit_keeps_aspect_and_centers() {
        // 200×100 in 50×50: 50×25, senkrecht mittig
        assert_eq!(
            fit_rect(200, 100, Rect::new(10, 10, 50, 50)),
            Rect::new(10, 22, 50, 25)
        );
        // 100×200 in 50×50: 25×50, waagerecht mittig
        assert_eq!(
            fit_rect(100, 200, Rect::new(0, 0, 50, 50)),
            Rect::new(12, 0, 25, 50)
        );
        // quadratisch: ganze Fläche
        assert_eq!(
            fit_rect(7, 7, Rect::new(0, 0, 30, 30)),
            Rect::new(0, 0, 30, 30)
        );
        // sehr flach: mindestens 1 hoch
        assert_eq!(fit_rect(1000, 1, Rect::new(0, 0, 10, 10)).h, 1);
        assert_eq!(fit_rect(0, 5, Rect::new(0, 0, 10, 10)).w, 0);
    }

    #[test]
    fn solid_color_stays_solid() {
        let px = [10, 200, 90, 255];
        for (w, h) in [(7, 3), (40, 40), (3, 50)] {
            let s = resample(&solid(16, 16, px), w, h).unwrap();
            assert_eq!((s.width(), s.height()), (w, h));
            for p in s.data().as_chunks::<4>().0 {
                assert_eq!(*p, px);
            }
        }
    }

    #[test]
    fn downscale_averages() {
        // Schachbrett schwarz/weiß 8×8 → 2×2 wird mittelgrau (kein Treppeneffekt)
        let mut s = Surface::new(8, 8).unwrap();
        for y in 0..8 {
            for x in 0..8 {
                let v = if (x + y) % 2 == 0 { 255 } else { 0 };
                s.set_pixel(x, y, [v, v, v, 255]);
            }
        }
        let d = resample(&s, 2, 2).unwrap();
        for p in d.data().as_chunks::<4>().0 {
            assert!((120..=135).contains(&p[0]), "{p:?}");
            assert_eq!(p[3], 255);
        }
    }

    #[test]
    fn upscale_is_smooth_and_premultiplied_stays_valid() {
        // links schwarz, rechts weiß (2×1) → 8×1: Übergang ansteigend
        let mut s = Surface::new(2, 1).unwrap();
        s.set_pixel(0, 0, [0, 0, 0, 255]);
        s.set_pixel(1, 0, [255, 255, 255, 255]);
        let d = resample(&s, 8, 1).unwrap();
        let v: Vec<u8> = (0..8).map(|x| d.pixel(x, 0).unwrap()[0]).collect();
        assert!(v.windows(2).all(|w| w[0] <= w[1]), "{v:?}");
        assert_eq!(v[0], 0);
        assert_eq!(v[7], 255);
        assert!(v[3] > 0 && v[3] < 255);
        // halb durchsichtig: Farbe nie über Alpha
        let t = resample(&solid(4, 4, [100, 50, 0, 128]), 9, 9).unwrap();
        for p in t.data().as_chunks::<4>().0 {
            assert!(p[0] <= p[3] && p[1] <= p[3]);
        }
    }

    #[test]
    fn scaled_image_caches_sizes() {
        let img = ScaledImage::new(solid(10, 20, [0, 0, 255, 255]));
        let a = img.scaled(5, 10).unwrap();
        let b = img.scaled(5, 10).unwrap();
        assert!(Arc::ptr_eq(&a, &b));
        for k in 1..=SIZES as u32 + 1 {
            img.scaled(k, k).unwrap();
        }
        let c = img.scaled(5, 10).unwrap();
        assert!(!Arc::ptr_eq(&a, &c), "verdrängt");
        // Einpassen: 10×20 in 40×40 → 20×40 ab x 10
        let mut s = Surface::new(40, 40).unwrap();
        img.draw_fit(&mut s, Rect::new(0, 0, 40, 40), &Rect::new(0, 0, 40, 40));
        assert_eq!(s.pixel(9, 20).unwrap()[3], 0);
        assert_eq!(s.pixel(10, 20).unwrap(), [0, 0, 255, 255]);
        assert_eq!(s.pixel(29, 20).unwrap(), [0, 0, 255, 255]);
        assert_eq!(s.pixel(30, 20).unwrap()[3], 0);
    }
}
