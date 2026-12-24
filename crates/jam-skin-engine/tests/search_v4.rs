//! Testversion 0.4, Schritt V4: Schnellsuche der Playlist (`docs/spec/skin-list-controls.md`
//! v0.16 §3.8) und Bildlaufleisten nur bei Bedarf (Antwort zu 203–208). Skin, Bilder und
//! Titel synthetisch (eigene Titel nach dem Beispiel „Riv“).

use std::path::Path;
use std::sync::{Arc, Mutex};

use jam_render::Surface;
use jam_skin_engine::{
    search_matches, ActionHandler, Form, ListKey, MouseButton, PlRowKind, PlaybackState, TrackData,
    SEARCH_HINT,
};
use jam_skin_format::image::{
    write_aclimg32, Draw, DrawFlags, ImageFormat, Layout, Orientation, Pixels, SkinImage,
    StretchMode,
};
use jam_skin_format::xml::{write_sxml, Element};
use jam_skin_format::{Resource, ResourceKind, Skin};

const TAHOMA: &str = "/usr/share/wine/fonts/tahoma.ttf";

const fn px(r: u8, g: u8, b: u8) -> [u8; 4] {
    [b, g, r, 255]
}

const W: i32 = 300;
const H: i32 = 250;
const SIZE: (u32, u32) = (340, 300);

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

fn fonts(group: &str) -> Element {
    nested(
        group,
        vec![nested(
            "Normal",
            vec![
                prop("Name", "Tahoma"),
                prop("Height", "-9"),
                prop("Color", "-16777216"),
            ],
        )],
    )
}

fn image(name: &str, fw: u32, fh: u32, colors: &[[u8; 4]]) -> Resource {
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

fn link(source: &str, pin: &str, target: &str) -> Element {
    Element::new("link")
        .attr("Source", source)
        .attr("SourcePin", pin)
        .attr("TargetPin", target)
}

fn control(
    attr: (&str, &str),
    name: &str,
    r: (i32, i32, i32, i32),
    props: Vec<Element>,
) -> Element {
    let mut p = Element::new("properties").child(
        Element::new("property")
            .attr("name", "PlaceInfo")
            .attr("anchors", "1,1,0,0")
            .attr("margins", format!("{},{},0,0", r.0, r.1))
            .attr("Size", format!("{},{}", r.2, r.3)),
    );
    p.children.extend(props);
    Element::new("control")
        .attr(attr.0, attr.1)
        .attr("name", name)
        .child(p)
}

/// Playlist `P` 300×250 mit Leiste `PB` rechts daneben; darunter Suchfeld `S`, Knopf `C`
/// (`S.Cancel` → `Action`), Fläche `F` (`S.Focused` → `Visibility`), Textfeld `Lyr` mit
/// eigener Leiste `LB` (`Lyr.Viewport` → `Action`).
fn skin() -> Skin {
    let res = vec![
        fonts("HeaderFonts"),
        fonts("ItemLine1Fonts"),
        fonts("ItemLine2Fonts"),
        prop("HeaderSwitches", "hsw"),
        prop("ItemSwitches", "isw"),
    ];
    let arrows = |name: &str, source: &str, x: i32| {
        control(
            ("class", "ScrollBar"),
            name,
            (x, 0, 10, H),
            vec![
                prop("SkinThumb", "thumb"),
                prop("SkinButtonUp", "arrow"),
                prop("SkinButtonDown", "arrow"),
                nested("Bindings", vec![link(source, "Viewport", "Action")]),
            ],
        )
    };
    let font = nested(
        "Font",
        vec![
            prop("Name", "Tahoma"),
            prop("Height", "-11"),
            prop("Color", "-16777216"),
        ],
    );
    let controls = vec![
        control(
            ("link", "Playlist"),
            "P",
            (0, 0, W, H),
            vec![nested("Resources", res)],
        ),
        arrows("PB", "P", W + 2),
        control(("class", "SearchEdit"), "S", (0, 260, 200, 18), vec![font]),
        control(
            ("class", "Button"),
            "C",
            (210, 260, 18, 18),
            vec![
                prop("Skin", "cancel"),
                nested("Bindings", vec![link("S", "Cancel", "Action")]),
            ],
        ),
        control(
            ("class", "Panel"),
            "F",
            (240, 260, 10, 10),
            vec![nested("Bindings", vec![link("S", "Focused", "Visibility")])],
        ),
        control(("class", "TextDisplay"), "Lyr", (260, 260, 40, 30), vec![]),
        arrows("LB", "Lyr", W + 20),
    ];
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
    s.resources.extend([
        image("hsw", 16, 25, &[px(1, 1, 1), px(2, 2, 2)]),
        image("isw", 16, 32, &[px(1, 1, 1), px(2, 2, 2)]),
        image("thumb", 10, 8, &[px(0, 0, 220)]),
        image("arrow", 10, 10, &[px(220, 220, 0)]),
        image(
            "cancel",
            18,
            18,
            &[px(0, 200, 0), px(0, 220, 0), px(0, 240, 0), px(200, 0, 0)],
        ),
    ]);
    s
}

/// Fünf eigene Titel, zusammen 518 s = 8:38; „riv“ steckt in „Quiet River“ und „Night Drive“.
fn tracks() -> Vec<TrackData> {
    let t = |n: usize, title: &str, artist: &str, album: &str, secs: u64| TrackData {
        path: format!("/own/audio/{n:02} {title}.wav").into(),
        title: Some(title.into()),
        artist: Some(artist.into()),
        album: Some(album.into()),
        duration_ms: secs * 1000,
        sample_rate: 44100,
        channels: 2,
        file_size: 1000,
        index: n,
        ..TrackData::default()
    };
    vec![
        t(1, "Morning Light", "Alba Sun", "Own Songs", 101),
        t(2, "Quiet River", "Hollow Pines", "Own Songs", 103),
        t(3, "Night Drive", "Neon Coast", "Own Songs", 105),
        t(4, "Open Road", "Hollow Pines", "Own Songs", 104),
        t(5, "Last Call", "Velvet Hours", "Midnight Archive", 105),
    ]
}

#[derive(Debug, Default)]
struct Recorder {
    played: Mutex<Vec<usize>>,
    executed: Mutex<Vec<String>>,
}

impl ActionHandler for Recorder {
    fn execute(&self, name: &str) -> bool {
        self.executed.lock().unwrap().push(name.to_owned());
        false
    }
    fn play_entry(&self, index: usize) -> bool {
        self.played.lock().unwrap().push(index);
        true
    }
}

fn load(text: bool) -> (Form, Arc<Recorder>) {
    let mut f = Form::load(&skin(), "Main").unwrap();
    let st = PlaybackState {
        playlist: tracks().into(),
        playlist_current: Some(0),
        ..PlaybackState::default()
    };
    f.set_pin_source(Arc::new(st.pin_source()));
    f.set_text_enabled(text);
    f.layout(SIZE);
    let rec = Arc::new(Recorder::default());
    f.set_action_handler(rec.clone());
    (f, rec)
}

fn idx(f: &Form, name: &str) -> usize {
    f.nodes()
        .iter()
        .position(|n| n.name.as_deref() == Some(name))
        .unwrap()
}

fn kinds(f: &Form) -> Vec<PlRowKind> {
    f.playlist_rows(idx(f, "P"))
        .0
        .iter()
        .map(|r| r.kind)
        .collect()
}

fn click(f: &mut Form, x: i32, y: i32) {
    let mut s = Surface::new(SIZE.0, SIZE.1).unwrap();
    f.render(&mut s);
    f.pointer_down(x, y, MouseButton::Left);
    f.pointer_up(x, y, MouseButton::Left);
}

fn fonts_present() -> bool {
    let ok = Path::new(TAHOMA).exists();
    if !ok {
        eprintln!("übersprungen: Tahoma fehlt (siehe Containerfile)");
    }
    ok
}

/// §3.8 Beleg „Riv“: nur „Quiet River“ und „Night Drive“, Nummern 2. und 3., Kopf mit den
/// Werten der ganzen Gruppe, erster Treffer ausgewählt und fokussiert; Escape (leeren) zeigt
/// alles, Auswahl und Fokus bleiben.
#[test]
fn riv_example() {
    let (mut f, _) = load(false);
    let p = idx(&f, "P");
    assert_eq!(kinds(&f).len(), 6);
    assert!(f.set_search_text("Riv", 3));
    assert_eq!(
        kinds(&f),
        [PlRowKind::Header(0), PlRowKind::Item(1), PlRowKind::Item(2)]
    );
    let ui = f.playlist_ui(p);
    assert_eq!(ui.selected_items(), [1]);
    assert_eq!(ui.focus, Some(PlRowKind::Item(1)));
    // weiter tippen: „river“ passt nur noch zu „Quiet River“
    f.set_search_text("River", 5);
    assert_eq!(kinds(&f), [PlRowKind::Header(0), PlRowKind::Item(1)]);
    f.set_search_text("Riv", 3);
    // Pfeil ↓ geht zum nächsten Treffer
    f.key_down(ListKey::Down);
    assert_eq!(f.playlist_ui(p).selected_items(), [2]);
    // leeren: alle Einträge, Auswahl bleibt
    assert!(f.set_search_text("", 0));
    assert_eq!(kinds(&f).len(), 6);
    let ui = f.playlist_ui(p);
    assert_eq!(ui.selected_items(), [2]);
    assert_eq!(ui.focus, Some(PlRowKind::Item(2)));
}

/// Gezeichnete Texte zum Beleg „Riv“: Nummern 2./3., Kopf 5 / 8:38; Suchtext statt Hinweis.
#[test]
fn riv_texts() {
    if !fonts_present() {
        return;
    }
    let (mut f, _) = load(true);
    let texts = |f: &Form| f.texts().into_iter().map(|t| t.text).collect::<Vec<_>>();
    assert!(texts(&f).contains(&SEARCH_HINT.to_owned()));
    f.set_search_text("Riv", 3);
    let t = texts(&f);
    for s in ["2.", "3.", "5 / 8:38", "Hollow Pines - Quiet River", "Riv"] {
        assert!(t.contains(&s.to_owned()), "{s} fehlt: {t:?}");
    }
    for s in ["1.", "4.", "5.", SEARCH_HINT] {
        assert!(!t.contains(&s.to_owned()), "{s} unerwartet: {t:?}");
    }
    // Schreibmarke nach „Riv“ mit Fokus
    f.set_search_focus(true);
    let s = idx(&f, "S");
    let (caret, _) = f.search_caret(s).expect("Schreibmarke");
    let riv = f.texts().into_iter().find(|t| t.text == "Riv").unwrap();
    assert_eq!(caret.x, riv.layout.pen + riv.layout.advance);
    assert_eq!(caret.w, 1);
}

/// Durchsucht werden Titel, Interpret, Album und Dateiname, ohne Groß-/Kleinschreibung.
#[test]
fn fields_and_case() {
    let all = tracks();
    let hits = |needle: &str| -> Vec<usize> {
        let n = needle.to_lowercase();
        (0..all.len())
            .filter(|&k| search_matches(&all[k], &n))
            .collect()
    };
    assert_eq!(hits("LIGHT"), [0]);
    assert_eq!(hits("hollow"), [1, 3]);
    assert_eq!(hits("archive"), [4]);
    assert_eq!(hits("03 night"), [2]);
    assert_eq!(hits(".WAV").len(), 5);
    assert_eq!(hits("zzz"), Vec::<usize>::new());
    // ohne Treffer: keine Zeilen, nichts zu blättern
    let (mut f, _) = load(false);
    f.set_search_text("zzz", 3);
    assert!(kinds(&f).is_empty());
    assert_eq!(f.playlist_viewport(idx(&f, "P")), 0);
}

/// Eingabe ↵ spielt den ausgewählten Treffer (Vorschlag §3.8).
#[test]
fn enter_plays_hit() {
    let (mut f, rec) = load(false);
    f.set_search_text("road", 4);
    f.key_down(ListKey::Enter);
    assert_eq!(*rec.played.lock().unwrap(), [3]);
}

/// Klick ins Feld setzt den Fokus (`S.Focused` = 1), Klick anderswohin nimmt ihn; der Knopf
/// an `S.Cancel` ist nur mit Text verfügbar und leert das Feld (Auswahl bleibt).
#[test]
fn focus_and_cancel() {
    let (mut f, rec) = load(false);
    let (fl, c) = (idx(&f, "F"), idx(&f, "C"));
    assert!(!f.nodes()[fl].visible);
    assert!(!f.nodes()[c].available);
    click(&mut f, 50, 268);
    assert!(f.quick_search().focused);
    assert!(f.nodes()[fl].visible);
    f.set_search_text("night", 5);
    assert!(f.nodes()[c].available);
    // Leeren per Knopf: Fokus bleibt, Text leer, Auswahl auf dem Treffer
    click(&mut f, 215, 268);
    assert_eq!(f.quick_search().text, "");
    assert!(f.quick_search().focused);
    assert!(!f.nodes()[c].available);
    assert_eq!(f.playlist_ui(idx(&f, "P")).selected_items(), [2]);
    assert!(
        rec.executed.lock().unwrap().is_empty(),
        "nicht an den Player"
    );
    // Klick in die Playlist nimmt den Fokus
    click(&mut f, 100, 100);
    assert!(!f.quick_search().focused);
    assert!(!f.nodes()[fl].visible);
}

/// Bildlaufleisten (Antwort zu 203–208): an der Playlist nach §7.13 immer (Pfeile im
/// Ruhebild), an einem anderen Bereich ohne Bildlauf nicht sichtbar.
#[test]
fn scrollbar_only_when_needed() {
    let (f, _) = load(false);
    assert!(f.nodes()[idx(&f, "PB")].visible);
    assert!(!f.nodes()[idx(&f, "LB")].visible);
    let mut s = Surface::new(SIZE.0, SIZE.1).unwrap();
    f.render(&mut s);
    assert_eq!(s.pixel(W + 25, 5).unwrap(), [0, 0, 0, 0]);
    assert_eq!(s.pixel(W + 5, 5).unwrap(), px(220, 220, 0));
}
