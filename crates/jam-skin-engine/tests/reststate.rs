//! Ruhezustand eingebauter Quellen (`docs/spec/skin-data-providers.md` v0.4 §10),
//! `skin-layout.md` v0.6 §7.2 (Testfall 11) und v0.7 §7.7 (Testfall 12). Alle Daten synthetisch.

use std::sync::Arc;

use jam_skin_engine::{ExprValue, Form, RestState};
use jam_skin_format::xml::{write_sxml, Element};
use jam_skin_format::{Resource, ResourceKind, Skin};

fn prop(name: &str, value: &str) -> Element {
    Element::new("property")
        .attr("name", name)
        .attr("value", value)
}

/// Objekt 5×5 (`laTop`) mit einem Binding auf `Visibility`.
fn bound(name: &str, source: &str, pin: &str, expr: &str) -> Element {
    let mut link = Element::new("link")
        .attr("Source", source)
        .attr("SourcePin", pin)
        .attr("TargetPin", "Visibility");
    if !expr.is_empty() {
        link = link.attr("Expression", expr);
    }
    Element::new("item")
        .attr("class", "LayoutContainer")
        .attr("name", name)
        .child(
            Element::new("properties")
                .child(prop("SizeMinimal", "5,5"))
                .child(
                    Element::new("property")
                        .attr("name", "Bindings")
                        .child(link),
                ),
        )
}

fn form(children: Vec<Element>) -> Form {
    form_with(children, vec![])
}

fn form_with(children: Vec<Element>, extra: Vec<Resource>) -> Form {
    let mut items = Element::new("items");
    items.children = children;
    let root = Element::new("item")
        .attr("class", "LayoutContainer")
        .attr("name", "Root")
        .child(items);
    let layout = Element::new("layout").child(Element::new("items").child(root));
    let schema = Element::new("skin").child(
        Element::new("forms")
            .child(Element::new("form").attr("name", "Main"))
            .child(Element::new("form").attr("name", "Docked")),
    );
    let mut s = Skin::new(None);
    for (name, doc) in [("Schema", schema), ("Main", layout)] {
        s.resources.push(Resource {
            kind: ResourceKind::Layout,
            name: name.into(),
            data: write_sxml(&doc).unwrap(),
        });
    }
    s.resources.extend(extra);
    Form::load(&s, "Main").unwrap()
}

/// 1×2-Bild mit zwei Einzelbildern untereinander: oben rot, unten grün.
fn two_frames() -> Vec<u8> {
    use jam_skin_format::image::{
        write_aclimg32, Draw, DrawFlags, ImageFormat, Layout, Orientation, Pixels, SkinImage,
        StretchMode,
    };
    let data = vec![0, 0, 255, 255, 0, 255, 0, 255];
    let img = SkinImage {
        source: ImageFormat::Aclimg32,
        version: 1,
        pixels: Some(Pixels {
            format: Pixels::detect_format(&data),
            width: 1,
            height: 2,
            data,
            compressed: true,
        }),
        layout: Some(Layout {
            orientation: Orientation::Vertical,
            frame_count: 2,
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
    write_aclimg32(&img).unwrap()
}

/// Hintergrundobjekt 10×10 mit Textur und optional einem Binding auf `State`.
fn textured(name: &str, binding: Option<(&str, &str, &str)>, extra: &[(&str, &str)]) -> Element {
    let mut p = Element::new("properties")
        .child(prop("SizeMinimal", "10,10"))
        .child(prop("Texture", "TwoFrames"));
    for (k, v) in extra {
        p = p.child(prop(k, v));
    }
    if let Some((source, pin, expr)) = binding {
        let mut link = Element::new("link")
            .attr("Source", source)
            .attr("SourcePin", pin)
            .attr("TargetPin", "State");
        if !expr.is_empty() {
            link = link.attr("Expression", expr);
        }
        p = p.child(
            Element::new("property")
                .attr("name", "Bindings")
                .child(link),
        );
    }
    Element::new("item")
        .attr("class", "LayoutTexture")
        .attr("name", name)
        .child(p)
}

/// Testfall 12 (`skin-layout.md` v0.7 §7.7): Binding auf `State` wählt das Einzelbild.
#[test]
fn case12_state_binding_selects_frame() {
    let tex = Resource {
        kind: ResourceKind::Image,
        name: "TwoFrames".into(),
        data: two_frames(),
    };
    let rows = vec![
        textured("Bound", Some(("PlaylistFrameSite", "Visibility", "")), &[]),
        textured("Plain", None, &[]),
        // begrenzt auf 0 … Anzahl−1
        textured(
            "High",
            Some(("PlaylistFrameSite", "Visibility", "Value + 5")),
            &[],
        ),
        textured("Low", Some(("prvPlayerState", "State", "Value - 3")), &[]),
        // nicht angebotene Quelle: Einzelbild aus der Eigenschaft State bleibt
        textured(
            "Unknown",
            Some(("prvSleepTime", "Time", "")),
            &[("State", "1")],
        ),
    ];
    let mut f = form_with(rows, vec![tex]);
    let size = f.min_size();
    assert_eq!(size, (10, 50));
    f.layout(size);
    let mut s = jam_render::Surface::new(size.0, size.1).unwrap();
    f.render(&mut s);
    let red = Some([0, 0, 255, 255]);
    let green = Some([0, 255, 0, 255]);
    let at = |n: &str| {
        let r = f.find(n).unwrap().rect;
        s.pixel(r.x + 5, r.y + 5)
    };
    assert_eq!(at("Bound"), green);
    assert_eq!(at("Plain"), red);
    assert_eq!(at("High"), green);
    assert_eq!(at("Low"), red);
    assert_eq!(at("Unknown"), green);
    assert_eq!(f.find("Bound").unwrap().bound_frame, Some(1));
}

fn visible(f: &Form, n: &str) -> bool {
    f.find(n).unwrap_or_else(|| panic!("{n}")).visible
}

/// Testfall 11: prvPlayerState.State = 0, IsActive von Objekten = 0.
#[test]
fn case11_rest_state() {
    let mut f = form(vec![
        bound("Stopped", "prvPlayerState", "State", ""),
        bound("NotStopped", "prvPlayerState", "State", "NOT Value"),
        bound("X", "prvSleepTime", "Time", ""),
        bound("Hover", "X", "IsActive", ""),
    ]);
    assert!(!visible(&f, "Stopped"));
    assert!(visible(&f, "NotStopped"));
    assert!(!visible(&f, "Hover"));
    // Quelle ohne Eintrag: bleibt sichtbar (Übergangslösung), mit Warnung
    assert!(visible(&f, "X"));
    assert!(f.warnings().iter().any(|w| w.contains("prvSleepTime.Time")));
    assert!(!f.warnings().iter().any(|w| w.contains("prvPlayerState")));
    // auch nach dem Layout
    f.layout((20, 20));
    assert!(!visible(&f, "Stopped") && visible(&f, "NotStopped") && !visible(&f, "Hover"));
    assert_eq!(f.min_size(), (5, 10));
}

/// Weitere Einträge aus §10: Aktionen, Formular-Pins, Groß-/Kleinschreibung.
#[test]
fn rest_state_table() {
    let f = form(vec![
        bound("Repeat", "acPlayerRepeat", "State", "Value = 0"),
        bound("Radio", "acPlayerRadioCapture", "Action", ""),
        bound("Cover", "PRVPLAYINGFILEINFO", "coverart", ""),
        bound("Sched", "prvScheduler", "Time", "Value <> 0"),
        bound("Max", "Main", "Maximize", ""),
        bound("Active", "main", "Active", ""),
        // v0.4: eigenes Formular des Skins → Visible 0; „NOT Value“ → sichtbar
        bound("Docked", "Docked", "Visible", ""),
        bound("NotDocked", "Docked", "Visible", "NOT Value"),
        bound("ThisForm", "Main", "Visible", ""),
        // Standardformulare → 1, auch ohne Eintrag im Schema
        bound("MainForm", "AIMPMainForm", "Visible", ""),
        bound("Playlist", "playlistframe", "Visible", ""),
        bound("Site", "PlaylistFrameSite", "Visibility", ""),
        bound("NoSite", "PlaylistFrameSite", "Visibility", "NOT Value"),
        // Formular-Pin ohne Eintrag: nicht angeboten → sichtbar
        bound("Other", "Docked", "Foo", "Value = 1"),
    ]);
    assert!(visible(&f, "Repeat"));
    assert!(!visible(&f, "Radio"));
    assert!(!visible(&f, "Cover"));
    assert!(!visible(&f, "Sched"));
    assert!(!visible(&f, "Max"));
    assert!(visible(&f, "Active"));
    assert!(!visible(&f, "Docked"));
    assert!(visible(&f, "NotDocked"));
    assert!(!visible(&f, "ThisForm"));
    assert!(visible(&f, "MainForm"));
    assert!(visible(&f, "Playlist"));
    assert!(visible(&f, "Site"));
    assert!(!visible(&f, "NoSite"));
    assert!(visible(&f, "Other"));
}

/// Die Tabelle ist austauschbar (später echte Provider).
#[test]
fn pin_source_is_replaceable() {
    let mut f = form(vec![
        bound("Playing", "prvPlayerState", "State", "Value = 1"),
        bound("Hover", "Playing", "IsActive", ""),
    ]);
    assert!(!visible(&f, "Playing") && !visible(&f, "Hover"));
    let mut t = RestState::default();
    t.set_builtin("prvPlayerState", "State", ExprValue::Int(1));
    t.set_object_pin("IsActive", ExprValue::Int(1));
    f.set_pin_source(Arc::new(t));
    assert!(visible(&f, "Playing") && visible(&f, "Hover"));
    // leere Tabelle: nichts angeboten → Übergangslösung, sichtbar
    f.set_pin_source(Arc::new(RestState::empty()));
    assert!(visible(&f, "Playing"));
    assert!(f
        .warnings()
        .iter()
        .any(|w| w.contains("prvPlayerState.State")));
}

/// v0.13 §10: `prvPlayingFileInfo.WaveformEnabled` ruht auf 1 (Wellenform-Navigator an).
/// Wie in den Daten mit führendem Leerzeichen im Ausdruck.
#[test]
fn waveform_enabled_rests_at_one() {
    let mut f = form(vec![
        bound("Waveform", "prvPlayingFileInfo", "WaveformEnabled", ""),
        bound(
            "Classic",
            "prvPlayingFileInfo",
            "WaveformEnabled",
            " NOT Value",
        ),
    ]);
    assert!(visible(&f, "Waveform"));
    assert!(!visible(&f, "Classic"));
    assert!(!f.warnings().iter().any(|w| w.contains("WaveformEnabled")));
    f.layout((20, 20));
    assert!(visible(&f, "Waveform") && !visible(&f, "Classic"));
}
