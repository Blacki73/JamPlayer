//! `docs/spec/skin-data-providers.md` v0.9/v0.10 §10 (Ruhezustand): nicht verfügbare Aktionen,
//! `<TabControl>.Viewport`, `prvMusicLibraryManager` (Testfälle 6 und 7). Alle Daten synthetisch.

use jam_render::Surface;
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

fn link(source: &str, pin: &str, target: &str, expr: &str) -> Element {
    let mut l = Element::new("link")
        .attr("Source", source)
        .attr("SourcePin", pin)
        .attr("TargetPin", target);
    if !expr.is_empty() {
        l = l.attr("Expression", expr);
    }
    l
}

fn bindings(links: Vec<Element>) -> Element {
    let mut b = Element::new("property").attr("name", "Bindings");
    b.children = links;
    b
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

fn control(class: &str, name: &str, list: &[(&str, &str)], extra: Vec<Element>) -> Element {
    let mut p = props(list, extra);
    p.children.insert(
        0,
        Element::new("property")
            .attr("name", "PlaceInfo")
            .attr("anchors", "1,1,0,0")
            .attr("margins", "0,0,0,0")
            .attr("Size", "10,10"),
    );
    Element::new("control")
        .attr("class", class)
        .attr("name", name)
        .child(p)
}

/// `layout` mit Objekten oberster Ebene und Steuerelementen.
fn layout(items: Vec<Element>, controls: Vec<Element>) -> Element {
    let mut l = Element::new("layout");
    if !items.is_empty() {
        l = with(l, "items", items);
    }
    if !controls.is_empty() {
        l = with(l, "controls", controls);
    }
    l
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

fn visible(f: &Form, n: &str) -> bool {
    f.find(n).unwrap_or_else(|| panic!("{n}")).visible
}

fn frames(colors: &[[u8; 4]]) -> Vec<u8> {
    let data: Vec<u8> = colors.iter().flatten().copied().collect();
    let img = SkinImage {
        source: ImageFormat::Aclimg32,
        version: 1,
        pixels: Some(Pixels {
            format: Pixels::detect_format(&data),
            width: colors.len() as u32,
            height: 1,
            data,
            compressed: true,
        }),
        layout: Some(Layout {
            orientation: Orientation::Horizontal,
            frame_count: colors.len() as u32,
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

/// Farbe für Einzelbild k (eindeutig, deckend).
fn color(k: u8) -> [u8; 4] {
    [k * 20, 255 - k * 20, 100, 255]
}

/// Steuerelement 10×10 an x.
fn placed(class: &str, name: &str, x: i32, list: &[(&str, &str)], extra: Vec<Element>) -> Element {
    let mut c = control(class, name, list, extra);
    let p = &mut c.children[0].children[0];
    *p = Element::new("property")
        .attr("name", "PlaceInfo")
        .attr("anchors", "1,1,0,0")
        .attr("margins", format!("{x},0,0,0"))
        .attr("Size", "10,10");
    c
}

/// Ein Formular „Main“ mit einem Container und Steuerelementen (Breite `width`, Höhe `height`).
fn bar_form(controls: Vec<Element>, width: usize, height: usize, extra: Vec<Resource>) -> Skin {
    let main = layout(
        vec![with(
            item(
                "LayoutContainer",
                "Bar",
                &[
                    ("Alignment", "laClient"),
                    ("SizeMinimal", &format!("{width},{height}")),
                ],
                vec![],
            ),
            "controls",
            controls,
        )],
        vec![],
    );
    skin(vec![("Main", main)], extra)
}

/// Testfall 6 (v0.9): Knöpfe mit 4 Einzelbildern an Aktionen im Ruhezustand.
#[test]
fn case6_unavailable_actions_show_frame_3() {
    let four = Resource {
        kind: ResourceKind::Image,
        name: "Four".into(),
        data: frames(&(0..4).map(color).collect::<Vec<_>>()),
    };
    let act = |source: &str| bindings(vec![link(source, "Action", "Action", "")]);
    let cases: [(&str, u8); 9] = [
        ("acPlayableFileShowQTE", 3),
        ("acPlayerNextTrack", 0),
        ("acPlayerRepeatPartAB", 3),
        ("acPlayableFileCopyFileToClipboard", 3),
        ("acPlayableFileFolder", 3),
        ("acPlaylistFocusedItemShowQTE", 3),
        ("acPlaylistOpenFolderWithSelectedFile", 3),
        ("acPlayerRadioCapture", 3),
        ("acPlayerPlay", 0),
    ];
    let controls: Vec<Element> = cases
        .iter()
        .enumerate()
        .map(|(k, (a, _))| {
            placed(
                "Button",
                &format!("B{k}"),
                10 * k as i32,
                &[("Skin", "Four")],
                vec![act(a)],
            )
        })
        .collect();
    let width = 10 * cases.len();
    let s = bar_form(controls, width, 10, vec![four]);
    let mut f = Form::load(&s, "Main").unwrap();
    f.layout((width as u32, 10));
    let mut surf = Surface::new(width as u32, 10).unwrap();
    f.render(&mut surf);
    for (k, (a, want)) in cases.iter().enumerate() {
        assert_eq!(
            surf.pixel(10 * k as i32 + 5, 5),
            Some(color(*want)),
            "{a}: Einzelbild {want}"
        );
    }
}

/// Testfall 7 (v0.10), erster Teil: `<TabControl>.Viewport` = 0 blendet den gebundenen
/// Container aus; `prvMusicLibraryManager.BackgroundTaskCount` = 0 ebenso.
#[test]
fn case7_viewport_and_background_tasks() {
    let vis = |source: &str, pin: &str| bindings(vec![link(source, pin, "Visibility", "")]);
    let main = layout(
        vec![
            with(
                item(
                    "LayoutContainer",
                    "Tabs",
                    &[("Alignment", "laTop"), ("SizeMinimal", "0,10")],
                    vec![],
                ),
                "controls",
                vec![placed("TabControl", "T", 0, &[], vec![])],
            ),
            item(
                "LayoutContainer",
                "ListButtons",
                &[("Alignment", "laTop"), ("SizeMinimal", "0,10")],
                vec![vis("T", "Viewport")],
            ),
            item(
                "LayoutContainer",
                "Cancel",
                &[("Alignment", "laTop"), ("SizeMinimal", "0,10")],
                vec![vis("prvMusicLibraryManager", "BackgroundTaskCount")],
            ),
            item(
                "LayoutContainer",
                "Shown",
                &[("Alignment", "laTop"), ("SizeMinimal", "0,10")],
                vec![],
            ),
        ],
        vec![],
    );
    let s = skin(vec![("Main", main)], vec![]);
    let mut f = Form::load(&s, "Main").unwrap();
    f.layout((50, 40));
    assert!(!visible(&f, "ListButtons"));
    assert!(!visible(&f, "Cancel"));
    assert!(visible(&f, "Shown"));
    assert!(
        f.warnings().iter().all(|w| !w.contains("Viewport")),
        "{:?}",
        f.warnings()
    );
}

/// Testfall 7 (v0.10), zweiter Teil: Button mit Binding `GroupingPresets` → `DisplayValue`
/// zeigt `No grouping` statt `Caption`; `--dump-rects` mit `text „No grouping“`.
#[test]
fn case7_grouping_presets_display_value() {
    if !std::path::Path::new(TAHOMA).exists() {
        eprintln!("übersprungen: {TAHOMA} fehlt");
        return;
    }
    let mut font = Element::new("property").attr("name", "Fonts");
    font.children = vec![{
        let mut n = Element::new("property").attr("name", "Normal");
        n.children = vec![prop("Name", "Tahoma"), prop("Height", "-11")];
        n
    }];
    let mut b = placed(
        "Button",
        "Grouping",
        0,
        &[("Caption", "Caption")],
        vec![
            font,
            bindings(vec![link(
                "prvMusicLibraryManager",
                "GroupingPresets",
                "DisplayValue",
                "",
            )]),
        ],
    );
    // 100×20 statt 10×10
    b.children[0].children[0] = Element::new("property")
        .attr("name", "PlaceInfo")
        .attr("anchors", "1,1,0,0")
        .attr("margins", "0,0,0,0")
        .attr("Size", "100,20");
    let s = bar_form(vec![b], 100, 20, vec![]);
    let mut f = Form::load(&s, "Main").unwrap();
    f.layout((100, 20));
    let i = f
        .nodes()
        .iter()
        .position(|n| n.name.as_deref() == Some("Grouping"))
        .unwrap();
    assert_eq!(f.text_of(i).as_deref(), Some("No grouping"));
    let dump = f.dump_rects();
    assert!(dump.contains("text „No grouping“ ("), "{dump}");
    // ohne Binding: Caption
    let plain = placed("Button", "P", 0, &[("Caption", "Caption")], vec![]);
    let s = bar_form(vec![plain], 10, 10, vec![]);
    let f = Form::load(&s, "Main").unwrap();
    let i = f
        .nodes()
        .iter()
        .position(|n| n.name.as_deref() == Some("P"))
        .unwrap();
    assert_eq!(f.text_of(i).as_deref(), Some("Caption"));
}

const TAHOMA: &str = "/usr/share/wine/fonts/tahoma.ttf";

/// Testfall 8 (v0.11): Binding auf `TargetPin="Action"` mit `SourcePin` ≠ `Action` (hier
/// `X.ActivePage` mit Ausdruck) lässt die TextDisplay verfügbar → Einzelbild 0, ohne
/// Abdeckung durch Bild 1 (Rückfrage 71). Zum Vergleich: eine nicht verfügbare Aktion über
/// `Action` macht das Element nicht verfügbar.
#[test]
fn case8_action_binding_from_other_pin_keeps_available() {
    let two = Resource {
        kind: ResourceKind::Image,
        name: "Two".into(),
        data: frames(&[color(0), color(1)]),
    };
    let controls = vec![
        placed("TabControl", "X", 0, &[], vec![]),
        placed(
            "TextDisplay",
            "TD",
            10,
            &[("Skin", "Two")],
            vec![bindings(vec![link(
                "X",
                "ActivePage",
                "Action",
                "(value + 1) MOD 7",
            )])],
        ),
        placed(
            "TextDisplay",
            "Gone",
            20,
            &[("Skin", "Two")],
            vec![bindings(vec![link(
                "acPlayerRadioCapture",
                "Action",
                "Action",
                "",
            )])],
        ),
    ];
    // Wert-Pin einer eingebauten Quelle (Ruhewert 0) auf `Action`: ebenfalls verfügbar
    let mut controls = controls;
    controls.push(placed(
        "Button",
        "Repeat",
        30,
        &[],
        vec![bindings(vec![link(
            "acPlayerRepeat",
            "State",
            "Action",
            "",
        )])],
    ));
    let s = bar_form(controls, 40, 10, vec![two]);
    let mut f = Form::load(&s, "Main").unwrap();
    f.layout((40, 10));
    let mut surf = Surface::new(40, 10).unwrap();
    f.render(&mut surf);
    assert_eq!(surf.pixel(15, 5), Some(color(0)), "TD: Einzelbild 0");
    assert!(f.find("TD").unwrap().available);
    assert!(!f.find("Gone").unwrap().available);
    assert!(f.find("Repeat").unwrap().available);
}

const LIBERATION: &str = "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf";

/// v0.14 §10: `<Playlist>.Viewport` (Liste über `link:Playlist`) ruht auf 0. Der rechte
/// Container mit der Bildlaufleiste fällt weg, der laClient-Nachbar wird breiter, und die
/// mittige Textanzeige darin liegt mittig in der vollen Breite (M5: 265 statt 252).
#[test]
fn playlist_viewport_rests_at_zero() {
    let vis = |source: &str, pin: &str| bindings(vec![link(source, pin, "Visibility", "")]);
    let list = Element::new("control")
        .attr("link", "Playlist")
        .attr("name", "Playlist")
        .child(
            Element::new("properties").child(
                Element::new("property")
                    .attr("name", "PlaceInfo")
                    .attr("anchors", "1,1,1,1")
                    .attr("margins", "0,0,0,0")
                    .attr("Size", "10,10"),
            ),
        );
    let mut info = control(
        "TextDisplay",
        "Info",
        &[("Template", "Info"), ("Alignment", "taCenter")],
        vec![],
    );
    info.children[0].children[0] = Element::new("property")
        .attr("name", "PlaceInfo")
        .attr("anchors", "1,1,1,1")
        .attr("margins", "0,0,0,0")
        .attr("Size", "10,10");
    let main = layout(
        vec![
            with(
                item(
                    "LayoutContainer",
                    "Lists",
                    &[("Alignment", "laTop"), ("SizeMinimal", "0,40")],
                    vec![],
                ),
                "controls",
                vec![list],
            ),
            item(
                "LayoutContainer",
                "B",
                &[("Alignment", "laRight"), ("SizeMinimal", "13,0")],
                vec![vis("Playlist", "Viewport")],
            ),
            with(
                item("LayoutContainer", "A", &[("Alignment", "laClient")], vec![]),
                "controls",
                vec![info],
            ),
        ],
        vec![],
    );
    let s = skin(vec![("Main", main)], vec![]);
    let mut f = Form::load(&s, "Main").unwrap();
    f.layout((265, 60));
    assert!(!visible(&f, "B"));
    let a = f.find("A").unwrap().rect;
    assert_eq!((a.x, a.y, a.w, a.h), (0, 40, 265, 20));
    let i = f
        .nodes()
        .iter()
        .position(|n| n.name.as_deref() == Some("Info"))
        .unwrap();
    assert_eq!(f.nodes()[i].rect.w, 265);
    assert!(
        f.warnings().iter().all(|w| !w.contains("Viewport")),
        "{:?}",
        f.warnings()
    );
    // Text mittig in der vollen Breite: Stift = ⌊(265 − M) / 2⌋
    if std::path::Path::new(LIBERATION).exists() {
        let (_, t) = f.text_layout(i).unwrap();
        assert_eq!(t.pen, (265 - t.measure) / 2);
    }
}

/// v0.14 §10 [UNBESTÄTIGT]: `Viewport` von `MLTable`/`MLGroupingTree` ebenso 0.
#[test]
fn library_list_viewport_rests_at_zero() {
    let vis = |source: &str| bindings(vec![link(source, "Viewport", "Visibility", "")]);
    let list = |l: &str| {
        Element::new("control")
            .attr("link", l)
            .attr("name", format!("L{l}"))
            .child(
                Element::new("properties").child(
                    Element::new("property")
                        .attr("name", "PlaceInfo")
                        .attr("anchors", "1,1,0,0")
                        .attr("margins", "0,0,0,0")
                        .attr("Size", "10,10"),
                ),
            )
    };
    let main = layout(
        vec![
            with(
                item(
                    "LayoutContainer",
                    "Lists",
                    &[("Alignment", "laTop"), ("SizeMinimal", "0,10")],
                    vec![],
                ),
                "controls",
                vec![list("MLTable"), list("MLGroupingTree")],
            ),
            item(
                "LayoutContainer",
                "T",
                &[("Alignment", "laTop"), ("SizeMinimal", "0,10")],
                vec![vis("LMLTable")],
            ),
            item(
                "LayoutContainer",
                "G",
                &[("Alignment", "laTop"), ("SizeMinimal", "0,10")],
                vec![vis("LMLGroupingTree")],
            ),
        ],
        vec![],
    );
    let s = skin(vec![("Main", main)], vec![]);
    let mut f = Form::load(&s, "Main").unwrap();
    f.layout((50, 40));
    assert!(!visible(&f, "T"));
    assert!(!visible(&f, "G"));
}

/// v0.15 §10: Aktions-Pins an `Visibility` liefern die Verfügbarkeit der Aktion. Im
/// Ruhezustand sind `<TabControl>.ScrollDown`/`ScrollUp` nicht verfügbar → die Knöpfe sind
/// verborgen (auch mit zusätzlichen `Action`-/`ActionOnHold`-Bindings auf denselben Pin).
/// Verfügbare Aktionen (`acPlayerNextTrack.Action`) → sichtbar, ohne Warnung.
#[test]
fn action_pins_bound_to_visibility() {
    let scroll = |pin: &str| {
        bindings(vec![
            link("T", pin, "Action", ""),
            link("T", pin, "ActionOnHold", ""),
            link("T", pin, "Visibility", ""),
        ])
    };
    let vis = |source: &str, pin: &str| bindings(vec![link(source, pin, "Visibility", "")]);
    let controls = vec![
        placed(
            "TabControl",
            "T",
            0,
            &[],
            vec![bindings(vec![link(
                "prvPlaylistManager",
                "Action",
                "Action",
                "",
            )])],
        ),
        placed("Button", "Down", 10, &[], vec![scroll("ScrollDown")]),
        placed("Button", "Up", 20, &[], vec![scroll("ScrollUp")]),
        placed(
            "Button",
            "Next",
            30,
            &[],
            vec![vis("acPlayerNextTrack", "Action")],
        ),
        placed(
            "Button",
            "Radio",
            40,
            &[],
            vec![vis("acPlayerRadioCapture", "Action")],
        ),
        placed(
            "Button",
            "QTE",
            50,
            &[],
            vec![vis("acPlayableFileShowQTE", "Action")],
        ),
        // Wert-Pin eines Objekts bleibt kein Aktions-Pin (Klasse ohne Eintrag → sichtbar)
        placed("Button", "Page", 60, &[], vec![vis("T", "ActivePage")]),
    ];
    let s = bar_form(controls, 70, 10, vec![]);
    let mut f = Form::load(&s, "Main").unwrap();
    f.layout((70, 10));
    assert!(!visible(&f, "Down"));
    assert!(!visible(&f, "Up"));
    assert!(visible(&f, "Next"));
    assert!(!visible(&f, "Radio"));
    assert!(!visible(&f, "QTE"));
    assert!(visible(&f, "Page"));
    let w = f.warnings();
    assert!(
        w.iter().all(|w| !w.contains("ScrollDown")
            && !w.contains("ScrollUp")
            && !w.contains("acPlayerNextTrack")),
        "{w:?}"
    );
}
