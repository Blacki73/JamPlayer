//! `docs/spec/skin-list-controls.md` v0.3/v0.4 (Testfälle 14–17, §1.5 Beschnitt, §2.3, §3) und
//! `skin-layout.md` v0.15 §4.1 (Zeichenreihenfolge in zwei Durchgängen). Alle Daten synthetisch.

use std::path::Path;

use jam_render::{Rect, Surface};
use jam_skin_engine::{Form, MouseButton};
use jam_skin_format::image::{
    write_aclimg32, ContentOffsets, Draw, DrawFlags, ImageFormat, Layout, Margins, Orientation,
    Pixels, SkinImage, StretchMode,
};
use jam_skin_format::xml::{write_sxml, Element, ImageSet, ImageSetVariant};
use jam_skin_format::{Resource, ResourceKind, Skin};

const TAHOMA: &str = "/usr/share/wine/fonts/tahoma.ttf";

fn fonts_present() -> bool {
    let ok = Path::new(TAHOMA).exists();
    if !ok {
        eprintln!("übersprungen: Tahoma fehlt (siehe Containerfile)");
    }
    ok
}

/// Deckende Farbe als BGRA-Pixel.
const fn px(r: u8, g: u8, b: u8) -> [u8; 4] {
    [b, g, r, 255]
}

const RED: [u8; 4] = px(255, 0, 0);
const GREEN: [u8; 4] = px(0, 160, 0);
const BLUE: [u8; 4] = px(0, 0, 255);
const YELLOW: [u8; 4] = px(255, 255, 0);
const MAGENTA: [u8; 4] = px(255, 0, 255);
const CYAN: [u8; 4] = px(0, 255, 255);
const ORANGE: [u8; 4] = px(255, 128, 0);
const GRAY: [u8; 4] = px(128, 128, 128);
const WHITE: [u8; 4] = px(255, 255, 255);

fn argb(c: [u8; 4]) -> String {
    (u32::from(c[3]) << 24 | u32::from(c[2]) << 16 | u32::from(c[1]) << 8 | u32::from(c[0]))
        .to_string()
}

fn prop(name: &str, value: &str) -> Element {
    Element::new("property")
        .attr("name", name)
        .attr("value", value)
}

fn nested(name: &str, children: Vec<Element>) -> Element {
    let mut p = Element::new("property").attr("name", name);
    p.children = children;
    p
}

fn color(name: &str, c: [u8; 4]) -> Element {
    nested(name, vec![prop("Value", &argb(c))])
}

fn font(name: &str) -> Element {
    nested(
        name,
        vec![
            prop("Name", "Tahoma"),
            prop("Height", "-11"),
            prop("Color", "-16777216"),
        ],
    )
}

/// Bild mit einfarbigen Einzelbildern fw × fh nebeneinander und Content Offsets `b`.
fn image(name: &str, fw: u32, fh: u32, colors: &[[u8; 4]], b: [i32; 4]) -> Resource {
    let n = colors.len() as u32;
    let w = fw * n;
    let mut data = Vec::new();
    for _y in 0..fh {
        for x in 0..w {
            data.extend_from_slice(&colors[(x / fw) as usize]);
        }
    }
    let img = SkinImage {
        source: ImageFormat::Aclimg32,
        version: 1,
        pixels: Some(Pixels {
            format: Pixels::detect_format(&data),
            width: w,
            height: fh,
            data,
            compressed: true,
        }),
        layout: Some(Layout {
            orientation: Orientation::Horizontal,
            frame_count: n,
            content_offsets: ContentOffsets {
                left: b[0],
                top: b[1],
                right: b[2],
                bottom: b[3],
            },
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

fn place(x: i32, y: i32, w: i32, h: i32) -> Element {
    Element::new("property")
        .attr("name", "PlaceInfo")
        .attr("anchors", "1,1,0,0")
        .attr("margins", format!("{x},{y},0,0"))
        .attr("Size", format!("{w},{h}"))
}

/// Steuerelement `attr="value"` (`class` oder `link`).
fn control(
    attr: (&str, &str),
    name: &str,
    r: (i32, i32, i32, i32),
    props: Vec<Element>,
) -> Element {
    let mut p = Element::new("properties").child(place(r.0, r.1, r.2, r.3));
    p.children.extend(props);
    Element::new("control")
        .attr(attr.0, attr.1)
        .attr("name", name)
        .child(p)
}

fn binding(source: &str, pin: &str, target: &str, expr: Option<&str>) -> Element {
    let mut l = Element::new("link")
        .attr("Source", source)
        .attr("SourcePin", pin)
        .attr("TargetPin", target);
    if let Some(e) = expr {
        l = l.attr("Expression", e);
    }
    nested("Bindings", vec![l])
}

/// Formular `Main`: Wurzel-Container `Root` (laClient) mit den Steuerelementen.
fn skin(controls: Vec<Element>, extra: Vec<Resource>) -> Skin {
    let mut c = Element::new("controls");
    c.children = controls;
    let root = Element::new("item")
        .attr("class", "LayoutContainer")
        .attr("name", "Root")
        .child(Element::new("properties").child(prop("Alignment", "laClient")))
        .child(c);
    skin_items(vec![root], extra)
}

fn skin_items(items: Vec<Element>, extra: Vec<Resource>) -> Skin {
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
    s.resources.extend(extra);
    s
}

fn load(s: &Skin, size: (u32, u32), with_text: bool) -> (Form, Surface) {
    let mut f = Form::load(s, "Main").unwrap();
    f.set_text_enabled(with_text);
    f.layout(size);
    let mut sf = Surface::new(size.0, size.1).unwrap();
    f.render(&mut sf);
    (f, sf)
}

fn at(s: &Surface, x: i32, y: i32) -> [u8; 4] {
    s.pixel(x, y).unwrap()
}

// ------------------------------------------------------------------------- Testfall 14

/// Testfall 14: `S.Cancel` → `Action` zeigt „nicht verfügbar“ (Einzelbild 3);
/// `S.Focused` → `Visibility` mit `NOT Value` → sichtbar; `S.Text` → `Visibility` → unsichtbar.
#[test]
fn case14_search_edit_pins() {
    let search = control(("class", "SearchEdit"), "S", (0, 0, 50, 10), vec![]);
    let btn = control(
        ("class", "Button"),
        "B",
        (60, 0, 10, 10),
        vec![prop("Skin", "btn"), binding("S", "Cancel", "Action", None)],
    );
    let vis = control(
        ("class", "Panel"),
        "V",
        (80, 0, 10, 10),
        vec![binding("S", "Focused", "Visibility", Some("NOT Value"))],
    );
    let text = control(
        ("class", "Panel"),
        "T",
        (100, 0, 10, 10),
        vec![binding("S", "Text", "Visibility", None)],
    );
    let s = skin(
        vec![search, btn, vis, text],
        vec![image("btn", 10, 10, &[RED, GREEN, BLUE, YELLOW], [0; 4])],
    );
    let (f, sf) = load(&s, (120, 10), false);
    assert_eq!(at(&sf, 65, 5), YELLOW);
    assert!(!f.find("B").unwrap().available);
    assert!(f.find("V").unwrap().visible);
    assert!(!f.find("T").unwrap().visible);
}

/// `MLTable.GroupMode` = 0 (§3.4).
#[test]
fn mltable_group_mode_zero() {
    let p = |expr: &str| {
        control(
            ("class", "Panel"),
            "P",
            (0, 0, 10, 10),
            vec![binding("MLTable", "GroupMode", "Visibility", Some(expr))],
        )
    };
    let (f, _) = load(&skin(vec![p("NOT Value")], vec![]), (10, 10), false);
    assert!(f.find("P").unwrap().visible);
    let (f, _) = load(&skin(vec![p("Value")], vec![]), (10, 10), false);
    assert!(!f.find("P").unwrap().visible);
}

// ------------------------------------------------------------------------ Testfälle 15, 16

fn table_props(extra: Vec<Element>) -> Vec<Element> {
    let mut style = vec![
        color("BorderColor", RED),
        color("BackgroundColor", GREEN),
        color("RowColor1", px(200, 200, 200)),
        color("RowColor2", px(100, 100, 100)),
        color("GridColor", BLUE),
        prop("RowContentOffsets", "3,2,3,2"),
        font("ColumnHeaderFont"),
        prop("ColumnHeader", "hd"),
        prop("ColumnHeaderFilterButton", "fb"),
    ];
    style.extend(extra);
    vec![
        font("Font"),
        nested("Style", style),
        nested(
            "StyleScrollBox",
            vec![
                prop("TextureButtonsHorz", "sbb"),
                prop("TextureBackgroundHorz", "sbt"),
                prop("TextureThumbHorz", "sbm"),
            ],
        ),
    ]
}

fn table_images(header_b: [i32; 4]) -> Vec<Resource> {
    vec![
        image("hd", 4, 4, &[YELLOW], header_b),
        image("fb", 10, 10, &[MAGENTA], [0; 4]),
        image("sbb", 10, 10, &[CYAN, RED, RED, RED, ORANGE], [0; 4]),
        image("sbt", 4, 10, &[GRAY], [0; 4]),
        image("sbm", 4, 10, &[WHITE], [0; 4]),
    ]
}

const ROW1: [u8; 4] = px(200, 200, 200);
const ROW2: [u8; 4] = px(100, 100, 100);

/// Testfall 15: Rahmen, Kopf, Filterknöpfe, Zeilen, Gitter, Bildlaufleiste.
#[test]
fn case15_mltable() {
    if !fonts_present() {
        return;
    }
    let t = control(
        ("link", "MLTable"),
        "L",
        (0, 0, 300, 200),
        table_props(vec![]),
    );
    let s = skin(vec![t], table_images([0; 4]));
    let (f, sf) = load(&s, (300, 200), false);
    // Rahmen bei x = 0 und 299, Hintergrund bei 1
    assert_eq!(at(&sf, 0, 100), RED);
    assert_eq!(at(&sf, 299, 100), RED);
    assert_eq!(at(&sf, 1, 100), GREEN);
    assert_eq!(at(&sf, 150, 0), RED);
    // Kopf y = 2…14
    assert_eq!(at(&sf, 50, 2), YELLOW);
    assert_eq!(at(&sf, 50, 14), YELLOW);
    // Filterknopf bei 292…301 (`Title`); W-7 (skin-library.md v0.3 §3c): keiner bei `#`
    // (92) und `File Name` (192)
    assert_eq!(at(&sf, 92, 7), YELLOW);
    assert_eq!(at(&sf, 195, 7), YELLOW);
    assert_eq!(at(&sf, 292, 7), MAGENTA);
    assert_eq!(at(&sf, 291, 7), YELLOW);
    assert_eq!(at(&sf, 292, 3), MAGENTA);
    assert_eq!(at(&sf, 292, 2), YELLOW);
    // Zeilen ab 15, 17 hoch, Linien bei 32, 50; senkrecht bei 101, 201
    assert_eq!(at(&sf, 50, 15), ROW1);
    assert_eq!(at(&sf, 50, 31), ROW1);
    assert_eq!(at(&sf, 50, 32), BLUE);
    assert_eq!(at(&sf, 50, 33), ROW2);
    assert_eq!(at(&sf, 50, 50), BLUE);
    assert_eq!(at(&sf, 101, 20), BLUE);
    assert_eq!(at(&sf, 201, 20), BLUE);
    assert_eq!(at(&sf, 100, 20), ROW1);
    // Bildlaufleiste y = 188…197
    assert_eq!(at(&sf, 2, 188), CYAN);
    assert_eq!(at(&sf, 11, 197), CYAN);
    assert_eq!(at(&sf, 12, 190), WHITE);
    assert_eq!(at(&sf, 81, 190), WHITE);
    assert_eq!(at(&sf, 82, 190), GRAY);
    assert_eq!(at(&sf, 287, 190), GRAY);
    assert_eq!(at(&sf, 288, 190), ORANGE);
    assert_eq!(at(&sf, 297, 190), ORANGE);
    assert_ne!(at(&sf, 50, 187)[..3], CYAN[..3]);
    // Kopftexte in `--dump-rects`, Klasse als `link:MLTable`
    let dump = f.dump_rects();
    assert!(
        dump.contains("control link:MLTable „L“ (0,0,300,200)"),
        "{dump}"
    );
    for t in ["#", "File Name", "Title"] {
        assert!(dump.contains(&format!("text „{t}“ (")), "{t}: {dump}");
    }
}

/// Testfall 16: ohne Rahmen, nur senkrechte Linien, Kopftextur mit B 5,3,6,4.
#[test]
fn case16_mltable_borders_empty() {
    if !fonts_present() {
        return;
    }
    let t = control(
        ("link", "MLTable"),
        "L",
        (0, 0, 300, 200),
        [
            vec![prop("Borders", ""), prop("GridLines", "tlglVertical")],
            table_props(vec![]),
        ]
        .concat(),
    );
    let s = skin(vec![t], table_images([5, 3, 6, 4]));
    let (f, sf) = load(&s, (300, 200), false);
    // kein Rahmen, Kopf 20 hoch
    assert_eq!(at(&sf, 0, 0), YELLOW);
    assert_eq!(at(&sf, 50, 19), YELLOW);
    assert_eq!(at(&sf, 50, 20), ROW1);
    // Zeilen ohne Lücke
    assert_eq!(at(&sf, 50, 36), ROW1);
    assert_eq!(at(&sf, 50, 37), ROW2);
    // Filterknopf (`Title`, W-7: `#` hat keinen) endet 6 vor dem Spaltenrand: 284…293,
    // senkrecht (20 − 10) / 2 = 5
    assert_eq!(at(&sf, 93, 5), YELLOW);
    assert_eq!(at(&sf, 293, 5), MAGENTA);
    assert_eq!(at(&sf, 284, 14), MAGENTA);
    assert_eq!(at(&sf, 294, 5), YELLOW);
    assert_eq!(at(&sf, 283, 5), YELLOW);
    // Text ab x + 5
    let texts = f.texts();
    let hash = texts.iter().find(|t| t.text == "#").unwrap();
    assert_eq!(hash.layout.pen, 5);
    let name = texts.iter().find(|t| t.text == "File Name").unwrap();
    assert_eq!(name.layout.pen, 105);
}

/// `User Rating` (66 breit, Filterknopf 10) wird mit "..." gekürzt; der Kopf reicht über
/// die letzte Spalte hinaus bis zum rechten Rand.
#[test]
fn mltable_header_truncation_and_rest() {
    if !fonts_present() {
        return;
    }
    let t = control(
        ("link", "MLTable"),
        "L",
        (-1000, 0, 1400, 100),
        table_props(vec![]),
    );
    let s = skin(vec![t], table_images([0; 4]));
    let (f, sf) = load(&s, (400, 100), false);
    let texts: Vec<String> = f.texts().into_iter().map(|t| t.text).collect();
    assert!(
        texts
            .iter()
            .any(|t| t.starts_with("User R") && t.ends_with("...")),
        "{texts:?}"
    );
    // Spalten enden bei −1000 + 2 + 1166 = 168; Kopf danach weiter gelb, ohne Linie
    assert_eq!(at(&sf, 300, 5), YELLOW);
}

// ------------------------------------------------------------------------- Testfall 17

/// Baum mit Index-Texturen (Tahoma −11, Abstand 5); Index-Textur mit Innenabständen `b`.
fn tree_with_textures(b: [i32; 4]) -> (Form, Surface) {
    let t = control(
        ("link", "MLGroupingTree"),
        "G",
        (0, 0, 160, 200),
        vec![
            prop("Borders", ""),
            font("Font"),
            nested(
                "Style",
                vec![
                    color("RowColor1", ROW1),
                    color("RowColor2", ROW2),
                    prop("RowContentOffsets", "3,2,3,2"),
                    font("AlphabeticIndexCellFont"),
                    font("AlphabeticIndexCellFontSelected"),
                    prop("AlphabeticIndexIndentBetweenCells", "5"),
                    prop("AlphabeticIndex", "ix"),
                    prop("AlphabeticIndexCell", "ce"),
                ],
            ),
        ],
    );
    let s = skin(
        vec![t],
        vec![
            image("ix", 4, 4, &[GRAY], b),
            image("ce", 4, 4, &[RED, GREEN, BLUE], [0; 4]),
        ],
    );
    load(&s, (160, 200), false)
}

/// Prüft Zelle (Einzelbild 2, 35×15) bei (cx, cy), Index `ih` hoch, erste Zeile darunter.
fn check_tree(f: &Form, sf: &Surface, cx: i32, cy: i32, ih: i32) {
    assert_eq!(at(sf, cx, cy), BLUE);
    assert_eq!(at(sf, cx + 34, cy + 14), BLUE);
    assert_eq!(at(sf, cx + 35, cy + 5), GRAY);
    assert_eq!(at(sf, cx + 5, cy + 15), GRAY);
    assert_eq!(at(sf, 100, ih - 1), GRAY);
    assert_eq!(at(sf, 100, ih), ROW1);
    // keine Gitterfarbe, Zeilen 17 hoch
    assert_eq!(at(sf, 100, ih + 16), ROW1);
    assert_eq!(at(sf, 100, ih + 17), ROW2);
    let star = f.texts().into_iter().find(|t| t.text == "*").unwrap();
    let ink = star.layout.ink().unwrap();
    assert!(Rect::new(cx, cy, 35, 15).contains(ink.x, ink.y), "{ink:?}");
    assert!(f.dump_rects().contains("text „*“ ("));
}

/// Testfall 17: Index 25 hoch, Zelle 35×15 (Einzelbild 2), erste Zeile darunter. Seit v0.7
/// liegt die Zelle an der Inhaltsecke (vorher um den Abstand 5 eingerückt bei (5, 5)).
#[test]
fn case17_grouping_tree_textures() {
    if !fonts_present() {
        return;
    }
    let (f, sf) = tree_with_textures([0; 4]);
    check_tree(&f, &sf, 0, 0, 25);
}

/// Testfall 22: Index-Textur B 2,2,2,10: Zelle bei (+2, +2), Index 2 + 15 + 10 + 10 = 37.
#[test]
fn case22_index_texture_offsets() {
    if !fonts_present() {
        return;
    }
    let (f, sf) = tree_with_textures([2, 2, 2, 10]);
    check_tree(&f, &sf, 2, 2, 37);
}

/// Testfall 23: Index-Textur B 0: Zelle bei (+0, +0), Index 25; der Abstand rückt nicht ein.
#[test]
fn case23_index_no_indent() {
    if !fonts_present() {
        return;
    }
    let (_, sf) = tree_with_textures([0; 4]);
    assert_eq!(at(&sf, 0, 0), BLUE);
    assert_eq!(at(&sf, 35, 0), GRAY);
    assert_eq!(at(&sf, 0, 15), GRAY);
}

/// Baum ohne Texturen (§3.3): Index 27 hoch mit Verlauf, Zelle 39×19 bei (+2, +2).
#[test]
fn grouping_tree_without_textures() {
    if !fonts_present() {
        return;
    }
    let t = control(
        ("link", "MLGroupingTree"),
        "G",
        (0, 0, 160, 100),
        vec![prop("Borders", ""), font("AlphabeticIndexCellFont")],
    );
    let (_, sf) = load(&skin(vec![t], vec![]), (160, 100), false);
    assert_eq!(at(&sf, 100, 0), WHITE);
    assert_eq!(at(&sf, 100, 1), px(246, 246, 246));
    assert_eq!(at(&sf, 100, 24), px(188, 188, 188));
    assert_eq!(at(&sf, 100, 25), WHITE);
    assert_eq!(at(&sf, 100, 26), WHITE);
    assert_eq!(at(&sf, 100, 27)[3], 0);
    assert_eq!(at(&sf, 2, 2), px(0, 0, 0));
    assert_eq!(at(&sf, 40, 20), px(0, 0, 0));
    assert_eq!(at(&sf, 3, 3), px(255, 178, 47));
    assert_eq!(at(&sf, 41, 10)[..3], at(&sf, 100, 10)[..3]);
}

/// `Playlist` (leer) und `DropWheel_*` zeichnen im Ruhezustand nichts.
#[test]
fn playlist_link_draws_nothing() {
    let p = control(
        ("link", "Playlist"),
        "P",
        (0, 0, 50, 50),
        vec![nested("Style", vec![color("BackgroundColor", RED)])],
    );
    let (f, sf) = load(&skin(vec![p], vec![]), (50, 50), false);
    assert_eq!(at(&sf, 10, 10)[3], 0);
    assert!(f.dump_rects().contains("control link:Playlist „P“"));
}

// ------------------------------------------------------------- Registertext (v0.4 §1.5)

/// Karte 35 hoch mit TextOffsets 16,16,16,16 (Textrechteck 3 hoch): Text ganz sichtbar,
/// senkrecht um das Textrechteck mittig.
#[test]
fn tab_text_clipped_to_card_only() {
    if !fonts_present() {
        return;
    }
    let opts = nested(
        "TabsOptions",
        vec![
            prop("Skin", "tab"),
            font("Font"),
            font("FontActive"),
            prop("TextOffsets", "16,16,16,16"),
            prop("TextOffsetsActive", "16,16,16,16"),
        ],
    );
    let t = control(
        ("class", "TabControl"),
        "T",
        (0, 0, 200, 35),
        vec![
            opts,
            binding("prvPlaylistManager", "Action", "Action", None),
        ],
    );
    let (f, _) = load(
        &skin(vec![t], vec![image("tab", 100, 35, &[GRAY, WHITE], [0; 4])]),
        (200, 35),
        true,
    );
    let d = f.texts().into_iter().find(|t| t.text == "Default").unwrap();
    let ink = d.layout.ink().unwrap();
    assert!(ink.h >= 8, "{ink:?}");
    // Mitte der Tinte nahe der Mitte des Textrechtecks (y 16…18)
    let mid = ink.y + ink.h / 2;
    assert!((15..=20).contains(&mid), "{ink:?}");
}

// --------------------------------------------------- Zeichenreihenfolge (layout v0.15 §4.1)

/// Nachbau von `JAMTEST-ZO`: `Outer` mit Kind `Inner` (laLeft, gelb) und eigenen
/// Steuerelementen `Panel` rot, `Animator` blau; `Inner` hat ein `Panel` grün. Ergebnis: Rot und
/// Blau über Gelb, Grün über Rot und Blau – unabhängig von der Dokumentreihenfolge.
#[test]
fn draw_order_two_passes() {
    let panel = |name: &str, r: (i32, i32, i32, i32), c: [u8; 4]| {
        control(("class", "Panel"), name, r, vec![color("Color", c)])
    };
    let anim = control(
        ("class", "Animator"),
        "A",
        (40, 0, 60, 40),
        vec![prop("Skin", "blue")],
    );
    let outer = |controls_first: bool| {
        let mut ctl = Element::new("controls");
        ctl.children = vec![panel("R", (0, 0, 60, 40), RED), anim.clone()];
        let mut inner_ctl = Element::new("controls");
        inner_ctl.children = vec![panel("G", (20, 10, 60, 10), GREEN)];
        let inner = Element::new("item")
            .attr("class", "LayoutContainer")
            .attr("name", "Inner")
            .child(
                Element::new("properties")
                    .child(prop("Alignment", "laLeft"))
                    .child(prop("SizeMinimal", "100,40"))
                    .child(color("Color", YELLOW)),
            )
            .child(inner_ctl);
        let mut items = Element::new("items");
        items.children = vec![inner];
        let mut el = Element::new("item")
            .attr("class", "LayoutContainer")
            .attr("name", "Outer")
            .child(Element::new("properties").child(prop("Alignment", "laClient")));
        if controls_first {
            el = el.child(ctl).child(items);
        } else {
            el = el.child(items).child(ctl);
        }
        el
    };
    for controls_first in [false, true] {
        let s = skin_items(
            vec![outer(controls_first)],
            vec![image("blue", 4, 4, &[BLUE], [0; 4])],
        );
        let (f, sf) = load(&s, (120, 40), false);
        assert_eq!(f.find("Inner").unwrap().rect, Rect::new(0, 0, 100, 40));
        // Rot und Blau über Gelb
        assert_eq!(at(&sf, 5, 30), RED);
        assert_eq!(at(&sf, 90, 30), BLUE);
        // Grün über Rot und Blau
        assert_eq!(at(&sf, 25, 15), GREEN);
        assert_eq!(at(&sf, 70, 15), GREEN);
        // `--dump-rects` behält die Baumreihenfolge
        let dump = f.dump_rects();
        let pos = |s: &str| dump.find(s).unwrap();
        assert!(pos("„Outer“") < pos("„Inner“"));
    }
}

// ------------------------------------------------------ Playlist-Hintergrund (v0.5 §3.5)

/// 20×40, 2 Einzelbilder untereinander, Ränder A 4,4,4,4: Bild 0 Rand rot, Mitte durchsichtig;
/// Bild 1 ganz grün.
fn playlist_bg(name: &str) -> Resource {
    let mut data = Vec::new();
    for y in 0..40u32 {
        for x in 0..20u32 {
            let p = if y >= 20 {
                GREEN
            } else if !(4..16).contains(&x) || !(4..16).contains(&y) {
                RED
            } else {
                [0, 0, 0, 0]
            };
            data.extend_from_slice(&p);
        }
    }
    let img = SkinImage {
        source: ImageFormat::Aclimg32,
        version: 1,
        pixels: Some(Pixels {
            format: Pixels::detect_format(&data),
            width: 20,
            height: 40,
            data,
            compressed: true,
        }),
        layout: Some(Layout {
            orientation: Orientation::Vertical,
            frame_count: 2,
            margins: Margins {
                left: 4,
                top: 4,
                right: 4,
                bottom: 4,
            },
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

/// Testfall 18: `BackgroundColor` FF102030, darüber `Background` Einzelbild 0 (Rand rot,
/// Mitte durchsichtig); Einzelbild 1 nirgends. Ressource anders benannt als die Eigenschaft.
#[test]
fn case18_playlist_background() {
    let p = control(
        ("link", "Playlist"),
        "P",
        (0, 0, 100, 80),
        vec![nested(
            "Resources",
            vec![
                color("BackgroundColor", px(16, 32, 48)),
                prop("Background", "Playlist.Resources.Skin"),
            ],
        )],
    );
    let (f, sf) = load(
        &skin(vec![p], vec![playlist_bg("Playlist.Resources.Skin")]),
        (100, 80),
        true,
    );
    for (x, y) in [(0, 0), (3, 40), (99, 79), (50, 76), (96, 10), (50, 0)] {
        assert_eq!(at(&sf, x, y), RED, "({x},{y})");
    }
    for (x, y) in [(4, 4), (95, 75), (50, 40), (4, 75), (95, 4)] {
        assert_eq!(at(&sf, x, y), px(16, 32, 48), "({x},{y})");
    }
    for y in 0..80 {
        for x in 0..100 {
            assert_ne!(at(&sf, x, y), GREEN, "({x},{y})");
        }
    }
    // kein Text
    assert!(f.texts().is_empty());
}

/// Testfall 19: ohne `Resources` nichts; darunter der Hintergrund des Elternobjekts.
#[test]
fn case19_playlist_without_resources() {
    let p = control(("link", "Playlist"), "P", (10, 10, 50, 50), vec![]);
    let mut c = Element::new("controls");
    c.children = vec![p];
    let root = Element::new("item")
        .attr("class", "LayoutContainer")
        .attr("name", "Root")
        .child(
            Element::new("properties")
                .child(prop("Alignment", "laClient"))
                .child(color("Color", YELLOW)),
        )
        .child(c);
    let (_, sf) = load(&skin_items(vec![root], vec![]), (80, 80), true);
    for (x, y) in [(10, 10), (35, 35), (59, 59), (0, 0)] {
        assert_eq!(at(&sf, x, y), YELLOW, "({x},{y})");
    }
}

/// `BackgroundColor` mit Alpha 0 zeichnet nichts; halbdurchsichtig wird gemischt.
#[test]
fn playlist_background_color_alpha() {
    let pl = |argb: u32| {
        let p = control(
            ("link", "Playlist"),
            "P",
            (0, 0, 20, 20),
            vec![nested(
                "Resources",
                vec![nested(
                    "BackgroundColor",
                    vec![prop("Value", &argb.to_string())],
                )],
            )],
        );
        load(&skin(vec![p], vec![]), (20, 20), true).1
    };
    assert_eq!(at(&pl(0x00FF_0000), 5, 5)[3], 0);
    let half = at(&pl(0x80FF_0000), 5, 5);
    assert_eq!(half[3], 128);
    assert_eq!(half[2], 128);
}

// --------------------------------------------------------------- v0.6 §3.1, §3.3

fn offsets_el(sides: &[(&str, &str)]) -> Element {
    nested(
        "RowContentOffsets",
        sides.iter().map(|(n, v)| prop(n, v)).collect(),
    )
}

/// Testfall 20: `RowContentOffsets` als Unterelemente: 3,2,3,2 → Zeilenhöhe 17; nur `Top` 2
/// → 15. `All` gilt für Seiten ohne eigenen Eintrag.
#[test]
fn case20_row_content_offsets_subelements() {
    if !fonts_present() {
        return;
    }
    let first_line = |offsets: Element| {
        let t = control(
            ("link", "MLTable"),
            "L",
            (0, 0, 300, 200),
            vec![
                font("Font"),
                nested(
                    "Style",
                    vec![
                        color("RowColor1", ROW1),
                        color("RowColor2", ROW2),
                        color("GridColor", BLUE),
                        font("ColumnHeaderFont"),
                        offsets,
                    ],
                ),
            ],
        );
        let (_, sf) = load(&skin(vec![t], vec![]), (300, 200), false);
        // Zeilen ab y = 15 (Rahmen 2 + Kopf 13); erste Linie bei 15 + Zeilenhöhe
        assert_eq!(at(&sf, 50, 15), ROW1);
        (15..200).find(|&y| at(&sf, 50, y) == BLUE).unwrap() - 15
    };
    let four = [("Left", "3"), ("Top", "2"), ("Right", "3"), ("Bottom", "2")];
    assert_eq!(first_line(offsets_el(&four)), 17);
    assert_eq!(first_line(offsets_el(&[("Top", "2")])), 15);
    // `All` 0 neben eigenen Einträgen (wie in den Proben)
    let with_all = [("All", "0"), ("Top", "2"), ("Bottom", "2")];
    assert_eq!(first_line(offsets_el(&with_all)), 17);
    // `All` für Seiten ohne eigenen Eintrag: oben 1, unten 4
    assert_eq!(first_line(offsets_el(&[("All", "4"), ("Top", "1")])), 18);
    // Wertliste weiter erlaubt
    assert_eq!(first_line(prop("RowContentOffsets", "3,2,3,2")), 17);
}

/// Testfall 21: Baum ohne Index-Texturen: Index 27 hoch, Grauwerte je Zeile nach §3.3 v0.6.
#[test]
fn case21_index_grays() {
    if !fonts_present() {
        return;
    }
    let t = control(
        ("link", "MLGroupingTree"),
        "G",
        (0, 0, 160, 100),
        vec![prop("Borders", ""), font("AlphabeticIndexCellFont")],
    );
    let (_, sf) = load(&skin(vec![t], vec![]), (160, 100), false);
    let gray = |y: i32| -> u8 {
        match y {
            0 | 25 | 26 => 255,
            1..=9 => 246,
            10 => 243,
            11..=22 => 240,
            23 => 232,
            _ => 188,
        }
    };
    for y in 0..27 {
        let g = gray(y);
        // über die ganze Breite gleich (rechts der Zelle)
        for x in [45, 100, 159] {
            assert_eq!(at(&sf, x, y), px(g, g, g), "({x},{y})");
        }
    }
    assert_eq!(at(&sf, 100, 27)[3], 0);
}

// --------------------------------------------------------- list-controls v0.8 §2.2

/// Testfall 24: SearchEdit 60 breit ohne Textur, Tahoma −11, links: das längste p mit
/// M(p + E) ≤ 60, gefolgt von E = „…“ (v0.10; v0.8: "...").
#[test]
fn case24_search_hint_ellipsis() {
    if !fonts_present() {
        return;
    }
    let s = control(
        ("class", "SearchEdit"),
        "S",
        (0, 0, 60, 16),
        vec![font("Font")],
    );
    let (f, _) = load(&skin(vec![s], vec![]), (100, 16), true);
    let i = f
        .nodes()
        .iter()
        .position(|n| n.name.as_deref() == Some("S"))
        .unwrap();
    let (text, l) = f.text_layout(i).unwrap();
    let st = jam_skin_engine::text::TextStyle {
        family: "Tahoma".into(),
        height: -11,
        color: 0xFF00_0000,
        bold: false,
        italic: false,
        underline: false,
        strikeout: false,
        shadow: None,
        halign: jam_skin_engine::text::HAlign::Left,
        valign: jam_skin_engine::text::VAlign::Center,
        bitmaps: true,
        mono_hinting: false,
        embedded_fonts: true,
        smooth: false,
    };
    let db = jam_skin_engine::text::FontDb::default();
    let m = |t: &str| jam_skin_engine::text::measure(&db, &st, t).unwrap();
    let p = text.strip_suffix('\u{2026}').expect(&text);
    assert!(m(&text) <= 60, "{text}");
    let next: String = "Quick search".chars().take(p.chars().count() + 1).collect();
    assert!(m(&(next + "\u{2026}")) > 60, "{text}");
    assert_eq!(l.pen, 0);
    assert!(l.ink().unwrap().right() <= 60);
}

// skin-list-controls.md v0.9 §3.2: Höhe der waagerechten Bildlaufleiste

/// Bild `w`×`h` aus `n` senkrecht gestapelten Einzelbildern; `px(x, y_im_einzelbild)`.
fn stacked_image(
    name: &str,
    w: u32,
    fh: u32,
    n: u32,
    px: impl Fn(u32, u32) -> [u8; 4],
) -> Resource {
    let mut data = Vec::new();
    for y in 0..fh * n {
        for x in 0..w {
            data.extend_from_slice(&px(x, y % fh));
        }
    }
    let img = SkinImage {
        source: ImageFormat::Aclimg32,
        version: 1,
        pixels: Some(Pixels {
            format: Pixels::detect_format(&data),
            width: w,
            height: fh * n,
            data,
            compressed: true,
        }),
        layout: Some(Layout {
            orientation: Orientation::Vertical,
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

/// Bild ohne Pixel (0×0) mit `n` Einzelbildern.
fn empty_image(name: &str, n: u32) -> Resource {
    let img = SkinImage {
        source: ImageFormat::Aclimg32,
        version: 1,
        pixels: Some(Pixels {
            format: 3,
            width: 0,
            height: 0,
            data: Vec::new(),
            compressed: false,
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

/// v0.9 §3.2 (M5): leere Knopftextur (0×0), Spur 14×10, Schieber 19×40 mit 4 Einzelbildern
/// (deckend nur Zeilen 4–5, Bildsatz mit 96-dpi-Variante). Leiste 10 hoch am unteren Rand,
/// Spur über die ganze Breite, Schieber als Linie in Zeile 4–5, Zeilenbereich bis zur Leiste.
#[test]
fn mltable_scrollbar_height_from_largest_texture() {
    if !fonts_present() {
        return;
    }
    let t = control(
        ("link", "MLTable"),
        "L",
        (0, 0, 300, 200),
        table_props(vec![]),
    );
    let set = ImageSet {
        variants: vec![
            ImageSetVariant {
                dpi: 96,
                image: "sbm.96".into(),
            },
            ImageSetVariant {
                dpi: 120,
                image: "sbm.120".into(),
            },
        ],
    };
    let mut res: Vec<Resource> = table_images([0; 4])
        .into_iter()
        .filter(|r| r.name != "sbb" && r.name != "sbt" && r.name != "sbm")
        .collect();
    res.extend([
        empty_image("sbb", 5),
        image("sbt", 14, 10, &[GRAY], [0; 4]),
        stacked_image("sbm.96", 19, 10, 4, |_, y| {
            if (4..=5).contains(&y) {
                WHITE
            } else {
                [0; 4]
            }
        }),
        // 120 dpi: ganz deckend rot und 12 hoch, darf nicht gelten
        stacked_image("sbm.120", 24, 12, 4, |_, _| RED),
        Resource {
            kind: ResourceKind::ImageSet,
            name: "sbm".into(),
            data: write_sxml(&set.to_element()).unwrap(),
        },
    ]);
    let s = skin(vec![t], res);
    let (_, sf) = load(&s, (300, 200), false);
    // Inhalt (2,2)…(297,197); Leiste y = 188…197, Spur über die ganze Breite (keine Knöpfe)
    for x in [2, 150, 297] {
        assert_eq!(at(&sf, x, 188), GRAY, "x {x}");
        assert_eq!(at(&sf, x, 197), GRAY, "x {x}");
    }
    // Schieber: Länge 296 · 296 / 1166 = 75 → x 2…76, sichtbar nur Zeilen 192–193
    for y in 188..198 {
        let want = if (192..=193).contains(&y) {
            WHITE
        } else {
            GRAY
        };
        assert_eq!(at(&sf, 2, y), want, "y {y}");
        assert_eq!(at(&sf, 76, y), want, "y {y}");
        assert_eq!(at(&sf, 77, y), GRAY, "y {y}");
    }
    // Zeilenbereich endet an der Oberkante der Leiste
    let above = at(&sf, 150, 187);
    assert!([ROW1, ROW2, BLUE].contains(&above), "Zeile 187: {above:?}");
    // Rahmen darunter unverändert
    assert_eq!(at(&sf, 150, 199), RED);
}

/// Tabelle mit `n` Zeilen im Zustand (F6b, BUG-040).
fn table_with_rows(n: usize, extra: Vec<Element>) -> Form {
    let t = control(
        ("link", "MLTable"),
        "L",
        (0, 0, 300, 200),
        table_props(vec![]),
    );
    let mut controls = vec![t];
    controls.extend(extra);
    let s = skin(controls, table_images([0; 4]));
    let mut f = Form::load(&s, "Main").unwrap();
    f.set_text_enabled(false);
    let mut st = jam_skin_engine::RestState::default();
    st.set_library(jam_skin_engine::LibraryView {
        rows: std::sync::Arc::new(
            (0..n)
                .map(|k| vec![k.to_string(); jam_skin_engine::ML_COLUMNS.len()])
                .collect(),
        ),
        ..Default::default()
    });
    f.set_pin_source(std::sync::Arc::new(st));
    f.layout((300, 200));
    f
}

/// F6b (BUG-040): Passen nicht alle Zeilen, steht rechts neben den Zeilen eine senkrechte
/// Leiste (Schieber anteilig); mit wenigen Zeilen keine. Die waagerechte Leiste meldet Spur
/// und Schieber.
#[test]
fn mltable_builtin_bars() {
    let f = table_with_rows(3, vec![]);
    let m = f.library_metrics();
    assert!(m.vbar.is_none());
    let h = m.hbar.expect("waagerechte Leiste");
    assert_eq!(h.pos, 0);
    assert!(h.max > 0 && h.thumb.w > 0 && h.track.contains(h.thumb.x, h.thumb.y));
    let f = table_with_rows(200, vec![]);
    let m = f.library_metrics();
    let v = m.vbar.expect("senkrechte Leiste");
    assert_eq!((v.pos, v.page), (0, m.table_rows as i32));
    assert_eq!(v.max, 200 - m.table_rows as i32);
    assert!(v.thumb.h < v.track.h && v.thumb.y == v.track.y);
    // rechts in der Liste (Rahmen 1 px), über der waagerechten Leiste
    assert_eq!(v.bar.right(), 298);
    assert!(v.bar.bottom() <= m.hbar.unwrap().bar.y);
    let mut sf = Surface::new(300, 200).unwrap();
    f.render(&mut sf);
    // Schieber aus der waagerechten Schieber-Textur (weiß)
    assert_eq!(at(&sf, v.thumb.x + 1, v.thumb.y + 1), WHITE);
}

/// F6b (BUG-040): Eine `ScrollBar` des Skins an `MLTable.Viewport` (Verknüpfungsname wie
/// BUG-026) zeigt die Lage, ist nur bei Bedarf sichtbar, blättert per Pfeil und Ziehen (Wunsch
/// an den Player); die eingebaute senkrechte Leiste entfällt dann.
#[test]
fn mltable_bound_scrollbar() {
    let bar = |vis: &str| {
        Element::new("control")
            .attr("class", "ScrollBar")
            .attr("name", "SB")
            .child(
                Element::new("properties")
                    .child(place(300, 0, 10, 200))
                    .child(nested(
                        "Bindings",
                        vec![
                            Element::new("link")
                                .attr("Source", "MLTable")
                                .attr("SourcePin", "Viewport")
                                .attr("TargetPin", "Action"),
                            Element::new("link")
                                .attr("Source", "MLTable")
                                .attr("SourcePin", vis)
                                .attr("TargetPin", "Visibility"),
                        ],
                    )),
            )
    };
    let few = table_with_rows(3, vec![bar("Scrolling")]);
    let sb = few
        .nodes()
        .iter()
        .position(|n| n.name.as_deref() == Some("SB"))
        .unwrap();
    assert!(!few.nodes()[sb].visible, "Leiste ohne Bedarf sichtbar");
    let mut f = table_with_rows(200, vec![bar("Scrolling")]);
    f.layout((320, 200));
    assert!(f.nodes()[sb].visible);
    assert!(f.library_metrics().vbar.is_none(), "doppelte Leiste");
    // Druck unten in die Bahn: eine Seite weiter (Wunsch an den Player)
    f.pointer_down(305, 190, MouseButton::Left);
    f.pointer_up(305, 190, MouseButton::Left);
    let (table, row) = f.take_library_scroll().expect("Bildlauf");
    assert!(table && row > 0, "{row}");
    assert_eq!(f.take_library_scroll(), None);
}
