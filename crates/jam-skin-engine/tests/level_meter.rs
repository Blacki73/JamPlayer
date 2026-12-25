//! J1: Erweiterung `jam.LevelMeter` (`docs/spec/jamps-format.md` v0.2 §3.1, Testfall 6) und
//! das Übergehen unbekannter Erweiterungen (§3). Töne synthetisch.

use jam_render::Surface;
use jam_skin_engine::{to_dbfs, Form, VisualInput, METER_FALL_DB_PER_S};
use jam_skin_format::xml::{write_sxml, Element};
use jam_skin_format::{Resource, ResourceKind, Skin};

const RATE: u32 = 44_100;
const GREEN: u32 = 0xFF00_C000;
const ORANGE: u32 = 0xFFFF_8000;
const RED: u32 = 0xFFFF_0000;
const BG: u32 = 0xFF20_2020;
const PEAK: u32 = 0xFFFF_FFFF;

fn prop(name: &str, value: &str) -> Element {
    Element::new("property")
        .attr("name", name)
        .attr("value", value)
}

fn color(name: &str, argb: u32) -> Element {
    prop(name, &(argb as i32).to_string())
}

fn control(class: &str, name: &str, r: (i32, i32, i32, i32), props: Vec<Element>) -> Element {
    let mut p = Element::new("properties").child(
        Element::new("property")
            .attr("name", "PlaceInfo")
            .attr("anchors", "1,1,0,0")
            .attr("margins", format!("{},{},0,0", r.0, r.1))
            .attr("Size", format!("{},{}", r.2, r.3)),
    );
    p.children.extend(props);
    Element::new("control")
        .attr("class", class)
        .attr("name", name)
        .child(p)
}

fn load(controls: Vec<Element>, size: (u32, u32)) -> Form {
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
    let mut f = Form::load(&s, "Main").unwrap();
    f.layout(size);
    f
}

fn meter(extra: Vec<Element>) -> Form {
    let mut props = vec![
        prop("Orientation", "Vertical"),
        prop("SegmentGap", "2"),
        color("ColorLow", GREEN),
        color("ColorMid", ORANGE),
        color("ColorHigh", RED),
        color("ColorBackground", BG),
        color("PeakColor", PEAK),
        prop("Range", "48"),
    ];
    props.extend(extra);
    load(
        vec![control("jam.LevelMeter", "Pegel", (0, 0, 10, 96), props)],
        (10, 96),
    )
}

fn argb(s: &Surface, x: i32, y: i32) -> u32 {
    let [b, g, r, a] = s.pixel(x, y).unwrap();
    u32::from_be_bytes([a, r, g, b])
}

/// 1 kHz bei −6 dBFS links, Stille rechts (1/25 s).
fn tone() -> Vec<[f32; 2]> {
    let amp = 10f32.powf(-6.0 / 20.0);
    (0..RATE as usize / 25)
        .map(|k| {
            let v = amp * (std::f32::consts::TAU * 1000.0 * k as f32 / RATE as f32).sin();
            [v, 0.0]
        })
        .collect()
}

fn step(f: &mut Form, frames: Option<&[[f32; 2]]>, stopped: bool) -> bool {
    f.visual_step(&VisualInput {
        frames,
        sample_rate: RATE,
        stopped,
    })
}

/// Testfall 6: −6 dBFS links angezeigt, rechts nichts; Farben nach Schwellen, Spitzenmarke.
#[test]
fn level_meter_shows_minus_six_dbfs() {
    let mut f = meter(vec![]);
    assert!(f.has_visual() && f.has_level_meter());
    let i = f
        .nodes()
        .iter()
        .position(|n| n.name.as_deref() == Some("Pegel"))
        .unwrap();
    let t = tone();
    assert!(step(&mut f, Some(&t), false));
    let [l, r] = f.meter_levels(i).unwrap();
    let l = l.expect("links Pegel");
    assert!((l + 6.0).abs() < 0.1, "{l}");
    assert_eq!(r, None, "rechts Stille");
    let mut s = Surface::new(10, 96).unwrap();
    f.render(&mut s);
    // Balken 4 px breit (10 − 2 Abstand) / 2; −6 dBFS = 42/48 der Höhe = 84 px von unten
    assert_eq!(argb(&s, 1, 95), GREEN, "unten grün");
    // −12…−3 dBFS orange: Zeile bei −8 dBFS (40/48 · 96 = 80 px von unten)
    assert_eq!(argb(&s, 1, 96 - 79), ORANGE);
    // oberhalb −6 dBFS: Spitzenmarke (1 px) und Hintergrund
    assert_eq!(argb(&s, 1, 96 - 84), PEAK, "Spitzenmarke");
    assert_eq!(argb(&s, 1, 5), BG);
    assert_eq!(argb(&s, 4, 50), 0, "Abstand zwischen den Balken leer");
    assert_eq!(argb(&s, 7, 95), BG, "rechts leer");
}

/// Abfall 20 dB/s, Spitzenmarke hält `PeakHold`; Stopp leert sofort.
#[test]
fn level_meter_falls_and_holds_peak() {
    let mut f = meter(vec![prop("PeakHold", "200")]);
    let i = f
        .nodes()
        .iter()
        .position(|n| n.name.as_deref() == Some("Pegel"))
        .unwrap();
    step(&mut f, Some(&tone()), false);
    let start = f.meter_levels(i).unwrap()[0].unwrap();
    // Pause: keine Daten; 5 Bilder = 0,2 s → 4 dB tiefer, Spitze hält noch
    for _ in 0..5 {
        step(&mut f, None, false);
    }
    let l = f.meter_levels(i).unwrap()[0].unwrap();
    assert!(
        (start - l - METER_FALL_DB_PER_S * 0.2).abs() < 0.01,
        "{start} → {l}"
    );
    assert!((f.meter_peaks(i).unwrap()[0].unwrap() - start).abs() < 0.01);
    step(&mut f, None, false);
    step(&mut f, None, false);
    assert!(
        f.meter_peaks(i).unwrap()[0].unwrap() < start,
        "Spitze fällt nach der Haltezeit"
    );
    step(&mut f, None, true);
    assert_eq!(f.meter_levels(i).unwrap(), [None, None]);
    assert_eq!(f.meter_peaks(i).unwrap(), [None, None]);
}

/// Stufen: 24 Stufen, unbeleuchtet im Hintergrund, beleuchtet in der Farbe ihrer Mitte.
#[test]
fn level_meter_segments() {
    let mut f = meter(vec![prop("Segments", "24"), prop("Channels", "Mono")]);
    step(&mut f, Some(&tone()), false);
    let mut s = Surface::new(10, 96).unwrap();
    f.render(&mut s);
    // Mono: ein Balken über die volle Breite; Stufe 4 px (2 px Abstand)
    assert_eq!(argb(&s, 8, 95), GREEN);
    assert_eq!(argb(&s, 8, 92), 0, "Abstand zwischen den Stufen");
    assert_eq!(argb(&s, 8, 3), BG, "oberste Stufe aus");
}

/// `to_dbfs`: 1 → 0 dBFS, 0,5 → −6,02, 0 → Stille.
#[test]
fn dbfs_conversion() {
    assert_eq!(to_dbfs(1.0), Some(0.0));
    assert!((to_dbfs(0.5).unwrap() + 6.0206).abs() < 1e-3);
    assert_eq!(to_dbfs(0.0), None);
}

/// §3: Element einer unbekannten Erweiterung wird übergangen (unsichtbar, kein Bild), das
/// übrige Layout bleibt.
#[test]
fn unknown_extension_element_is_skipped() {
    let f = load(
        vec![
            control(
                "jam.Foo",
                "Neu",
                (0, 0, 10, 10),
                vec![color("Color", 0xFFFF_0000)],
            ),
            control(
                "Panel",
                "Rest",
                (0, 10, 10, 10),
                vec![color("Color", GREEN)],
            ),
        ],
        (10, 20),
    );
    let neu = f
        .nodes()
        .iter()
        .find(|n| n.name.as_deref() == Some("Neu"))
        .unwrap();
    assert!(!neu.visible);
    let mut s = Surface::new(10, 20).unwrap();
    f.render(&mut s);
    assert_eq!(argb(&s, 5, 5), 0, "Platz bleibt leer");
    assert_eq!(argb(&s, 5, 15), GREEN);
}
