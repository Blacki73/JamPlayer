//! Testversion 0.5, Schritt W4: Bildlauf in einem `LayoutScrollView` (Regeln übertragen aus
//! `skin-list-controls.md` §3.7 und `skin-layout.md` §7.13, Vorschläge Rückfrage 228). Skin
//! synthetisch: Liedtext `T` in `Area` (`LayoutScrollView`, `laClient`), daneben `Bar`
//! (`laRight`, 10 breit) mit der Leiste `SB` (Pfeile 10 hoch, Schieber mindestens 8),
//! `Area.ScrollBarVert` an `Bar.Visibility` und `SB.Action`. Formular 150×60.

use std::path::Path;
use std::sync::Arc;

use jam_render::Surface;
use jam_skin_engine::{
    Form, ListKey, MouseButton, PlayStatus, PlaybackState, RestState, TrackData,
};
use jam_skin_format::image::{
    write_aclimg32, Draw, DrawFlags, ImageFormat, Layout, Orientation, Pixels, SkinImage,
    StretchMode,
};
use jam_skin_format::xml::{write_sxml, Element};
use jam_skin_format::{Resource, ResourceKind, Skin};

const TAHOMA: &str = "/usr/share/wine/fonts/tahoma.ttf";
const SIZE: (u32, u32) = (150, 60);
const THUMB: [u8; 4] = [220, 0, 0, 255];
const ARROW: [u8; 4] = [0, 220, 220, 255];
/// Bahn zwischen den Pfeilen
const TRACK: (i32, i32) = (10, 50);
/// x in der Leiste
const BX: i32 = 145;

fn fonts_present() -> bool {
    let ok = Path::new(TAHOMA).exists();
    if !ok {
        eprintln!("übersprungen: Tahoma fehlt (siehe Containerfile)");
    }
    ok
}

fn prop(name: &str, value: &str) -> Element {
    Element::new("property")
        .attr("name", name)
        .attr("value", value)
}

fn link(source: &str, pin: &str, target: &str) -> Element {
    Element::new("property").attr("name", "Bindings").child(
        Element::new("link")
            .attr("Source", source)
            .attr("SourcePin", pin)
            .attr("TargetPin", target),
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

fn item(class: &str, name: &str, props: Vec<Element>, children: Vec<Element>) -> Element {
    let mut p = Element::new("properties");
    p.children = props;
    let mut e = Element::new("item")
        .attr("class", class)
        .attr("name", name)
        .child(p);
    e.children.extend(children);
    e
}

fn control(class: &str, name: &str, size: (i32, i32), props: Vec<Element>) -> Element {
    let mut p = Element::new("properties").child(
        Element::new("property")
            .attr("name", "PlaceInfo")
            .attr("anchors", "1,1,0,0")
            .attr("margins", "0,0,0,0")
            .attr("Size", format!("{},{}", size.0, size.1)),
    );
    p.children.extend(props);
    Element::new("control")
        .attr("class", class)
        .attr("name", name)
        .child(p)
}

fn skin() -> Skin {
    let font = Element::new("property")
        .attr("name", "Font")
        .child(prop("Name", "Tahoma"))
        .child(prop("Height", "-11"))
        .child(prop("Color", "-1"));
    let text = control(
        "TextDisplayEx",
        "T",
        (140, 14),
        vec![
            font,
            link("prvPlayingFileInfo", "LiveLyrics", "DisplayValue"),
        ],
    );
    let bar = item(
        "LayoutContainer",
        "Bar",
        vec![
            prop("Alignment", "laRight"),
            prop("SizeMinimal", "10,0"),
            link("Area", "ScrollBarVert", "Visibility"),
        ],
        vec![Element::new("controls").child(control(
            "ScrollBar",
            "SB",
            (10, 60),
            vec![
                prop("SkinThumb", "thumb"),
                prop("SkinButtonUp", "arrow"),
                prop("SkinButtonDown", "arrow"),
                link("Area", "ScrollBarVert", "Action"),
            ],
        ))],
    );
    let area = item(
        "LayoutScrollView",
        "Area",
        vec![prop("Alignment", "laClient")],
        vec![Element::new("controls").child(text)],
    );
    let root = item(
        "LayoutContainer",
        "Root",
        vec![prop("Alignment", "laClient")],
        vec![Element::new("items").child(bar).child(area)],
    );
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
        image("thumb", 10, 8, &[THUMB]),
        image("arrow", 10, 10, &[ARROW]),
    ]);
    s
}

fn lyrics(n: usize, tag: &str) -> String {
    (1..=n)
        .map(|k| format!("{tag} {k}"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn pins(text: &str) -> Arc<RestState> {
    let st = PlaybackState {
        status: PlayStatus::Playing,
        track: Some(TrackData {
            path: "/own/audio/01 Song.wav".into(),
            title: Some("Song".into()),
            ..TrackData::default()
        }),
        lyrics: Some(text.to_owned()),
        ..PlaybackState::default()
    };
    Arc::new(st.pin_source())
}

struct View {
    f: Form,
    area: usize,
    text: usize,
    /// Zeilenhöhe
    lh: i32,
}

fn node(f: &Form, name: &str) -> usize {
    f.nodes()
        .iter()
        .position(|n| n.name.as_deref() == Some(name))
        .unwrap()
}

fn load(lines: usize) -> View {
    let mut f = Form::load(&skin(), "Main").unwrap();
    f.set_pin_source(pins(&lyrics(lines, "Zeile")));
    f.layout(SIZE);
    let (area, text) = (node(&f, "Area"), node(&f, "T"));
    let lh = f.scroll_view_line(area);
    View { f, area, text, lh }
}

impl View {
    fn offset(&self) -> i32 {
        self.f.scroll_view_offset(self.area)
    }
    fn max(&self) -> i32 {
        self.f.scroll_view_max(self.area)
    }
    fn click(&mut self, x: i32, y: i32) {
        self.f.pointer_down(x, y, MouseButton::Left);
        self.f.pointer_up(x, y, MouseButton::Left);
    }
    /// Schieber (oben, Länge) aus dem Bild der Leiste.
    fn thumb(&self) -> Option<(i32, i32)> {
        let mut s = Surface::new(SIZE.0, SIZE.1).unwrap();
        self.f.render(&mut s);
        let ys: Vec<i32> = (0..SIZE.1 as i32)
            .filter(|&y| s.pixel(BX, y) == Some(THUMB))
            .collect();
        Some((*ys.first()?, ys.len() as i32))
    }
}

/// Gezeigte Zeilen des Liedtexts (Texte des Elements `T`).
fn lines_shown(v: &View) -> Vec<String> {
    v.f.texts()
        .into_iter()
        .filter(|t| t.node == v.text)
        .map(|t| t.text)
        .collect()
}

/// Lage und Seitengröße: Inhalt 20 Zeilen, Seite 60; der Schieber ist
/// Bahn · Seite / Inhalt lang und steht oben; der Text ist auf seine Zeilen gestreckt.
#[test]
fn position_and_page_size() {
    if !fonts_present() {
        return;
    }
    let v = load(20);
    assert!(v.lh > 8, "Zeilenhöhe {}", v.lh);
    assert_eq!(v.f.scroll_view_content_height(v.area), 20 * v.lh);
    assert_eq!(v.max(), 20 * v.lh - 60);
    assert_eq!(v.f.nodes()[v.text].rect.h, 20 * v.lh);
    assert_eq!(v.f.nodes()[v.area].rect.w, 140);
    let track = TRACK.1 - TRACK.0;
    let len = (track * 60 / (20 * v.lh)).max(8);
    assert_eq!(v.thumb(), Some((TRACK.0, len)));
    // je Zeile ein Text, nur die Zeilen in der Ansicht
    let shown = lines_shown(&v);
    assert_eq!(shown.first().map(String::as_str), Some("Zeile 1"));
    assert_eq!(shown.len() as i32, (60 + v.lh - 1) / v.lh);
    // passt der Inhalt, gibt es keine Leiste und keinen Bildlauf
    let mut short = load(2);
    assert!(!short.f.nodes()[node(&short.f, "Bar")].visible);
    assert_eq!(short.max(), 0);
    assert_eq!(short.thumb(), None);
    short.f.wheel(50, 20, -1.0);
    assert_eq!(short.offset(), 0);
}

/// Mausrad: drei Zeilen je Raste, über dem Text und über der Leiste; begrenzt auf
/// 0 … Inhalt − Seite. Der Schieber folgt.
#[test]
fn wheel_scrolls_three_lines() {
    if !fonts_present() {
        return;
    }
    let mut v = load(20);
    let (_, len) = v.thumb().unwrap();
    assert!(v.f.wheel(50, 20, -1.0).redraw);
    assert_eq!(v.offset(), 3 * v.lh);
    assert_eq!(v.f.nodes()[v.text].rect.y, -3 * v.lh);
    assert_eq!(lines_shown(&v)[0], "Zeile 4");
    v.f.wheel(BX, 30, -1.0);
    assert_eq!(v.offset(), 6 * v.lh);
    v.f.wheel(50, 20, 1.0);
    assert_eq!(v.offset(), 3 * v.lh);
    v.f.wheel(50, 20, -50.0);
    assert_eq!(v.offset(), v.max());
    let free = TRACK.1 - TRACK.0 - len;
    assert_eq!(v.thumb(), Some((TRACK.0 + free, len)));
    assert!(!v.f.wheel(50, 20, -1.0).redraw, "am Ende");
    v.f.wheel(50, 20, 50.0);
    assert_eq!(v.offset(), 0);
    assert_eq!(v.thumb(), Some((TRACK.0, len)));
}

/// Pfeile: eine Zeile; Klick in die Bahn: eine Seite in Richtung der Maus.
#[test]
fn arrows_and_track() {
    if !fonts_present() {
        return;
    }
    let mut v = load(20);
    v.click(BX, 55);
    assert_eq!(v.offset(), v.lh);
    v.click(BX, 55);
    assert_eq!(v.offset(), 2 * v.lh);
    v.click(BX, 3);
    assert_eq!(v.offset(), v.lh);
    // Bahn unter dem Schieber: eine Seite weiter
    let (top, len) = v.thumb().unwrap();
    assert!(top + len < TRACK.1 - 1);
    v.click(BX, TRACK.1 - 1);
    assert_eq!(v.offset(), v.lh + 60);
    // Bahn über dem Schieber: eine Seite zurück
    let (top, _) = v.thumb().unwrap();
    assert!(top > TRACK.0);
    v.click(BX, TRACK.0);
    assert_eq!(v.offset(), v.lh);
}

/// Ziehen: der Griffpunkt bleibt unter der Maus, Bildlauf anteilig; über die Bahn hinaus
/// begrenzt.
#[test]
fn drag_thumb() {
    if !fonts_present() {
        return;
    }
    let mut v = load(20);
    let (top, len) = v.thumb().unwrap();
    let free = TRACK.1 - TRACK.0 - len;
    let grab = top + len / 2;
    v.f.pointer_down(BX, grab, MouseButton::Left);
    assert_eq!(v.offset(), 0, "Druck auf den Schieber blättert nicht");
    v.f.pointer_move(BX, grab + free / 2);
    let want = (free / 2 * v.max() + free / 2) / free;
    assert_eq!(v.offset(), want);
    v.f.pointer_move(BX, 500);
    assert_eq!(v.offset(), v.max());
    assert_eq!(v.thumb(), Some((TRACK.0 + free, len)));
    v.f.pointer_move(BX, -500);
    assert_eq!(v.offset(), 0);
    v.f.pointer_up(BX, -500, MouseButton::Left);
    v.f.pointer_move(BX, 40);
    assert_eq!(v.offset(), 0, "nach dem Loslassen kein Ziehen mehr");
}

/// Tasten wirken erst, wenn die Ansicht den Fokus hat (Klick hinein): ↑/↓ eine Zeile, Bild
/// ↑/↓ eine Seite, Pos1/Ende.
#[test]
fn keys_with_focus() {
    if !fonts_present() {
        return;
    }
    let mut v = load(20);
    assert!(!v.f.has_scroll_focus());
    v.f.key_down(ListKey::Down);
    assert_eq!(v.offset(), 0, "ohne Fokus");
    v.click(50, 20);
    assert!(v.f.has_scroll_focus());
    v.f.key_down(ListKey::Down);
    assert_eq!(v.offset(), v.lh);
    v.f.key_down(ListKey::PageDown);
    assert_eq!(v.offset(), v.lh + 60);
    v.f.key_down(ListKey::Up);
    assert_eq!(v.offset(), 60);
    v.f.key_down(ListKey::End);
    assert_eq!(v.offset(), v.max());
    v.f.key_down(ListKey::PageUp);
    assert_eq!(v.offset(), v.max() - 60);
    v.f.key_down(ListKey::Home);
    assert_eq!(v.offset(), 0);
    v.f.clear_scroll_focus();
    v.f.key_down(ListKey::End);
    assert_eq!(v.offset(), 0);
}

/// Neuer Text (anderer Titel): die Ansicht beginnt wieder oben; gleicher Text behält die Lage.
#[test]
fn new_text_starts_at_top() {
    if !fonts_present() {
        return;
    }
    let mut v = load(20);
    v.f.wheel(50, 20, -2.0);
    assert_eq!(v.offset(), 6 * v.lh);
    v.f.layout(SIZE);
    assert_eq!(v.offset(), 6 * v.lh);
    v.f.set_pin_source(pins(&lyrics(20, "Vers")));
    v.f.layout(SIZE);
    assert_eq!(v.offset(), 0);
    assert_eq!(v.f.nodes()[v.text].rect.y, 0);
}
