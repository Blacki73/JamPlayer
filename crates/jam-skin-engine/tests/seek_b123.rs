//! BUG-123 (Nachtrag, M5-Hauptfenster): Die Fortschrittsleiste im Modus „Slider“ hängt an einer
//! Kette von Sichtbarkeiten: `TOP1` (`ThemeSettingLayout.Position <> 1`) ›
//! `LayoutSplitView3` (laBottom, 0,36) › `LayoutTabbedGroup7` (Seite 0 `sliderseek` mit
//! `seek.Position = 0`, Seite 1 Wellenform mit `seek.Position = 1`) › Panel `normalslider`
//! (`NOT acPlayerRadioCapture.Action`) › `SeekBar3` (`acPlayerStopAtEnd.Action`, PlaceInfo
//! `1,0,1,1` `63,19,63,10` 100×14). Bisher blieb `acPlayerStopAtEnd.Action` auch beim Abspielen
//! 0, die Leiste unsichtbar. Eigener Muster-Skin mit dieser Kette.

use std::sync::Arc;

use jam_skin_engine::{Form, PlayStatus, PlaybackState, TrackData};
use jam_skin_format::xml::{write_sxml, Element};
use jam_skin_format::{Resource, ResourceKind, Skin};

fn prop(name: &str, value: &str) -> Element {
    Element::new("property")
        .attr("name", name)
        .attr("value", value)
}

fn vis(source: &str, pin: &str, expr: &str) -> Element {
    Element::new("property").attr("name", "Bindings").child(
        Element::new("link")
            .attr("Source", source)
            .attr("SourcePin", pin)
            .attr("TargetPin", "Visibility")
            .attr("Expression", expr),
    )
}

fn item(
    class: &str,
    name: &str,
    props: Vec<Element>,
    items: Vec<Element>,
    controls: Vec<Element>,
) -> Element {
    let mut p = Element::new("properties");
    p.children = props;
    let mut e = Element::new("item")
        .attr("class", class)
        .attr("name", name)
        .child(p);
    if !items.is_empty() {
        let mut it = Element::new("items");
        it.children = items;
        e.children.push(it);
    }
    if !controls.is_empty() {
        let mut c = Element::new("controls");
        c.children = controls;
        e.children.push(c);
    }
    e
}

fn counter(name: &str, class: &str) -> Element {
    Element::new("provider")
        .attr("name", name)
        .attr("class", class)
        .child(Element::new("properties").child(prop("Module", "3")))
}

fn skin() -> Skin {
    let seekbar = Element::new("control")
        .attr("class", "SeekBar")
        .attr("name", "SeekBar3")
        .child(
            Element::new("properties")
                .child(
                    Element::new("property")
                        .attr("name", "PlaceInfo")
                        .attr("anchors", "1,0,1,1")
                        .attr("margins", "63,19,63,10")
                        .attr("Size", "100,14"),
                )
                .child(
                    Element::new("property")
                        .attr("name", "Bindings")
                        .child(
                            Element::new("link")
                                .attr("Source", "prvPlayerState")
                                .attr("SourcePin", "Action")
                                .attr("TargetPin", "Action"),
                        )
                        .child(
                            Element::new("link")
                                .attr("Source", "acPlayerStopAtEnd")
                                .attr("SourcePin", "Action")
                                .attr("TargetPin", "Visibility"),
                        ),
                ),
        );
    let normal = Element::new("control")
        .attr("class", "Panel")
        .attr("name", "normalslider")
        .child(
            Element::new("properties")
                .child(
                    Element::new("property")
                        .attr("name", "PlaceInfo")
                        .attr("anchors", "1,1,1,1")
                        .attr("margins", "0,0,0,0")
                        .attr("Size", "226,36"),
                )
                .child(vis("acPlayerRadioCapture", "Action", "NOT Value")),
        )
        .child(Element::new("controls").child(seekbar));
    let slider_page = item(
        "LayoutContainer",
        "sliderseek",
        vec![
            prop("Alignment", "laClient"),
            vis("seek", "Position", "Value = 0"),
        ],
        vec![],
        vec![normal],
    );
    let wave_page = item(
        "LayoutContainer",
        "waveseek",
        vec![
            prop("Alignment", "laClient"),
            vis("seek", "Position", "Value = 1"),
        ],
        vec![],
        vec![],
    );
    let tabbed = item(
        "LayoutTabbedGroup",
        "LayoutTabbedGroup7",
        vec![prop("Alignment", "laClient")],
        vec![slider_page, wave_page],
        vec![],
    );
    let split = item(
        "LayoutSplitView",
        "LayoutSplitView3",
        vec![
            prop("Alignment", "laBottom"),
            prop("SizeMinimal", "0,36"),
            prop("AlignmentLevel", "1"),
        ],
        vec![tabbed],
        vec![],
    );
    let top = item(
        "LayoutContainer",
        "TOP1",
        vec![
            prop("Alignment", "laClient"),
            vis("ThemeSettingLayout", "Position", "Value <> 1"),
        ],
        vec![split],
        vec![],
    );
    let doc = Element::new("layout").child(Element::new("items").child(top));
    let schema = Element::new("skin")
        .child(
            Element::new("providers")
                .child(counter("ThemeSettingLayout", "ScriptableOperatorCounter"))
                .child(counter("seek", "LogicalOperatorCounter")),
        )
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

fn state(status: PlayStatus, position_ms: u64) -> PlaybackState {
    let loaded = status != PlayStatus::Stopped;
    PlaybackState {
        status,
        position_ms,
        track: loaded.then(|| TrackData {
            path: "/own/audio/01 Song.wav".into(),
            title: Some("Song".into()),
            duration_ms: 95_000,
            ..TrackData::default()
        }),
        ..PlaybackState::default()
    }
}

#[test]
fn m5_seekbar_visible_and_moving_while_playing() {
    let mut f = Form::load(&skin(), "Main").unwrap();
    let k = f
        .nodes()
        .iter()
        .position(|n| n.name.as_deref() == Some("SeekBar3"))
        .unwrap();
    // gestoppt, ohne Titel: wie im Ruhezustand nicht sichtbar
    f.set_pin_source(Arc::new(state(PlayStatus::Stopped, 0).pin_source()));
    f.layout((226, 36));
    assert!(!f.nodes()[k].visible, "ohne Titel verborgen");
    // beim Abspielen sichtbar, die Position folgt
    f.set_pin_source(Arc::new(state(PlayStatus::Playing, 4_000).pin_source()));
    f.layout((226, 36));
    let n = &f.nodes()[k];
    assert!(n.visible, "beim Abspielen sichtbar");
    assert_eq!(
        (n.rect.x, n.rect.w, n.rect.h),
        (63, 100, 14),
        "{:?}",
        n.rect
    );
    let p1 = f.slider_position(k);
    f.set_pin_source(Arc::new(state(PlayStatus::Playing, 60_000).pin_source()));
    f.layout((226, 36));
    let p2 = f.slider_position(k);
    assert!(p1 > 0.0 && p2 > p1, "{p1} → {p2}");
    assert!((p2 - 60.0 / 95.0).abs() < 0.01, "{p2}");
}
