//! Vollständiger synthetischer ACS5-Skin mit gültigen Ressourcen aller Formate.
//! Mit `JAM_SKIN_TEST_OUT=<pfad>` wird die Datei zusätzlich geschrieben (für skin-dump).

mod common;
use common::*;

use jam_skin_format::image::{read_image, write_aclimg32};
use jam_skin_format::script::{read_program, write_fsxml, Node};
use jam_skin_format::xml::{read_sxml, write_sxml, Element, ImageSet};
use jam_skin_format::{read_skin, write_acs5, Resource, ResourceKind, Skin, SkinInfo};

fn build() -> Skin {
    let px = test_pixels(8, 4);
    let img = aclimg(&[
        (b"bits", bits(3, 8, 4, &px)),
        (b"draw", draw(1, 0)),
        (b"layt", layt(0, 2, [1, 1, 1, 1], [0; 4], 0, [0; 4])),
        (b"fram", fram(0, 0, &[0, 0])),
        (b"XDPI", xdpi(96)),
    ]);
    let img144 = {
        let mut i = read_image(&img).unwrap();
        i.xdpi = Some(144);
        write_aclimg32(&i).unwrap()
    };
    let set = Element::new("imageSet")
        .child(
            Element::new("image")
                .attr("dpi", "96")
                .with_text("Btn.Skin"),
        )
        .child(
            Element::new("image")
                .attr("dpi", "144")
                .with_text("Btn.Skin-144"),
        );
    let layout = Element::new("layout")
        .attr("ID", "AIMPMainForm")
        .child(Element::new("button").attr("Skin", "Btn.Skin"));
    let script = Node::new("program")
        .child(
            Node::new("procedure")
                .child(
                    Node::new("name")
                        .attr("text", "Execute")
                        .attr("pos", "1:11"),
                )
                .child(Node::new("compoundstmt").child(Node::new("exit"))),
        )
        .child(Node::new("compoundstmt"))
        .child(Node::new("types"));
    let mut s = Skin::new(Some(SkinInfo {
        name: "Synthetisch".into(),
        author: "JamPlayer-Tests".into(),
        description: "Selbst erzeugt\r\nnach docs/spec".into(),
        preview: Some(bmp32(120, 90)),
        meta: Vec::new(),
    }));
    let mut add = |kind, name: &str, data: Vec<u8>| {
        s.resources.push(Resource {
            kind,
            name: name.into(),
            data,
        })
    };
    add(ResourceKind::Image, "Btn.Skin", img);
    add(ResourceKind::Image, "Btn.Skin-144", img144);
    add(
        ResourceKind::ImageSet,
        "Btn.Skin",
        write_sxml(&set).unwrap(),
    );
    add(
        ResourceKind::Layout,
        "AIMPMainForm",
        write_sxml(&layout).unwrap(),
    );
    add(ResourceKind::Font, "Demo.ttf", vec![0, 1, 0, 0, 0, 0]);
    add(ResourceKind::Language, "Deutsch", {
        let mut v = vec![0xFF, 0xFE];
        for u in "[Sprache]\r\n".encode_utf16() {
            v.extend_from_slice(&u.to_le_bytes());
        }
        v
    });
    add(
        ResourceKind::Script,
        "AIMPMainForm",
        write_fsxml(&script).unwrap(),
    );
    s
}

#[test]
fn full_skin_all_resources_parse() {
    let s = build();
    let bytes = write_acs5(&s, &[0x42; 16]).unwrap().data;
    if let Ok(p) = std::env::var("JAM_SKIN_TEST_OUT") {
        std::fs::write(p, &bytes).unwrap();
    }
    let l = read_skin(&bytes).unwrap();
    assert!(l.warnings.is_empty());
    let sk = &l.skin;
    assert_eq!(sk, &s);
    let set = read_sxml(&sk.get(ResourceKind::ImageSet, "Btn.Skin").unwrap().data)
        .unwrap()
        .into_single_root()
        .unwrap();
    let set = ImageSet::from_element(&set).unwrap();
    assert!(set.check(sk, "Btn.Skin").is_empty());
    let chosen = set.select(144).unwrap();
    let img = read_image(&sk.get(ResourceKind::Image, &chosen.image).unwrap().data).unwrap();
    assert_eq!(img.xdpi, Some(144));
    assert_eq!(img.frame_rect(1).unwrap().x, 4);
    let prog = read_program(&sk.get(ResourceKind::Script, "AIMPMainForm").unwrap().data).unwrap();
    assert!(prog.entry_point().is_some());
}

/// Skin mit einer fehlerhaften und einer nicht unterstützten Ressource neben gültigen.
/// Mit `JAM_SKIN_TEST_OUT_MIXED=<pfad>` wird er geschrieben (skin-dump --verify muss alle
/// Ressourcen prüfen, RLE-BMP nur als Warnung melden und wegen des Skripts Exit-Code 1 liefern).
#[test]
fn mixed_skin_for_dump() {
    let mut s = build();
    let mut rle = bmp32(2, 1);
    rle[30..34].copy_from_slice(&1u32.to_le_bytes()); // Kompression 1 (RLE8)
    s.resources.push(Resource {
        kind: ResourceKind::Unknown(9),
        name: "menu.bmp".into(),
        data: rle,
    });
    let broken =
        Node::new("program").child(Node::new("compoundstmt").child(Node::new("whilestmt")));
    s.resources.push(Resource {
        kind: ResourceKind::Script,
        name: "Kaputt".into(),
        data: write_fsxml(&broken).unwrap(),
    });
    let bytes = write_acs5(&s, &[0x24; 16]).unwrap().data;
    if let Ok(p) = std::env::var("JAM_SKIN_TEST_OUT_MIXED") {
        std::fs::write(p, &bytes).unwrap();
    }
    let l = read_skin(&bytes).unwrap();
    assert_eq!(l.skin.resources.len(), s.resources.len());
    assert!(read_program(&l.skin.get_by_name("Kaputt").unwrap().data).is_err());
}
