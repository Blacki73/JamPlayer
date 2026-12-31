//! D3 (`ui-scaling.md` §3.2–§3.3, §3.8): Bilder in einen skalierten Puffer zeichnen.
//!
//! Die Quelle hat eine Dichte d (Quellpixel je Skin-Pixel: Variante mit 192 dpi → 2,0), der
//! Puffer den Faktor s. Ziel- und Beschnittrechteck sind logisch und werden nach der
//! Kantenregel umgerechnet. Ist die entstehende Größe gleich der Quellgröße, wird pixelgenau
//! kopiert, sonst gefiltert umgerechnet (Verkleinern mit Flächenmittelung, Vergrößern
//! bilinear, [`crate::resample`]). Ränder (9-Slice) werden mit s / d umgerechnet und gerundet,
//! Ecken als Ganzes skaliert; Kacheln werden zuerst skaliert, dann gekachelt.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::draw::{fit, fit_src};
use crate::{FillMode, ImageView, Rect, Surface, TileAreas};

/// Schlüssel des Zwischenspeichers: Daten (Adresse, Länge), Bildbreite, Ausschnitt,
/// Zielgröße. Die Adresse allein reicht nicht (BUG-141): kurzlebige Bilder (eingefärbte
/// Kopien, Zwischenbilder) geben ihren Speicher frei, und das nächste gleich große Bild
/// bekommt oft dieselbe Adresse. Deshalb hält jeder Eintrag die Quellpixel des Ausschnitts
/// und gilt nur, wenn sie mit dem gezeichneten Bild übereinstimmen.
type Key = (usize, usize, u32, Rect, u32, u32);

/// Eintrag: Quellpixel des Ausschnitts (zeilenweise, dicht), umgerechnetes Ergebnis.
struct Entry {
    source: Arc<Vec<u8>>,
    out: Arc<Vec<u8>>,
}

/// Höchstens so viele Bytes umgerechneter Bilder werden vorgehalten (dann wird geleert).
const CACHE_BYTES: usize = 96 << 20;

#[derive(Default)]
struct Cache {
    map: HashMap<Key, Entry>,
    bytes: usize,
}

static CACHE: Mutex<Option<Cache>> = Mutex::new(None);

/// Zwischenspeicher der umgerechneten Bilder leeren (§3.8: bei einem Wechsel des Faktors
/// oder des Skins).
pub fn clear_scaled_cache() {
    if let Ok(mut c) = CACHE.lock() {
        *c = None;
    }
}

/// Ausschnitt `src` von `img` auf `w`×`h` umgerechnet (BGRA, vormultipliziert).
pub(crate) fn resampled(img: &ImageView<'_>, src: Rect, w: u32, h: u32) -> Option<Arc<Vec<u8>>> {
    let src = src.intersect(&img.bounds());
    if src.is_empty() || w == 0 || h == 0 {
        return None;
    }
    let key = (img.data_ptr(), img.data_len(), img.width(), src, w, h);
    let same = |part: &[u8]| {
        let n = src.w as usize * 4;
        (src.y..src.bottom()).enumerate().all(|(k, y)| {
            let i = img.offset(src.x, y);
            img.raw()[i..i + n] == part[k * n..(k + 1) * n]
        })
    };
    if let Some(v) = CACHE.lock().ok().and_then(|c| {
        c.as_ref()
            .and_then(|c| c.map.get(&key))
            .filter(|e| same(&e.source))
            .map(|e| e.out.clone())
    }) {
        return Some(v);
    }
    let mut part = Vec::with_capacity(src.w as usize * src.h as usize * 4);
    for y in src.y..src.bottom() {
        let i = img.offset(src.x, y);
        part.extend_from_slice(&img.raw()[i..i + src.w as usize * 4]);
    }
    let source = Arc::new(part);
    let out = if (src.w as u32, src.h as u32) == (w, h) {
        source.clone()
    } else {
        let s = Surface::from_data(src.w as u32, src.h as u32, source.to_vec())?;
        Arc::new(crate::resample(&s, w, h)?.data().to_vec())
    };
    if let Ok(mut c) = CACHE.lock() {
        let c = c.get_or_insert_with(Cache::default);
        let size = if Arc::ptr_eq(&source, &out) {
            out.len()
        } else {
            source.len() + out.len()
        };
        if c.bytes + size > CACHE_BYTES {
            c.map.clear();
            c.bytes = 0;
        }
        c.bytes += size;
        if let Some(old) = c.map.insert(
            key,
            Entry {
                source,
                out: out.clone(),
            },
        ) {
            let freed = if Arc::ptr_eq(&old.source, &old.out) {
                old.out.len()
            } else {
                old.source.len() + old.out.len()
            };
            c.bytes = c.bytes.saturating_sub(freed);
        }
    }
    Some(out)
}

/// Länge `v` Quellpixel bei Dichte `d` und Faktor `s` in Gerätepixeln (mindestens 1 bei v > 0).
fn dev_len(v: i32, s: f32, d: f32) -> i32 {
    if v <= 0 {
        return 0;
    }
    ((v as f32 * s / d).round() as i32).max(1)
}

impl Surface {
    /// Gerätepixel `px` (Zeilen der Breite `w`) nach `at` mischen, beschnitten auf `clip`
    /// (Geräte).
    fn blit_device(&mut self, px: &[u8], w: i32, at: Rect, clip: &Rect) {
        let area = at.intersect(clip).intersect(&self.device_bounds());
        if area.is_empty() {
            return;
        }
        // N5 (BUG-085): zeilenweise ohne Prüfungen je Pixel
        let dw = self.width() as usize;
        let n = area.w as usize * 4;
        for y in area.y..area.bottom() {
            let s0 = (((y - at.y) * w) as usize + (area.x - at.x) as usize) * 4;
            let d0 = (y as usize * dw + area.x as usize) * 4;
            crate::blend_row(&mut self.data[d0..d0 + n], &px[s0..s0 + n]);
        }
    }

    /// Ausschnitt `src` nach `dst` (Geräte) nach `mode`; `tile` = Gerätegröße einer Kachel
    /// bzw. des mittig gesetzten Bildes.
    fn piece_device(
        &mut self,
        img: &ImageView<'_>,
        src: Rect,
        dst: Rect,
        mode: FillMode,
        tile: (i32, i32),
        clip: &Rect,
    ) {
        if src.is_empty() || dst.is_empty() {
            return;
        }
        let clip = clip.intersect(&dst);
        if clip.is_empty() {
            return;
        }
        match mode {
            FillMode::Stretch => {
                if let Some(px) = resampled(img, src, dst.w as u32, dst.h as u32) {
                    self.blit_device(&px, dst.w, dst, &clip);
                }
            }
            FillMode::Tile => {
                let (tw, th) = (tile.0.max(1), tile.1.max(1));
                let Some(px) = resampled(img, src, tw as u32, th as u32) else {
                    return;
                };
                let mut y = dst.y;
                while y < clip.bottom() {
                    let mut x = dst.x;
                    if y + th > clip.y {
                        while x < clip.right() {
                            if x + tw > clip.x {
                                self.blit_device(&px, tw, Rect::new(x, y, tw, th), &clip);
                            }
                            x += tw;
                        }
                    }
                    y += th;
                }
            }
            FillMode::Center => {
                let (tw, th) = (tile.0.max(1), tile.1.max(1));
                let Some(px) = resampled(img, src, tw as u32, th as u32) else {
                    return;
                };
                let at = Rect::new(
                    dst.x + (dst.w - tw).div_euclid(2),
                    dst.y + (dst.h - th).div_euclid(2),
                    tw,
                    th,
                );
                self.blit_device(&px, tw, at, &clip);
            }
        }
    }

    /// Wie [`Surface::draw_image`], mit Quelldichte `density` (Quellpixel je Skin-Pixel) und
    /// dem Faktor des Puffers (`ui-scaling.md` §3.2).
    pub fn draw_image_at(
        &mut self,
        img: &ImageView<'_>,
        src: Rect,
        density: f32,
        dst: Rect,
        mode: FillMode,
        clip: &Rect,
    ) {
        if !self.is_scaled() && density == 1.0 {
            self.draw_image(img, src, dst, mode, clip);
            return;
        }
        let src = src.intersect(&img.bounds());
        if src.is_empty() || dst.is_empty() {
            return;
        }
        let s = self.scale();
        let d = self.to_device(dst);
        let c = self.to_device(clip.intersect(&dst));
        let tile = (dev_len(src.w, s, density), dev_len(src.h, s, density));
        self.piece_device(img, src, d, mode, tile, &c);
    }

    /// Wie [`Surface::draw_nine_slice`] mit Quelldichte `density` (§3.3): Randbreiten mit
    /// s / d umgerechnet und gerundet, Ecken als Ganzes skaliert.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_nine_slice_at(
        &mut self,
        img: &ImageView<'_>,
        src: Rect,
        density: f32,
        margins: [i32; 4],
        dst: Rect,
        mode: FillMode,
        clip: &Rect,
    ) {
        if !self.is_scaled() && density == 1.0 {
            self.draw_nine_slice(img, src, margins, dst, mode, clip);
            return;
        }
        let src = src.intersect(&img.bounds());
        if src.is_empty() || dst.is_empty() {
            return;
        }
        let s = self.scale();
        let [l, t, r, b] = margins.map(|m| m.max(0));
        let (l, r) = fit_src(l, r, src.w);
        let (t, b) = fit_src(t, b, src.h);
        let dst = self.to_device(dst);
        let clip = self.to_device(*clip);
        let (dl, dr) = fit(dev_len(l, s, density), dev_len(r, s, density), dst.w);
        let (dt, db) = fit(dev_len(t, s, density), dev_len(b, s, density), dst.h);
        let sx = [src.x, src.x + l, src.right() - r];
        let sw = [l, src.w - l - r, r];
        let sy = [src.y, src.y + t, src.bottom() - b];
        let sh = [t, src.h - t - b, b];
        let dx = [dst.x, dst.x + dl, dst.right() - dr];
        let dw = [dl, dst.w - dl - dr, dr];
        let dy = [dst.y, dst.y + dt, dst.bottom() - db];
        let dh = [dt, dst.h - dt - db, db];
        for row in 0..3 {
            for col in 0..3 {
                let sr = Rect::new(sx[col], sy[row], sw[col], sh[row]);
                let dr = Rect::new(dx[col], dy[row], dw[col], dh[row]);
                let m = if row != 1 && col != 1 {
                    FillMode::Stretch
                } else {
                    mode
                };
                let tile = (dev_len(sw[col], s, density), dev_len(sh[row], s, density));
                self.piece_device(img, sr, dr, m, tile, &clip);
            }
        }
    }

    /// Wie [`Surface::draw_tile_areas`] mit Quelldichte `density`: feste Teile in ihrer
    /// skalierten Länge, der Rest geht an die dehnbaren Bereiche.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_tile_areas_at(
        &mut self,
        img: &ImageView<'_>,
        src: Rect,
        density: f32,
        areas: &TileAreas,
        dst: Rect,
        mode: FillMode,
        clip: &Rect,
    ) {
        if !self.is_scaled() && density == 1.0 {
            self.draw_tile_areas(img, src, areas, dst, mode, clip);
            return;
        }
        let src = src.intersect(&img.bounds());
        if src.is_empty() || dst.is_empty() {
            return;
        }
        let s = self.scale();
        let dst = self.to_device(dst);
        let clip = self.to_device(*clip);
        let (slen, dlen) = if areas.vertical {
            (src.h, dst.h)
        } else {
            (src.w, dst.w)
        };
        let mut a: Vec<(i32, i32)> = areas
            .areas
            .iter()
            .map(|&(p, n)| {
                let p = p.clamp(0, slen);
                (p, n.max(0).min(slen - p))
            })
            .filter(|&(_, n)| n > 0)
            .collect();
        a.sort_unstable();
        if a.len() == 2 && a[1].0 < a[0].0 + a[0].1 {
            let end = a[0].0 + a[0].1;
            a[1] = (end, (a[1].0 + a[1].1 - end).max(0));
            if a[1].1 == 0 {
                a.pop();
            }
        }
        let cross = if areas.vertical { src.w } else { src.h };
        if a.is_empty() {
            let tile = if areas.vertical {
                (dev_len(cross, s, density), dev_len(slen, s, density))
            } else {
                (dev_len(slen, s, density), dev_len(cross, s, density))
            };
            self.piece_device(img, src, dst, mode, tile, &clip);
            return;
        }
        // Segmente: (Quellstart, Quelllänge, dehnbar)
        let mut segs: Vec<(i32, i32, bool)> = Vec::new();
        let mut pos = 0;
        for &(p, n) in &a {
            if p > pos {
                segs.push((pos, p - pos, false));
            }
            segs.push((p, n, true));
            pos = p + n;
        }
        if pos < slen {
            segs.push((pos, slen - pos, false));
        }
        let lens: Vec<i32> = segs
            .iter()
            .map(|&(_, n, _)| dev_len(n, s, density))
            .collect();
        let extra = dlen - lens.iter().sum::<i32>();
        let n_str = segs.iter().filter(|g| g.2).count() as i32;
        let first = if n_str == 2 {
            extra.div_euclid(2)
        } else {
            extra
        };
        let mut seen = 0;
        let mut d = 0;
        for (k, &(s0, sl, stretchable)) in segs.iter().enumerate() {
            let mut dl = lens[k];
            if stretchable {
                dl += if seen == 0 { first } else { extra - first };
                seen += 1;
            }
            let dl = dl.max(0);
            let m = if stretchable { mode } else { FillMode::Stretch };
            let (sr, tr, tile) = if areas.vertical {
                (
                    Rect::new(src.x, src.y + s0, src.w, sl),
                    Rect::new(dst.x, dst.y + d, dst.w, dl),
                    (dst.w, dev_len(sl, s, density)),
                )
            } else {
                (
                    Rect::new(src.x + s0, src.y, sl, src.h),
                    Rect::new(dst.x + d, dst.y, dl, dst.h),
                    (dev_len(sl, s, density), dst.h),
                )
            };
            self.piece_device(img, sr, tr, m, tile, &clip);
            d += dl;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Pargb;

    fn img(w: u32, h: u32, f: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
        let mut v = Vec::new();
        for y in 0..h {
            for x in 0..w {
                v.extend_from_slice(&f(x, y));
            }
        }
        v
    }

    /// §7.3: Bei 130 % schließen drei Flächen von je 7 px ohne Lücke und Überlappung an.
    #[test]
    fn edge_rule_no_gap_no_overlap() {
        let mut s = Surface::new_scaled(21, 7, 130).unwrap();
        assert_eq!((s.width(), s.height()), (27, 9));
        for k in 0..3 {
            s.fill_rect(
                Rect::new(7 * k, 0, 7, 7),
                Pargb([0, 0, 100, 100]),
                &s.bounds(),
            );
        }
        // jedes Gerätepixel genau einmal getroffen: Alpha 100 überall, nirgends gemischt
        for y in 0..9 {
            for x in 0..27 {
                assert_eq!(s.device_pixel(x, y), Some([0, 0, 100, 100]), "{x},{y}");
            }
        }
        let r: Vec<Rect> = (0..3)
            .map(|k| s.to_device(Rect::new(7 * k, 0, 7, 7)))
            .collect();
        assert_eq!(r[0].right(), r[1].x);
        assert_eq!(r[1].right(), r[2].x);
        assert_eq!(r[2].right(), 27);
    }

    /// §7.2: Variante mit Dichte 2 bei 200 % pixelgleich; bei 150 % auf 0,75 verkleinert.
    #[test]
    fn variant_copied_or_resampled() {
        let data = img(8, 8, |x, y| [(x * 30) as u8, (y * 30) as u8, 0, 255]);
        let v = ImageView::new(8, 8, &data).unwrap();
        let mut s = Surface::new_scaled(4, 4, 200).unwrap();
        s.draw_image_at(
            &v,
            v.bounds(),
            2.0,
            Rect::new(0, 0, 4, 4),
            FillMode::Stretch,
            &s.bounds(),
        );
        assert_eq!(s.data(), &data[..], "200 %: pixelgleich");
        let mut s = Surface::new_scaled(4, 4, 150).unwrap();
        s.draw_image_at(
            &v,
            v.bounds(),
            2.0,
            Rect::new(0, 0, 4, 4),
            FillMode::Stretch,
            &s.bounds(),
        );
        let want = crate::resample(&Surface::from_data(8, 8, data.clone()).unwrap(), 6, 6).unwrap();
        assert_eq!(s.data(), want.data(), "150 %: 0,75");
    }

    /// BUG-141: Zwei verschiedene Bilder gleicher Größe nacheinander im selben Speicher
    /// (wie kurzlebige eingefärbte Kopien) – jedes wird mit seinen eigenen Pixeln gezeichnet,
    /// nicht mit dem Ergebnis des vorigen aus dem Zwischenspeicher.
    #[test]
    fn reused_buffer_is_not_served_from_cache() {
        let mut buf = img(4, 4, |_, _| [0, 0, 200, 255]);
        let draw = |buf: &[u8]| {
            let v = ImageView::new(4, 4, buf).unwrap();
            let mut s = Surface::new_scaled(4, 4, 130).unwrap();
            s.draw_image_at(
                &v,
                v.bounds(),
                1.0,
                Rect::new(0, 0, 4, 4),
                FillMode::Stretch,
                &s.bounds(),
            );
            s.device_pixel(2, 2)
        };
        assert_eq!(draw(&buf), Some([0, 0, 200, 255]));
        // gleiche Adresse, gleiche Länge, anderer Inhalt
        for px in buf.as_chunks_mut::<4>().0 {
            px.copy_from_slice(&[0, 150, 0, 255]);
        }
        assert_eq!(draw(&buf), Some([0, 150, 0, 255]), "neuer Inhalt");
        // unverändert: wieder aus dem Zwischenspeicher, gleiches Ergebnis
        assert_eq!(draw(&buf), Some([0, 150, 0, 255]));
    }

    /// Ohne Faktor und mit Dichte 1 unverändert wie bisher.
    #[test]
    fn unscaled_unchanged() {
        let data = img(3, 3, |x, y| [(x * 80) as u8, (y * 80) as u8, 0, 255]);
        let v = ImageView::new(3, 3, &data).unwrap();
        let mut a = Surface::new(10, 10).unwrap();
        let mut b = Surface::new(10, 10).unwrap();
        let clip = a.bounds();
        a.draw_nine_slice(
            &v,
            v.bounds(),
            [1; 4],
            Rect::new(1, 1, 8, 6),
            FillMode::Tile,
            &clip,
        );
        b.draw_nine_slice_at(
            &v,
            v.bounds(),
            1.0,
            [1; 4],
            Rect::new(1, 1, 8, 6),
            FillMode::Tile,
            &clip,
        );
        assert_eq!(a, b);
    }

    /// 9-Slice bei 200 %: Ecken doppelt so groß, Ränder 2 Gerätepixel.
    #[test]
    fn nine_slice_scaled_margins() {
        // 3×3: Ecken rot, Rest grün
        let data = img(3, 3, |x, y| {
            if x != 1 && y != 1 {
                [0, 0, 255, 255]
            } else {
                [0, 255, 0, 255]
            }
        });
        let v = ImageView::new(3, 3, &data).unwrap();
        let mut s = Surface::new_scaled(6, 6, 200).unwrap();
        let clip = s.bounds();
        s.draw_nine_slice_at(
            &v,
            v.bounds(),
            1.0,
            [1; 4],
            Rect::new(0, 0, 6, 6),
            FillMode::Stretch,
            &clip,
        );
        assert_eq!(s.device_pixel(1, 1), Some([0, 0, 255, 255]), "Ecke 2×2");
        assert_eq!(s.device_pixel(2, 2), Some([0, 255, 0, 255]));
        assert_eq!(s.device_pixel(10, 10), Some([0, 0, 255, 255]));
    }
}
