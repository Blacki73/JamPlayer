//! BUG-112 (`skin-library.md` §3d): Farbschemata der Skins. Skins schalten Hell, Dunkel und
//! Auto per Skript (`FindResource(…).Set('ID', …)` zwischen `BeginUpdateResources` und
//! `EndUpdateResources`), gesteuert von einem Zähler des Skins (`ThemeController`) und
//! `AIMPMainForm.NightMode`. Jedes Formular (Hauptfenster mit eingebetteten Formularen,
//! Equalizer, Bibliothek, Infobox …) hat eigene Provider und ein eigenes Verzeichnis; hier
//! werden geänderte Zählerpositionen und Verzeichniseinträge an alle übrigen Formulare
//! weitergegeben, danach werden sie neu gezeichnet. Die Positionen der Zähler, die die
//! Bedienung setzt, merkt sich JamPlayer je Skin im Fensterzustand.

use std::collections::BTreeMap;

use jam_skin_engine::SharedChanges;

use super::FormWindow;

/// Zählerpositionen je Skin (Dateiname klein → Zähler → Position).
pub type SkinCounters = BTreeMap<String, BTreeMap<String, i64>>;

impl FormWindow {
    /// Geteilte Änderungen aller Formulare einsammeln und überall anwenden. Liefert, ob
    /// sich etwas geändert hat (neu zeichnen).
    pub(super) fn sync_shared(&mut self) -> bool {
        let mut all = self.form.take_shared_changes();
        if let Some(e) = self.eq.as_mut() {
            all.extend(e.form.take_shared_changes());
        }
        for p in self.forms.forms_mut() {
            all.extend(p.form.take_shared_changes());
        }
        if all.is_empty() {
            return false;
        }
        self.apply_shared(&all);
        if !all.resources.is_empty() {
            // Farbschema: auch die Farben des Filterdialogs (§3d)
            self.filter_set_look();
        }
        if !all.counters.is_empty() {
            if let Some(k) = self.skin_key() {
                let m = self.skin_counters.entry(k).or_default();
                for (n, v) in &all.counters {
                    m.insert(n.clone(), *v);
                }
            }
        }
        true
    }

    fn apply_shared(&mut self, c: &SharedChanges) {
        self.form.apply_shared_changes(c);
        if let Some(e) = self.eq.as_mut() {
            if e.form.apply_shared_changes(c) {
                e.generation += 1;
            }
        }
        for p in self.forms.forms_mut() {
            if p.form.apply_shared_changes(c) {
                p.generation += 1;
            }
        }
        if let Some(p) = self.pl.as_mut() {
            p.generation += 1;
        }
    }

    /// Gemerkte Zähler des geladenen Skins setzen (Start, Skinwechsel).
    pub(super) fn restore_skin_counters(&mut self) {
        let Some(m) = self.skin_key().and_then(|k| self.skin_counters.get(&k)) else {
            return;
        };
        let c = SharedChanges {
            counters: m.iter().map(|(n, v)| (n.clone(), *v)).collect(),
            resources: Vec::new(),
        };
        self.apply_shared(&c);
    }

    /// Gemerkte Zähler mit dem jetzigen Stand des geladenen Skins (zum Speichern).
    pub(super) fn skin_counters_now(&self) -> SkinCounters {
        let mut all = self.skin_counters.clone();
        if let Some(k) = self.skin_key() {
            let now = self.form.counter_positions();
            if !now.is_empty() {
                let m = all.entry(k).or_default();
                for (n, v) in now {
                    m.insert(n, v);
                }
            }
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::super::MAIN_FORM;
    use super::*;
    use jam_render::window::WindowContent;
    use jam_skin_format::script::{source, write_fsxml};
    use jam_skin_format::xml::{write_sxml, Element};
    use jam_skin_format::{Resource, ResourceKind, Skin};

    const LIGHT: u32 = 0xFFEE_DDCC;
    const DARK: u32 = 0xFF22_3344;
    const SCRIPT: &str = "
procedure Execute(var State: Integer);
var s: string;
begin
  if State = 1 then s := 'Dark' else s := 'Light';
  BeginUpdateResources;
  FindResource('Test.Color.Bg').Set('ID', 'Test.Color.Bg.' + s);
  EndUpdateResources;
end;";

    fn prop(name: &str, value: &str) -> Element {
        Element::new("property")
            .attr("name", name)
            .attr("value", value)
    }

    fn nested(name: &str, children: Vec<Element>) -> Element {
        let mut p = Element::new("property").attr("name", name);
        p.children = children;
        p
    }

    fn link(source: &str, pin: &str, target: &str) -> Element {
        Element::new("link")
            .attr("Source", source)
            .attr("SourcePin", pin)
            .attr("TargetPin", target)
    }

    fn provider(name: &str, class: &str, list: &[(&str, &str)], inputs: Vec<Element>) -> Element {
        let mut p = Element::new("properties");
        p.children = list.iter().map(|(n, v)| prop(n, v)).collect();
        if !inputs.is_empty() {
            p.children.push(nested("Bindings", inputs));
        }
        Element::new("provider")
            .attr("name", name)
            .attr("class", class)
            .child(p)
    }

    fn color(id: &str, kind: &str, v: &str) -> Element {
        Element::new("item")
            .child(prop("ID", id))
            .child(prop("ResourceClassName", "TACLResourceColor"))
            .child(nested("Resource", vec![prop(kind, v)]))
    }

    /// Eigener Muster-Skin: Farbschema-Kette (siehe `theme_b112.rs` der Engine), Hauptformular
    /// mit einer Fläche in `Test.Color.Bg`.
    fn theme_skin() -> Skin {
        let mut res = Element::new("resources");
        res.children = vec![
            color("Test.Color.Bg", "ID", "Test.Color.Bg.Light"),
            color("Test.Color.Bg.Light", "Value", &LIGHT.to_string()),
            color("Test.Color.Bg.Dark", "Value", &DARK.to_string()),
        ];
        let mut providers = Element::new("providers");
        providers.children = vec![
            provider(
                "ThemeController",
                "LogicalOperatorCounter",
                &[("Module", "3")],
                vec![],
            ),
            provider(
                "ThemeSwitcherHelper",
                "LogicalOperatorCommutator",
                &[("Expression", "If(Value1=0, Value2, Value1=2)")],
                vec![
                    link("ThemeController", "Position", "Value1"),
                    link("AIMPMainForm", "NightMode", "Value2"),
                ],
            ),
            provider(
                "ThemeSwitcher",
                "ScriptableOperatorCounter",
                &[("Module", "2"), ("Script", "ThemeSwitcher")],
                vec![link("ThemeSwitcherHelper", "Result", "Position")],
            ),
            theme_menu(),
        ];
        let schema = Element::new("skin")
            .child(Element::new("properties").child(res))
            .child(providers)
            .child(Element::new("forms").child(Element::new("form").attr("name", MAIN_FORM)));
        let panel = Element::new("control")
            .attr("class", "Panel")
            .attr("name", "Bg")
            .child(
                Element::new("properties")
                    .child(
                        Element::new("property")
                            .attr("name", "PlaceInfo")
                            .attr("anchors", "1,1,0,0")
                            .attr("margins", "0,0,0,0")
                            .attr("Size", "100,60"),
                    )
                    .child(nested("Color", vec![prop("ID", "Test.Color.Bg")])),
            );
        let main = Element::new("layout")
            .child(
                Element::new("properties")
                    .child(prop("InitialSize", "100,60"))
                    .child(prop("SizeMinimal", "100,60")),
            )
            .child(Element::new("controls").child(panel).child(theme_button()));
        let mut s = Skin::new(None);
        for (name, d) in [("Schema", schema), (MAIN_FORM, main)] {
            s.resources.push(Resource {
                kind: ResourceKind::Layout,
                name: name.into(),
                data: write_sxml(&d).unwrap(),
            });
        }
        s.resources.push(Resource {
            kind: ResourceKind::Script,
            name: "ThemeSwitcher".into(),
            data: write_fsxml(&source::compile(SCRIPT).unwrap()).unwrap(),
        });
        s
    }

    /// Antwort 548: `ThemeSwitcherMenu` mit „(Auto)“, „Light“, „Dark“.
    fn theme_menu() -> Element {
        let item = |name: &str, caption: &str, v: i64| {
            let action =
                link("ThemeController", "Position", "Action").attr("Expression", v.to_string());
            let state = link("ThemeController", "Position", "State")
                .attr("Expression", format!("Value = {v}"));
            Element::new("item").attr("name", name).child(
                Element::new("properties")
                    .child(prop("Caption", caption))
                    .child(prop("RadioItem", "True"))
                    .child(prop("RadioGroupIndex", "0"))
                    .child(nested("Bindings", vec![action, state])),
            )
        };
        let mut items = Element::new("items");
        items.children = vec![
            item("ItemAuto", "(Auto)", 0),
            item("ItemLight", "Light", 1),
            item("ItemDark", "Dark", 2),
        ];
        provider("ThemeSwitcherMenu", "CustomContextMenu", &[], vec![]).child(items)
    }

    /// Knopf 20 × 20 oben links: Linksklick `acTest`, Kontextmenü `ThemeSwitcherMenu`.
    fn theme_button() -> Element {
        Element::new("control")
            .attr("class", "Button")
            .attr("name", "BTheme")
            .child(
                Element::new("properties")
                    .child(
                        Element::new("property")
                            .attr("name", "PlaceInfo")
                            .attr("anchors", "1,1,0,0")
                            .attr("margins", "0,0,0,0")
                            .attr("Size", "20,20"),
                    )
                    .child(nested(
                        "Bindings",
                        vec![
                            link("acTest", "Action", "Action"),
                            link("ThemeSwitcherMenu", "ContextMenu", "ContextMenu"),
                        ],
                    )),
            )
    }

    fn pixel(w: &mut FormWindow) -> u32 {
        let s = w.render((100, 60)).unwrap();
        let rgba = s.to_rgba();
        let k = (30 * s.width() as usize + 50) * 4;
        0xFF00_0000
            | u32::from(rgba[k]) << 16
            | u32::from(rgba[k + 1]) << 8
            | u32::from(rgba[k + 2])
    }

    /// BUG-112: Wahl „Dunkel“ (Position 2) wird je Skin gemerkt und beim nächsten Start vor
    /// dem Zeichnen wiederhergestellt; ein anderer Skin hat seinen eigenen Stand.
    #[test]
    fn theme_position_saved_per_skin() {
        let skin = theme_skin();
        let path = std::path::Path::new("/nirgends/Farben.jamps");
        let mut w = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        w.set_skin(path, None);
        assert_eq!(pixel(&mut w), LIGHT);
        assert!(w.form.write_pin(
            "ThemeController",
            "Position",
            &jam_skin_engine::ExprValue::Int(2)
        ));
        w.update();
        assert_eq!(pixel(&mut w), DARK);
        let l = w.window_layout();
        assert_eq!(
            l.skin_counters
                .get("farben.jamps")
                .and_then(|m| m.get("ThemeController")),
            Some(&2)
        );
        let mut again = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        again.set_skin(path, None);
        again.restore_layout(&l);
        assert_eq!(pixel(&mut again), DARK);
        // anderer Skin: kein gemerkter Stand
        let mut other = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        other.set_skin(std::path::Path::new("/nirgends/anders.jamps"), None);
        other.restore_layout(&l);
        assert_eq!(pixel(&mut other), LIGHT);
    }

    /// Antwort 548: Rechtsklick auf den Knopf öffnet das Farbschema-Menü des Skins (nicht das
    /// Hauptmenü); „Dark“ färbt um und wird je Skin gemerkt, der Haken wandert mit.
    #[test]
    fn theme_menu_from_button_context() {
        use jam_render::window::{PointerButton as MouseButton, PointerEvent};
        use jam_skin_engine::menu::Mark;
        let skin = theme_skin();
        let mut w = FormWindow::load(&skin, MAIN_FORM, "t".into()).unwrap();
        w.set_skin(std::path::Path::new("/nirgends/Farben.jamps"), None);
        assert_eq!(pixel(&mut w), LIGHT);
        w.pointer(PointerEvent::Moved(5, 5));
        w.pointer(PointerEvent::Pressed(5, 5, MouseButton::Right));
        w.pointer(PointerEvent::Released(5, 5, MouseButton::Right));
        let (req, from) = w.menu_request.expect("Menü des Knopfs");
        assert_eq!(from, None);
        let items = w.menu_items(req);
        let texts: Vec<&str> = items.iter().map(|i| i.text.as_str()).collect();
        assert_eq!(texts, ["(Auto)", "Light", "Dark"]);
        assert!(items[0].mark == Mark::Radio);
        assert!(items[2].mark == Mark::None);
        let r = w.run_menu_command(&items[2].id);
        assert!(r.redraw);
        assert_eq!(pixel(&mut w), DARK);
        assert_eq!(
            w.skin_counters_now()
                .get("farben.jamps")
                .and_then(|m| m.get("ThemeController")),
            Some(&2)
        );
        // wieder geöffnet: „Dark“ angehakt
        w.menu_request = None;
        w.pointer(PointerEvent::Pressed(5, 5, MouseButton::Right));
        w.pointer(PointerEvent::Released(5, 5, MouseButton::Right));
        let (req, _) = w.menu_request.expect("Menü");
        let items = w.menu_items(req);
        assert!(items[2].mark == Mark::Radio);
    }
}
