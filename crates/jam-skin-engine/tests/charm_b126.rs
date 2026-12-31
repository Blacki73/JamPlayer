//! BUG-126 (`skin-kompatibilitaet.md` K3, Anhang A): Kopfbereich des Charm-Hauptfensters
//! nachgebaut (nur die Struktur aus der Spec, keine fremden Daten). Die Navigationsknöpfe in
//! `mwNavigation` (`SizeMaximal` 310,0, `SizeMinimal` 310,0 – 0 = keine Grenze) liegen in
//! der 117 hohen Zeile `mwControls`, `mwbPlay` (Verankerung 0,0,0,0, Ränder 135,0,135,20,
//! 40×40) etwa bei y 36. Selbstausblenden: `mwNavigation` (AutoHide, Schwelle 720) ↔
//! `mwCompactNavigationHost` (Visibility NOT `mwNavigation.Visibility`), `mwControlPanel` ↔
//! `mwControlPanelCompact` (Visibility `mwCompactNavigationHost.Visibility`).

use jam_skin_engine::Form;
use jam_skin_format::xml::{write_sxml, Element};
use jam_skin_format::{Resource, ResourceKind, Skin};

fn prop(name: &str, value: &str) -> Element {
    Element::new("property")
        .attr("name", name)
        .attr("value", value)
}

fn vis(source: &str, pin: &str, expr: Option<&str>) -> Element {
    let mut l = Element::new("link")
        .attr("Source", source)
        .attr("SourcePin", pin)
        .attr("TargetPin", "Visibility");
    if let Some(e) = expr {
        l = l.attr("Expression", e);
    }
    Element::new("property").attr("name", "Bindings").child(l)
}

fn item(
    class: &str,
    name: &str,
    props: Vec<Element>,
    items: Vec<Element>,
    controls: Vec<Element>,
) -> Element {
    let mut p = Element::new("properties");
    p.children = props;
    let mut e = Element::new("item")
        .attr("class", class)
        .attr("name", name)
        .child(p);
    if !items.is_empty() {
        let mut it = Element::new("items");
        it.children = items;
        e.children.push(it);
    }
    if !controls.is_empty() {
        let mut c = Element::new("controls");
        c.children = controls;
        e.children.push(c);
    }
    e
}

fn button(name: &str, anchors: &str, margins: &str, size: &str) -> Element {
    Element::new("control")
        .attr("class", "Button")
        .attr("name", name)
        .child(
            Element::new("properties").child(
                Element::new("property")
                    .attr("name", "PlaceInfo")
                    .attr("anchors", anchors)
                    .attr("margins", margins)
                    .attr("Size", size),
            ),
        )
}

fn skin() -> Skin {
    skin_with(false)
}

/// `fixed`: `mwNavigation` mit `AllowResizeByWidth`/`AllowResizeByHeight` = False wie im echten
/// Charm (N13, `jam-theme layout`: „fest BH“).
fn skin_with(fixed: bool) -> Skin {
    let mut nav_props = vec![
        prop("SizeMaximal", "310,0"),
        prop("SizeMinimal", "310,0"),
        prop("Alignment", "laClient"),
        prop("AlignmentLevel", "1"),
        prop("AutoHide", "True"),
        prop("AutoHideParentSizeThreshold", "720"),
    ];
    if fixed {
        nav_props.push(prop("AllowResizeByWidth", "False"));
        nav_props.push(prop("AllowResizeByHeight", "False"));
    }
    let navigation = item(
        "LayoutContainer",
        "mwNavigation",
        nav_props,
        vec![],
        vec![
            button("mwbPrevTrack", "1,0,0,0", "15,0,276,20", "24,24"),
            button("mwbStop", "1,0,0,0", "76,0,212,20", "24,24"),
            button("mwbPlay", "0,0,0,0", "135,0,135,20", "40,40"),
            button("mwbPause", "0,0,1,0", "210,0,76,20", "24,24"),
            button("mwbNextTrack", "0,0,1,0", "271,0,15,20", "24,24"),
        ],
    );
    let controls = item(
        "LayoutContainer",
        "mwControls",
        vec![prop("SizeMinimal", "0,117")],
        vec![
            item(
                "LayoutContainer",
                "mwTrackInfo",
                vec![prop("SizeMinimal", "200,0"), prop("Alignment", "laClient")],
                vec![],
                vec![],
            ),
            navigation,
            item(
                "LayoutContainer",
                "mwControlPanel",
                vec![
                    vis("mwControlPanelCompact", "Visibility", Some("not Value")),
                    prop("SizeMinimal", "200,0"),
                    prop("Alignment", "laClient"),
                    prop("AlignmentLevel", "2"),
                ],
                vec![],
                vec![],
            ),
            item(
                "LayoutContainer",
                "mwControlPanelCompact",
                vec![
                    vis("mwCompactNavigationHost", "Visibility", None),
                    prop("SizeMinimal", "32,0"),
                    prop("Alignment", "laClient"),
                    prop("AlignmentLevel", "3"),
                ],
                vec![],
                vec![],
            ),
        ],
        vec![],
    );
    let compact_host = item(
        "LayoutContainer",
        "mwCompactNavigationHost",
        vec![
            vis("mwNavigation", "Visibility", Some("NOT Value")),
            prop("SizeMinimal", "400,48"),
            prop("AlignmentLevel", "1"),
        ],
        vec![
            item(
                "LayoutItem",
                "mwCompactNavigationFiller1",
                vec![prop("Alignment", "laClient")],
                vec![],
                vec![],
            ),
            item(
                "LayoutContainer",
                "mwCompactNavigation",
                vec![
                    prop("SizeMaximal", "310,0"),
                    prop("SizeMinimal", "310,0"),
                    prop("Alignment", "laClient"),
                    prop("AlignmentLevel", "1"),
                    prop("AutoHideParentSizeThreshold", "800"),
                ],
                vec![],
                vec![button("mwbStop2", "1,0,0,0", "88,8,198,8", "24,24")],
            ),
        ],
        vec![],
    );
    let caption = item(
        "LayoutContainer",
        "mwCaption",
        vec![],
        vec![controls, compact_host],
        vec![],
    );
    let content = item(
        "LayoutTexture",
        "mwContent",
        vec![
            prop("SizeMinimal", "16,16"),
            prop("Alignment", "laClient"),
            prop("AlignmentMargins", "1,1,1,1"),
        ],
        vec![caption],
        vec![],
    );
    let frame = item(
        "LayoutTexture",
        "mwFrame",
        vec![
            prop("SizeMinimal", "0,0"),
            prop("Alignment", "laClient"),
            prop("AlignmentMargins", "7,7,7,7"),
        ],
        vec![content],
        vec![],
    );
    let shadow = item(
        "LayoutContainer",
        "mwShadow",
        vec![prop("SizeMinimal", "72,72"), prop("Alignment", "laClient")],
        vec![frame],
        vec![],
    );
    let doc = Element::new("layout").child(Element::new("items").child(shadow));
    let schema = Element::new("skin").child(
        Element::new("forms").child(
            Element::new("form")
                .attr("name", "Main")
                .child(Element::new("properties").child(prop("InitialSize", "920,640"))),
        ),
    );
    let mut s = Skin::new(None);
    for (name, d) in [("Schema", schema), ("Main", doc)] {
        s.resources.push(Resource {
            kind: ResourceKind::Layout,
            name: name.into(),
            data: write_sxml(&d).unwrap(),
        });
    }
    s
}

fn node<'a>(f: &'a Form, name: &str) -> &'a jam_skin_engine::Node {
    f.find(name).unwrap_or_else(|| panic!("{name}"))
}

#[test]
fn charm_navigation_inside_controls_row() {
    let mut f = Form::load(&skin(), "Main").unwrap();
    f.layout((920, 640));
    let row = node(&f, "mwControls").rect;
    assert_eq!(row.h, 117, "{row:?}");
    let nav = node(&f, "mwNavigation");
    assert!(nav.visible, "breit genug: Navigation sichtbar");
    assert_eq!((nav.rect.w, nav.rect.h), (310, 117), "{:?}", nav.rect);
    let play = node(&f, "mwbPlay").rect;
    assert!(
        play.y >= row.y && play.bottom() <= row.bottom(),
        "mwbPlay {play:?} in {row:?}"
    );
    assert_eq!(
        play.y - row.y,
        (117 - 60) / 2,
        "mittig zwischen den Rändern 0/20"
    );
    for b in ["mwbPrevTrack", "mwbStop", "mwbPause", "mwbNextTrack"] {
        let r = node(&f, b).rect;
        assert!(r.y >= row.y && r.bottom() <= row.bottom(), "{b} {r:?}");
    }
    // Selbstausblenden: Ersatz-Navigation und kompaktes Bedienfeld verborgen
    assert!(!node(&f, "mwCompactNavigationHost").visible);
    assert!(node(&f, "mwControlPanel").visible);
    assert!(!node(&f, "mwControlPanelCompact").visible);
    // schmal (unter 720): Navigation blendet sich aus, die Ersatzteile erscheinen
    f.layout((600, 640));
    assert!(!node(&f, "mwNavigation").visible, "AutoHide unter 720");
    assert!(node(&f, "mwCompactNavigationHost").visible);
    assert!(node(&f, "mwControlPanelCompact").visible);
    assert!(!node(&f, "mwControlPanel").visible);
}

/// BUG-126 (Ursache, N13): `SizeMinimal` = `SizeMaximal` = 310,0 mit `AllowResizeBy…` = False
/// hielt die Höhe 0 fest, `mwbPlay` lag bei y −22. Eine 0 in `SizeMaximal` heißt „keine
/// Grenze“: 310 breit fest, Höhe frei → 117 hoch, `mwbPlay` 28 unter der Zeilenoberkante.
#[test]
fn charm_fixed_navigation_height_is_free() {
    let mut f = Form::load(&skin_with(true), "Main").unwrap();
    f.layout((920, 640));
    let row = node(&f, "mwControls").rect;
    let nav = node(&f, "mwNavigation").rect;
    assert_eq!((nav.w, nav.h), (310, 117), "{nav:?}");
    assert_eq!(nav.y, row.y);
    let play = node(&f, "mwbPlay").rect;
    assert_eq!(play.y - row.y, (117 - 60) / 2, "{play:?} in {row:?}");
    for b in ["mwbPrevTrack", "mwbStop", "mwbPause", "mwbNextTrack"] {
        let r = node(&f, b).rect;
        assert!(r.y >= row.y && r.bottom() <= row.bottom(), "{b} {r:?}");
    }
}
