//! BUG-134 (M5, Prüfliste 0.14.3 Runde 4): Ohne Cover (Radio, Podcast) sind `CoverArtDisplay`
//! und `Panel107` verborgen; die Bindung `VisualizationFrame.Visible` → `ContextMenu` steht aber
//! auch an den sichtbaren Panels `ROUNDED`/`CIRCLE` (80×80). Ein Rechtsklick dort – auch auf ein
//! Kind darüber – schaltet das Fenster um. Eigener Muster-Skin ohne Cover (Ruhezustand).

use std::sync::{Arc, Mutex};

use jam_skin_engine::{Form, MouseButton};
use jam_skin_format::xml::{write_sxml, Element};
use jam_skin_format::{Resource, ResourceKind, Skin};

#[derive(Debug, Default)]
struct Rec(Mutex<Vec<String>>);

impl jam_skin_engine::ActionHandler for Rec {
    fn execute(&self, name: &str) -> bool {
        self.0.lock().unwrap().push(name.to_owned());
        true
    }
}

fn prop(name: &str, value: &str) -> Element {
    Element::new("property")
        .attr("name", name)
        .attr("value", value)
}

fn place(x: i32, y: i32, w: i32, h: i32) -> Element {
    Element::new("property")
        .attr("name", "PlaceInfo")
        .attr("anchors", "1,1,0,0")
        .attr("margins", format!("{x},{y},0,0"))
        .attr("Size", format!("{w},{h}"))
}

fn link(source: &str, pin: &str, target: &str) -> Element {
    Element::new("link")
        .attr("Source", source)
        .attr("SourcePin", pin)
        .attr("TargetPin", target)
}

fn control(class: &str, name: &str, props: Vec<Element>, children: Vec<Element>) -> Element {
    let mut p = Element::new("properties");
    p.children = props;
    let mut e = Element::new("control")
        .attr("class", class)
        .attr("name", name)
        .child(p);
    if !children.is_empty() {
        let mut c = Element::new("controls");
        c.children = children;
        e.children.push(c);
    }
    e
}

fn skin() -> Skin {
    let toggle = || {
        Element::new("property")
            .attr("name", "Bindings")
            .child(link("VisualizationFrame", "Visible", "ContextMenu"))
    };
    // ohne Cover verborgen (wie M5 `CoverArtDisplay`/`Panel107`)
    let art = control(
        "CoverArtDisplay",
        "Art",
        vec![
            place(0, 0, 80, 80),
            Element::new("property")
                .attr("name", "Bindings")
                .child(link("prvPlayingFileInfo", "CoverArt", "Visibility"))
                .child(link("VisualizationFrame", "Visible", "ContextMenu")),
        ],
        vec![],
    );
    // sichtbares Kind über dem Panel ohne eigene Aktion (Rahmen/Glanz)
    let shine = control("Panel", "Shine", vec![place(10, 10, 60, 60)], vec![]);
    let rounded = control(
        "Panel",
        "ROUNDED",
        vec![place(0, 0, 80, 80), toggle()],
        vec![art, shine],
    );
    let circle = control(
        "Panel",
        "CIRCLE",
        vec![place(100, 0, 80, 80), toggle()],
        vec![],
    );
    let doc = Element::new("layout")
        .child(
            Element::new("items").child(
                Element::new("item")
                    .attr("class", "LayoutContainer")
                    .attr("name", "Root")
                    .child(Element::new("properties").child(prop("Alignment", "laClient"))),
            ),
        )
        .child(Element::new("controls").child(rounded).child(circle));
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

#[test]
fn right_click_on_panel_without_cover_toggles_visualization() {
    let mut f = Form::load(&skin(), "Main").unwrap();
    let rec = Arc::new(Rec::default());
    f.set_action_handler(rec.clone());
    f.layout((200, 100));
    assert!(!f.find("Art").unwrap().visible, "ohne Cover verborgen");
    for (x, y, what) in [
        (40, 40, "Kind Shine über ROUNDED"),
        (5, 5, "ROUNDED selbst"),
        (140, 40, "CIRCLE"),
    ] {
        rec.0.lock().unwrap().clear();
        let r = f.pointer_down(x, y, MouseButton::Right);
        f.pointer_up(x, y, MouseButton::Right);
        assert!(r.menu.is_none(), "{what}: kein Menü");
        assert_eq!(
            *rec.0.lock().unwrap(),
            vec!["VisualizationFrame.Visible".to_owned()],
            "{what}"
        );
    }
}
