//! Testversion 0.3, Schritt U3: Menüs (`docs/spec/ui-menus.md` v0.1, Testfälle 1–4) und
//! Vorschläge (Rückfragen 160 ff.): Maße, Zeichnen aus der Skin-Gruppe `menu`, Lage, Bedienung.
//! Skin, Bilder und Texte synthetisch.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use jam_render::{Rect, Surface};
use jam_skin_engine::menu::{
    self, layout, render, Mark, MenuItem, MenuKey, MenuLook, MenuOutcome, MenuStack, SUBMENU_DELAY,
};
use jam_skin_engine::text::FontDb;
use jam_skin_engine::{Form, MenuRequest, MouseButton, PopupMenu};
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

const BORDER1: [u8; 4] = px(0x38, 0x38, 0x38);
const BORDER2: [u8; 4] = px(0x96, 0x96, 0x96);
const TEX: [[u8; 4]; 2] = [px(240, 240, 240), px(130, 160, 220)];
const GUTTER: [[u8; 4]; 6] = [
    px(10, 0, 0),
    px(11, 0, 0),
    px(20, 0, 0),
    px(21, 0, 0),
    px(40, 0, 0),
    px(41, 0, 0),
];
const SEP: [u8; 4] = px(66, 66, 66);
const GLYPHS: [[u8; 4]; 3] = [px(0, 0, 100), px(0, 0, 150), px(0, 0, 200)];
const FONT: [u8; 4] = px(0, 0, 0);
const FONT_DISABLED: [u8; 4] = px(128, 128, 128);
const FONT_SELECTED: [u8; 4] = px(255, 255, 255);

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

fn font(name: &str, c: [u8; 4]) -> Element {
    nested(
        name,
        vec![
            prop("Name", "Tahoma"),
            prop("Height", "13"),
            prop("Color", &argb(c)),
        ],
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

fn button(name: &str, r: (i32, i32, i32, i32), extra: Vec<Element>) -> Element {
    let mut p = Element::new("properties")
        .child(
            Element::new("property")
                .attr("name", "PlaceInfo")
                .attr("anchors", "1,1,0,0")
                .attr("margins", format!("{},{},0,0", r.0, r.1))
                .attr("Size", format!("{},{}", r.2, r.3)),
        )
        .child(prop("Skin", "btn"));
    p.children.extend(extra);
    Element::new("control")
        .attr("class", "Button")
        .attr("name", name)
        .child(p)
}

/// Skin mit Gruppe `menu` (falls `with_menu`) und zwei Knöpfen: `MenuBtn` (20, 6, 16, 15) mit
/// `PopupMenu = pmMainMenu` ohne Aktion, `ListBtn` (40, 6, 12, 11) mit `pmPlaylistList` und
/// Aktion.
fn skin(with_menu: bool) -> Skin {
    skin_with(with_menu, Vec::new())
}

/// Wie [`skin`], `MenuBtn` und `ListBtn` durch `buttons` ersetzt (falls nicht leer).
fn skin_with(with_menu: bool, buttons: Vec<Element>) -> Skin {
    let mut c = Element::new("controls");
    c.children = vec![
        button(
            "MenuBtn",
            (20, 6, 16, 15),
            vec![prop("PopupMenu", "pmMainMenu")],
        ),
        button(
            "ListBtn",
            (40, 6, 12, 11),
            vec![
                prop("PopupMenu", "pmPlaylistList"),
                nested(
                    "Bindings",
                    vec![Element::new("link")
                        .attr("Source", "acPlayerStop")
                        .attr("SourcePin", "Action")
                        .attr("TargetPin", "Action")],
                ),
            ],
        ),
    ];
    if !buttons.is_empty() {
        c.children = buttons;
    }
    let root = Element::new("item")
        .attr("class", "LayoutContainer")
        .attr("name", "Root")
        .child(
            Element::new("properties")
                .child(prop("Alignment", "laClient"))
                .child(prop("Texture", "bg")),
        )
        .child(c);
    let main = Element::new("layout").child(Element::new("items").child(root));
    let mut menu = Element::new("menu");
    menu.children = vec![
        font("Font", FONT),
        font("FontDisabled", FONT_DISABLED),
        font("FontSelected", FONT_SELECTED),
        nested("ColorBorder1", vec![prop("Value", &argb(BORDER1))]),
        nested("ColorBorder2", vec![prop("Value", &argb(BORDER2))]),
        prop("Texture", "mtex"),
        prop("TextureGutter", "mgut"),
        prop("TextureSeparator", "msep"),
        prop("Glyphs", "mgly"),
    ];
    let mut schema = Element::new("skin");
    if with_menu {
        schema = schema.child(Element::new("properties").child(menu));
    }
    schema = schema
        .child(Element::new("forms").child(Element::new("form").attr("name", "AIMPMainForm")));
    let mut s = Skin::new(None);
    s.resources.extend([
        image("bg", 100, 40, &[px(1, 2, 3)]),
        image("btn", 16, 15, &[px(9, 9, 9)]),
        image("mtex", 75, 20, &TEX),
        image("mgut", 25, 20, &GUTTER),
        image("msep", 100, 5, &[SEP]),
        image("mgly", 16, 16, &GLYPHS),
    ]);
    for (name, d) in [("Schema", schema), ("AIMPMainForm", main)] {
        s.resources.push(Resource {
            kind: ResourceKind::Layout,
            name: name.into(),
            data: write_sxml(&d).unwrap(),
        });
    }
    s
}

fn look() -> MenuLook {
    let f = Form::load(&skin(true), "AIMPMainForm").unwrap();
    assert!(f.has_menu_group());
    f.menu_look()
}

fn pixel(s: &Surface, x: i32, y: i32) -> [u8; 4] {
    s.pixel(x, y).unwrap()
}

/// Spalten mit Pixeln der Farbe `c` in Zeile y0..y1.
fn ink_columns(s: &Surface, y0: i32, y1: i32, c: [u8; 4]) -> Vec<i32> {
    (0..s.width() as i32)
        .filter(|&x| (y0..y1).any(|y| pixel(s, x, y) == c))
        .collect()
}

/// Testfall 1: 3 Einträge, 1 Trennlinie, `Texture` 2 Bilder 75×20, Randspalte 25×20:
/// Höhe 2 + 3·20 + 5 + 2 = 69; Rahmenfarben außen/innen; Text bei x 31.
#[test]
fn case1_size_border_text() {
    if !fonts_present() {
        return;
    }
    let look = look();
    let items = vec![
        MenuItem::new("a", "Hallo"),
        MenuItem::separator(),
        MenuItem::new("b", "Zwei"),
        MenuItem::new("c", "Drei").shortcut("Strg+D"),
    ];
    let l = layout(&items, &look);
    assert_eq!(l.height, 69);
    assert_eq!(l.rows, vec![(2, 20), (22, 5), (27, 20), (47, 20)]);
    let s = render(&items, &look, None).unwrap();
    let (w, h) = (s.width() as i32, s.height() as i32);
    assert_eq!(h, 69);
    for (x, y) in [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1), (w / 2, 0)] {
        assert_eq!(pixel(&s, x, y), BORDER1, "außen bei ({x},{y})");
    }
    for (x, y) in [
        (1, 1),
        (w - 2, 1),
        (1, h - 2),
        (w - 2, h - 2),
        (w / 2, h - 2),
    ] {
        assert_eq!(pixel(&s, x, y), BORDER2, "innen bei ({x},{y})");
    }
    // Randspalte 2…26 (Einzelbild 0), dahinter `Texture` Einzelbild 0, Trennlinie
    assert_eq!(pixel(&s, 2, 5), GUTTER[0]);
    assert_eq!(pixel(&s, 26, 5), GUTTER[0]);
    assert_eq!(pixel(&s, 27, 5), TEX[0]);
    assert_eq!(pixel(&s, w - 3, 5), TEX[0]);
    assert_eq!(pixel(&s, 2, 24), SEP);
    assert_eq!(pixel(&s, w - 3, 24), SEP);
    // Text ab x 31 (Tinte von „H“ beginnt bei 31 + linker Rand der Glyphe)
    let cols = ink_columns(&s, 2, 22, FONT);
    let first = *cols.first().expect("Text gezeichnet");
    assert!((31..=33).contains(&first), "Text beginnt bei {first}");
    // Kürzel rechtsbündig, letztes Pixel bei Breite − 12 (±1)
    let cols = ink_columns(&s, 47, 67, FONT);
    let last = *cols.last().unwrap();
    assert!(
        (w - 13..=w - 11).contains(&last),
        "Kürzel endet bei {last}, Breite {w}"
    );
}

/// Testfall 2: Eintrag unter der Maus → `Texture` Einzelbild 1 (ganze Inhaltsbreite) und
/// `FontSelected`; nicht verfügbarer Eintrag → `FontDisabled`, keine Markierung.
#[test]
fn case2_hover_and_disabled() {
    if !fonts_present() {
        return;
    }
    let look = look();
    let items = vec![
        MenuItem::new("a", "Erster"),
        MenuItem::new("b", "Zweiter").enabled(false),
    ];
    let s = render(&items, &look, Some(0)).unwrap();
    let w = s.width() as i32;
    assert_eq!(pixel(&s, 27, 4), TEX[1]);
    assert_eq!(pixel(&s, w - 3, 4), TEX[1]);
    assert_eq!(
        pixel(&s, 2, 4),
        GUTTER[1],
        "Randspalte unter der Maus: Bild 1"
    );
    assert!(!ink_columns(&s, 2, 22, FONT_SELECTED).is_empty());
    assert!(ink_columns(&s, 2, 22, FONT).is_empty());
    assert!(!ink_columns(&s, 22, 42, FONT_DISABLED).is_empty());
    // nicht verfügbar: auch „unter der Maus“ nicht markiert
    let s = render(&items, &look, Some(1)).unwrap();
    assert_eq!(pixel(&s, 27, 25), TEX[0]);
    assert!(!ink_columns(&s, 22, 42, FONT_DISABLED).is_empty());
}

/// Testfall 3: Haken → Randspalte Bild 2, Radio → 4; Symbol `Glyphs` k bei (+4, +2).
#[test]
fn case3_marks_and_glyph() {
    let look = look();
    let items = vec![
        MenuItem::new("a", "").mark(Mark::Check, true),
        MenuItem::new("b", "").mark(Mark::Radio, true),
        MenuItem::new("c", "").glyph(2),
        MenuItem::new("d", "").glyph(1).enabled(false),
    ];
    let s = render(&items, &look, None).unwrap();
    assert_eq!(pixel(&s, 3, 3), GUTTER[2]);
    assert_eq!(pixel(&s, 3, 23), GUTTER[4]);
    // Symbol 16×16 bei (2 + 4, 42 + 2)
    assert_eq!(pixel(&s, 5, 50), GUTTER[0]);
    assert_eq!(pixel(&s, 6, 44), GLYPHS[2]);
    assert_eq!(pixel(&s, 21, 59), GLYPHS[2]);
    assert_eq!(pixel(&s, 22, 50), GUTTER[0]);
    assert_eq!(pixel(&s, 6, 43), GUTTER[0]);
    // nicht verfügbar: grau
    // Helligkeit von (0, 0, 150) = 17 bei halber Deckkraft über der Randspalte (10, 0, 0)
    assert_eq!(pixel(&s, 10, 70), [8, 8, 13, 255]);
    // mit Haken kein Symbol
    let s = render(
        &[MenuItem::new("a", "").glyph(0).mark(Mark::Check, true)],
        &look,
        None,
    )
    .unwrap();
    assert_eq!(pixel(&s, 10, 8), GUTTER[2]);
}

/// Testfall 4: Lage. Kontextmenü an der Maus, Knopf (20, 6, 16, 15) → (20, 21), Untermenü von
/// Eintrag i bei x = Elternbreite − 2 (relativ), y = Eintrag-y − 2.
#[test]
fn case4_positions() {
    let look = look();
    let screen = Rect::new(0, 0, 1000, 800);
    let st = MenuStack::open(
        look.clone(),
        vec![MenuItem::new("a", "A")],
        (420, 532),
        screen,
    );
    assert_eq!((st.levels()[0].rect.x, st.levels()[0].rect.y), (420, 532));
    assert_eq!(
        menu::below_button((100, 50), Rect::new(20, 6, 16, 15)),
        (120, 71)
    );
    let items = vec![
        MenuItem::new("a", "A"),
        MenuItem::separator(),
        MenuItem::submenu("s", "Sub", vec![MenuItem::new("x", "X")]),
    ];
    let mut st = MenuStack::open(look, items, (100, 100), screen);
    let w = st.levels()[0].rect.w;
    assert_eq!(st.key(MenuKey::Down), MenuOutcome::Redraw);
    assert_eq!(st.key(MenuKey::Down), MenuOutcome::Redraw);
    assert_eq!(st.levels()[0].hover, Some(2));
    assert_eq!(st.key(MenuKey::Right), MenuOutcome::Redraw);
    let sub = st.levels()[1].rect;
    assert_eq!(sub.x, 100 + w - 2);
    assert_eq!(sub.y, 100 + 27 - 2);
    assert_eq!(st.levels()[1].hover, Some(0));
    // V6 (Wayland-Popups): Hauptmenü am Punkt, Untermenü am Eintrag (innen um den Rand
    // verkleinert); rechts daneben ergibt genau die Lage oben
    assert_eq!(st.anchor(0), Some((Rect::new(100, 100, 0, 0), false)));
    let (a, sub_side) = st.anchor(1).unwrap();
    assert!(sub_side);
    assert_eq!((a.right(), a.y), (sub.x, sub.y));
    assert_eq!((a.x, a.w), (100 + 2, w - 4));
    assert_eq!(st.anchor(2), None);
}

/// Formular: Rechtsklick auf einen Knopf ohne Playlist öffnet nichts; Knopf mit `PopupMenu`
/// ohne Aktion öffnet beim Loslassen das Menü unter dem Knopf; mit Aktion führt der Klick die
/// Aktion aus und der Rechtsklick öffnet das Menü (Rückfrage 164).
#[test]
fn form_buttons_request_menus() {
    let mut f = Form::load(&skin(true), "AIMPMainForm").unwrap();
    f.layout((100, 40));
    let r = f.pointer_down(25, 10, MouseButton::Left);
    assert_eq!(r.menu, None);
    let r = f.pointer_up(25, 10, MouseButton::Left);
    assert_eq!(r.menu, Some(MenuRequest::Button(PopupMenu::Main, 20, 21)));
    assert!(!r.acted);
    let r = f.pointer_down(45, 10, MouseButton::Left);
    assert_eq!(r.menu, None);
    let r = f.pointer_up(45, 10, MouseButton::Left);
    assert_eq!(r.menu, None);
    assert!(r.acted, "Aktion des Knopfs");
    let r = f.pointer_down(45, 10, MouseButton::Right);
    assert_eq!(
        r.menu,
        Some(MenuRequest::Button(PopupMenu::PlaylistList, 40, 17))
    );
    f.pointer_up(45, 10, MouseButton::Right);
    assert_eq!(PopupMenu::parse("PMSORTING"), Some(PopupMenu::Sorting));
    assert_eq!(
        PopupMenu::parse("pmQuickOptions"),
        Some(PopupMenu::QuickOptions)
    );
}

/// Merkt sich gemeldete unbekannte Menüs (F6a).
#[derive(Debug, Default)]
struct Probe {
    menus: std::sync::Mutex<Vec<String>>,
    locked: std::sync::Mutex<Vec<String>>,
}

impl jam_skin_engine::ActionHandler for Probe {
    fn execute(&self, _name: &str) -> bool {
        false
    }
    fn set_slider(&self, _source: &str, _pin: &str, _value: f64) -> bool {
        false
    }
    fn unknown_menu(&self, name: &str) {
        self.menus.lock().unwrap().push(name.to_owned());
    }
    fn unavailable_pressed(&self, name: &str) {
        self.locked.lock().unwrap().push(name.to_owned());
    }
    fn no_effect(&self, element: &str) {
        self.locked.lock().unwrap().push(format!("ohne:{element}"));
    }
}

/// F6b (Bedienprobe 414): Ein gesperrter Knopf (Aktion im Ruhezustand nicht verfügbar) meldet
/// den Druck, statt still nichts zu tun.
#[test]
fn locked_button_reports_press() {
    let bind = nested(
        "Bindings",
        vec![Element::new("link")
            .attr("Source", "acPlayerStopAtEnd")
            .attr("SourcePin", "Action")
            .attr("TargetPin", "Action")],
    );
    let s = skin_with(true, vec![button("Dots", (0, 0, 10, 10), vec![bind])]);
    let mut f = Form::load(&s, "AIMPMainForm").unwrap();
    let probe = Arc::new(Probe::default());
    f.set_action_handler(probe.clone());
    f.set_pin_source(Arc::new(
        jam_skin_engine::PlaybackState::default().pin_source(),
    ));
    f.layout((100, 40));
    assert!(
        !f.nodes()[f
            .nodes()
            .iter()
            .position(|n| n.name.as_deref() == Some("Dots"))
            .unwrap()]
        .available
    );
    f.pointer_down(5, 5, MouseButton::Left);
    assert!(!f.pointer_up(5, 5, MouseButton::Left).acted);
    assert_eq!(
        *probe.locked.lock().unwrap(),
        ["acPlayerStopAtEnd".to_owned()]
    );
    // Knopf ganz ohne Bindung, Menü und Skript
    let s = skin_with(true, vec![button("Bare", (0, 0, 10, 10), vec![])]);
    let mut f = Form::load(&s, "AIMPMainForm").unwrap();
    let probe = Arc::new(Probe::default());
    f.set_action_handler(probe.clone());
    f.layout((100, 40));
    f.pointer_down(5, 5, MouseButton::Left);
    assert!(!f.pointer_up(5, 5, MouseButton::Left).acted);
    assert_eq!(*probe.locked.lock().unwrap(), ["ohne:Bare".to_owned()]);
}

/// F6a (BUG-027/033): `pmDelete`, `pmManagePlaylist`, `pmUtilities` öffnen ihr Menü; ein
/// Knopf an `prvBookmarks.ContextMenu` (Katalog) öffnet die Lesezeichen, auch wenn die Bindung
/// `TargetPin = Action` hat; ein unbekanntes `PopupMenu` wird gemeldet.
#[test]
fn more_popup_menus_and_bookmarks() {
    let ctx = nested(
        "Bindings",
        vec![Element::new("link")
            .attr("Source", "prvBookmarks")
            .attr("SourcePin", "ContextMenu")
            .attr("TargetPin", "Action")],
    );
    let s = skin_with(
        true,
        vec![
            button("Del", (0, 0, 10, 10), vec![prop("PopupMenu", "pmDelete")]),
            button(
                "Mgr",
                (10, 0, 10, 10),
                vec![prop("PopupMenu", "pmManagePlaylist")],
            ),
            button(
                "Utl",
                (20, 0, 10, 10),
                vec![prop("PopupMenu", "pmUtilities")],
            ),
            button("Star", (30, 0, 10, 10), vec![ctx]),
            button(
                "Odd",
                (40, 0, 10, 10),
                vec![prop("PopupMenu", "pmNochUnbekannt")],
            ),
        ],
    );
    let mut f = Form::load(&s, "AIMPMainForm").unwrap();
    let probe = Arc::new(Probe::default());
    f.set_action_handler(probe.clone());
    f.layout((100, 40));
    let mut click = |x: i32| {
        f.pointer_down(x, 5, MouseButton::Left);
        f.pointer_up(x, 5, MouseButton::Left).menu
    };
    assert_eq!(
        click(5),
        Some(MenuRequest::Button(PopupMenu::Delete, 0, 10))
    );
    assert_eq!(
        click(15),
        Some(MenuRequest::Button(PopupMenu::ManagePlaylist, 10, 10))
    );
    assert_eq!(
        click(25),
        Some(MenuRequest::Button(PopupMenu::Utilities, 20, 10))
    );
    assert_eq!(
        click(35),
        Some(MenuRequest::Button(PopupMenu::Bookmarks, 30, 10))
    );
    assert_eq!(click(45), None);
    assert_eq!(
        *probe.menus.lock().unwrap(),
        vec!["pmNochUnbekannt".to_owned()]
    );
}

/// Ohne Gruppe `menu`: Vorgabe (Rückfrage 161).
#[test]
fn fallback_without_group() {
    let f = Form::load(&skin(false), "AIMPMainForm").unwrap();
    assert!(!f.has_menu_group());
    let l = f.menu_look();
    assert!(l.texture.is_none() && l.gutter.is_none());
    assert_eq!(l.font.height, 13);
    assert_eq!(l.font.family, "Tahoma");
    let s = render(&[MenuItem::new("a", "A")], &l, Some(0)).unwrap();
    assert_eq!(s.pixel(0, 0).unwrap(), px(0x97, 0x97, 0x97));
    assert_eq!(s.pixel(1, 1).unwrap(), px(0xF0, 0xF0, 0xF0));
    assert_eq!(s.pixel(5, 10).unwrap(), px(0x91, 0xC9, 0xF7));
    assert_eq!(s.height(), 24);
}

/// Breitenregel (Rückfrage 160) mit den gemessenen Textbreiten: die vier Belege aus §2 mit
/// den Texten aus §5 (Tahoma 13, Standardbefehl fett).
#[test]
fn width_matches_references() {
    if !fonts_present() {
        return;
    }
    let look = MenuLook::fallback(Arc::new(FontDb::from_skin(&Skin::new(None))));
    let item = |t: &str| MenuItem::new("x", t);
    let sub = |t: &str| MenuItem::submenu("x", t, vec![item("y")]);
    let ctx = vec![
        item("Play").shortcut("Enter").bold(),
        sub("Add"),
        item("Add to bookmarks"),
        sub("Queue"),
        item("File info").shortcut("F4"),
        item("File location…").shortcut("Alt+O"),
        item("Play last playlist").enabled(false),
        item("Find in Music Library"),
        item("Copy selected files to clipboard"),
        sub("User Rating"),
        item("Insert after playing").enabled(false),
        sub("Send to"),
        sub("Send to other playlist"),
        sub("Removal"),
        item("Remove selected files").shortcut("Del"),
        item("Disable"),
    ];
    let main = vec![
        item("About"),
        item("Help"),
        item("Open files"),
        item("Open folder"),
        item("Scheduler"),
        item("Sound Effects"),
        item("Information Box"),
        item("Music Library").shortcut("Ctrl+M"),
        item("Playlist"),
        sub("Utilities"),
        item("Preferences").shortcut("Ctrl+P"),
        item("Plugins"),
        item("Skins"),
        item("Hotkeys"),
        item("Exit"),
    ];
    let add = vec![
        item("Files").shortcut("Ins"),
        item("Folder").shortcut("Ctrl+Ins"),
        item("Playlist"),
        item("URL").shortcut("Ctrl+U"),
    ];
    let list = vec![item("Default").mark(Mark::Radio, true)];
    for (items, want) in [(ctx, 222), (main, 176), (add, 148), (list, 118)] {
        assert_eq!(menu::menu_width(&items, &look), want, "{:?}", items[0].text);
    }
    // Höhen aus §2: Kontextmenü 16 Einträge + 7 Trennlinien = 359
    let mut items: Vec<MenuItem> = (0..16).map(|_| item("x")).collect();
    items.extend((0..7).map(|_| MenuItem::separator()));
    assert_eq!(layout(&items, &look).height, 359);
}

fn three(look: &MenuLook) -> MenuStack {
    let items = vec![
        MenuItem::new("a", "A"),
        MenuItem::separator(),
        MenuItem::submenu(
            "s",
            "Sub",
            vec![MenuItem::new("x", "X"), MenuItem::new("y", "Y")],
        ),
        MenuItem::new("d", "D").enabled(false),
        MenuItem::new("e", "E"),
    ];
    MenuStack::open(look.clone(), items, (100, 100), Rect::new(0, 0, 1000, 800))
}

/// Bedienung mit der Maus (§4): Verweilen öffnet das Untermenü, Klick führt aus und schließt
/// alle Menüs, nicht verfügbare Einträge reagieren nicht, Verlassen hebt die Markierung auf.
#[test]
fn mouse_operation() {
    let look = look();
    let mut st = three(&look);
    let t0 = Instant::now();
    // über „A“ (Zeile 2…21)
    assert_eq!(st.pointer_move(0, 40, 10, t0), MenuOutcome::Redraw);
    assert_eq!(st.levels()[0].hover, Some(0));
    // über „Sub“ (27…46): nach der Verzögerung offen
    assert_eq!(st.pointer_move(0, 40, 30, t0), MenuOutcome::Redraw);
    assert_eq!(
        st.tick(t0 + Duration::from_millis(100)),
        MenuOutcome::Nothing
    );
    assert_eq!(st.levels().len(), 1);
    assert_eq!(st.tick(t0 + SUBMENU_DELAY), MenuOutcome::Redraw);
    assert_eq!(st.levels().len(), 2);
    // ins Untermenü: Elterneintrag bleibt markiert
    assert_eq!(st.pointer_leave(0), MenuOutcome::Nothing);
    assert_eq!(st.levels()[0].hover, Some(2));
    st.pointer_move(1, 40, 30, t0);
    assert_eq!(st.levels()[1].hover, Some(1));
    // nicht verfügbarer Eintrag: keine Markierung, kein Ausführen
    st.pointer_move(0, 40, 55, t0);
    assert_eq!(st.levels()[0].hover, Some(2));
    assert_eq!(st.release(0, 40, 55), MenuOutcome::Nothing);
    // Klick auf „Y“ im Untermenü
    assert_eq!(st.release(1, 40, 30), MenuOutcome::Chosen("y".into()));
    assert!(st.is_closed());
    // Klick auf einen Untermenü-Eintrag öffnet sofort
    let mut st = three(&look);
    assert_eq!(st.press(0, 40, 30), MenuOutcome::Redraw);
    assert_eq!(st.levels().len(), 2);
    assert_eq!(st.release(0, 40, 30), MenuOutcome::Nothing);
    // anderer Eintrag: Untermenü schließt nach der Verzögerung
    st.pointer_move(0, 40, 70, t0);
    assert_eq!(st.levels().len(), 2);
    assert_eq!(st.tick(t0 + SUBMENU_DELAY), MenuOutcome::Redraw);
    assert_eq!(st.levels().len(), 1);
    // Verlassen: keine Markierung
    assert_eq!(st.pointer_leave(0), MenuOutcome::Redraw);
    assert_eq!(st.levels()[0].hover, None);
}

/// Bedienung mit der Tastatur (§4, Rückfrage 163) und Escape: zweimal Escape bei offenem
/// Untermenü schließt beide.
#[test]
fn keyboard_and_escape() {
    let look = look();
    let mut st = three(&look);
    st.key(MenuKey::Down);
    assert_eq!(st.levels()[0].hover, Some(0));
    st.key(MenuKey::Down);
    assert_eq!(st.levels()[0].hover, Some(2), "Trennlinie übersprungen");
    st.key(MenuKey::Down);
    assert_eq!(
        st.levels()[0].hover,
        Some(4),
        "nicht verfügbar übersprungen"
    );
    st.key(MenuKey::Down);
    assert_eq!(st.levels()[0].hover, Some(0), "von vorn");
    st.key(MenuKey::Up);
    assert_eq!(st.levels()[0].hover, Some(4));
    st.key(MenuKey::Up);
    assert_eq!(
        st.key(MenuKey::Enter),
        MenuOutcome::Redraw,
        "öffnet Untermenü"
    );
    assert_eq!(st.levels().len(), 2);
    assert_eq!(st.key(MenuKey::Left), MenuOutcome::Redraw);
    assert_eq!(st.levels().len(), 1);
    st.key(MenuKey::Right);
    st.key(MenuKey::Down);
    assert_eq!(st.key(MenuKey::Enter), MenuOutcome::Chosen("y".into()));
    let mut st = three(&look);
    st.key(MenuKey::Down);
    st.key(MenuKey::Down);
    st.key(MenuKey::Right);
    assert_eq!(st.key(MenuKey::Escape), MenuOutcome::Redraw);
    assert_eq!(st.levels().len(), 1);
    assert_eq!(st.key(MenuKey::Escape), MenuOutcome::Closed);
    assert!(st.is_closed());
}

/// Am Bildschirmrand verschoben (Rückfrage 163): Menü nach links/oben, Untermenü links vom
/// Elternmenü.
#[test]
fn screen_edges() {
    let look = look();
    let screen = Rect::new(0, 0, 300, 200);
    let items = vec![
        MenuItem::new("a", "A"),
        MenuItem::submenu("s", "S", vec![MenuItem::new("x", "X")]),
    ];
    let mut st = MenuStack::open(look, items, (250, 190), screen);
    let r = st.levels()[0].rect;
    assert_eq!((r.right(), r.bottom()), (300, 200));
    st.key(MenuKey::Down);
    st.key(MenuKey::Down);
    st.key(MenuKey::Right);
    let s = st.levels()[1].rect;
    assert_eq!(s.right(), r.x + 2, "links vom Elternmenü");
}

/// F6b (BUG-039): Ein Knopf, dessen Beschriftung an `prvMusicLibraryManager.GroupingPresets`
/// gebunden ist (ohne Aktion und `PopupMenu`), öffnet die Gruppierungsvorlagen.
#[test]
fn grouping_button_opens_presets() {
    let bind = nested(
        "Bindings",
        vec![Element::new("link")
            .attr("Source", "prvMusicLibraryManager")
            .attr("SourcePin", "GroupingPresets")
            .attr("TargetPin", "DisplayValue")],
    );
    let s = skin_with(true, vec![button("Grp", (0, 0, 10, 10), vec![bind])]);
    let mut f = Form::load(&s, "AIMPMainForm").unwrap();
    let probe = Arc::new(Probe::default());
    f.set_action_handler(probe.clone());
    f.layout((100, 40));
    f.pointer_down(5, 5, MouseButton::Left);
    let r = f.pointer_up(5, 5, MouseButton::Left);
    assert!(matches!(
        r.menu,
        Some(MenuRequest::Button(PopupMenu::GroupingPresets, _, _))
    ));
    assert!(probe.locked.lock().unwrap().is_empty());
}

/// `pmMisc` (F6c, `ui-menus.md` §5): Menü am oberen Rand des Knopfs (öffnet nach oben).
#[test]
fn misc_button_opens_above() {
    let s = skin_with(
        true,
        vec![button(
            "Misc",
            (20, 30, 16, 15),
            vec![prop("PopupMenu", "pmMisc")],
        )],
    );
    let mut f = Form::load(&s, "AIMPMainForm").unwrap();
    f.layout((100, 60));
    f.pointer_down(25, 35, MouseButton::Left);
    let r = f.pointer_up(25, 35, MouseButton::Left);
    assert_eq!(r.menu, Some(MenuRequest::Button(PopupMenu::Misc, 20, 30)));
}

/// F6c: Kurzinfo – `Hint` aus dem Skin, sonst die Aktion des Knopfs; ohne beides keine.
#[test]
fn tooltip_hint_and_action() {
    let bind = |src: &str| {
        nested(
            "Bindings",
            vec![Element::new("link")
                .attr("Source", src)
                .attr("SourcePin", "Action")
                .attr("TargetPin", "Action")],
        )
    };
    let s = skin_with(
        true,
        vec![
            button(
                "Play",
                (0, 0, 10, 10),
                vec![bind("acPlayerPlay"), prop("Hint", "Abspielen!")],
            ),
            button("Stop", (20, 0, 10, 10), vec![bind("acPlayerStop")]),
            button("Leer", (40, 0, 10, 10), vec![]),
        ],
    );
    let mut f = Form::load(&s, "AIMPMainForm").unwrap();
    f.layout((100, 40));
    let t = f.tooltip_at(5, 5).unwrap();
    assert_eq!(t.hint.as_deref(), Some("Abspielen!"));
    assert_eq!(t.action.as_deref(), Some("acPlayerPlay"));
    let t2 = f.tooltip_at(25, 5).unwrap();
    assert_eq!(
        (t2.hint, t2.action.as_deref()),
        (None, Some("acPlayerStop"))
    );
    assert!(t2.target != t.target);
    assert!(f.tooltip_at(45, 5).is_none());
    assert!(f.tooltip_at(80, 30).is_none());
}

/// Antwort 550 (BUG-114): `ColorItem` liegt über `Texture` als Grund der Einträge,
/// `ColorItemSelected` darüber für den Eintrag unter der Maus; `CornerRadius` macht die Ecken
/// durchsichtig, an der Kante geglättet (Teildeckung).
#[test]
fn item_colors_over_texture_and_smooth_corners() {
    let mut look = look();
    assert!(look.texture.is_some());
    look.item_color = Some(0xFF10_2030);
    look.item_color_selected = Some(0xFF40_5060);
    look.corner_radius = 6;
    let items = vec![MenuItem::new("a", "A"), MenuItem::new("b", "B")];
    let s = render(&items, &look, Some(1)).unwrap();
    let w = s.width() as i32;
    assert_eq!(
        pixel(&s, w - 4, 12),
        px(0x10, 0x20, 0x30),
        "ColorItem über Texture"
    );
    assert_eq!(
        pixel(&s, w - 4, 32),
        px(0x40, 0x50, 0x60),
        "ColorItemSelected"
    );
    assert_eq!(pixel(&s, 0, 0)[3], 0, "Ecke durchsichtig");
    let partial = (0..6)
        .flat_map(|y| (0..6).map(move |x| (x, y)))
        .any(|(x, y)| (1..255).contains(&pixel(&s, x, y)[3]));
    assert!(partial, "Kante geglättet");
}
