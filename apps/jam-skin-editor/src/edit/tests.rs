use super::*;

fn p(item: bool, idx: usize) -> PathStep {
    PathStep { item, idx }
}

fn layout() -> Element {
    // layout: item A (controls B, C), item D; controls E
    let ctl = |n: &str| {
        Element::new("control")
            .attr("class", "Button")
            .attr("name", n)
    };
    Element::new("layout")
        .child(
            Element::new("items")
                .child(
                    Element::new("item")
                        .attr("class", "LayoutContainer")
                        .attr("name", "A")
                        .child(Element::new("controls").child(ctl("B")).child(ctl("C"))),
                )
                .child(
                    Element::new("item")
                        .attr("class", "LayoutContainer")
                        .attr("name", "D"),
                ),
        )
        .child(Element::new("controls").child(ctl("E")))
}

fn names(root: &Element) -> Vec<(String, usize)> {
    walk(root)
        .into_iter()
        .map(|(path, d)| {
            (
                get(root, &path)
                    .unwrap()
                    .get_attr("name")
                    .unwrap()
                    .to_owned(),
                d,
            )
        })
        .collect()
}

fn n(v: &[(&str, usize)]) -> Vec<(String, usize)> {
    v.iter().map(|(a, b)| ((*a).to_owned(), *b)).collect()
}

/// Reihenfolge wie die Engine, Pfade, Einfügen/Entfernen.
#[test]
fn walk_insert_remove() {
    let mut l = layout();
    assert_eq!(
        names(&l),
        n(&[("A", 1), ("B", 2), ("C", 2), ("D", 1), ("E", 1)])
    );
    assert_eq!(
        get(&l, &[p(true, 0), p(false, 1)])
            .unwrap()
            .get_attr("name"),
        Some("C")
    );
    // Steuerelement in D (hat noch keine Gruppe)
    let path = insert(&mut l, &[p(true, 1)], 0, new_element("Button", "F")).unwrap();
    assert_eq!(path, vec![p(true, 1), p(false, 0)]);
    // Hintergrundobjekt nicht in ein Steuerelement
    assert!(insert(
        &mut l,
        &[p(false, 0)],
        0,
        new_element("LayoutContainer", "G")
    )
    .is_none());
    let r = remove(&mut l, &[p(true, 0), p(false, 0)]).unwrap();
    assert_eq!(r.get_attr("name"), Some("B"));
    assert_eq!(
        names(&l),
        n(&[("A", 1), ("C", 2), ("D", 1), ("F", 2), ("E", 1)])
    );
}

/// Verschieben: Geschwister, aus-/einrücken, Ziehen mit Ziel, unzulässige Ziele.
#[test]
fn moves() {
    let mut l = layout();
    // C nach oben
    let np = move_sibling(&mut l, &[p(true, 0), p(false, 1)], -1).unwrap();
    assert_eq!(np, vec![p(true, 0), p(false, 0)]);
    assert_eq!(
        names(&l),
        n(&[("A", 1), ("C", 2), ("B", 2), ("D", 1), ("E", 1)])
    );
    assert!(move_sibling(&mut l, &np, -1).is_none());
    // B ausrücken: Steuerelement hinter Hintergrundobjekt → Steuerelemente der Wurzel (Ende)
    let np = outdent(&mut l, &[p(true, 0), p(false, 1)]).unwrap();
    assert_eq!(np, vec![p(false, 1)]);
    assert_eq!(
        names(&l),
        n(&[("A", 1), ("C", 2), ("D", 1), ("E", 1), ("B", 1)])
    );
    // B einrücken: in E (voriges Steuerelement)
    let np = indent(&mut l, &np).unwrap();
    assert_eq!(np, vec![p(false, 0), p(false, 0)]);
    assert_eq!(
        names(&l),
        n(&[("A", 1), ("C", 2), ("D", 1), ("E", 1), ("B", 2)])
    );
    // D in A ziehen (Hintergrund in Hintergrund)
    let np = move_to(&mut l, &[p(true, 1)], &[p(true, 0)], Place::Into).unwrap();
    assert_eq!(np, vec![p(true, 0), p(true, 0)]);
    assert_eq!(
        names(&l),
        n(&[("A", 1), ("D", 2), ("C", 2), ("E", 1), ("B", 2)])
    );
    // A in den eigenen Unterbaum: abgelehnt
    assert!(move_to(
        &mut l,
        &[p(true, 0)],
        &[p(true, 0), p(true, 0)],
        Place::Into
    )
    .is_none());
    // Hintergrund in Steuerelement: abgelehnt
    assert!(move_to(
        &mut l,
        &[p(true, 0), p(true, 0)],
        &[p(false, 0)],
        Place::Into
    )
    .is_none());
    // E vor C ziehen (Steuerelement in A, vor C)
    let np = move_to(
        &mut l,
        &[p(false, 0)],
        &[p(true, 0), p(false, 0)],
        Place::Before,
    )
    .unwrap();
    assert_eq!(np, vec![p(true, 0), p(false, 0)]);
    assert_eq!(
        names(&l),
        n(&[("A", 1), ("D", 2), ("E", 2), ("B", 3), ("C", 2)])
    );
}

/// Eigenschaften setzen, Attribute, Entfernen räumt leere Elemente auf.
#[test]
fn properties() {
    let mut el = Element::new("control").child(Element::new("controls"));
    set_value(&mut el, &PropKey::value("Font.Height"), Some("-12"));
    assert_eq!(
        get_value(&el, &PropKey::value("Font.Height")).as_deref(),
        Some("-12")
    );
    // `properties` vor `controls`
    assert_eq!(el.children[0].name, "properties");
    set_value(
        &mut el,
        &PropKey::attr("PlaceInfo", "margins"),
        Some("1,2,0,0"),
    );
    assert_eq!(
        get_value(&el, &PropKey::attr("PlaceInfo", "margins")).as_deref(),
        Some("1,2,0,0")
    );
    set_value(&mut el, &PropKey::value("Font.Height"), None);
    assert!(
        find_prop(&el, &["Font".into()]).is_none(),
        "leere Schrift entfernt"
    );
    set_value(&mut el, &PropKey::attr("PlaceInfo", "margins"), None);
    assert!(
        el.children.iter().all(|c| c.name != "properties"),
        "leere properties entfernt"
    );
    // Name als Attribut
    set_value(
        &mut el,
        &PropKey {
            names: vec![],
            attr: "name".into(),
        },
        Some("X"),
    );
    assert_eq!(el.get_attr("name"), Some("X"));
}

/// Namen: gültig, eindeutig, Verweise nachziehen.
#[test]
fn names_and_refs() {
    assert!(valid_name("Play_2").is_ok());
    assert!(valid_name("").is_err() && valid_name("2a").is_err() && valid_name("a-b").is_err());
    let taken = vec![
        "button1".to_owned(),
        "button2".to_owned(),
        "play".to_owned(),
    ];
    assert_eq!(unique_name("Button", &taken), "Button");
    assert_eq!(unique_name("Button1", &taken), "Button3");
    assert_eq!(unique_name("Play", &taken), "Play1");
    let mut l = layout();
    let mut c = get(&l, &[p(false, 0)]).unwrap().clone();
    c = c.child(
        Element::new("properties").child(
            Element::new("property").attr("name", "Bindings").child(
                Element::new("link")
                    .attr("Source", "b")
                    .attr("SourcePin", "Value")
                    .attr("TargetPin", "Value"),
            ),
        ),
    );
    *get_mut(&mut l, &[p(false, 0)]).unwrap() = c;
    assert_eq!(rename_refs(&mut l, "B", "Neu"), 1);
    let mut taken = names_in(&l);
    let mut dup = get(&l, &[p(true, 0)]).unwrap().clone();
    rename_all_unique(&mut dup, &mut taken);
    assert_eq!(dup.get_attr("name"), Some("A1"));
    assert_eq!(kids(&dup, false)[0].get_attr("name"), Some("B1"));
}

fn res(name: &str, data: &[u8]) -> Resource {
    Resource {
        kind: ResourceKind::Layout,
        name: name.into(),
        data: data.to_vec(),
    }
}

/// Befehlsliste: ausführen, rückgängig, wiederholen, zusammenfassen, gespeichert/geändert.
#[test]
fn history() {
    let mut skin = Skin::new(None);
    skin.resources.push(res("A", b"1"));
    let mut h = History::default();
    assert!(!h.dirty());
    let set = |from: &[u8], to: &[u8]| Change {
        index: 0,
        before: Some(res("A", from)),
        after: Some(res("A", to)),
    };
    h.push(
        &mut skin,
        Step::new("eins", vec![set(b"1", b"2")]).merging("f"),
    );
    h.push(
        &mut skin,
        Step::new("eins", vec![set(b"2", b"3")]).merging("f"),
    );
    assert_eq!(h.undo_len(), 1, "zusammengefasst");
    assert!(h.dirty());
    h.seal();
    h.push(
        &mut skin,
        Step::new("zwei", vec![set(b"3", b"4")]).merging("f"),
    );
    assert_eq!(h.undo_len(), 2, "nach seal neuer Schritt");
    // Einfügen/Entfernen
    h.push(
        &mut skin,
        Step::new(
            "neu",
            vec![Change {
                index: 1,
                before: None,
                after: Some(res("B", b"x")),
            }],
        ),
    );
    assert_eq!(skin.resources.len(), 2);
    assert_eq!(h.undo_label(), Some("neu"));
    assert_eq!(h.undo(&mut skin).as_deref(), Some("neu"));
    assert_eq!(skin.resources.len(), 1);
    assert_eq!(h.redo_label(), Some("neu"));
    h.redo(&mut skin);
    assert_eq!(skin.resources[1].name, "B");
    h.undo(&mut skin);
    h.undo(&mut skin);
    assert_eq!(skin.resources[0].data, b"3");
    h.mark_saved();
    assert!(!h.dirty());
    h.undo(&mut skin);
    assert_eq!(skin.resources[0].data, b"1");
    assert!(h.dirty());
    h.redo(&mut skin);
    assert!(!h.dirty());
    // nach dem Speichern nicht in den gespeicherten Schritt zusammenfassen
    h.push(
        &mut skin,
        Step::new("eins", vec![set(b"3", b"5")]).merging("f"),
    );
    assert!(h.dirty());
    assert_eq!(h.undo_len(), 2);
    // neuer Schritt löscht Wiederholen
    assert_eq!(h.redo_label(), None);
}
