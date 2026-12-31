//! Bilder in Rechtecke zeichnen (`skin-layout.md` §4.2).

use crate::{Rect, Surface};

/// Lesende Sicht auf ein Bild (BGRA, vormultipliziert, Zeilen von oben).
#[derive(Debug, Clone, Copy)]
pub struct ImageView<'a> {
    width: u32,
    height: u32,
    data: &'a [u8],
}

impl<'a> ImageView<'a> {
    /// Neue Sicht; `None`, wenn die Datenlänge nicht Breite·Höhe·4 ist.
    pub fn new(width: u32, height: u32, data: &'a [u8]) -> Option<Self> {
        let n = u64::from(width) * u64::from(height) * 4;
        (n == data.len() as u64).then_some(ImageView {
            width,
            height,
            data,
        })
    }

    /// Ganzes Bild als Rechteck.
    pub fn bounds(&self) -> Rect {
        Rect::new(0, 0, self.width as i32, self.height as i32)
    }

    pub(crate) fn data_ptr(&self) -> usize {
        self.data.as_ptr() as usize
    }

    pub(crate) fn width(&self) -> u32 {
        self.width
    }

    pub(crate) fn data_len(&self) -> usize {
        self.data.len()
    }

    pub(crate) fn raw(&self) -> &[u8] {
        self.data
    }

    /// Byte-Index von Pixel (x, y) (innerhalb).
    pub(crate) fn offset(&self, x: i32, y: i32) -> usize {
        (y as usize * self.width as usize + x as usize) * 4
    }
}

impl Surface {
    /// Sicht auf diesen Puffer als Bild.
    pub fn as_image(&self) -> ImageView<'_> {
        ImageView {
            width: self.width(),
            height: self.height(),
            data: self.data(),
        }
    }
}

/// Streckmodus (`draw` Byte 4, `skin-image-formats.md` §4.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum FillMode {
    /// 0: strecken (nächster Nachbar, Abtastung in Pixelmitte).
    #[default]
    Stretch,
    /// 1: kacheln ab der linken oberen Ecke.
    Tile,
    /// 2: unverändert mittig.
    Center,
}

/// Zwei dehnbare Bereiche entlang einer Achse („Tile Areas“, `layt` C/D).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct TileAreas {
    /// `false` = waagerecht (C = 0), `true` = senkrecht (C = 1).
    pub vertical: bool,
    /// Zwei Bereiche (Position, Länge) in Pixeln, bezogen auf das Einzelbild.
    pub areas: [(i32, i32); 2],
}

/// Teilt `total` im Verhältnis `part / sum` (abgerundet).
fn scaled(part: i32, sum: i32, total: i32) -> i32 {
    if sum <= 0 {
        return 0;
    }
    (i64::from(part) * i64::from(total) / i64::from(sum)) as i32
}

impl Surface {
    /// Zeichnet den Ausschnitt `src` des Bildes nach `dst` („source over“), beschnitten auf
    /// `clip` und `dst`.
    pub fn draw_image(
        &mut self,
        img: &ImageView<'_>,
        src: Rect,
        dst: Rect,
        mode: FillMode,
        clip: &Rect,
    ) {
        if self.is_scaled() {
            self.draw_image_at(img, src, 1.0, dst, mode, clip);
            return;
        }
        let src = src.intersect(&img.bounds());
        if src.is_empty() || dst.is_empty() {
            return;
        }
        let area = dst.intersect(clip).intersect(&self.bounds());
        if area.is_empty() {
            return;
        }
        let (ox, oy) = (
            dst.x + (dst.w - src.w).div_euclid(2),
            dst.y + (dst.h - src.h).div_euclid(2),
        );
        // N5 (BUG-085): Quellspalten einmal je Aufruf, Zeilen ohne Prüfungen je Pixel
        let cols: Vec<Option<usize>> = (area.x..area.right())
            .map(|x| {
                let dx = x - dst.x;
                let sx = match mode {
                    FillMode::Stretch => {
                        src.x
                            + ((2 * i64::from(dx) + 1) * i64::from(src.w) / (2 * i64::from(dst.w)))
                                as i32
                    }
                    FillMode::Tile => src.x + dx.rem_euclid(src.w),
                    FillMode::Center => {
                        let s = x - ox;
                        if s < 0 || s >= src.w {
                            return None;
                        }
                        src.x + s
                    }
                };
                Some(sx as usize)
            })
            .collect();
        let (iw, dw) = (img.width as usize, self.width() as usize);
        for y in area.y..area.bottom() {
            let dy = y - dst.y;
            let sy = match mode {
                FillMode::Stretch => {
                    src.y
                        + ((2 * i64::from(dy) + 1) * i64::from(src.h) / (2 * i64::from(dst.h)))
                            as i32
                }
                FillMode::Tile => src.y + dy.rem_euclid(src.h),
                FillMode::Center => {
                    let s = y - oy;
                    if s < 0 || s >= src.h {
                        continue;
                    }
                    src.y + s
                }
            };
            let srow = sy as usize * iw;
            let d0 = (y as usize * dw + area.x as usize) * 4;
            let drow = &mut self.data[d0..d0 + area.w as usize * 4];
            for (d, sx) in drow.as_chunks_mut::<4>().0.iter_mut().zip(&cols) {
                let Some(sx) = sx else {
                    continue;
                };
                let i = (srow + sx) * 4;
                let s = [
                    img.data[i],
                    img.data[i + 1],
                    img.data[i + 2],
                    img.data[i + 3],
                ];
                if s[3] == 255 {
                    *d = s;
                } else if s != [0; 4] {
                    *d = crate::blend_over(*d, s);
                }
            }
        }
    }

    /// 9-Slice (`skin-layout.md` §4.2): Ecken unverändert, Kanten in einer, Mitte in beiden
    /// Richtungen nach `mode`. `margins` = (links, oben, rechts, unten). Ist `dst` kleiner als
    /// die Summe der Ränder, werden die Ränder anteilig gekürzt.
    pub fn draw_nine_slice(
        &mut self,
        img: &ImageView<'_>,
        src: Rect,
        margins: [i32; 4],
        dst: Rect,
        mode: FillMode,
        clip: &Rect,
    ) {
        if self.is_scaled() {
            self.draw_nine_slice_at(img, src, 1.0, margins, dst, mode, clip);
            return;
        }
        let src = src.intersect(&img.bounds());
        if src.is_empty() || dst.is_empty() {
            return;
        }
        let [l, t, r, b] = margins.map(|m| m.max(0));
        // Ränder auf das Quellbild begrenzen (`skin-image-formats.md` §3 v1.8)
        let (l, r) = fit_src(l, r, src.w);
        let (t, b) = fit_src(t, b, src.h);
        // Ränder im Ziel ggf. anteilig kürzen
        let (dl, dr) = fit(l, r, dst.w);
        let (dt, db) = fit(t, b, dst.h);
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
                let s = Rect::new(sx[col], sy[row], sw[col], sh[row]);
                let d = Rect::new(dx[col], dy[row], dw[col], dh[row]);
                let m = if row != 1 && col != 1 {
                    FillMode::Stretch
                } else {
                    mode
                };
                self.draw_image(img, s, d, m, clip);
            }
        }
    }

    /// „Tile Areas“ (`skin-layout.md` §4.2, [UNBESTÄTIGT]): Entlang der Richtung werden nur die
    /// zwei Bereiche gedehnt (bzw. nach `mode` gefüllt); die Teile dazwischen bleiben in
    /// Originalgröße. Der Platzunterschied wird zu gleichen Teilen auf die Bereiche mit Länge > 0
    /// verteilt (der zweite erhält den Rest). Quer zur Richtung wird gestreckt. Ohne gültigen
    /// Bereich wird das ganze Bild nach `mode` gezeichnet.
    pub fn draw_tile_areas(
        &mut self,
        img: &ImageView<'_>,
        src: Rect,
        areas: &TileAreas,
        dst: Rect,
        mode: FillMode,
        clip: &Rect,
    ) {
        if self.is_scaled() {
            self.draw_tile_areas_at(img, src, 1.0, areas, dst, mode, clip);
            return;
        }
        let src = src.intersect(&img.bounds());
        if src.is_empty() || dst.is_empty() {
            return;
        }
        let (slen, dlen) = if areas.vertical {
            (src.h, dst.h)
        } else {
            (src.w, dst.w)
        };
        // Bereiche auf das Einzelbild begrenzen, sortieren, Überlappungen entfernen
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
        if a.is_empty() {
            self.draw_image(img, src, dst, mode, clip);
            return;
        }
        let extra = dlen - slen;
        let shares: Vec<i32> = if a.len() == 2 {
            let first = extra.div_euclid(2);
            vec![first, extra - first]
        } else {
            vec![extra]
        };
        // Segmente: (Quellstart, Quelllänge, Ziellänge, dehnbar)
        let mut segs: Vec<(i32, i32, i32, bool)> = Vec::new();
        let mut pos = 0;
        for (i, &(p, n)) in a.iter().enumerate() {
            if p > pos {
                segs.push((pos, p - pos, p - pos, false));
            }
            segs.push((p, n, (n + shares[i]).max(0), true));
            pos = p + n;
        }
        if pos < slen {
            segs.push((pos, slen - pos, slen - pos, false));
        }
        let mut d = 0;
        for (s0, sl, dl, stretchable) in segs {
            let m = if stretchable { mode } else { FillMode::Stretch };
            let (s, t) = if areas.vertical {
                (
                    Rect::new(src.x, src.y + s0, src.w, sl),
                    Rect::new(dst.x, dst.y + d, dst.w, dl),
                )
            } else {
                (
                    Rect::new(src.x + s0, src.y, sl, src.h),
                    Rect::new(dst.x + d, dst.y, dl, dst.h),
                )
            };
            // feste Teile quer zur Richtung strecken
            self.draw_image(img, s, t, m, clip);
            d += dl;
        }
    }
}

/// Zwei Randbreiten so kürzen, dass ihre Summe höchstens `total` ist (anteilig).
/// Ränder im Quellbild (`skin-image-formats.md` §3 v1.8): Ist a + b ≥ Länge, werden beide
/// anteilig gekürzt, a' = ⌊a·(Länge − 1)/(a + b)⌋, b' = Länge − 1 − a'; eine Mittelspalte bzw.
/// -zeile bleibt übrig.
pub(crate) fn fit_src(a: i32, b: i32, total: i32) -> (i32, i32) {
    let total = total.max(0);
    if a + b < total || a + b == 0 || total == 0 {
        return (a.min(total), b.min(total));
    }
    let na = scaled(a, a + b, total - 1);
    (na, total - 1 - na)
}

pub(crate) fn fit(a: i32, b: i32, total: i32) -> (i32, i32) {
    let total = total.max(0);
    if a + b <= total {
        return (a, b);
    }
    let na = scaled(a, a + b, total);
    (na, total - na)
}
