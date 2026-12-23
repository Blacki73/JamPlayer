//! Tests des Textur-Editors (Logik): Einzelbilder, Grenzen, Schreiben nach der Schreiberregel,
//! Vorschau gegen das Ruhebild der Engine, DPI-Varianten, Rückgängig. Nur eigene Testdaten.

use super::*;
use crate::edit::{History, Step};
use crate::res::testdata as td;
use crate::testskin;
use jam_skin_engine::Form;
use jam_skin_format::image::{ImageFormat, Layout, Pixels};

/// Deckendes Muster (`w`·`n` × `h`), je Einzelbild andere Farben, keine gleichen Zeilen/Spalten.
fn pattern_image(w: u32, h: u32, n: u32) -> SkinImage {
    let mut data = Vec::new();
    for y in 0..h {
        for x in 0..w * n {
            let (k, fx) = (x / w, x % w);
            data.extend_from_slice(&[
                (fx * 23 + y * 7) as u8,
                (40 * k + y * 19) as u8,
                (fx * y * 5 + 30) as u8,
                255,
            ]);
        }
    }
    SkinImage {
        source: ImageFormat::Aclimg32,
        version: 1,
        pixels: Some(Pixels {
            format: Pixels::detect_format(&data),
            width: w * n,
            height: h,
            data,
            compressed: true,
        }),
        layout: Some(Layout {
            orientation: Orientation::Horizontal,
            frame_count: n,
            ..Layout::default()
        }),
        draw: Some(Draw::default()),
        fram: None,
        ifam: None,
        xdpi: Some(96),
        legacy: None,
        extra_chunks: Vec::new(),
        chunk_order: Vec::new(),
    }
}

/// Testskin mit `img` als `Btn` (Skin von `Play`).
fn skin_with_btn(img: &SkinImage) -> (Skin, usize) {
    let mut s = testskin::skin();
    let i = s.resources.iter().position(|r| r.name == "Btn").unwrap();
    s.resources[i].data = write_aclimg32(img).unwrap();
    (s, i)
}

/// Einzelbilder: Größe nach Anzahl und Richtung, Grenzen.
#[test]
fn frame_split() {
    let img = pattern_image(10, 8, 4);
    let s = TexSettings::of(&img);
    assert_eq!((s.width, s.height, s.frames), (40, 8, 4));
    assert_eq!(s.frame_size(), (10, 8));
    let t = apply(&s, Field::Frames, "3").unwrap();
    assert_eq!(t.frame_size(), (13, 8));
    let t = apply(&s, Field::Orientation, "Vertical").unwrap();
    assert_eq!(t.frame_size(), (40, 2));
    // Einzelbilder in der Engine: Rechtecke nach ⌊Größe/n⌋
    let w = write_settings(&img, &apply(&s, Field::Frames, "3").unwrap());
    assert_eq!(w.frame_rect(2).unwrap().x, 26);
    assert!(apply(&s, Field::Frames, "0").is_err());
    assert!(apply(&s, Field::Frames, "41").is_err());
    assert!(apply(&s, Field::Frames, "x").is_err());
}

/// Ränder und Kachelbereiche: Grenzen je Einzelbild; Schreiberregel für `draw`.
#[test]
fn margins_limits_and_draw_flags() {
    let img = pattern_image(10, 8, 4);
    let s = TexSettings::of(&img);
    assert!(apply(&s, Field::Margins, "5,4,5,4").is_ok());
    let e = apply(&s, Field::Margins, "6,0,5,0").unwrap_err();
    assert!(e.contains("10"), "{e}");
    assert!(apply(&s, Field::Margins, "1,2,3").is_err());
    assert!(apply(&s, Field::Margins, "-1,0,0,0").is_err());
    assert!(apply(&s, Field::TileAreas, "2,3,6,4").is_ok());
    assert!(apply(&s, Field::TileAreas, "2,3,6,5").is_err());
    // Content Offsets dürfen negativ sein
    assert!(apply(&s, Field::Offsets, "-2,1,0,3").is_ok());
    let t = apply(&s, Field::Margins, "2,2,2,2").unwrap();
    let w = write_settings(&img, &t);
    assert_eq!(w.draw.unwrap().flags.0, 3);
    let t = apply(&t, Field::SizeMode, "TileAreas").unwrap();
    assert_eq!(write_settings(&img, &t).draw.unwrap().flags.0, 7);
    let t = apply(&s, Field::Stretch, "Tile").unwrap();
    let w = write_settings(&img, &t);
    assert_eq!(
        w.draw.unwrap(),
        Draw::for_new_image(Margins::default(), false, StretchMode::Tile)
    );
    // Wert als Text wie im Editor
    assert_eq!(
        Field::Margins.value(&TexSettings::of(&write_settings(
            &img,
            &apply(&s, Field::Margins, "1,2,3,4").unwrap()
        ))),
        "1,2,3,4"
    );
}

/// `fram`/`ifam` passen sich der Anzahl an.
#[test]
fn frame_tables_follow_count() {
    let mut img = pattern_image(10, 8, 4);
    img.fram = Some(jam_skin_format::image::FrameValues {
        a: 1,
        b: 3,
        values: vec![1, 2, 0, 1],
    });
    img.ifam = Some(jam_skin_format::image::FrameColors {
        a: 0,
        b: 3,
        entries: vec![(1, 1); 4],
    });
    let s = TexSettings::of(&img);
    let w = write_settings(&img, &apply(&s, Field::Frames, "2").unwrap());
    assert_eq!(w.fram.as_ref().unwrap().values, [1, 2]);
    assert_eq!(w.fram.as_ref().unwrap().b, 1);
    assert_eq!(w.ifam.as_ref().unwrap().entries.len(), 2);
    let back = read_image(&write_aclimg32(&w).unwrap()).unwrap();
    assert_eq!(back.frame_count(), 2);
}

/// 9-Slice, Kacheln und Tile Areas: Vorschau = Ruhebild der Engine im Rechteck von `Play`.
#[test]
fn render_matches_engine() {
    let base = pattern_image(10, 10, 4);
    let s = TexSettings::of(&base);
    for (field, v) in [
        (Field::Margins, "3,3,3,3"),
        (Field::Margins, "4,2,1,5"),
        (Field::Stretch, "Tile"),
        (Field::TileAreas, "3,4,0,0"),
    ] {
        let mut t = apply(&s, field, v).unwrap();
        if field == Field::TileAreas {
            t = apply(&t, Field::SizeMode, "TileAreas").unwrap();
        }
        if field == Field::Stretch {
            t = apply(&t, Field::Margins, "2,2,2,2").unwrap();
        }
        let img = write_settings(&base, &t);
        let (skin, _) = skin_with_btn(&img);
        let mut f = Form::load(&skin, "AIMPMainForm").unwrap();
        let size = f.initial_size();
        f.layout(size);
        let mut rest = Surface::new(size.0, size.1).unwrap();
        f.render(&mut rest);
        let (px, py, pw, ph) = testskin::PLAY;
        let got = render(&img, 0, pw as u32, ph as u32, false).unwrap();
        let mut diff = 0;
        for y in 0..ph {
            for x in 0..pw {
                if rest.pixel(px + x, py + y) != got.pixel(x, y) {
                    diff += 1;
                }
            }
        }
        assert_eq!(diff, 0, "{field:?} = {v}");
    }
}

/// Änderung über den Verlauf; Anzahl und Streckmodus gelten für alle Varianten.
#[test]
fn set_field_with_history_and_variants() {
    let base = pattern_image(10, 10, 4);
    let (mut skin, i) = skin_with_btn(&base);
    let before = skin.resources.clone();
    let mut h = History::default();
    let ch = set_field(&skin, i, Field::Margins, "2,2,2,2").unwrap();
    assert_eq!(ch.len(), 1);
    h.push(&mut skin, Step::new("Ränder", ch));
    assert_eq!(image_at(&skin, i).unwrap().margins().left, 2);
    // gleicher Wert: keine Änderung
    assert!(set_field(&skin, i, Field::Margins, "2,2,2,2")
        .unwrap()
        .is_empty());
    h.undo(&mut skin);
    assert_eq!(skin.resources, before);
    h.redo(&mut skin);
    // Variante 192 dpi importieren: Ränder skaliert, Bildsatz angelegt
    let png = td::png(80, 20, &td::pattern(80, 20, false));
    let (ch, name) = import_variant(&skin, i, 192, "groß.png", &png).unwrap();
    assert_eq!(name, "Btn-192");
    assert_eq!(ch.len(), 2);
    h.push(&mut skin, Step::new("Variante", ch));
    let vars = variants(&skin, i);
    assert_eq!(
        vars.iter()
            .map(|v| (v.dpi, v.name.as_str(), v.index.is_some()))
            .collect::<Vec<_>>(),
        [
            (96, "Btn", true),
            (120, "Btn-120", false),
            (144, "Btn-144", false),
            (192, "Btn-192", true)
        ]
    );
    assert_eq!(missing(&skin, i), [120, 144]);
    let vi = vars[3].index.unwrap();
    let v = image_at(&skin, vi).unwrap();
    assert_eq!(
        (v.xdpi, v.frame_count(), v.margins().left),
        (Some(192), 4, 4)
    );
    // Bildsatz wie in skin-binary-xml §6
    let (si, set) = image_set(&skin, i).unwrap();
    assert_eq!(skin.resources[si].kind, ResourceKind::ImageSet);
    assert_eq!(skin.resources[si].name, "Btn");
    assert_eq!(
        set.variants
            .iter()
            .map(|v| (v.dpi, v.image.as_str()))
            .collect::<Vec<_>>(),
        [(96, "Btn"), (192, "Btn-192")]
    );
    // vom Variantenbild aus gesehen dieselben Varianten
    assert_eq!(variants(&skin, vi), vars);
    // Anzahl gilt für alle Varianten
    let ch = set_field(&skin, i, Field::Frames, "2").unwrap();
    assert_eq!(ch.len(), 2);
    h.push(&mut skin, Step::new("Anzahl", ch));
    assert_eq!(image_at(&skin, vi).unwrap().frame_count(), 2);
    // Export der Variante: PNG pixelgleich
    let out = res::export_bytes(&skin.resources[vi], true).unwrap();
    let back = jam_render::decode_png(&out).unwrap();
    assert_eq!((back.width, back.height), (80, 20));
    // alles zurück
    h.undo(&mut skin);
    h.undo(&mut skin);
    h.undo(&mut skin);
    assert_eq!(skin.resources, before);
    // falsche Größe: Ränder passen nicht
    let tiny = td::png(4, 4, &td::pattern(4, 4, false));
    let (mut s2, i2) = skin_with_btn(&write_settings(
        &base,
        &apply(&TexSettings::of(&base), Field::Margins, "3,3,3,3").unwrap(),
    ));
    assert!(import_variant(&s2, i2, 144, "klein.png", &tiny).is_err());
    let _ = &mut s2;
}

/// Pipette und Animation.
#[test]
fn pipette_and_animation() {
    let mut img = pattern_image(2, 1, 1);
    if let Some(p) = &mut img.pixels {
        p.data = vec![0, 0, 128, 128, 10, 20, 30, 255];
    }
    assert_eq!(pixel_argb(&img, 0, 0), Some(0x80FF_0000));
    assert_eq!(pixel_argb(&img, 1, 0), Some(0xFF1E_140A));
    assert_eq!(pixel_argb(&img, 2, 0), None);
    // Animator mit AnimationInterval
    let mut skin = testskin::skin();
    assert_eq!(animation_interval(&skin, "Btn"), None);
    let k = skin
        .resources
        .iter()
        .position(|r| r.name == "SecondForm" && r.kind == ResourceKind::Layout)
        .unwrap();
    let (enc, mut doc) = edit::read_doc(&skin.resources[k].data).unwrap();
    let anim = Element::new("control")
        .attr("class", "Animator")
        .attr("name", "Lichter")
        .child(
            Element::new("properties")
                .child(
                    Element::new("property")
                        .attr("name", "Skin")
                        .attr("value", "Btn"),
                )
                .child(
                    Element::new("property")
                        .attr("name", "AnimationInterval")
                        .attr("value", "250"),
                ),
        );
    doc.children[0].children[0]
        .children
        .iter_mut()
        .find(|c| c.name == "controls")
        .unwrap()
        .children
        .push(anim);
    skin.resources[k].data = edit::write_doc(enc, &doc).unwrap();
    assert_eq!(animation_interval(&skin, "Btn"), Some(250));
    assert_eq!(animation_interval(&skin, "Btn-144"), Some(250));
}
