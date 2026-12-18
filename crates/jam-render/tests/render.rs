//! Tests für jam-render (`docs/spec/skin-layout.md` Testfälle 3 und 4, dazu Streckmodi,
//! Tile Areas, Beschneiden, PNG und Vergleich). Alle Daten synthetisch.

use jam_render::{
    blend_over, compare, decode_png, encode_png, FillMode, ImageView, Pargb, Rect, Surface,
    TileAreas,
};

/// Bild, dessen Pixel ihre Koordinaten kodieren (deckend): B = x, G = y, R = 7.
fn coded(w: u32, h: u32) -> Vec<u8> {
    let mut v = Vec::new();
    for y in 0..h {
        for x in 0..w {
            v.extend_from_slice(&[x as u8, y as u8, 7, 255]);
        }
    }
    v
}

/// Quellkoordinate eines gezeichneten Pixels.
fn src_of(s: &Surface, x: i32, y: i32) -> (i32, i32) {
    let p = s.pixel(x, y).unwrap();
    assert_eq!(p[3], 255, "Pixel ({x},{y}) leer");
    (i32::from(p[0]), i32::from(p[1]))
}

/// Testfall 4: halbtransparentes Rot über Blau.
#[test]
fn pargb_blend() {
    let red = Pargb::from_argb(0x80FF_0000);
    assert_eq!(red.0, [0, 0, 128, 128]);
    let blue = Pargb::from_argb(0xFF00_00FF);
    assert_eq!(blend_over(blue.0, red.0), [127, 0, 128, 255]);
    let mut s = Surface::new(2, 1).unwrap();
    s.clear(blue);
    s.fill_rect(Rect::new(0, 0, 1, 1), red, &s.bounds());
    assert_eq!(s.pixel(0, 0), Some([127, 0, 128, 255]));
    assert_eq!(s.pixel(1, 0), Some(blue.0));
    // deckend ersetzt, ganz durchsichtig lässt stehen
    assert_eq!(blend_over([1, 2, 3, 4], [9, 9, 9, 255]), [9, 9, 9, 255]);
    assert_eq!(blend_over([1, 2, 3, 4], [0, 0, 0, 0]), [1, 2, 3, 4]);
    // RGBA-Umwandlung hin und zurück (deckend verlustfrei)
    let rgba = s.to_rgba();
    assert_eq!(&rgba[4..8], &[0, 0, 255, 255]);
}

/// Streckmodi 0/1/2 ohne Ränder.
#[test]
fn fill_modes() {
    let px = coded(4, 2);
    let img = ImageView::new(4, 2, &px).unwrap();
    // Strecken 4×2 → 8×4: jeder Quellpixel wird 2×2
    let mut s = Surface::new(8, 4).unwrap();
    s.draw_image(
        &img,
        img.bounds(),
        s.bounds(),
        FillMode::Stretch,
        &s.bounds(),
    );
    for y in 0..4 {
        for x in 0..8 {
            assert_eq!(src_of(&s, x, y), (x / 2, y / 2));
        }
    }
    // Kacheln ab links oben
    let mut s = Surface::new(10, 5).unwrap();
    s.draw_image(
        &img,
        img.bounds(),
        Rect::new(1, 1, 9, 4),
        FillMode::Tile,
        &s.bounds(),
    );
    assert_eq!(s.pixel(0, 0), Some([0; 4]));
    for y in 1..5 {
        for x in 1..10 {
            assert_eq!(src_of(&s, x, y), ((x - 1) % 4, (y - 1) % 2));
        }
    }
    // Mittig, unverändert
    let mut s = Surface::new(9, 6).unwrap();
    s.draw_image(
        &img,
        img.bounds(),
        s.bounds(),
        FillMode::Center,
        &s.bounds(),
    );
    assert_eq!(src_of(&s, 2, 2), (0, 0));
    assert_eq!(src_of(&s, 5, 3), (3, 1));
    assert_eq!(s.pixel(1, 2).unwrap()[3], 0);
    assert_eq!(s.pixel(6, 2).unwrap()[3], 0);
    // Mittig, Ziel kleiner als Bild: Ausschnitt aus der Mitte
    let mut s = Surface::new(2, 2).unwrap();
    s.draw_image(
        &img,
        img.bounds(),
        s.bounds(),
        FillMode::Center,
        &s.bounds(),
    );
    assert_eq!(src_of(&s, 0, 0), (1, 0));
    // Verkleinern 4×2 → 2×1: Abtastung in Pixelmitte
    let mut s = Surface::new(2, 1).unwrap();
    s.draw_image(
        &img,
        img.bounds(),
        s.bounds(),
        FillMode::Stretch,
        &s.bounds(),
    );
    assert_eq!(src_of(&s, 0, 0), (1, 1));
    assert_eq!(src_of(&s, 1, 0), (3, 1));
}

/// Testfall 3: 10×10-Bild mit Rändern 3 in ein 30×20-Rechteck.
#[test]
fn nine_slice() {
    let px = coded(10, 10);
    let img = ImageView::new(10, 10, &px).unwrap();
    for mode in [FillMode::Stretch, FillMode::Tile] {
        let mut s = Surface::new(30, 20).unwrap();
        s.draw_nine_slice(&img, img.bounds(), [3; 4], s.bounds(), mode, &s.bounds());
        // Ecken gleich dem Original
        for y in 0..3 {
            for x in 0..3 {
                assert_eq!(src_of(&s, x, y), (x, y));
                assert_eq!(src_of(&s, 27 + x, y), (7 + x, y));
                assert_eq!(src_of(&s, x, 17 + y), (x, 7 + y));
                assert_eq!(src_of(&s, 27 + x, 17 + y), (7 + x, 7 + y));
            }
        }
        // obere Kante: nur waagerecht gefüllt (24 Pixel aus 4 Quellpixeln 3..7)
        for x in 3..27 {
            let (sx, sy) = src_of(&s, x, 1);
            assert_eq!(sy, 1);
            match mode {
                FillMode::Stretch => assert_eq!(sx, 3 + (x - 3) * 4 / 24),
                _ => assert_eq!(sx, 3 + (x - 3) % 4),
            }
        }
        // linke Kante: nur senkrecht (14 Pixel aus 4 Quellpixeln)
        for y in 3..17 {
            let (sx, sy) = src_of(&s, 1, y);
            assert_eq!(sx, 1);
            match mode {
                FillMode::Stretch => assert_eq!(sy, 3 + ((2 * (y - 3) + 1) * 4) / 28),
                _ => assert_eq!(sy, 3 + (y - 3) % 4),
            }
        }
        // Mitte: in beide Richtungen aus 3..7
        let (sx, sy) = src_of(&s, 15, 10);
        assert!((3..7).contains(&sx) && (3..7).contains(&sy));
    }
    // Ziel kleiner als die Ränder: anteilig gekürzt, keine Panik
    let mut s = Surface::new(4, 4).unwrap();
    s.draw_nine_slice(
        &img,
        img.bounds(),
        [3; 4],
        s.bounds(),
        FillMode::Stretch,
        &s.bounds(),
    );
    assert_eq!(src_of(&s, 0, 0), (0, 0));
    assert!(src_of(&s, 3, 3).0 >= 7);
}

/// Tile Areas (§4.2): nur die Bereiche werden gedehnt, der Rest bleibt in Originalgröße.
#[test]
fn tile_areas() {
    let px = coded(10, 2);
    let img = ImageView::new(10, 2, &px).unwrap();
    let areas = TileAreas {
        vertical: false,
        areas: [(2, 2), (6, 2)],
    };
    let mut s = Surface::new(20, 2).unwrap();
    s.draw_tile_areas(
        &img,
        img.bounds(),
        &areas,
        s.bounds(),
        FillMode::Tile,
        &s.bounds(),
    );
    let row: Vec<i32> = (0..20).map(|x| src_of(&s, x, 0).0).collect();
    // 0,1 fest; Bereich 1 (2,3) auf 7 Pixel gekachelt; 4,5 fest; Bereich 2 (6,7) auf 7; 8,9 fest
    assert_eq!(
        row,
        [0, 1, 2, 3, 2, 3, 2, 3, 2, 4, 5, 6, 7, 6, 7, 6, 7, 6, 8, 9]
    );
    // senkrecht, ein Bereich, Ziel kleiner
    let px = coded(1, 6);
    let img = ImageView::new(1, 6, &px).unwrap();
    let areas = TileAreas {
        vertical: true,
        areas: [(2, 2), (0, 0)],
    };
    let mut s = Surface::new(1, 5).unwrap();
    s.draw_tile_areas(
        &img,
        img.bounds(),
        &areas,
        s.bounds(),
        FillMode::Stretch,
        &s.bounds(),
    );
    let col: Vec<i32> = (0..5).map(|y| src_of(&s, 0, y).1).collect();
    assert_eq!(col, [0, 1, 3, 4, 5]);
    // ungültige Bereiche: ganzes Bild gestreckt
    let areas = TileAreas {
        vertical: false,
        areas: [(50, 3), (-4, 0)],
    };
    let mut s = Surface::new(2, 6).unwrap();
    s.draw_tile_areas(
        &img,
        img.bounds(),
        &areas,
        s.bounds(),
        FillMode::Stretch,
        &s.bounds(),
    );
    assert_eq!(src_of(&s, 1, 5), (0, 5));
}

/// Beschneiden auf ein Clip-Rechteck.
#[test]
fn clipping() {
    let px = coded(4, 4);
    let img = ImageView::new(4, 4, &px).unwrap();
    let mut s = Surface::new(8, 8).unwrap();
    let clip = Rect::new(2, 2, 3, 3);
    s.draw_image(
        &img,
        img.bounds(),
        Rect::new(0, 0, 8, 8),
        FillMode::Stretch,
        &clip,
    );
    for y in 0..8 {
        for x in 0..8 {
            assert_eq!(
                s.pixel(x, y).unwrap()[3] == 255,
                clip.contains(x, y),
                "({x},{y})"
            );
        }
    }
    // außerhalb des Puffers und negative Rechtecke: keine Panik
    s.draw_image(
        &img,
        img.bounds(),
        Rect::new(-5, -5, 20, 3),
        FillMode::Tile,
        &s.bounds(),
    );
    s.draw_image(
        &img,
        Rect::new(3, 3, 9, 9),
        Rect::new(7, 7, -2, 4),
        FillMode::Center,
        &s.bounds(),
    );
    s.fill_rect(
        Rect::new(-10, -10, 100, 100),
        Pargb::from_argb(0x10FF_FFFF),
        &clip,
    );
    assert!(Rect::new(0, 0, 4, 4)
        .intersect(&Rect::new(5, 5, 1, 1))
        .is_empty());
}

/// PNG schreiben, lesen, vergleichen.
#[test]
fn png_and_compare() {
    let mut s = Surface::new(5, 3).unwrap();
    s.fill_rect(
        Rect::new(0, 0, 5, 3),
        Pargb::from_argb(0xFF10_2030),
        &s.bounds(),
    );
    s.fill_rect(
        Rect::new(1, 1, 2, 1),
        Pargb::from_argb(0x8000_FF00),
        &s.bounds(),
    );
    let png = s.to_png().unwrap();
    let a = decode_png(&png).unwrap();
    assert_eq!((a.width, a.height), (5, 3));
    assert_eq!(a.data, s.to_rgba());
    let mut b = a.clone();
    b.data[0] = b.data[0].wrapping_add(15); // < 6 % von 255
    b.data[4 * 4] ^= 0x80; // Pixel (4,0)
    let r = compare(&a, &b, 6.0, &[]).unwrap();
    assert_eq!((r.compared, r.different), (15, 1));
    assert!((r.ratio() - 1.0 / 15.0).abs() < 1e-9);
    let r = compare(&a, &b, 6.0, &[Rect::new(4, 0, 1, 1)]).unwrap();
    assert_eq!((r.compared, r.different), (14, 0));
    assert_eq!(r.diff.data.len(), 60);
    let small = decode_png(&encode_png(1, 1, &[1, 2, 3, 4]).unwrap()).unwrap();
    assert!(compare(&a, &small, 6.0, &[]).is_err());
    // kaputte Daten: Fehler, keine Panik
    for n in 0..png.len() {
        let _ = decode_png(&png[..n]);
    }
    assert!(encode_png(2, 2, &[0; 3]).is_err());
}
