//! Testversion 0.4, Schritt V5 (Antwort 212): Bildlaufleiste eines `LayoutScrollView` nur,
//! wenn der Inhalt höher als die Ansicht ist. Aufbau wie in der Antwort beschrieben, Skin
//! synthetisch: Liedtext in `Area` (`LayoutScrollView`, `laClient`), daneben `Bar`
//! (`LayoutContainer`, `laRight`, `SizeMinimal` 10,0) mit der `ScrollBar`; `Area.ScrollBarVert`
//! an `Bar.Visibility` und an `SB.Action`.

use std::path::Path;
use std::sync::Arc;

use jam_skin_engine::{Form, PlayStatus, PlaybackState, TrackData};
use jam_skin_format::xml::{write_sxml, Element};
use jam_skin_format::{Resource, ResourceKind, Skin};

const TAHOMA: &str = "/usr/share/wine/fonts/tahoma.ttf";

fn prop(name: &str, value: &str) -> Element {
    Element::new("property")
        .attr("name", name)
        .attr("value", value)
}

fn link(source: &str, pin: &str, target: &str) -> Element {
    Element::new("property").attr("name", "Bindings").child(
        Element::new("link")
            .attr("Source", source)
            .attr("SourcePin", pin)
            .attr("TargetPin", target),
    )
}

fn item(class: &str, name: &str, props: Vec<Element>, children: Vec<Element>) -> Element {
    let mut p = Element::new("properties");
    p.children = props;
    let mut e = Element::new("item")
        .attr("class", class)
        .attr("name", name)
        .child(p);
    e.children.extend(children);
    e
}

fn control(class: &str, name: &str, size: (i32, i32), props: Vec<Element>) -> Element {
    let mut p = Element::new("properties").child(
        Element::new("property")
            .attr("name", "PlaceInfo")
            .attr("anchors", "1,1,0,0")
            .attr("margins", "0,0,0,0")
            .attr("Size", format!("{},{}", size.0, size.1)),
    );
    p.children.extend(props);
    Element::new("control")
        .attr("class", class)
        .attr("name", name)
        .child(p)
}

fn skin() -> Skin {
    let font = Element::new("property")
        .attr("name", "Font")
        .child(prop("Name", "Tahoma"))
        .child(prop("Height", "-11"))
        .child(prop("Color", "-1"));
    let text = control(
        "TextDisplay",
        "T",
        (140, 14),
        vec![
            font,
            link("prvPlayingFileInfo", "LiveLyrics", "DisplayValue"),
        ],
    );
    let bar = item(
        "LayoutContainer",
        "Bar",
        vec![
            prop("Alignment", "laRight"),
            prop("SizeMinimal", "10,0"),
            link("Area", "ScrollBarVert", "Visibility"),
        ],
        vec![Element::new("controls").child(control(
            "ScrollBar",
            "SB",
            (10, 40),
            vec![link("Area", "ScrollBarVert", "Action")],
        ))],
    );
    let area = item(
        "LayoutScrollView",
        "Area",
        vec![prop("Alignment", "laClient")],
        vec![Element::new("controls").child(text)],
    );
    let root = item(
        "LayoutContainer",
        "Root",
        vec![prop("Alignment", "laClient")],
        vec![Element::new("items").child(bar).child(area)],
    );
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
    s
}

fn form(lyrics: Option<&str>) -> Form {
    let st = PlaybackState {
        status: PlayStatus::Playing,
        track: Some(TrackData {
            path: "/own/audio/01 Song.wav".into(),
            title: Some("Song".into()),
            ..TrackData::default()
        }),
        lyrics: lyrics.map(str::to_owned),
        ..PlaybackState::default()
    };
    let mut f = Form::load(&skin(), "Main").unwrap();
    f.set_pin_source(Arc::new(st.pin_source()));
    f.layout((150, 40));
    f
}

fn node(f: &Form, name: &str) -> usize {
    f.nodes()
        .iter()
        .position(|n| n.name.as_deref() == Some(name))
        .unwrap()
}

/// Ohne Liedtext: Leiste unsichtbar, die Ansicht nimmt die ganze Breite ein.
#[test]
fn no_lyrics_hides_bar() {
    let f = form(None);
    let (bar, area, sb) = (node(&f, "Bar"), node(&f, "Area"), node(&f, "SB"));
    assert!(!f.nodes()[bar].visible);
    assert_eq!(f.nodes()[area].rect.w, 150);
    assert_eq!(f.scroll_view_content_height(area), 0);
    // die Leiste selbst gilt ebenfalls als nicht nötig
    assert!(!f.nodes()[sb].visible);
}

/// Eine Zeile passt (40 hoch): unsichtbar; acht Zeilen passen nicht: sichtbar, 10 breit
/// rechts, die Ansicht 140 breit.
#[test]
fn long_lyrics_show_bar() {
    if !Path::new(TAHOMA).exists() {
        eprintln!("übersprungen: Tahoma fehlt (siehe Containerfile)");
        return;
    }
    let f = form(Some("La la la"));
    let area = node(&f, "Area");
    assert!(!f.nodes()[node(&f, "Bar")].visible);
    assert!(f.scroll_view_content_height(area) <= 40);
    let long = (1..=8).map(|k| format!("Zeile {k}")).collect::<Vec<_>>();
    let f = form(Some(&long.join("\n")));
    let (bar, area, sb) = (node(&f, "Bar"), node(&f, "Area"), node(&f, "SB"));
    assert!(f.scroll_view_content_height(area) > 40);
    assert!(f.nodes()[bar].visible);
    assert!(f.nodes()[sb].visible);
    assert_eq!(f.nodes()[bar].rect.x, 140);
    assert_eq!(f.nodes()[bar].rect.w, 10);
    assert_eq!(f.nodes()[area].rect.w, 140);
}
