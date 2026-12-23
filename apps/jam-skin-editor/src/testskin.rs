//! Eigener Testskin des Editors (Z1, nur Tests, selbst erzeugt mit dem ACS5-Schreiber; keine
//! fremden Daten).
//!
//! `AIMPMainForm` (160×90): Container `Main` (`laClient`, Textur `Bg`) mit
//! - Knopf `Play` bei (10, 10) 20×20, `Skin = Btn`, `FramesPerState = 3` (Vorgabe 4:
//!   abweichend), `Hint = Spielen`, `OnClick = Klick`, Bindung an `acPlayerPlayPause`;
//! - Panel `Box` bei (50, 10) 40×30 mit Farbe [`BOX_COLOR`] und darin Knopf `Inner` bei (5, 5)
//!   10×10;
//! - senkrechte Bildlaufleiste `Bar` bei (100, 10) 8×60 (`Orientation = oVertical`).
//!
//! `SecondForm` (80×40): Container `Other` mit Textur `Bg2`. Ressourcen zusätzlich: `Unused`
//! (Bild ohne Verweis), Skript `Klick` (Platzhalterdaten), Schema-Gruppe `misc` mit
//! `Logo = Bg2`.
#![allow(dead_code)]

use jam_skin_format::image::{
    write_aclimg32, Draw, DrawFlags, ImageFormat, Layout, Orientation, Pixels, SkinImage,
    StretchMode,
};
use jam_skin_format::xml::{write_sxml, Element};
use jam_skin_format::{write_acs5, Resource, ResourceKind, Skin};

/// Lage des Knopfs `Play`.
pub const PLAY: (i32, i32, i32, i32) = (10, 10, 20, 20);
/// Lage des Panels `Box`.
pub const BOX: (i32, i32, i32, i32) = (50, 10, 40, 30);
/// Lage von `Inner` im Panel.
pub const INNER: (i32, i32, i32, i32) = (5, 5, 10, 10);
/// Farbe des Panels (ARGB).
pub const BOX_COLOR: u32 = 0xFF20_4080;
/// Größe des Hauptformulars.
pub const MAIN_SIZE: (u32, u32) = (160, 90);

fn image(name: &str, w: u32, h: u32, n: u32, f: impl Fn(u32, u32, u32) -> [u8; 4]) -> Resource {
    let mut data = Vec::new();
    for y in 0..h {
        for x in 0..w * n {
            data.extend_from_slice(&f(x / w, x % w, y));
        }
    }
    let img = SkinImage {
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

fn prop(name: &str, value: &str) -> Element {
    Element::new("property")
        .attr("name", name)
        .attr("value", value)
}

fn place((x, y, w, h): (i32, i32, i32, i32)) -> Element {
    Element::new("property")
        .attr("name", "PlaceInfo")
        .attr("anchors", "1,1,0,0")
        .attr("margins", format!("{x},{y},0,0"))
        .attr("Size", format!("{w},{h}"))
}

fn control(class: &str, name: &str, props: Vec<Element>, children: Vec<Element>) -> Element {
    let mut p = Element::new("properties");
    p.children = props;
    let mut c = Element::new("control")
        .attr("class", class)
        .attr("name", name)
        .child(p);
    if !children.is_empty() {
        let mut cs = Element::new("controls");
        cs.children = children;
        c = c.child(cs);
    }
    c
}

fn container(name: &str, texture: &str, controls: Vec<Element>) -> Element {
    let mut cs = Element::new("controls");
    cs.children = controls;
    let item = Element::new("item")
        .attr("class", "LayoutContainer")
        .attr("name", name)
        .child(
            Element::new("properties")
                .child(prop("Alignment", "laClient"))
                .child(prop("Texture", texture)),
        )
        .child(cs);
    Element::new("layout").child(Element::new("items").child(item))
}

const fn px(r: u8, g: u8, b: u8) -> [u8; 4] {
    [b, g, r, 255]
}

/// Der Testskin als Modell.
pub fn skin() -> Skin {
    skin_with(PLAY, BOX_COLOR)
}

/// Variante mit anderer Lage von `Play` und anderer Farbe von `Box` (erwartete Bilder in Z2).
pub fn skin_with(play_at: (i32, i32, i32, i32), box_color: u32) -> Skin {
    let play = control(
        "Button",
        "Play",
        vec![
            place(play_at),
            prop("Skin", "Btn"),
            prop("FramesPerState", "3"),
            prop("Hint", "Spielen"),
            prop("OnClick", "Klick"),
            Element::new("property").attr("name", "Bindings").child(
                Element::new("link")
                    .attr("Source", "acPlayerPlayPause")
                    .attr("SourcePin", "Action")
                    .attr("TargetPin", "Action"),
            ),
        ],
        vec![],
    );
    let inner = control(
        "Button",
        "Inner",
        vec![
            place(INNER),
            prop("Skin", "Btn"),
            prop("FramesPerState", "3"),
        ],
        vec![],
    );
    let boxp = control(
        "Panel",
        "Box",
        vec![
            place(BOX),
            Element::new("property")
                .attr("name", "Color")
                .child(prop("Value", &box_color.to_string())),
        ],
        vec![inner],
    );
    let bar = control(
        "ScrollBar",
        "Bar",
        vec![
            place((100, 10, 8, 60)),
            prop("Orientation", "oVertical"),
            prop("Skin", "Btn"),
        ],
        vec![],
    );
    let main = container("Main", "Bg", vec![play, boxp, bar]);
    let second = container("Other", "Bg2", vec![]);
    let schema = Element::new("skin")
        .child(Element::new("properties").child(Element::new("misc").child(prop("Logo", "Bg2"))))
        .child(
            Element::new("forms")
                .child(Element::new("form").attr("name", "AIMPMainForm"))
                .child(Element::new("form").attr("name", "SecondForm")),
        );
    let mut s = Skin::new(None);
    let (w, h) = MAIN_SIZE;
    s.resources.push(image("Bg", w, h, 1, |_, x, _| {
        if x < 80 {
            px(90, 90, 90)
        } else {
            px(60, 70, 80)
        }
    }));
    s.resources.push(image("Btn", 10, 10, 4, |k, _, _| {
        [px(0, 160, 0), px(0, 200, 0), px(0, 100, 0), px(50, 50, 50)][k as usize]
    }));
    s.resources
        .push(image("Bg2", 80, 40, 1, |_, _, _| px(200, 100, 0)));
    s.resources
        .push(image("Unused", 4, 4, 1, |_, _, _| [0, 0, 128, 128]));
    s.resources.push(Resource {
        kind: ResourceKind::Script,
        name: "Klick".into(),
        data: b"kein echtes Skript".to_vec(),
    });
    for (name, d) in [
        ("Schema", schema),
        ("AIMPMainForm", main),
        ("SecondForm", second),
    ] {
        s.resources.push(Resource {
            kind: ResourceKind::Layout,
            name: name.into(),
            data: write_sxml(&d).unwrap(),
        });
    }
    s
}

/// Der Testskin als ACS5-Datei.
pub fn acs5() -> Vec<u8> {
    write_acs5(&skin(), &[5u8; 16]).unwrap().data
}

/// Variante als ACS5-Datei.
pub fn acs5_with(play_at: (i32, i32, i32, i32), box_color: u32) -> Vec<u8> {
    write_acs5(&skin_with(play_at, box_color), &[5u8; 16])
        .unwrap()
        .data
}
