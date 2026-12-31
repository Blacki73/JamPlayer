//! BUG-116 (`skin-data-providers.md` v0.8 „Eigene Formulare des Skins als Fenster“,
//! Anfangsgröße): Die Anfangsgröße eines eigenen Fensters ist die Mindestgröße seines Layouts;
//! ein `LayoutScrollView` trägt seinen Inhalt nicht bei, maßgeblich ist das `SizeMinimal` der
//! umgebenden Container. Eigener Muster-Skin in der Bauart von M5 `opt` (nur die Struktur
//! nachgebaut, Größen aus der Spec): Erwartung 314×526; der Inhalt der Ansicht behält seine
//! Höhe und lässt sich rollen.

use jam_skin_engine::Form;
use jam_skin_format::xml::{write_sxml, Element};
use jam_skin_format::{Resource, ResourceKind, Skin};

fn prop(name: &str, value: &str) -> Element {
    Element::new("property")
        .attr("name", name)
        .attr("value", value)
}

fn item(name: &str, class: &str, props: Vec<Element>, children: Vec<Element>) -> Element {
    let mut p = Element::new("properties");
    p.children = props;
    let mut e = Element::new("item")
        .attr("class", class)
        .attr("name", name)
        .child(p);
    if !children.is_empty() {
        let mut items = Element::new("items");
        items.children = children;
        e.children.push(items);
    }
    e
}

fn container(name: &str, align: &str, min: &str, children: Vec<Element>) -> Element {
    let mut props = vec![prop("Alignment", align)];
    if !min.is_empty() {
        props.push(prop("SizeMinimal", min));
    }
    item(name, "LayoutContainer", props, children)
}

/// Formular `opt` in M5-Bauart.
fn opt_skin() -> Skin {
    let view = item(
        "Content",
        "LayoutScrollView",
        vec![prop("Alignment", "laClient")],
        vec![
            container("Part1", "laTop", "0,399", vec![]),
            container("Part2", "laClient", "0,414", vec![]),
            container("Part3", "laBottom", "0,287", vec![]),
        ],
    );
    let c31 = container(
        "LayoutContainer31",
        "laClient",
        "0,394",
        vec![view, container("scroll", "laRight", "13,0", vec![])],
    );
    let c79 = item(
        "LayoutContainer79",
        "LayoutContainer",
        vec![
            prop("Alignment", "laTop"),
            prop("SizeMinimal", "288,46"),
            prop("AlignmentLevel", "1"),
        ],
        vec![],
    );
    let c14 = container(
        "LayoutContainer14",
        "laClient",
        "",
        vec![
            container("topsettings", "laTop", "0,30", vec![]),
            c79,
            c31,
            container("bottomsettings", "laBottom", "0,30", vec![]),
        ],
    );
    let item2 = item(
        "LayoutItem2",
        "LayoutContainer",
        vec![
            prop("Alignment", "laClient"),
            prop("AlignmentMargins", "13,13,13,13"),
        ],
        vec![c14],
    );
    let client = container("optClient", "laClient", "", vec![item2]);
    let doc = Element::new("layout").child(Element::new("items").child(client));
    let schema = Element::new("skin").child(
        Element::new("forms")
            .child(Element::new("form").attr("name", "Main"))
            .child(
                Element::new("form")
                    .attr("name", "opt")
                    .attr("master", "Main"),
            ),
    );
    let main = Element::new("layout").child(Element::new("items").child(container(
        "M",
        "laClient",
        "100,60",
        vec![],
    )));
    let mut s = Skin::new(None);
    for (name, d) in [("Schema", schema), ("Main", main), ("opt", doc)] {
        s.resources.push(Resource {
            kind: ResourceKind::Layout,
            name: name.into(),
            data: write_sxml(&d).unwrap(),
        });
    }
    s
}

#[test]
fn scroll_view_content_not_in_initial_size() {
    let skin = opt_skin();
    assert_eq!(
        jam_skin_engine::skin_window_forms(&skin),
        [("opt".to_owned(), "Main".to_owned())]
    );
    let mut f = Form::load(&skin, "opt").unwrap();
    // BUG-124: die Regel gilt nur für eigene Fenster (der Player schaltet sie dort ein)
    let mut plain = f.clone();
    plain.layout((314, 526));
    assert_eq!(
        plain.min_size(),
        (314, 13 + 30 + 46 + (399 + 414 + 287) + 30 + 13)
    );
    f.set_scroll_content_free(true);
    assert_eq!(f.min_size(), (314, 526));
    assert_eq!(f.initial_size(), (314, 526));
    f.layout((314, 526));
    let n = |name: &str| f.find(name).unwrap().rect;
    // Ansicht: Höhe des umgebenden Containers, Inhalt in seiner eigenen Höhe
    assert_eq!(n("LayoutContainer31").h, 394);
    assert_eq!(n("Content").h, 394);
    assert_eq!(n("Part1").h, 399);
    assert_eq!(n("Part2").h, 414);
    assert_eq!(n("Part3").h, 287);
    assert_eq!(n("bottomsettings").y, 526 - 13 - 30);
    let view = f
        .nodes()
        .iter()
        .position(|x| x.name.as_deref() == Some("Content"))
        .unwrap();
    assert_eq!(f.scroll_view_max(view), 399 + 414 + 287 - 394);
}
