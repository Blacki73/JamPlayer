//! `docs/spec/skin-layout.md` v0.14 §2.2 Schritt 4: `SizeMinimal`/`SizeMaximal` gelten nur in
//! der Richtung der Ausrichtung; quer dazu die volle Ausdehnung. Alle Daten synthetisch.

use jam_render::Rect;
use jam_skin_engine::Form;
use jam_skin_format::xml::{write_sxml, Element};
use jam_skin_format::{Resource, ResourceKind, Skin};

fn prop(name: &str, value: &str) -> Element {
    Element::new("property")
        .attr("name", name)
        .attr("value", value)
}

fn item(name: &str, list: &[(&str, &str)]) -> Element {
    let mut p = Element::new("properties");
    p.children = list.iter().map(|(n, v)| prop(n, v)).collect();
    Element::new("item")
        .attr("class", "LayoutContainer")
        .attr("name", name)
        .child(p)
}

fn skin(items: Vec<Element>) -> Skin {
    let mut it = Element::new("items");
    it.children = items;
    let doc = Element::new("layout").child(it);
    let schema = Element::new("skin")
        .child(Element::new("forms").child(Element::new("form").attr("name", "Main")));
    let mut s = Skin::new(None);
    s.resources.push(Resource {
        kind: ResourceKind::Layout,
        name: "Schema".into(),
        data: write_sxml(&schema).unwrap(),
    });
    s.resources.push(Resource {
        kind: ResourceKind::Layout,
        name: "Main".into(),
        data: write_sxml(&doc).unwrap(),
    });
    s
}

fn rect(f: &Form, n: &str) -> Rect {
    f.find(n).unwrap_or_else(|| panic!("{n}")).rect
}

fn laid_out(items: Vec<Element>, size: (u32, u32)) -> Form {
    let mut f = Form::load(&skin(items), "Main").unwrap();
    f.layout(size);
    f
}

/// `laTop`-Container mit `SizeMinimal` = `SizeMaximal` = 200,30 in 400 Breite: 400 × 30.
#[test]
fn top_full_width_despite_size_maximal() {
    let f = laid_out(
        vec![item(
            "C",
            &[
                ("Alignment", "laTop"),
                ("SizeMinimal", "200,30"),
                ("SizeMaximal", "200,30"),
            ],
        )],
        (400, 100),
    );
    assert_eq!(rect(&f, "C"), Rect::new(0, 0, 400, 30));
}

/// `laBottom` ebenso; quer auch über `SizeMinimal` hinaus kleiner (Breite 150 < 300).
#[test]
fn bottom_full_width_also_below_size_minimal() {
    let f = laid_out(
        vec![item(
            "C",
            &[("Alignment", "laBottom"), ("SizeMinimal", "300,20")],
        )],
        (150, 100),
    );
    assert_eq!(rect(&f, "C"), Rect::new(0, 80, 150, 20));
}

/// `laLeft`/`laRight` sinngemäß: volle Höhe, Breite begrenzt.
#[test]
fn left_right_full_height() {
    let f = laid_out(
        vec![
            item(
                "L",
                &[
                    ("Alignment", "laLeft"),
                    ("SizeMinimal", "40,30"),
                    ("SizeMaximal", "40,30"),
                ],
            ),
            item("R", &[("Alignment", "laRight"), ("SizeMaximal", "50,10")]),
        ],
        (300, 120),
    );
    assert_eq!(rect(&f, "L"), Rect::new(0, 0, 40, 120));
    assert_eq!(rect(&f, "R").h, 120);
}
