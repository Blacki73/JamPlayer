//! Abnahme Phase 4: Rundreise ACS5 → ACS5 bitgleich auf Inhaltsebene, auch aus ACS2/ACS3/ACS4.

mod common;
use common::*;

use jam_skin_format::container::compare_content;
use jam_skin_format::{
    read_skin, roundtrip, write_acs5, ContainerFormat, Resource, ResourceKind, Skin, SkinInfo,
};

const KEY: [u8; 16] = *b"Rundreise-Test16";

fn acs5_skin() -> Skin {
    let px = test_pixels(6, 3);
    let img = aclimg(&[
        (b"bits", bits(3, 6, 3, &px)),
        (b"draw", draw(1, 0)),
        (b"layt", layt(0, 3, [1, 0, 1, 0], [0; 4], 0, [0; 4])),
        (b"fram", fram(0, 0, &[0, 0, 0])),
        (b"XDPI", xdpi(96)),
    ]);
    let mut s = Skin::new(Some(SkinInfo {
        name: "Rundreise ©".into(),
        author: "Тест".into(),
        description: "Zeile 1\r\nZeile 2 🎵".into(),
        preview: Some(bmp32(12, 9)),
        meta: Vec::new(),
    }));
    for (kind, name, data) in [
        (ResourceKind::Image, "A.Skin", img.clone()),
        (ResourceKind::Image, "A.Skin-144", img),
        (ResourceKind::ImageSet, "A.Skin", b"SXML-Bildsatz".to_vec()),
        (ResourceKind::Layout, "AIMPMainForm", vec![0x55; 5000]),
        (ResourceKind::Font, "Demo.ttf", vec![0, 1, 0, 0, 1, 2, 3]),
        (ResourceKind::Language, "Deutsch", vec![0xFF, 0xFE, b'[', 0]),
        (
            ResourceKind::Script,
            "AIMPMainForm",
            b"FSXMLBIN...".to_vec(),
        ),
        (ResourceKind::Unknown(9), "Unbekannt", vec![9; 3]),
        (ResourceKind::Layout, "Leer", vec![]),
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
fn acs5_roundtrip_is_content_identical() {
    let s = acs5_skin();
    // Quelle mit anderem Schlüssel als der Rundreise
    let file = write_acs5(&s, &[0xA7; 16]).unwrap().data;
    let rep = roundtrip(&file, &KEY).unwrap();
    assert_eq!(rep.source_format, ContainerFormat::Acs5);
    assert_eq!(rep.compared, s.resources.len());
    assert!(rep.omitted.is_empty());
    assert!(rep.is_ok(), "{:?}", rep.differences);
    // ACS5 → ACS5 → ACS5 direkt: mit festem Schlüssel bytegleich
    let second = write_acs5(&read_skin(&file).unwrap().skin, &KEY)
        .unwrap()
        .data;
    let third = write_acs5(&read_skin(&second).unwrap().skin, &KEY)
        .unwrap()
        .data;
    assert_eq!(second, third);
    // ohne Info-Block in der Quelle (ACS3 A) wird ein leerer geschrieben
    let mut no_info = s.clone();
    no_info.info = None;
    let rep = roundtrip(&write_acs5(&no_info, &KEY).unwrap().data, &KEY).unwrap();
    assert!(rep.is_ok(), "{:?}", rep.differences);
}

#[test]
fn old_containers_roundtrip_with_omitted_resources() {
    let area: Vec<u8> = [
        &b"MySknImg-roh"[..],
        b"<?xml version=\"1.0\"?><layout/>",
        &[0, 1, 0, 0],
        b"BMxx",
        &[0xFF, 0xFE, b'[', 0],
    ]
    .concat();
    let arc = archive(
        &[
            ("Btn.Skin.myimg", 0, 12),
            ("Main.xml", 12, 30),
            ("Font.ttf", 42, 4),
            ("preview.bmp", 46, 4),
            ("main.ini", 50, 4),
            ("info.txt", 50, 4),
        ],
        &area,
    );
    let z = zlib(&arc);
    let info = info_block("Alt", "Autor", "d", Some(&bmp32(3, 2)));
    for v in [Variant::A, Variant::B, Variant::Acs4] {
        let inf = if v == Variant::A {
            None
        } else {
            Some(&info[..])
        };
        let f = acs3_file(v, 0x1234_5678, inf, arc.len() as u32, &z);
        let rep = roundtrip(&f, &KEY).unwrap();
        assert!(rep.is_ok(), "{v:?}: {:?}", rep.differences);
        assert_eq!(rep.compared, 3, "{v:?}");
        assert_eq!(rep.omitted.len(), 3, "{v:?}");
        let names: Vec<_> = rep
            .omitted
            .iter()
            .filter_map(|w| w.resource.as_deref())
            .collect();
        assert_eq!(names, ["preview.bmp", "main.ini", "info.txt"]);
    }
}

#[test]
fn acs2_v3_roundtrip() {
    let layout = b"<?xml version=\"1.0\"?>\n<item Control=\"a\"/>\n<item Control=\"b\"/>\n";
    let mut raw = Vec::new();
    for (n, d) in [("MainLayout.xml", &layout[..]), ("Main.bmp", b"BMxx")] {
        raw.push(n.len() as u8);
        raw.extend_from_slice(n.as_bytes());
        u32le(&mut raw, d.len() as u32);
        raw.extend_from_slice(d);
    }
    let mut f = b"ACSP".to_vec();
    f.push(3);
    f.extend_from_slice(&[0; 0x48 - 5]);
    u32le(&mut f, 2);
    f.extend_from_slice(&zlib(&raw));
    let rep = roundtrip(&f, &KEY).unwrap();
    assert_eq!(rep.source_format, ContainerFormat::Acs2 { version: 3 });
    assert!(rep.is_ok(), "{:?}", rep.differences);
    assert_eq!((rep.compared, rep.omitted.len()), (1, 1));
}

#[test]
fn differences_are_detected() {
    let a = acs5_skin();
    let mut out = Vec::new();
    compare_content(&a, &a, "gleich", &mut out);
    assert!(out.is_empty());
    let mut b = a.clone();
    b.resources[3].data[100] ^= 1;
    b.resources[4].name = "Anders.ttf".into();
    b.resources[5].kind = ResourceKind::Layout;
    b.info.as_mut().unwrap().author = "X".into();
    b.info.as_mut().unwrap().preview = None;
    compare_content(&a, &b, "t", &mut out);
    assert_eq!(out.len(), 5, "{out:?}");
    assert!(out.iter().any(|d| d.contains("Byte 100")));
    let mut c = a.clone();
    c.resources.pop();
    let mut out = Vec::new();
    compare_content(&a, &c, "t", &mut out);
    assert_eq!(out.len(), 1);
}

#[test]
fn unreadable_source_is_an_error_and_fuzz_never_panics() {
    assert!(roundtrip(b"kein Skin", &KEY).is_err());
    let f = write_acs5(&acs5_skin(), &KEY).unwrap().data;
    fuzz(&f[..f.len().min(400)], 7, |d| roundtrip(d, &KEY));
}
