//! Vorlage „Neuer Skin“ (Z6, Strg+N): vollständig im Code gebaut, Bilder selbst erzeugt
//! (Farbflächen und einfache Symbole), nichts aus fremden Skins.
//!
//! Formulare (`skin-forms.md` §1): `AIMPMainForm` (Hauptfenster) und `PlaylistFrame`
//! (eingebettet im Dock-Bereich), dazu das Schema mit der Formularliste.
//!
//! `AIMPMainForm` ([`WIDTH`] breit):
//! - `Titelleiste` (`laTop`, [`TITLE_H`] hoch): Text „JamPlayer“, Knöpfe `Minimieren`
//!   (`acMainMinimize`) und `Schliessen` (`acMainExit`) rechts verankert; freie Fläche zieht
//!   das Fenster.
//! - `Bedienfeld` (`laTop`, [`PANEL_H`] hoch): Knöpfe `Zurueck`, `Abspielen`, `Stopp`,
//!   `Weiter` ([`BUTTONS`], an `acPlayerPrevTrack`, `acPlayerPlayPause`, `acPlayerStop`,
//!   `acPlayerNextTrack`), Zeitanzeige `Zeit` (`prvPlayerState.TrackPosition`, `%time`),
//!   Titel `Titelinfo` (`prvPlayingFileInfo.FileInfo`) und Lautstärke `Lautstaerke`
//!   (`Slider` an `prvVolume.Action`).
//! - `Playlistbereich` (`LayoutDockSite`, `laClient`, Mindestgröße [`WIDTH`] × [`LIST_H`]) mit
//!   `PlaylistFrame`: Playlist `Liste` und Bildlaufleiste `Leiste` (an `Liste.Viewport`).

use jam_skin_format::image::{
    write_aclimg32, Draw, DrawFlags, ImageFormat, Layout, Orientation, Pixels, SkinImage,
    StretchMode,
};
use jam_skin_format::xml::{write_sxml, Element};
use jam_skin_format::{Resource, ResourceKind, Skin};

/// Breite des Hauptfensters.
pub const WIDTH: i32 = 320;
/// Höhe der Titelleiste.
pub const TITLE_H: i32 = 20;
/// Höhe des Bedienfelds.
pub const PANEL_H: i32 = 48;
/// Mindesthöhe der Playlist.
pub const LIST_H: i32 = 160;
/// Knöpfe des Bedienfelds: (Name, Aktion, x); alle bei y 4, 24 × 24.
pub const BUTTONS: [(&str, &str, i32); 4] = [
    ("Zurueck", "acPlayerPrevTrack", 8),
    ("Abspielen", "acPlayerPlayPause", 36),
    ("Stopp", "acPlayerStop", 64),
    ("Weiter", "acPlayerNextTrack", 92),
];
/// Größe der Knöpfe des Bedienfelds.
pub const BUTTON: i32 = 24;
/// Farbe der Titelleiste (BGRA, deckend).
pub const TITLE_COLOR: [u8; 4] = px(40, 52, 80);
/// Farbe des Bedienfelds.
pub const PANEL_COLOR: [u8; 4] = px(56, 60, 68);
/// Hintergrund der Playlist.
pub const LIST_COLOR: [u8; 4] = px(24, 28, 34);

const fn px(r: u8, g: u8, b: u8) -> [u8; 4] {
    [b, g, r, 255]
}

/// Bild mit `n` Einzelbildern nebeneinander; `f(einzelbild, x, y)` liefert BGRA (deckend).
fn image(name: &str, w: u32, h: u32, n: u32, f: impl Fn(u32, u32, u32) -> [u8; 4]) -> Resource {
    let mut data = Vec::new();
    for y in 0..h {
        for x in 0..w * n {
            data.extend_from_slice(&f(x / w, x % w, y));
        }
    }
    let img = SkinImage {
        source: ImageFormat::Aclimg32,
        version: 1,
        pixels: Some(Pixels {
            format: Pixels::detect_format(&data),
            width: w * n,
            height: h,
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
        data: write_aclimg32(&img).expect("Bild schreiben"),
    }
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

/// `PlaceInfo` mit Rändern so, dass `l + B + r` = Elternbreite (`skin-layout.md` §3).
fn place(anchors: &str, (x, y, w, h): (i32, i32, i32, i32), parent: (i32, i32)) -> Element {
    Element::new("property")
        .attr("name", "PlaceInfo")
        .attr("anchors", anchors)
        .attr(
            "margins",
            format!("{x},{y},{},{}", parent.0 - x - w, parent.1 - y - h),
        )
        .attr("Size", format!("{w},{h}"))
}

fn bindings(source: &str, pin: &str, target: &str, template: Option<&str>) -> Element {
    let mut l = Element::new("link")
        .attr("Source", source)
        .attr("SourcePin", pin)
        .attr("TargetPin", target);
    if let Some(t) = template {
        l = l.attr("TextFormat", t);
    }
    nested("Bindings", vec![l])
}

fn font(color: &str) -> Element {
    nested(
        "Font",
        vec![
            prop("Name", "Tahoma"),
            prop("Height", "-11"),
            prop("Color", color),
        ],
    )
}

fn control(class: &str, name: &str, props: Vec<Element>) -> Element {
    let mut p = Element::new("properties");
    p.children = props;
    Element::new("control")
        .attr("class", class)
        .attr("name", name)
        .child(p)
}

fn container(class: &str, name: &str, props: Vec<Element>, controls: Vec<Element>) -> Element {
    let mut p = Element::new("properties");
    p.children = props;
    let mut e = Element::new("item")
        .attr("class", class)
        .attr("name", name)
        .child(p);
    if !controls.is_empty() {
        let mut c = Element::new("controls");
        c.children = controls;
        e = e.child(c);
    }
    e
}

fn layout(items: Vec<Element>) -> Element {
    let mut i = Element::new("items");
    i.children = items;
    Element::new("layout").child(i)
}

fn button(
    name: &str,
    action: &str,
    skin: &str,
    at: (i32, i32, i32, i32),
    anchors: &str,
    parent: (i32, i32),
) -> Element {
    control(
        "Button",
        name,
        vec![
            place(anchors, at, parent),
            prop("Skin", skin),
            prop("FramesPerState", "4"),
            bindings(action, "Action", "Action", None),
        ],
    )
}

/// Symbol eines Knopfs (Pixel im Symbol?) in einem Feld `s` × `s`.
fn glyph(kind: &str, x: i32, y: i32, s: i32) -> bool {
    let (cx, cy) = (s / 2, s / 2);
    let tri_right = |x0: i32| {
        let dx = x - x0;
        (0..=8).contains(&dx) && (y - cy).abs() * 2 <= 8 - dx
    };
    let tri_left = |x0: i32| {
        let dx = x0 - x;
        (0..=8).contains(&dx) && (y - cy).abs() * 2 <= 8 - dx
    };
    match kind {
        "play" => tri_right(cx - 4),
        "stop" => (x - cx).abs() <= 4 && (y - cy).abs() <= 4,
        "next" => tri_right(cx - 6) || ((cx + 3..=cx + 4).contains(&x) && (y - cy).abs() <= 4),
        "prev" => tri_left(cx + 6) || ((cx - 4..=cx - 3).contains(&x) && (y - cy).abs() <= 4),
        "close" => {
            (x - y).abs() <= 1 && (3..s - 3).contains(&x)
                || (x + y - (s - 1)).abs() <= 1 && (3..s - 3).contains(&x)
        }
        "min" => (3..s - 3).contains(&x) && (s - 6..s - 4).contains(&y),
        _ => false,
    }
}

/// Knopfbild mit 4 Einzelbildern (normal, Maus darüber, gedrückt, gesperrt).
fn button_image(name: &str, kind: &'static str, s: u32) -> Resource {
    image(name, s, s, 4, move |k, x, y| {
        let (x, y, si) = (x as i32, y as i32, s as i32);
        let border = x == 0 || y == 0 || x == si - 1 || y == si - 1;
        let bg = [
            px(78, 84, 96),
            px(98, 108, 124),
            px(48, 52, 60),
            px(70, 70, 70),
        ][k as usize];
        let fg = if k == 3 {
            px(120, 120, 120)
        } else {
            px(235, 238, 242)
        };
        if glyph(kind, x, y, si) {
            fg
        } else if border {
            px(30, 32, 36)
        } else {
            bg
        }
    })
}

/// Der neue Skin.
pub fn skin() -> Skin {
    let main_w = WIDTH;
    // Titelleiste
    let tparent = (main_w, TITLE_H);
    let title = container(
        "LayoutContainer",
        "Titelleiste",
        vec![prop("Alignment", "laTop"), prop("Texture", "Titelbild")],
        vec![
            control(
                "TextDisplay",
                "Titeltext",
                vec![
                    place("1,1,1,0", (6, 2, 200, 16), tparent),
                    prop("Template", "JamPlayer"),
                    font("-1"),
                ],
            ),
            button(
                "Minimieren",
                "acMainMinimize",
                "KnopfMin",
                (main_w - 38, 2, 16, 16),
                "0,1,1,0",
                tparent,
            ),
            button(
                "Schliessen",
                "acMainExit",
                "KnopfZu",
                (main_w - 20, 2, 16, 16),
                "0,1,1,0",
                tparent,
            ),
        ],
    );
    // Bedienfeld
    let pparent = (main_w, PANEL_H);
    let mut controls: Vec<Element> = BUTTONS
        .iter()
        .map(|(n, a, x)| {
            let skin = format!("Knopf{n}");
            button(n, a, &skin, (*x, 4, BUTTON, BUTTON), "1,1,0,0", pparent)
        })
        .collect();
    controls.push(control(
        "TextDisplay",
        "Zeit",
        vec![
            place("1,1,0,0", (126, 8, 60, 16), pparent),
            prop("Template", "%time(HMS;:;Z)"),
            font("-1"),
            bindings("prvPlayerState", "TrackPosition", "DisplayValue", None),
        ],
    ));
    controls.push(control(
        "Slider",
        "Lautstaerke",
        vec![
            place("0,1,1,0", (main_w - 108, 11, 100, 10), pparent),
            prop("Skin", "Lautbahn"),
            prop("SkinThumb", "Lautknopf"),
            bindings("prvVolume", "Action", "Action", None),
        ],
    ));
    controls.push(control(
        "TextDisplay",
        "Titelinfo",
        vec![
            place("1,1,1,0", (8, 30, main_w - 16, 16), pparent),
            prop("Template", "%IF(%R,%R - ,)%T"),
            font("-2830136"),
            bindings("prvPlayingFileInfo", "FileInfo", "DisplayValue", None),
        ],
    ));
    let panel = container(
        "LayoutContainer",
        "Bedienfeld",
        vec![prop("Alignment", "laTop"), prop("Texture", "Bedienbild")],
        controls,
    );
    let site = container(
        "LayoutDockSite",
        "Playlistbereich",
        vec![
            prop("Alignment", "laClient"),
            prop("SizeMinimal", &format!("{main_w},{LIST_H}")),
            Element::new("property")
                .attr("name", "AllowedForms")
                .attr("value", "PlaylistFrame")
                .attr("default", "PlaylistFrame")
                .child(Element::new("form").attr("name", "PlaylistFrame")),
        ],
        vec![],
    );
    let main = layout(vec![title, panel, site]);
    // Playlist
    let lparent = (main_w, LIST_H);
    let pl_font = |state: &str| {
        nested(
            state,
            vec![
                prop("Name", "Tahoma"),
                prop("Height", "-11"),
                prop("Color", "-1"),
            ],
        )
    };
    let color =
        |name: &str, argb: u32| nested(name, vec![prop("Value", &(argb as i32).to_string())]);
    let res = nested(
        "Resources",
        vec![
            nested("HeaderFonts", vec![pl_font("Normal")]),
            nested("ItemLine1Fonts", vec![pl_font("Normal")]),
            nested("ItemLine2Fonts", vec![pl_font("Normal")]),
            nested(
                "ItemBackgroundColors",
                vec![
                    color("Normal", 0),
                    color("Selected", 0xFF40_4858),
                    color("Playing", 0xFF30_3C50),
                    color("PlayingSelected", 0xFF4C_5870),
                ],
            ),
            color("BackgroundColor", 0xFF18_1C22),
        ],
    );
    let list = Element::new("control")
        .attr("link", "Playlist")
        .attr("name", "Liste")
        .child(
            Element::new("properties")
                .child(place("1,1,1,1", (2, 2, main_w - 16, LIST_H - 4), lparent))
                .child(res),
        );
    let bar = control(
        "ScrollBar",
        "Leiste",
        vec![
            place("0,1,1,1", (main_w - 12, 2, 10, LIST_H - 4), lparent),
            prop("SkinThumb", "Leistenknopf"),
            bindings("Liste", "Viewport", "Action", None),
        ],
    );
    let mut plc = container(
        "LayoutContainer",
        "PlaylistFlaeche",
        vec![prop("Alignment", "laClient"), prop("Texture", "Listenbild")],
        vec![],
    );
    plc.children
        .push(Element::new("controls").child(list).child(bar));
    let playlist = layout(vec![plc]);
    let schema = Element::new("skin").child(
        Element::new("forms")
            .child(Element::new("form").attr("name", "AIMPMainForm"))
            .child(Element::new("form").attr("name", "PlaylistFrame")),
    );
    let mut s = Skin::new(None);
    s.resources.extend([
        image("Titelbild", WIDTH as u32, TITLE_H as u32, 1, |_, _, y| {
            if y + 1 == TITLE_H as u32 {
                px(20, 26, 40)
            } else {
                TITLE_COLOR
            }
        }),
        image("Bedienbild", WIDTH as u32, PANEL_H as u32, 1, |_, _, y| {
            if y == 0 {
                px(80, 86, 96)
            } else {
                PANEL_COLOR
            }
        }),
        image("Listenbild", WIDTH as u32, LIST_H as u32, 1, |_, _, _| {
            LIST_COLOR
        }),
        image("Lautbahn", 100, 10, 2, |k, _, y| match (k, y) {
            (_, 0) | (_, 9) => px(30, 32, 36),
            (0, _) => px(40, 44, 50),
            _ => px(90, 150, 220),
        }),
        image("Lautknopf", 8, 10, 1, |_, _, _| px(220, 224, 230)),
        image("Leistenknopf", 10, 20, 1, |_, _, _| px(90, 96, 108)),
        button_image("KnopfZurueck", "prev", BUTTON as u32),
        button_image("KnopfAbspielen", "play", BUTTON as u32),
        button_image("KnopfStopp", "stop", BUTTON as u32),
        button_image("KnopfWeiter", "next", BUTTON as u32),
        button_image("KnopfMin", "min", 16),
        button_image("KnopfZu", "close", 16),
    ]);
    for (name, d) in [
        ("Schema", schema),
        ("AIMPMainForm", main),
        ("PlaylistFrame", playlist),
    ] {
        s.resources.push(Resource {
            kind: ResourceKind::Layout,
            name: name.into(),
            data: write_sxml(&d).expect("Layout schreiben"),
        });
    }
    s
}

#[cfg(test)]
mod tests;
