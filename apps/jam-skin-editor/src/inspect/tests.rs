use super::*;

fn prop(n: &str, v: &str) -> Element {
    Element::new("property").attr("name", n).attr("value", v)
}

fn row<'a>(s: &'a [Section], name: &str) -> &'a Row {
    s.iter()
        .flat_map(|x| &x.rows)
        .find(|r| r.name == name)
        .unwrap_or_else(|| panic!("Zeile {name}"))
}

/// Werte, Vorgaben, Abweichungen und Gruppen eines Knopfs.
#[test]
fn button_values_and_defaults() {
    let props = vec![
        Element::new("property")
            .attr("name", "PlaceInfo")
            .attr("anchors", "1,1,0,0")
            .attr("margins", "3,4,0,0")
            .attr("Size", "20,20"),
        prop("Skin", "Play"),
        prop("FramesPerState", "3"),
        prop("BlendingModeOpacity", "255"),
        prop("Hint", "Spielen"),
        prop("AllowFading", "true"),
        prop("Erfunden", "1"),
        prop("OnClick", "Klick"),
        Element::new("property").attr("name", "Bindings").child(
            Element::new("link")
                .attr("Source", "acPlayerPlayPause")
                .attr("SourcePin", "Action")
                .attr("TargetPin", "Action"),
        ),
    ];
    let s = sections("Button", Some("Play"), &props);
    assert_eq!(s[0].title, "TASEButton");
    let titles: Vec<&str> = s.iter().map(|x| x.title.as_str()).collect();
    assert!(titles.contains(&"group.controls"), "{titles:?}");
    assert!(titles.contains(&"group.other") && titles.contains(&"group.events"));
    let f = row(&s, "FramesPerState");
    assert_eq!(f.value.as_deref(), Some("3"));
    assert!(f.deviates && f.resettable);
    assert_eq!(f.kind, Kind::Number);
    assert_eq!(f.edit, Some(EditKind::Number));
    assert_eq!(f.key, Some(PropKey::value("FramesPerState")));
    assert!(!row(&s, "BlendingModeOpacity").deviates);
    assert!(!row(&s, "AllowFading").deviates);
    assert_eq!(row(&s, "AllowFading").edit, Some(EditKind::Bool));
    assert!(row(&s, "Hint").deviates);
    let c = row(&s, "Caption");
    assert_eq!(c.value, None);
    assert!(!c.deviates && !c.resettable);
    let a = row(&s, "AutoSize");
    assert!(matches!(a.default, Default::Known { ocr: true, .. }));
    let sk = row(&s, "Skin");
    assert!(!sk.deviates);
    assert_eq!(sk.edit, Some(EditKind::Resource(ResKind::Image)));
    // PlaceInfo: Unterzeilen je Attribut mit Listen-Editor
    assert_eq!(row(&s, "PlaceInfo").edit, None);
    let m = row(&s, "PlaceInfo.margins");
    assert_eq!(m.value.as_deref(), Some("3,4,0,0"));
    assert_eq!(m.key, Some(PropKey::attr("PlaceInfo", "margins")));
    assert_eq!(
        m.edit,
        Some(EditKind::List(vec![
            "lbl.left",
            "lbl.top",
            "lbl.right",
            "lbl.bottom"
        ]))
    );
    assert_eq!(
        row(&s, "PlaceInfo.Size").edit,
        Some(EditKind::List(vec!["lbl.width", "lbl.height"]))
    );
    assert_eq!(row(&s, "Erfunden").default, Default::Unknown);
    assert_eq!(row(&s, "OnClick").value.as_deref(), Some("Klick"));
    assert_eq!(
        row(&s, "OnClick").edit,
        Some(EditKind::Resource(ResKind::Script))
    );
    assert_eq!(row(&s, "OnMouseUp").value, None);
    assert_eq!(
        row(&s, "-> Action").value.as_deref(),
        Some("acPlayerPlayPause.Action")
    );
    // Name: Elementname, Umbenennen
    let n = row(&s, "Name");
    assert_eq!(n.value.as_deref(), Some("Play"));
    assert_eq!(n.edit, Some(EditKind::Name));
    assert!(!n.deviates);
    // Schriften: Fonts als Behälter mit Katalog-Kindern, je Schrift ein Schrift-Editor
    assert_eq!(row(&s, "Fonts").kind, Kind::Composite);
    let fnorm = row(&s, "Fonts.Normal");
    assert_eq!(fnorm.edit, Some(EditKind::Font));
    assert_eq!(fnorm.key, Some(PropKey::value("Fonts.Normal")));
    let s = sections("Button", None, &[prop("ZOrder", "7")]);
    assert!(!row(&s, "ZOrder").deviates);
}

/// Farben, unbekannte Klassen, Varianten, Aufzählungswerte aus dem Katalog.
#[test]
fn colors_enums_unknown_class_and_variants() {
    assert_eq!(color_hex("-657931").as_deref(), Some("FFF5F5F5"));
    assert_eq!(color_hex("4294967295").as_deref(), Some("FFFFFFFF"));
    let s = sections(
        "SearchEdit",
        None,
        &[prop("SelectionTextColor", "4294967295")],
    );
    let r = row(&s, "SelectionTextColor");
    assert_eq!(r.value.as_deref(), Some("FFFFFFFF"));
    assert!(!r.deviates);
    assert_eq!(r.edit, Some(EditKind::Color));
    assert_eq!(r.key, Some(PropKey::value("SelectionTextColor")));
    let s = sections(
        "SearchEdit",
        None,
        &[prop("SelectionTextColor", "-16777216")],
    );
    assert!(row(&s, "SelectionTextColor").deviates);
    // Farbe mit Unterwert `Value`: Adresse Color.Value
    let s = sections(
        "Slider",
        None,
        &[Element::new("property")
            .attr("name", "Color")
            .child(prop("Value", "-1"))],
    );
    let r = row(&s, "Color");
    assert_eq!(r.value.as_deref(), Some("FFFFFFFF"));
    assert!(r.deviates);
    assert_eq!(r.key, Some(PropKey::value("Color.Value")));
    // Panel ohne gesetzte Farbe: Katalog kennt Color.Value
    let s = sections("Panel", None, &[]);
    assert_eq!(row(&s, "Color").key, Some(PropKey::value("Color.Value")));
    // Aufzählung: Werte aus dem Katalog
    let s = sections("LayoutContainer", None, &[prop("Alignment", "laClient")]);
    match &row(&s, "Alignment").edit {
        Some(EditKind::Enum(v)) => {
            for x in ["laClient", "laBottom", "laLeft", "laRight", "laTop"] {
                assert!(v.iter().any(|y| y == x), "{x} fehlt in {v:?}");
            }
        }
        e => panic!("{e:?}"),
    }
    // AlignmentMargins: Liste mit vier Werten
    assert_eq!(
        row(&s, "AlignmentMargins").edit,
        Some(EditKind::List(vec![
            "lbl.left",
            "lbl.top",
            "lbl.right",
            "lbl.bottom"
        ]))
    );
    assert_eq!(
        row(&s, "SizeMinimal").edit,
        Some(EditKind::List(vec!["lbl.width", "lbl.height"]))
    );
    // unbekannte Klasse: alles unbekannt, Name trotzdem bearbeitbar
    let s = sections("MLTable", Some("T"), &[prop("RowHeight", "20")]);
    assert_eq!(s[0].title, "group.unknown_class");
    assert_eq!(row(&s, "RowHeight").default, Default::Unknown);
    assert_eq!(row(&s, "Name").edit, Some(EditKind::Name));
    // senkrechte Bildlaufleiste
    let s = sections("ScrollBar", None, &[prop("Orientation", "oVertical")]);
    let o = row(&s, "Orientation");
    assert!(!o.deviates);
    assert_eq!(o.kind, Kind::Enum);
}
