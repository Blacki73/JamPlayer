//! Testfälle aus docs/spec/skin-image-formats.md.

mod common;
use common::*;

use jam_skin_format::image::{
    frame_rect, nine_slice, read_image, read_image_with_warnings, write_aclimg32, ImageFormat,
    Margins, Orientation, Rect,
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
    assert_eq!(img.layout.unwrap().margins_b, [1, -2, 3, -4]);
    assert_eq!(img.layout.unwrap().rect_d, [5, 6, -7, 8]);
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
    let acl = aclimg(&[
        (b"bits", bits(3, w, h, &px)),
        (b"draw", draw(1, 0)),
        (b"layt", layt(0, 3, a, [0; 4], 1, d)),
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
    assert_eq!(cm.draw.unwrap().mode, 1);
    assert_eq!(cm.layout.unwrap().margins_b, [0; 4]);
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
