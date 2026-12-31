//! `docs/spec/skin-layout.md` v0.12: Restverteilung im Verhältnis der Wunschgrößen und
//! `SizeMaximal` mittig (§2.2, Testfälle 25 und 26) sowie `skin-image-formats.md` v1.5 §4.5
//! (einfarbige Einzelbilder). Testfall 19 (v0.12) steht in `layout_v09.rs`. Alle Daten
//! synthetisch.

use jam_render::{Rect, Surface};
use jam_skin_engine::Form;
use jam_skin_format::image::{
    write_aclimg32, Draw, DrawFlags, ImageFormat, Layout, Orientation, Pixels, SkinImage,
    StretchMode,
};
use jam_skin_format::xml::{write_sxml, Element};
use jam_skin_format::{Resource, ResourceKind, Skin};

fn prop(name: &str, value: &str) -> Element {
    Element::new("property")
        .attr("name", name)
        .attr("value", value)
}

fn props(list: &[(&str, &str)], extra: Vec<Element>) -> Element {
    let mut p = Element::new("properties");
    p.children = list.iter().map(|(n, v)| prop(n, v)).collect();
    p.children.extend(extra);
    p
}

fn item(class: &str, name: &str, list: &[(&str, &str)], extra: Vec<Element>) -> Element {
    Element::new("item")
        .attr("class", class)
        .attr("name", name)
        .child(props(list, extra))
}

fn with(mut el: Element, group: &str, children: Vec<Element>) -> Element {
    let mut c = Element::new(group);
    c.children = children;
    el.children.push(c);
    el
}

fn layout(items: Vec<Element>) -> Element {
    with(Element::new("layout"), "items", items)
}

fn skin(forms: Vec<(&str, Element)>, extra: Vec<Resource>) -> Skin {
    let mut f = Element::new("forms");
    for (name, _) in &forms {
        f = f.child(Element::new("form").attr("name", *name));
    }
    let mut s = Skin::new(None);
    s.resources.push(Resource {
        kind: ResourceKind::Layout,
        name: "Schema".into(),
        data: write_sxml(&Element::new("skin").child(f)).unwrap(),
    });
    for (name, doc) in forms {
        s.resources.push(Resource {
            kind: ResourceKind::Layout,
            name: name.into(),
            data: write_sxml(&doc).unwrap(),
        });
    }
    s.resources.extend(extra);
    s
}

fn rect(f: &Form, n: &str) -> Rect {
    f.find(n).unwrap_or_else(|| panic!("{n}")).rect
}

fn pixel(s: &Surface, x: i32, y: i32) -> [u8; 4] {
    let i = ((y as u32 * s.width() + x as u32) * 4) as usize;
    let d = s.data();
    [d[i], d[i + 1], d[i + 2], d[i + 3]]
}

const RED: [u8; 4] = [0, 0, 255, 255];
const NONE: [u8; 4] = [0, 0, 0, 0];

fn client(name: &str, list: &[(&str, &str)]) -> Element {
    let mut l = vec![("Alignment", "laClient")];
    l.extend(list.iter().copied());
    item("LayoutContainer", name, &l, vec![])
}

/// Testfall 25: Restplatz im Verhältnis der Wunschbreiten.
#[test]
fn case25_rest_by_preferred_size() {
    let make = |a: &str, b: &str| {
        let doc = layout(vec![
            client("A", &[("SizeMinimal", a)]),
            client("B", &[("SizeMinimal", b)]),
        ]);
        let s = skin(vec![("Main", doc)], vec![]);
        let mut f = Form::load(&s, "Main").unwrap();
        f.layout((1000, 50));
        (rect(&f, "A"), rect(&f, "B"))
    };
    assert_eq!(
        make("600,50", "200,50"),
        (Rect::new(0, 0, 750, 50), Rect::new(750, 0, 250, 50))
    );
    assert_eq!(
        make("600,50", "0,50"),
        (Rect::new(0, 0, 1000, 50), Rect::new(1000, 0, 0, 50))
    );
}

/// Beobachtungen aus §2.2: 579/318 bei 13 freien Pixeln, 579/128 bei 203; Bruchteile
/// abgeschnitten, der Rest an das letzte Kind; alle Wunschgrößen 0 → gleich verteilt.
#[test]
fn rest_rounding_and_zero_weights() {
    let widths = |a: &str, b: &str, total: u32| {
        let doc = layout(vec![
            client("A", &[("SizeMinimal", a)]),
            client("B", &[("SizeMinimal", b)]),
        ]);
        let s = skin(vec![("Main", doc)], vec![]);
        let mut f = Form::load(&s, "Main").unwrap();
        f.layout((total, 10));
        (rect(&f, "A").w, rect(&f, "B").w)
    };
    // 13·579/897 = 8,39 → 8; Rest 5 an B
    assert_eq!(widths("579,10", "318,10", 910), (587, 323));
    // 203·579/707 = 166,2 → 166 → 745; B 128 + 37 = 165 (Spec: „166“ ±1 durch Rundung)
    assert_eq!(widths("579,10", "128,10", 910), (745, 165));
    assert_eq!(widths("0,10", "0,10", 101), (50, 51));
}

/// Testfall 26: `SizeMaximal` kleiner als der Platz → mittig.
#[test]
fn case26_size_maximal_centered() {
    let doc = layout(vec![client("C", &[("SizeMaximal", "300,0")])]);
    let s = skin(vec![("Main", doc)], vec![]);
    let mut f = Form::load(&s, "Main").unwrap();
    f.layout((500, 100));
    assert_eq!(rect(&f, "C"), Rect::new(100, 0, 300, 100));
}

/// `SizeMaximal` bei mehreren Client-Kindern: mittig im zugeteilten Platz, quer ebenso.
#[test]
fn size_maximal_centered_among_clients() {
    let doc = layout(vec![
        client("A", &[("SizeMinimal", "100,10"), ("SizeMaximal", "110,40")]),
        client("B", &[("SizeMinimal", "100,10")]),
    ]);
    let s = skin(vec![("Main", doc)], vec![]);
    let mut f = Form::load(&s, "Main").unwrap();
    f.layout((300, 100));
    // je 150 zugeteilt; A 110 breit mittig (+20), 40 hoch mittig (+30)
    assert_eq!(rect(&f, "A"), Rect::new(20, 30, 110, 40));
    assert_eq!(rect(&f, "B"), Rect::new(150, 0, 150, 100));
}

/// `skin-image-formats.md` §4.5 v1.5/v1.12 (BUG-130): ein einfarbiges Einzelbild füllt das
/// ganze Ziel, auch bei Streckmodus „mittig“ – bei ACS5 nur mit `ifam` X = Y; ohne `ifam` oder
/// mit X ≠ Y bleibt es mittig. Umgewandelte ACS3/ACS4-Skins (Stufe gesetzt) prüfen die Pixel
/// (die Umwandlung setzt X = Y). Ein mehrfarbiges bleibt mittig.
#[test]
fn uniform_frame_fills_target() {
    let render = |pixels: Vec<[u8; 4]>, ifam: Option<(u32, u32)>, stage: Option<u8>| {
        let doc = layout(vec![client("T", &[("Texture", "Img")])]);
        let mut img = image_raw("Img", 4, 4, pixels, StretchMode::Center);
        if let Some(xy) = ifam {
            let mut i = jam_skin_format::image::read_image(&img.data).unwrap();
            i.ifam = Some(jam_skin_format::image::FrameColors {
                a: 0,
                b: 1,
                entries: vec![xy],
            });
            img.data = jam_skin_format::image::write_aclimg32(&i).unwrap();
        }
        let mut s = skin(vec![("Main", doc)], vec![img]);
        s.compatibility_mode = stage;
        let mut f = Form::load(&s, "Main").unwrap();
        f.layout((16, 32));
        let mut sf = Surface::new(16, 32).unwrap();
        f.render(&mut sf);
        sf
    };
    let fills = |sf: &Surface| {
        [(0, 0), (15, 31), (8, 2), (0, 31)]
            .iter()
            .all(|&(x, y)| pixel(sf, x, y) == RED)
    };
    let centred = |sf: &Surface| {
        pixel(sf, 0, 0) == NONE && pixel(sf, 6, 14) == RED && pixel(sf, 15, 31) == NONE
    };
    // ACS5 mit ifam X = Y = Farbe: Fläche
    let red = 0xFFFF_0000;
    assert!(fills(&render(vec![RED; 16], Some((red, red)), None)));
    // ACS5 mit X ≠ Y (Charm `Skin.Button.Delete.AccentResource`) oder ohne ifam: mittig
    assert!(centred(&render(
        vec![RED; 16],
        Some((red, 0xFFFF_FFFF)),
        None
    )));
    assert!(centred(&render(vec![RED; 16], None, None)));
    // umgewandelt aus ACS4/ACS3 ohne ifam: Pixelprüfung → Fläche
    assert!(fills(&render(vec![RED; 16], None, Some(4))));
    assert!(fills(&render(vec![RED; 16], None, Some(2))));
    let mut mixed = vec![RED; 16];
    mixed[0] = [0, 255, 0, 255];
    let sf = render(mixed, None, Some(4));
    assert_eq!(pixel(&sf, 0, 0), NONE);
    assert_eq!(pixel(&sf, 6, 14), [0, 255, 0, 255]);
    assert_eq!(pixel(&sf, 7, 15), RED);
}

/// BUG-130: `legacy_ifam` setzt X = Y = Farbe (ARGB) nur für einfarbige Einzelbilder.
#[test]
fn legacy_ifam_marks_uniform_frames() {
    let mut px = vec![RED; 16];
    let img = |px: Vec<[u8; 4]>| {
        jam_skin_format::image::read_image(&image_raw("I", 4, 4, px, StretchMode::Center).data)
            .unwrap()
    };
    let f = jam_skin_engine::legacy_ifam(&img(px.clone()));
    assert_eq!(f.entries, vec![(0xFFFF_0000, 0xFFFF_0000)]);
    px[3] = [0, 0, 0, 0];
    let f = jam_skin_engine::legacy_ifam(&img(px));
    assert_ne!(f.entries[0].0, f.entries[0].1);
}

/// Bild w×h mit einem Einzelbild aus `pixels` (BGRA, zeilenweise) und Streckmodus `stretch`.
fn image_raw(name: &str, w: u32, h: u32, pixels: Vec<[u8; 4]>, stretch: StretchMode) -> Resource {
    let data: Vec<u8> = pixels.into_iter().flatten().collect();
    let img = SkinImage {
        source: ImageFormat::Aclimg32,
        version: 1,
        pixels: Some(Pixels {
            format: Pixels::detect_format(&data),
            width: w,
            height: h,
            data,
            compressed: true,
        }),
        layout: Some(Layout {
            orientation: Orientation::Horizontal,
            frame_count: 1,
            ..Layout::default()
        }),
        draw: Some(Draw {
            flags: DrawFlags(1),
            stretch,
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
