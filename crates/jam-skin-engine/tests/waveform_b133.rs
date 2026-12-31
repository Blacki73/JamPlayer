//! BUG-133 (`skin-kompatibilitaet.md` K10): Charm zeigt beim Abspielen die Wellenform-Leiste
//! (`mwSeekBarWaveform`, graue Fläche mit orangem Fortschritt). Übergang ohne Wellenform-Daten
//! [UNBESTÄTIGT]: `SeekBar` mit Binding auf `Waveform` zeichnet bei geladenem Titel die Fläche in
//! `Waveform.Color` und den Fortschritt ⌊p · W⌋ in `Waveform.ColorProgress`. Eigener Muster-Skin.

use std::sync::Arc;

use jam_render::Surface;
use jam_skin_engine::{Form, PlayStatus, PlaybackState, TrackData};
use jam_skin_format::xml::{write_sxml, Element};
use jam_skin_format::{Resource, ResourceKind, Skin};

fn prop(name: &str, value: &str) -> Element {
    Element::new("property")
        .attr("name", name)
        .attr("value", value)
}

fn colour(name: &str, argb: u32) -> Element {
    Element::new("property")
        .attr("name", name)
        .child(prop("Value", &argb.to_string()))
}

fn link(source: &str, pin: &str, target: &str) -> Element {
    Element::new("link")
        .attr("Source", source)
        .attr("SourcePin", pin)
        .attr("TargetPin", target)
}

/// `nested`: Farben als Gruppe `Waveform` mit Unterelementen, sonst flach
/// (`Waveform.Color.Value`).
fn skin(nested: bool) -> Skin {
    let mut props = Element::new("properties")
        .child(
            Element::new("property")
                .attr("name", "PlaceInfo")
                .attr("anchors", "1,1,0,0")
                .attr("margins", "0,0,0,0")
                .attr("Size", "200,35"),
        )
        .child(
            Element::new("property")
                .attr("name", "Bindings")
                .child(link("prvPlayerState", "Action", "Action"))
                .child(link("prvPlayingFileInfo", "Waveform", "Waveform")),
        );
    if nested {
        props = props.child(
            Element::new("property")
                .attr("name", "Waveform")
                .child(colour("Color", 0xFF80_8080))
                .child(colour("ColorProgress", 0xFFFF_8000)),
        );
    } else {
        props = props
            .child(prop("Waveform.Color.Value", &0xFF80_8080u32.to_string()))
            .child(prop(
                "Waveform.ColorProgress.Value",
                &0xFFFF_8000u32.to_string(),
            ));
    }
    let seek = Element::new("control")
        .attr("class", "SeekBar")
        .attr("name", "mwSeekBarWaveform")
        .child(props);
    let doc = Element::new("layout")
        .child(
            Element::new("items").child(
                Element::new("item")
                    .attr("class", "LayoutContainer")
                    .attr("name", "Root")
                    .child(Element::new("properties").child(prop("Alignment", "laClient"))),
            ),
        )
        .child(Element::new("controls").child(seek));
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
    s
}

fn state(status: PlayStatus) -> Arc<jam_skin_engine::RestState> {
    let st = PlaybackState {
        status,
        position_ms: 25_000,
        track: Some(TrackData {
            path: "/own/audio/01 First.wav".into(),
            duration_ms: 100_000,
            sample_rate: 44_100,
            channels: 2,
            ..TrackData::default()
        }),
        ..PlaybackState::default()
    };
    Arc::new(st.pin_source())
}

/// BGRA an (x, y).
fn px(s: &Surface, x: i32, y: i32) -> [u8; 4] {
    s.pixel(x, y).unwrap()
}

#[test]
fn waveform_seekbar_area_with_progress() {
    const GREY: [u8; 4] = [0x80, 0x80, 0x80, 0xFF];
    const ORANGE: [u8; 4] = [0x00, 0x80, 0xFF, 0xFF];
    for nested in [true, false] {
        let mut f = Form::load(&skin(nested), "Main").unwrap();
        f.set_pin_source(state(PlayStatus::Playing));
        f.layout((200, 35));
        let k = f
            .nodes()
            .iter()
            .position(|n| n.name.as_deref() == Some("mwSeekBarWaveform"))
            .unwrap();
        assert!(f.seek_waveform_mode(k));
        assert_eq!(f.group_color(k, "Waveform", "Color"), Some(0xFF80_8080));
        let mut s = Surface::new(200, 35).unwrap();
        f.render(&mut s);
        // 25 % von 200 = 50 Pixel Fortschritt, über die ganze Höhe 35
        assert_eq!(px(&s, 0, 0), ORANGE, "nested {nested}");
        assert_eq!(px(&s, 49, 34), ORANGE);
        assert_eq!(px(&s, 50, 0), GREY);
        assert_eq!(px(&s, 199, 34), GREY);
        // gestoppt: keine Fläche (Ruhezustand wie bisher)
        f.set_pin_source(Arc::new(PlaybackState::default().pin_source()));
        f.layout((200, 35));
        assert!(!f.seek_waveform_mode(k));
        let mut s = Surface::new(200, 35).unwrap();
        f.render(&mut s);
        assert_eq!(px(&s, 100, 17), [0, 0, 0, 0]);
    }
}
