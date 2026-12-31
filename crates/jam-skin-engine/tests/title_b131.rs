//! BUG-131 (Antwort 561, M5-Infobereich): Titelzeile über `StringOperatorConcatenatorNotificator`
//! mit `TextFormat` an der Bindung (`prvPlayingFileInfo.FileInfo` → `Value1`,
//! `%IF(%Title,%Title,%FileName)`), Zeile 2 `%UserTemplate4`, Zeile 3 `%UserTemplate5` mit
//! `Layout` Marquee. Eigener Muster-Skin.

use std::sync::Arc;

use jam_skin_engine::{Form, PlayStatus, PlaybackState, TrackData};
use jam_skin_format::xml::{write_sxml, Element};
use jam_skin_format::{Resource, ResourceKind, Skin};

fn prop(name: &str, value: &str) -> Element {
    Element::new("property")
        .attr("name", name)
        .attr("value", value)
}

fn display(
    name: &str,
    w: i32,
    template: Option<&str>,
    link: Element,
    extra: Vec<Element>,
) -> Element {
    let mut p = Element::new("properties").child(
        Element::new("property")
            .attr("name", "PlaceInfo")
            .attr("anchors", "1,1,0,0")
            .attr("margins", "0,0,0,0")
            .attr("Size", format!("{w},16")),
    );
    if let Some(t) = template {
        p = p.child(prop("Template", t));
    }
    p.children.extend(extra);
    p = p.child(
        Element::new("property")
            .attr("name", "Bindings")
            .child(link),
    );
    Element::new("control")
        .attr("class", "TextDisplayEx")
        .attr("name", name)
        .child(p)
}

fn link(source: &str, pin: &str, target: &str) -> Element {
    Element::new("link")
        .attr("Source", source)
        .attr("SourcePin", pin)
        .attr("TargetPin", target)
}

fn skin() -> Skin {
    let notificator = Element::new("provider")
        .attr("name", "Notificator")
        .attr("class", "StringOperatorConcatenatorNotificator")
        .child(
            Element::new("properties")
                .child(prop("Expression", "%TextValue1"))
                .child(
                    Element::new("property").attr("name", "Bindings").child(
                        link("prvPlayingFileInfo", "FileInfo", "Value1")
                            .attr("TextFormat", "%IF(%Title,%Title,%FileName)"),
                    ),
                ),
        );
    let controls = Element::new("controls")
        .child(display(
            "Title",
            300,
            None,
            link("Notificator", "Result", "DisplayValue"),
            vec![],
        ))
        .child(display(
            "Line2",
            300,
            Some("%UserTemplate4"),
            link("prvPlayingFileInfo", "FileInfo", "DisplayValue"),
            vec![],
        ))
        .child(display(
            "Line3",
            40,
            Some("%UserTemplate5"),
            link("prvPlayingFileInfo", "FileInfo", "DisplayValue"),
            vec![prop("Layout", "Marquee")],
        ))
        .child(display(
            "Direct",
            300,
            None,
            link("prvPlayingFileInfo", "FileInfo", "DisplayValue")
                .attr("TextFormat", "%Artist / %Title"),
            vec![],
        ));
    let doc = Element::new("layout")
        .child(
            Element::new("items").child(
                Element::new("item")
                    .attr("class", "LayoutContainer")
                    .attr("name", "Root")
                    .child(Element::new("properties").child(prop("Alignment", "laClient"))),
            ),
        )
        .child(controls);
    let schema = Element::new("skin")
        .child(Element::new("providers").child(notificator))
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

fn pins(title: Option<&str>) -> Arc<jam_skin_engine::RestState> {
    let st = PlaybackState {
        status: PlayStatus::Playing,
        track: Some(TrackData {
            path: "/own/audio/01 First.wav".into(),
            title: title.map(str::to_owned),
            artist: Some("Jam Test Band".into()),
            album: Some("First Album".into()),
            duration_ms: 95_000,
            sample_rate: 44_100,
            channels: 2,
            bit_depth: Some(16),
            file_size: 16_000_000,
            ..TrackData::default()
        }),
        ..PlaybackState::default()
    };
    Arc::new(st.pin_source())
}

fn text(f: &Form, name: &str) -> String {
    let k = f
        .nodes()
        .iter()
        .position(|n| n.name.as_deref() == Some(name))
        .unwrap();
    f.text_of(k).unwrap_or_default()
}

#[test]
fn m5_title_lines() {
    let mut f = Form::load(&skin(), "Main").unwrap();
    f.set_pin_source(pins(Some("Song One")));
    f.layout((300, 80));
    assert_eq!(text(&f, "Title"), "Song One", "Notificator mit TextFormat");
    assert_eq!(
        text(&f, "Line2"),
        "Jam Test Band - First Album",
        "%UserTemplate4"
    );
    let l3 = text(&f, "Line3");
    assert!(l3.starts_with("WAV, 44 kHz, "), "%UserTemplate5: {l3}");
    assert!(l3.ends_with(", 16 bit, Stereo"), "{l3}");
    assert_eq!(
        text(&f, "Direct"),
        "Jam Test Band / Song One",
        "TextFormat am DisplayValue"
    );
    // ohne Titel: Dateiname
    f.set_pin_source(pins(None));
    f.layout((300, 80));
    assert_eq!(text(&f, "Title"), "01 First");
    // Marquee: zu breit für 40 Pixel → läuft (Laufschrift mit eigenem Text)
    f.set_running_time(Some(0));
    let k = f
        .nodes()
        .iter()
        .position(|n| n.name.as_deref() == Some("Line3"))
        .unwrap();
    assert_eq!(f.running_text(k).as_deref(), Some(l3.as_str()));
    assert!(f.has_running_text());
}
