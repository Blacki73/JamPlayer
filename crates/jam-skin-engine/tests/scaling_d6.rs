//! D6: Tests der Skalierung (`docs/spec/ui-scaling.md` v0.1 §7, Testfälle 1, 2, 3 und 5).
//! Alle Daten synthetisch: eigener Testskin mit 96- und 192-dpi-Variante eines Bildes.

use jam_render::pointer_to_logical;
use jam_render::{resample, scale_edge, Rect, Surface};
use jam_skin_engine::Form;
use jam_skin_format::image::{
    write_aclimg32, Draw, DrawFlags, ImageFormat, Layout, Margins, Orientation, Pixels, SkinImage,
    StretchMode,
};
use jam_skin_format::xml::{write_sxml, Element, ImageSet, ImageSetVariant};
use jam_skin_format::{read_skin, write_acs5, Resource, ResourceKind, Skin};

fn props(list: &[(&str, &str)]) -> Element {
    let mut p = Element::new("properties");
    for (n, v) in list {
        p = p.child(Element::new("property").attr("name", *n).attr("value", *v));
    }
    p
}

fn item(class: &str, name: &str, list: &[(&str, &str)]) -> Element {
    Element::new("item")
        .attr("class", class)
        .attr("name", name)
        .child(props(list))
}

fn items(mut el: Element, children: Vec<Element>) -> Element {
    let mut c = Element::new("items");
    c.children = children;
    el.children.push(c);
    el
}

fn controls(mut el: Element, children: Vec<Element>) -> Element {
    let mut c = Element::new("controls");
    c.children = children;
    el.children.push(c);
    el
}

fn control(class: &str, name: &str, place: (&str, &str, &str), list: &[(&str, &str)]) -> Element {
    let mut p = props(list);
    p.children.insert(
        0,
        Element::new("property")
            .attr("name", "PlaceInfo")
            .attr("anchors", place.0)
            .attr("margins", place.1)
            .attr("Size", place.2),
    );
    Element::new("control")
        .attr("class", class)
        .attr("name", name)
        .child(p)
}

fn layout_doc(root: Element) -> Element {
    items(Element::new("layout"), vec![root])
}

fn skin_with(form: Element, extra: Vec<Resource>) -> Skin {
    let mut s = Skin::new(None);
    s.resources.push(Resource {
        kind: ResourceKind::Layout,
        name: "Main".into(),
        data: write_sxml(&layout_doc(form)).unwrap(),
    });
    s.resources.extend(extra);
    s
}

fn image(
    w: u32,
    h: u32,
    n: u32,
    margins: [u32; 4],
    stretch: StretchMode,
    px: impl Fn(u32, u32) -> [u8; 4],
) -> Vec<u8> {
    let mut data = Vec::new();
    for y in 0..h {
        for x in 0..w {
            data.extend_from_slice(&px(x, y));
        }
    }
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
            frame_count: n,
            margins: Margins {
                left: margins[0],
                top: margins[1],
                right: margins[2],
                bottom: margins[3],
            },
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
    write_aclimg32(&img).unwrap()
}

fn rect_of(f: &Form, name: &str) -> Rect {
    f.find(name).unwrap_or_else(|| panic!("{name}")).rect
}

/// Muster der Variante mit `n` Pixeln Kantenlänge (BGRA, deckend; nicht einfarbig).
fn pattern(n: u32) -> impl Fn(u32, u32) -> [u8; 4] {
    move |x, y| {
        [
            (x * 255 / n) as u8,
            (y * 255 / n) as u8,
            ((x + y) * 7 % 256) as u8,
            255,
        ]
    }
}

fn bgra(n: u32) -> Vec<u8> {
    let p = pattern(n);
    let mut v = Vec::new();
    for y in 0..n {
        for x in 0..n {
            v.extend_from_slice(&p(x, y));
        }
    }
    v
}

/// Testskin: Formular 10 × 10 mit einem Bild aus dem Bildsatz „Pic“ (96 dpi: 10 × 10,
/// 192 dpi: 20 × 20) und drei 7 px breiten Feldern sowie einem Knopf darunter.
fn form() -> Form {
    let set = ImageSet {
        variants: vec![
            ImageSetVariant {
                dpi: 96,
                image: "Pic".into(),
            },
            ImageSetVariant {
                dpi: 192,
                image: "Pic-192".into(),
            },
        ],
    };
    let root = controls(
        items(
            item(
                "LayoutContainer",
                "Root",
                &[("SizeMinimal", "30,40"), ("Color", "-16777216")],
            ),
            vec![item(
                "LayoutTexture",
                "Tex",
                &[
                    ("Alignment", "laTop"),
                    ("SizeMinimal", "0,10"),
                    ("AlignmentMargins", "0,0,20,0"),
                    ("Texture", "Pic"),
                ],
            )],
        ),
        vec![
            control(
                "Panel",
                "A",
                ("1,1,0,0", "0,12,0,0", "7,7"),
                &[("Color", "-65536")],
            ),
            control(
                "Panel",
                "B",
                ("1,1,0,0", "7,12,0,0", "7,7"),
                &[("Color", "-16711936")],
            ),
            control(
                "Panel",
                "C",
                ("1,1,0,0", "14,12,0,0", "7,7"),
                &[("Color", "-16776961")],
            ),
            control("Button", "Btn", ("1,1,0,0", "5,25,0,0", "9,7"), &[]),
        ],
    );
    let res = |kind, name: &str, data: Vec<u8>| Resource {
        kind,
        name: name.into(),
        data,
    };
    let skin = skin_with(
        root,
        vec![
            res(
                ResourceKind::Image,
                "Pic",
                image(10, 10, 1, [0; 4], StretchMode::Stretch, pattern(10)),
            ),
            res(
                ResourceKind::Image,
                "Pic-192",
                image(20, 20, 1, [0; 4], StretchMode::Stretch, pattern(20)),
            ),
            res(
                ResourceKind::ImageSet,
                "Pic",
                write_sxml(&set.to_element()).unwrap(),
            ),
        ],
    );
    let file = write_acs5(&skin, &[5u8; 16]).unwrap().data;
    let skin = read_skin(&file).unwrap().skin;
    let mut f = Form::load(&skin, "Main").unwrap();
    assert!(f.warnings().is_empty(), "{:?}", f.warnings());
    let size = f.min_size();
    f.layout(size);
    f
}

fn render(f: &mut Form, pct: u16) -> Surface {
    let size = f.min_size();
    let mut s = Surface::new_scaled(size.0, size.1, pct).unwrap();
    f.render(&mut s);
    s
}

/// Gerätepixel im Rechteck `r` (Gerätepixel) zeilenweise.
fn region(s: &Surface, r: Rect) -> Vec<u8> {
    let mut v = Vec::new();
    for y in r.y..r.bottom() {
        for x in r.x..r.right() {
            v.extend_from_slice(&s.device_pixel(x, y).unwrap());
        }
    }
    v
}

/// Testfall 1: bei 100 % gleich dem unskalierten Puffer.
#[test]
fn scale_100_is_unchanged() {
    let mut f = form();
    let size = f.min_size();
    let mut plain = Surface::new(size.0, size.1).unwrap();
    f.render(&mut plain);
    let s = render(&mut f, 100);
    assert_eq!(s.data(), plain.data());
    assert_eq!(rect_of(&f, "Tex"), Rect::new(0, 0, 10, 10));
    assert_eq!(region(&s, Rect::new(0, 0, 10, 10)), bgra(10));
}

/// Testfall 2: Variantenwahl – 200 % pixelgleich zur 192er-Variante, 150 % die 192er auf 0,75,
/// 125 % (Ziel 120 dpi, keine 120er-Variante) die 192er auf 0,625.
#[test]
fn image_set_variants() {
    let mut f = form();
    let v192 = Surface::from_data(20, 20, bgra(20)).unwrap();
    let s = render(&mut f, 200);
    assert_eq!(region(&s, Rect::new(0, 0, 20, 20)), bgra(20));
    let s = render(&mut f, 150);
    let want = resample(&v192, 15, 15).unwrap();
    assert_eq!(region(&s, Rect::new(0, 0, 15, 15)), want.data());
    // 125 %: Kanten round(0) … round(12,5) = 13
    let s = render(&mut f, 125);
    let want = resample(&v192, 13, 13).unwrap();
    assert_eq!(region(&s, Rect::new(0, 0, 13, 13)), want.data());
}

/// Testfall 3: drei 7 px breite Felder bei 130 % ohne Lücke und ohne Überlappung.
#[test]
fn edge_rule_three_panels() {
    let mut f = form();
    let s = render(&mut f, 130);
    let y = scale_edge(12, 130) + 2;
    let colors: Vec<[u8; 4]> = (0..scale_edge(21, 130))
        .map(|x| s.device_pixel(x, y).unwrap())
        .collect();
    let (red, green, blue) = ([0, 0, 255, 255], [0, 255, 0, 255], [255, 0, 0, 255]);
    let n = |c: [u8; 4]| colors.iter().filter(|&&p| p == c).count() as i32;
    // jede Spalte gehört genau einem Feld: zusammen 27 = round(21 · 1,3)
    assert_eq!(n(red) + n(green) + n(blue), 27);
    assert_eq!((n(red), n(green), n(blue)), (9, 9, 9));
    assert!(colors[..9].iter().all(|&p| p == red));
    assert!(colors[9..18].iter().all(|&p| p == green));
    assert!(colors[18..].iter().all(|&p| p == blue));
}

/// Testfall 5: Klick auf die Mitte eines Knopfs trifft bei 100, 130 und 200 %; jeder
/// Gerätepixel des Knopfs trifft ihn.
#[test]
fn click_hits_button_when_scaled() {
    let f = form();
    let btn = rect_of(&f, "Btn");
    for pct in [100, 130, 200] {
        let d = jam_render::scale_rect(btn, pct);
        let centre = (
            f64::from(d.x) + f64::from(d.w) / 2.0,
            f64::from(d.y) + f64::from(d.h) / 2.0,
        );
        let (x, y) = pointer_to_logical(centre.0, centre.1, pct);
        let hit = f.hit_test(x, y).expect("Treffer");
        assert_eq!(f.nodes()[hit.node].rect, btn, "{pct} %");
        for dy in 0..d.h {
            for dx in 0..d.w {
                let (x, y) =
                    pointer_to_logical(f64::from(d.x + dx) + 0.5, f64::from(d.y + dy) + 0.5, pct);
                assert!(btn.contains(x, y), "{pct} %: ({dx}, {dy})");
            }
        }
    }
}
