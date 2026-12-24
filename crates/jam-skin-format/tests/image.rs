//! Testfälle aus docs/spec/skin-image-formats.md.

mod common;
use common::*;

use jam_skin_format::image::{
    decode_bmp, frame_rect, nine_slice, read_image, read_image_header, read_image_with_warnings,
    write_aclimg32, ContentOffsets, DecodedBmp, Draw, DrawFlags, ImageFormat, Margins, Orientation,
    Rect, StretchMode, TileArea, TileDirection,
};

#[test]
fn bits_format3_exact_pixels() {
    let px = [10, 20, 30, 40, 0, 0, 0, 0];
    let d = aclimg(&[
        (b"bits", bits(3, 2, 1, &px)),
        (b"draw", draw(1, 0)),
        (b"layt", layt(0, 1, [0; 4], [0; 4], 0, [0; 4])),
        (b"fram", fram(0, 0, &[0])),
        (b"XDPI", xdpi(96)),
    ]);
    let img = read_image(&d).unwrap();
    assert_eq!(img.source, ImageFormat::Aclimg32);
    let p = img.pixels.as_ref().unwrap();
    assert_eq!((p.format, p.width, p.height), (3, 2, 1));
    assert_eq!(p.pixel(0, 0), Some([10, 20, 30, 40]));
    assert_eq!(p.pixel(1, 0), Some([0, 0, 0, 0]));
    assert_eq!(img.xdpi, Some(96));
    assert_eq!(img.frame_count(), 1);
    // bytegleiches Neuschreiben
    assert_eq!(write_aclimg32(&img).unwrap(), d);
}

#[test]
fn bitz_equals_bits_and_errors() {
    let px = test_pixels(5, 4);
    let a = read_image(&aclimg(&[(b"bits", bits(3, 5, 4, &px))])).unwrap();
    let b = read_image(&aclimg(&[(b"bitz", bitz(3, 5, 4, &px))])).unwrap();
    assert_eq!(
        a.pixels.as_ref().unwrap().data,
        b.pixels.as_ref().unwrap().data
    );
    assert!(b.pixels.as_ref().unwrap().compressed);
    // falsches L
    let mut c = bitz(3, 5, 4, &px);
    let l = u32::from_le_bytes([c[12], c[13], c[14], c[15]]);
    c[12..16].copy_from_slice(&(l + 1).to_le_bytes());
    assert!(read_image(&aclimg(&[(b"bitz", c)])).is_err());
    // falsche Entpacklänge (Kopf sagt 5×5)
    let c = bitz(3, 5, 5, &px);
    assert!(read_image(&aclimg(&[(b"bitz", c)])).is_err());
    let c = bitz(3, 5, 3, &px);
    assert!(read_image(&aclimg(&[(b"bitz", c)])).is_err());
    // Round-Trip mit bitz: Modell gleich
    let w = write_aclimg32(&b).unwrap();
    assert_eq!(read_image(&w).unwrap(), b);
}

#[test]
fn frame_rects() {
    let px = test_pixels(40, 10);
    let h = read_image(&aclimg(&[
        (b"bits", bits(3, 40, 10, &px)),
        (b"layt", layt(0, 4, [0; 4], [0; 4], 0, [0; 4])),
    ]))
    .unwrap();
    assert_eq!(
        h.frame_rect(2),
        Some(Rect {
            x: 20,
            y: 0,
            width: 10,
            height: 10
        })
    );
    assert_eq!(h.frame_rect(4), None);
    let v = read_image(&aclimg(&[
        (b"bits", bits(3, 10, 40, &px)),
        (b"layt", layt(1, 4, [0; 4], [0; 4], 0, [0; 4])),
    ]))
    .unwrap();
    assert_eq!(v.orientation(), Orientation::Vertical);
    assert_eq!(
        v.frame_rect(3),
        Some(Rect {
            x: 0,
            y: 30,
            width: 10,
            height: 10
        })
    );
    // Breite 25, n = 12 → Einzelbildbreite 2, Rest ignoriert
    assert_eq!(
        frame_rect(25, 3, 12, Orientation::Horizontal, 11),
        Some(Rect {
            x: 22,
            y: 0,
            width: 2,
            height: 3
        })
    );
}

#[test]
fn nine_slices() {
    let r = Rect {
        x: 10,
        y: 0,
        width: 20,
        height: 30,
    };
    let m = Margins {
        left: 2,
        top: 3,
        right: 4,
        bottom: 5,
    };
    let s = nine_slice(r, m);
    let exp = [
        (10, 0, 2, 3),
        (12, 0, 14, 3),
        (26, 0, 4, 3),
        (10, 3, 2, 22),
        (12, 3, 14, 22),
        (26, 3, 4, 22),
        (10, 25, 2, 5),
        (12, 25, 14, 5),
        (26, 25, 4, 5),
    ];
    for (got, (x, y, w, h)) in s.iter().zip(exp) {
        assert_eq!(
            *got,
            Rect {
                x,
                y,
                width: w,
                height: h
            }
        );
    }
    // Über-große Ränder werden begrenzt
    let s = nine_slice(
        Rect {
            x: 0,
            y: 0,
            width: 3,
            height: 3,
        },
        Margins {
            left: 5,
            top: 1,
            right: 5,
            bottom: 5,
        },
    );
    assert_eq!(s[0].width, 3);
    assert_eq!(s[2].width, 0);
    assert_eq!(s[6].height, 2);
    // über das Bild
    let px = test_pixels(20, 30);
    let img = read_image(&aclimg(&[
        (b"bits", bits(3, 20, 30, &px)),
        (b"layt", layt(0, 1, [2, 3, 4, 5], [0; 4], 0, [0; 4])),
    ]))
    .unwrap();
    assert_eq!(
        img.frame_slices(0).unwrap()[4],
        Rect {
            x: 2,
            y: 3,
            width: 14,
            height: 22
        }
    );
}

#[test]
fn no_pixel_chunk_ifam_zero() {
    let d = aclimg(&[
        (b"draw", draw(1, 0)),
        (b"layt", layt(0, 2, [0; 4], [0; 4], 0, [0; 4])),
        (b"ifam", ifam(0, 0, &[(0, 0), (0xFF1D_1E1F, 2)])),
        (b"XDPI", xdpi(144)),
    ]);
    let img = read_image(&d).unwrap();
    assert!(img.pixels.is_none());
    assert_eq!(img.width(), 0);
    let f = img.ifam.as_ref().unwrap();
    assert_eq!(f.entries[1], (0xFF1D_1E1F, 2));
    assert!(!jam_skin_format::image::FrameColors::is_code(
        f.entries[1].0
    ));
    assert_eq!(write_aclimg32(&img).unwrap(), d);
}

#[test]
fn unknown_chunk_preserved() {
    let px = test_pixels(2, 2);
    let d = aclimg(&[
        (b"bits", bits(3, 2, 2, &px)),
        (b"zzzz", vec![1, 2, 3]),
        (b"draw", draw(5, 2)),
        (
            b"layt",
            layt(0, 1, [0; 4], [1, -2, 3, -4], 1, [5, 6, -7, 8]),
        ),
        (b"fram", fram(2, 1, &[1])),
        (b"XDPI", xdpi(120)),
        (b"qqqq", vec![]),
    ]);
    let img = read_image(&d).unwrap();
    assert_eq!(img.extra_chunks.len(), 2);
    let l = img.layout.unwrap();
    assert_eq!(
        l.content_offsets,
        ContentOffsets {
            left: 1,
            top: -2,
            right: 3,
            bottom: -4
        }
    );
    assert_eq!(l.tile_direction, TileDirection::Vertical);
    assert_eq!(
        l.tile_areas,
        [
            TileArea {
                position: 5,
                length: 6
            },
            TileArea {
                position: -7,
                length: 8
            }
        ]
    );
    // draw(5, 2): Bit 0 und Bit 2 (Tile Areas), Streckmodus Center
    let dr = img.draw.unwrap();
    assert!(dr.flags.bit0() && !dr.flags.margins_flag() && dr.flags.tile_areas());
    assert_eq!(dr.stretch, StretchMode::Center);
    assert!(img.uses_tile_areas());
    let w = write_aclimg32(&img).unwrap();
    assert_eq!(w, d);
    assert_eq!(read_image(&w).unwrap(), img);
}

#[test]
fn length_errors() {
    let l1 = layt(0, 1, [0; 4], [0; 4], 0, [0; 4]);
    let l2 = layt(0, 2, [0; 4], [0; 4], 0, [0; 4]);
    // fram mit falscher Länge
    assert!(read_image(&aclimg(&[
        (b"layt", l2.clone()),
        (b"fram", fram(0, 0, &[0]))
    ]))
    .is_err());
    // ifam mit falscher Länge
    assert!(read_image(&aclimg(&[
        (b"layt", l1.clone()),
        (b"ifam", vec![0, 0, 0, 0, 0, 1, 2])
    ]))
    .is_err());
    // Chunkgröße über das Ende
    let mut d = aclimg(&[(b"layt", l1.clone())]);
    d.truncate(d.len() - 1);
    assert!(read_image(&d).is_err());
    let mut d = aclimg(&[(b"XDPI", xdpi(96))]);
    let n = d.len();
    d[n - 6..n - 2].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(read_image(&d).is_err());
    // falsche feste Längen
    assert!(read_image(&aclimg(&[(b"layt", vec![0; 53])])).is_err());
    assert!(read_image(&aclimg(&[(b"draw", vec![0; 4])])).is_err());
    assert!(read_image(&aclimg(&[(b"XDPI", vec![0; 3])])).is_err());
    // Restbytes nach den Chunks
    let mut d = aclimg(&[(b"layt", l1)]);
    d.push(0);
    assert!(read_image(&d).is_err());
    // riesige Chunkanzahl
    let mut d = b"ACLIMG32".to_vec();
    u32le(&mut d, 1);
    u32le(&mut d, u32::MAX);
    assert!(read_image(&d).is_err());
}

#[test]
fn legacy_formats_match_aclimg() {
    let (w, h) = (9u32, 4u32);
    let px = test_pixels(w, h);
    let a = [1, 0, 2, 1];
    let d = [0, 1, 2, 3];
    let ase = legacy_img(b"ASEIMG32", w, h, 3, 0, a, 1, d, 1, &px, &[1, 2, 2]);
    let my = legacy_img(b"MySknImg", w, h, 3, 0, a, 1, d, 0, &px, &[]);
    // Spec §6 v1.4: ASEIMG32 → draw (Flags 1, Streckmodus = Byte 44 = 1 „Tile“), auch bei
    // Rändern ≠ 0; layt C = 0
    let acl = aclimg(&[
        (b"bits", bits(3, w, h, &px)),
        (b"draw", draw(1, 1)),
        (b"layt", layt(0, 3, a, [0; 4], 0, d)),
        (b"fram", fram(1, 0, &[1, 2, 2])),
        (b"XDPI", xdpi(96)),
    ]);
    let ia = read_image(&ase).unwrap();
    let im = read_image(&my).unwrap();
    let ic = read_image(&acl).unwrap();
    assert_eq!(ia.source, ImageFormat::Aseimg32);
    assert_eq!(im.source, ImageFormat::MySknImg);
    for k in 0..3 {
        assert_eq!(ia.frame_rect(k), ic.frame_rect(k));
        assert_eq!(im.frame_rect(k), ic.frame_rect(k));
    }
    assert_eq!(
        ia.frame_rect(1),
        Some(Rect {
            x: 3,
            y: 0,
            width: 3,
            height: 4
        })
    );
    assert_eq!(ia.margins(), ic.margins());
    assert_eq!(im.margins(), ic.margins());
    // Umwandlung nach §6
    let ca = ia.to_aclimg32();
    assert_eq!(write_aclimg32(&ca).unwrap(), acl);
    let cm = im.to_aclimg32();
    assert_eq!(cm.fram.as_ref().unwrap().values, vec![0, 0, 0]);
    assert_eq!(cm.xdpi, Some(96));
    assert_eq!(ia.legacy.unwrap().stretch_mode, StretchMode::Tile);
    // MySknImg (informativ, Stufe 1): Byte 44 = 1 → (1, 0)
    assert_eq!(cm.draw.unwrap().flags, DrawFlags(1));
    assert_eq!(cm.draw.unwrap().stretch, StretchMode::Stretch);
    assert!(!cm.uses_tile_areas());
    assert_eq!(
        cm.layout.unwrap().content_offsets,
        ContentOffsets::default()
    );
    assert_eq!(cm.layout.unwrap().tile_direction, TileDirection::Horizontal);
    let back = read_image(&write_aclimg32(&cm).unwrap()).unwrap();
    assert_eq!(back.pixels.unwrap().data, px);
    // deckendes Bild → Format 2
    let opaque: Vec<u8> = (0..w * h).flat_map(|_| [1, 2, 3, 255]).collect();
    let o = read_image(&legacy_img(
        b"MySknImg",
        w,
        h,
        1,
        0,
        [0; 4],
        0,
        [0; 4],
        0,
        &opaque,
        &[],
    ))
    .unwrap()
    .to_aclimg32();
    assert_eq!(o.pixels.unwrap().format, 2);
    // Fehler: P passt nicht, Tabelle fehlt
    let mut bad = ase.clone();
    bad[12] ^= 4;
    assert!(read_image(&bad).is_err());
    assert!(read_image(&ase[..ase.len() - 1]).is_err());
    // v1.1: überzählige Bytes mit Warnung ignorieren
    for (src, img) in [(&my, &im), (&ase, &ia)] {
        let mut extra = src.clone();
        extra.extend_from_slice(&[0, 7, 9]);
        let (got, w) = read_image_with_warnings(&extra).unwrap();
        assert_eq!(&got, img);
        assert_eq!(w.len(), 1, "{w:?}");
        assert!(w[0].message.contains("3 überzählige Bytes"));
        assert!(read_image_with_warnings(src).unwrap().1.is_empty());
    }
}

#[test]
fn legacy_orientation_and_n_zero_warnings() {
    let px = test_pixels(6, 2);
    // Ausrichtung 2 → Warnung, Behandlung wie nebeneinander
    let d = legacy_img(b"MySknImg", 6, 2, 3, 2, [0; 4], 0, [0; 4], 0, &px, &[]);
    let (img, w) = read_image_with_warnings(&d).unwrap();
    assert_eq!(img.orientation(), Orientation::Other(2));
    assert_eq!(
        img.frame_rect(1),
        Some(Rect {
            x: 2,
            y: 0,
            width: 2,
            height: 2
        })
    );
    assert_eq!(w.len(), 1);
    assert!(w[0].message.contains("Ausrichtung 2"));
    // n = 0 → Warnung, Behandlung wie n = 1
    let d = legacy_img(b"ASEIMG32", 6, 2, 0, 1, [0; 4], 0, [0; 4], 0, &px, &[]);
    let (img, w) = read_image_with_warnings(&d).unwrap();
    assert_eq!(img.frame_count(), 1);
    assert_eq!(
        img.frame_rect(0),
        Some(Rect {
            x: 0,
            y: 0,
            width: 6,
            height: 2
        })
    );
    assert_eq!(w.len(), 1);
    assert!(w[0].message.contains("n = 0"));
    // gleiches für ACLIMG32-layt
    let d = aclimg(&[
        (b"bits", bits(3, 6, 2, &px)),
        (b"layt", layt(5, 0, [0; 4], [0; 4], 0, [0; 4])),
    ]);
    let (_, w) = read_image_with_warnings(&d).unwrap();
    assert_eq!(w.len(), 2);
}

#[test]
fn huge_dimensions_without_allocation() {
    let mut b = Vec::new();
    u32le(&mut b, 3);
    u32le(&mut b, u32::MAX);
    u32le(&mut b, u32::MAX);
    assert!(read_image(&aclimg(&[(b"bits", b.clone())])).is_err());
    u32le(&mut b, 0);
    assert!(read_image(&aclimg(&[(b"bitz", b)])).is_err());
    // Produkt passt in u64, aber nicht in die Daten
    let mut b = Vec::new();
    u32le(&mut b, 3);
    u32le(&mut b, 1 << 20);
    u32le(&mut b, 1 << 20);
    let z = zlib(&[0; 16]);
    u32le(&mut b, z.len() as u32);
    b.extend_from_slice(&z);
    assert!(read_image(&aclimg(&[(b"bitz", b)])).is_err());
    let my = legacy_img(b"MySknImg", 1, 1, 1, 0, [0; 4], 0, [0; 4], 0, &[0; 4], &[]);
    let mut big = my.clone();
    big[62..66].copy_from_slice(&u32::MAX.to_le_bytes());
    big[66..70].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(read_image(&big).is_err());
}

#[test]
fn image_fuzz_never_panics() {
    let px = test_pixels(3, 2);
    let d = aclimg(&[
        (b"bitz", bitz(3, 3, 2, &px)),
        (b"draw", draw(1, 0)),
        (b"layt", layt(1, 2, [1, 1, 1, 1], [0; 4], 0, [0; 4])),
        (b"ifam", ifam(0, 0, &[(1, 2), (3, 4)])),
        (b"XDPI", xdpi(96)),
        (b"abcd", vec![9; 3]),
    ]);
    fuzz(&d, 1, read_image);
    let ase = legacy_img(b"ASEIMG32", 3, 2, 2, 1, [0; 4], 0, [0; 4], 1, &px, &[1, 2]);
    fuzz(&ase, 1, read_image);
    let bmp = bmp32(3, 2);
    fuzz(&bmp, 1, jam_skin_format::image::decode_bmp);
}

// ------------------------------------------------------------ BMP (Spec §7, Testfall 10)

/// BMP mit 40-Byte-Kopf; `rows` sind die Dateizeilen in Dateireihenfolge (ohne Auffüllung).
fn bmp_file(
    bpp: u16,
    w: i32,
    h: i32,
    compression: u32,
    palette: &[[u8; 4]],
    rows: &[Vec<u8>],
) -> Vec<u8> {
    let stride = ((w as usize) * bpp as usize).div_ceil(32) * 4;
    let off = 14 + 40 + palette.len() * 4;
    let mut b = b"BM".to_vec();
    u32le(&mut b, (off + stride * rows.len()) as u32);
    u32le(&mut b, 0);
    u32le(&mut b, off as u32);
    u32le(&mut b, 40);
    b.extend_from_slice(&w.to_le_bytes());
    b.extend_from_slice(&h.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&bpp.to_le_bytes());
    u32le(&mut b, compression);
    u32le(&mut b, (stride * rows.len()) as u32);
    u32le(&mut b, 2835);
    u32le(&mut b, 2835);
    u32le(&mut b, palette.len() as u32);
    u32le(&mut b, 0);
    for p in palette {
        b.extend_from_slice(p);
    }
    for r in rows {
        let mut r = r.clone();
        r.resize(stride, 0xEE); // Auffüllbytes dürfen beliebig sein
        b.extend_from_slice(&r);
    }
    b
}

fn px(d: &DecodedBmp, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * d.width + x) * 4) as usize;
    [d.data[i], d.data[i + 1], d.data[i + 2], d.data[i + 3]]
}

#[test]
fn bmp_8bit_palette_bottom_up() {
    let mut pal = vec![[0u8, 0, 0, 0]; 256];
    pal[1] = [10, 20, 30, 0];
    pal[2] = [40, 50, 60, 0];
    pal[255] = [1, 2, 3, 0];
    // 3×2, von unten: Dateizeile 0 = untere Bildzeile
    let b = bmp_file(8, 3, 2, 0, &pal, &[vec![2, 255, 1], vec![1, 2, 0]]);
    let d = decode_bmp(&b).unwrap();
    assert_eq!((d.width, d.height, d.bits_per_pixel), (3, 2, 8));
    assert!(!d.is_truncated());
    assert_eq!(px(&d, 0, 0), [10, 20, 30, 255]);
    assert_eq!(px(&d, 1, 0), [40, 50, 60, 255]);
    assert_eq!(px(&d, 2, 0), [0, 0, 0, 255]);
    assert_eq!(px(&d, 0, 1), [40, 50, 60, 255]);
    assert_eq!(px(&d, 1, 1), [1, 2, 3, 255]);
    // kleinere Farbtabelle (biClrUsed = 3), Index außerhalb → schwarz
    let b = bmp_file(8, 1, 1, 0, &pal[..3], &[vec![200]]);
    assert_eq!(px(&decode_bmp(&b).unwrap(), 0, 0), [0, 0, 0, 255]);
}

#[test]
fn bmp_1_and_4_bit() {
    let pal = [[0u8, 0, 0, 0], [255, 255, 255, 0]];
    let b = bmp_file(1, 10, 1, 0, &pal, &[vec![0b1010_0000, 0b1100_0000]]);
    let d = decode_bmp(&b).unwrap();
    let whites: Vec<u8> = (0..10).map(|x| px(&d, x, 0)[0]).collect();
    assert_eq!(whites, [255, 0, 255, 0, 0, 0, 0, 0, 255, 255]);
    let pal: Vec<[u8; 4]> = (0..16).map(|i| [i * 16, 0, 0, 0]).collect();
    let b = bmp_file(4, 3, 1, 0, &pal, &[vec![0x1F, 0x70]]);
    let d = decode_bmp(&b).unwrap();
    assert_eq!(
        [px(&d, 0, 0)[0], px(&d, 1, 0)[0], px(&d, 2, 0)[0]],
        [16, 240, 112]
    );
}

#[test]
fn bmp_24bit_padding_width_3() {
    // Breite 3 → 9 Bytes je Zeile, aufgefüllt auf 12
    let rows = vec![
        vec![1, 2, 3, 4, 5, 6, 7, 8, 9],
        vec![11, 12, 13, 14, 15, 16, 17, 18, 19],
    ];
    let d = decode_bmp(&bmp_file(24, 3, 2, 0, &[], &rows)).unwrap();
    assert_eq!(px(&d, 0, 1), [1, 2, 3, 255]);
    assert_eq!(px(&d, 2, 1), [7, 8, 9, 255]);
    assert_eq!(px(&d, 0, 0), [11, 12, 13, 255]);
    assert_eq!(px(&d, 2, 0), [17, 18, 19, 255]);
}

#[test]
fn bmp_32bit_alpha_rules_and_top_down() {
    // Alpha überall 0 → deckend
    let rows = vec![vec![10, 20, 30, 0, 40, 50, 60, 0]];
    let d = decode_bmp(&bmp_file(32, 2, 1, 0, &[], &rows)).unwrap();
    assert_eq!(px(&d, 0, 0), [10, 20, 30, 255]);
    assert_eq!(px(&d, 1, 0), [40, 50, 60, 255]);
    // gemischtes Alpha → vormultipliziert
    let rows = vec![vec![200, 100, 50, 255, 200, 100, 50, 128, 200, 100, 50, 0]];
    let d = decode_bmp(&bmp_file(32, 3, 1, 0, &[], &rows)).unwrap();
    assert_eq!(px(&d, 0, 0), [200, 100, 50, 255]);
    assert_eq!(px(&d, 1, 0), [100, 50, 25, 128]);
    assert_eq!(px(&d, 2, 0), [0, 0, 0, 0]);
    // Höhe < 0: von oben
    let rows = vec![vec![1, 1, 1, 255], vec![2, 2, 2, 255]];
    let d = decode_bmp(&bmp_file(32, 1, -2, 0, &[], &rows)).unwrap();
    assert_eq!(px(&d, 0, 0), [1, 1, 1, 255]);
    assert_eq!(px(&d, 0, 1), [2, 2, 2, 255]);
    let d = decode_bmp(&bmp_file(32, 1, 2, 0, &[], &rows)).unwrap();
    assert_eq!(px(&d, 0, 0), [2, 2, 2, 255]);
}

#[test]
fn bmp_rle_is_unsupported_but_skin_stays_readable() {
    use jam_skin_format::{read_skin, Error, ResourceKind};
    let pal = vec![[0u8; 4]; 256];
    let rle = bmp_file(8, 2, 1, 1, &pal, &[vec![2, 1, 0, 1]]);
    assert!(matches!(decode_bmp(&rle), Err(Error::Unsupported(_))));
    let rle4 = bmp_file(4, 2, 1, 2, &pal[..16], &[vec![2, 0x12, 0, 1]]);
    assert!(matches!(decode_bmp(&rle4), Err(Error::Unsupported(_))));
    // im Container: Skin lesbar, Ressource erhalten (Prüfung erst bei der Verwendung)
    let arc = archive(&[("menu.bmp", 0, rle.len() as u32)], &rle);
    let l = read_skin(&acs3_file(Variant::A, 5, None, 0, &zlib(&arc))).unwrap();
    assert_eq!(l.skin.resources[0].kind, ResourceKind::Unclassified);
    assert_eq!(l.skin.resources[0].data, rle);
}

#[test]
fn bmp_errors_and_fuzz() {
    let pal = vec![[7u8, 8, 9, 0]; 256];
    let b8 = bmp_file(8, 5, 3, 0, &pal, &[vec![1; 5], vec![2; 5], vec![3; 5]]);
    // abgeschnitten → fehlende Pixel transparent
    let d = decode_bmp(&b8[..b8.len() - 8]).unwrap();
    assert!(d.is_truncated());
    assert_eq!(px(&d, 4, 0), [0, 0, 0, 0]);
    // riesige Abmessungen → Fehler ohne Allokation
    let mut big = b8.clone();
    big[18..22].copy_from_slice(&i32::MAX.to_le_bytes());
    big[22..26].copy_from_slice(&i32::MAX.to_le_bytes());
    assert!(decode_bmp(&big).is_err());
    // 16 Bit: nicht unterstützt
    let b16 = bmp_file(16, 1, 1, 0, &[], &[vec![0, 0]]);
    assert!(decode_bmp(&b16).is_err());
    fuzz(&b8, 1, decode_bmp);
    let b1 = bmp_file(1, 9, 2, 0, &pal[..2], &[vec![0xAA, 0x80], vec![0x55, 0]]);
    fuzz(&b1, 1, decode_bmp);
}

#[test]
fn draw_fields_and_writer_rule() {
    // Rohwerte werden beim Neuschreiben unverändert erhalten (auch unbekannte Bits/Werte)
    for (flags, stretch) in [(0u32, 0u8), (1, 1), (3, 2), (5, 0), (0x80, 7)] {
        let d = aclimg(&[
            (b"draw", draw(flags, stretch)),
            (b"layt", layt(0, 1, [0; 4], [0; 4], 0, [0; 4])),
        ]);
        let img = read_image(&d).unwrap();
        assert_eq!(img.draw.unwrap().flags.0, flags);
        assert_eq!(img.draw.unwrap().stretch.to_byte(), stretch);
        assert_eq!(write_aclimg32(&img).unwrap(), d, "bytegleich");
        // vorhandenes draw bleibt auch bei der Umwandlung unverändert
        assert_eq!(img.to_aclimg32().draw, img.draw);
    }
    assert_eq!(StretchMode::from_byte(1), StretchMode::Tile);
    assert_eq!(StretchMode::from_byte(9), StretchMode::Other(9));
    // Schreiberregel
    let m = Margins {
        left: 1,
        top: 0,
        right: 0,
        bottom: 0,
    };
    assert_eq!(
        Draw::for_new_image(Margins::default(), false, StretchMode::Stretch).flags,
        DrawFlags(1)
    );
    assert_eq!(
        Draw::for_new_image(m, false, StretchMode::Tile).flags,
        DrawFlags(3)
    );
    assert_eq!(
        Draw::for_new_image(m, true, StretchMode::Center),
        Draw {
            flags: DrawFlags(7),
            stretch: StretchMode::Center
        }
    );
    // altes Bild ohne Margins → Flags 1
    let px = test_pixels(2, 2);
    let my = legacy_img(b"MySknImg", 2, 2, 1, 0, [0; 4], 0, [0; 4], 0, &px, &[]);
    let c = read_image(&my).unwrap().to_aclimg32();
    assert_eq!(c.draw.unwrap(), Draw::default());
}

/// Spec §5/§6 v1.4: Byte 44 = Streckmodus; Umwandlung draw = (1, Byte 44) bzw. MySknImg
/// (informativ) 2 → (1, 1), sonst (1, 0); layt C immer 0.
#[test]
fn legacy_byte44_stretch_mode() {
    let px = test_pixels(2, 2);
    let a = [1, 1, 1, 1];
    for (b44, ase_stretch, my_stretch) in [
        (0u8, StretchMode::Stretch, StretchMode::Stretch),
        (1, StretchMode::Tile, StretchMode::Stretch),
        (2, StretchMode::Center, StretchMode::Tile),
        (7, StretchMode::Other(7), StretchMode::Stretch),
    ] {
        let ase = read_image(&legacy_img(
            b"ASEIMG32",
            2,
            2,
            1,
            0,
            a,
            b44,
            [1, 2, 3, 4],
            1,
            &px,
            &[1],
        ))
        .unwrap();
        assert_eq!(ase.legacy.unwrap().stretch_mode, ase_stretch);
        let c = ase.to_aclimg32();
        let want = Draw {
            flags: DrawFlags(1),
            stretch: ase_stretch,
        };
        assert_eq!(c.draw, Some(want), "Flags 1 trotz Rändern ≠ 0");
        let l = c.layout.unwrap();
        assert_eq!(l.tile_direction, TileDirection::Horizontal);
        assert_eq!(
            l.tile_areas[0],
            TileArea {
                position: 1,
                length: 2
            }
        );
        // geschrieben und wieder gelesen
        let back = read_image(&write_aclimg32(&c).unwrap()).unwrap();
        assert_eq!(back.draw, Some(want));
        let my = read_image(&legacy_img(
            b"MySknImg",
            2,
            2,
            1,
            0,
            a,
            b44,
            [0; 4],
            0,
            &px,
            &[],
        ))
        .unwrap();
        assert_eq!(my.to_aclimg32().draw.unwrap().stretch, my_stretch);
    }
}

/// `skin-image-formats.md` v1.10 §4.1: `bits` mit überzähligen Bytes (Kopf 2×1, Daten für 2×2)
/// gilt mit den ersten Breite·Höhe·4 Bytes; zu wenige Bytes verwerfen das Bild weiter.
#[test]
fn bits_extra_bytes_ignored() {
    let px = [1, 2, 3, 255, 4, 5, 6, 255, 9, 9, 9, 9, 8, 8, 8, 8];
    let img = read_image(&aclimg(&[(b"bits", bits(3, 2, 1, &px))])).unwrap();
    let p = img.pixels.as_ref().unwrap();
    assert_eq!((p.width, p.height), (2, 1));
    assert_eq!(p.data, px[..8].to_vec());
    assert!(read_image(&aclimg(&[(b"bits", bits(3, 2, 1, &px[..7]))])).is_err());
}

/// H2: Bildgröße über `MAX_IMAGE_PIXELS` (hier 16384×8192 = 128 Mpx) ist ein Fehler, bevor
/// entpackt wird – ein kleiner `bitz`-Strom kann sonst Gigabytes anfordern.
#[test]
fn oversized_image_is_rejected() {
    use jam_skin_format::image::MAX_IMAGE_PIXELS;
    assert_eq!(MAX_IMAGE_PIXELS, 1 << 26);
    let e = read_image(&aclimg(&[(b"bitz", bitz(3, 16_384, 8_192, &[0; 64]))])).unwrap_err();
    assert!(e.to_string().contains("zu groß"), "{e}");
    assert!(read_image(&aclimg(&[(b"bits", bits(3, 16_384, 8_192, &[]))])).is_err());
    // genau an der Grenze: nur die Größenangabe, Daten fehlen → anderer Fehler
    let e = read_image(&aclimg(&[(b"bits", bits(3, 8_192, 8_192, &[]))])).unwrap_err();
    assert!(!e.to_string().contains("zu groß"), "{e}");
}

/// H5b: `read_image_header` liefert alle Kopfdaten wie `read_image`, entpackt aber keine
/// Pixel (Daten leer); kaputte Pixel-Ströme fallen erst beim vollen Lesen auf.
#[test]
fn header_read_skips_pixels() {
    let px = test_pixels(6, 4);
    for chunk in [&b"bits", &b"bitz"] {
        let data = if chunk == &b"bits" {
            bits(3, 6, 4, &px)
        } else {
            bitz(3, 6, 4, &px)
        };
        let file = aclimg(&[
            (chunk, data),
            (b"layt", layt(0, 2, [1, 2, 0, 0], [0; 4], 0, [0; 4])),
            (b"draw", draw(1, 0)),
        ]);
        let full = read_image(&file).unwrap();
        let head = read_image_header(&file).unwrap();
        assert_eq!(head.layout, full.layout);
        assert_eq!(head.draw, full.draw);
        assert_eq!((head.width(), head.height()), (6, 4));
        assert_eq!(head.frame_count(), 2);
        let p = head.pixels.as_ref().unwrap();
        assert!(p.data.is_empty());
        assert_eq!(p.compressed, chunk == &b"bitz");
        assert_eq!(full.pixels.unwrap().data.len(), 6 * 4 * 4);
    }
    // kaputter zlib-Strom: Kopf lesbar, volles Lesen scheitert
    let mut z = bitz(3, 6, 4, &px);
    let n = z.len();
    z[n - 3] ^= 0xFF;
    let file = aclimg(&[(b"bitz", z)]);
    assert!(read_image_header(&file).is_ok());
    assert!(read_image(&file).is_err());
}
