//! Synthetischer Test-Skin (nur für Tests, selbst erzeugt, keine fremden Daten): Formular
//! `AIMPMainForm` mit einem Container (Bild mit durchsichtiger und halbdurchsichtiger Ecke),
//! drei Knöpfen und einem Dock-Bereich, in dem das Formular `PlaylistFrame` eingebettet ist.
//! Anfangsgröße 120×58 (oben 50, Playlist 8 hoch nach ihrem Bild).
//!
//! Knöpfe (je 20×20, 4 Einzelbilder [`PLAY_LOOK`], Testversion T3): `Play` bei (30, 10) an
//! `acPlayerPlayPause`, `Exit` bei (60, 10) an `acMainExit`, `Opt` bei (90, 10) an `acOptions`
//! (von JamPlayer nicht unterstützt). T7 (Smoke-Test): `Stop` bei (30, 34) an `acPlayerStop`,
//! `Next` bei (90, 34) an `acPlayerNextTrack`, je 20×14. Freie Fläche z. B. bei (5, 40).
#![allow(dead_code)]

use jam_skin_format::image::{
    write_aclimg32, Draw, DrawFlags, ImageFormat, Layout, Orientation, Pixels, SkinImage,
    StretchMode,
};
use jam_skin_format::xml::{write_sxml, Element};
use jam_skin_format::{write_acs5, Resource, ResourceKind, Skin};

/// Anfangsgröße des Hauptformulars.
pub const SIZE: (u32, u32) = (120, 58);

/// Deckende Farbe als BGRA-Pixel.
pub const fn px(r: u8, g: u8, b: u8) -> [u8; 4] {
    [b, g, r, 255]
}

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

fn item(class: &str, name: &str, props: Vec<Element>) -> Element {
    let mut p = Element::new("properties");
    p.children = props;
    Element::new("item")
        .attr("class", class)
        .attr("name", name)
        .child(p)
}

fn layout(items: Vec<Element>) -> Element {
    let mut it = Element::new("items");
    it.children = items;
    Element::new("layout").child(it)
}

/// Einzelbilder der Knöpfe: normal, Maus darüber, gedrückt, nicht verfügbar.
pub const PLAY_LOOK: [[u8; 4]; 4] = [px(0, 160, 0), px(0, 200, 0), px(0, 100, 0), px(50, 50, 50)];

/// Knopf `name` bei (x, 10), 20×20, gebunden an die Aktion `action`.
fn button(name: &str, x: i32, action: &str) -> Element {
    button_at(name, (x, 10, 20, 20), action)
}

/// Knopf `name` bei (x, y) in der Größe w×h, gebunden an die Aktion `action`.
fn button_at(name: &str, (x, y, w, h): (i32, i32, i32, i32), action: &str) -> Element {
    Element::new("control")
        .attr("class", "Button")
        .attr("name", name)
        .child(
            Element::new("properties")
                .child(
                    Element::new("property")
                        .attr("name", "PlaceInfo")
                        .attr("anchors", "1,1,0,0")
                        .attr("margins", format!("{x},{y},0,0"))
                        .attr("Size", format!("{w},{h}")),
                )
                .child(prop("Skin", "Play"))
                .child(prop("FramesPerState", "4"))
                .child(
                    Element::new("property").attr("name", "Bindings").child(
                        Element::new("link")
                            .attr("Source", action)
                            .attr("SourcePin", "Action")
                            .attr("TargetPin", "Action"),
                    ),
                ),
        )
}

/// Der Test-Skin als Modell.
pub fn skin() -> Skin {
    skin_variant(None, None)
}

/// Wie [`skin`], der obere Container mit `SizeMaximal` (z. B. `"400,0"`: nur die Breite
/// begrenzt, wie einige Skins; BUG-010).
pub fn skin_with_top_max(max: Option<&str>) -> Skin {
    skin_variant(max, None)
}

/// Wie [`skin`], mit `AllowResizeBy<attr> = False` am Wurzelcontainer (`"Width"`: Breite
/// fest, Höhe frei, wie Fantasy; BUG-010).
pub fn skin_fixed(attr: &str) -> Skin {
    skin_variant(None, Some(attr))
}

fn skin_variant(max: Option<&str>, fixed: Option<&str>) -> Skin {
    let mut top_props = vec![prop("Alignment", "laTop"), prop("Texture", "Top")];
    if let Some(m) = max {
        top_props.push(prop("SizeMaximal", m));
    }
    let mut top = item("LayoutContainer", "Top", top_props);
    top.children.push(
        Element::new("controls")
            .child(button("Play", 30, "acPlayerPlayPause"))
            .child(button("Exit", 60, "acMainExit"))
            .child(button("Opt", 90, "acOptions"))
            .child(button_at("Stop", (30, 34, 20, 14), "acPlayerStop"))
            .child(button_at("Next", (90, 34, 20, 14), "acPlayerNextTrack")),
    );
    let site = item(
        "LayoutDockSite",
        "Site",
        vec![
            prop("Alignment", "laClient"),
            prop("SizeMinimal", "120,40"),
            Element::new("property")
                .attr("name", "AllowedForms")
                .attr("value", "PlaylistFrame")
                .attr("default", "PlaylistFrame")
                .child(Element::new("form").attr("name", "PlaylistFrame")),
        ],
    );
    let mut main = layout(vec![top, site]);
    if let Some(a) = fixed {
        main = main.attr(format!("AllowResizeBy{a}"), "False");
    }
    let playlist = layout(vec![item(
        "LayoutContainer",
        "PL",
        vec![prop("Alignment", "laClient"), prop("Texture", "PL")],
    )]);
    let schema = Element::new("skin").child(
        Element::new("forms")
            .child(Element::new("form").attr("name", "AIMPMainForm"))
            .child(Element::new("form").attr("name", "PlaylistFrame")),
    );
    let mut s = Skin::new(None);
    // Oben: grau, Ecke oben links durchsichtig, daneben halbdurchsichtig (vormultipliziert).
    s.resources
        .push(image("Top", 120, 50, 1, |_, x, y| match (x, y) {
            (0..10, 0..10) => [0; 4],
            (10..20, 0..10) => [0, 0, 100, 128],
            _ => px(128, 128, 128),
        }));
    s.resources
        .push(image("Play", 20, 20, 4, |k, _, _| PLAY_LOOK[k as usize]));
    s.resources
        .push(image("PL", 8, 8, 1, |_, _, _| px(0, 0, 255)));
    for (name, d) in [
        ("Schema", schema),
        ("AIMPMainForm", main),
        ("PlaylistFrame", playlist),
    ] {
        s.resources.push(Resource {
            kind: ResourceKind::Layout,
            name: name.into(),
            data: write_sxml(&d).unwrap(),
        });
    }
    s
}

/// Der Test-Skin als ACS5-Datei.
pub fn acs5() -> Vec<u8> {
    write_acs5(&skin(), &[7u8; 16]).unwrap().data
}

/// [`skin_fixed`] als ACS5-Datei.
pub fn acs5_fixed(attr: &str) -> Vec<u8> {
    write_acs5(&skin_fixed(attr), &[7u8; 16]).unwrap().data
}

/// [`skin_with_top_max`] als ACS5-Datei.
pub fn acs5_with_top_max(max: &str) -> Vec<u8> {
    write_acs5(&skin_with_top_max(Some(max)), &[7u8; 16])
        .unwrap()
        .data
}
