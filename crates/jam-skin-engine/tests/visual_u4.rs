//! `docs/spec/skin-visual.md` v0.2 (Testfälle 1–8): `SpectrumDisplay`, `EqualizerDisplay` und
//! der Balance-Fortschritt (`skin-layout.md` v0.21 §7.16). Alle Daten synthetisch, Töne als
//! erzeugte Sinusfolgen.

use std::sync::Arc;

use jam_render::Surface;
use jam_skin_engine::visual::{bands, column_layout, level_height, Analyzer, Source, FFT_SIZE};
use jam_skin_engine::{
    equalizer_curve, flat_wave, preamp_line, wave_shape, Form, MouseButton, RestState, VisualInput,
    VisualMode, VIS_HIGH,
};
use jam_skin_format::image::{
    write_aclimg32, Draw, DrawFlags, ImageFormat, Layout, Orientation, Pixels, SkinImage,
    StretchMode,
};
use jam_skin_format::xml::{write_sxml, Element};
use jam_skin_format::{Resource, ResourceKind, Skin};

const RATE: u32 = 44_100;

/// Deckende Farbe als BGRA-Pixel.
const fn px(r: u8, g: u8, b: u8) -> [u8; 4] {
    [b, g, r, 255]
}

const ORANGE: [u8; 4] = px(255, 128, 0);
const GRID: [u8; 4] = px(40, 40, 40);
const RED: [u8; 4] = px(255, 0, 0);
const GREEN: [u8; 4] = px(0, 160, 0);
const GRAY: [u8; 4] = px(128, 128, 128);
const BLUE: [u8; 4] = px(0, 0, 255);

fn prop(name: &str, value: &str) -> Element {
    Element::new("property")
        .attr("name", name)
        .attr("value", value)
}

/// Farbeigenschaft (ARGB, vorzeichenbehaftet geschrieben).
fn color(name: &str, argb: u32) -> Element {
    prop(name, &(argb as i32).to_string())
}

fn frames(name: &str, fw: u32, fh: u32, n: u32, f: impl Fn(u32, u32, u32) -> [u8; 4]) -> Resource {
    let mut data = Vec::new();
    for y in 0..fh {
        for x in 0..fw * n {
            data.extend_from_slice(&f(x / fw, x % fw, y));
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

fn control(
    class: &str,
    name: &str,
    r: (i32, i32, i32, i32),
    props: Vec<Element>,
    action: Option<(&str, &str)>,
) -> Element {
    let mut p = Element::new("properties").child(
        Element::new("property")
            .attr("name", "PlaceInfo")
            .attr("anchors", "1,1,0,0")
            .attr("margins", format!("{},{},0,0", r.0, r.1))
            .attr("Size", format!("{},{}", r.2, r.3)),
    );
    p.children.extend(props);
    if let Some((source, pin)) = action {
        p = p.child(
            Element::new("property").attr("name", "Bindings").child(
                Element::new("link")
                    .attr("Source", source)
                    .attr("SourcePin", pin)
                    .attr("TargetPin", "Action"),
            ),
        );
    }
    Element::new("control")
        .attr("class", class)
        .attr("name", name)
        .child(p)
}

fn load(controls: Vec<Element>, extra: Vec<Resource>, size: (u32, u32)) -> Form {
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
    s.resources.extend(extra);
    let mut f = Form::load(&s, "Main").unwrap();
    f.layout(size);
    f
}

fn draw(f: &Form, size: (u32, u32)) -> Surface {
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

/// Sinus `freq` Hz mit Amplitude `amp` (beidkanalig gleich), `n` Frames ab Frame `start`.
fn sine(freq: f32, amp: f32, start: usize, n: usize) -> Vec<[f32; 2]> {
    (start..start + n)
        .map(|k| {
            let s = amp
                * (std::f64::consts::TAU * f64::from(freq) * k as f64 / f64::from(RATE)).sin()
                    as f32;
            [s, s]
        })
        .collect()
}

fn db(dbfs: f32) -> f32 {
    10f32.powf(dbfs / 20.0)
}

/// Zielhöhen der 18 Säulen bei H 44 für einen Sinus.
fn heights(freq: f32, amp: f32) -> Vec<u32> {
    Analyzer::new().heights(&sine(freq, amp, 0, FFT_SIZE), Source::Common, RATE, 18, 44)
}

/// Pandemic-artige Anzeige 90×44: Gitter als `Skin`, orange `PeakColumns`, rote Spitzen.
fn spectrum(extra_props: Vec<Element>) -> (Form, (u32, u32)) {
    let mut props = vec![
        prop("Skin", "Grid"),
        prop("PeakColumns", "Bars"),
        color("PeakColor", 0xFFFF_0000),
        prop("ColumnsCount", "18"),
        prop("Source", "ssCommon"),
    ];
    props.extend(extra_props);
    let c = control("SpectrumDisplay", "Sp", (0, 0, 90, 44), props, None);
    let size = (90, 44);
    let f = load(
        vec![c],
        vec![
            frames("Grid", 90, 44, 1, |_, _, _| GRID),
            frames("Bars", 90, 44, 1, |_, _, _| ORANGE),
        ],
        size,
    );
    (f, size)
}

fn step(f: &mut Form, frames: Option<&[[f32; 2]]>, stopped: bool) -> bool {
    f.visual_step(&VisualInput {
        frames,
        sample_rate: RATE,
        stopped,
    })
}

/// Sichtbare Höhe (Säule plus Spitzenmarke) der Säule `c` im Bild.
fn visible(s: &Surface, c: i32) -> i32 {
    let x = 5 * c + 1;
    (0..44).find(|&y| at(s, x, y) != GRID).map_or(0, |y| 44 - y)
}

/// Testfall 1: Säule c bei x = 5c, Breite 4; Abstand bleibt `Skin`.
#[test]
fn columns_at_five_pixel_pitch() {
    assert_eq!(column_layout(90, Some(18), 1, None), (18, 4));
    // Fantasy-Beleg ohne ColumnsCount
    assert_eq!(column_layout(293, None, 5, Some(9)), (21, 9));
    let (mut f, size) = spectrum(vec![]);
    // Ruhebild: nur Skin
    let s = draw(&f, size);
    assert!((0..90).all(|x| at(&s, x, 43) == GRID));
    // lauter Ton in jedem Band: alle Säulen voll
    let mut mix = vec![[0.0f32; 2]; FFT_SIZE];
    for (lo, hi) in bands(18) {
        let tone = sine((lo + hi) / 2.0 + 3.0, 0.02, 0, FFT_SIZE);
        for (m, t) in mix.iter_mut().zip(tone) {
            m[0] += t[0];
            m[1] += t[1];
        }
    }
    assert!(step(&mut f, Some(&mix), false));
    let s = draw(&f, size);
    for c in 0..18 {
        let x0 = 5 * c;
        for x in x0..x0 + 4 {
            assert_eq!(at(&s, x, 43), ORANGE, "Säule {c} bei x {x}");
        }
        if c < 17 {
            assert_eq!(at(&s, x0 + 4, 43), GRID, "Abstand hinter Säule {c}");
        }
    }
}

/// Testfall 2: 1 kHz, A = 0,01 → Säule 5 Höhe 23 (±1), sonst 0.
#[test]
fn one_kilohertz_at_minus_forty() {
    let h = heights(1000.0, 0.01);
    assert!((22..=24).contains(&h[5]), "{h:?}");
    for (c, v) in h.iter().enumerate().filter(|(c, _)| *c != 5) {
        assert_eq!(*v, 0, "Säule {c}: {h:?}");
    }
    // auch im Bild: Säule plus Spitzenmarke
    let (mut f, size) = spectrum(vec![]);
    step(&mut f, Some(&sine(1000.0, 0.01, 0, FFT_SIZE)), false);
    let s = draw(&f, size);
    assert!((22..=24).contains(&visible(&s, 5)));
    let top = 44 - visible(&s, 5);
    assert_eq!(at(&s, 26, top), RED, "Spitzenmarke über der Säule");
    assert_eq!(at(&s, 26, top + 1), ORANGE);
    assert_eq!(visible(&s, 4), 0);
}

/// Testfall 3: Bandzuordnung bei −6 dBFS (125 Hz: Säulen 0 und 1; 177 Hz: 1; 707 Hz: 4;
/// 1 kHz: 5).
#[test]
fn band_mapping_of_test_tones() {
    let a = db(-6.0);
    let full = |h: &[u32]| -> Vec<usize> { (0..18).filter(|&c| h[c] > 0).collect() };
    let h = heights(125.0, a);
    assert_eq!(full(&h), vec![0, 1], "{h:?}");
    assert_eq!((h[0], h[1]), (44, 44));
    assert_eq!(full(&heights(177.0, a)), vec![1]);
    assert_eq!(full(&heights(707.0, a)), vec![4]);
    assert_eq!(full(&heights(1000.0, a)), vec![5]);
    // Kanalwahl: Ton nur links
    let left: Vec<[f32; 2]> = sine(1000.0, a, 0, FFT_SIZE)
        .into_iter()
        .map(|[l, _]| [l, 0.0])
        .collect();
    let mut an = Analyzer::new();
    assert_eq!(an.heights(&left, Source::Left, RATE, 18, 44)[5], 44);
    assert_eq!(an.heights(&left, Source::Right, RATE, 18, 44)[5], 0);
    assert!(an.heights(&left, Source::Common, RATE, 18, 44)[5] > 30);
}

/// Testfall 4: Pegelreihe §3 → 6, 15, 28, 42 (±1); ab −12 dBFS voll.
#[test]
fn level_series() {
    for (dbfs, want) in [
        (-60.0, 6),
        (-48.0, 15),
        (-36.0, 28),
        (-24.0, 42),
        (-12.0, 44),
    ] {
        let h = heights(1000.0, db(dbfs))[5] as i32;
        assert!((h - want).abs() <= 1, "{dbfs} dBFS: {h}, erwartet {want}");
    }
    assert_eq!(level_height(0.0, 44), 0);
    assert_eq!(level_height(1.0, 44), 44);
    // proportional für andere Höhen
    assert_eq!(level_height(0.01, 88), 47);
    // Stille
    assert!(heights(1000.0, 0.0).iter().all(|&h| h == 0));
}

/// Testfall 5: nach Tonende Säule nach 0,3 s (±0,1) leer, Spitze nach 1,0 s (±0,2) unten.
/// Anstieg sofort.
#[test]
fn decay_after_tone_ends() {
    let (mut f, _) = spectrum(vec![]);
    let i = idx(&f, "Sp");
    let per = (RATE / 25) as usize;
    let mut pos = 0;
    for _ in 0..10 {
        pos += per;
        let t = sine(1000.0, db(-12.0), pos.saturating_sub(FFT_SIZE), FFT_SIZE);
        step(&mut f, Some(&t), false);
    }
    let fr = f.spectrum_frame(i).unwrap();
    assert_eq!((fr.heights[5], fr.peaks[5]), (44, 44));
    // Stille: keine neuen Daten
    let mut col_empty = None;
    let mut peak_gone = None;
    for k in 1..=50 {
        step(&mut f, None, false);
        let fr = f.spectrum_frame(i).unwrap();
        let t = k as f32 / 25.0;
        if col_empty.is_none() && fr.heights[5] == 0 {
            col_empty = Some(t);
        }
        if peak_gone.is_none() && fr.peaks[5] == 0 {
            peak_gone = Some(t);
        }
        assert!(fr.peaks[5] >= fr.heights[5]);
    }
    let c = col_empty.unwrap();
    let p = peak_gone.unwrap();
    assert!((0.2..=0.4).contains(&c), "Säule leer nach {c} s");
    assert!((0.8..=1.2).contains(&p), "Spitze unten nach {p} s");
    assert!(!f.spectrum_active());
    // danach ändert sich nichts mehr (kein Neuzeichnen)
    assert!(!step(&mut f, None, false));
}

/// Testfall 6: `DisablePeaks` → keine Spitzenmarke, die Säule allein hat die volle Höhe.
#[test]
fn disable_peaks() {
    let (mut f, size) = spectrum(vec![prop("DisablePeaks", "1")]);
    let t = sine(1000.0, 0.01, 0, FFT_SIZE);
    step(&mut f, Some(&t), false);
    for _ in 0..3 {
        step(&mut f, None, false);
    }
    let s = draw(&f, size);
    for y in 0..44 {
        for x in 0..90 {
            assert_ne!(at(&s, x, y), RED, "Spitze bei ({x}, {y})");
        }
    }
    // mit Spitzen: Marke steht über der fallenden Säule
    let (mut f, size) = spectrum(vec![]);
    step(&mut f, Some(&t), false);
    for _ in 0..3 {
        step(&mut f, None, false);
    }
    let s = draw(&f, size);
    assert!((0..44).any(|y| at(&s, 26, y) == RED));
}

/// §6: Stopp leert sofort; Pause (keine neuen Daten) lässt fallen.
#[test]
fn stop_clears_immediately() {
    let (mut f, size) = spectrum(vec![]);
    let i = idx(&f, "Sp");
    step(&mut f, Some(&sine(1000.0, 0.5, 0, FFT_SIZE)), false);
    assert!(f.spectrum_active());
    assert!(step(&mut f, None, true));
    assert!(!f.spectrum_active());
    assert!(f.spectrum_frame(i).unwrap().heights.iter().all(|&h| h == 0));
    let s = draw(&f, size);
    assert!((0..90).all(|x| (0..44).all(|y| at(&s, x, y) == GRID)));
}

/// `FlipVertically`: Säulen wachsen von oben; ohne `PeakColumns` Rechtecke in `Color`.
#[test]
fn flipped_columns_in_color() {
    let c = control(
        "SpectrumDisplay",
        "Sp",
        (0, 0, 90, 44),
        vec![
            color("Color", 0xFF00_A000),
            color("PeakColor", 0xFFFF_0000),
            prop("ColumnsCount", "18"),
            prop("FlipVertically", "1"),
        ],
        None,
    );
    let mut f = load(vec![c], vec![], (90, 44));
    // `Color` füllt nicht die Fläche
    let s = draw(&f, (90, 44));
    assert_eq!(at(&s, 1, 1), [0; 4]);
    step(&mut f, Some(&sine(1000.0, 0.5, 0, FFT_SIZE)), false);
    let s = draw(&f, (90, 44));
    assert_eq!(at(&s, 26, 0), GREEN);
    assert_eq!(at(&s, 26, 42), GREEN);
    assert_eq!(at(&s, 26, 43), RED, "Spitze am unteren Ende");
    assert_eq!(at(&s, 21, 0), [0; 4]);
}

/// `WaveformDisplay` und `VisualDisplay`: nur `Skin`, keine Warnung.
/// Ruhebild (noch kein Bildschritt): `WaveformDisplay` und `VisualDisplay` zeigen nur `Skin`;
/// die Visualisierung ist aus (V4).
#[test]
fn waveform_and_visual_rest_image_skin_only() {
    let (f, size) = wave_form();
    assert!(f.warnings().is_empty(), "{:?}", f.warnings());
    assert!(!f.has_spectrum());
    assert_eq!(f.visual_mode(), VisualMode::Off);
    let s = draw(&f, size);
    assert!((0..100).all(|x| (0..70).all(|y| at(&s, x, y) == GRAY)));
}

/// `WaveformDisplay` 100×50 (rot) und `VisualDisplay` 100×20 darunter, Hintergrund grau.
fn wave_form() -> (Form, (u32, u32)) {
    let w = control(
        "WaveformDisplay",
        "W",
        (0, 0, 100, 50),
        vec![
            prop("Skin", "Bg"),
            color("ColorContent", 0xFFFF_0000),
            color("ColorBackground", 0),
        ],
        None,
    );
    let v = control(
        "VisualDisplay",
        "V",
        (0, 50, 100, 20),
        vec![prop("Skin", "Bg")],
        None,
    );
    let size = (100, 70);
    let f = load(
        vec![w, v],
        vec![frames("Bg", 100, 70, 1, |_, _, _| GRAY)],
        size,
    );
    (f, size)
}

/// Testfall 9 (`skin-visual.md` §9, V4): Sinus 1 kHz Vollaussteuerung → Ausschlag bis Zeile 1
/// bzw. 48; Stille → nur Mittellinie (Zeile 25); gestoppt → leer.
#[test]
fn waveform_test_case_9() {
    let (mut f, size) = wave_form();
    assert!(f.has_visual(), "Wellenform braucht Daten der Ausgabe");
    let wi = idx(&f, "W");
    assert!(step(&mut f, Some(&sine(1000.0, 1.0, 0, FFT_SIZE)), false));
    let shape = f.wave_frame(wi).expect("Wellenform").clone();
    assert_eq!(shape.len(), 100);
    assert_eq!(shape.iter().map(|c| c.0).min(), Some(1));
    assert_eq!(shape.iter().map(|c| c.1).max(), Some(48));
    assert!(f.visual_active());
    let s = draw(&f, size);
    let x = shape.iter().position(|c| c.0 == 1).unwrap() as i32;
    assert_eq!(at(&s, x, 1), RED);
    assert_eq!(at(&s, x, 0), GRAY);
    // Stille: nur die Mittellinie
    assert!(step(&mut f, Some(&vec![[0.0; 2]; FFT_SIZE]), false));
    assert!(f.wave_frame(wi).unwrap().iter().all(|&c| c == (25, 25)));
    assert!(!f.visual_active());
    let s = draw(&f, size);
    assert!((0..100).all(|x| at(&s, x, 25) == RED && at(&s, x, 24) == GRAY));
    // Pause (keine neuen Daten): ebenso
    step(&mut f, None, false);
    assert!(f.wave_frame(wi).unwrap().iter().all(|&c| c == (25, 25)));
    // gestoppt: leer
    assert!(step(&mut f, None, true));
    assert!(f.wave_frame(wi).is_none());
    let s = draw(&f, size);
    assert!((0..100).all(|x| (0..50).all(|y| at(&s, x, y) == GRAY)));
}

/// Wellenform-Regel direkt: linker/rechter Kanal, Spaltenzahl, Höhe 1.
#[test]
fn wave_shape_channels() {
    let frames: Vec<[f32; 2]> = (0..FFT_SIZE).map(|_| [1.0, -1.0]).collect();
    // nur links +1 → Zeile ⌈4,5 − 4⌉ = 1, rechts −1 → ⌊8,5⌋ = 8 (zur Mitte gerundet)
    assert!(wave_shape(&frames, Source::Left, 10, 10)
        .iter()
        .all(|&c| c == (1, 1)));
    assert!(wave_shape(&frames, Source::Right, 10, 10)
        .iter()
        .all(|&c| c == (8, 8)));
    assert!(wave_shape(&frames, Source::Common, 10, 10)
        .iter()
        .all(|&c| c == (5, 5)));
    assert_eq!(flat_wave(3, 1), vec![(0, 0); 3]);
    assert_eq!(wave_shape(&[], Source::Common, 4, 50), vec![(25, 25); 4]);
}

/// Eingebaute Visualisierung (V4): Klick schaltet aus → Spektrum → Oszilloskop → aus.
#[test]
fn visual_display_cycles_modes() {
    let (mut f, size) = wave_form();
    let vi = idx(&f, "V");
    let tone = sine(1000.0, 0.5, 0, FFT_SIZE);
    let click = |f: &mut Form| {
        let r = f.pointer_down(50, 60, MouseButton::Left);
        f.pointer_up(50, 60, MouseButton::Left);
        r.visual_mode
    };
    assert_eq!(click(&mut f), Some(VisualMode::Spectrum));
    assert_eq!(f.visual_mode(), VisualMode::Spectrum);
    // Spektrum: schwarze Fläche, Säulen im Farbverlauf von unten
    step(&mut f, Some(&tone), false);
    let h = f.visual_display_heights(vi).expect("Spektrum");
    assert_eq!(h.len(), 25);
    assert!(h.iter().any(|&v| v > 0), "{h:?}");
    let s = draw(&f, size);
    assert_eq!(at(&s, 0, 50), px(0, 0, 0));
    let c = h.iter().position(|&v| v > 2).unwrap() as i32;
    let bottom = at(&s, 4 * c + 1, 69);
    assert_ne!(bottom, px(0, 0, 0));
    assert_ne!(bottom, GRAY);
    // gestoppt: sofort leer
    step(&mut f, None, true);
    assert!(f
        .visual_display_heights(vi)
        .unwrap()
        .iter()
        .all(|&v| v == 0));
    // Oszilloskop
    assert_eq!(click(&mut f), Some(VisualMode::Scope));
    step(&mut f, Some(&tone), false);
    let shape = f.wave_frame(vi).expect("Oszilloskop").clone();
    assert_eq!(shape.len(), 100);
    assert!(shape.iter().any(|&(a, b)| b > a));
    let s = draw(&f, size);
    let x = shape.iter().position(|&(a, b)| b > a).unwrap() as i32;
    assert_eq!(at(&s, x, 50 + shape[x as usize].0), {
        let c = VIS_HIGH;
        px((c >> 16) as u8, (c >> 8) as u8, c as u8)
    });
    // aus: wieder nur `Skin` unten
    assert_eq!(click(&mut f), Some(VisualMode::Off));
    step(&mut f, Some(&tone), false);
    let s = draw(&f, size);
    assert!((0..100).all(|x| (50..70).all(|y| at(&s, x, y) == GRAY)));
    assert!(f.wave_frame(vi).is_none());
}

/// Equalizer-Werte: Reglerposition p = (v + 15) / 30.
fn eq_state(bands: f64, preamp: f64) -> RestState {
    let mut r = RestState::default();
    for k in 1..=18 {
        r.set_slider("prvEqualizer", &format!("Band{k}"), (bands + 15.0) / 30.0);
    }
    r.set_slider("prvEqualizer", "Preamp", (preamp + 15.0) / 30.0);
    r
}

fn equalizer() -> Form {
    let c = control(
        "EqualizerDisplay",
        "Eq",
        (0, 0, 225, 21),
        vec![
            prop("Skin", "EqBg"),
            color("ColorCurve", 0xFFFF_0000),
            color("ColorPreamp", 0xFF00_00FF),
        ],
        Some(("prvEqualizer", "Curve")),
    );
    load(
        vec![c],
        vec![frames("EqBg", 225, 21, 1, |_, _, _| GRAY)],
        (225, 21),
    )
}

/// Testfall 7: 225×21, alle Bänder +6 → Kurve bei y 6; Band i bei x 2 + 12,5 i.
#[test]
fn equalizer_curve_all_plus_six() {
    let mut f = equalizer();
    f.set_pin_source(Arc::new(eq_state(6.0, 0.0)));
    let s = draw(&f, (225, 21));
    for x in 2..225 {
        assert_eq!(at(&s, x, 6), RED, "Kurve bei x {x}");
    }
    // Vorverstärkung 0: gestrichelt auf der Mittellinie, 3 an, 1 aus
    assert_eq!(at(&s, 0, 10), BLUE);
    assert_eq!(at(&s, 2, 10), BLUE);
    assert_eq!(at(&s, 3, 10), GRAY);
    assert_eq!(at(&s, 4, 10), BLUE);
    // Bandpunkte und Sprung
    let mut b = [0.0; 18];
    for (k, v) in b.iter_mut().enumerate().take(15) {
        *v = (k + 1) as f64; // 1 … 15 dB, Band 14 (x 177) +15
    }
    b[15] = -1.0;
    let ys = equalizer_curve(225, 21, &b);
    assert_eq!(ys[2], 9, "Band 0 bei x 2");
    assert_eq!(ys[177], 1, "+15 begrenzt auf 1");
    assert_eq!(ys[190], 11, "−1 dB");
    // Ruhezustand: alles auf der Mittellinie
    assert!(equalizer_curve(225, 21, &[0.0; 18])
        .iter()
        .all(|&y| y == 10));
    assert_eq!(preamp_line(21, 0.0), 10);
    assert_eq!(preamp_line(21, 12.0), 17);
    // ohne Werte (Ruhezustand der Engine): Mittellinie
    let f = equalizer();
    assert_eq!(f.equalizer_values(), ([0.0; 18], 0.0));
}

/// Balance-Regler nach `skin-layout.md` v0.22 §7.16: `Skin` 121×12 mit 2 Einzelbildern,
/// Einzelbild 0 nur links der Mitte orange (x ≤ 60), Einzelbild 1 nur rechts (x ≥ 60), sonst
/// durchsichtig; Schieber 9×12 rot.
fn balance_images() -> Vec<Resource> {
    vec![
        frames("Track", 121, 12, 2, |k, x, _| match (k, x) {
            (0, 0..=60) | (1, 60..) => ORANGE,
            _ => [0; 4],
        }),
        frames("Thumb", 9, 12, 1, |_, _, _| RED),
    ]
}

/// Orange Spalten in Zeile `y`.
fn orange_columns(s: &Surface, y: i32, w: i32) -> Vec<i32> {
    (0..w).filter(|&x| at(s, x, y) == ORANGE).collect()
}

/// Testfall 8 mit v0.22: keine Bahn; −50 → Ausschnitt aus Einzelbild 0 von der Schiebermitte
/// (32) bis x 60, +50 → aus Einzelbild 1 von x 60 bis vor die Schiebermitte (88), 0 → nichts.
#[test]
fn balance_progress_from_middle() {
    let slider = control(
        "Slider",
        "Bal",
        (0, 0, 121, 12),
        vec![prop("Skin", "Track"), prop("SkinThumb", "Thumb")],
        Some(("prvBalance", "Action")),
    );
    let mut f = load(vec![slider.clone()], balance_images(), (121, 12));
    // −50: Schieber 28…36 deckt 32…36
    let mut r = RestState::default();
    r.set_slider("prvBalance", "Action", 0.25);
    f.set_pin_source(Arc::new(r));
    let s = draw(&f, (121, 12));
    assert_eq!(at(&s, 28, 6), RED, "Schieber links bei 28");
    assert_eq!(orange_columns(&s, 6, 121), (37..=60).collect::<Vec<_>>());
    assert_eq!(at(&s, 0, 6), [0; 4], "keine Bahn aus Einzelbild 0");
    // +50: Schieber 84…92
    let mut r = RestState::default();
    r.set_slider("prvBalance", "Action", 0.75);
    f.set_pin_source(Arc::new(r));
    let s = draw(&f, (121, 12));
    assert_eq!(at(&s, 84, 6), RED, "Schieber rechts bei 84");
    assert_eq!(orange_columns(&s, 6, 121), (60..=83).collect::<Vec<_>>());
    // Mitte: nichts außer dem Schieber
    let f = load(vec![slider], balance_images(), (121, 12));
    let s = draw(&f, (121, 12));
    assert!(orange_columns(&s, 6, 121).is_empty());
    assert_eq!(at(&s, 56, 6), RED);
    assert_eq!(at(&s, 10, 6), [0; 4]);
}

/// U5b: Ruhebild wie `skin-render` (ACS5-Datei schreiben, lesen, umwandeln, laden, ohne
/// Zustand = Ruhezustand nach `skin-data-providers.md` §10): ein `Slider` an `prvBalance`
/// (121 breit, Schieber 9, `ProgressFillingMode` `pfmReplace`, als Formular allein und
/// eingebettet in einen Dock-Bereich; Einzelbilder wie [`balance_images`]) zeigt bei Balance 0
/// weder Bahn noch Fortschritt, auch wenn der Regler zugleich andere Verknüpfungen hat; ein
/// gleicher Regler an `prvVolume` zeichnet Einzelbild 0 als Bahn (links orange).
#[test]
fn balance_rest_image_without_progress() {
    use jam_skin_format::migrate::migrate_skin;
    use jam_skin_format::{read_skin, write_acs5};

    let slider = |name: &str, y: i32, link: Element| {
        let mut c = control(
            "Slider",
            name,
            (0, y, 121, 12),
            vec![
                prop("Skin", "Track"),
                prop("SkinThumb", "Thumb"),
                prop("ProgressFillingMode", "pfmReplace"),
            ],
            None,
        );
        c.children[0].children.push(
            Element::new("property")
                .attr("name", "Bindings")
                .child(link),
        );
        c
    };
    let link = |src: &str, pin: Option<&str>, target: Option<&str>| {
        let mut l = Element::new("link").attr("Source", src);
        if let Some(p) = pin {
            l = l.attr("SourcePin", p);
        }
        if let Some(t) = target {
            l = l.attr("TargetPin", t);
        }
        l
    };
    let controls = vec![
        slider("Bal", 0, link("prvBalance", Some("Action"), Some("Action"))),
        {
            // zweite Verknüpfung (Hinweis an `Progress`) vor der Aktion
            let mut b = slider(
                "Bal2",
                12,
                link("prvBalance", Some("Progress"), Some("Hint")),
            );
            b.children[0]
                .children
                .last_mut()
                .unwrap()
                .children
                .push(link("prvBalance", Some("Action"), Some("Action")));
            b
        },
        slider("Vol", 24, link("prvVolume", Some("Action"), Some("Action"))),
    ];
    let mut c = Element::new("controls");
    c.children = controls;
    let eq = Element::new("layout").child(
        Element::new("items").child(
            Element::new("item")
                .attr("class", "LayoutContainer")
                .attr("name", "Root")
                .child(Element::new("properties").child(prop("Alignment", "laClient")))
                .child(c),
        ),
    );
    // Hauptformular bettet das Equalizer-Formular ein
    let main = Element::new("layout").child(
        Element::new("items").child(
            Element::new("item")
                .attr("class", "LayoutDockSite")
                .attr("name", "Site")
                .child(
                    Element::new("properties")
                        .child(prop("Alignment", "laClient"))
                        .child(
                            Element::new("property")
                                .attr("name", "AllowedForms")
                                .attr("value", "Eq")
                                .attr("default", "Eq")
                                .child(Element::new("form").attr("name", "Eq")),
                        ),
                ),
        ),
    );
    let schema = Element::new("skin").child(
        Element::new("forms")
            .child(Element::new("form").attr("name", "Main"))
            .child(Element::new("form").attr("name", "Eq")),
    );
    let mut skin = Skin::new(None);
    for (name, d) in [("Schema", schema), ("Main", main), ("Eq", eq)] {
        skin.resources.push(Resource {
            kind: ResourceKind::Layout,
            name: name.into(),
            data: write_sxml(&d).unwrap(),
        });
    }
    skin.resources.extend(balance_images());
    let file = write_acs5(&skin, &[5u8; 16]).unwrap().data;
    let skin = migrate_skin(&read_skin(&file).unwrap().skin).unwrap().skin;
    let size = (121, 36);
    for form in ["Eq", "Main"] {
        let mut f = Form::load(&skin, form).unwrap();
        f.layout(size);
        let s = draw(&f, size);
        for (row, name) in [(6, "Bal"), (18, "Bal2")] {
            assert_eq!(at(&s, 56, row), RED, "{form}/{name}: Schieber in der Mitte");
            assert!(
                orange_columns(&s, row, 121).is_empty(),
                "{form}/{name}: Bahn oder Fortschritt bei Balance 0"
            );
        }
        // Gegenprobe: Lautstärke 0,8 füllt von links
        assert_eq!(at(&s, 0, 30), ORANGE, "{form}: prvVolume mit Bahn");
    }
}

/// V3 (Vorschlag, Rückfrage 205): `Gauge` an `prvVisual.LevelL`/`LevelR`. Ruhe: Einzelbild 0;
/// waagerecht: Einzelbild 1 links über ⌊p · W⌋; `gkSequence`: Einzelbild round(p · (n − 1)).
#[test]
fn gauge_levels() {
    use jam_skin_engine::{peak_levels, LEVEL_FALL};
    assert_eq!(
        peak_levels(&[[0.9, 0.9], [-0.25, 0.1], [0.2, -0.5]], 2),
        [0.25, 0.5]
    );
    assert_eq!(peak_levels(&[[1.5, -2.0]], 4), [1.0, 1.0]);
    let bar = frames("G", 20, 4, 2, |k, _, _| if k == 0 { GRAY } else { GREEN });
    let seq = frames("S", 10, 4, 3, |k, _, _| [RED, GREEN, BLUE][k as usize]);
    let mut f = load(
        vec![
            control(
                "Gauge",
                "GL",
                (0, 0, 20, 4),
                vec![prop("Skin", "G"), prop("Kind", "gkHorizontalI")],
                Some(("prvVisual", "LevelL")),
            ),
            control(
                "Gauge",
                "GR",
                (0, 10, 10, 4),
                vec![prop("Skin", "S"), prop("Kind", "gkSequence")],
                Some(("prvVisual", "LevelR")),
            ),
        ],
        vec![bar, seq],
        (40, 20),
    );
    assert!(f.has_level_gauge() && f.has_visual() && !f.has_spectrum());
    let s = draw(&f, (40, 20));
    assert_eq!((at(&s, 0, 1), at(&s, 19, 1)), (GRAY, GRAY), "Ruhe");
    assert_eq!(at(&s, 5, 11), RED);
    let loud = vec![[0.5f32, 1.0]; 4000];
    let input = VisualInput {
        frames: Some(&loud),
        sample_rate: RATE,
        stopped: false,
    };
    assert!(f.visual_step(&input));
    assert_eq!(f.levels(), [0.5, 1.0]);
    let s = draw(&f, (40, 20));
    assert_eq!((at(&s, 9, 1), at(&s, 10, 1)), (GREEN, GRAY));
    assert_eq!(at(&s, 5, 11), BLUE);
    assert!(f.visual_active());
    // leiser: fällt um höchstens LEVEL_FALL je Bild
    let quiet = vec![[0.0f32, 0.0]; 4000];
    f.visual_step(&VisualInput {
        frames: Some(&quiet),
        ..input
    });
    let l = f.levels();
    assert!((l[0] - (0.5 - LEVEL_FALL)).abs() < 1e-6 && (l[1] - (1.0 - LEVEL_FALL)).abs() < 1e-6);
    // gestoppt: sofort Ruhe
    f.visual_step(&VisualInput {
        frames: None,
        sample_rate: 0,
        stopped: true,
    });
    assert_eq!(f.levels(), [0.0, 0.0]);
    assert!(!f.visual_active());
}

/// V3: Ruhezustand der Fensterformulare (`skin-render InfoBoxWindow`): das Formular sieht
/// sich selbst sichtbar (`InfoBoxWindow.Visible` = 1), andere Formulare nicht.
#[test]
fn window_forms_see_themselves_visible() {
    use jam_skin_engine::{rest_for_form, ExprValue, PinSource};
    let r = rest_for_form("InfoBoxWindow");
    assert_eq!(
        r.form_pin("InfoBoxWindow", "Visible"),
        Some(ExprValue::Int(1))
    );
    assert_eq!(
        r.form_pin("EqualizerFrame", "Visible"),
        Some(ExprValue::Int(0))
    );
    let main = rest_for_form("AIMPMainForm");
    assert_eq!(
        main.form_pin("InfoBoxWindow", "Visible"),
        Some(ExprValue::Int(0))
    );
    // Formular „InfoBoxWindow“: Bindung `InfoBoxWindow.Visible` → Sichtbarkeit eines Objekts
    let mut c = Element::new("controls");
    let mut shown = control(
        "Button",
        "Only",
        (0, 0, 8, 8),
        vec![prop("Skin", "B")],
        None,
    );
    if let Some(p) = shown.children.first_mut() {
        p.children.push(
            Element::new("property").attr("name", "Bindings").child(
                Element::new("link")
                    .attr("Source", "InfoBoxWindow")
                    .attr("SourcePin", "Visible")
                    .attr("TargetPin", "Visibility"),
            ),
        );
    }
    c.children.push(shown);
    let root = Element::new("item")
        .attr("class", "LayoutContainer")
        .attr("name", "Root")
        .child(Element::new("properties").child(prop("Alignment", "laClient")))
        .child(c);
    let doc = Element::new("layout").child(Element::new("items").child(root));
    let schema = Element::new("skin")
        .child(Element::new("forms").child(Element::new("form").attr("name", "InfoBoxWindow")));
    let mut s = Skin::new(None);
    for (name, d) in [("Schema", schema), ("InfoBoxWindow", doc)] {
        s.resources.push(Resource {
            kind: ResourceKind::Layout,
            name: name.into(),
            data: write_sxml(&d).unwrap(),
        });
    }
    s.resources.push(frames("B", 8, 8, 1, |_, _, _| RED));
    let mut f = Form::load(&s, "InfoBoxWindow").unwrap();
    f.layout((20, 20));
    let sf = draw(&f, (20, 20));
    assert_eq!(at(&sf, 3, 3), RED, "Objekt sichtbar im Ruhebild");
    // ein anderer Ruhezustand ohne das Formular blendet es aus
    f.set_pin_source(Arc::new(RestState::default()));
    f.layout((20, 20));
    let sf = draw(&f, (20, 20));
    assert_ne!(at(&sf, 3, 3), RED);
}
