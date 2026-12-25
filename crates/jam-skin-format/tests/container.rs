//! Testfälle aus docs/spec/skin-container-acs5.md und skin-container-acs3-acs4.md.

mod common;
use common::*;

use jam_skin_format::image::decode_bmp;
use jam_skin_format::{
    detect_format, read_skin, write_acs5, write_acs5_with_random_key, ContainerFormat, Error,
    Resource, ResourceKind, Skin, SkinInfo,
};

const KEY: [u8; 16] = [
    0x13, 0x57, 0x9B, 0xDF, 0x24, 0x68, 0xAC, 0xE0, 0x01, 0xFE, 0x55, 0xAA, 0x0F, 0xF0, 0x3C, 0xC3,
];

fn desc() -> &'static str {
    "© 2026 Тестовый скин\r\nZweite Zeile"
}

// ------------------------------------------------------------ ACS5

#[test]
fn acs5_minimal_skin_info() {
    let bmp = bmp32(120, 90);
    assert_eq!(bmp.len(), 43254);
    let info = info_block("Тест ©", "Autorin Ä", desc(), Some(&bmp));
    let f = acs5_file(&KEY, &acs5_payload(&info, &[]));
    assert_eq!(detect_format(&f), Some(ContainerFormat::Acs5));
    let l = read_skin(&f).unwrap();
    assert!(l.warnings.is_empty(), "{:?}", l.warnings);
    let i = l.skin.info.unwrap();
    assert_eq!(i.name, "Тест ©");
    assert_eq!(i.author, "Autorin Ä");
    assert_eq!(i.description, desc());
    let p = decode_bmp(i.preview.as_ref().unwrap()).unwrap();
    assert_eq!((p.width, p.height), (120, 90));
    assert!(!p.is_truncated());
    // Pixel (3, 0) oben: B = x = 3, G = Zeile = 0
    assert_eq!(&p.data[12..16], &[3, 0, 3, 255]);
    assert!(l.skin.resources.is_empty());
}

fn all_types_payload() -> Vec<u8> {
    let info = info_block("S", "A", "", None);
    let img = b"ACLIMG32-daten".to_vec();
    acs5_payload(
        &info,
        &[
            RawRes::Stored("Btn.Skin", 1, &img),
            RawRes::Packed("Btn.Skin", 2, 6, zlib(b"SXML..")),
            RawRes::Packed("AIMPMainForm", 3, 5, zlib(b"SXML!")),
            RawRes::Packed("Font.ttf", 4, 4, zlib(&[0, 1, 0, 0])),
            RawRes::Packed("Deutsch", 6, 4, zlib(&[0xFF, 0xFE, b'[', 0])),
            RawRes::Packed("AIMPMainForm", 7, 8, zlib(b"FSXMLBIN")),
        ],
    )
}

#[test]
fn acs5_one_resource_per_type_and_same_name_two_types() {
    let f = acs5_file(&KEY, &all_types_payload());
    let l = read_skin(&f).unwrap();
    assert!(l.warnings.is_empty(), "{:?}", l.warnings);
    let s = &l.skin;
    let kinds: Vec<_> = s.resources.iter().map(|r| r.kind).collect();
    assert_eq!(
        kinds,
        [
            ResourceKind::Image,
            ResourceKind::ImageSet,
            ResourceKind::Layout,
            ResourceKind::Font,
            ResourceKind::Language,
            ResourceKind::Script
        ]
    );
    assert_eq!(
        s.get(ResourceKind::Layout, "AIMPMainForm").unwrap().data,
        b"SXML!"
    );
    assert_eq!(
        s.get(ResourceKind::Script, "aimpmainform").unwrap().data,
        b"FSXMLBIN"
    );
    assert_eq!(s.find_by_name("AIMPMAINFORM").count(), 2);
    assert_eq!(
        s.get(ResourceKind::Image, "Btn.Skin").unwrap().data,
        b"ACLIMG32-daten"
    );
}

#[test]
fn acs5_payload_not_multiple_of_key_len() {
    for extra in 0..20usize {
        let data = vec![0xA5u8; extra];
        let info = info_block("x", "y", "z", None);
        let p = acs5_payload(&info, &[RawRes::Stored("r", 1, &data)]);
        let f = acs5_file(&KEY, &p);
        let l = read_skin(&f).unwrap();
        assert_eq!(l.skin.resources[0].data, data);
        assert!(l.warnings.is_empty());
    }
}

#[test]
fn acs5_other_key_lengths() {
    for k in [1usize, 3, 7, 16, 255] {
        let key: Vec<u8> = (0..k).map(|i| (i * 31 + 7) as u8).collect();
        let f = acs5_file(&key, &all_types_payload());
        assert_eq!(read_skin(&f).unwrap().skin.resources.len(), 6);
    }
}

#[test]
fn acs5_corrupt_resource_is_skipped() {
    let info = info_block("S", "A", "", None);
    let mut bad_adler = zlib(b"Hallo Welt, Hallo Welt");
    let n = bad_adler.len();
    bad_adler[n - 1] ^= 0xFF;
    let p = acs5_payload(
        &info,
        &[
            RawRes::Packed("gut1", 3, 5, zlib(b"SXML1")),
            RawRes::Packed("adler", 3, 22, bad_adler),
            RawRes::Packed("groesse", 3, 99, zlib(b"kurz")),
            RawRes::Packed("zu_gross", 3, 2, zlib(b"viel zu lang")),
            RawRes::Packed("gut2", 7, 8, zlib(b"FSXMLBIN")),
        ],
    );
    let l = read_skin(&acs5_file(&KEY, &p)).unwrap();
    let names: Vec<_> = l.skin.resources.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["gut1", "gut2"]);
    assert_eq!(l.warnings.len(), 3);
    for (w, n) in l.warnings.iter().zip(["adler", "groesse", "zu_gross"]) {
        assert_eq!(w.resource.as_deref(), Some(n));
    }
}

#[test]
fn acs5_truncated_reports_resource() {
    let f = acs5_file(&KEY, &all_types_payload());
    let cut = &f[..f.len() - 3];
    let e = read_skin(cut).unwrap_err();
    assert!(matches!(e, Error::UnexpectedEof { .. }), "{e}");
    assert!(e.to_string().contains("Ressource 5"), "{e}");
    assert!(e.to_string().contains("AIMPMainForm"), "{e}");
}

#[test]
fn acs5_header_errors() {
    let f = acs5_file(&KEY, &all_types_payload());
    let mut wrong = f.clone();
    wrong[3] = b'6';
    assert!(matches!(read_skin(&wrong), Err(Error::Unsupported(_))));
    let mut k0 = f.clone();
    k0[10] = 0;
    assert!(read_skin(&k0).is_err());
    // L über Dateigröße
    let mut p = Vec::new();
    u32le(&mut p, 0xFFFF_FFF0);
    assert!(read_skin(&acs5_file(&KEY, &p)).is_err());
    // N über Dateigröße
    let info = info_block("a", "b", "c", None);
    let mut p = Vec::new();
    u32le(&mut p, info.len() as u32);
    p.extend_from_slice(&info);
    u32le(&mut p, u32::MAX);
    let e = read_skin(&acs5_file(&KEY, &p)).unwrap_err();
    assert!(e.to_string().contains("N = "), "{e}");
    // Unbekanntes Z
    let p = acs5_payload(&info, &[RawRes::BadZ("z", 1, 2)]);
    assert!(read_skin(&acs5_file(&KEY, &p)).is_err());
}

#[test]
fn acs5_warnings_for_header_values_trailing_bytes_unknown_type() {
    let info = info_block("a", "b", "c", None);
    let mut p = acs5_payload(&info, &[RawRes::Stored("x", 9, b"raw")]);
    p.extend_from_slice(&[1, 2, 3]);
    let mut f = acs5_file(&KEY, &p);
    f[5] = 0xF5; // Version ≠ 500
    let l = read_skin(&f).unwrap();
    assert_eq!(l.skin.resources[0].kind, ResourceKind::Unknown(9));
    assert_eq!(l.warnings.len(), 3, "{:?}", l.warnings);
}

#[test]
fn acs5_preview_flag_zero() {
    let mut info = info_block("a", "b", "c", None);
    info.extend_from_slice(b"Rest wird ignoriert");
    let l = read_skin(&acs5_file(&KEY, &acs5_payload(&info, &[]))).unwrap();
    assert_eq!(l.skin.info.unwrap().preview, None);
}

fn sample_skin() -> Skin {
    let mut s = Skin::new(Some(SkinInfo {
        name: "Rundreise ©".into(),
        author: "Иван".into(),
        description: desc().into(),
        preview: Some(bmp32(4, 3)),
        meta: Vec::new(),
    }));
    for (kind, name, data) in [
        (ResourceKind::Image, "B.Skin", b"ACLIMG32xyz".to_vec()),
        (ResourceKind::ImageSet, "B.Skin", b"SXML".to_vec()),
        (ResourceKind::Layout, "Main", vec![0u8; 1000]),
        (ResourceKind::Font, "F", vec![0, 1, 0, 0, 9]),
        (ResourceKind::Language, "L", vec![0xFF, 0xFE]),
        (ResourceKind::Script, "S", b"FSXMLBIN".to_vec()),
        (ResourceKind::Unknown(42), "U", vec![]),
    ] {
        s.resources.push(Resource {
            kind,
            name: name.into(),
            data,
        });
    }
    s
}

#[test]
fn acs5_round_trip() {
    let s = sample_skin();
    let a = write_acs5(&s, &KEY).unwrap().data;
    let l = read_skin(&a).unwrap();
    assert_eq!(l.skin, s);
    let b = write_acs5(&l.skin, &KEY).unwrap().data;
    assert_eq!(a, b, "gleicher Schlüssel → gleiche Bytes");
    // Zufallsschlüssel: Kopf wie beobachtet
    let r = write_acs5_with_random_key(&s).unwrap().data;
    assert_eq!(&r[..11], &[b'A', b'C', b'S', b'5', 0, 0xF4, 1, 0, 0, 0, 16]);
    assert_eq!(read_skin(&r).unwrap().skin, s);
    // Zufallsschlüssel unterscheiden sich
    assert_ne!(jam_skin_format::random_key(), jam_skin_format::random_key());
}

#[test]
fn acs5_writer_skips_unclassified_and_rejects_empty_key() {
    let mut s = sample_skin();
    assert!(write_acs5(&s, &[]).is_err());
    let expected = s.clone();
    s.resources.insert(
        2,
        Resource {
            kind: ResourceKind::Unclassified,
            name: "x.ini".into(),
            data: vec![1, 2],
        },
    );
    let out = write_acs5(&s, &KEY).unwrap();
    assert_eq!(out.warnings.len(), 1);
    assert_eq!(out.warnings[0].resource.as_deref(), Some("x.ini"));
    assert_eq!(read_skin(&out.data).unwrap().skin, expected);
}

#[test]
fn acs5_fuzz_never_panics() {
    let mut s = sample_skin();
    s.info.as_mut().unwrap().preview = Some(bmp32(2, 2));
    let f = write_acs5(&s, &KEY).unwrap().data;
    fuzz(&f, 1, read_skin);
    fuzz(&acs5_file(&KEY, &all_types_payload()), 1, read_skin);
}

// ------------------------------------------------------------ ACS3/ACS4

fn sample_archive() -> Vec<u8> {
    // drei Einträge, zwei teilen sich den Datenbereich
    let area = b"<?xml version=\"1.0\"?><a/>MySknImg-daten";
    archive(
        &[
            ("Main.xml", 0, 25),
            ("Btn.myimg", 25, 14),
            ("Btn2.myimg", 25, 14),
        ],
        area,
    )
}

fn check_sample(l: &jam_skin_format::LoadedSkin) {
    let s = &l.skin;
    assert_eq!(s.resources.len(), 3);
    assert_eq!(s.resources[0].name, "Main.xml");
    assert_eq!(s.resources[0].kind, ResourceKind::Layout);
    assert_eq!(s.resources[1].data, b"MySknImg-daten");
    assert_eq!(s.resources[1].kind, ResourceKind::Image);
    assert_eq!(s.resources[2].data, s.resources[1].data);
    assert!(l.warnings.is_empty(), "{:?}", l.warnings);
}

#[test]
fn acs3_variants_read() {
    let arc = sample_archive();
    let z = zlib(&arc);
    let bmp = bmp32(120, 90);
    let mut info = info_block("Alt", "Autor", "Zeile1\r\nZeile2", Some(&bmp));
    info.extend_from_slice(&[0, 0]); // Füllbytes bis Blockende
    for (v, fmt) in [
        (Variant::A, ContainerFormat::Acs3A),
        (Variant::B, ContainerFormat::Acs3B),
        (Variant::Acs4, ContainerFormat::Acs4),
    ] {
        let inf = if v == Variant::A {
            None
        } else {
            Some(&info[..])
        };
        let f = acs3_file(v, 0xDEAD_BEEF, inf, arc.len() as u32, &z);
        assert_eq!(detect_format(&f), Some(fmt));
        let l = read_skin(&f).unwrap();
        assert_eq!(l.skin.format, fmt);
        check_sample(&l);
        match v {
            Variant::A => assert!(l.skin.info.is_none()),
            _ => {
                let i = l.skin.info.as_ref().unwrap();
                assert_eq!(i.name, "Alt");
                assert_eq!(i.description, "Zeile1\r\nZeile2");
                let p = decode_bmp(i.preview.as_ref().unwrap()).unwrap();
                assert_eq!((p.width, p.height), (120, 90));
            }
        }
    }
}

#[test]
fn acs3_tail_bytes_r_mod_4() {
    // Unterschiedliche Archivlängen erzeugen verschiedene R mod 4.
    let mut seen = [false; 4];
    for pad in 0..16usize {
        let area: Vec<u8> = (0..(10 + pad)).map(|i| (i * 7) as u8).collect();
        let arc = archive(&[("x.bin", 0, area.len() as u32)], &area);
        let z = zlib(&arc);
        for v in [Variant::A, Variant::B, Variant::Acs4] {
            let info = info_block("n", "a", "d", None);
            let inf = if v == Variant::A {
                None
            } else {
                Some(&info[..])
            };
            let f = acs3_file(v, 0x0102_0304 ^ pad as u32, inf, arc.len() as u32, &z);
            let s = if v == Variant::A { 9 } else { 17 };
            seen[(f.len() - s) % 4] = true;
            let l = read_skin(&f).unwrap();
            assert_eq!(l.skin.resources[0].data, area);
        }
    }
    assert_eq!(seen, [true; 4]);
}

#[test]
fn acs4_errors() {
    let arc = sample_archive();
    let z = zlib(&arc);
    let info = info_block("n", "a", "d", None);
    // falsches U
    for u in [arc.len() as u32 - 1, arc.len() as u32 + 1] {
        let f = acs3_file(Variant::Acs4, 7, Some(&info), u, &z);
        assert!(read_skin(&f).is_err());
    }
    // beschädigte Adler-32
    let mut bad = z.clone();
    let n = bad.len();
    bad[n - 2] ^= 0x40;
    assert!(read_skin(&acs3_file(
        Variant::Acs4,
        7,
        Some(&info),
        arc.len() as u32,
        &bad
    ))
    .is_err());
    // Eintrag über das Datenende
    let arc2 = archive(&[("a", 0, 4), ("b", 2, 10)], b"abcdef");
    let f = acs3_file(
        Variant::Acs4,
        7,
        Some(&info),
        arc2.len() as u32,
        &zlib(&arc2),
    );
    // v1.1: Eintrag mit Warnung überspringen, Rest lesbar
    let l = read_skin(&f).unwrap();
    assert_eq!(l.skin.resources.len(), 1);
    assert_eq!(l.skin.resources[0].data, b"abcd");
    assert!(l
        .warnings
        .iter()
        .any(|w| w.resource.as_deref() == Some("b")));
    // Überlauf von Offset + Größe
    let arc3 = archive(&[("a", u32::MAX, 2), ("c", 0, 6)], b"abcdef");
    let l = read_skin(&acs3_file(Variant::A, 7, None, 0, &zlib(&arc3))).unwrap();
    assert_eq!(l.skin.resources.len(), 1);
    assert_eq!(l.skin.resources[0].name, "c");
    // abgeschnittener Strom
    let f = acs3_file(Variant::B, 7, Some(&info), 0, &z[..z.len() - 5]);
    assert!(read_skin(&f).is_err());
}

#[test]
fn acs3_truncated_preview_is_accepted() {
    // BMP mit bfOffBits 2102 (Farbtabelle), Block 1023 Bytes kürzer als bfSize
    let w = 120u32;
    let h = 90u32;
    let mut bmp = Vec::new();
    bmp.extend_from_slice(b"BM");
    u32le(&mut bmp, 45302);
    u32le(&mut bmp, 0);
    u32le(&mut bmp, 2102);
    u32le(&mut bmp, 40);
    u32le(&mut bmp, w);
    u32le(&mut bmp, h);
    bmp.extend_from_slice(&1u16.to_le_bytes());
    bmp.extend_from_slice(&32u16.to_le_bytes());
    u32le(&mut bmp, 0);
    u32le(&mut bmp, w * h * 4);
    for _ in 0..4 {
        u32le(&mut bmp, 0);
    }
    u32le(&mut bmp, 256);
    u32le(&mut bmp, 0);
    bmp.resize(2102, 0);
    bmp.resize(45302, 0x80);
    bmp.truncate(45302 - 1023);
    let info = info_block("n", "a", "d", Some(&bmp));
    let arc = sample_archive();
    let f = acs3_file(Variant::B, 99, Some(&info), 0, &zlib(&arc));
    let l = read_skin(&f).unwrap();
    let p = decode_bmp(l.skin.info.unwrap().preview.as_ref().unwrap()).unwrap();
    assert_eq!((p.width, p.height), (120, 90));
    assert!(p.is_truncated());
    // Unterste Dateizeile = oberste Bildzeile fehlt teilweise → oben transparent, unten gesetzt
    assert_eq!(&p.data[(119 * 4)..(120 * 4)], &[0, 0, 0, 0]);
    let last = ((89 * 120) * 4) as usize;
    // Alpha 0x80 nicht vormultipliziert → Farbkanäle 0x80·0x80/255 ≈ 64 (Spec §7)
    assert_eq!(&p.data[last..last + 4], &[64, 64, 64, 0x80]);
}

#[test]
fn acs3_unknown_variant_and_size_errors() {
    let mut f = acs3_file(
        Variant::B,
        1,
        Some(&info_block("a", "b", "c", None)),
        0,
        &zlib(&sample_archive()),
    );
    f[4] = 5;
    assert!(matches!(read_skin(&f), Err(Error::Unsupported(_))));
    // L über Dateigröße
    let mut f = acs3_file(
        Variant::B,
        1,
        Some(&info_block("a", "b", "c", None)),
        0,
        &zlib(&sample_archive()),
    );
    f[13..17].copy_from_slice(&0x7FFF_FFFFu32.to_le_bytes());
    assert!(read_skin(&f).is_err());
    // riesiges N
    let mut arc = Vec::new();
    u32le(&mut arc, u32::MAX);
    arc.extend_from_slice(&[0; 20]);
    let f = acs3_file(Variant::A, 1, None, 0, &zlib(&arc));
    let e = read_skin(&f).unwrap_err();
    assert!(e.to_string().contains("N = "), "{e}");
}

#[test]
fn acs3_duplicate_names_first_wins() {
    let arc = archive(&[("a.xml", 0, 2), ("a.xml", 2, 2)], b"<x/>");
    let l = read_skin(&acs3_file(Variant::A, 3, None, 0, &zlib(&arc))).unwrap();
    assert_eq!(l.skin.resources.len(), 1);
    assert_eq!(l.skin.resources[0].data, b"<x");
    assert_eq!(l.warnings.len(), 1);
    // v1.1: Vergleich ohne Groß-/Kleinschreibung
    let arc = archive(
        &[
            ("Main.XML", 0, 2),
            ("main.xml", 2, 2),
            ("Äb.xml", 0, 1),
            ("äB.xml", 1, 1),
        ],
        b"<x/>",
    );
    let l = read_skin(&acs3_file(Variant::A, 3, None, 0, &zlib(&arc))).unwrap();
    let names: Vec<_> = l.skin.resources.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["Main.XML", "Äb.xml"]);
    assert_eq!(l.warnings.len(), 2);
}

#[test]
fn extension_table_v11() {
    use jam_skin_format::classify;
    let cases: [(&str, &[u8], ResourceKind); 14] = [
        ("Btn.Skin.myimg", b"MySknImg", ResourceKind::Image),
        ("Btn.Skin.MYIMG", b"ASEIMG32", ResourceKind::Image),
        ("Btn.Skin.img", b"ACLIMG32", ResourceKind::Image),
        ("Btn.Skin.imgset", b"BXML", ResourceKind::ImageSet),
        ("DropWheel.xml", b"<?xml", ResourceKind::Layout),
        ("LyricsFrame.xml", b"BXML", ResourceKind::Layout),
        ("Font.ttf", &[0, 1, 0, 0], ResourceKind::Font),
        (
            "Deutsch.lng",
            &[0xFF, 0xFE, b'[', 0],
            ResourceKind::Language,
        ),
        ("X_Handler.script", b"FSXMLBIN", ResourceKind::Script),
        (
            "main.ini",
            &[0xFF, 0xFE, b'[', 0],
            ResourceKind::Unclassified,
        ),
        ("info.txt", &[0xFF, 0xFE], ResourceKind::Unclassified),
        ("preview.bmp", b"BM", ResourceKind::Unclassified),
        ("ohne_endung", b"BM", ResourceKind::Unclassified),
        ("ohne_endung", b"ACLIMG32", ResourceKind::Image),
    ];
    for (name, data, kind) in cases {
        assert_eq!(classify(name, data), kind, "{name}");
    }
}

#[test]
fn acs3_fuzz_never_panics() {
    let arc = sample_archive();
    let z = zlib(&arc);
    let info = info_block("n", "a", "d", Some(&bmp32(2, 2)));
    for v in [Variant::A, Variant::B, Variant::Acs4] {
        let inf = if v == Variant::A {
            None
        } else {
            Some(&info[..])
        };
        let f = acs3_file(v, 0x5555_AAAA, inf, arc.len() as u32, &z);
        fuzz(&f, 1, read_skin);
    }
}

#[test]
fn old_container_converts_to_acs5() {
    let arc = archive(
        &[
            ("Main.xml", 0, 4),
            ("Font.ttf", 4, 4),
            ("Deutsch.lng", 8, 2),
        ],
        &[b'<', b'x', b'/', b'>', 0, 1, 0, 0, 0xFF, 0xFE],
    );
    let info = info_block("n", "a", "d", None);
    let l = read_skin(&acs3_file(Variant::B, 1, Some(&info), 0, &zlib(&arc))).unwrap();
    let mut s = l.skin.clone();
    s.format = ContainerFormat::Acs5;
    // ohne Schema-Dokument: beim Wiederlesen keine Stufe
    assert_eq!(s.compatibility_mode, Some(2));
    s.compatibility_mode = None;
    let out = write_acs5(&s, &KEY).unwrap();
    assert!(out.warnings.is_empty());
    let back = read_skin(&out.data).unwrap();
    assert_eq!(back.skin, s);
    // .bmp/.ini/.txt werden beim Umwandeln mit Warnung weggelassen
    let arc = archive(
        &[
            ("Main.xml", 0, 4),
            ("preview.bmp", 4, 2),
            ("main.ini", 6, 2),
            ("info.txt", 6, 2),
        ],
        &[b'<', b'x', b'/', b'>', b'B', b'M', 0xFF, 0xFE],
    );
    let l = read_skin(&acs3_file(Variant::A, 1, None, 0, &zlib(&arc))).unwrap();
    let out = write_acs5(&l.skin, &KEY).unwrap();
    assert_eq!(out.warnings.len(), 3);
    let back = read_skin(&out.data).unwrap();
    assert_eq!(back.skin.resources.len(), 1);
    assert_eq!(back.skin.resources[0].name, "Main.xml");
}

// ------------------------------------------------------------ ACS2

fn acs2_file(version: u8, entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut f = b"ACSP".to_vec();
    f.push(version);
    let mut names = vec![0u8; 0x48 - 5];
    if version == 2 {
        names[..4].copy_from_slice(b"Name");
        names[0x20..0x20 + 5].copy_from_slice(b"Autor");
    }
    f.extend_from_slice(&names);
    u32le(&mut f, entries.len() as u32);
    let mut raw = Vec::new();
    for (n, d) in entries {
        if version == 2 {
            let mut nb = [0u8; 32];
            nb[..n.len()].copy_from_slice(n.as_bytes());
            raw.extend_from_slice(&nb);
        } else {
            raw.push(n.len() as u8);
            raw.extend_from_slice(n.as_bytes());
        }
        u32le(&mut raw, d.len() as u32);
        raw.extend_from_slice(d);
    }
    f.extend_from_slice(&zlib(&raw));
    f
}

#[test]
fn acs2_both_versions() {
    let e: [(&str, &[u8]); 3] = [
        ("Main.bmp", b"BMxx"),
        ("MainLayout.xml", b"<l/>"),
        ("skin.ini", b"[x]"),
    ];
    let l = read_skin(&acs2_file(2, &e)).unwrap();
    assert_eq!(l.skin.format, ContainerFormat::Acs2 { version: 2 });
    let i = l.skin.info.as_ref().unwrap();
    assert_eq!((i.name.as_str(), i.author.as_str()), ("Name", "Autor"));
    assert_eq!(l.skin.resources.len(), 3);
    assert_eq!(l.skin.resources[2].kind, ResourceKind::Unclassified);
    let l3 = read_skin(&acs2_file(3, &e)).unwrap();
    assert!(l3.skin.info.is_none());
    assert_eq!(l3.skin.resources[1].name, "MainLayout.xml");
    assert_eq!(l3.skin.resources[1].data, b"<l/>");
    fuzz(&acs2_file(3, &e), 1, read_skin);
    fuzz(&acs2_file(2, &e), 1, read_skin);
}

#[test]
fn acs2_v3_layout_fragment_with_two_top_level_items() {
    use jam_skin_format::xml::{read_any, XmlEncoding};
    let layout = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\r\n\
        <item Align=\"top\" Level=\"0\" Control=\"Titel\"/>\r\n\
        <item Align=\"client\" Level=\"0\" Control=\"Liste\">\r\n\t<sub/>\r\n</item>\r\n";
    let e: [(&str, &[u8]); 2] = [("MainLayout.xml", layout.as_bytes()), ("Main.bmp", b"BMxx")];
    let l = read_skin(&acs2_file(3, &e)).unwrap();
    let r = l.skin.get_by_name("mainlayout.xml").unwrap();
    assert_eq!(r.kind, ResourceKind::Layout);
    let (enc, doc) = read_any(&r.data).unwrap();
    assert_eq!(enc, XmlEncoding::Text);
    assert!(doc.warnings.is_empty());
    assert_eq!(doc.roots.len(), 2);
    assert!(doc.roots.iter().all(|i| i.name == "item"));
    assert_eq!(doc.roots[0].get_attr("Control"), Some("Titel"));
    assert_eq!(doc.roots[1].children[0].name, "sub");
    assert!(doc.single_root().is_none());
}
