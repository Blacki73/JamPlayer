//! Testversion 0.3, Schritt U2: Bedienung der Playlist (`docs/spec/skin-list-controls.md`
//! v0.15 §3.7, Testfälle 25–28) und Vorschläge (Rückfragen 155 ff.). Skin, Bilder und Titel
//! synthetisch; Maße wie Pandemic (Kopf 25, Eintrag 32, Liste 327×352) über die Bildhöhen.

use std::path::Path;
use std::sync::{Arc, Mutex};

use jam_render::Surface;
use jam_skin_engine::{
    ActionHandler, Form, ListKey, Modifiers, MouseButton, PlRowKind, PlaybackState, TrackData,
};
use jam_skin_format::image::{
    write_aclimg32, Draw, DrawFlags, ImageFormat, Layout, Orientation, Pixels, SkinImage,
    StretchMode,
};
use jam_skin_format::xml::{write_sxml, Element};
use jam_skin_format::{Resource, ResourceKind, Skin};

const TAHOMA: &str = "/usr/share/wine/fonts/tahoma.ttf";

fn fonts_present() -> bool {
    let ok = Path::new(TAHOMA).exists();
    if !ok {
        eprintln!("übersprungen: Tahoma fehlt (siehe Containerfile)");
    }
    ok
}

const fn px(r: u8, g: u8, b: u8) -> [u8; 4] {
    [b, g, r, 255]
}

const DARK: [u8; 4] = px(16, 32, 48);
const SEL: [u8; 4] = px(75, 75, 75);
const PLAY: [u8; 4] = px(55, 55, 55);
const PLAY_SEL: [u8; 4] = px(90, 90, 90);
const HEAD_SEL: [u8; 4] = px(70, 80, 90);
const INACTIVE: [u8; 4] = px(200, 100, 0);
const FOCUS: [u8; 4] = px(165, 165, 165);
const OPEN: [u8; 4] = px(0, 200, 0);
const CLOSED: [u8; 4] = px(200, 0, 0);
const THUMB: [u8; 4] = px(0, 0, 220);
const ARROW: [u8; 4] = px(220, 220, 0);
const W: i32 = 327;
const H: i32 = 352;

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

/// Kleine Schrift (Zeilenhöhe unter den Bildhöhen, damit die Bilder die Maße bestimmen).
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

/// Playlist 327×352 (Pandemic-Maße) mit Bildlaufleiste rechts daneben (10 breit, Pfeile 10
/// hoch, Schieber mindestens 8).
fn skin() -> Skin {
    skin_with(Vec::new())
}

/// Wie [`skin`] mit weiteren Elementen über der Liste.
fn skin_with(extra: Vec<Element>) -> Skin {
    let res = vec![
        fonts("HeaderFonts"),
        fonts("ItemLine1Fonts"),
        fonts("ItemLine2Fonts"),
        prop("HeaderSwitches", "hsw"),
        prop("ItemSwitches", "isw"),
        prop("ItemMarks", "marks"),
        prop("HeaderExpandButtons", "btn"),
        nested(
            "ItemBackgroundColors",
            vec![
                color("Normal", [0; 4]),
                color("Selected", SEL),
                color("SelectedInactive", INACTIVE),
                color("Playing", PLAY),
                color("PlayingSelected", PLAY_SEL),
            ],
        ),
        nested("HeaderBackgroundColors", vec![color("Selected", HEAD_SEL)]),
        color("FocusRectColor", FOCUS),
        color("BackgroundColor", DARK),
    ];
    let list = control(
        ("link", "Playlist"),
        "P",
        (0, 0, W, H),
        vec![nested("Resources", res)],
    );
    let bar = control(
        ("class", "ScrollBar"),
        "S",
        (W + 3, 0, 10, H),
        vec![
            prop("SkinThumb", "thumb"),
            prop("SkinButtonUp", "arrow"),
            prop("SkinButtonDown", "arrow"),
            nested(
                "Bindings",
                vec![Element::new("link")
                    .attr("Source", "P")
                    .attr("SourcePin", "Viewport")
                    .attr("TargetPin", "Action")],
            ),
        ],
    );
    let mut c = Element::new("controls");
    c.children = vec![list, bar];
    c.children.extend(extra);
    let root = Element::new("item")
        .attr("class", "LayoutContainer")
        .attr("name", "Root")
        .child(Element::new("properties").child(prop("Alignment", "laClient")))
        .child(c);
    let mut it = Element::new("items");
    it.children = vec![root];
    let doc = Element::new("layout").child(it);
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
        image("hsw", 16, 12, &[px(1, 1, 1), px(2, 2, 2)]),
        image("isw", 16, 13, &[px(1, 1, 1), px(2, 2, 2)]),
        image("marks", 9, 14, &[px(3, 3, 3)]),
        image("btn", 10, 9, &[CLOSED, OPEN]),
        image("thumb", 10, 8, &[THUMB]),
        image("arrow", 10, 10, &[ARROW]),
        image("tab", 20, 20, &[px(5, 5, 5)]),
    ]);
    s
}

fn track(n: usize) -> TrackData {
    TrackData {
        path: format!("/own/audio/{n:02} Track.wav").into(),
        title: Some(format!("Track {n}")),
        duration_ms: 60_000 + n as u64 * 1000,
        sample_rate: 44100,
        channels: 2,
        file_size: 1000,
        index: n,
        ..TrackData::default()
    }
}

fn state(n: usize) -> PlaybackState {
    PlaybackState {
        playlist: (1..=n).map(track).collect(),
        playlist_current: Some(0),
        ..PlaybackState::default()
    }
}

#[derive(Debug, Default)]
struct Recorder {
    played: Mutex<Vec<usize>>,
    removed: Mutex<Vec<Vec<usize>>>,
    moved: Mutex<Vec<(Vec<usize>, usize)>>,
}

impl ActionHandler for Recorder {
    fn execute(&self, _name: &str) -> bool {
        false
    }
    fn play_entry(&self, index: usize) -> bool {
        self.played.lock().unwrap().push(index);
        true
    }
    fn remove_entries(&self, indices: &[usize]) -> bool {
        self.removed.lock().unwrap().push(indices.to_vec());
        true
    }
    fn move_entries(&self, indices: &[usize], to: usize) -> bool {
        self.moved.lock().unwrap().push((indices.to_vec(), to));
        true
    }
}

const SIZE: (u32, u32) = ((W + 13) as u32, H as u32);

fn load(n: usize) -> (Form, usize, Arc<Recorder>) {
    let mut f = Form::load(&skin(), "Main").unwrap();
    f.set_pin_source(Arc::new(state(n).pin_source()));
    f.set_text_enabled(false);
    f.layout(SIZE);
    let rec = Arc::new(Recorder::default());
    f.set_action_handler(rec.clone());
    let p = f
        .nodes()
        .iter()
        .position(|n| n.name.as_deref() == Some("P"))
        .unwrap();
    (f, p, rec)
}

fn render(f: &Form) -> Surface {
    let mut s = Surface::new(SIZE.0, SIZE.1).unwrap();
    f.render(&mut s);
    s
}

fn at(s: &Surface, x: i32, y: i32) -> [u8; 4] {
    s.pixel(x, y).unwrap()
}

/// Mitte der Zeile von Eintrag `k` (0-basiert) bzw. Kopf.
fn row_y(f: &Form, p: usize, kind: PlRowKind) -> i32 {
    let (rows, _) = f.playlist_rows(p);
    let r = rows
        .iter()
        .find(|r| r.kind == kind)
        .expect("Zeile sichtbar");
    r.y + r.h / 2
}

fn click(f: &mut Form, y: i32, m: Modifiers) {
    f.set_modifiers(m);
    f.pointer_down(100, y, MouseButton::Left);
    f.pointer_up(100, y, MouseButton::Left);
    f.set_modifiers(Modifiers::default());
}

fn click_row(f: &mut Form, p: usize, kind: PlRowKind, m: Modifiers) {
    let y = row_y(f, p, kind);
    click(f, y, m);
}

fn key(f: &mut Form, k: ListKey, m: Modifiers) {
    f.set_modifiers(m);
    f.key_down(k);
    f.set_modifiers(Modifiers::default());
}

const NONE: Modifiers = Modifiers {
    shift: false,
    ctrl: false,
};
const SHIFT: Modifiers = Modifiers {
    shift: true,
    ctrl: false,
};
const CTRL: Modifiers = Modifiers {
    shift: false,
    ctrl: true,
};

fn selected(f: &Form, p: usize) -> Vec<usize> {
    f.playlist_ui(p).selected_items()
}

/// Maße wie Pandemic: Kopf 25, Eintrag 32.
#[test]
fn metrics_like_pandemic() {
    if !fonts_present() {
        return;
    }
    let (f, p, _) = load(5);
    let m = f.playlist_metrics(p);
    assert_eq!((m.header_h, m.item_h), (25, 32));
}

/// Testfall 25: Klick, Umschalt+Klick, Strg+Klick, ↑, Umschalt+↓, Entf.
#[test]
fn case25_click_keys_delete() {
    if !fonts_present() {
        return;
    }
    let (mut f, p, rec) = load(5);
    let item = |k| PlRowKind::Item(k);
    click_row(&mut f, p, item(2), NONE);
    assert_eq!(selected(&f, p), [2]);
    assert_eq!(f.playlist_ui(p).focus, Some(item(2)));
    click_row(&mut f, p, item(4), SHIFT);
    assert_eq!(selected(&f, p), [2, 3, 4]);
    assert_eq!(f.playlist_ui(p).focus, Some(item(4)));
    click_row(&mut f, p, item(3), CTRL);
    assert_eq!(selected(&f, p), [2, 4]);
    assert_eq!(f.playlist_ui(p).focus, Some(item(3)));
    key(&mut f, ListKey::Up, NONE);
    assert_eq!(selected(&f, p), [2]);
    key(&mut f, ListKey::Down, SHIFT);
    assert_eq!(selected(&f, p), [2, 3]);
    assert_eq!(f.playlist_ui(p).focus, Some(item(3)));
    // Entf: an den Player, danach der neue Inhalt mit Fokus/Auswahl auf dem neuen Eintrag 3
    let r = {
        f.set_modifiers(NONE);
        f.key_down(ListKey::Delete)
    };
    assert!(r.acted);
    assert_eq!(*rec.removed.lock().unwrap(), [vec![2, 3]]);
    let mut st = state(5);
    st.playlist.drain(2..4);
    f.set_pin_source(Arc::new(st.pin_source()));
    let ui = f.playlist_ui(p);
    assert_eq!(ui.selected, [false, false, true]);
    assert_eq!(ui.focus, Some(item(2)));
    // Kopf zeigt 3 Einträge
    let (rows, content) = f.playlist_rows(p);
    assert_eq!(rows.len(), 4);
    assert_eq!(content, 25 + 3 * 32);
}

/// Testfall 26: Kopf-Klick, Pos1, Klick ins Leere, Strg+A; Farben des ausgewählten Kopfs.
#[test]
fn case26_header_empty_select_all() {
    if !fonts_present() {
        return;
    }
    let (mut f, p, _) = load(5);
    let head = PlRowKind::Header(0);
    click(&mut f, 12, NONE);
    let ui = f.playlist_ui(p);
    assert_eq!(ui.selected, [true; 5]);
    assert_eq!(ui.selected_headers, [true]);
    assert_eq!(ui.focus, Some(head));
    // ausgewählter Kopf: Fläche x 4, y 4 … 21 in `HeaderBackgroundColors.Selected`
    let s = render(&f);
    // (x ungerade: neben den Punkten des Fokusrahmens)
    assert_eq!(at(&s, 101, 4), HEAD_SEL);
    assert_eq!(at(&s, 101, 21), HEAD_SEL);
    assert_ne!(at(&s, 101, 22), HEAD_SEL);
    assert_ne!(at(&s, 101, 3), HEAD_SEL);
    assert_eq!(at(&s, 4, 10), FOCUS, "Fokusrahmen am Kopf");
    // Klick auf Eintrag 3, dann Pos1: wie Kopf-Klick
    click_row(&mut f, p, PlRowKind::Item(2), NONE);
    key(&mut f, ListKey::Home, NONE);
    assert_eq!(f.playlist_ui(p).selected, [true; 5]);
    assert_eq!(f.playlist_ui(p).focus, Some(head));
    // unter die letzte Zeile: nichts ausgewählt, kein Fokus
    click(&mut f, 300, NONE);
    let ui = f.playlist_ui(p);
    assert!(ui.selected_items().is_empty());
    assert_eq!(ui.selected_headers, [false]);
    assert_eq!(ui.focus, None);
    let s = render(&f);
    for y in 0..H {
        assert_ne!(at(&s, 4, y), FOCUS, "kein Fokusrahmen (y {y})");
    }
    // laufender Titel ohne Auswahl: `Playing`
    assert_eq!(at(&s, 100, row_y(&f, p, PlRowKind::Item(0))), PLAY);
    // Strg+A: alles, auch die Köpfe; Fokus bleibt
    key(&mut f, ListKey::SelectAll, CTRL);
    let ui = f.playlist_ui(p);
    assert_eq!(ui.selected, [true; 5]);
    assert_eq!(ui.selected_headers, [true]);
    assert_eq!(ui.focus, None);
    let s = render(&f);
    assert_eq!(at(&s, 100, row_y(&f, p, PlRowKind::Item(0))), PLAY_SEL);
    assert_eq!(at(&s, 100, row_y(&f, p, PlRowKind::Item(1))), SEL);
}

/// Testfall 27: 15 Einträge; Rad eine Zeile je Raste; Bild ↓ auf den letzten ganz sichtbaren
/// Eintrag ohne Bildlauf, beim zweiten Druck eine Seite weiter.
#[test]
fn case27_wheel_and_page_down() {
    if !fonts_present() {
        return;
    }
    let (mut f, p, _) = load(15);
    f.wheel(100, 100, -1.0);
    assert_eq!(f.playlist_scroll_offset(p), 25);
    f.wheel(100, 100, 1.0);
    assert_eq!(f.playlist_scroll_offset(p), 0);
    f.wheel(100, 100, -3.0);
    assert_eq!(f.playlist_scroll_offset(p), 89);
    key(&mut f, ListKey::PageDown, NONE);
    let ui = f.playlist_ui(p);
    assert_eq!(ui.focus, Some(PlRowKind::Item(12)), "Eintrag 13");
    assert_eq!(ui.selected_items(), [12]);
    assert_eq!(f.playlist_scroll_offset(p), 89);
    // zweiter Druck: bis zum Ende (höchster Versatz 25 + 15 · 32 − 352 = 153)
    key(&mut f, ListKey::PageDown, NONE);
    assert_eq!(f.playlist_scroll_offset(p), 153);
    assert_eq!(f.playlist_ui(p).focus, Some(PlRowKind::Item(14)));
    // Rad weit nach unten: höchster Versatz
    f.wheel(100, 100, -50.0);
    assert_eq!(f.playlist_scroll_offset(p), 153);
    // Pos1 holt den Kopf in Sicht
    key(&mut f, ListKey::Home, NONE);
    assert_eq!(f.playlist_scroll_offset(p), 0);
    // Ende: letzter Eintrag, sichtbar
    key(&mut f, ListKey::End, NONE);
    assert_eq!(f.playlist_ui(p).selected_items(), [14]);
    assert_eq!(f.playlist_scroll_offset(p), 153);
    // ↑ bis über den Rand: Bildlauf, bis die Zeile ganz sichtbar ist
    for _ in 0..12 {
        key(&mut f, ListKey::Up, NONE);
    }
    assert_eq!(f.playlist_ui(p).focus, Some(PlRowKind::Item(2)));
    assert_eq!(f.playlist_scroll_offset(p), 25 + 2 * 32);
}

/// Testfall 28: Eintrag 1 auf die untere Hälfte von Eintrag 4 → 2, 3, 4, 1, 5; obere Hälfte →
/// davor; Mehrfachauswahl zieht alle ausgewählten mit.
#[test]
fn case28_drag_reorder() {
    if !fonts_present() {
        return;
    }
    let (mut f, p, rec) = load(5);
    let (rows, _) = f.playlist_rows(p);
    let r4 = rows
        .iter()
        .find(|r| r.kind == PlRowKind::Item(3))
        .copied()
        .unwrap();
    let y1 = row_y(&f, p, PlRowKind::Item(0));
    f.pointer_down(100, y1, MouseButton::Left);
    f.pointer_move(100, y1 + 40);
    let r = f.pointer_up(100, r4.y + r4.h * 3 / 4, MouseButton::Left);
    assert!(r.acted);
    assert_eq!(*rec.moved.lock().unwrap(), [(vec![0], 4)]);
    // Player übernimmt: 2, 3, 4, 1, 5
    let mut st = state(5);
    let order = jam_skin_engine::moved_order(5, &[0], 4);
    assert_eq!(order, [1, 2, 3, 0, 4]);
    st.playlist = order.iter().map(|&k| track(k + 1)).collect();
    st.playlist_current = Some(3);
    f.set_pin_source(Arc::new(st.pin_source()));
    let ui = f.playlist_ui(p);
    assert_eq!(ui.selected_items(), [3]);
    assert_eq!(ui.focus, Some(PlRowKind::Item(3)));

    // obere Hälfte von Eintrag 2: davor
    let (mut f, p, rec) = load(5);
    let (rows, _) = f.playlist_rows(p);
    let r2 = rows[2];
    let y4 = row_y(&f, p, PlRowKind::Item(3));
    f.pointer_down(100, y4, MouseButton::Left);
    f.pointer_up(100, r2.y + 3, MouseButton::Left);
    assert_eq!(*rec.moved.lock().unwrap(), [(vec![3], 1)]);

    // Mehrfachauswahl {1, 3}: Druck auf 1 (ausgewählt) zieht beide ans Ende
    let (mut f, p, rec) = load(5);
    click_row(&mut f, p, PlRowKind::Item(1), NONE);
    click_row(&mut f, p, PlRowKind::Item(3), CTRL);
    let y = row_y(&f, p, PlRowKind::Item(1));
    f.pointer_down(100, y, MouseButton::Left);
    assert_eq!(selected(&f, p), [1, 3], "Auswahl bleibt beim Druck");
    f.pointer_up(100, 250, MouseButton::Left);
    assert_eq!(*rec.moved.lock().unwrap(), [(vec![1, 3], 5)]);
    // ohne Ziehen: Druck auf einen ausgewählten Eintrag wählt beim Loslassen nur ihn
    let (mut f, p, rec) = load(5);
    click_row(&mut f, p, PlRowKind::Item(1), NONE);
    click_row(&mut f, p, PlRowKind::Item(3), CTRL);
    click_row(&mut f, p, PlRowKind::Item(3), NONE);
    assert_eq!(selected(&f, p), [3]);
    assert!(rec.moved.lock().unwrap().is_empty());
}

/// Zuklappen über den Knopf (Einzelbild 0 = zu, 1 = auf); Auswahl bleibt.
#[test]
fn collapse_and_expand() {
    if !fonts_present() {
        return;
    }
    let (mut f, p, _) = load(5);
    let s = render(&f);
    // Knopf links: Spalte 10 ab x 6, Bild 10×9 bei (6, 7)
    assert_eq!(at(&s, 8, 10), OPEN);
    f.pointer_down(8, 10, MouseButton::Left);
    f.pointer_up(8, 10, MouseButton::Left);
    let (rows, content) = f.playlist_rows(p);
    assert_eq!(rows.len(), 1);
    assert_eq!(content, 25);
    assert_eq!(f.playlist_ui(p).collapsed, [true]);
    // Fokus lag auf Eintrag 1 → geht an den Kopf; Auswahl bleibt
    assert_eq!(f.playlist_ui(p).focus, Some(PlRowKind::Header(0)));
    assert_eq!(selected(&f, p), [0]);
    let s = render(&f);
    assert_eq!(at(&s, 8, 10), CLOSED);
    // ↓ auf dem zugeklappten Kopf: nichts weiter
    key(&mut f, ListKey::Down, NONE);
    assert_eq!(f.playlist_ui(p).focus, Some(PlRowKind::Header(0)));
    // wieder auf
    f.pointer_down(8, 10, MouseButton::Left);
    f.pointer_up(8, 10, MouseButton::Left);
    assert_eq!(f.playlist_rows(p).0.len(), 6);
}

/// Eingabe spielt den fokussierten Eintrag (auf dem Kopf: den ersten der Gruppe);
/// Doppelklick ebenso; Rechtsklick wählt nur.
#[test]
fn enter_double_click_right_click() {
    if !fonts_present() {
        return;
    }
    let (mut f, p, rec) = load(5);
    click_row(&mut f, p, PlRowKind::Item(2), NONE);
    click_row(&mut f, p, PlRowKind::Item(4), SHIFT);
    let r = f.key_down(ListKey::Enter);
    assert!(r.acted);
    assert_eq!(*rec.played.lock().unwrap(), [4]);
    assert_eq!(selected(&f, p), [4], "danach nur dieser");
    key(&mut f, ListKey::Home, NONE);
    f.key_down(ListKey::Enter);
    assert_eq!(*rec.played.lock().unwrap(), [4, 0]);
    let y = row_y(&f, p, PlRowKind::Item(1));
    assert!(f.pointer_double_click(100, y).acted);
    assert_eq!(*rec.played.lock().unwrap(), [4, 0, 1]);
    // Rechtsklick auf einen nicht ausgewählten Eintrag: nur dieser
    let y = row_y(&f, p, PlRowKind::Item(3));
    f.pointer_down(100, y, MouseButton::Right);
    f.pointer_up(100, y, MouseButton::Right);
    assert_eq!(selected(&f, p), [3]);
    assert_eq!(f.playlist_ui(p).focus, Some(PlRowKind::Item(3)));
}

/// Ohne Fensterfokus: `SelectedInactive`, kein Fokusrahmen (Rückfrage 156).
#[test]
fn inactive_colors() {
    if !fonts_present() {
        return;
    }
    let (mut f, p, _) = load(5);
    click_row(&mut f, p, PlRowKind::Item(2), NONE);
    let y = row_y(&f, p, PlRowKind::Item(2));
    let top = y - 16;
    let s = render(&f);
    assert_eq!(at(&s, 100, y), SEL);
    assert_eq!(at(&s, 4, top), FOCUS);
    assert!(f.set_list_active(false));
    let s = render(&f);
    assert_eq!(at(&s, 100, y), INACTIVE);
    assert_ne!(at(&s, 4, top), FOCUS);
    assert!(f.set_list_active(true));
    assert!(!f.set_list_active(true));
    assert_eq!(
        jam_skin_engine::inactive_states(
            vec![
                "PlayingSelectedFocused".into(),
                "Playing".into(),
                "Normal".into()
            ],
            false
        ),
        [
            "PlayingSelectedInactive",
            "PlayingSelected",
            "Playing",
            "Normal"
        ]
    );
}

/// Bildlaufleiste: Schieber zeigt Lage und Anteil; Pfeil eine Zeile; Ziehen/Klick in die Bahn
/// nach `Slider`-Regeln (Schiebermitte unter die Maus; Rückfrage 158).
#[test]
fn scrollbar_input() {
    if !fonts_present() {
        return;
    }
    let (mut f, p, _) = load(15);
    let bx = W + 3 + 5;
    let s = render(&f);
    // Bahn 10 … 342 (332), Inhalt 505, Liste 352: Schieber 332 · 352 / 505 = 231 lang, oben
    let len = 332 * 352 / 505;
    assert_eq!(at(&s, bx, 10), THUMB);
    assert_eq!(at(&s, bx, 10 + len - 1), THUMB);
    assert_ne!(at(&s, bx, 10 + len), THUMB);
    // Pfeil unten: eine Zeile
    f.pointer_down(bx, H - 3, MouseButton::Left);
    f.pointer_up(bx, H - 3, MouseButton::Left);
    assert_eq!(f.playlist_scroll_offset(p), 25);
    // Pfeil oben: zurück
    f.pointer_down(bx, 3, MouseButton::Left);
    f.pointer_up(bx, 3, MouseButton::Left);
    assert_eq!(f.playlist_scroll_offset(p), 0);
    // Klick ganz unten in die Bahn: Schieber ans Ende
    f.pointer_down(bx, H - 11, MouseButton::Left);
    f.pointer_up(bx, H - 11, MouseButton::Left);
    assert_eq!(f.playlist_scroll_offset(p), 153);
    let s = render(&f);
    assert_eq!(at(&s, bx, H - 11), THUMB);
    // Ziehen: Mitte folgt der Maus (Mitte bei 10 + 50 + len/2 → Lage 50 von 101)
    let free = 332 - len;
    f.pointer_down(bx, 200, MouseButton::Left);
    f.pointer_move(bx, 10 + len / 2 + 50);
    let want = (50 * 153 + free / 2) / free;
    assert_eq!(f.playlist_scroll_offset(p), want);
    f.pointer_move(bx, 0);
    assert_eq!(f.playlist_scroll_offset(p), 0);
    f.pointer_up(bx, 0, MouseButton::Left);
    // Rad über der Leiste blättert die Liste
    f.wheel(bx, 100, -1.0);
    assert_eq!(f.playlist_scroll_offset(p), 25);
}

/// F6a (BUG-031): Beim Ziehen zeigt die Playlist eine Einfügelinie an der Zielstelle und die
/// Anzahl der gezogenen Einträge neben der Maus; Loslassen nimmt beides weg.
#[test]
fn drag_feedback_line_and_count() {
    let (mut f, p, rec) = load(5);
    click_row(&mut f, p, PlRowKind::Item(0), NONE);
    click_row(&mut f, p, PlRowKind::Item(1), SHIFT);
    let before = render(&f);
    let (rows, _) = f.playlist_rows(p);
    let r4 = rows
        .iter()
        .find(|r| r.kind == PlRowKind::Item(3))
        .copied()
        .unwrap();
    let y1 = row_y(&f, p, PlRowKind::Item(0));
    f.pointer_down(100, y1, MouseButton::Left);
    // unter der Schwelle: noch keine Rückmeldung
    f.pointer_move(100, y1 + 2);
    assert_eq!(f.playlist_drag(), None);
    // obere Hälfte von Eintrag 4: Linie vor Eintrag 4 (Stelle 3), zwei Einträge
    assert!(f.pointer_move(100, r4.y + 3).redraw);
    assert_eq!(f.playlist_drag(), Some((Some(3), 2)));
    let s = render(&f);
    let line = |s: &Surface| (0..W).map(|x| at(s, x, r4.y)).collect::<Vec<_>>();
    assert_ne!(line(&s), line(&before), "keine Einfügelinie");
    // Anzahl: Fläche neben der Maus
    assert_eq!(at(&s, 100 + 14, r4.y + 3 + 14), [0xFA, 0x96, 0x30, 0xFF]);
    // außerhalb der Liste: keine Linie, Anzahl bleibt
    f.pointer_move(100, H + 40);
    assert_eq!(f.playlist_drag(), Some((None, 2)));
    let r = f.pointer_up(100, r4.y + 3, MouseButton::Left);
    assert!(r.acted);
    assert_eq!(f.playlist_drag(), None);
    assert_eq!(*rec.moved.lock().unwrap(), [(vec![0, 1], 3)]);
}

/// F6a (BUG-031): Ein Gruppenkopf (Album) lässt sich ziehen; verschoben wird die ganze Gruppe.
#[test]
fn drag_group_header_moves_album() {
    let mut st = state(5);
    for (k, t) in st.playlist.iter_mut().enumerate() {
        t.album = Some(if k < 3 { "Erstes" } else { "Zweites" }.into());
        t.path = format!("/own/{}/{k}.wav", if k < 3 { "a" } else { "b" }).into();
    }
    let (mut f, p, rec) = load(5);
    f.set_pin_source(Arc::new(st.pin_source()));
    f.layout(SIZE);
    let (rows, _) = f.playlist_rows(p);
    let heads: Vec<_> = rows
        .iter()
        .filter(|r| matches!(r.kind, PlRowKind::Header(_)))
        .copied()
        .collect();
    assert_eq!(heads.len(), 2, "zwei Gruppen");
    let h2 = heads[1];
    let top = rows
        .iter()
        .find(|r| r.kind == PlRowKind::Item(0))
        .copied()
        .unwrap();
    f.pointer_down(100, h2.y + h2.h / 2, MouseButton::Left);
    assert_eq!(selected(&f, p), [3, 4]);
    f.pointer_move(100, top.y + 3);
    assert_eq!(f.playlist_drag(), Some((Some(0), 2)));
    assert!(f.pointer_up(100, top.y + 3, MouseButton::Left).acted);
    assert_eq!(*rec.moved.lock().unwrap(), [(vec![3, 4], 0)]);
}

/// Merkt sich Ablagen auf Registerkarten (F6a, BUG-032).
#[derive(Debug, Default)]
struct TabDrop {
    drops: Mutex<Vec<(usize, Vec<usize>, bool)>>,
    moved: Mutex<usize>,
}

impl ActionHandler for TabDrop {
    fn execute(&self, _name: &str) -> bool {
        false
    }
    fn move_entries(&self, _indices: &[usize], _to: usize) -> bool {
        *self.moved.lock().unwrap() += 1;
        true
    }
    fn select_tab(&self, _source: &str, _pin: &str, _index: usize) -> bool {
        true
    }
    fn drop_on_tab(
        &self,
        source: &str,
        pin: &str,
        tab: usize,
        entries: &[usize],
        copy: bool,
    ) -> bool {
        assert_eq!((source, pin), ("prvPlaylistManager", "Action"));
        self.drops
            .lock()
            .unwrap()
            .push((tab, entries.to_vec(), copy));
        true
    }
}

/// F6a (BUG-032): Einträge auf eine Registerkarte der Playlists ziehen: verschieben, mit Strg
/// kopieren; die Reihenfolge der Playlist bleibt.
#[test]
fn drag_entries_onto_playlist_tab() {
    if !fonts_present() {
        return;
    }
    let tabs = control(
        ("class", "TabControl"),
        "Tabs",
        (0, H - 20, W, 20),
        vec![
            nested(
                "TabsOptions",
                vec![prop("Skin", "tab"), prop("FillTheWidth", "True")],
            ),
            nested(
                "Bindings",
                vec![Element::new("link")
                    .attr("Source", "prvPlaylistManager")
                    .attr("SourcePin", "Action")
                    .attr("TargetPin", "Action")],
            ),
        ],
    );
    let res = skin_with(vec![tabs]);
    let mut f = Form::load(&res, "Main").unwrap();
    let mut st = state(5);
    st.playlist_tabs = vec!["Eins".into(), "Zwei".into(), "Drei".into()];
    f.set_pin_source(Arc::new(st.pin_source()));
    f.layout(SIZE);
    let h = Arc::new(TabDrop::default());
    f.set_action_handler(h.clone());
    let p = f
        .nodes()
        .iter()
        .position(|n| n.name.as_deref() == Some("P"))
        .unwrap();
    let tabs = f
        .nodes()
        .iter()
        .position(|n| n.name.as_deref() == Some("Tabs"))
        .unwrap();
    let tr = f.nodes()[tabs].rect;
    // Stelle über Karte 2 suchen
    let x2 = (tr.x..tr.right())
        .find(|&x| f.tab_at(tabs, x, tr.y + tr.h / 2).map(|t| t.0) == Some(1))
        .expect("Karte 2");
    for (copy, m) in [(false, NONE), (true, CTRL)] {
        let y = row_y(&f, p, PlRowKind::Item(2));
        f.pointer_down(100, y, MouseButton::Left);
        f.pointer_move(100, y + 40);
        f.set_modifiers(m);
        assert!(f.pointer_up(x2, tr.y + tr.h / 2, MouseButton::Left).acted);
        f.set_modifiers(NONE);
        assert_eq!(f.playlist_drag(), None);
        assert_eq!(h.drops.lock().unwrap().last(), Some(&(1, vec![2], copy)));
    }
    assert_eq!(*h.moved.lock().unwrap(), 0);
}
