//! `docs/spec/skin-image-formats.md` v1.6 §4.2: Kachelbereiche D ohne `draw` Bit 2, wenn alle
//! Ränder A 0 sind (Testfall 11, BUG-004); v1.9 §3: gleiche Zeilen/Spalten, Streckmodus 2 mit Rändern A mittig (Testfall 12).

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

/// ACLIMG32 w×h mit Streckmodus 2 („Center“) und Rändern A; Pixel (x, y) = `col(code(x, y))`.
fn center_image(w: u32, h: u32, code: impl Fn(u32, u32) -> u32, margins: Margins) -> SkinImage {
    let mut data = Vec::new();
    for y in 0..h {
        for x in 0..w {
            data.extend_from_slice(&col(code(x, y)));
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

const ONES: Margins = Margins {
    left: 1,
    top: 1,
    right: 1,
    bottom: 1,
};

/// Farbcode je Zielpixel einer w×h-Ausgabe; `None` = nichts gezeichnet.
fn drawn_codes(img: &SkinImage, w: usize, h: usize) -> Vec<Vec<Option<u32>>> {
    let mut s = Surface::new(w as u32, h as u32).unwrap();
    let r = Rect::new(0, 0, w as i32, h as i32);
    draw_skin_image(&mut s, img, 0, r, &r);
    let d = s.data();
    (0..h)
        .map(|y| {
            (0..w)
                .map(|x| {
                    let i = (y * w + x) * 4;
                    let p = [d[i], d[i + 1], d[i + 2], d[i + 3]];
                    (0..16).find(|&c| col(c) == p)
                })
                .collect()
        })
        .collect()
}

/// Testfall 12 (v1.9 §3, ersetzt v1.7): Streckmodus 2 mit Rändern A und unterschiedlichen
/// Zeilen bleibt mittig wie ohne Ränder.
#[test]
fn case12_center_with_margins_stays_centered() {
    for margins in [ONES, Margins::default()] {
        let img = center_image(4, 4, |x, y| x + 4 * y, margins);
        let got = drawn_codes(&img, 8, 8);
        for (y, row) in got.iter().enumerate() {
            for (x, c) in row.iter().enumerate() {
                let inside = (2..6).contains(&x) && (2..6).contains(&y);
                let want = inside.then(|| (x as u32 - 2) + 4 * (y as u32 - 2));
                assert_eq!(*c, want, "({x},{y}) {margins:?}");
            }
        }
    }
}

/// Testfall 12, zweiter Teil: 4×3 mit drei gleichen Zeilen → alle 10 Zeilen einer 4×10-Ausgabe
/// gleich der Bildzeile (auch mit Streckmodus 2 und Rändern A).
#[test]
fn case12_equal_rows_fill_height() {
    let img = center_image(4, 3, |x, _| x, ONES);
    let got = drawn_codes(&img, 4, 10);
    for (y, row) in got.iter().enumerate() {
        let want: Vec<Option<u32>> = (0..4).map(Some).collect();
        assert_eq!(*row, want, "Zeile {y}");
    }
}

/// Testfall 12, dritter Teil: 3×4 mit drei gleichen Spalten → alle 10 Spalten einer
/// 10×4-Ausgabe gleich der Bildspalte.
#[test]
fn case12_equal_columns_fill_width() {
    let img = center_image(3, 4, |_, y| y, ONES);
    let got = drawn_codes(&img, 10, 4);
    for (y, row) in got.iter().enumerate() {
        assert!(
            row.iter().all(|&c| c == Some(y as u32)),
            "Zeile {y}: {row:?}"
        );
    }
}

/// Gleiche Zeilen in einer breiteren Ausgabe mit Rändern A: senkrecht gefüllt, waagerecht
/// mittig (Streckmodus 2 gilt in der anderen Richtung weiter). BUG-130 (v1.11): vorher ohne
/// Ränder geprüft – ohne Ränder füllt Center nicht mehr (siehe unten).
#[test]
fn equal_rows_other_direction_keeps_mode() {
    let wmp = Margins {
        left: 0,
        top: 2,
        right: 0,
        bottom: 2,
    };
    let img = center_image(4, 3, |x, _| x, wmp);
    let got = drawn_codes(&img, 8, 6);
    for row in &got {
        let want: Vec<Option<u32>> = (0..8)
            .map(|x| (2..6).contains(&x).then(|| x as u32 - 2))
            .collect();
        assert_eq!(*row, want);
    }
}

/// BUG-130 (`skin-image-formats.md` v1.11, Charm): Streckmodus Center **ohne** Ränder – ein
/// Einzelbild 13×3 mit lauter gleichen Zeilen in einem 34×34-Knopf bleibt ein kleiner Strich
/// in der Mitte (vorher ein 13×34-Balken). Mit Rändern A = 0,2,0,2 (WMP11Beta) füllt es
/// weiter die Höhe.
#[test]
fn center_without_margins_keeps_equal_rows_small() {
    let img = center_image(13, 3, |_, _| 5, Margins::default());
    // einfarbig wäre eine Fläche (§4.5) – daher zwei Farben je Zeile
    let img = {
        let mut data = Vec::new();
        for _y in 0..3 {
            for x in 0..13u32 {
                data.extend_from_slice(&col(if x < 6 { 5 } else { 6 }));
            }
        }
        let mut i = img;
        if let Some(p) = i.pixels.as_mut() {
            p.data = data;
        }
        i
    };
    let got = drawn_codes(&img, 34, 34);
    let rows: Vec<usize> = (0..34)
        .filter(|&y| got[y].iter().any(Option::is_some))
        .collect();
    assert_eq!(rows, (15..18).collect::<Vec<_>>(), "Strich in der Mitte");
    let cols: Vec<usize> = (0..34).filter(|&x| got[16][x].is_some()).collect();
    assert_eq!(cols, (10..23).collect::<Vec<_>>());
    // WMP11Beta: Ränder 0,2,0,2 → füllt die Höhe
    let mut wmp = img.clone();
    if let Some(l) = wmp.layout.as_mut() {
        l.margins = Margins {
            left: 0,
            top: 2,
            right: 0,
            bottom: 2,
        };
    }
    let got = drawn_codes(&wmp, 34, 34);
    assert!((0..34).all(|y| got[y][16].is_some()), "füllt die Höhe");
}

/// Testfall 13 (v1.8 §3): Ränder breiter als das Bild werden anteilig gekürzt. 10×1 mit
/// A = (6, 0, 6, 0) auf 20×1: L' = 4, R' = 5, Bildspalte 4 gestreckt auf x 4…14, keine Lücke.
#[test]
fn case13_margins_wider_than_image() {
    let data: Vec<u8> = (0..10).flat_map(col).collect();
    let img = SkinImage {
        source: ImageFormat::Aclimg32,
        version: 1,
        pixels: Some(Pixels {
            format: Pixels::detect_format(&data),
            width: 10,
            height: 1,
            data,
            compressed: true,
        }),
        layout: Some(Layout {
            orientation: Orientation::Horizontal,
            frame_count: 1,
            margins: Margins {
                left: 6,
                top: 0,
                right: 6,
                bottom: 0,
            },
            ..Layout::default()
        }),
        draw: Some(Draw {
            flags: DrawFlags(3),
            stretch: StretchMode::Stretch,
        }),
        fram: None,
        ifam: None,
        xdpi: Some(96),
        legacy: None,
        extra_chunks: Vec::new(),
        chunk_order: Vec::new(),
    };
    let img = read_image(&write_aclimg32(&img).unwrap()).unwrap();
    let mut s = Surface::new(20, 1).unwrap();
    let r = Rect::new(0, 0, 20, 1);
    draw_skin_image(&mut s, &img, 0, r, &r);
    let d = s.data();
    let src: Vec<Option<u32>> = (0..20)
        .map(|x| {
            let p = [d[4 * x], d[4 * x + 1], d[4 * x + 2], d[4 * x + 3]];
            (0..10).find(|&c| col(c) == p)
        })
        .collect();
    let expected: Vec<Option<u32>> = (0..20u32)
        .map(|x| {
            Some(match x {
                0..=3 => x,
                4..=14 => 4,
                _ => x - 10,
            })
        })
        .collect();
    assert_eq!(src, expected);
}
