//! `docs/spec/skin-layout.md` v0.17 §7.15: `Rating` im Ruhebild (5 Sterne). Alle Daten
//! synthetisch.

use jam_render::Surface;
use jam_skin_engine::Form;
use jam_skin_format::image::{
    write_aclimg32, Draw, DrawFlags, ImageFormat, Layout, Orientation, Pixels, SkinImage,
    StretchMode,
};
use jam_skin_format::xml::{write_sxml, Element};
use jam_skin_format::{Resource, ResourceKind, Skin};

/// Deckende Farbe als BGRA-Pixel.
const fn px(r: u8, g: u8, b: u8) -> [u8; 4] {
    [b, g, r, 255]
}

const RED: [u8; 4] = px(255, 0, 0);
const GREEN: [u8; 4] = px(0, 160, 0);
const BLUE: [u8; 4] = px(0, 0, 255);
const YELLOW: [u8; 4] = px(255, 255, 0);

fn prop(name: &str, value: &str) -> Element {
    Element::new("property")
        .attr("name", name)
        .attr("value", value)
}

/// Stern-Textur 80×19 mit 4 Einzelbildern à 20×19 nebeneinander. Einzelbild 0: rot mit einer
/// gelben Spalte am linken Rand; Einzelbilder 1–3 grün, blau, blau.
fn stars(name: &str) -> Resource {
    let (fw, fh, n) = (20u32, 19u32, 4u32);
    let mut data = Vec::new();
    for _ in 0..fh {
        for x in 0..fw * n {
            let c = match (x / fw, x % fw) {
                (0, 0) => YELLOW,
                (0, _) => RED,
                (1, _) => GREEN,
                _ => BLUE,
            };
            data.extend_from_slice(&c);
        }
    }
    let img = SkinImage {
        source: ImageFormat::Aclimg32,
        version: 1,
        pixels: Some(Pixels {
            format: Pixels::detect_format(&data),
            width: fw * n,
            height: fh,
            data,
            compressed: true,
        }),
        layout: Some(Layout {
            orientation: Orientation::Horizontal,
            frame_count: n,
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
    Resource {
        kind: ResourceKind::Image,
        name: name.into(),
        data: write_aclimg32(&img).unwrap(),
    }
}

/// Container 207×40 mit einem `Rating` (anchors 0,1,0,0, margins 54,2,53,8, Size 20,19).
fn rating_skin() -> Skin {
    let rating = Element::new("control")
        .attr("class", "Rating")
        .attr("name", "R")
        .child(
            Element::new("properties")
                .child(
                    Element::new("property")
                        .attr("name", "PlaceInfo")
                        .attr("anchors", "0,1,0,0")
                        .attr("margins", "54,2,53,8")
                        .attr("Size", "20,19"),
                )
                .child(prop("Skin", "Stars")),
        );
    let root = Element::new("item")
        .attr("class", "LayoutContainer")
        .attr("name", "P")
        .child(
            Element::new("properties")
                .child(prop("Alignment", "laClient"))
                .child(prop("SizeMinimal", "207,40")),
        )
        .child(Element::new("controls").child(rating));
    let doc = Element::new("layout").child(Element::new("items").child(root));
    let schema = Element::new("skin")
        .child(Element::new("forms").child(Element::new("form").attr("name", "Main")));
    let mut s = Skin::new(None);
    for (name, d) in [("Schema", schema), ("Main", doc)] {
        s.resources.push(Resource {
            kind: ResourceKind::Layout,
            name: name.into(),
            data: write_sxml(&d).unwrap(),
        });
    }
    s.resources.push(stars("Stars"));
    s
}

/// §7.15: Element x = 54, 100 breit (5 × 20), Höhe 19 ab y 2; fünfmal Einzelbild 0 bei
/// x 54, 74, 94, 114, 134.
#[test]
fn rating_draws_five_stars() {
    let s = rating_skin();
    let mut f = Form::load(&s, "Main").unwrap();
    f.layout((207, 40));
    let r = f.find("R").unwrap().rect;
    assert_eq!((r.x, r.y, r.w, r.h), (54, 2, 100, 19));
    let mut sf = Surface::new(207, 40).unwrap();
    f.render(&mut sf);
    let at = |x: i32, y: i32| sf.pixel(x, y).unwrap();
    for x0 in [54, 74, 94, 114, 134] {
        assert_eq!(at(x0, 10), YELLOW, "Stern bei {x0}");
        assert_eq!(at(x0 + 1, 10), RED, "Stern bei {x0}");
        assert_eq!(at(x0 + 19, 2), RED, "Stern bei {x0}");
        assert_eq!(at(x0 + 19, 20), RED, "Stern bei {x0}");
    }
    // außerhalb nichts; keine anderen Einzelbilder
    assert_eq!(at(53, 10)[3], 0);
    assert_eq!(at(154, 10)[3], 0);
    assert_eq!(at(100, 1)[3], 0);
    assert_eq!(at(100, 21)[3], 0);
}
