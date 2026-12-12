//! `docs/spec/skin-layout.md` v0.4/v0.5: Platzbedarf der Kinder (§2.3, Testfall 8), `AutoHide`
//! und Bindings zwischen Objekten mit iterativem Ablauf (§7.5, Testfall 9), `LayoutTabbedGroup`
//! (§7.6, Testfall 10). Alle Daten synthetisch.

use jam_render::Rect;
use jam_skin_engine::{Form, MAX_LAYOUT_PASSES};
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

fn item(name: &str, list: &[(&str, &str)], children: Vec<Element>, extra: Vec<Element>) -> Element {
    let mut p = Element::new("properties");
    p.children = list.iter().map(|(n, v)| prop(n, v)).collect();
    p.children.extend(extra);
    let mut el = Element::new("item")
        .attr("class", "LayoutContainer")
        .attr("name", name)
        .child(p);
    if !children.is_empty() {
        let mut c = Element::new("items");
        c.children = children;
        el.children.push(c);
    }
    el
}

fn leaf(name: &str, list: &[(&str, &str)]) -> Element {
    item(name, list, vec![], vec![])
}

fn vis_binding(source: &str, expr: &str) -> Element {
    let mut l = Element::new("link")
        .attr("Source", source)
        .attr("SourcePin", "Visibility")
        .attr("TargetPin", "Visibility");
    if !expr.is_empty() {
        l = l.attr("Expression", expr);
    }
    Element::new("property").attr("name", "Bindings").child(l)
}

fn image(w: u32, h: u32) -> Vec<u8> {
    let data = vec![200u8; (w * h * 4) as usize];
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
            stretch: StretchMode::Stretch,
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

/// Formular mit einem Objekt oberster Ebene. Ohne eigene `Alignment` wird es `laClient`, damit
/// es das ganze Formular füllt (`skin-layout.md` §7.8: `layout` ist der Wurzel-Container).
fn form(mut root: Element, extra: Vec<Resource>) -> Form {
    let props = root
        .children
        .iter_mut()
        .find(|c| c.name == "properties")
        .expect("properties");
    if !props
        .children
        .iter()
        .any(|p| p.get_attr("name") == Some("Alignment"))
    {
        props.children.push(prop("Alignment", "laClient"));
    }
    let mut layout = Element::new("layout");
    layout.children.push(Element::new("items").child(root));
    let mut s = Skin::new(None);
    s.resources.push(Resource {
        kind: ResourceKind::Layout,
        name: "Main".into(),
        data: write_sxml(&layout).unwrap(),
    });
    s.resources.extend(extra);
    Form::load(&s, "Main").unwrap()
}

fn rect(f: &Form, n: &str) -> Rect {
    f.find(n).unwrap_or_else(|| panic!("{n}")).rect
}

fn visible(f: &Form, n: &str) -> bool {
    f.find(n).unwrap().visible
}

/// Testfall 8: Testformular aus §7.4 ergibt 399×160 und die genannten Maße.
#[test]
fn case8_children_need() {
    let root = item(
        "Root",
        &[],
        vec![
            item(
                "T",
                &[],
                vec![leaf(
                    "T.c",
                    &[("Alignment", "laLeft"), ("SizeMinimal", "30,60")],
                )],
                vec![],
            ),
            item(
                "L",
                &[("Alignment", "laLeft")],
                vec![leaf("L.c", &[("SizeMinimal", "150,40")])],
                vec![],
            ),
            item(
                "L2",
                &[("Alignment", "laLeft")],
                vec![leaf("L2.c", &[("Texture", "Tex29x38")])],
                vec![],
            ),
            item(
                "L3",
                &[("Alignment", "laLeft"), ("SizeMinimal", "50,0")],
                vec![leaf("L3.c", &[("SizeMinimal", "120,20")])],
                vec![],
            ),
            leaf(
                "Cc",
                &[("Alignment", "laClient"), ("SizeMinimal", "100,100")],
            ),
        ],
        vec![],
    );
    let tex = Resource {
        kind: ResourceKind::Image,
        name: "Tex29x38".into(),
        data: image(29, 38),
    };
    let mut f = form(root, vec![tex]);
    assert!(f.warnings().is_empty(), "{:?}", f.warnings());
    assert_eq!(f.min_size(), (399, 160));
    f.layout(f.min_size());
    assert_eq!(rect(&f, "T"), Rect::new(0, 0, 399, 60));
    assert_eq!(rect(&f, "L"), Rect::new(0, 60, 150, 100));
    assert_eq!(rect(&f, "L2"), Rect::new(150, 60, 29, 100));
    assert_eq!(rect(&f, "L3"), Rect::new(179, 60, 120, 100));
    assert_eq!(rect(&f, "Cc"), Rect::new(299, 60, 100, 100));
    // Bedarf der Kinder überwiegt SizeMinimal (L3: 50 → 120)
    assert_eq!(rect(&f, "L3.c"), Rect::new(179, 60, 120, 20));
}

/// Mehrere Client-Kinder, Ränder, SizeMaximal kleiner als der Bedarf.
#[test]
fn children_need_details() {
    let root = item(
        "Root",
        &[("LayoutDirection", "ldHorizontal")],
        vec![
            leaf("C1", &[("Alignment", "laClient"), ("SizeMinimal", "10,30")]),
            leaf("C2", &[("Alignment", "laClient"), ("SizeMinimal", "20,5")]),
            leaf(
                "B",
                &[
                    ("Alignment", "laBottom"),
                    ("SizeMinimal", "50,7"),
                    ("AlignmentMargins", "1,2,3,4"),
                ],
            ),
            // SizeMaximal kleiner als der Bedarf: verkleinert die Wunschgröße nicht
            item(
                "R",
                &[("Alignment", "laRight"), ("SizeMaximal", "5,0")],
                vec![leaf("R.c", &[("SizeMinimal", "8,3")])],
                vec![],
            ),
            leaf(
                "Hidden",
                &[("SizeMinimal", "900,900"), ("Visible", "False")],
            ),
        ],
        vec![],
    );
    let f = form(root, vec![]);
    // Clients 30×30, R +8 → 38×30, B: Höhe +13 → 43, Breite max(38, 54) = 54
    assert_eq!(f.min_size(), (54, 43));
}

fn autohide_form() -> Form {
    let root = item(
        "Root",
        &[],
        vec![
            leaf(
                "S",
                &[
                    ("Alignment", "laRight"),
                    ("SizeMinimal", "10,20"),
                    ("AutoHide", "True"),
                    ("AutoHideParentSizeThreshold", "500"),
                ],
            ),
            item(
                "A",
                &[("Alignment", "laClient")],
                vec![],
                vec![vis_binding("S", "")],
            ),
            item(
                "B",
                &[("Alignment", "laClient")],
                vec![],
                vec![vis_binding("s", "NOT Value")],
            ),
        ],
        vec![],
    );
    form(root, vec![])
}

/// Testfall 9: AutoHide mit Schwelle 500 und Bindings auf die Sichtbarkeit von S.
#[test]
fn case9_auto_hide_and_object_bindings() {
    let mut f = autohide_form();
    // Objekt mit AutoHide zählt nicht zur Mindestgröße
    assert_eq!(f.min_size(), (1, 1));
    f.layout((600, 20));
    assert!(visible(&f, "S") && visible(&f, "A") && !visible(&f, "B"));
    assert_eq!(rect(&f, "S"), Rect::new(590, 0, 10, 20));
    assert_eq!(rect(&f, "A"), Rect::new(0, 0, 590, 20));
    f.layout((400, 20));
    assert!(!visible(&f, "S") && !visible(&f, "A") && visible(&f, "B"));
    assert!(f.find("S").unwrap().auto_hidden);
    assert_eq!(rect(&f, "B"), Rect::new(0, 0, 400, 20));
    // Grenze: „kleiner als N“ blendet aus, N selbst nicht
    f.layout((500, 20));
    assert!(visible(&f, "S") && visible(&f, "A") && !visible(&f, "B"));
    f.layout((499, 20));
    assert!(!visible(&f, "S"));
    assert!(f.warnings().is_empty(), "{:?}", f.warnings());
}

/// AutoHide bei laTop zählt die Höhe des Elternobjekts; ohne Schwelle nie ausgeblendet.
#[test]
fn auto_hide_top_uses_height() {
    let root = item(
        "Root",
        &[],
        vec![
            leaf(
                "Top",
                &[
                    ("SizeMinimal", "0,10"),
                    ("AutoHide", "True"),
                    ("AutoHideParentSizeThreshold", "100"),
                ],
            ),
            leaf(
                "NoThreshold",
                &[("SizeMinimal", "0,10"), ("AutoHide", "True")],
            ),
        ],
        vec![],
    );
    let mut f = form(root, vec![]);
    assert_eq!(f.min_size(), (1, 1));
    f.layout((1000, 99));
    assert!(!visible(&f, "Top"));
    assert!(visible(&f, "NoThreshold"));
    assert_eq!(rect(&f, "NoThreshold"), Rect::new(0, 0, 1000, 10));
    f.layout((10, 100));
    assert!(visible(&f, "Top"));
    assert_eq!(rect(&f, "NoThreshold"), Rect::new(0, 10, 10, 10));
}

/// Sichtbarkeit, die sich selbst umschaltet: Abbruch nach MAX_LAYOUT_PASSES mit Warnung.
#[test]
fn unstable_visibility_stops_with_warning() {
    let root = item(
        "Root",
        &[],
        vec![item(
            "X",
            &[("SizeMinimal", "5,5")],
            vec![],
            vec![vis_binding("X", "NOT Value")],
        )],
        vec![],
    );
    let mut f = form(root, vec![]);
    f.layout((10, 10));
    assert_eq!(MAX_LAYOUT_PASSES, 4);
    assert!(
        f.warnings().iter().any(|w| w.contains("nicht stabil")),
        "{:?}",
        f.warnings()
    );
}

/// Ketten zwischen Objekten stellen sich schon vor dem ersten Layout ein.
#[test]
fn object_binding_chain_before_layout() {
    let root = item(
        "Root",
        &[],
        vec![
            leaf("P", &[("SizeMinimal", "5,5"), ("Visible", "False")]),
            item(
                "Q",
                &[("SizeMinimal", "7,7")],
                vec![],
                vec![vis_binding("P", "")],
            ),
            item(
                "R",
                &[("SizeMinimal", "11,11")],
                vec![],
                vec![vis_binding("Q", "NOT Value")],
            ),
        ],
        vec![],
    );
    let f = form(root, vec![]);
    assert!(!visible(&f, "P") && !visible(&f, "Q") && visible(&f, "R"));
    assert_eq!(f.min_size(), (11, 11));
}

fn tabbed(mut group: Element) -> Element {
    group.attributes[0].1 = "LayoutTabbedGroup".into();
    group
}

/// Testfall 10 (v0.5 §7.6): nur die erste sichtbare Seite, über das ganze Innenrechteck.
#[test]
fn case10_tabbed_group() {
    let page = |name: &str, color: &str, align: &str, extra: Vec<Element>| {
        item(
            name,
            &[
                ("SizeMinimal", "50,50"),
                ("Color", color),
                ("Alignment", align),
            ],
            vec![],
            extra,
        )
    };
    let build = |first_binding: bool| {
        // Binding auf ein unsichtbares Objekt: Value = 0
        let extra = if first_binding {
            vec![vis_binding("Off", "")]
        } else {
            vec![]
        };
        let root = item(
            "Root",
            &[],
            vec![
                leaf("Off", &[("Visible", "False")]),
                tabbed(item(
                    "G",
                    &[("Alignment", "laClient")],
                    vec![
                        page("P1", "-65536", "laTop", extra),
                        page("P2", "-16711936", "laLeft", vec![]),
                        page("P3", "-16776961", "laClient", vec![]),
                    ],
                    vec![],
                )),
            ],
            vec![],
        );
        form(root, vec![])
    };
    let mut f = build(false);
    assert!(f.warnings().is_empty(), "{:?}", f.warnings());
    assert!(visible(&f, "P1") && !visible(&f, "P2") && !visible(&f, "P3"));
    // Platzbedarf der Gruppe = der der aktiven Seite
    assert_eq!(f.min_size(), (50, 50));
    f.layout((300, 100));
    assert_eq!(rect(&f, "G"), Rect::new(0, 0, 300, 100));
    assert_eq!(rect(&f, "P1"), Rect::new(0, 0, 300, 100));
    let mut s = jam_render::Surface::new(300, 100).unwrap();
    f.render(&mut s);
    for (x, y) in [(0, 0), (150, 50), (299, 99)] {
        assert_eq!(s.pixel(x, y), Some([0, 0, 255, 255]), "nur P1 (rot)");
    }
    // erstes Kind per Binding unsichtbar: zweites Kind
    let mut f = build(true);
    assert!(!visible(&f, "P1") && visible(&f, "P2") && !visible(&f, "P3"));
    f.layout((300, 100));
    assert_eq!(rect(&f, "P2"), Rect::new(0, 0, 300, 100));
    let mut s = jam_render::Surface::new(300, 100).unwrap();
    f.render(&mut s);
    assert_eq!(s.pixel(150, 50), Some([0, 255, 0, 255]), "nur P2 (grün)");
    assert_eq!(s.pixel(299, 99), Some([0, 255, 0, 255]));
}

/// §7.6: Visibility der inaktiven Seiten liefert 0 (Quelle für andere Objekte).
#[test]
fn tabbed_group_inactive_pages_report_zero() {
    let root = item(
        "Root",
        &[],
        vec![
            tabbed(item(
                "G",
                &[("SizeMinimal", "10,10")],
                vec![leaf("A", &[]), leaf("B", &[])],
                vec![],
            )),
            item(
                "ShowsB",
                &[("SizeMinimal", "0,5")],
                vec![],
                vec![vis_binding("B", "")],
            ),
            item(
                "ShowsA",
                &[("SizeMinimal", "0,7")],
                vec![],
                vec![vis_binding("A", "")],
            ),
        ],
        vec![],
    );
    let mut f = form(root, vec![]);
    assert!(!visible(&f, "ShowsB") && visible(&f, "ShowsA"));
    f.layout((20, 20));
    assert!(!visible(&f, "ShowsB") && visible(&f, "ShowsA"));
    assert_eq!(f.min_size(), (10, 17));
}
