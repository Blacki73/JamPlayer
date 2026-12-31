//! H5c (Antwort 451): Aktionen auf Pins anderer Elemente (Nr. 1, [UNBESTÄTIGT, Rückfrage 453])
//! und Sichtbarkeits-Quellen über Formulargrenzen (Nr. 2, `skin-layout.md` §7.5/§7.9/§7.12).
//! Alle Daten synthetisch.

use std::sync::{Arc, Mutex};

use jam_skin_engine::{ActionHandler, ExprValue, Form, MouseButton};
use jam_skin_format::image::{
    write_aclimg32, Draw, DrawFlags, ImageFormat, Layout, Orientation, Pixels, SkinImage,
    StretchMode,
};
use jam_skin_format::xml::{write_sxml, Element};
use jam_skin_format::{Resource, ResourceKind, Skin};

fn prop(name: &str, value: &str) -> Element {
    Element::new("property")
        .attr("name", name)
        .attr("value", value)
}

fn btn_image() -> Resource {
    let (fw, fh, n) = (20u32, 20u32, 4u32);
    let mut data = Vec::new();
    for _ in 0..fh {
        for x in 0..fw * n {
            data.extend_from_slice(&[10, 20, (x / fw * 60) as u8, 255]);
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
        name: "Btn".into(),
        data: write_aclimg32(&img).unwrap(),
    }
}

fn link(source: &str, pin: &str, target: &str, expr: Option<&str>) -> Element {
    let mut l = Element::new("link")
        .attr("Source", source)
        .attr("SourcePin", pin)
        .attr("TargetPin", target);
    if let Some(e) = expr {
        l = l.attr("Expression", e);
    }
    l
}

fn bindings(links: Vec<Element>) -> Element {
    let mut b = Element::new("property").attr("name", "Bindings");
    b.children = links;
    b
}

/// Knopf 20 × 20 bei (x, 0), Aktion an `source.pin` (mit Ausdruck).
fn button(name: &str, x: i32, source: &str, pin: &str, expr: Option<&str>) -> Element {
    Element::new("control")
        .attr("class", "Button")
        .attr("name", name)
        .child(
            Element::new("properties")
                .child(
                    Element::new("property")
                        .attr("name", "PlaceInfo")
                        .attr("anchors", "1,1,0,0")
                        .attr("margins", format!("{x},0,0,0"))
                        .attr("Size", "20,20"),
                )
                .child(prop("Skin", "Btn"))
                .child(bindings(vec![link(source, pin, "Action", expr)])),
        )
}

fn container(name: &str, extra: Vec<Element>, items: Vec<Element>) -> Element {
    let mut p = Element::new("properties")
        .child(prop("Alignment", "laTop"))
        .child(prop("SizeMinimal", "0,10"));
    p.children.extend(extra);
    let mut e = Element::new("item")
        .attr("class", "LayoutContainer")
        .attr("name", name)
        .child(p);
    if !items.is_empty() {
        let mut c = Element::new("items");
        c.children = items;
        e = e.child(c);
    }
    e
}

/// Formular: Knöpfe oben (Steuerelemente der Wurzel), darunter `items`.
fn form(root: &str, controls: Vec<Element>, items: Vec<Element>) -> Element {
    let mut c = Element::new("controls");
    c.children = controls;
    let mut its = Element::new("items");
    its.children = items;
    Element::new("layout").child(
        Element::new("items").child(
            Element::new("item")
                .attr("class", "LayoutContainer")
                .attr("name", root)
                .child(
                    Element::new("properties")
                        .child(prop("Alignment", "laClient"))
                        .child(prop("SizeMinimal", "200,100")),
                )
                .child(c)
                .child(its),
        ),
    )
}

fn skin(forms: Vec<(&str, Element)>) -> Skin {
    let mut f = Element::new("forms");
    for (name, _) in &forms {
        f = f.child(Element::new("form").attr("name", *name));
    }
    let mut s = Skin::new(None);
    s.resources.push(Resource {
        kind: ResourceKind::Layout,
        name: "Schema".into(),
        data: write_sxml(&Element::new("skin").child(f)).unwrap(),
    });
    for (name, doc) in forms {
        s.resources.push(Resource {
            kind: ResourceKind::Layout,
            name: name.into(),
            data: write_sxml(&doc).unwrap(),
        });
    }
    s.resources.push(btn_image());
    s
}

/// Merkt sich Aktionen und geschriebene Pins.
#[derive(Debug, Default)]
struct Player {
    actions: Mutex<Vec<String>>,
    pins: Mutex<Vec<(String, String, ExprValue)>>,
}

impl ActionHandler for Player {
    fn execute(&self, name: &str) -> bool {
        self.actions.lock().unwrap().push(name.to_owned());
        true
    }
    fn set_pin(&self, source: &str, pin: &str, value: &ExprValue) -> bool {
        self.pins
            .lock()
            .unwrap()
            .push((source.to_owned(), pin.to_owned(), value.clone()));
        true
    }
}

fn click(f: &mut Form, x: i32) {
    f.layout((200, 100));
    f.pointer_move(x + 5, 5);
    f.pointer_down(x + 5, 5, MouseButton::Left);
    f.pointer_up(x + 5, 5, MouseButton::Left);
    f.layout((200, 100));
}

fn visible(f: &Form, n: &str) -> bool {
    f.find(n).unwrap_or_else(|| panic!("{n}")).visible
}

fn pages(prefix: &str, n: usize) -> Vec<Element> {
    (0..n)
        .map(|k| container(&format!("{prefix}{k}"), vec![], vec![]))
        .collect()
}

/// Ohne Ausdruck: `Visible` schaltet um, `ActivePage` geht zyklisch weiter.
#[test]
fn toggle_visible_and_cycle_pages() {
    let main = form(
        "Main",
        vec![
            button("BEq", 0, "EQUALIZER", "Visible", None),
            button("BPage", 30, "Group", "ActivePage", None),
        ],
        vec![
            container("EQUALIZER", vec![], vec![]),
            container("Group", vec![], pages("P", 3)),
        ],
    );
    let s = skin(vec![("Main", main)]);
    let mut f = Form::load(&s, "Main").unwrap();
    let player = Arc::new(Player::default());
    f.set_action_handler(player.clone());
    f.layout((200, 100));
    assert!(visible(&f, "EQUALIZER"));
    assert_eq!(f.pin_value("Group", "ActivePage"), Some(ExprValue::Int(0)));
    click(&mut f, 0);
    assert!(!visible(&f, "EQUALIZER"));
    click(&mut f, 0);
    assert!(visible(&f, "EQUALIZER"));
    // Seiten: 0 → 1 → 2 → 0, jeweils nur die aktive sichtbar
    for want in [1usize, 2, 0] {
        click(&mut f, 30);
        assert_eq!(
            f.pin_value("Group", "ActivePage"),
            Some(ExprValue::Int(want as i64))
        );
        for k in 0..3 {
            assert_eq!(visible(&f, &format!("P{k}")), k == want, "P{k} bei {want}");
        }
    }
    // nichts ging an den Player
    assert!(player.actions.lock().unwrap().is_empty());
}

/// Mit Ausdruck: Ergebnis mit `value` = jetziger Wert des Pins (`skin-data-providers.md`
/// v0.11: `GroupA.ActivePage` mit `(value + 1) MOD 7`).
#[test]
fn expression_writes_result() {
    let main = form(
        "Main",
        vec![
            button("BBack", 0, "Group", "ActivePage", Some("(value + 2) MOD 3")),
            button("BHide", 30, "Panel", "Visibility", Some("0")),
        ],
        vec![
            container("Group", vec![], pages("P", 3)),
            container("Panel", vec![], vec![]),
            // folgt der Sichtbarkeit von `Panel`
            container(
                "Follower",
                vec![bindings(vec![link(
                    "Panel",
                    "Visibility",
                    "Visibility",
                    None,
                )])],
                vec![],
            ),
        ],
    );
    let s = skin(vec![("Main", main)]);
    let mut f = Form::load(&s, "Main").unwrap();
    f.set_action_handler(Arc::new(Player::default()));
    click(&mut f, 0);
    assert_eq!(f.pin_value("Group", "ActivePage"), Some(ExprValue::Int(2)));
    assert!(visible(&f, "P2") && !visible(&f, "P0"));
    click(&mut f, 0);
    assert_eq!(f.pin_value("Group", "ActivePage"), Some(ExprValue::Int(1)));
    assert!(visible(&f, "Follower"));
    click(&mut f, 30);
    assert!(!visible(&f, "Panel"));
    assert!(
        !visible(&f, "Follower"),
        "Bindings sehen den geschriebenen Wert"
    );
    click(&mut f, 30);
    assert!(!visible(&f, "Panel"), "Ausdruck 0 bleibt 0");
}

/// Formular-Pins und Befehle gehen als Aktion an den Player (`InfoBoxWindow.Visible`,
/// `<Formular>.Maximize`), Pins von Elementen anderer Formulare an `set_pin`.
#[test]
fn window_pins_and_foreign_elements() {
    let main = form(
        "Main",
        vec![
            button("BMax", 0, "Main", "Maximize", None),
            button("BOther", 30, "Second", "Visible", None),
            button("BTus", 60, "Tus", "Visible", None),
            button("BScroll", 90, "Tabs", "ScrollUp", None),
        ],
        vec![
            // braucht `Tus` aus `Second` (§7.9)
            container(
                "Uses",
                vec![bindings(vec![link(
                    "Tus",
                    "Visibility",
                    "Visibility",
                    None,
                )])],
                vec![],
            ),
        ],
    );
    let second = form(
        "Second",
        vec![],
        vec![container("Tus", vec![prop("Visible", "0")], vec![])],
    );
    let s = skin(vec![("Main", main), ("Second", second)]);
    let mut f = Form::load(&s, "Main").unwrap();
    let player = Arc::new(Player::default());
    f.set_action_handler(player.clone());
    f.layout((200, 100));
    assert!(
        !visible(&f, "Uses"),
        "Ruhezustand von Second: Tus verborgen"
    );
    assert_eq!(f.pin_action_kind("Tus", "Visible"), Some("Pin"));
    assert_eq!(f.pin_action_kind("Main", "Maximize"), None);
    assert_eq!(f.pin_action_kind("acPlayerPlay", "Action"), None);
    click(&mut f, 0);
    click(&mut f, 30);
    click(&mut f, 60);
    click(&mut f, 90);
    assert_eq!(
        *player.actions.lock().unwrap(),
        vec![
            "Main.Maximize".to_owned(),
            "Second.Visible".to_owned(),
            // `Tabs` gibt es nirgends: Aktion wie bisher
            "Tabs.ScrollUp".to_owned()
        ]
    );
    assert_eq!(
        *player.pins.lock().unwrap(),
        vec![("Tus".to_owned(), "Visible".to_owned(), ExprValue::Int(1))]
    );
}

/// Antwort 451 Nr. 2: Ein eingebettetes Formular sieht Objekte des Formulars, in das es
/// eingebettet ist (bisher „noch nicht angeboten“ wegen des Zyklenschutzes), und folgt
/// ihrer Sichtbarkeit laufend; umgekehrt sieht das Hauptformular Objekte des eingebetteten.
#[test]
fn docked_form_sees_parent_objects() {
    let main = form(
        "Main",
        vec![button("BRenk", 0, "Renk", "Visible", None)],
        vec![
            container("Renk", vec![], vec![]),
            container(
                "Site",
                vec![Element::new("property")
                    .attr("name", "AllowedForms")
                    .attr("value", "Docked")
                    .attr("default", "Docked")
                    .child(Element::new("form").attr("name", "Docked"))],
                vec![],
            ),
            container(
                "MainUsesKapat",
                vec![bindings(vec![link(
                    "Kapat",
                    "Visibility",
                    "Visibility",
                    None,
                )])],
                vec![],
            ),
        ],
    );
    // `Site` ist ein LayoutDockSite
    let main_xml = {
        let mut doc = main;
        fn retag(e: &mut Element) {
            if e.get_attr("name") == Some("Site") {
                let mut n = Element::new("item")
                    .attr("class", "LayoutDockSite")
                    .attr("name", "Site");
                n.children = e.children.clone();
                *e = n;
            }
            for c in &mut e.children {
                retag(c);
            }
        }
        retag(&mut doc);
        doc
    };
    let docked = form(
        "Docked",
        vec![],
        vec![
            container(
                "Tab",
                vec![bindings(vec![link(
                    "Renk",
                    "Visibility",
                    "Visibility",
                    None,
                )])],
                vec![],
            ),
            container("Kapat", vec![prop("Visible", "0")], vec![]),
        ],
    );
    let s = skin(vec![("Main", main_xml), ("Docked", docked)]);
    let mut f = Form::load(&s, "Main").unwrap();
    f.set_action_handler(Arc::new(Player::default()));
    f.layout((200, 100));
    assert!(
        !f.warnings()
            .iter()
            .any(|w| w.contains("noch nicht angeboten")),
        "{:?}",
        f.warnings()
    );
    let site = f
        .nodes()
        .iter()
        .position(|n| n.name.as_deref() == Some("Site"))
        .unwrap();
    let tab = |f: &Form| f.docked_form(site).unwrap().find("Tab").unwrap().visible;
    assert!(tab(&f));
    assert!(
        !visible(&f, "MainUsesKapat"),
        "Kapat im eingebetteten Formular verborgen"
    );
    // Klick verbirgt `Renk`; das eingebettete Formular folgt
    click(&mut f, 0);
    assert!(!visible(&f, "Renk"));
    assert!(!tab(&f));
    click(&mut f, 0);
    assert!(tab(&f));
    // Schreiben über `write_pin` (anderes Fenster) erreicht auch eingebettete Formulare
    assert!(f.write_pin("Kapat", "Visible", &ExprValue::Int(1)));
    f.layout((200, 100));
    assert!(visible(&f, "MainUsesKapat"));
    assert!(!f.write_pin("Nirgends", "Visible", &ExprValue::Int(1)));
}

/// R2 (BUG-056, M5 `ShowHideArt3.Position`): Knopf an `Position` eines Zählers des Skins
/// schaltet ihn weiter (ohne Ausdruck +1 modulo `Module`, mit Ausdruck dessen Ergebnis); die
/// Sichtbarkeit daran folgt. Knopf an `<CustomContextMenu>.ContextMenu` gilt als Menü.
#[test]
fn counter_position_and_custom_menu() {
    let main = form(
        "Main",
        vec![
            button("BArt", 0, "ShowHideArt3", "Position", None),
            button("BBack", 30, "ShowHideArt3", "Position", Some("value + 2")),
        ],
        vec![container(
            "Art",
            vec![bindings(vec![link(
                "ShowHideArt3",
                "Position",
                "Visibility",
                Some("Value = 1"),
            )])],
            vec![],
        )],
    );
    let mut s = skin(vec![("Main", main)]);
    let providers = Element::new("providers")
        .child(
            Element::new("provider")
                .attr("name", "ShowHideArt3")
                .attr("class", "LogicalOperatorCounter")
                .child(Element::new("properties").child(prop("Module", "3"))),
        )
        .child(
            Element::new("provider")
                .attr("name", "Menu1")
                .attr("class", "CustomContextMenu"),
        );
    let schema = Element::new("skin")
        .child(Element::new("forms").child(Element::new("form").attr("name", "Main")))
        .child(providers);
    s.resources[0].data = write_sxml(&schema).unwrap();
    let mut f = Form::load(&s, "Main").unwrap();
    let player = Arc::new(Player::default());
    f.set_action_handler(player.clone());
    f.layout((200, 100));
    let pos = |f: &Form| f.pin_value("ShowHideArt3", "Position");
    assert_eq!(pos(&f), Some(ExprValue::Int(0)));
    assert!(!visible(&f, "Art"));
    click(&mut f, 0);
    assert_eq!(pos(&f), Some(ExprValue::Int(1)));
    assert!(visible(&f, "Art"));
    click(&mut f, 0);
    click(&mut f, 0);
    assert_eq!(pos(&f), Some(ExprValue::Int(0)), "modulo Module 3");
    click(&mut f, 30);
    assert_eq!(pos(&f), Some(ExprValue::Int(2)), "Ausdruck value + 2");
    assert!(player.actions.lock().unwrap().is_empty());
    assert_eq!(f.pin_action_kind("ShowHideArt3", "Position"), Some("Pin"));
    assert_eq!(f.pin_action_kind("Menu1", "ContextMenu"), Some("Menü"));
    assert!(f.is_custom_context_menu("menu1"));
    assert!(!f.is_custom_context_menu("ShowHideArt3"));
}

/// Knopf 20 × 20 bei (x, 0) mit beliebigen Bindungen.
fn button_links(name: &str, x: i32, links: Vec<Element>) -> Element {
    let mut b = button(name, x, "", "", None);
    let props = &mut b.children[0].children;
    props.pop();
    props.push(bindings(links));
    b
}

/// Eintrag eines `CustomContextMenu` (Antwort 548): Radio, Gruppe 0, `Action` schreibt `v` in
/// `ThemeController.Position`, `State` = `Value = v`.
fn theme_item(name: &str, caption: &str, v: i64) -> Element {
    Element::new("item").attr("name", name).child(
        Element::new("properties")
            .child(prop("Caption", caption))
            .child(prop("RadioItem", "True"))
            .child(prop("RadioGroupIndex", "0"))
            .child(prop("Glyph", "Btn"))
            .child(bindings(vec![
                link(
                    "ThemeController",
                    "Position",
                    "Action",
                    Some(&v.to_string()),
                ),
                link(
                    "ThemeController",
                    "Position",
                    "State",
                    Some(&format!("Value = {v}")),
                ),
            ])),
    )
}

/// Antwort 548 (`skin-library.md` §3d): Farbschema-Menü als Kontextmenü eines Knopfs. Der
/// Rechtsklick öffnet die Einträge des `CustomContextMenu`, der Linksklick behält die eigene
/// `Action`; ohne `Action` öffnet auch der Linksklick das Menü. Ein Eintrag schreibt seinen
/// Wert in `ThemeController.Position`, `State` hakt ihn an. Pins `State` und `Accessibility`
/// wirken auch an Knöpfen (M5 `opt.xml`).
#[test]
fn custom_context_menu_items() {
    let menu = || link("ThemeSwitcherMenu", "ContextMenu", "ContextMenu", None);
    let main = form(
        "Main",
        vec![
            button_links(
                "BTheme",
                0,
                vec![
                    link("acTest", "Action", "Action", None),
                    menu(),
                    link("ThemeController", "Position", "State", Some("Value = 2")),
                ],
            ),
            button_links(
                "BMenu",
                30,
                vec![
                    menu(),
                    link(
                        "ThemeController",
                        "Position",
                        "Accessibility",
                        Some("Value < 2"),
                    ),
                ],
            ),
        ],
        vec![],
    );
    let mut s = skin(vec![("Main", main)]);
    let items = Element::new("items")
        .child(theme_item("ItemAuto", "(Auto)", 0))
        .child(theme_item("ItemLight", "Light", 1))
        .child(theme_item("ItemDark", "Dark", 2));
    let providers = Element::new("providers")
        .child(
            Element::new("provider")
                .attr("name", "ThemeController")
                .attr("class", "LogicalOperatorCounter")
                .child(Element::new("properties").child(prop("Module", "3"))),
        )
        .child(
            Element::new("provider")
                .attr("name", "ThemeSwitcherMenu")
                .attr("class", "CustomContextMenu")
                .child(Element::new("properties"))
                .child(items),
        );
    let schema = Element::new("skin")
        .child(Element::new("forms").child(Element::new("form").attr("name", "Main")))
        .child(providers);
    s.resources[0].data = write_sxml(&schema).unwrap();
    let mut f = Form::load(&s, "Main").unwrap();
    let player = Arc::new(Player::default());
    f.set_action_handler(player.clone());
    f.layout((200, 100));
    let pos = |f: &Form| f.pin_value("ThemeController", "Position");
    let checked = |f: &Form| -> Vec<String> {
        f.custom_menu_entries()
            .into_iter()
            .filter(|e| e.checked)
            .map(|e| e.caption)
            .collect()
    };
    // Rechtsklick auf den Knopf mit eigener Aktion: das Farbschema-Menü
    f.pointer_move(5, 5);
    let r = f.pointer_down(5, 5, MouseButton::Right);
    f.pointer_up(5, 5, MouseButton::Right);
    assert_eq!(
        r.menu,
        Some(jam_skin_engine::MenuRequest::Button(
            jam_skin_engine::PopupMenu::Extra("CustomContextMenu"),
            0,
            20
        ))
    );
    assert_eq!(f.open_custom_menu(), Some("ThemeSwitcherMenu"));
    let e = f.custom_menu_entries();
    let caps: Vec<&str> = e.iter().map(|e| e.caption.as_str()).collect();
    assert_eq!(caps, ["(Auto)", "Light", "Dark"]);
    assert!(e.iter().all(|e| e.radio && e.group == 0 && e.enabled));
    assert_eq!(e[0].glyph.as_deref(), Some("Btn"));
    assert_eq!(checked(&f), ["(Auto)"]);
    // Eintrag „Dark“: Position 2, Haken wandert, Knopf-`State` folgt, keine Aktion
    assert!(f.custom_menu_choose(2));
    assert_eq!(pos(&f), Some(ExprValue::Int(2)));
    assert_eq!(f.open_custom_menu(), None, "Wahl schließt das Menü");
    assert_eq!(f.find("BTheme").unwrap().bound_frame, Some(1));
    assert!(!f.find("BMenu").unwrap().available, "Accessibility = 0");
    assert!(player.actions.lock().unwrap().is_empty());
    assert_eq!(
        f.custom_menu_entries_of("ThemeSwitcherMenu")
            .into_iter()
            .filter(|e| e.checked)
            .map(|e| e.caption)
            .collect::<Vec<_>>(),
        ["Dark"]
    );
    // Linksklick: eigene Aktion, kein Menü
    f.layout((200, 100));
    f.pointer_move(5, 5);
    f.pointer_down(5, 5, MouseButton::Left);
    let r = f.pointer_up(5, 5, MouseButton::Left);
    assert_eq!(r.menu, None);
    assert_eq!(player.actions.lock().unwrap().as_slice(), ["acTest"]);
    assert_eq!(f.open_custom_menu(), None);
    // „Light“ über die Wahl im Formular, dann Knopf ohne Aktion: Linksklick öffnet das Menü
    assert!(f.custom_menu_choose_of("ThemeSwitcherMenu", 1));
    assert_eq!(pos(&f), Some(ExprValue::Int(1)));
    assert_eq!(f.find("BTheme").unwrap().bound_frame, Some(0));
    f.layout((200, 100));
    f.pointer_move(35, 5);
    f.pointer_down(35, 5, MouseButton::Left);
    let r = f.pointer_up(35, 5, MouseButton::Left);
    assert!(r.menu.is_some());
    assert_eq!(f.open_custom_menu(), Some("ThemeSwitcherMenu"));
    assert_eq!(checked(&f), ["Light"]);
    assert!(!f.custom_menu_choose(7), "kein Eintrag 7");
}
