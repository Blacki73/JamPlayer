//! BUG-128 (`skin-kompatibilitaet.md` K5, Charm): `FindObject('Theme:ContextMenu')` lieferte
//! nil („Zugriff auf nil (Set)“). `Theme:<Gruppe>` bezeichnet eine Eigenschaftsgruppe des
//! Schemas (`ContextMenu` = Abschnitt `menu`); Pfade mit Punkt setzen Untereigenschaften
//! (`CornerRadius.Value`, `Borders.All` = alle vier Ränder). Eigener Muster-Skin.

#[path = "common/pascal.rs"]
mod pascal;

use jam_skin_engine::script::Value;
use jam_skin_engine::Form;
use jam_skin_format::xml::{write_sxml, Element};
use jam_skin_format::{Resource, ResourceKind, Skin};

fn prop(name: &str, value: &str) -> Element {
    Element::new("property")
        .attr("name", name)
        .attr("value", value)
}

const SCRIPT: &str = "
procedure Execute(Sender, Arguments: TComponent);
var m: TObject;
begin
  m := FindObject('Theme:ContextMenu');
  m.Set('CornerRadius.Value', 0);
  m.Set('Borders.All', 1);
  FindObject('Lbl').Set('Template', VarToStr(m.Get('CornerRadius.Value')) + '/' +
    VarToStr(m.Get('Borders.Left')) + VarToStr(m.Get('Borders.Bottom')));
end;";

fn skin() -> Skin {
    let menu = Element::new("menu").child(prop("CornerRadius", "6"));
    let schema = Element::new("skin")
        .child(Element::new("properties").child(menu))
        .child(
            Element::new("providers").child(
                Element::new("provider")
                    .attr("name", "Theme")
                    .attr("class", "ScriptableEventHandler")
                    .child(Element::new("properties").child(prop("Script", "sTheme"))),
            ),
        )
        .child(Element::new("forms").child(Element::new("form").attr("name", "Main")));
    let label = Element::new("control")
        .attr("class", "TextDisplay")
        .attr("name", "Lbl")
        .child(
            Element::new("properties").child(
                Element::new("property")
                    .attr("name", "PlaceInfo")
                    .attr("anchors", "1,1,0,0")
                    .attr("margins", "0,0,0,0")
                    .attr("Size", "10,10"),
            ),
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
        .child(Element::new("controls").child(label));
    let mut s = Skin::new(None);
    for (name, d) in [("Schema", schema), ("Main", doc)] {
        s.resources.push(Resource {
            kind: ResourceKind::Layout,
            name: name.into(),
            data: write_sxml(&d).unwrap(),
        });
    }
    s.resources.push(Resource {
        kind: ResourceKind::Script,
        name: "sTheme".into(),
        data: pascal::fsxml(SCRIPT),
    });
    s
}

#[test]
fn theme_context_menu_object_sets_menu_style() {
    let mut f = Form::load(&skin(), "Main").unwrap();
    f.layout((40, 40));
    assert_eq!(f.menu_look().corner_radius, 6);
    f.run_event_handler("Theme", Value::Nil, Value::Nil)
        .unwrap();
    assert!(f.take_script_errors().is_empty(), "keine Laufzeitfehler");
    assert_eq!(f.menu_look().corner_radius, 0, "CornerRadius.Value gesetzt");
    let tpl = f
        .find("Lbl")
        .unwrap()
        .properties
        .iter()
        .find(|p| p.get_attr("name") == Some("Template"))
        .and_then(|p| p.get_attr("value"))
        .unwrap_or_default()
        .to_owned();
    assert_eq!(tpl, "0/11", "Get liest Wert und Ränder (Borders.All = 1)");
}
