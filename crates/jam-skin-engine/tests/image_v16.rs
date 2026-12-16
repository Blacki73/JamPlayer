//! `docs/spec/skin-image-formats.md` v1.6 §4.2: Kachelbereiche D ohne `draw` Bit 2, wenn alle
//! Ränder A 0 sind (Testfall 11, BUG-004); v1.7 §3: Streckmodus 2 mit Rändern A (Testfall 12).

use jam_render::{Rect, Surface};
use jam_skin_engine::draw_skin_image;
use jam_skin_format::image::{
    read_image, write_aclimg32, Draw, DrawFlags, ImageFormat, Layout, Margins, Orientation, Pixels,
    SkinImage, StretchMode, TileArea, TileDirection,
};

/// Farbe der Bildspalte `c` (BGRA, deckend, je Spalte verschieden).
fn col(c: u32) -> [u8; 4] {
    [(c * 6) as u8, (255 - c * 6) as u8, (c * 3 + 7) as u8, 255]
}

/// ACLIMG32 40×4, `draw` Flags 1, D = (10, 5), (15, 5), C = 0, Ränder A wie angegeben.
fn image(margins: Margins) -> SkinImage {
    let (w, h) = (40u32, 4u32);
    let mut data = Vec::new();
    for _ in 0..h {
        for x in 0..w {
            data.extend_from_slice(&col(x));
        }
    }
    let img = SkinImage {
        source: ImageFormat::Aclimg32,
        version: 1,
        pixels: Some(Pixels {
            format: Pixels::detect_format(&data),
            width: w,
            height: h,
            data,
            compressed: true,
        }),
        layout: Some(Layout {
            orientation: Orientation::Horizontal,
            frame_count: 1,
            margins,
            tile_direction: TileDirection::Horizontal,
            tile_areas: [
                TileArea {
                    position: 10,
                    length: 5,
                },
                TileArea {
                    position: 15,
                    length: 5,
                },
            ],
            ..Layout::default()
        }),
        draw: Some(Draw {
            flags: DrawFlags(1),
            stretch: StretchMode::Stretch,
        }),
        fram: None,
        ifam: None,
        xdpi: Some(96),
        legacy: None,
        extra_chunks: Vec::new(),
        chunk_order: Vec::new(),
    };
    // über Schreiben und Lesen, wie aus einem Skin
    read_image(&write_aclimg32(&img).unwrap()).unwrap()
}

/// Bildspalte, aus der Zielspalte `x` stammt (Zeile 1).
fn source_columns(img: &SkinImage) -> Vec<u32> {
    let mut s = Surface::new(60, 4).unwrap();
    let r = Rect::new(0, 0, 60, 4);
    draw_skin_image(&mut s, img, 0, r, &r);
    let d = s.data();
    (0..60)
        .map(|x| {
            let i = (60 + x) * 4;
            let p = [d[i], d[i + 1], d[i + 2], d[i + 3]];
            (0..40).find(|&c| col(c) == p).expect("Spalte des Bilds")
        })
        .collect()
}

/// Testfall 11: D gilt ohne Bit 2, wenn A = 0. Die Bereiche teilen sich den Zuwachs von
/// 20 Pixeln wie bisher hälftig (Streckmodus 0 = strecken): Spalten 0…9 und die letzten 20
/// Spalten (Bildspalten 20…39) 1:1, dazwischen nur Bildspalten 10…19 (Testfall 11 nach
/// Antwort 63 a).
#[test]
fn case11_tile_areas_without_bit2() {
    let img = image(Margins::default());
    assert!(!img.draw_flags().tile_areas());
    assert!(img.uses_tile_areas());
    let src = source_columns(&img);
    for (x, &c) in src.iter().enumerate().take(10) {
        assert_eq!(c, x as u32, "Spalte {x}");
    }
    for (x, &c) in src.iter().enumerate().skip(40) {
        assert_eq!(c, x as u32 - 20, "Spalte {x}: {src:?}");
    }
    for (x, &c) in src.iter().enumerate().take(40).skip(10) {
        assert!((10..20).contains(&c), "Spalte {x}: {c}");
    }
    // Bereich 1 (10…14) und Bereich 2 (15…19) je auf 15 Pixel
    assert!(src[10..25].iter().all(|c| (10..15).contains(c)), "{src:?}");
    assert!(src[25..40].iter().all(|c| (15..20).contains(c)), "{src:?}");
}

/// Testfall 11, zweiter Teil: mit Rändern A = (1, 0, 1, 0) gilt 9-Slice, nicht D.
#[test]
fn case11_margins_win_over_tile_areas() {
    let img = image(Margins {
        left: 1,
        top: 0,
        right: 1,
        bottom: 0,
    });
    assert!(!img.uses_tile_areas());
    let src = source_columns(&img);
    assert_eq!((src[0], src[59]), (0, 39));
    // Mitte gestreckt: monoton, über alle Spalten 1…38 verteilt
    assert!(src.windows(2).all(|w| w[0] <= w[1]), "{src:?}");
    assert!(src[1..59].iter().any(|&c| c >= 30), "{src:?}");
}

/// D ohne Länge (beide Bereiche 0) und ohne Bit 2: weiterhin gestreckt.
#[test]
fn empty_tile_areas_stretch() {
    let mut img = image(Margins::default());
    if let Some(l) = &mut img.layout {
        l.tile_areas = [TileArea::default(); 2];
    }
    assert!(!img.uses_tile_areas());
}

/// ACLIMG32 4×4 mit Streckmodus 2 („Center“) und Rändern A; Pixel (x, y) = `col(x + 4·y)`.
fn center_image(margins: Margins) -> SkinImage {
    let mut data = Vec::new();
    for y in 0..4 {
        for x in 0..4 {
            data.extend_from_slice(&col(x + 4 * y));
        }
    }
    let img = SkinImage {
        source: ImageFormat::Aclimg32,
        version: 1,
        pixels: Some(Pixels {
            format: Pixels::detect_format(&data),
            width: 4,
            height: 4,
            data,
            compressed: true,
        }),
        layout: Some(Layout {
            orientation: Orientation::Horizontal,
            frame_count: 1,
            margins,
            ..Layout::default()
        }),
        draw: Some(Draw {
            flags: DrawFlags(3),
            stretch: StretchMode::Center,
        }),
        fram: None,
        ifam: None,
        xdpi: Some(96),
        legacy: None,
        extra_chunks: Vec::new(),
        chunk_order: Vec::new(),
    };
    read_image(&write_aclimg32(&img).unwrap()).unwrap()
}

/// Quellpixel (x, y) je Zielpixel einer 8×8-Ausgabe; `None` = nichts gezeichnet.
fn source_pixels(img: &SkinImage) -> Vec<Vec<Option<(u32, u32)>>> {
    let mut s = Surface::new(8, 8).unwrap();
    let r = Rect::new(0, 0, 8, 8);
    draw_skin_image(&mut s, img, 0, r, &r);
    let d = s.data();
    (0..8)
        .map(|y| {
            (0..8)
                .map(|x| {
                    let i = (y * 8 + x) * 4;
                    let p = [d[i], d[i + 1], d[i + 2], d[i + 3]];
                    (0..16).find(|&c| col(c) == p).map(|c| (c % 4, c / 4))
                })
                .collect()
        })
        .collect()
}

/// Testfall 12 (v1.7 §3): Streckmodus 2 mit Rändern A → 9-Slice gestreckt, Ecken 1:1.
#[test]
fn case12_center_with_margins_is_nine_slice() {
    let img = center_image(Margins {
        left: 1,
        top: 1,
        right: 1,
        bottom: 1,
    });
    let src = source_pixels(&img);
    // Mitte 1…6 aus Bildspalten/-zeilen 1…2 gestreckt: 1–3 → 1, 4–6 → 2
    let map = |v: usize| match v {
        0 => 0,
        7 => 3,
        1..=3 => 1,
        _ => 2,
    };
    for (y, row) in src.iter().enumerate() {
        for (x, p) in row.iter().enumerate() {
            assert_eq!(*p, Some((map(x), map(y))), "({x},{y})");
        }
    }
}

/// Streckmodus 2 ohne Ränder bleibt mittig (4×4 in der Mitte von 8×8).
#[test]
fn center_without_margins_stays_centered() {
    let src = source_pixels(&center_image(Margins::default()));
    assert_eq!(src[0][0], None);
    assert_eq!(src[2][2], Some((0, 0)));
    assert_eq!(src[5][5], Some((3, 3)));
    assert_eq!(src[6][6], None);
}
