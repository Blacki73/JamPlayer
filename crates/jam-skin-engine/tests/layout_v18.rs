//! `docs/spec/skin-layout.md` v0.18 §7.16 (`Slider`, `SliderMasked`), §7.17
//! (`CoverArtDisplay` ohne Cover) und `skin-data-providers.md` v0.16 §10 (Ruhewerte der
//! Schieberegler). Alle Daten synthetisch.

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
const GRAY: [u8; 4] = px(128, 128, 128);
const CLEAR: [u8; 4] = [0; 4];

fn prop(name: &str, value: &str) -> Element {
    Element::new("property")
        .attr("name", name)
        .attr("value", value)
}

/// Bild mit `n` Einzelbildern fw × fh nebeneinander; Pixel aus `f(Einzelbild, x, y)`.
fn frames(name: &str, fw: u32, fh: u32, n: u32, f: impl Fn(u32, u32, u32) -> [u8; 4]) -> Resource {
    let mut data = Vec::new();
    for y in 0..fh {
        for x in 0..fw * n {
            data.extend_from_slice(&f(x / fw, x % fw, y));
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

/// Steuerelement `class` bei (x, y) w × h mit Eigenschaften und optionalem Binding
/// `source.pin` → `Action`.
fn control(
    class: &str,
    name: &str,
    r: (i32, i32, i32, i32),
    props: Vec<Element>,
    action: Option<(&str, &str)>,
) -> Element {
    let mut p = Element::new("properties").child(
        Element::new("property")
            .attr("name", "PlaceInfo")
            .attr("anchors", "1,1,0,0")
            .attr("margins", format!("{},{},0,0", r.0, r.1))
            .attr("Size", format!("{},{}", r.2, r.3)),
    );
    p.children.extend(props);
    if let Some((source, pin)) = action {
        p = p.child(
            Element::new("property").attr("name", "Bindings").child(
                Element::new("link")
                    .attr("Source", source)
                    .attr("SourcePin", pin)
                    .attr("TargetPin", "Action"),
            ),
        );
    }
    Element::new("control")
        .attr("class", class)
        .attr("name", name)
        .child(p)
}

fn render(controls: Vec<Element>, extra: Vec<Resource>, size: (u32, u32)) -> (Form, Surface) {
    let mut c = Element::new("controls");
    c.children = controls;
    let root = Element::new("item")
        .attr("class", "LayoutContainer")
        .attr("name", "Root")
        .child(Element::new("properties").child(prop("Alignment", "laClient")))
        .child(c);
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
    s.resources.extend(extra);
    let mut f = Form::load(&s, "Main").unwrap();
    f.layout(size);
    let mut sf = Surface::new(size.0, size.1).unwrap();
    f.render(&mut sf);
    (f, sf)
}

fn at(s: &Surface, x: i32, y: i32) -> [u8; 4] {
    s.pixel(x, y).unwrap()
}

/// Bahn grau (Einzelbild 0), Fortschritt grün (1) und gegebenenfalls blau (2).
fn track(name: &str, n: u32) -> Resource {
    frames(name, 4, 4, n, |k, _, _| [GRAY, GREEN, BLUE][k as usize])
}

/// Waagerechter Slider bei x 5 mit Lautstärke (0,8), Bahn mit `n` Einzelbildern, Schieber
/// rot tw × th.
fn volume(w: i32, h: i32, tw: u32, th: u32, n: u32) -> Surface {
    let s = control(
        "Slider",
        "V",
        (5, 0, w, h),
        vec![prop("Skin", "Track"), prop("SkinThumb", "Thumb")],
        Some(("prvVolume", "Action")),
    );
    let (f, sf) = render(
        vec![s],
        vec![track("Track", n), frames("Thumb", tw, th, 1, |_, _, _| RED)],
        (220, 20),
    );
    assert!((f.slider_position(idx(&f, "V")) - 0.8).abs() < 1e-9);
    sf
}

/// Belege §7.16: x = round(0,8 · (W − tw)); Fortschritt bis zur Schiebermitte.
#[test]
fn slider_thumb_positions_from_volume() {
    for (w, tw, x) in [
        (160, 12, 118),
        (94, 21, 58),
        (196, 53, 114),
        (54, 16, 30),
        (70, 9, 49),
        (65, 12, 42),
    ] {
        let sf = volume(w, 10, tw as u32, 10, 2);
        let x0 = 5 + x;
        assert_eq!(at(&sf, x0, 5), RED, "W {w}, tw {tw}: Schieber bei {x}");
        assert_eq!(at(&sf, x0 + tw - 1, 5), RED, "W {w}");
        assert_eq!(
            at(&sf, x0 - 1, 5),
            GREEN,
            "W {w}: Fortschritt vor dem Schieber"
        );
        assert_eq!(at(&sf, 5, 5), GREEN, "W {w}: Fortschritt ab dem Rand");
        assert_eq!(at(&sf, x0 + tw, 5), GRAY, "W {w}: Bahn hinter dem Schieber");
        assert_eq!(at(&sf, 5 + w - 1, 5), GRAY, "W {w}");
    }
}

/// Fortschritt links bis zur Schiebermitte beschnitten: mit halbdurchsichtigem Schieber
/// sichtbar. W 70, tw 10 → x 48, Mitte 53.
#[test]
fn slider_progress_clipped_at_thumb_center() {
    let s = control(
        "Slider",
        "V",
        (0, 0, 70, 10),
        vec![prop("Skin", "Track"), prop("SkinThumb", "Thumb")],
        Some(("prvVolume", "Action")),
    );
    let (_, sf) = render(
        vec![s],
        vec![
            track("Track", 2),
            frames("Thumb", 10, 10, 1, |_, _, _| CLEAR),
        ],
        (70, 10),
    );
    assert_eq!(at(&sf, 52, 5), GREEN);
    assert_eq!(at(&sf, 53, 5), GRAY);
    // nur ein Einzelbild: kein Fortschritt
    let sf = volume(70, 10, 9, 10, 1);
    assert_eq!(at(&sf, 5, 5), GRAY);
    assert_eq!(at(&sf, 5 + 48, 5), GRAY);
    assert_eq!(at(&sf, 5 + 49, 5), RED);
}

/// Schieber senkrecht mittig mit round: H 14, th 13 → +1 (WMP11Beta).
#[test]
fn slider_thumb_vertically_centered() {
    let sf = volume(65, 14, 12, 13, 2);
    assert_eq!(at(&sf, 5 + 42, 0), GREEN);
    assert_eq!(at(&sf, 5 + 42, 1), RED);
    assert_eq!(at(&sf, 5 + 42, 13), RED);
}

/// Senkrecht (10×30 ohne `Orientation`), `Segmentation` 5: 0,8 · 30 = 24 → 20 px Fortschritt
/// von unten; Einzelbild 2 nicht gezeichnet.
#[test]
fn vertical_slider_with_segmentation() {
    let s = control(
        "Slider",
        "V",
        (0, 0, 10, 30),
        vec![prop("Skin", "Track"), prop("Segmentation", "5")],
        Some(("prvVolume", "Action")),
    );
    let (_, sf) = render(vec![s], vec![track("Track", 3)], (10, 30));
    for y in 0..10 {
        assert_eq!(at(&sf, 5, y), GRAY, "y {y}");
    }
    for y in 10..30 {
        assert_eq!(at(&sf, 5, y), GREEN, "y {y}");
    }
}

/// `SliderMasked`: Einzelbild ⌊0,8 · (n − 1)⌋, 102 → 80, 23 → 17.
#[test]
fn slider_masked_frame_index() {
    let code = |k: u32| px(k as u8, 7, 9);
    for (n, want) in [(102u32, 80u32), (23, 17)] {
        let s = control(
            "SliderMasked",
            "M",
            (0, 0, 8, 8),
            vec![prop("Skin", "Masked")],
            Some(("prvVolume", "Action")),
        );
        let (_, sf) = render(
            vec![s],
            vec![frames("Masked", 2, 2, n, |k, _, _| code(k))],
            (8, 8),
        );
        assert_eq!(at(&sf, 4, 4), code(want), "n {n}");
    }
}

/// §7.17: `CoverArtDisplay` mit 3 Einzelbildern → Einzelbild 0, darüber Einzelbild 2
/// (links deckend blau, rechts durchsichtig); mit 2 Einzelbildern nur Einzelbild 0.
#[test]
fn cover_art_without_cover() {
    let cover = |n: u32| {
        frames("Cover", 10, 10, n, |k, x, _| match k {
            0 => GRAY,
            1 => CLEAR,
            _ if x < 5 => BLUE,
            _ => CLEAR,
        })
    };
    let c = control(
        "CoverArtDisplay",
        "C",
        (0, 0, 20, 20),
        vec![prop("Skin", "Cover")],
        None,
    );
    let (_, sf) = render(vec![c.clone()], vec![cover(3)], (20, 20));
    assert_eq!(at(&sf, 2, 10), BLUE);
    assert_eq!(at(&sf, 15, 10), GRAY);
    let (_, sf) = render(vec![c], vec![cover(2)], (20, 20));
    assert_eq!(at(&sf, 2, 10), GRAY);
}

/// §10 v0.16: Ruhewerte anderer Schieberegler (Balance Mitte, Effekte nach Vorgabe).
#[test]
fn slider_rest_positions() {
    let pos = |source: &str, pin: &str| {
        let s = control(
            "Slider",
            "V",
            (0, 0, 50, 10),
            vec![prop("Skin", "Track")],
            Some((source, pin)),
        );
        let (f, _) = render(vec![s], vec![track("Track", 2)], (50, 10));
        f.slider_position(idx(&f, "V"))
    };
    assert!((pos("prvBalance", "Action") - 0.5).abs() < 1e-9);
    assert!((pos("prvSpeed", "Action") - 0.2).abs() < 1e-9);
    assert!((pos("prvPitch", "Action") - 0.5).abs() < 1e-9);
    assert!(pos("prvEcho", "Action").abs() < 1e-9);
    assert!((pos("prvEqualizer", "Band3") - 0.5).abs() < 1e-9);
    assert!(pos("prvPlayerState", "Action").abs() < 1e-9);
}

fn idx(f: &Form, name: &str) -> usize {
    f.nodes()
        .iter()
        .position(|n| n.name.as_deref() == Some(name))
        .unwrap()
}
