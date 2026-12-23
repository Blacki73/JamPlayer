use super::*;

fn open(kind: EditKind, key: PropKey, cur: Option<&str>, dflt: Option<&str>) -> FieldEditor {
    FieldEditor::open(kind, key, "X", cur, dflt, None, &[], false, 0)
}

fn typ(e: &mut FieldEditor, s: &str) {
    for c in s.chars() {
        e.key(None, Some(&c.to_string()), false);
    }
}

fn clear(e: &mut FieldEditor) {
    while e.key(Some(Key::Backspace), None, false) {}
}

/// Zahl: gültig, ungültig (mit Begründung), Pfeiltasten.
#[test]
fn number_editor() {
    let mut e = open(
        EditKind::Number,
        PropKey::value("FramesPerState"),
        Some("3"),
        Some("4"),
    );
    assert_eq!(e.fields, ["3"]);
    assert_eq!(e.output(), Ok(Output::Set("3".into())));
    typ(&mut e, "x");
    assert!(e.validate().is_none());
    assert!(
        e.error.as_deref().is_some_and(|m| m.contains("Ganzzahl")),
        "{:?}",
        e.error
    );
    clear(&mut e);
    typ(&mut e, "-12");
    assert_eq!(e.validate(), Some(Output::Set("-12".into())));
    assert!(e.error.is_none());
    e.key(Some(Key::Up), None, false);
    assert_eq!(e.fields[0], "-11");
    // zu groß für 32 Bit
    clear(&mut e);
    typ(&mut e, "99999999999");
    assert!(e.output().is_err());
    // ohne Wert: Vorgabe als Start
    let e = open(EditKind::Number, PropKey::value("A"), None, Some("4"));
    assert_eq!(e.fields, ["4"]);
}

/// Bool und Aufzählung: Auswahl mit Pfeilen/Leertaste, aktueller Wert in der Liste.
#[test]
fn bool_and_enum_editor() {
    let mut b = open(
        EditKind::Bool,
        PropKey::value("AllowFading"),
        None,
        Some("True"),
    );
    assert_eq!(b.output(), Ok(Output::Set("True".into())));
    b.key(Some(Key::Space), None, false);
    assert_eq!(b.output(), Ok(Output::Set("False".into())));
    b.key(Some(Key::Up), None, false);
    assert_eq!(b.output(), Ok(Output::Set("True".into())));
    let vals = vec!["laClient".to_owned(), "laTop".to_owned()];
    let mut e = open(
        EditKind::Enum(vals),
        PropKey::value("Alignment"),
        Some("laBottom"),
        None,
    );
    assert_eq!(e.options, ["laClient", "laTop", "laBottom"]);
    assert_eq!(e.output(), Ok(Output::Set("laBottom".into())));
    e.key(Some(Key::Up), None, false);
    assert_eq!(e.output(), Ok(Output::Set("laTop".into())));
    // Text tippt nicht in Listen
    assert!(!e.key(None, Some("x"), false));
}

/// Farbe: Hex mit/ohne Alpha, `#`, Palette, Ablehnung.
#[test]
fn color_editor() {
    let mut e = open(
        EditKind::Color,
        PropKey::value("Color.Value"),
        Some("4280303744"),
        None,
    );
    assert_eq!(e.fields, ["FF204080"]);
    assert_eq!(e.output(), Ok(Output::Set("4280303744".into())));
    clear(&mut e);
    typ(&mut e, "#00ff00");
    assert_eq!(e.output(), Ok(Output::Set((0xFF00_FF00u32).to_string())));
    assert_eq!(e.color(), Some(0xFF00_FF00));
    clear(&mut e);
    typ(&mut e, "12345");
    assert!(e.validate().is_none());
    assert!(
        e.error.as_deref().is_some_and(|m| m.contains("AARRGGBB")),
        "{:?}",
        e.error
    );
    e.set_color(0x80FF_0000);
    assert_eq!(e.output(), Ok(Output::Set((0x80FF_0000u32).to_string())));
    // Vorgabe als Hex übernommen
    let e = open(EditKind::Color, PropKey::value("C"), None, Some("FFFFFFFF"));
    assert_eq!(e.fields, ["FFFFFFFF"]);
}

/// Text und Name (Namensregeln).
#[test]
fn text_and_name_editor() {
    let mut t = open(EditKind::Text, PropKey::value("Hint"), Some("a"), None);
    typ(&mut t, " b");
    assert_eq!(t.output(), Ok(Output::Set("a b".into())));
    let mut n = open(
        EditKind::Name,
        PropKey {
            names: vec![],
            attr: "name".into(),
        },
        Some("Play"),
        None,
    );
    typ(&mut n, "2");
    assert_eq!(n.output(), Ok(Output::Set("Play2".into())));
    clear(&mut n);
    assert!(n.output().unwrap_err().contains("leer"));
    typ(&mut n, "1a");
    assert!(n.output().is_err());
    clear(&mut n);
    typ(&mut n, "a b");
    assert!(n.output().is_err());
}

/// Listen: Abstände, Punkt, Anker (0/1), Größe nicht negativ, Tab wechselt das Feld.
#[test]
fn list_editor() {
    let labels = vec!["lbl.left", "lbl.top", "lbl.right", "lbl.bottom"];
    let mut m = open(
        EditKind::List(labels.clone()),
        PropKey::attr("PlaceInfo", "margins"),
        Some("3,4,0,0"),
        None,
    );
    assert_eq!(m.fields, ["3", "4", "0", "0"]);
    m.key(Some(Key::Tab), None, false);
    clear(&mut m);
    typ(&mut m, "9");
    assert_eq!(m.output(), Ok(Output::Set("3,9,0,0".into())));
    typ(&mut m, "q");
    let err = m.output().unwrap_err();
    assert!(err.contains("oben"), "{err}");
    // Vorgabe in Klammern
    let a = open(
        EditKind::List(labels.clone()),
        PropKey::value("AlignmentMargins"),
        None,
        Some("(0,0,0,0)"),
    );
    assert_eq!(a.output(), Ok(Output::Set("0,0,0,0".into())));
    let mut an = open(
        EditKind::List(labels),
        PropKey::attr("PlaceInfo", "anchors"),
        Some("1,1,0,0"),
        None,
    );
    clear(&mut an);
    typ(&mut an, "2");
    assert!(an.output().unwrap_err().contains("0 oder 1"));
    let mut s = open(
        EditKind::List(vec!["lbl.width", "lbl.height"]),
        PropKey::attr("PlaceInfo", "Size"),
        Some("20,20"),
        None,
    );
    clear(&mut s);
    typ(&mut s, "-5");
    assert!(s.output().unwrap_err().contains("negativ"));
}

/// Schrift: Kurzform und Untereigenschaften lesen und schreiben.
#[test]
fn font_editor_read_write() {
    // Kurzform: Name, Windows-Farbe (BGR), Höhe, Stilbits (2 fett)
    let p = Element::new("property")
        .attr("name", "Font")
        .attr("value", "Tahoma,255,12,2");
    let (f, compact) = read_font(Some(&p));
    assert!(compact);
    assert_eq!(
        (f.name.as_str(), f.height, f.color, f.style),
        ("Tahoma", 12, 0xFFFF_0000, [true, false, false, false])
    );
    let mut e = FieldEditor::open(
        EditKind::Font,
        PropKey::value("Font"),
        "Font",
        None,
        None,
        Some(&p),
        &[],
        true,
        0,
    );
    e.focus = 4; // kursiv
    e.key(Some(Key::Space), None, false);
    e.focus = 1;
    clear(&mut e);
    typ(&mut e, "-14");
    let Some(Output::Font(fv)) = e.validate() else {
        panic!("{:?}", e.error)
    };
    let mut el = Element::new("control").child(Element::new("properties").child(p.clone()));
    write_font(&mut el, &["Font".to_owned()], &fv, e.compact);
    assert_eq!(
        edit::get_value(&el, &PropKey::value("Font")).as_deref(),
        Some("Tahoma,255,-14,3")
    );
    // Untereigenschaften
    let mut el = Element::new("control");
    let fv = FontValue {
        name: "Arial".into(),
        height: -12,
        color: 0xFF11_2233,
        style: [true, false, true, false],
    };
    write_font(&mut el, &["Fonts".into(), "Normal".into()], &fv, false);
    let v = |p: &str| edit::get_value(&el, &PropKey::value(p));
    assert_eq!(v("Fonts.Normal.Name").as_deref(), Some("Arial"));
    assert_eq!(v("Fonts.Normal.Height").as_deref(), Some("-12"));
    assert_eq!(
        v("Fonts.Normal.Color").as_deref(),
        Some(&*0xFF11_2233u32.to_string())
    );
    assert_eq!(
        v("Fonts.Normal.Style").as_deref(),
        Some("fsBold,fsUnderline")
    );
    let (back, compact) = read_font(edit::find_prop(&el, &["Fonts".into(), "Normal".into()]));
    assert!(!compact);
    assert_eq!(back, fv);
    // ungültig: Größe 0, leerer Name, Farbe
    let mut e = FieldEditor::open(
        EditKind::Font,
        PropKey::value("Font"),
        "Font",
        None,
        None,
        None,
        &[],
        false,
        0,
    );
    e.focus = 1;
    clear(&mut e);
    typ(&mut e, "0");
    assert!(e.output().is_err());
    e.focus = 0;
    clear(&mut e);
    assert!(e.output().is_err());
}

/// Ressourcen-Verweis: Auswahl, „keiner“ entfernt, unbekannter aktueller Wert bleibt wählbar.
#[test]
fn resource_editor() {
    let res = vec!["Bg".to_owned(), "Btn".to_owned()];
    let mut e = FieldEditor::open(
        EditKind::Resource(ResKind::Image),
        PropKey::value("Skin"),
        "Skin",
        Some("btn"),
        None,
        None,
        &res,
        false,
        0,
    );
    assert_eq!(e.options, ["", "Bg", "Btn"]);
    assert_eq!(e.output(), Ok(Output::Set("Btn".into())));
    e.key(Some(Key::Up), None, false);
    assert_eq!(e.output(), Ok(Output::Set("Bg".into())));
    e.key(Some(Key::Up), None, false);
    assert_eq!(e.output(), Ok(Output::Remove));
    let e = FieldEditor::open(
        EditKind::Resource(ResKind::Image),
        PropKey::value("Skin"),
        "Skin",
        Some("Fehlt"),
        None,
        None,
        &res,
        false,
        0,
    );
    assert_eq!(e.options.last().map(String::as_str), Some("Fehlt"));
}
