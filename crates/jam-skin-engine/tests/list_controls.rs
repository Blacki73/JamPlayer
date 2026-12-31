//! `docs/spec/skin-list-controls.md` v0.1: TabControl und SearchEdit im Ruhezustand
//! (Testfälle 1–13), `--dump-rects` (§4). Dazu `skin-text.md` v0.11 §1.2 (MLTable-Ruhewerte über
//! einen Concatenator) und BUG-006 (Button mit `ActivePlaylistName`). Alle Daten synthetisch.

use std::path::Path;

use jam_render::{Rect, Surface};
use jam_skin_engine::{Form, TabItem};
use jam_skin_format::image::{
    write_aclimg32, Draw, DrawFlags, ImageFormat, Layout, Orientation, Pixels, SkinImage,
    StretchMode,
};
use jam_skin_format::xml::{write_sxml, Element};
use jam_skin_format::{Resource, ResourceKind, Skin};

const TAHOMA: &str = "/usr/share/wine/fonts/tahoma.ttf";
const TAHOMA_BOLD: &str = "/usr/share/wine/fonts/tahomabd.ttf";

fn fonts_present() -> bool {
    let ok = Path::new(TAHOMA).exists() && Path::new(TAHOMA_BOLD).exists();
    if !ok {
        eprintln!("übersprungen: Tahoma fehlt (siehe Containerfile)");
    }
    ok
}

/// Farbe des Einzelbilds k (BGRA): 0 rot (200, 0, 0), 1 blau (0, 0, 200).
const FRAME: [[u8; 4]; 2] = [[0, 0, 200, 255], [200, 0, 0, 255]];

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

fn font(name: &str, height: &str, style: &str) -> Element {
    let mut c = vec![
        prop("Name", "Tahoma"),
        prop("Height", height),
        prop("Color", "-1"),
    ];
    if !style.is_empty() {
        c.push(prop("Style", style));
    }
    nested(name, c)
}

/// Bild mit `n` einfarbigen Einzelbildern fw × fh nebeneinander (Farben [`FRAME`]).
fn frames(name: &str, fw: u32, fh: u32, n: u32) -> Resource {
    let colors: Vec<[u8; 4]> = (0..n).map(|k| FRAME[k as usize % 2]).collect();
    colored(name, fw, fh, &colors)
}

/// Bild mit einfarbigen Einzelbildern fw × fh (BGRA, vormultipliziert) nebeneinander.
fn colored(name: &str, fw: u32, fh: u32, colors: &[[u8; 4]]) -> Resource {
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

fn control(class: &str, name: &str, place: (i32, i32, i32, i32), props: Vec<Element>) -> Element {
    let (x, y, w, h) = place;
    let mut p = Element::new("properties").child(
        Element::new("property")
            .attr("name", "PlaceInfo")
            .attr("anchors", "1,1,0,0")
            .attr("margins", format!("{x},{y},0,0"))
            .attr("Size", format!("{w},{h}")),
    );
    p.children.extend(props);
    Element::new("control")
        .attr("class", class)
        .attr("name", name)
        .child(p)
}

fn action(source: &str, pin: &str) -> Element {
    nested(
        "Bindings",
        vec![Element::new("link")
            .attr("Source", source)
            .attr("SourcePin", pin)
            .attr("TargetPin", "Action")],
    )
}

fn skin(controls: Vec<Element>, providers: Vec<Element>, extra: Vec<Resource>) -> Skin {
    let mut items = Element::new("items");
    items.children = vec![Element::new("item")
        .attr("class", "LayoutContainer")
        .attr("name", "Root")
        .child(Element::new("properties").child(prop("Alignment", "laClient")))];
    let mut c = Element::new("controls");
    c.children = controls;
    let doc = Element::new("layout").child(items).child(c);
    let mut pr = Element::new("providers");
    pr.children = providers;
    let schema = Element::new("skin")
        .child(pr)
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

/// TabControl `T` (x 0, y 0, `size`) mit `TabsOptions` und weiteren Eigenschaften; Textur
/// `tab` fw × fh mit 2 Einzelbildern.
fn tab_skin(
    size: (i32, i32),
    source: (&str, &str),
    tex: (u32, u32),
    options: Vec<Element>,
    extra: Vec<Element>,
) -> Skin {
    let mut opts = vec![
        prop("Skin", "tab"),
        font("Font", "-11", ""),
        font("FontActive", "-11", ""),
    ];
    opts.extend(options);
    let mut props = vec![nested("TabsOptions", opts), action(source.0, source.1)];
    props.extend(extra);
    let c = control("TabControl", "T", (0, 0, size.0, size.1), props);
    skin(vec![c], vec![], vec![frames("tab", tex.0, tex.1, 2)])
}

const ML: (&str, &str) = ("prvMusicLibraryManager", "DataSources");
const PL: (&str, &str) = ("prvPlaylistManager", "Action");

fn load(s: &Skin, size: (u32, u32)) -> (Form, Surface) {
    let mut f = Form::load(s, "Main").unwrap();
    f.layout(size);
    let mut sf = Surface::new(size.0, size.1).unwrap();
    f.render(&mut sf);
    (f, sf)
}

fn node(f: &Form, name: &str) -> usize {
    f.nodes()
        .iter()
        .position(|n| n.name.as_deref() == Some(name))
        .unwrap()
}

/// Karten nach Index.
fn tabs(f: &Form) -> Vec<TabItem> {
    let mut t = f.tabs(node(f, "T"));
    t.sort_by_key(|t| t.index);
    t
}

/// Pixel (BGRA, vormultipliziert).
fn pixel(s: &Surface, x: i32, y: i32) -> [u8; 4] {
    s.pixel(x, y).unwrap()
}

/// Farbe (R, G, B) eines deckenden Pixels.
fn rgb(s: &Surface, x: i32, y: i32) -> (u8, u8, u8) {
    let p = pixel(s, x, y);
    (p[2], p[1], p[0])
}

fn texts_of(t: &[TabItem]) -> Vec<String> {
    t.iter()
        .map(|t| t.text.as_ref().map(|x| x.0.clone()).unwrap_or_default())
        .collect()
}

/// Testfall 1: eine Karte „Default“ mit Einzelbild 1, Text mit FontActive, Grundlinie 11.
#[test]
fn case1_playlist_tab() {
    if !fonts_present() {
        return;
    }
    let (f, s) = load(
        &tab_skin((400, 30), PL, (80, 12), vec![], vec![]),
        (400, 30),
    );
    let t = tabs(&f);
    assert_eq!(t.len(), 1);
    assert_eq!(t[0].rect, Rect::new(0, 0, 80, 12));
    assert_eq!((t[0].frame, t[0].active), (1, true));
    let (text, l) = t[0].text.as_ref().unwrap();
    assert_eq!(text, "Default");
    assert_eq!(l.baseline, 11);
    // Einzelbild 1 gezeichnet, rechts daneben nichts
    assert_eq!(rgb(&s, 78, 1), (0, 0, 200));
    assert_eq!(pixel(&s, 90, 5)[3], 0);
}

/// Testfall 2: `TabsOffset` 5,3,7,2 → Karte bei (5, 3).
#[test]
fn case2_tabs_offset() {
    if !fonts_present() {
        return;
    }
    let s = tab_skin(
        (400, 30),
        PL,
        (80, 12),
        vec![],
        vec![prop("TabsOffset", "5,3,7,2")],
    );
    let (f, _) = load(&s, (400, 30));
    assert_eq!(tabs(&f)[0].rect, Rect::new(5, 3, 80, 12));
}

fn ml_auto(extra: Vec<Element>) -> Vec<Element> {
    let mut v = vec![
        prop("AutoSize", "True"),
        prop("TextOffsets", "6,0,6,0"),
        prop("TextOffsetsActive", "6,0,6,0"),
    ];
    v.extend(extra);
    v
}

/// Testfall 3: Bibliothek, `AutoSize`, Abstände 6,0,6,0.
#[test]
fn case3_autosize() {
    if !fonts_present() {
        return;
    }
    let (f, _) = load(
        &tab_skin((400, 30), ML, (30, 12), ml_auto(vec![]), vec![]),
        (400, 30),
    );
    let t = tabs(&f);
    let rects: Vec<Rect> = t.iter().map(|t| t.rect).collect();
    assert_eq!(
        rects,
        [
            Rect::new(0, 0, 68, 30),
            Rect::new(68, 0, 71, 30),
            Rect::new(139, 0, 67, 30),
            Rect::new(206, 0, 61, 30)
        ]
    );
    assert_eq!(t.iter().map(|t| t.frame).collect::<Vec<_>>(), [1, 0, 0, 0]);
    assert_eq!(
        texts_of(&t),
        ["Local files", "Bookmarks", "My Clouds", "Podcasts"]
    );
}

/// Testfall 4: `AutoSizeMaxWidth` 50 → Karten zu 50 mit gekürzten Texten.
#[test]
fn case4_autosize_max_width() {
    if !fonts_present() {
        return;
    }
    let opts = ml_auto(vec![prop("AutoSizeMaxWidth", "50")]);
    let (f, _) = load(&tab_skin((400, 30), ML, (30, 12), opts, vec![]), (400, 30));
    let t = tabs(&f);
    assert!(t.iter().all(|t| t.rect.w == 50));
    assert_eq!(texts_of(&t), ["Loca...", "Book...", "My C...", "Podc..."]);
}

/// Testfall 5: ohne `AutoSize`: Karten 30×12, Texte `L...`, `...`, `...`, `P...`.
#[test]
fn case5_no_autosize() {
    if !fonts_present() {
        return;
    }
    let opts = vec![
        prop("TextOffsets", "6,0,6,0"),
        prop("TextOffsetsActive", "6,0,6,0"),
    ];
    let (f, _) = load(&tab_skin((400, 30), ML, (30, 12), opts, vec![]), (400, 30));
    let t = tabs(&f);
    assert!(t.iter().all(|t| (t.rect.w, t.rect.h) == (30, 12)));
    assert_eq!(
        t.iter().map(|t| t.rect.x).collect::<Vec<_>>(),
        [0, 30, 60, 90]
    );
    assert_eq!(texts_of(&t), ["L...", "...", "...", "P..."]);
}

/// Testfall 6: `FillTheWidth` in 400: vier Karten 100×12.
#[test]
fn case6_fill_the_width() {
    if !fonts_present() {
        return;
    }
    let opts = vec![prop("FillTheWidth", "True")];
    let (f, _) = load(&tab_skin((400, 30), ML, (30, 12), opts, vec![]), (400, 30));
    let t = tabs(&f);
    assert_eq!(
        t.iter().map(|t| t.rect).collect::<Vec<_>>(),
        (0..4)
            .map(|k| Rect::new(100 * k, 0, 100, 12))
            .collect::<Vec<_>>()
    );
}

/// Testfall 7: Textur 80×24 in 200 Breite: 2 Karten; mit `ShowPartiallyVisibleTabs`
/// zusätzlich (160, 0, 40, 24).
#[test]
fn case7_partially_visible() {
    if !fonts_present() {
        return;
    }
    let (f, s) = load(
        &tab_skin((200, 30), ML, (80, 24), vec![], vec![]),
        (200, 30),
    );
    assert_eq!(tabs(&f).len(), 2);
    assert_eq!(pixel(&s, 170, 5)[3], 0);
    let opts = vec![prop("ShowPartiallyVisibleTabs", "True")];
    let (f, s) = load(&tab_skin((200, 30), ML, (80, 24), opts, vec![]), (200, 30));
    let t = tabs(&f);
    assert_eq!(t.len(), 3);
    assert_eq!(t[2].clip, Rect::new(160, 0, 40, 24));
    assert_eq!(rgb(&s, 199, 1), (200, 0, 0));
}

/// Testfall 8: `IndentBetweenTabs` −10: Karten bei 0, 70, 140, 210; aktive oben, sonst
/// nähere über ferneren.
#[test]
fn case8_negative_indent_and_zorder() {
    if !fonts_present() {
        return;
    }
    let opts = vec![prop("IndentBetweenTabs", "-10")];
    let (f, s) = load(&tab_skin((400, 30), ML, (80, 12), opts, vec![]), (400, 30));
    let t = tabs(&f);
    assert_eq!(
        t.iter().map(|t| t.rect.x).collect::<Vec<_>>(),
        [0, 70, 140, 210]
    );
    // Zeichenreihenfolge: 3, 2, 1, 0 → Karte 1 sichtbar ab 80, 2 ab 150, 3 ab 220
    let order: Vec<usize> = f.tabs(node(&f, "T")).iter().map(|t| t.index).collect();
    assert_eq!(order, [3, 2, 1, 0]);
    assert_eq!(rgb(&s, 75, 1), (0, 0, 200));
    assert_eq!(rgb(&s, 81, 1), (200, 0, 0));
    // andere Sortierungen: links bzw. rechts oben, aktive zuletzt
    let order = |z: &str| {
        let opts = vec![prop("IndentBetweenTabs", "-10"), prop("ZOrderSorting", z)];
        let (f, _) = load(&tab_skin((400, 30), ML, (80, 12), opts, vec![]), (400, 30));
        f.tabs(node(&f, "T"))
            .iter()
            .map(|t| t.index)
            .collect::<Vec<_>>()
    };
    assert_eq!(order("tctzFromLeftToRight"), [1, 2, 3, 0]);
    assert_eq!(order("tctzFromRightToLeft"), [3, 2, 1, 0]);
}

/// Testfall 9: `VerticalLayout`, `AutoSize`, Textur 30×12, 400×70: vier Karten 400×12.
#[test]
fn case9_vertical() {
    if !fonts_present() {
        return;
    }
    let s = tab_skin(
        (400, 70),
        ML,
        (30, 12),
        vec![prop("AutoSize", "True")],
        vec![prop("VerticalLayout", "True")],
    );
    let (f, _) = load(&s, (400, 70));
    assert_eq!(
        tabs(&f).iter().map(|t| t.rect).collect::<Vec<_>>(),
        (0..4)
            .map(|k| Rect::new(0, 12 * k, 400, 12))
            .collect::<Vec<_>>()
    );
    // fh 24 in 30 Höhe: eine Karte
    let s = tab_skin(
        (400, 30),
        ML,
        (30, 24),
        vec![],
        vec![prop("VerticalLayout", "True")],
    );
    let (f, _) = load(&s, (400, 30));
    assert_eq!(tabs(&f).len(), 1);
}

/// Testfall 10: Vorgabe-Abstände, `AutoSize`, Höhe 31: Grundlinie 20 bei beiden Zuständen;
/// `AutoSize`-Breite = M.
#[test]
fn case10_default_offsets() {
    if !fonts_present() {
        return;
    }
    let s = tab_skin(
        (400, 31),
        ML,
        (30, 12),
        vec![prop("AutoSize", "True")],
        vec![],
    );
    let (f, _) = load(&s, (400, 31));
    let t = tabs(&f);
    for x in &t {
        let (_, l) = x.text.as_ref().unwrap();
        assert_eq!(l.baseline, 20, "{}", x.name);
        assert_eq!(x.rect.w, l.measure, "{}", x.name);
    }
    // Höhe 12 (ohne AutoSize): inaktiv 10, aktiv 11 (§1.5)
    let (f, _) = load(
        &tab_skin((400, 12), ML, (80, 12), vec![], vec![]),
        (400, 12),
    );
    let b: Vec<i32> = tabs(&f)
        .iter()
        .map(|t| t.text.as_ref().unwrap().1.baseline)
        .collect();
    assert_eq!(b, [11, 10, 10, 10]);
}

fn search(w: i32, h: i32, props: Vec<Element>) -> Element {
    control("SearchEdit", "S", (0, 0, w, h), props)
}

/// Testfall 11: SearchEdit 110×14 ohne Textur, Tahoma 13 fett, Farbe 0xFF999999,
/// HintTextColor 0: Grau 153, Stift 0, Grundlinie 11.
#[test]
fn case11_search_hint() {
    if !fonts_present() {
        return;
    }
    let f_el = nested(
        "Font",
        vec![
            prop("Name", "Tahoma"),
            prop("Height", "13"),
            prop("Style", "fsBold"),
            prop("Color", "-6710887"),
        ],
    );
    let s = skin(
        vec![search(
            110,
            14,
            vec![f_el, nested("HintTextColor", vec![prop("Value", "0")])],
        )],
        vec![],
        vec![],
    );
    let (f, sf) = load(&s, (110, 14));
    let (text, l) = f.text_layout(node(&f, "S")).unwrap();
    assert_eq!(text, "Quick search");
    assert_eq!((l.pen, l.baseline), (0, 11));
    assert_eq!(l.color, 0xFF99_9999);
    let ink = l.ink().unwrap();
    let mut full = false;
    for y in ink.y..ink.bottom() {
        for x in ink.x..ink.right() {
            let p = pixel(&sf, x, y);
            if p[3] == 255 {
                assert_eq!(rgb(&sf, x, y), (153, 153, 153));
                full = true;
            }
        }
    }
    assert!(full);
}

/// Testfall 12: HintTextColor 0xA77B7B7B auf (238, 237, 235): Tinte (163, 163, 162) ±1.
#[test]
fn case12_hint_alpha() {
    if !fonts_present() {
        return;
    }
    let s = skin(
        vec![search(
            110,
            14,
            vec![
                font("Font", "13", "fsBold"),
                nested("Color", vec![prop("Value", &0xFFEE_EDEBu32.to_string())]),
                nested(
                    "HintTextColor",
                    vec![prop("Value", &0xA77B_7B7Bu32.to_string())],
                ),
            ],
        )],
        vec![],
        vec![],
    );
    let (f, sf) = load(&s, (110, 14));
    let (_, l) = f.text_layout(node(&f, "S")).unwrap();
    assert_eq!(l.color, 0xA77B_7B7B);
    let ink = l.ink().unwrap();
    let darkest = (ink.y..ink.bottom())
        .flat_map(|y| (ink.x..ink.right()).map(move |x| (x, y)))
        .map(|(x, y)| rgb(&sf, x, y))
        .min_by_key(|c| u32::from(c.0) + u32::from(c.1) + u32::from(c.2))
        .unwrap();
    let near = |a: u8, b: u8| (i32::from(a) - i32::from(b)).abs() <= 1;
    assert!(
        near(darkest.0, 163) && near(darkest.1, 163) && near(darkest.2, 162),
        "{darkest:?}"
    );
    // Hintergrund ohne Textur: Fläche in `Color`
    assert_eq!(rgb(&sf, 109, 0), (238, 237, 235));
}

/// Testfall 13: `taCenter`, Tahoma 12, 120 breit: Stift bei 29 (M = 62).
#[test]
fn case13_search_center() {
    if !fonts_present() {
        return;
    }
    let s = skin(
        vec![search(
            120,
            16,
            vec![font("Font", "12", ""), prop("TextAlign", "taCenter")],
        )],
        vec![],
        vec![],
    );
    let (f, _) = load(&s, (120, 16));
    let (_, l) = f.text_layout(node(&f, "S")).unwrap();
    assert_eq!((l.measure, l.pen), (62, 29));
}

/// SearchEdit: Überlauf mit „…“ gekürzt (v0.10 §2.2; v0.8: "...") und am
/// Textrechteck beschnitten; Text auch bei gesperrtem Element (`Accessibility` 0).
#[test]
fn search_overflow_and_disabled() {
    if !fonts_present() {
        return;
    }
    let s = skin(
        vec![search(
            47,
            16,
            vec![
                font("Font", "-11", ""),
                nested(
                    "Bindings",
                    vec![Element::new("link")
                        .attr("Source", "Playlist")
                        .attr("SourcePin", "Count")
                        .attr("TargetPin", "Accessibility")],
                ),
            ],
        )],
        vec![],
        vec![],
    );
    let (f, _) = load(&s, (100, 16));
    let (text, l) = f.text_layout(node(&f, "S")).unwrap();
    // Tahoma −11: längstes p mit M(p + "…") ≤ 47 ist `Quick ` (Leerzeichen bleibt, Rückfrage 89)
    assert_eq!(text, "Quick \u{2026}");
    assert!(l.measure <= 47);
    assert!(l.ink().unwrap().right() <= 47);
}

/// §4: Texte von TabControl und SearchEdit stehen in `--dump-rects`.
#[test]
fn dump_rects_lists_tab_and_hint_texts() {
    if !fonts_present() {
        return;
    }
    let mut opts = vec![
        prop("Skin", "tab"),
        font("Font", "-11", ""),
        prop("AutoSize", "True"),
    ];
    opts.push(font("FontActive", "-11", ""));
    let s = skin(
        vec![
            control(
                "TabControl",
                "T",
                (0, 0, 400, 20),
                vec![nested("TabsOptions", opts), action(ML.0, ML.1)],
            ),
            search(120, 16, vec![font("Font", "-11", "")]).child(Element::new("dummy")),
        ],
        vec![],
        vec![frames("tab", 30, 12, 2)],
    );
    let (f, _) = load(&s, (400, 40));
    let dump = f.dump_rects();
    for t in [
        "Local files",
        "Bookmarks",
        "My Clouds",
        "Podcasts",
        "Quick search",
    ] {
        assert!(dump.contains(&format!("text „{t}“ (")), "{t}: {dump}");
    }
}

// ------------------------------------------------------------------ skin-text v0.11, BUG-006

fn link(source: &str, pin: &str, target: &str) -> Element {
    Element::new("link")
        .attr("Source", source)
        .attr("SourcePin", pin)
        .attr("TargetPin", target)
}

/// `skin-text.md` v0.11 §1.2: `MLTable.Count`/`.Duration`/`.Size` über einen Concatenator.
#[test]
fn mltable_rest_values_via_concatenator() {
    let concat = Element::new("provider")
        .attr("name", "Info")
        .attr("class", "StringOperatorConcatenator")
        .child(
            Element::new("properties")
                .child(prop(
                    "Expression",
                    "%TextValue1 / %TextValue2 / %TextValue3",
                ))
                .child(nested(
                    "Bindings",
                    vec![
                        link("MLTable", "Count", "Value1"),
                        link("MLTable", "Duration", "Value2"),
                        link("MLTable", "Size", "Value3"),
                    ],
                )),
        );
    let d = control(
        "TextDisplay",
        "D",
        (0, 0, 200, 20),
        vec![nested(
            "Bindings",
            vec![link("Info", "Result", "DisplayValue")],
        )],
    );
    let (f, _) = load(&skin(vec![d], vec![concat], vec![]), (200, 20));
    assert_eq!(
        f.text_of(node(&f, "D")).as_deref(),
        Some("0 / 00:00:00:00 / 0 B")
    );
}

/// BUG-006: Button mit `prvPlaylistManager.ActivePlaylistName` → `DisplayValue` zeigt
/// `Default`.
#[test]
fn bug006_button_shows_active_playlist_name() {
    let b = control(
        "Button",
        "PlaylistBox",
        (0, 0, 100, 20),
        vec![nested(
            "Bindings",
            vec![link(
                "prvPlaylistManager",
                "ActivePlaylistName",
                "DisplayValue",
            )],
        )],
    );
    let (f, _) = load(&skin(vec![b], vec![], vec![]), (100, 20));
    assert_eq!(
        f.text_of(node(&f, "PlaylistBox")).as_deref(),
        Some("Default")
    );
}

// ------------------------------------------------- Schritt 3q: list-controls v0.2, text v0.12

/// `skin-list-controls.md` v0.2 §2.1: `Color` zuerst, die Textur darüber. Ganz durchsichtige
/// Textur → Feld in `Color`; deckende Textur → Textur.
#[test]
fn search_color_under_skin() {
    let draw = |c: [u8; 4]| {
        let s = skin(
            vec![search(
                40,
                10,
                vec![
                    prop("Skin", "s"),
                    nested("Color", vec![prop("Value", &0xFF00_FF00u32.to_string())]),
                ],
            )],
            vec![],
            vec![colored("s", 40, 10, &[c, [0, 0, 0, 255]])],
        );
        load(&s, (40, 10)).1
    };
    // durchsichtig (nicht einfarbig, damit kein Farbflächen-Ersatz greift)
    let s = draw([0, 0, 0, 0]);
    assert_eq!(rgb(&s, 5, 5), (0, 255, 0));
    let s = draw(FRAME[0]);
    assert_eq!(rgb(&s, 5, 5), (200, 0, 0));
}

/// `skin-text.md` v0.12 §1.2: `MLTable.ContentInfo` ohne Vorlage → `0 / 00:00:00:00 / 0 B`.
#[test]
fn mltable_content_info() {
    let d = control(
        "TextDisplay",
        "D",
        (0, 0, 200, 20),
        vec![nested(
            "Bindings",
            vec![link("MLTable", "ContentInfo", "DisplayValue")],
        )],
    );
    let (f, _) = load(&skin(vec![d], vec![], vec![]), (200, 20));
    assert_eq!(
        f.text_of(node(&f, "D")).as_deref(),
        Some("0 / 00:00:00:00 / 0 B")
    );
}

/// v0.13 §1.4 (senkrecht, `AutoSize`): Kartenbreite max(Fläche, fw), gezeichnet auf die Fläche
/// beschnitten; Stift nach der vollen Kartenbreite. Element 121 breit, fw 120, `TextOffsets`
/// 5,0,5,1, „Default“ Tahoma fett 12 (Fantasy-Fall).
#[test]
fn vertical_autosize_width_is_max_of_area_and_frame() {
    if !fonts_present() {
        return;
    }
    let run = |offset: &str| {
        let opts = vec![
            prop("Skin", "tab"),
            font("Font", "12", "fsBold"),
            font("FontActive", "12", "fsBold"),
            prop("AutoSize", "True"),
            prop("TextOffsets", "5,0,5,1"),
            prop("TextOffsetsActive", "5,0,5,1"),
        ];
        let c = control(
            "TabControl",
            "T",
            (0, 0, 121, 20),
            vec![
                nested("TabsOptions", opts),
                action(PL.0, PL.1),
                prop("VerticalLayout", "True"),
                prop("TabsOffset", offset),
            ],
        );
        let s = skin(vec![c], vec![], vec![frames("tab", 120, 18, 2)]);
        let (f, _) = load(&s, (121, 20));
        let t = tabs(&f);
        assert_eq!(t.len(), 1, "{offset}");
        t.into_iter().next().unwrap()
    };
    // (TabsOffset, Karte x, Breite, sichtbar bis, Breite des Textrechtecks)
    for (offset, x, w, end, b) in [
        ("0,0,6,0", 0, 120, 115, 110),
        ("0,0,0,0", 0, 121, 121, 111),
        ("0,0,20,0", 0, 120, 101, 110),
        ("10,0,0,0", 10, 120, 121, 110),
    ] {
        let t = run(offset);
        assert_eq!((t.rect.x, t.rect.w), (x, w), "{offset}");
        assert_eq!((t.clip.x, t.clip.right()), (x, end), "{offset}");
        let (text, l) = t.text.as_ref().unwrap();
        assert_eq!(text, "Default", "{offset}: nicht gekürzt");
        // Fantasy-Beleg: M = 39 → Stift 40 bzw. 41 über dem Kartenrand
        assert_eq!(l.measure, 39, "{offset}");
        assert_eq!(l.pen, x + 5 + (b - l.measure).div_euclid(2), "{offset}");
    }
}

/// `skin-migration.md` v0.5 §4.7 (R2d, BUG-058 Deep Dark): eine `MLTable` aus einem ACS4-Skin mit
/// alter `Style` (Farben) und `StyleContent` (Kopfschrift 40 px) nutzt nach der Umwandlung
/// Schrift und Farben der neuen `Style`-Gruppe: Hintergrund aus `ColorContent` →
/// `BackgroundColor` (rot), hohe Kopfzeile, also weniger ganz sichtbare Zeilen. Ohne Umwandlung
/// (Gruppen wie im ACS4) gilt beides nicht.
#[test]
fn ml_table_uses_migrated_style_group() {
    if !fonts_present() {
        return;
    }
    let color = |name: &str, v: &str| nested(name, vec![prop("Value", v)]);
    let mut tbl = control(
        "X",
        "Tbl",
        (0, 0, 200, 200),
        vec![
            nested(
                "Style",
                vec![
                    color("ColorBorder", "4278190080"),
                    color("ColorContent", "4294901760"),
                    color("ColorText", "4294967295"),
                ],
            ),
            nested("StyleContent", vec![font("ColumnHeaderFont", "-40", "")]),
        ],
    );
    // Listen-Elemente stehen als `control link="MLTable"` (ohne Klasse) im Dokument
    tbl.attributes.retain(|(k, _)| k != "class");
    tbl.attributes.push(("link".into(), "MLTable".into()));
    let mut s = skin(vec![tbl], vec![], vec![]);
    s.format = jam_skin_format::ContainerFormat::Acs4;
    let m = jam_skin_format::migrate::migrate_skin(&s).unwrap().skin;
    let (f, sf) = load(&m, (200, 200));
    assert_eq!(
        rgb(&sf, 100, 150),
        (255, 0, 0),
        "BackgroundColor aus der alten Style"
    );
    let rows = f.library_metrics().table_rows;
    // Vergleich: dieselben Gruppen ohne Umwandlung
    s.format = jam_skin_format::ContainerFormat::Acs5;
    let (g, sg) = load(&s, (200, 200));
    assert_ne!(rgb(&sg, 100, 150), (255, 0, 0));
    let plain = g.library_metrics().table_rows;
    assert!(rows < plain, "hohe Kopfzeile: {rows} < {plain}");
}

/// S10 (BUG-065): Bibliothekslisten eines umgewandelten ACS4-Musters zeichnen den Zeilentext
/// in `RowColorText` (Tabelle aus der alten `Style`/`ColorText`, Baum aus
/// `StyleTreeListBackground`), den fokussierten bzw. gewählten Eintrag in
/// `RowColorFocusedText` (als `ID` einer Farbressource bzw. als Wert) – nicht in der (weißen)
/// Farbe der Schrift `Font`. Antwort 545: Die Zeile unter der Maus bekommt den Hintergrund
/// `RowColorHovered` und den Text `RowColorHoveredText` (beide gesetzt, Alpha > 0).
#[test]
fn library_rows_use_row_text_colors() {
    if !fonts_present() {
        return;
    }
    let argb = |c: u32| (0xFF00_0000u32 | c).to_string();
    let color = |name: &str, v: &str| nested(name, vec![prop("Value", v)]);
    let mut tbl = control(
        "X",
        "Tbl",
        (0, 0, 300, 100),
        vec![
            font("Font", "-11", ""),
            nested("Style", vec![color("ColorText", &argb(0x80_8080))]),
            nested(
                "StyleContent",
                vec![
                    nested("RowColorFocusedText", vec![prop("ID", "Fokus")]),
                    color("RowColorHoveredText", &argb(0x00_C000)),
                    color("RowColorHovered", &argb(0x20_3040)),
                ],
            ),
        ],
    );
    tbl.attributes.retain(|(k, _)| k != "class");
    tbl.attributes.push(("link".into(), "MLTable".into()));
    let mut tree = control(
        "X",
        "Baum",
        (0, 100, 300, 100),
        vec![
            font("Font", "-11", ""),
            nested(
                "StyleFilterBox",
                vec![
                    nested(
                        "StyleTreeListBackground",
                        vec![color("ColorText", &argb(0x70_7070))],
                    ),
                    nested(
                        "StyleTreeListContent",
                        vec![color("RowColorFocusedText", &argb(0xD6_D6D6))],
                    ),
                ],
            ),
        ],
    );
    tree.attributes.retain(|(k, _)| k != "class");
    tree.attributes
        .push(("link".into(), "MLGroupingTree".into()));
    let mut s = skin(vec![tbl, tree], vec![], vec![]);
    // Farbressource „Fokus“ im Schema
    let res = Element::new("item")
        .child(prop("ID", "Fokus"))
        .child(prop("ResourceClassName", "TACLResourceColor"))
        .child(nested("Resource", vec![prop("Value", &argb(0xD6_D6D6))]));
    let schema = Element::new("skin")
        .child(Element::new("properties").child(Element::new("resources").child(res)))
        .child(Element::new("providers"))
        .child(Element::new("forms").child(Element::new("form").attr("name", "Main")));
    s.resources[0].data = write_sxml(&schema).unwrap();
    s.format = jam_skin_format::ContainerFormat::Acs4;
    let m = jam_skin_format::migrate::migrate_skin(&s).unwrap().skin;
    let mut f = Form::load(&m, "Main").unwrap();
    let mut st = jam_skin_engine::RestState::default();
    let cells = vec!["MMMM".to_string(); jam_skin_engine::ML_COLUMNS.len()];
    st.set_library(jam_skin_engine::LibraryView {
        rows: std::sync::Arc::new(vec![cells.clone(), cells]),
        selected: vec![false, false],
        focus: Some(0),
        tree: ["MMMM", "MMMM"]
            .map(|l| jam_skin_engine::TreeNode {
                label: l.into(),
                depth: 0,
            })
            .to_vec(),
        tree_selected: Some(0),
        ..Default::default()
    });
    f.set_pin_source(std::sync::Arc::new(st));
    f.layout((300, 200));
    // Farben je getroffener Zeile (Tabelle bzw. Baum)
    let rows: Vec<(i32, String)> = (0..200)
        .filter_map(|y| match f.library_hit(150, y) {
            Some(jam_skin_engine::LibraryHit::Row(r)) => Some((y, format!("t{r}"))),
            Some(jam_skin_engine::LibraryHit::TreeNode(r)) => Some((y, format!("b{r}"))),
            _ => None,
        })
        .collect();
    let colors = |f: &Form| {
        let mut sf = Surface::new(300, 200).unwrap();
        f.render(&mut sf);
        let mut out: std::collections::BTreeMap<String, Vec<(u8, u8, u8)>> = Default::default();
        for (y, key) in &rows {
            for x in 0..300 {
                out.entry(key.clone()).or_default().push(rgb(&sf, x, *y));
            }
        }
        out
    };
    let has = |c: &std::collections::BTreeMap<String, Vec<(u8, u8, u8)>>, k: &str, v: u32| {
        let want = ((v >> 16) as u8, (v >> 8) as u8, v as u8);
        c.get(k).is_some_and(|px| px.contains(&want))
    };
    let c = colors(&f);
    assert!(has(&c, "t0", 0xD6_D6D6), "Tabelle fokussiert (ID)");
    assert!(has(&c, "t1", 0x80_8080), "Tabelle Zeilentext");
    assert!(!has(&c, "t1", 0xD6_D6D6) && !has(&c, "t1", 0xFF_FFFF));
    assert!(has(&c, "b0", 0xD6_D6D6), "Baum gewählt");
    assert!(has(&c, "b1", 0x70_7070), "Baum Zeilentext");
    // Maus über Tabellenzeile 1
    let y1 = rows.iter().find(|(_, k)| k == "t1").unwrap().0;
    f.pointer_move(150, y1 + 2);
    let bg = |c: &std::collections::BTreeMap<String, Vec<(u8, u8, u8)>>| {
        let mut v = c["t1"].clone();
        v.sort_unstable();
        // häufigster Wert = Zeilenhintergrund
        v.chunk_by(|a, b| a == b)
            .max_by_key(|g| g.len())
            .map(|g| g[0])
            .unwrap()
    };
    let c = colors(&f);
    assert!(
        has(&c, "t1", 0x00_C000),
        "unter der Maus: RowColorHoveredText"
    );
    assert_eq!(
        bg(&c),
        (0x20, 0x30, 0x40),
        "unter der Maus: RowColorHovered"
    );
    f.pointer_leave();
    let c = colors(&f);
    assert!(has(&c, "t1", 0x80_8080) && !has(&c, "t1", 0x00_C000));
    assert_ne!(bg(&c), (0x20, 0x30, 0x40));
}

/// Antwort 545 (BUG-107/108): `RowColorHovered` und `RowColorHoveredText` durchsichtig (wie in
/// M5/Messa ein Verweis auf eine Farbe mit `Value` 0): keine Hervorhebung – die Zeile unter der
/// Maus sieht aus wie ohne Maus, Text in `RowColorText`.
#[test]
fn library_hover_with_transparent_colors_draws_nothing() {
    if !fonts_present() {
        return;
    }
    let argb = |c: u32| (0xFF00_0000u32 | c).to_string();
    let color = |name: &str, v: &str| nested(name, vec![prop("Value", v)]);
    let none = |name: &str| nested(name, vec![prop("ID", "Skin.Color.None")]);
    let mut tbl = control(
        "X",
        "Tbl",
        (0, 0, 300, 100),
        vec![
            font("Font", "-11", ""),
            nested(
                "Style",
                vec![
                    color("RowColorText", &argb(0x80_8080)),
                    none("RowColorHovered"),
                    none("RowColorHoveredText"),
                ],
            ),
        ],
    );
    tbl.attributes.retain(|(k, _)| k != "class");
    tbl.attributes.push(("link".into(), "MLTable".into()));
    let mut s = skin(vec![tbl], vec![], vec![]);
    let res = Element::new("item")
        .child(prop("ID", "Skin.Color.None"))
        .child(prop("ResourceClassName", "TACLResourceColor"))
        .child(nested("Resource", vec![prop("Value", "0")]));
    let schema = Element::new("skin")
        .child(Element::new("properties").child(Element::new("resources").child(res)))
        .child(Element::new("providers"))
        .child(Element::new("forms").child(Element::new("form").attr("name", "Main")));
    s.resources[0].data = write_sxml(&schema).unwrap();
    let mut f = Form::load(&s, "Main").unwrap();
    let mut st = jam_skin_engine::RestState::default();
    let cells = vec!["MMMM".to_string(); jam_skin_engine::ML_COLUMNS.len()];
    st.set_library(jam_skin_engine::LibraryView {
        rows: std::sync::Arc::new(vec![cells.clone(), cells]),
        selected: vec![false, false],
        ..Default::default()
    });
    f.set_pin_source(std::sync::Arc::new(st));
    f.layout((300, 100));
    let y1 = (0..100)
        .find(|&y| f.library_hit(150, y) == Some(jam_skin_engine::LibraryHit::Row(1)))
        .expect("Zeile 1");
    let shot = |f: &Form| {
        let mut sf = Surface::new(300, 100).unwrap();
        f.render(&mut sf);
        sf
    };
    let plain = shot(&f);
    let text: Vec<(u8, u8, u8)> = (0..100)
        .filter(|&y| f.library_hit(150, y) == Some(jam_skin_engine::LibraryHit::Row(1)))
        .flat_map(|y| (0..300).map(move |x| (x, y)))
        .map(|(x, y)| rgb(&plain, x, y))
        .collect();
    assert!(text.contains(&(0x80, 0x80, 0x80)), "Zeilentext");
    f.pointer_move(150, y1 + 2);
    let hot = shot(&f);
    assert_eq!(hot.to_rgba(), plain.to_rgba(), "keine Hervorhebung");
    f.pointer_leave();
}
