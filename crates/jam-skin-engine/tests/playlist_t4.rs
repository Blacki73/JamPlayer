//! Testversion T4: Playlist mit Einträgen (`docs/spec/skin-list-controls.md` v0.14 §3.6) und
//! `SeekBar` ohne Schieber (`skin-layout.md` v0.19 §7.16). Alle Skins, Texturen und
//! Titeldaten synthetisch.

use std::path::Path;
use std::sync::{Arc, Mutex};

use jam_render::Surface;
use jam_skin_engine::{
    format_size, ActionHandler, Form, MouseButton, PinSource, PlRowKind, PlaybackState,
    PlaylistData, TrackData,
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

const RED: [u8; 4] = px(255, 0, 0);
const GREEN: [u8; 4] = px(0, 160, 0);
const BLUE: [u8; 4] = px(0, 0, 255);
const YELLOW: [u8; 4] = px(255, 255, 0);
const GRAY: [u8; 4] = px(90, 90, 90);
const LIGHT: [u8; 4] = px(165, 165, 165);
const DARK: [u8; 4] = px(16, 32, 48);
const TEAL: [u8; 4] = px(0, 128, 128);
const PURPLE: [u8; 4] = px(128, 0, 128);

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

fn fonts(group: &str) -> Element {
    nested(group, vec![font("Normal")])
}

/// Bild mit einfarbigen Einzelbildern fw × fh nebeneinander.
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

fn place(x: i32, y: i32, w: i32, h: i32) -> Element {
    Element::new("property")
        .attr("name", "PlaceInfo")
        .attr("anchors", "1,1,0,0")
        .attr("margins", format!("{x},{y},0,0"))
        .attr("Size", format!("{w},{h}"))
}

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

fn binding(source: &str, pin: &str, target: &str) -> Element {
    nested(
        "Bindings",
        vec![Element::new("link")
            .attr("Source", source)
            .attr("SourcePin", pin)
            .attr("TargetPin", target)],
    )
}

fn skin(controls: Vec<Element>, extra: Vec<Resource>) -> Skin {
    let mut c = Element::new("controls");
    c.children = controls;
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

/// Synthetischer Titel `n` im Ordner `dir` (Dauer `secs`, Größe `size`).
fn track(dir: &str, n: usize, secs: u64, size: u64) -> TrackData {
    TrackData {
        path: format!("{dir}/{n:02} Track.wav").into(),
        title: Some(format!("Track {n}")),
        artist: Some("Synth".into()),
        duration_ms: secs * 1000,
        sample_rate: 44100,
        channels: 2,
        bit_depth: Some(16),
        file_size: size,
        index: n,
        ..TrackData::default()
    }
}

fn state(entries: Vec<TrackData>, current: Option<usize>) -> PlaybackState {
    PlaybackState {
        playlist: entries.into(),
        playlist_current: current,
        ..PlaybackState::default()
    }
}

fn five() -> PlaybackState {
    state(
        (1..=5)
            .map(|n| track("/own/audio", n, 95 + n as u64, 1000))
            .collect(),
        Some(0),
    )
}

fn load(s: &Skin, size: (u32, u32), st: &PlaybackState, text: bool) -> (Form, Surface) {
    let mut f = Form::load(s, "Main").unwrap();
    f.set_pin_source(Arc::new(st.pin_source()));
    f.set_text_enabled(text);
    f.layout(size);
    let mut sf = Surface::new(size.0, size.1).unwrap();
    f.render(&mut sf);
    (f, sf)
}

fn rerender(f: &Form, size: (u32, u32)) -> Surface {
    let mut sf = Surface::new(size.0, size.1).unwrap();
    f.render(&mut sf);
    sf
}

fn at(s: &Surface, x: i32, y: i32) -> [u8; 4] {
    s.pixel(x, y).unwrap()
}

fn idx(f: &Form, name: &str) -> usize {
    f.nodes()
        .iter()
        .position(|n| n.name.as_deref() == Some(name))
        .unwrap()
}

fn playlist(w: i32, h: i32, res: Vec<Element>) -> Element {
    control(
        ("link", "Playlist"),
        "P",
        (0, 0, w, h),
        vec![nested("Resources", res)],
    )
}

fn base_fonts() -> Vec<Element> {
    vec![
        fonts("HeaderFonts"),
        fonts("ItemLine1Fonts"),
        fonts("ItemLine2Fonts"),
    ]
}

// --------------------------------------------------------------------- Höhe-Formel

/// Ohne Bilder: Kopf h + 13, Eintrag h1 + h2 + 5; mit Bildern zählen deren Höhen.
#[test]
fn height_formula() {
    if !fonts_present() {
        return;
    }
    let s = skin(vec![playlist(300, 400, base_fonts())], vec![]);
    let (f, _) = load(&s, (300, 400), &five(), false);
    let m = f.playlist_metrics(idx(&f, "P"));
    assert!(m.h1 > 0 && m.h2 > 0);
    assert_eq!(m.header_h, m.h1 + 13);
    assert_eq!(m.item_h, m.h1 + m.h2 + 5);

    let mut res = base_fonts();
    res.push(prop("HeaderSwitches", "hs"));
    res.push(prop("ItemSwitches", "is"));
    res.push(prop("ItemMarks", "im"));
    let s = skin(
        vec![playlist(300, 400, res)],
        vec![
            image("hs", 12, 25, &[RED, GREEN]),
            image("is", 10, 30, &[RED, GREEN]),
            image("im", 8, 20, &[BLUE, YELLOW]),
        ],
    );
    let (f, _) = load(&s, (300, 400), &five(), false);
    let m = f.playlist_metrics(idx(&f, "P"));
    assert_eq!(m.header_h, 25 + 13);
    assert_eq!(m.item_h, 30 + 20 + 5);
    assert_eq!((m.line1_h, m.line2_h), (30, 20));
    // Zeilen: ein Kopf, fünf Einträge
    let (rows, content) = f.playlist_rows(idx(&f, "P"));
    assert_eq!(rows.len(), 6);
    assert_eq!(rows[0].kind, PlRowKind::Header(0));
    assert_eq!(rows[1].kind, PlRowKind::Item(0));
    assert_eq!(rows[1].y, 38);
    assert_eq!(rows[2].y, 38 + 55);
    assert_eq!(content, 38 + 5 * 55);
}

// --------------------------------------------------- Spalten und rechter Rand

fn column_skin(right: bool) -> Skin {
    let mut res = base_fonts();
    res.push(prop("HeaderSwitches", "hs"));
    res.push(prop("HeaderExpandButtons", "eb"));
    res.push(prop("ItemSwitches", "is"));
    res.push(prop("ItemMarks", "im"));
    if right {
        res.push(prop("HeaderExpandButtonPosition", "ebpRight"));
    }
    skin(
        vec![playlist(300, 300, res)],
        vec![
            image("hs", 13, 13, &[RED, GREEN]),
            image("eb", 15, 12, &[RED, TEAL]),
            image("is", 8, 13, &[RED, PURPLE]),
            image("im", 9, 12, &[BLUE, YELLOW]),
        ],
    )
}

/// Knopf rechts: R = Breite − 6 − Knopfbreite; Schalter bei 6, Knopf bei R. Bewertungsbilder
/// enden bei R; die Kopfschalter-, Knopf- und Eintragsschalter-Einzelbilder 1.
#[test]
fn right_margin_button_right() {
    if !fonts_present() {
        return;
    }
    let (f, sf) = load(&column_skin(true), (300, 300), &five(), false);
    let p = idx(&f, "P");
    let m = f.playlist_metrics(p);
    assert_eq!(m.right, 300 - 6 - 15);
    assert_eq!(m.switch_x, 6);
    // Kopf: Schalter (Einzelbild 1 grün) bei (6, 7), Knopf (Einzelbild 1 türkis) bei (279, 7)
    assert_eq!(at(&sf, 6, 7), GREEN);
    assert_eq!(at(&sf, 18, 19), GREEN);
    assert_eq!(at(&sf, 279, 7), TEAL);
    assert_eq!(at(&sf, 293, 18), TEAL);
    assert_ne!(at(&sf, 294, 7), TEAL);
    // Eintrag 1: Schalter (Einzelbild 1) bei x 6, Zeile 1 ab y Kopf + 3
    let y1 = m.header_h + 3;
    assert_eq!(at(&sf, 6, y1), PURPLE);
    assert_eq!(at(&sf, 13, y1 + 12), PURPLE);
    // Bewertungsbilder: Einzelbild 0 (blau), fünf Stück, letztes endet bei R
    let y2 = y1 + m.line1_h;
    assert_eq!(at(&sf, m.right - 1, y2), BLUE);
    assert_eq!(at(&sf, m.right - 45, y2), BLUE);
    assert_ne!(at(&sf, m.right, y2), BLUE);
    assert_ne!(at(&sf, m.right - 46, y2), BLUE);
}

/// Knopf links (Vorgabe): Knopf bei 6, Schalter bei 6 + Knopfbreite; R = Breite − 6.
#[test]
fn right_margin_button_left() {
    if !fonts_present() {
        return;
    }
    let (f, sf) = load(&column_skin(false), (300, 300), &five(), false);
    let p = idx(&f, "P");
    let m = f.playlist_metrics(p);
    assert_eq!(m.right, 294);
    assert_eq!(m.switch_x, 21);
    assert_eq!(at(&sf, 6, 7), TEAL);
    assert_eq!(at(&sf, 21, 7), GREEN);
    let y1 = m.header_h + 3;
    assert_eq!(at(&sf, 21, y1), PURPLE);
    let y2 = y1 + m.line1_h;
    assert_eq!(at(&sf, 293, y2), BLUE);
    assert_ne!(at(&sf, 294, y2), BLUE);
}

/// Texte: Gruppenname = letzter Ordnerbestandteil, `Anzahl / Dauer`, Nummern, Zeilen nach den
/// Vorlagen, Dauer rechtsbündig 6 px vor R.
#[test]
fn texts_and_columns() {
    if !fonts_present() {
        return;
    }
    let (f, _) = load(&column_skin(true), (300, 300), &five(), true);
    let m = f.playlist_metrics(idx(&f, "P"));
    let texts: Vec<_> = f.texts();
    let find = |s: &str| {
        texts.iter().find(|t| t.text == s).unwrap_or_else(|| {
            panic!(
                "{s} fehlt: {:?}",
                texts.iter().map(|t| &t.text).collect::<Vec<_>>()
            )
        })
    };
    find("audio");
    // 96 + 97 + 98 + 99 + 100 s = 490 s
    find("5 / 8:10");
    find("1.");
    find("5.");
    find("Synth - Track 1");
    find("WAV :: 44 kHz, 0 kbps, 0.00 MB");
    // Antwort 132 (3): letztes deckendes Pixel der Dauer bei R − 7
    assert_eq!(ink(&find("1:36").layout).1, m.right - 7);
    // Antwort 132 (1): Nummer rechtsbündig, endet (Vorschub) 5 px vor dem Text
    let one = &find("1.").layout;
    let main = &find("Synth - Track 1").layout;
    assert_eq!(one.pen + one.advance, main.pen - 5);
    assert_eq!(find("5.").layout.pen, one.pen);
}

/// Erste/letzte Spalte und oberste Zeile mit deckender Abdeckung.
fn ink(l: &jam_skin_engine::text::TextLayout) -> (i32, i32, i32) {
    let m = &l.mask;
    let w = m.rect.w.max(1) as usize;
    let (mut lo, mut hi, mut top) = (i32::MAX, i32::MIN, i32::MAX);
    for (k, c) in m.cov.iter().enumerate() {
        if *c >= 0.5 {
            lo = lo.min(m.rect.x + (k % w) as i32);
            hi = hi.max(m.rect.x + (k % w) as i32);
            top = top.min(m.rect.y + (k / w) as i32);
        }
    }
    (lo, hi, top)
}

/// Nachbau der Messlage (Antworten 132/134) mit Tahoma −11 (Vorschub „N.“ = 10, linker Rand
/// von „2“ 0): Knopf rechts 15 breit, Eintragsschalter **16** breit bei x 6 (6…21, wie der
/// Kopfschalter; T5 baute ihn mit 15 nach, daher traf der Test, der echte Render nicht),
/// Breite 327 (wie Pandemic): Nummer `2.` ab x 25, Text ab 40, Dauer endet bei R − 7 = 299.
#[test]
fn measured_columns_button_right() {
    if !fonts_present() {
        return;
    }
    let mut res = base_fonts();
    res.push(prop("ItemSwitches", "is"));
    res.push(prop("HeaderExpandButtons", "eb"));
    res.push(prop("HeaderExpandButtonPosition", "ebpRight"));
    let s = skin(
        vec![playlist(327, 300, res)],
        vec![
            image("is", 16, 13, &[RED, GREEN]),
            image("eb", 15, 12, &[RED, TEAL]),
        ],
    );
    let (f, _) = load(&s, (327, 300), &five(), true);
    let m = f.playlist_metrics(idx(&f, "P"));
    assert_eq!(m.right, 306);
    let t = f.texts();
    let get = |s: &str| &t.iter().find(|x| x.text == s).unwrap().layout;
    assert_eq!(ink(get("2.")).0, 25);
    assert_eq!(ink(get("Synth - Track 2")).0, 40);
    assert_eq!(ink(get("1:37")).1, 299);
    // Kopf mit Knopf rechts (bei 306): Angabe endet bei Knopf-x − 4 = 302 (Antwort 137 b)
    assert_eq!(ink(get("5 / 8:10")).1, 302);
}

/// Antwort 137 (a), WMP8: Knopf links 10 breit füllt die Spalte (bei 6), Schalter bei 16.
#[test]
fn button_left_full_column() {
    if !fonts_present() {
        return;
    }
    let mut res = base_fonts();
    res.push(prop("ItemSwitches", "is"));
    res.push(prop("HeaderExpandButtons", "eb"));
    let s = skin(
        vec![playlist(355, 300, res)],
        vec![
            image("is", 8, 13, &[RED, GREEN]),
            image("eb", 10, 12, &[RED, TEAL]),
        ],
    );
    let (f, sf) = load(&s, (355, 300), &five(), false);
    let m = f.playlist_metrics(idx(&f, "P"));
    assert_eq!(m.switch_x, 16);
    assert_eq!(at(&sf, 6, 7), TEAL);
    assert_eq!(at(&sf, 15, 7), TEAL);
    assert_eq!(at(&sf, 16, m.header_h + 3), GREEN);
    let (f, _) = load(&s, (355, 300), &five(), true);
    let t = f.texts();
    let info = &t.iter().find(|x| x.text == "5 / 8:10").unwrap().layout;
    assert_eq!(ink(info).1, 355 - 14);
}

/// Knopf links 8 breit, Eintragsschalter 8 breit, Breite 300 (wie Fantasy): R = 294,
/// Dauer endet bei 287. Antwort 137 (a): Knopf mittig in der Spalte 6…15 (bei 7), Schalter bei
/// 15 → Nummer `2.` endet bei 33, Text ab 41 (Referenz).
#[test]
fn measured_columns_button_left() {
    if !fonts_present() {
        return;
    }
    let mut res = base_fonts();
    res.push(prop("ItemSwitches", "is"));
    res.push(prop("HeaderExpandButtons", "eb"));
    let s = skin(
        vec![playlist(300, 300, res)],
        vec![
            image("is", 8, 13, &[RED, GREEN]),
            image("eb", 8, 12, &[RED, TEAL]),
        ],
    );
    let (f, _) = load(&s, (300, 300), &five(), true);
    let m = f.playlist_metrics(idx(&f, "P"));
    assert_eq!(m.right, 294);
    assert_eq!(m.switch_x, 15);
    let t = f.texts();
    let get = |s: &str| &t.iter().find(|x| x.text == s).unwrap().layout;
    assert_eq!(ink(get("2.")).1, 33);
    assert_eq!(ink(get("Synth - Track 2")).0, 41);
    // Kopf ohne Knopf rechts: Angabe endet bei Breite − 14 (Antwort 137 b)
    assert_eq!(ink(get("5 / 8:10")).1, 300 - 14);
    let (_, sf) = load(&s, (300, 300), &five(), false);
    assert_ne!(at(&sf, 6, 7), TEAL);
    assert_eq!(at(&sf, 7, 7), TEAL);
    assert_eq!(at(&sf, 14, 7), TEAL);
    assert_eq!(at(&sf, 15, m.header_h + 3), GREEN);
    assert_eq!(ink(get("1:37")).1, 287);
}

/// Antwort 132 (2): senkrechte Lage ⌊(Zeilenhöhe − h − 1) / 2⌋: Zeile so hoch wie die Schrift
/// → 1 px höher; Zeile 3 px höher als die Schrift (Bewertungsbild) → 1 px tiefer.
#[test]
fn vertical_text_offset() {
    assert_eq!(jam_skin_engine::playlist_text_offset(13, 13), -1);
    assert_eq!(jam_skin_engine::playlist_text_offset(14, 11), 1);
    assert_eq!(jam_skin_engine::playlist_text_offset(12, 12), -1);
    if !fonts_present() {
        return;
    }
    let mut res = base_fonts();
    res.push(prop("ItemMarks", "im"));
    let s = skin(
        vec![playlist(300, 300, res)],
        vec![image("im", 9, 16, &[BLUE])],
    );
    let (f, _) = load(&s, (300, 300), &five(), true);
    let p = idx(&f, "P");
    let m = f.playlist_metrics(p);
    assert_eq!(m.line2_h, 16);
    let (rows, _) = f.playlist_rows(p);
    let y1 = rows[1].y + 3;
    let t = f.texts();
    let get = |s: &str| &t.iter().find(|x| x.text == s).unwrap().layout;
    assert_eq!(get("Synth - Track 1").line_top, y1 - 1);
    let d = (16 - m.h2 - 1).div_euclid(2);
    assert_eq!(
        get("WAV :: 44 kHz, 0 kbps, 0.00 MB").line_top,
        y1 + m.line1_h + d
    );
}

/// Antwort 132 (4), 134 (b), 137 (b): Die Angabe rechts im Kopf endet (letztes deckendes
/// Pixel) ohne Knopf rechts bei Breite − 14 und wird nicht beschnitten; der Name beginnt 3 px nach dem Kopfschalter; beide
/// liegen mittig im Kasten der Schalter (y 7, Höhe Kopf − 13).
#[test]
fn header_info_not_clipped() {
    if !fonts_present() {
        return;
    }
    let (f, _) = load(&column_skin(false), (300, 300), &five(), true);
    let t = f.texts();
    let info = &t.iter().find(|x| x.text == "5 / 8:10").unwrap().layout;
    let (lo, hi, _) = ink(info);
    assert_eq!(hi, 300 - 14);
    let m = f.playlist_metrics(idx(&f, "P"));
    let name = &t.iter().find(|x| x.text == "audio").unwrap().layout;
    // Kopfschalter 13 breit bei 21 (Knopf links 15): Name ab 21 + 13 + 3
    assert_eq!(name.pen, 37);
    let bx = m.header_h - 13;
    assert_eq!(name.line_top, 7 + (bx - m.h1).div_euclid(2));
    assert!(
        hi - lo + 1 >= info.advance - 3,
        "{lo}..{hi} adv {}",
        info.advance
    );
}

/// Schmale Liste: Zeile 2 wird mit „…“ gekürzt.
#[test]
fn ellipsis_in_narrow_list() {
    if !fonts_present() {
        return;
    }
    let s = skin(vec![playlist(150, 200, base_fonts())], vec![]);
    let (f, _) = load(&s, (150, 200), &five(), true);
    let t = f.texts();
    assert!(
        t.iter().any(|t| t.text.ends_with('\u{2026}')),
        "{:?}",
        t.iter().map(|t| &t.text).collect::<Vec<_>>()
    );
}

/// Gruppen nach dem Ordner (aufeinanderfolgend): zwei Ordner → zwei Köpfe.
#[test]
fn two_groups() {
    let d = PlaylistData {
        entries: vec![
            track("/a/x", 1, 10, 1),
            track("/a/x", 2, 10, 1),
            track("/b/y", 3, 10, 1),
        ]
        .into(),
        current: None,
        ..Default::default()
    };
    let g = jam_skin_engine::playlist_groups(&d);
    assert_eq!(g.len(), 2);
    assert_eq!(g[0], ("x".to_owned(), vec![0, 1]));
    assert_eq!(g[1], ("y".to_owned(), vec![2]));
}

// ------------------------------------------------------------------------ Zustände

fn state_skin() -> Skin {
    let mut res = base_fonts();
    res.push(nested(
        "ItemBackgroundColors",
        vec![
            color("Normal", RED),
            color("Normal2", BLUE),
            color("Selected", YELLOW),
            color("PlayingSelectedFocused", GRAY),
            color("Playing", TEAL),
        ],
    ));
    res.push(color("FocusRectColor", LIGHT));
    res.push(color("BackgroundColor", DARK));
    skin(vec![playlist(200, 400, res)], vec![])
}

/// Nach dem Laden: Eintrag 1 = aktueller Titel, `PlayingSelectedFocused` mit gepunktetem
/// Fokusrahmen; die anderen `Normal`/`Normal2` abwechselnd. Fläche x 4 … Breite − 5.
#[test]
fn states_after_load() {
    if !fonts_present() {
        return;
    }
    let (f, sf) = load(&state_skin(), (200, 400), &five(), false);
    let p = idx(&f, "P");
    let (rows, _) = f.playlist_rows(p);
    let y0 = rows[1].y;
    let mid = |k: usize| rows[k + 1].y + rows[k + 1].h / 2;
    assert_eq!(at(&sf, 50, mid(0)), GRAY);
    assert_eq!(at(&sf, 50, mid(1)), BLUE);
    assert_eq!(at(&sf, 50, mid(2)), RED);
    assert_eq!(at(&sf, 50, mid(3)), BLUE);
    // Fläche x 4 … 195; außerhalb Hintergrund
    assert_eq!(at(&sf, 3, mid(1)), DARK);
    assert_eq!(at(&sf, 4, mid(1)), BLUE);
    assert_eq!(at(&sf, 195, mid(1)), BLUE);
    assert_eq!(at(&sf, 196, mid(1)), DARK);
    // Fokusrahmen gepunktet um die Fläche von Eintrag 1
    assert_eq!(at(&sf, 4, y0), LIGHT);
    assert_eq!(at(&sf, 5, y0), GRAY);
    assert_eq!(at(&sf, 6, y0), LIGHT);
    assert_eq!(at(&sf, 4, y0 + 2), LIGHT);
    // Ui-Zustand
    let ui = f.playlist_ui(p);
    assert_eq!(ui.focused_item(), Some(0));
    assert_eq!(ui.selected, [true, false, false, false, false]);
}

/// Rückgriff: Aktueller, nicht ausgewählter Titel ohne `Playing…`-Eintrag → `Playing`; ohne
/// aktuellen Titel kein Fokus.
#[test]
fn state_fallback_and_click() {
    if !fonts_present() {
        return;
    }
    let (mut f, _) = load(&state_skin(), (200, 400), &five(), false);
    let p = idx(&f, "P");
    let (rows, _) = f.playlist_rows(p);
    let mid = |k: usize| rows[k + 1].y + rows[k + 1].h / 2;
    // Klick auf Eintrag 3 wählt ihn aus und fokussiert ihn
    let r = f.pointer_down(50, mid(2), MouseButton::Left);
    assert!(r.redraw);
    f.pointer_up(50, mid(2), MouseButton::Left);
    let ui = f.playlist_ui(p);
    assert_eq!(ui.focused_item(), Some(2));
    assert_eq!(ui.selected, [false, false, true, false, false]);
    let sf = rerender(&f, (200, 400));
    assert_eq!(
        at(&sf, 50, mid(0)),
        TEAL,
        "aktuell, nicht ausgewählt → Playing"
    );
    // ausgewählt und fokussiert, kein `SelectedFocused` → `Selected`
    assert_eq!(at(&sf, 50, mid(2)), YELLOW);
    // Klick auf den Kopf wählt Kopf und Gruppe (v0.15 §3.7; vorher ohne Wirkung)
    let r = f.pointer_down(50, 3, MouseButton::Left);
    assert!(r.redraw);
    f.pointer_up(50, 3, MouseButton::Left);
    assert_eq!(f.playlist_ui(p).selected, [true; 5]);
}

// ----------------------------------------------------- ContentInfo und Viewport

/// `Playlist.Count/Duration/Size/ContentInfo` aus den Einträgen; leer wie im Ruhezustand.
#[test]
fn content_info_pins() {
    let st = state(
        (1..=5)
            .map(|n| track("/own/audio", n, [95, 101, 110, 102, 110][n - 1], 18_274_000))
            .collect(),
        Some(0),
    );
    let ps = st.pin_source();
    let show = |pin: &str| ps.display_value("Playlist", None, pin).map(|v| v.display());
    assert_eq!(show("Count").as_deref(), Some("5"));
    assert_eq!(show("Duration").as_deref(), Some("00:00:08:38"));
    assert_eq!(show("Size").as_deref(), Some("87.14 MB"));
    assert_eq!(
        show("ContentInfo").as_deref(),
        Some("5 / 00:00:08:38 / 87.14 MB")
    );
    let rest = PlaybackState::default().pin_source();
    assert_eq!(
        rest.display_value("Playlist", None, "ContentInfo")
            .map(|v| v.display())
            .as_deref(),
        Some("0 / 00:00:00:00 / 0 B")
    );
    assert_eq!(format_size(0), "0 B");
    assert_eq!(format_size(512), "512 B");
    assert_eq!(format_size(2048), "2.00 KB");
}

/// `Playlist.Viewport`: 0, solange alles passt (Ruhe- und Ladezustand), sonst 1; der Container
/// mit der Bildlaufleiste folgt über `Visibility`. Die Leiste zeigt dann einen Schieber.
#[test]
fn viewport_and_scrollbar_thumb() {
    if !fonts_present() {
        return;
    }
    let make = |h: i32| {
        skin(
            vec![
                playlist(200, h, base_fonts()),
                control(
                    ("class", "Panel"),
                    "V",
                    (210, 0, 10, 10),
                    vec![binding("P", "Viewport", "Visibility")],
                ),
                control(
                    ("class", "ScrollBar"),
                    "S",
                    (230, 0, 10, h),
                    vec![prop("SkinThumb", "th"), binding("P", "Viewport", "Action")],
                ),
            ],
            vec![image("th", 10, 6, &[GREEN, RED, RED, RED])],
        )
    };
    // Ladezustand: fünf Einträge passen in 400
    let (f, sf) = load(&make(400), (240, 400), &five(), false);
    assert!(!f.find("V").unwrap().visible);
    assert_eq!(f.playlist_viewport(idx(&f, "P")), 0);
    assert!((0..400).all(|y| at(&sf, 235, y) != GREEN));
    // Ruhezustand
    let (f, _) = load(&make(400), (240, 400), &PlaybackState::default(), false);
    assert!(!f.find("V").unwrap().visible);
    // zu klein: Bildlauf nötig, Schieber oben, Länge Bahn · Höhe / Inhalt
    let (f, sf) = load(&make(60), (240, 60), &five(), false);
    let p = idx(&f, "P");
    assert_eq!(f.playlist_viewport(p), 1);
    assert!(f.find("V").unwrap().visible);
    let (_, content) = f.playlist_rows(p);
    let len = 60 * 60 / content;
    let len = len.max(6);
    assert_eq!(f.playlist_thumb(p, 60, 6), Some((0, len)));
    assert_eq!(at(&sf, 235, 0), GREEN);
    assert_eq!(at(&sf, 235, len - 1), GREEN);
    assert_ne!(at(&sf, 235, len), GREEN);
}

// ----------------------------------------------------------------------- Eingabe

#[derive(Debug, Default)]
struct Recorder(Mutex<Vec<usize>>);

impl ActionHandler for Recorder {
    fn execute(&self, _name: &str) -> bool {
        false
    }
    fn play_entry(&self, index: usize) -> bool {
        self.0.lock().unwrap().push(index);
        true
    }
}

/// Doppelklick spielt den Eintrag; Mausrad blättert (begrenzt auf den Inhalt).
#[test]
fn double_click_and_wheel() {
    if !fonts_present() {
        return;
    }
    let st = state(
        (1..=20).map(|n| track("/own/audio", n, 60, 10)).collect(),
        Some(0),
    );
    let s = skin(vec![playlist(200, 100, base_fonts())], vec![]);
    let (mut f, _) = load(&s, (200, 100), &st, false);
    let rec = Arc::new(Recorder::default());
    f.set_action_handler(rec.clone());
    let p = idx(&f, "P");
    let (rows, content) = f.playlist_rows(p);
    let y = rows[2].y + 2;
    let r = f.pointer_double_click(50, y);
    assert!(r.acted);
    assert_eq!(*rec.0.lock().unwrap(), [1]);
    assert_eq!(f.playlist_ui(p).focused_item(), Some(1));
    // Doppelklick auf den Kopf: nichts
    assert!(!f.pointer_double_click(50, 2).acted);
    // Mausrad nach unten (negativ): eine Zeile je Raste (v0.15 §3.7; vorher drei Einträge)
    let m = f.playlist_metrics(p);
    assert!(f.wheel(50, 50, -1.0).redraw);
    assert_eq!(f.playlist_ui(p).scroll, m.header_h);
    f.wheel(50, 50, -2.0);
    assert_eq!(f.playlist_ui(p).scroll, m.header_h + 2 * m.item_h);
    assert_eq!(f.playlist_rows(p).0[0].y, -(m.header_h + 2 * m.item_h));
    // weit nach unten: am Ende des Inhalts
    f.wheel(50, 50, -100.0);
    assert_eq!(f.playlist_ui(p).scroll, content - 100);
    assert!(!f.wheel(50, 50, -1.0).redraw);
    // nach oben bis 0
    f.wheel(50, 50, 100.0);
    assert_eq!(f.playlist_ui(p).scroll, 0);
}

// ------------------------------------------------------------- SeekBar (v0.19)

/// `SeekBar` ohne `SkinThumb`: Fortschritt ⌊p · W⌋ (p = 0,058, W 339 → 19, nicht 20).
#[test]
fn seekbar_progress_truncated() {
    let mut st = state(vec![track("/own/audio", 1, 100, 1)], Some(0));
    st.track = Some(track("/own/audio", 1, 100, 1));
    st.status = jam_skin_engine::PlayStatus::Paused;
    st.position_ms = 5_800;
    let s = skin(
        vec![control(
            ("class", "SeekBar"),
            "B",
            (0, 0, 339, 4),
            vec![
                prop("Skin", "sb"),
                binding("prvPlayerState", "Action", "Action"),
            ],
        )],
        vec![image("sb", 339, 4, &[RED, GREEN])],
    );
    let (_, sf) = load(&s, (339, 4), &st, false);
    assert_eq!(at(&sf, 18, 1), GREEN);
    assert_eq!(at(&sf, 19, 1), RED);
}

/// Antwort 134 (e 2): `HeaderBackground` – Kopf der Gruppe mit dem aktuellen Titel zeigt
/// Einzelbild 1, sonst Einzelbild 0; keine Linie in der Schriftfarbe.
#[test]
fn header_background_frame() {
    let mut res = base_fonts();
    res.push(prop("HeaderBackground", "hb"));
    let s = skin(
        vec![playlist(200, 200, res)],
        vec![image("hb", 10, 10, &[RED, GREEN])],
    );
    let (_, sf) = load(&s, (200, 200), &five(), false);
    assert_eq!(at(&sf, 100, 5), GREEN);
    let mut st = five();
    st.playlist_current = None;
    let (_, sf) = load(&s, (200, 200), &st, false);
    assert_eq!(at(&sf, 100, 5), RED);
}

/// `skin-text.md` v0.20 §3: `MS Sans Serif`/`Microsoft Sans Serif` → Liberation Sans (nicht
/// die Wine-Schrift).
#[test]
fn ms_sans_serif_is_liberation_sans() {
    let db = jam_skin_engine::text::FontDb::default();
    let lib = db.find("Liberation Sans", false, false);
    if !lib.is_some_and(|l| l.file.family == "liberation sans") {
        eprintln!("übersprungen: Liberation Sans fehlt");
        return;
    }
    for fam in ["MS Sans Serif", "Microsoft Sans Serif"] {
        let m = db.find(fam, false, false).unwrap();
        assert_eq!(m.file.family, "liberation sans", "{fam}: {}", m.file.origin);
    }
}

// ------------------------------------------- nicht verfügbare Einträge (§3.9, X3)

/// Fünf Titel, der dritte fehlt (Hinweis übersetzt).
fn missing_state() -> PlaybackState {
    let mut st = five();
    st.playlist[2].missing = true;
    st.playlist[2].duration_ms = 0;
    st.playlist[2].title = None;
    st.missing_text = "< nicht gefunden >".into();
    st
}

/// Schema mit der Gruppe `menu` und `FontDisabled` in `disabled`.
fn with_disabled_font(mut s: Skin, disabled: [u8; 4]) -> Skin {
    let menu = Element::new("menu").child(nested(
        "FontDisabled",
        vec![
            prop("Name", "Tahoma"),
            prop("Height", "-11"),
            prop("Color", &argb(disabled)),
        ],
    ));
    let schema = Element::new("skin")
        .child(Element::new("properties").child(menu))
        .child(Element::new("forms").child(Element::new("form").attr("name", "Main")));
    let r = s.resources.iter_mut().find(|r| r.name == "Schema").unwrap();
    r.data = write_sxml(&schema).unwrap();
    s
}

/// §3.9: Zeile 1 Dateiname ohne Endung, keine Dauer, Zeile 2 der Hinweis; beide Zeilen (mit
/// Nummer) in `FontDisabled`; die Gruppe zählt den Eintrag ohne seine Dauer.
#[test]
fn missing_entry_shown_dimmed() {
    if !fonts_present() {
        return;
    }
    const DIS: [u8; 4] = px(128, 128, 128);
    let skin = with_disabled_font(column_skin(true), DIS);
    let (f, _) = load(&skin, (300, 300), &missing_state(), true);
    let texts = f.texts();
    let find = |s: &str| texts.iter().find(|t| t.text == s);
    let stem = find("03 Track").expect("Dateiname ohne Endung");
    let note = find("< nicht gefunden >").expect("Zeile 2");
    let gray = 0xFF80_8080;
    assert_eq!(stem.layout.color, gray);
    assert_eq!(note.layout.color, gray);
    assert_eq!(find("3.").unwrap().layout.color, gray);
    // 96 + 97 + 99 + 100 s = 392 s; fünf Einträge
    assert!(
        find("5 / 6:32").is_some(),
        "Gruppe ohne Dauer des fehlenden"
    );
    assert!(find("1:38").is_none(), "keine Dauer");
    assert!(find("Synth - Track 3").is_none());
    // andere Einträge unverändert
    assert_ne!(find("Synth - Track 2").unwrap().layout.color, gray);
    assert!(find("1:37").is_some());
    // Inhaltsangabe der Playlist ebenso ohne die Dauer
    let pins = missing_state().pin_source();
    assert_eq!(pins.playlist().unwrap().total_ms(), 392_000);
}

/// §3.9: ohne `FontDisabled` die Farbe der Zeile 2 mit halber Deckkraft; ohne Übersetzung
/// lautet der Hinweis „< not found >“.
#[test]
fn missing_entry_without_scheme_color() {
    if !fonts_present() {
        return;
    }
    let mut st = missing_state();
    st.missing_text.clear();
    let (f, _) = load(&column_skin(true), (300, 300), &st, true);
    let texts = f.texts();
    let note = texts.iter().find(|t| t.text == "< not found >").unwrap();
    // Zeile 2 schwarz (FF000000) → halbe Deckkraft
    assert_eq!(note.layout.color, 0x7F00_0000);
}

/// BUG-026: Die Bildlaufleiste eines Skins nennt die Liste in ihren Bindings beim `link`-Namen
/// (`Playlist`, kein Skin-Objekt; Katalog Abschnitt B) und oft mit dem alten Pin `Scrolling`
/// (`skin-migration.md` §4.6). Die Leiste ist dann sichtbar (Bindung `Playlist.Viewport` →
/// `Visibility`), zeigt den Schieber und blättert die Liste.
#[test]
fn scrollbar_bound_by_link_name() {
    for pin in ["Viewport", "Scrolling"] {
        let mut res = base_fonts();
        res.push(prop("HeaderSwitches", "hs"));
        res.push(prop("ItemSwitches", "is"));
        let mut bar = control(
            ("class", "ScrollBar"),
            "Bar",
            (200, 0, 10, 100),
            vec![prop("SkinThumb", "Thumb")],
        );
        bar.children[0].children.push(nested(
            "Bindings",
            vec![
                Element::new("link")
                    .attr("Source", "Playlist")
                    .attr("SourcePin", pin)
                    .attr("TargetPin", "Action"),
                Element::new("link")
                    .attr("Source", "Playlist")
                    .attr("SourcePin", pin)
                    .attr("TargetPin", "Visibility"),
            ],
        ));
        let s = skin(
            vec![playlist(200, 100, res), bar],
            vec![
                image("hs", 12, 20, &[RED, GREEN]),
                image("is", 10, 20, &[RED, GREEN]),
                image("Thumb", 10, 10, &[BLUE]),
            ],
        );
        let many = state(
            (1..=30).map(|n| track("/own/audio", n, 60, 1000)).collect(),
            None,
        );
        let (mut f, sf) = load(&s, (220, 100), &many, false);
        let bar = idx(&f, "Bar");
        assert!(f.nodes()[bar].visible, "{pin}: Leiste verborgen");
        assert_eq!(
            f.pin_value("Playlist", pin).map(|v| v.is_true()),
            Some(true),
            "{pin}"
        );
        // Schieber oben in der Leiste gezeichnet
        assert!(
            (0..100).any(|y| at(&sf, 205, y)[3] != 0),
            "{pin}: kein Schieber"
        );
        // Mausrad über der Leiste blättert die Liste
        let list = idx(&f, "P");
        let before = f.playlist_scroll_offset(list);
        f.wheel(205, 50, -1.0);
        assert!(
            f.playlist_scroll_offset(list) > before,
            "{pin}: kein Bildlauf"
        );
    }
}
