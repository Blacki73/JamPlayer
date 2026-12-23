use super::testdata as td;
use super::*;
use crate::edit::{History, Step};
use crate::testskin;

fn pixels(data: &[u8]) -> (u32, u32, Vec<u8>) {
    let img = read_image(data).unwrap();
    let p = img.pixels.unwrap();
    (p.width, p.height, p.data)
}

/// Import je Bildart: PNG mit Alpha, JPEG, BMP 24/32 Bit, ACLIMG32 unverändert.
#[test]
fn import_images() {
    let rgba = td::pattern(5, 3, true);
    let i = import_bytes("Stern.png", &td::png(5, 3, &rgba)).unwrap();
    assert_eq!((i.kind, i.name.as_str()), (ResourceKind::Image, "Stern"));
    let want = Surface::from_rgba(5, 3, &rgba).unwrap();
    assert_eq!(pixels(&i.data), (5, 3, want.data().to_vec()));
    // gespeichert nach Spec: ACLIMG32, ein Einzelbild, Stretch, 96 dpi
    let img = read_image(&i.data).unwrap();
    assert_eq!(img.frame_count(), 1);
    assert_eq!(img.xdpi, Some(96));
    assert_eq!(img.draw.unwrap().flags.0, 1);
    assert_eq!(img.pixels.as_ref().unwrap().format, 3);
    // JPEG (Graustufen 192)
    let j = import_bytes("grau.jpg", &td::jpeg_gray192()).unwrap();
    let (w, h, px) = pixels(&j.data);
    assert_eq!((w, h), (8, 8));
    for p in px.as_chunks::<4>().0 {
        assert!(p[0].abs_diff(192) <= 1 && p[3] == 255, "{p:?}");
    }
    assert_eq!(read_image(&j.data).unwrap().pixels.unwrap().format, 2);
    // BMP 24 Bit (deckend) und 32 Bit (Alpha)
    let opaque = td::pattern(3, 2, false);
    let b = import_bytes("b24.bmp", &td::bmp(3, 2, &opaque, 24)).unwrap();
    assert_eq!(
        pixels(&b.data).2,
        Surface::from_rgba(3, 2, &opaque).unwrap().data()
    );
    let b = import_bytes("b32.bmp", &td::bmp(5, 3, &rgba, 32)).unwrap();
    assert_eq!(pixels(&b.data).2, want.data());
    // ACLIMG32 unverändert übernommen
    let raw = i.data.clone();
    let a = import_bytes("Stern.img", &raw).unwrap();
    assert_eq!(a.data, raw);
    // kaputt
    assert!(import_bytes("x.png", b"\x89PNG\r\n\x1a\nkaputt")
        .unwrap_err()
        .contains("Bild"));
}

/// Schriften (nur TrueType-Umrisse) und Skripte (FSXMLBIN oder seit Z5 Quelltext); Ablehnungen
/// mit Begründung.
#[test]
fn import_fonts_scripts_and_rejects() {
    let f = import_bytes("Meine.ttf", &td::ttf("Meine Schrift")).unwrap();
    assert_eq!((f.kind, f.name.as_str()), (ResourceKind::Font, "Meine"));
    let mut cff = td::ttf("X");
    cff[..4].copy_from_slice(b"OTTO");
    assert!(import_bytes("x.otf", &cff)
        .unwrap_err()
        .contains("TrueType"));
    let mut ttc = td::ttf("X");
    ttc[..4].copy_from_slice(b"ttcf");
    assert!(import_bytes("x.ttc", &ttc).is_err());
    let mut bad = td::ttf("X");
    bad.truncate(20);
    assert!(import_bytes("x.ttf", &bad).is_err());
    let s = import_bytes("Klick2.script", &td::script(&["Logo"])).unwrap();
    assert_eq!((s.kind, s.name.as_str()), (ResourceKind::Script, "Klick2"));
    // Z5: Quelltext wird übersetzt (Text bleibt für den Verlauf), Fehler mit Zeile und Spalte
    let src = "\u{FEFF}procedure Execute;\r\n{ Kommentar }\r\nbegin\r\nend;\r\n";
    let q = import_bytes("q.pas", src.as_bytes()).unwrap();
    assert_eq!((q.kind, q.name.as_str()), (ResourceKind::Script, "q"));
    assert_eq!(
        q.source.as_deref(),
        Some("procedure Execute;\n{ Kommentar }\nbegin\nend;\n")
    );
    assert!(jam_skin_format::script::read_program(&q.data).is_ok());
    let e = import_bytes("q.script", b"procedure Execute;\nbegin\n  x = 1;\nend;").unwrap_err();
    assert!(e.contains("Quelltext, Zeile 3"), "{e}");
    assert!(import_bytes("x.txt", b"hallo")
        .unwrap_err()
        .contains("Format"));
}

/// Vormultiplizieren und Zurückrechnen ist für gespeicherte Werte verlustfrei (Export-Round-Trip).
#[test]
fn premultiply_roundtrip_is_exact() {
    for a in 0..=255u32 {
        for p in 0..=a {
            let px = [p as u8, 0, 0, a as u8];
            let s = Surface::from_data(1, 1, px.to_vec()).unwrap();
            let back = Surface::from_rgba(1, 1, &s.to_rgba()).unwrap();
            assert_eq!(back.data(), &px, "a={a} p={p}");
        }
    }
}

/// Export: Bilder als PNG (Pixel gleich nach Import) bzw. unverändert (Bytes gleich).
#[test]
fn export_roundtrip() {
    let skin = testskin::skin();
    for r in &skin.resources {
        let bytes = export_bytes(r, true).unwrap();
        let file = export_file_name(r, true);
        match r.kind {
            ResourceKind::Image => {
                assert!(file.ends_with(".png"), "{file}");
                let back = import_bytes(&file, &bytes).unwrap();
                assert_eq!(back.name, r.name);
                assert_eq!(pixels(&back.data).2, pixels(&r.data).2);
                // Originalformat: Bytes gleich
                let raw = export_bytes(r, false).unwrap();
                assert_eq!(export_file_name(r, false), format!("{}.img", r.name));
                assert_eq!(
                    import_bytes(&export_file_name(r, false), &raw)
                        .unwrap()
                        .data,
                    r.data
                );
            }
            ResourceKind::Layout => {
                assert!(String::from_utf8(bytes).unwrap().starts_with('<'));
            }
            _ => assert_eq!(bytes, r.data),
        }
    }
    let font = Resource {
        kind: ResourceKind::Font,
        name: "Meine.ttf".into(),
        data: td::ttf("M"),
    };
    assert_eq!(export_file_name(&font, true), "Meine.ttf");
    assert_eq!(
        import_bytes("Meine.ttf", &export_bytes(&font, true).unwrap())
            .unwrap()
            .data,
        font.data
    );
    let odd = Resource {
        kind: ResourceKind::Script,
        name: "a/b:c".into(),
        data: td::script(&[]),
    };
    assert_eq!(export_file_name(&odd, true), "a_b_c.script");
}

/// Eindeutige Namen: Bilder teilen einen Namensraum, ohne Groß-/Kleinschreibung.
#[test]
fn unique_names() {
    let skin = testskin::skin();
    assert!(name_taken(&skin, ResourceKind::Image, "bg", None).is_some());
    assert!(name_taken(&skin, ResourceKind::Bitmap, "BTN", None).is_some());
    assert!(name_taken(&skin, ResourceKind::Script, "Bg", None).is_none());
    assert_eq!(unique_name(&skin, ResourceKind::Image, "Bg", &[]), "Bg3");
    assert_eq!(unique_name(&skin, ResourceKind::Image, "Neu", &[]), "Neu");
    assert_eq!(
        unique_name(&skin, ResourceKind::Image, "Neu", &["neu".into()]),
        "Neu2"
    );
    assert_eq!(unique_name(&skin, ResourceKind::Image, "Btn", &[]), "Btn2");
    assert!(valid_res_name("a/b").is_err() && valid_res_name(" ").is_err());
    assert!(valid_res_name("Skin.Button-120").is_ok());
}

/// „Möglicherweise genutzt“: Sprache, Formularskript, DPI-Variante, Bild/Beschreibung,
/// Text in Skripten; sonst nichts.
#[test]
fn possibly_used_rules() {
    let mut skin = testskin::skin();
    let push = |skin: &mut Skin, kind, name: &str, data: Vec<u8>| {
        skin.resources.push(Resource {
            kind,
            name: name.into(),
            data,
        });
        skin.resources.len() - 1
    };
    let forms = vec!["AIMPMainForm".to_owned(), "SecondForm".to_owned()];
    let png = import_bytes("x.png", &td::png(1, 1, &[1, 2, 3, 255]))
        .unwrap()
        .data;
    let lang = push(
        &mut skin,
        ResourceKind::Language,
        "English",
        vec![0xFF, 0xFE],
    );
    let fs = push(
        &mut skin,
        ResourceKind::Script,
        "aimpmainform",
        td::script(&[]),
    );
    let dpi = push(&mut skin, ResourceKind::Image, "Unused-144", png.clone());
    let lone_dpi = push(&mut skin, ResourceKind::Image, "Fehlt-120", png.clone());
    let set = push(&mut skin, ResourceKind::ImageSet, "Btn", Vec::new());
    let by_script = push(&mut skin, ResourceKind::Image, "Theme.Dark", png.clone());
    let plain = push(&mut skin, ResourceKind::Image, "Nix", png);
    let font_id = push(
        &mut skin,
        ResourceKind::Font,
        "Skin.Fonts.Buttons",
        Vec::new(),
    );
    let not_id = push(&mut skin, ResourceKind::Font, "MySkin.FontsX", Vec::new());
    push(
        &mut skin,
        ResourceKind::Script,
        "ThemeSwitcher",
        td::script(&["Theme.", "ok"]),
    );
    let lits = script_literals(&skin);
    assert!(lits.contains(&"Theme.".to_owned()) && lits.contains(&"ok".to_owned()));
    let why = |i| possibly_used(&skin, i, &forms, &lits);
    assert!(why(lang).unwrap().contains("Sprach"));
    assert!(why(fs).unwrap().contains("Formular"));
    assert!(why(dpi).unwrap().contains("„Unused“"), "{:?}", why(dpi));
    assert_eq!(why(lone_dpi), None);
    assert!(why(set).is_some());
    assert!(why(by_script).unwrap().contains("Theme."));
    assert_eq!(why(plain), None);
    assert!(
        why(font_id).unwrap().contains("Ressourcen-ID"),
        "{:?}",
        why(font_id)
    );
    assert_eq!(why(not_id), None);
    // kurzer Text (< 3 Zeichen) zählt nicht
    assert_eq!(
        why(skin
            .resources
            .iter()
            .position(|r| r.name == "Unused")
            .unwrap()),
        None
    );
}

/// Umbenennen: Verweise in Formularen und Schema nachgezogen, Stellen gemeldet; Schriften nur
/// Hinweis; Skript-Ereignisse; Undo stellt alles wieder her.
#[test]
fn rename_with_links() {
    let mut skin = testskin::skin();
    let orig = skin.clone();
    let btn = skin.resources.iter().position(|r| r.name == "Btn").unwrap();
    let (changes, places) = rename(&skin, btn, "Knopf").unwrap();
    let labels: Vec<String> = places.iter().map(Place::label).collect();
    assert_eq!(
        labels,
        [
            "AIMPMainForm / Play / Skin",
            "AIMPMainForm / Inner / Skin",
            "AIMPMainForm / Bar / Skin"
        ]
    );
    let mut h = History::default();
    h.push(&mut skin, Step::new("x", changes));
    assert_eq!(skin.resources[btn].name, "Knopf");
    let main = skin
        .resources
        .iter()
        .find(|r| r.name == "AIMPMainForm")
        .unwrap();
    let (_, root) = edit::read_doc(&main.data).unwrap();
    let text = jam_skin_format::xml::write_text_xml(&root);
    assert_eq!(text.matches("\"Knopf\"").count(), 3, "{text}");
    assert!(!text.contains("\"Btn\""));
    // Schema: Logo = Bg2
    let bg2 = skin.resources.iter().position(|r| r.name == "Bg2").unwrap();
    let (_, places) = rename(&skin, bg2, "Hinter").unwrap();
    let labels: Vec<String> = places.iter().map(Place::label).collect();
    assert!(
        labels.contains(&"SecondForm / Other / Texture".to_owned()),
        "{labels:?}"
    );
    assert!(
        labels.contains(&"Schema / misc.Logo".to_owned()),
        "{labels:?}"
    );
    // Skript: Ereignis OnClick
    let k = skin
        .resources
        .iter()
        .position(|r| r.name == "Klick")
        .unwrap();
    let (_, places) = rename(&skin, k, "Druck").unwrap();
    assert_eq!(places.len(), 1);
    assert_eq!(places[0].property, "OnClick");
    // vergeben / ungültig
    assert!(rename(&skin, k, "Bg").is_ok(), "anderer Namensraum");
    assert!(rename(&skin, btn, "bg").unwrap_err().contains("vergeben"));
    assert!(rename(&skin, btn, "").is_err());
    // Hinweise
    let mut s2 = skin.clone();
    s2.resources.push(Resource {
        kind: ResourceKind::Script,
        name: "S".into(),
        data: td::script(&["Knopf"]),
    });
    let notes = rename_notes(&s2, btn, &[]);
    assert!(notes.iter().any(|n| n.contains('S')), "{notes:?}");
    h.undo(&mut skin);
    assert_eq!(skin, orig);
}

/// Löschen mehrerer Ressourcen in einem Schritt (absteigende Indizes), Undo.
#[test]
fn delete_many_undo() {
    let mut skin = testskin::skin();
    let orig = skin.clone();
    let idx: Vec<usize> = ["Unused", "Bg2", "Klick"]
        .iter()
        .map(|n| skin.resources.iter().position(|r| r.name == *n).unwrap())
        .collect();
    let ch = delete_changes(&skin, &idx);
    assert!(ch.windows(2).all(|w| w[0].index > w[1].index));
    let mut h = History::default();
    h.push(&mut skin, Step::new("x", ch));
    assert_eq!(skin.resources.len(), orig.resources.len() - 3);
    assert!(!skin.resources.iter().any(|r| r.name == "Bg2"));
    h.undo(&mut skin);
    assert_eq!(skin, orig);
    assert_eq!(pascal_literal("'It''s'#33"), Some("It's!".into()));
    assert_eq!(pascal_literal("x"), None);
}
