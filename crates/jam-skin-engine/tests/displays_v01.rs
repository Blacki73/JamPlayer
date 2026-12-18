//! `docs/spec/skin-displays.md` v0.1 (Testversion T2b): Zeit-, Ziffern- und
//! Laufschriftanzeigen, Testfälle §6. Alle Daten synthetisch.

use std::sync::Arc;

use jam_render::Surface;
use jam_skin_engine::{running_offset, Form, PlayStatus, PlaybackState, TrackData, RUNNING_REST_X};
use jam_skin_format::image::{
    write_aclimg32, Draw, DrawFlags, ImageFormat, Layout, Orientation, Pixels, SkinImage,
    StretchMode,
};
use jam_skin_format::xml::{write_sxml, Element};
use jam_skin_format::{Resource, ResourceKind, Skin};

const fn px(r: u8, g: u8, b: u8) -> [u8; 4] {
    [b, g, r, 255]
}

/// Farbe des Ziffernbilds k (0–12).
fn digit_color(k: u32) -> [u8; 4] {
    px(10 + 15 * k as u8, 200 - 10 * k as u8, 3 * k as u8)
}

const BG: [u8; 4] = px(20, 20, 20);
const FW: i32 = 4;
const FH: i32 = 6;

fn prop(name: &str, value: &str) -> Element {
    Element::new("property")
        .attr("name", name)
        .attr("value", value)
}

fn frames(name: &str, fw: u32, fh: u32, n: u32, f: impl Fn(u32) -> [u8; 4]) -> Resource {
    let mut data = Vec::new();
    for _ in 0..fh {
        for x in 0..fw * n {
            data.extend_from_slice(&f(x / fw));
        }
    }
    let img = SkinImage {
        source: ImageFormat::Aclimg32,
        version: 1,
        pixels: Some(Pixels {
            format: Pixels::detect_format(&data),
            width: fw * n,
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

/// Steuerelement bei (x, y) w × h mit Eigenschaften und optionalem Binding auf `DisplayValue`.
fn control(
    class: &str,
    name: &str,
    r: (i32, i32, i32, i32),
    props: Vec<Element>,
    value: Option<(&str, &str)>,
) -> Element {
    let mut p = Element::new("properties").child(
        Element::new("property")
            .attr("name", "PlaceInfo")
            .attr("anchors", "1,1,0,0")
            .attr("margins", format!("{},{},0,0", r.0, r.1))
            .attr("Size", format!("{},{}", r.2, r.3)),
    );
    p.children.extend(props);
    if let Some((source, pin)) = value {
        p = p.child(
            Element::new("property").attr("name", "Bindings").child(
                Element::new("link")
                    .attr("Source", source)
                    .attr("SourcePin", pin)
                    .attr("TargetPin", "DisplayValue"),
            ),
        );
    }
    Element::new("control")
        .attr("class", class)
        .attr("name", name)
        .child(p)
}

fn form(controls: Vec<Element>, size: (u32, u32), state: &PlaybackState) -> Form {
    let mut c = Element::new("controls");
    c.children = controls;
    let root = Element::new("item")
        .attr("class", "LayoutContainer")
        .attr("name", "Root")
        .child(
            Element::new("properties")
                .child(prop("Alignment", "laClient"))
                .child(prop("Texture", "Bg")),
        )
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
    s.resources.push(frames("Bg", 2, 2, 1, |_| BG));
    s.resources
        .push(frames("Digits", FW as u32, FH as u32, 13, digit_color));
    s.resources
        .push(frames("Three", FW as u32, FH as u32, 3, digit_color));
    s.resources.push(frames("Strip", 4, 4, 2, |k| {
        [px(0, 0, 90), px(250, 250, 250)][k as usize]
    }));
    let mut f = Form::load(&s, "Main").unwrap();
    f.set_pin_source(Arc::new(state.pin_source()));
    f.layout(size);
    f
}

fn track() -> TrackData {
    TrackData {
        path: "/own/audio/01 Morning Light.wav".into(),
        title: Some("Morning Light".into()),
        artist: Some("Jam Test Band".into()),
        duration_ms: 95_000,
        sample_rate: 44_100,
        channels: 2,
        bit_depth: Some(16),
        file_size: 16_758_158,
        index: 1,
        ..TrackData::default()
    }
}

/// Pausiert bei 0:05 im 95-s-Titel (§2).
fn paused() -> PlaybackState {
    PlaybackState {
        status: PlayStatus::Paused,
        position_ms: 5_530,
        track: Some(track()),
        ..PlaybackState::default()
    }
}

fn render(f: &Form, size: (u32, u32)) -> Surface {
    let mut s = Surface::new(size.0, size.1).unwrap();
    f.render(&mut s);
    s
}

fn idx(f: &Form, name: &str) -> usize {
    f.nodes()
        .iter()
        .position(|n| n.name.as_deref() == Some(name))
        .unwrap()
}

/// Zellen aus dem Bild zurücklesen: Farbe der Zellmitte → Zeichen (`_` = Leerzeichen-Bild,
/// `?` = nichts gezeichnet).
fn read_cells(s: &Surface, x: i32, y: i32, cells: usize, indent: i32) -> String {
    (0..cells as i32)
        .map(|k| {
            let p = s.pixel(x + k * (FW + indent) + 1, y + 2).unwrap();
            match (0..13).find(|&c| digit_color(c) == p) {
                Some(c @ 0..=9) => char::from(b'0' + c as u8),
                Some(10) => ':',
                Some(11) => '–',
                Some(_) => '_',
                None => '?',
            }
        })
        .collect()
}

fn digits_prop(d: usize) -> Element {
    prop("Digits", &d.to_string())
}

/// Testfall 1: Zeitanzeige, `Digits` 4–9, Werte 5, −90, 95 und 0 (Tabelle §2).
#[test]
fn time_display_forms_table() {
    let rows: [(&str, PlaybackState, [&str; 6]); 4] = [
        (
            "TrackPosition",
            paused(),
            [
                "00:–",
                "00:05",
                "_00:05",
                "__00:05",
                "00:00:05",
                "_00:00:05",
            ],
        ),
        (
            "TrackPositionRemaining",
            paused(),
            [
                "-01–",
                "01:30",
                "-01:30",
                "_-01:30",
                "__-01:30",
                "-00:01:30",
            ],
        ),
        (
            "TrackDuration",
            paused(),
            [
                "01:–",
                "01:35",
                "_01:35",
                "__01:35",
                "00:01:35",
                "_00:01:35",
            ],
        ),
        (
            "TrackPosition",
            PlaybackState::default(),
            [
                "00:–",
                "00:00",
                "_00:00",
                "__00:00",
                "00:00:00",
                "_00:00:00",
            ],
        ),
    ];
    for (pin, state, want) in rows {
        let controls: Vec<Element> = (4..=9)
            .map(|d| {
                control(
                    "TimeDisplay",
                    &format!("T{d}"),
                    (2, 2 + (d as i32 - 4) * 8, 60, FH),
                    vec![prop("Skin", "Digits"), digits_prop(d)],
                    Some(("prvPlayerState", pin)),
                )
            })
            .collect();
        let f = form(controls, (80, 60), &state);
        let s = render(&f, (80, 60));
        for (k, d) in (4..=9usize).enumerate() {
            let y = 2 + k as i32 * 8;
            let got = read_cells(&s, 2, y, d, 0);
            let want = want[k].replace('-', "–");
            assert_eq!(got, want, "{pin}, Digits {d}");
            assert_eq!(
                f.digit_cells(idx(&f, &format!("T{d}")))
                    .unwrap()
                    .replace(' ', "_")
                    .replace('-', "–"),
                want,
                "{pin}, Digits {d}"
            );
            // nach der letzten Zelle nichts
            assert_eq!(s.pixel(2 + d as i32 * FW + 1, y + 2).unwrap(), BG);
        }
    }
}

/// Testfall 2: Ziffernanzeige; Zahlen ohne Formatierung.
#[test]
fn digits_display_numbers() {
    let st = PlaybackState {
        status: PlayStatus::Playing,
        ..paused()
    };
    let rows = [
        ("prvPlayingFileInfo", "BitRate", 2, "1–"),
        ("prvPlayingFileInfo", "BitRate", 4, "1411"),
        ("prvPlayingFileInfo", "BitRate", 6, "__1411"),
        ("prvPlayingFileInfo", "SampleRate", 3, "_44"),
        ("prvVolume", "Progress", 3, "_80"),
        ("prvPlayerState", "State", 3, "__1"),
    ];
    let controls: Vec<Element> = rows
        .iter()
        .enumerate()
        .map(|(k, (src, pin, d, _))| {
            control(
                "DigitsDisplay",
                &format!("D{k}"),
                (2, 2 + k as i32 * 8, 40, FH),
                vec![prop("Skin", "Digits"), digits_prop(*d)],
                Some((src, pin)),
            )
        })
        .collect();
    let f = form(controls.clone(), (60, 60), &st);
    let s = render(&f, (60, 60));
    for (k, (_, pin, d, want)) in rows.iter().enumerate() {
        assert_eq!(read_cells(&s, 2, 2 + k as i32 * 8, *d, 0), *want, "{pin}");
    }
    // gestoppt: BitRate 0 → ___0; pausiert: State 2
    let f = form(controls.clone(), (60, 60), &PlaybackState::default());
    let s = render(&f, (60, 60));
    assert_eq!(read_cells(&s, 2, 2 + 8, 4, 0), "___0");
    let f = form(controls, (60, 60), &paused());
    let s = render(&f, (60, 60));
    assert_eq!(read_cells(&s, 2, 2 + 5 * 8, 3, 0), "__2");
}

/// Testfall 3: `IndentBetweenDigits` 2 und −2; bei −2 überdeckt die rechte Zelle die linke.
#[test]
fn indent_between_digits() {
    let controls = vec![
        control(
            "TimeDisplay",
            "Plus",
            (2, 2, 60, FH),
            vec![
                prop("Skin", "Digits"),
                digits_prop(5),
                prop("IndentBetweenDigits", "2"),
            ],
            Some(("prvPlayerState", "TrackDuration")),
        ),
        control(
            "TimeDisplay",
            "Minus",
            (2, 12, 60, FH),
            vec![
                prop("Skin", "Digits"),
                digits_prop(5),
                prop("IndentBetweenDigits", "-2"),
            ],
            Some(("prvPlayerState", "TrackDuration")),
        ),
    ];
    let f = form(controls, (60, 30), &paused());
    let s = render(&f, (60, 30));
    // +2: Zellen bei 2, 8, 14, 20, 26; dazwischen Hintergrund
    assert_eq!(read_cells(&s, 2, 2, 5, 2), "01:35");
    assert_eq!(s.pixel(2 + FW, 4).unwrap(), BG);
    assert_eq!(s.pixel(2 + FW + 1, 4).unwrap(), BG);
    // −2: Zellen bei 2, 4, 6, 8, 10 (Breite 4); sichtbar ist je die linke Hälfte der rechten
    // Zelle über der linken, die letzte ganz
    for (k, c) in [0u32, 1, 10, 3, 5].iter().enumerate() {
        let x = 2 + k as i32 * (FW - 2);
        assert_eq!(s.pixel(x, 14).unwrap(), digit_color(*c), "Zelle {k}");
        assert_eq!(s.pixel(x + 1, 14).unwrap(), digit_color(*c), "Zelle {k}");
    }
    assert_eq!(s.pixel(2 + 4 * 2 + 3, 14).unwrap(), digit_color(5));
}

/// Testfall 4: `Digits = 1` mit 3 Bildern als Zustandsbild; Wert ohne Bild zeichnet nichts.
#[test]
fn digits_one_state_image() {
    for (state, want) in [
        (PlaybackState::default(), Some(0)),
        (
            PlaybackState {
                status: PlayStatus::Playing,
                ..paused()
            },
            Some(1),
        ),
        (paused(), Some(2)),
    ] {
        let c = control(
            "DigitsDisplay",
            "Mode",
            (2, 2, FW, FH),
            vec![prop("Skin", "Three"), digits_prop(1)],
            Some(("prvPlayerState", "State")),
        );
        let f = form(vec![c], (20, 10), &state);
        let s = render(&f, (20, 10));
        assert_eq!(s.pixel(3, 4).unwrap(), digit_color(want.unwrap()));
    }
    // ohne Bindung: Bild 0; Wert 5 bei 3 Bildern: nichts
    let c = control(
        "DigitsDisplay",
        "None",
        (2, 2, FW, FH),
        vec![prop("Skin", "Three"), digits_prop(1)],
        None,
    );
    let s = render(&form(vec![c], (20, 10), &paused()), (20, 10));
    assert_eq!(s.pixel(3, 4).unwrap(), digit_color(0));
    let c = control(
        "DigitsDisplay",
        "Big",
        (2, 2, FW, FH),
        vec![prop("Skin", "Three"), digits_prop(1)],
        Some(("prvVolume", "Progress")),
    );
    let st = PlaybackState {
        volume: 0.05,
        ..paused()
    };
    let s = render(&form(vec![c], (20, 10), &st), (20, 10));
    assert_eq!(s.pixel(3, 4).unwrap(), BG);
}

fn running_line(w: i32, cover: bool) -> Element {
    let mut skin = prop("Skin", "Strip");
    if cover {
        skin = skin.attr("CoverFrame", "1");
    }
    control("RunningLine", "RL", (0, 0, w, 16), vec![skin], None)
}

/// Testfall 5: Laufschrift – Text der Vorgabevorlage, gestoppt leer, Lage nach §4.3.
#[test]
fn running_line_text_and_motion() {
    let f = form(vec![running_line(120, false)], (300, 20), &paused());
    let i = idx(&f, "RL");
    assert_eq!(
        f.running_text(i).as_deref(),
        Some(".:: 1:35 :: Jam Test Band - Morning Light :: WAV :: 44 kHz, 1411 kbps, 15.98 MB ::.")
    );
    // ohne Interpret nur der Titel
    let mut st = paused();
    st.track.as_mut().unwrap().artist = None;
    let g = form(vec![running_line(120, false)], (300, 20), &st);
    assert!(g
        .running_text(i)
        .unwrap()
        .starts_with(".:: 1:35 :: Morning Light :: WAV"));
    // gestoppt: leer, nur `Skin`
    let g = form(
        vec![running_line(120, false)],
        (300, 20),
        &PlaybackState::default(),
    );
    assert_eq!(g.running_text(i), None);
    assert!(!g.has_running_text());
    let s = render(&g, (300, 20));
    assert!((0..120).all(|x| s.pixel(x, 8).unwrap() == px(0, 0, 90)));

    // Textausgabe (--dump-rects): eine Zeile je sichtbare Kopie
    let texts = f.texts();
    assert_eq!(texts.len(), 1);
    assert!(texts[0].text.starts_with(".:: 1:35 :: Jam Test Band"));
    // Bewegungsmodell: Ruhelage ohne Zeit, dann nach t
    let mut f = f;
    assert!(f.has_running_text());
    let (pens, tw) = f.running_pens(i).unwrap();
    assert!(tw > 120, "Text breiter als das Element: {tw}");
    assert_eq!(pens, [RUNNING_REST_X]);
    // Hereingleiten: bei t = 0 links außerhalb (nichts sichtbar)
    f.set_running_time(Some(0));
    assert_eq!(f.running_pens(i).unwrap().0, Vec::<i32>::new());
    f.set_running_time(Some(1000));
    assert_eq!(f.running_pens(i).unwrap().0, [-tw + 100]);
    // Halt nach dem Hereingleiten
    let slide = ((RUNNING_REST_X + tw + 1) / 2) as u64 * 20;
    f.set_running_time(Some(slide + 500));
    assert_eq!(f.running_pens(i).unwrap().0, [RUNNING_REST_X]);
    // Lauf: 50 px/s nach links; Wiederholabstand tw + 64
    let run = slide + 1000;
    f.set_running_time(Some(run + 2000));
    assert_eq!(f.running_pens(i).unwrap().0, [RUNNING_REST_X - 100]);
    let p = tw + 64;
    let t = run + (u64::try_from(RUNNING_REST_X + tw - 10).unwrap()) * 20;
    f.set_running_time(Some(t));
    let pens = f.running_pens(i).unwrap().0;
    assert_eq!(pens, [-tw + 10, -tw + 10 + p]);
    assert_eq!(running_offset(t, tw, 120), (-tw + 10, Some(p)));
    // breites Element: P = Breite + 26
    assert_eq!(running_offset(run, tw, 970).1, Some(996));
}

/// §4.2: Bild 0 unter dem Text, mit `CoverFrame` Bild 1 darüber; Text auf das Element
/// beschnitten.
#[test]
fn running_line_cover_frame() {
    let f = form(vec![running_line(120, true)], (300, 20), &paused());
    let s = render(&f, (300, 20));
    // Bild 1 (weiß, deckend) deckt alles ab
    assert!((0..120).all(|x| s.pixel(x, 8).unwrap() == px(250, 250, 250)));
    // ohne CoverFrame: Text sichtbar (andere Pixel als Bild 0), rechts vom Element nichts
    let f = form(vec![running_line(120, false)], (300, 20), &paused());
    let s = render(&f, (300, 20));
    let strip = px(0, 0, 90);
    let inked = (0..120)
        .flat_map(|x| (0..16).map(move |y| (x, y)))
        .filter(|&(x, y)| s.pixel(x, y).unwrap() != strip)
        .count();
    assert!(inked > 20, "Text gezeichnet: {inked}");
    assert!((120..300).all(|x| (0..16).all(|y| s.pixel(x, y).unwrap() == BG)));
    // Ruhelage: erstes Textpixel bei x ≈ 7
    let first = (0..120)
        .find(|&x| (0..16).any(|y| s.pixel(x, y).unwrap() != strip))
        .unwrap();
    assert!((6..=8).contains(&first), "{first}");
}
