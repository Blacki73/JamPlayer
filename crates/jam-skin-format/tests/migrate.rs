//! Umwandlung alter Skins (`docs/spec/skin-migration.md` v0.1), Testfälle 1–4, 6, 7.
//! Alle Daten synthetisch. Mit `JAM_SKIN_TEST_OUT_ACS4=<pfad>` bzw. `JAM_SKIN_TEST_OUT_ACS3A=<pfad>`
//! werden die Testdateien zusätzlich geschrieben (für `skin-dump --write-acs5`).

mod common;

use common::*;
use jam_skin_format::image::{read_image, ImageFormat};
use jam_skin_format::migrate::{migrate_skin, parse_color, tcolor_to_argb, STAGE1_MESSAGE};
use jam_skin_format::xml::{read_any, read_text_xml, write_text_xml, Element, XmlEncoding};
use jam_skin_format::{
    read_skin, write_acs5, ContainerFormat, Error, Resource, ResourceIndex, ResourceKind, Skin,
};

/// ACS3/ACS4-Archiv aus (Name, Daten).
fn archive_of(res: &[(&str, &[u8])]) -> Vec<u8> {
    let mut area = Vec::new();
    let mut entries = Vec::new();
    for (n, d) in res {
        entries.push((*n, area.len() as u32, d.len() as u32));
        area.extend_from_slice(d);
    }
    archive(&entries, &area)
}

fn acs4_of(res: &[(&str, &[u8])]) -> Vec<u8> {
    let arc = archive_of(res);
    let info = info_block("Alt", "Ich", "", None);
    acs3_file(Variant::Acs4, 3, Some(&info), arc.len() as u32, &zlib(&arc))
}

/// ASEIMG32 mit n Einzelbildern (je 1×1 Pixel) und Byte 22/23.
fn ase(n: u16, b22: u8, b23: u8) -> Vec<u8> {
    let px = test_pixels(u32::from(n), 1);
    let table = vec![1u8; n as usize];
    let mut d = legacy_img(
        b"ASEIMG32",
        u32::from(n),
        1,
        n,
        0,
        [0; 4],
        0,
        [0; 4],
        0,
        &px,
        &table,
    );
    d[22] = b22;
    d[23] = b23;
    d
}

fn xml(text: &str) -> Vec<u8> {
    text.as_bytes().to_vec()
}

fn skin_of(format: ContainerFormat, res: Vec<(ResourceKind, &str, Vec<u8>)>) -> Skin {
    let mut s = Skin::new(None);
    s.format = format;
    for (kind, name, data) in res {
        s.resources.push(Resource {
            kind,
            name: name.into(),
            data,
        });
    }
    s
}

fn doc(skin: &Skin, name: &str) -> Element {
    let r = skin.get(ResourceKind::Layout, name).expect(name);
    let (enc, d) = read_any(&r.data).unwrap();
    assert_eq!(enc, XmlEncoding::Text);
    d.into_single_root().unwrap()
}

fn find<'a>(el: &'a Element, name: &str) -> Option<&'a Element> {
    if el.get_attr("name") == Some(name) {
        return Some(el);
    }
    el.children.iter().find_map(|c| find(c, name))
}

fn props(obj: &Element) -> Vec<(String, String)> {
    obj.children_named("properties")
        .flat_map(|p| p.children_named("property"))
        .map(|p| {
            (
                p.get_attr("name").unwrap_or("").to_owned(),
                p.get_attr("value").unwrap_or("").to_owned(),
            )
        })
        .collect()
}

fn prop<'a>(obj: &'a Element, name: &str) -> Option<&'a Element> {
    obj.children_named("properties")
        .flat_map(|p| p.children_named("property"))
        .find(|p| p.get_attr("name") == Some(name))
}

const SCRIPT: &[u8] = b"FSXMLBIN\x01\x02\x03";
const LNG: &[u8] = &[0xFF, 0xFE, b'[', 0, b']', 0];

/// Testfall 1: Namen, Typen, Sortierung, Verweise.
#[test]
fn names_types_and_references() {
    let layout = xml(
        r#"<layout><items><item class="LayoutTexture" name="T"><properties><property name="Skin" value="B.Skin.img"/><property name="OnClick" value="A.script"/></properties></item></items></layout>"#,
    );
    let schema = xml(r#"<skin><localizations default="English.lng"/></skin>"#);
    let img = ase(4, 0, 0);
    let file = acs4_of(&[
        ("A.xml", &layout),
        ("A.script", SCRIPT),
        ("B.Skin.img", &img),
        ("English.lng", LNG),
        ("Schema.xml", &schema),
    ]);
    // Für skin-dump --write-acs5 (nur eigene synthetische Datei)
    if let Ok(p) = std::env::var("JAM_SKIN_TEST_OUT_ACS4") {
        std::fs::write(p, &file).unwrap();
    }
    let loaded = read_skin(&file).unwrap();
    assert_eq!(loaded.skin.compatibility_mode, Some(4));
    // Verweis löst sich vor und nach der Umwandlung auf
    let r = loaded.skin.resolve(Some(ResourceKind::Image), "B.Skin.img");
    assert_eq!(r.unwrap().name, "B.Skin.img");
    assert_eq!(
        loaded.skin.resolve(None, "b.skin").unwrap().name,
        "B.Skin.img"
    );

    let m = migrate_skin(&loaded.skin).unwrap();
    assert!(m.warnings.is_empty(), "{:?}", m.warnings);
    let s = &m.skin;
    assert_eq!(s.format, ContainerFormat::Acs5);
    assert_eq!(s.compatibility_mode, Some(4));
    let keys: Vec<(u8, &str)> = s
        .resources
        .iter()
        .map(|r| (r.kind.code().unwrap(), r.name.as_str()))
        .collect();
    assert_eq!(
        keys,
        vec![
            (1, "B.Skin"),
            (3, "A"),
            (3, "Schema"),
            (6, "English"),
            (7, "A")
        ]
    );
    // Verweise ohne Endung
    let a = doc(s, "A");
    let t = find(&a, "T").unwrap();
    assert_eq!(prop(t, "Skin").unwrap().get_attr("value"), Some("B.Skin"));
    assert_eq!(prop(t, "OnClick").unwrap().get_attr("value"), Some("A"));
    assert!(s.resolve(Some(ResourceKind::Image), "B.Skin.img").is_some());
    let sc = doc(s, "Schema");
    assert_eq!(sc.get_attr("CompatibilityMode"), Some("4"));
    assert_eq!(
        sc.children[0].get_attr("default"),
        Some("English"),
        "localizations default ohne Endung"
    );
    // Bild nach ACLIMG32
    let img = read_image(&s.resources[0].data).unwrap();
    assert_eq!(img.source, ImageFormat::Aclimg32);
    assert_eq!(img.frame_count(), 4);
    assert!(img.fram.is_some() && img.xdpi == Some(96));
    // Dokumente als Text-XML mit CR LF und Tabulatoren
    let text = std::str::from_utf8(&s.get(ResourceKind::Layout, "A").unwrap().data).unwrap();
    assert!(text.starts_with("<?xml version=\"1.0\" encoding=\"utf-8\"?>\r\n<layout>\r\n\t<items>"));
    assert!(!text.replace("\r\n", "").contains('\n'));

    // Schreiben und Wiederlesen: Stufe aus dem Schema
    let w = write_acs5(s, &[5u8; 16]).unwrap();
    assert!(w.warnings.is_empty());
    let back = read_skin(&w.data).unwrap().skin;
    assert_eq!(back.compatibility_mode, Some(4));
    assert_eq!(back.resources, s.resources);
    // ACS5 bleibt bei der Umwandlung unverändert
    assert_eq!(migrate_skin(&back).unwrap().skin, back);
}

/// Testfall 2: Klassen und ClipChildren (§4.1, §4.2).
#[test]
fn classes_and_clip_children() {
    let layout = xml(concat!(
        r#"<layout><items>"#,
        r#"<item class="LayoutContainer" name="C1"><properties><property name="Alignment" value="laClient"/></properties>"#,
        r#"<controls>"#,
        r#"<control class="SliderHorizontal" name="Seek"><properties><property name="Bindings"><link Source="prvPlayerState" SourcePin="Position" TargetPin="Value"/></property></properties></control>"#,
        r#"<control class="SliderHorizontal" name="Vol"><properties><property name="Bindings"><link Source="prvVolume" SourcePin="Value" TargetPin="Value"/></property></properties></control>"#,
        r#"<control class="SliderVertical" name="Bal"/>"#,
        r#"<control class="ScrollBarHorizontal" name="SH"><properties/></control>"#,
        r#"<control class="ScrollBarVertical" name="SV"><properties/></control>"#,
        r#"<control class="PlaylistTabs" name="Tabs"><properties><property name="Bindings"><link Source="X" SourcePin="Y" TargetPin="Z"/></property></properties></control>"#,
        r#"<control class="Playlist" name="PL"/>"#,
        r#"<control class="Label" name="Lbl"><properties><property name="Bindings"><link Source="PL" SourcePin="Scrolling" TargetPin="Value"/><link Source="prvSleepTime" SourcePin="Time" TargetPin="Text"/><link Source="Lbl" SourcePin="Scrolling" TargetPin="Value"/></property></properties></control>"#,
        r#"</controls></item>"#,
        r#"<item class="LayoutTexture" name="C2"><properties><property name="ClipChildren" value="False"/></properties></item>"#,
        r#"<item class="LayoutTabbedGroup" name="C3"><properties><property name="ClipChildrens" value="False"/></properties></item>"#,
        r#"<item class="LayoutScrollView" name="C4"/>"#,
        r#"<item class="LayoutSplitView" name="C5"/>"#,
        r#"<item class="LayoutItem" name="C6"/>"#,
        r#"<item class="LayoutDockSite" name="C7"><properties><property name="ControlName" value="F1"/></properties></item>"#,
        r#"<item class="SpectrumDisplay" name="Sp"><properties><property name="PeakSegmentation" value="2"/><property name="PopupMenu" value="pm"/><property name="Color" value="6202623"/><property name="PeakColor" value="4294967295"/></properties></item>"#,
        r#"<item class="EqualizerDisplay" name="Eq"><properties><property name="ColorCurve" value="0"/><property name="ColorPreamp" value="-14606047"/></properties></item>"#,
        r#"</items></layout>"#
    ));
    let s = skin_of(
        ContainerFormat::Acs4,
        vec![(ResourceKind::Layout, "Main.xml", layout)],
    );
    let m = migrate_skin(&s).unwrap();
    let d = doc(&m.skin, "Main");
    let class = |n: &str| find(&d, n).unwrap().get_attr("class").unwrap().to_owned();
    assert_eq!(class("Seek"), "SeekBar");
    assert_eq!(class("Vol"), "Slider");
    assert_eq!(class("Bal"), "Slider");
    assert_eq!(class("SH"), "ScrollBar");
    assert_eq!(class("SV"), "ScrollBar");
    assert_eq!(class("Tabs"), "TabControl");
    let last = |n: &str| props(find(&d, n).unwrap()).last().cloned().unwrap();
    assert_eq!(last("Seek"), ("Orientation".into(), "oHorizontal".into()));
    assert_eq!(last("Bal"), ("Orientation".into(), "oVertical".into()));
    assert_eq!(last("SV"), ("Orientation".into(), "oVertical".into()));
    // TabControl: Link angehängt
    let tabs = find(&d, "Tabs").unwrap();
    let links: Vec<_> = prop(tabs, "Bindings")
        .unwrap()
        .children_named("link")
        .collect();
    assert_eq!(links.len(), 2);
    assert_eq!(
        links[1].attributes,
        vec![
            ("Source".to_owned(), "prvPlaylistManager".to_owned()),
            ("SourcePin".into(), "Action".into()),
            ("TargetPin".into(), "Action".into())
        ]
    );
    // §4.6 Bindings
    let lbl: Vec<_> = prop(find(&d, "Lbl").unwrap(), "Bindings")
        .unwrap()
        .children_named("link")
        .collect();
    assert_eq!(lbl[0].get_attr("SourcePin"), Some("Viewport"));
    assert_eq!(lbl[1].get_attr("Source"), Some("prvScheduler"));
    assert_eq!(lbl[1].get_attr("SourcePin"), Some("Time"));
    assert_eq!(
        lbl[2].get_attr("SourcePin"),
        Some("Viewport"),
        "v0.2: ohne Bedingung an die Quelle"
    );
    // ClipChildren
    let clip = |n: &str| {
        prop(find(&d, n).unwrap(), "ClipChildren")
            .and_then(|p| p.get_attr("value"))
            .map(str::to_owned)
    };
    assert_eq!(clip("C1").as_deref(), Some("True"));
    assert_eq!(
        clip("C2").as_deref(),
        Some("False"),
        "vorhandener Wert bleibt"
    );
    assert_eq!(
        clip("C3").as_deref(),
        Some("False"),
        "ClipChildrens umbenannt"
    );
    assert!(prop(find(&d, "C3").unwrap(), "ClipChildrens").is_none());
    for n in ["C4", "C5", "C6", "C7"] {
        assert_eq!(clip(n).as_deref(), Some("True"), "{n}");
    }
    assert_eq!(clip("Seek"), None, "nur Layout-Klassen");
    assert_eq!(
        props(find(&d, "C1").unwrap()),
        vec![
            ("Alignment".to_owned(), "laClient".to_owned()),
            ("ClipChildren".into(), "True".into())
        ]
    );
    // Umbenennungen und Farben
    // v0.2: AllowedForms mit default und Kindelement form
    let af = prop(find(&d, "C7").unwrap(), "AllowedForms").unwrap();
    assert_eq!(
        af.attributes,
        vec![
            ("name".to_owned(), "AllowedForms".to_owned()),
            ("value".into(), "F1".into()),
            ("default".into(), "F1".into())
        ]
    );
    assert_eq!(af.children, vec![Element::new("form").attr("name", "F1")]);
    assert!(write_text_xml(af).contains("default=\"F1\">\r\n\t<form name=\"F1\"/>\r\n</property>"));
    // v0.2: PopupMenu bleibt bei Stufe 4
    let sp = find(&d, "Sp").unwrap();
    assert_eq!(
        props(sp),
        vec![
            ("PeakColumnsSegmentation".to_owned(), "2".to_owned()),
            ("PopupMenu".into(), "pm".into()),
            ("Color".into(), "-23458".into()),
            ("PeakColor".into(), "4294967295".into())
        ]
    );
    // … und entfällt bei Stufe 2
    let mut s2 = s.clone();
    s2.format = ContainerFormat::Acs3B;
    let d2 = doc(&migrate_skin(&s2).unwrap().skin, "Main");
    assert!(prop(find(&d2, "Sp").unwrap(), "PopupMenu").is_none());
    assert!(prop(find(&d2, "Sp").unwrap(), "PeakColumnsSegmentation").is_some());
    let eq = find(&d, "Eq").unwrap();
    assert_eq!(
        prop(eq, "ColorCurve").unwrap().get_attr("value"),
        Some("-16777216")
    );
    assert_eq!(
        prop(eq, "ColorPreamp").unwrap().get_attr("value"),
        Some("-14606047")
    );
}

/// Testfall 3: FramesPerState aus dem ASEIMG32-Kopf (nur Stufe 2); §4.4 Zusatzattribute.
#[test]
fn frames_per_state() {
    let cases: [(u16, u8, u8, &str); 7] = [
        (4, 0, 0, "4"),
        (3, 0, 0, "4"),
        (6, 0, 0, "3"),
        (8, 0, 0, "4"),
        (5, 1, 4, "4"),
        (9, 1, 8, "4"),
        (7, 1, 6, "3"),
    ];
    let mut res = Vec::new();
    let mut controls = String::new();
    let names: Vec<String> = (0..cases.len()).map(|i| format!("Btn{i}.img")).collect();
    for (i, (n, b22, b23, _)) in cases.iter().enumerate() {
        res.push((ResourceKind::Image, names[i].as_str(), ase(*n, *b22, *b23)));
        let class = if i % 2 == 0 { "Button" } else { "Switch" };
        controls.push_str(&format!(
            r#"<control class="{class}" name="B{i}"><properties><property name="Skin" value="Btn{i}"/></properties></control>"#
        ));
    }
    res.push((ResourceKind::Image, "Cover.img", ase(3, 0, 0)));
    res.push((ResourceKind::Image, "Line.img", ase(2, 0, 0)));
    controls.push_str(concat!(
        r#"<control class="Button" name="Has"><properties><property name="Skin" value="Btn2"/><property name="FramesPerState" value="7"/></properties></control>"#,
        r#"<control class="Button" name="Missing"><properties><property name="Skin" value="Nope"/></properties></control>"#,
        r#"<control class="CoverArtDisplay" name="Cov"><properties><property name="Skin" value="Cover.img"/></properties></control>"#,
        r#"<control class="RunningLine" name="RL"><properties><property name="Skin" value="Line"/></properties></control>"#,
        r#"<control class="VisualDisplay" name="VD"><properties><property name="Skin" value="Cover"/></properties></control>"#,
    ));
    let layout = format!("<layout><controls>{controls}</controls></layout>");
    res.push((ResourceKind::Layout, "Main.xml", layout.into_bytes()));
    let s2 = skin_of(ContainerFormat::Acs3B, res.clone());
    let m = migrate_skin(&s2).unwrap();
    let d = doc(&m.skin, "Main");
    for (i, (.., want)) in cases.iter().enumerate() {
        let b = find(&d, &format!("B{i}")).unwrap();
        assert_eq!(
            props(b).last().unwrap(),
            &("FramesPerState".to_owned(), want.to_string()),
            "Fall {i}"
        );
    }
    let fps = |n: &str| {
        prop(find(&d, n).unwrap(), "FramesPerState")
            .and_then(|p| p.get_attr("value"))
            .map(str::to_owned)
    };
    assert_eq!(fps("Has").as_deref(), Some("7"), "vorhandener Wert bleibt");
    assert_eq!(fps("Missing"), None);
    // „Nope“ nicht gefunden, kein Schema-Dokument
    assert_eq!(m.warnings.len(), 2, "{:?}", m.warnings);
    let skin_attrs = |n: &str| {
        prop(find(&d, n).unwrap(), "Skin")
            .unwrap()
            .attributes
            .clone()
    };
    assert_eq!(
        skin_attrs("Cov")[2..],
        [
            ("CoverFrame".to_owned(), "2".to_owned()),
            ("MaskFrame".into(), "3".into()),
            ("MaskMode".into(), "1".into())
        ]
    );
    assert_eq!(
        skin_attrs("RL")[2..],
        [("CoverFrame".to_owned(), "1".to_owned())]
    );
    assert_eq!(skin_attrs("VD").len(), 2, "3 Einzelbilder: nichts ergänzt");

    // Stufe 4: nichts ergänzt
    let s4 = skin_of(ContainerFormat::Acs4, res);
    let d4 = doc(&migrate_skin(&s4).unwrap().skin, "Main");
    assert!(prop(find(&d4, "B0").unwrap(), "FramesPerState").is_none());
    assert_eq!(
        prop(find(&d4, "Cov").unwrap(), "Skin")
            .unwrap()
            .attributes
            .len(),
        2
    );
}

/// Testfall 4: Farben (§4.5) und Schema (§4.7).
#[test]
fn colors_and_schema() {
    assert_eq!(tcolor_to_argb(6_202_623, 255) as i32, -23458);
    assert_eq!(tcolor_to_argb(0, 255) as i32, -16_777_216);
    assert_eq!(tcolor_to_argb(16_119_285, 189), 3_187_013_109);
    assert_eq!(parse_color("-14606047"), Some((0xFF21_2121, false)));
    assert_eq!(parse_color("16777215"), Some((0xFF_FFFF, true)));
    assert_eq!(parse_color("16777216"), Some((0x100_0000, false)));
    assert_eq!(parse_color("x"), None);
    let schema = xml(concat!(
        r#"<skin AllowColoration="0"><properties>"#,
        r#"<menu><property name="TextureScrollBar" value="m1"/><property name="TextureScrollBarThumb" value="m2"/></menu>"#,
        r#"<misc><property name="StyleFilterBox"><property name="StyleButton"><property name="TextColor" value="1"/><property name="TextColorHover" value="2"/><property name="TextColorPressed" value="3"/><property name="TextColorDisabled" value="4"/></property></property></misc>"#,
        r#"</properties></skin>"#
    ));
    let layout = xml(concat!(
        r#"<layout><controls><control class="Label" name="L"><properties>"#,
        r#"<property name="Font"><property name="Shadow"><property name="Color" value="16119285"/><property name="ColorAlpha" value="189"/></property></property>"#,
        r#"<property name="Font2"><property name="Shadow"><property name="Color" value="4288256409"/><property name="ColorAlpha" value="255"/></property></property>"#,
        r#"<property name="Font3"><property name="Shadow"><property name="Color" value="0"/></property></property>"#,
        r#"</properties></control>"#,
        r#"<control class="Playlist" name="P"><properties><property name="Resources"><property name="BackgroundColor" value="2171169"/><property name="Skin" value="a"/><property name="SkinMarks" value="b"/><property name="SkinSwitches" value="c"/></property></properties></control>"#,
        r#"</controls></layout>"#
    ));
    let s = skin_of(
        ContainerFormat::Acs3B,
        vec![
            (ResourceKind::Layout, "Schema.xml", schema),
            (ResourceKind::Layout, "Main.xml", layout),
        ],
    );
    let m = migrate_skin(&s).unwrap();
    let sc = doc(&m.skin, "Schema");
    assert_eq!(
        sc.attributes,
        vec![
            ("AllowColoration".to_owned(), "0".to_owned()),
            ("CompatibilityMode".into(), "2".into()),
            ("ID".into(), "".into())
        ]
    );
    let menu = &sc.children[0].children[0];
    let names: Vec<_> = menu
        .children
        .iter()
        .map(|p| p.get_attr("name").unwrap())
        .collect();
    assert_eq!(names, ["TextureListScrollBar", "TextureListScrollBarThumb"]);
    let btn = &sc.children[0].children[1].children[0].children[0];
    let names: Vec<_> = btn
        .children
        .iter()
        .map(|p| p.get_attr("name").unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "ColorText",
            "ColorTextHover",
            "ColorTextPressed",
            "ColorTextDisabled"
        ]
    );

    let d = doc(&m.skin, "Main");
    let l = find(&d, "L").unwrap();
    let shadow = |font: &str| {
        let s = &prop(l, font).unwrap().children[0];
        s.children
            .iter()
            .map(|p| {
                (
                    p.get_attr("name").unwrap().to_owned(),
                    p.get_attr("value").unwrap().to_owned(),
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(
        shadow("Font"),
        [("Color".to_owned(), "3187013109".to_owned())]
    );
    assert_eq!(
        shadow("Font2"),
        [("Color".to_owned(), "4288256409".to_owned())],
        "ARGB bleibt"
    );
    assert_eq!(
        shadow("Font3"),
        [("Color".to_owned(), "4278190080".to_owned())]
    );
    let res = &prop(find(&d, "P").unwrap(), "Resources").unwrap().children;
    let got: Vec<_> = res
        .iter()
        .map(|p| (p.get_attr("name").unwrap(), p.get_attr("value").unwrap()))
        .collect();
    assert_eq!(
        got,
        [
            ("BackgroundColor", "-14606047"),
            ("Background", "a"),
            ("ItemMarks", "b"),
            ("ItemSwitches", "c")
        ]
    );
    // Stufe 4: kein AllowColoration/ID, Resources-Namen bleiben
    let mut s4 = s.clone();
    s4.format = ContainerFormat::Acs4;
    let m4 = migrate_skin(&s4).unwrap();
    let sc4 = doc(&m4.skin, "Schema");
    assert_eq!(sc4.get_attr("ID"), None);
    assert_eq!(sc4.get_attr("CompatibilityMode"), Some("4"));
    let d4 = doc(&m4.skin, "Main");
    assert!(prop(find(&d4, "P").unwrap(), "Resources")
        .unwrap()
        .children
        .iter()
        .any(|p| p.get_attr("name") == Some("SkinMarks")));
}

/// Testfall 6: ACS2 (Stufe 1) wird mit klarer Meldung abgelehnt (kein Absturz). ACS3
/// Variante A wird seit `skin-legacy-aimp2.md` v0.2 umgewandelt (Schritt 4l): auch ohne
/// lesbare `main.ini` kein Fehler, nur Warnungen.
#[test]
fn stage1_rejected() {
    let s = skin_of(
        ContainerFormat::Acs2 { version: 3 },
        vec![(ResourceKind::Unclassified, "main.ini", b"[x]".to_vec())],
    );
    match migrate_skin(&s) {
        Err(Error::Unsupported(m)) => assert_eq!(m, STAGE1_MESSAGE),
        other => panic!("{other:?}"),
    }
    // ACS3 Variante A aus einer Datei
    let arc = archive_of(&[("main.ini", b"[Main]")]);
    let f = acs3_file(Variant::A, 9, None, 0, &zlib(&arc));
    if let Ok(p) = std::env::var("JAM_SKIN_TEST_OUT_ACS3A") {
        std::fs::write(p, &f).unwrap();
    }
    let l = read_skin(&f).unwrap();
    assert_eq!(l.skin.compatibility_mode, Some(1));
    let m = migrate_skin(&l.skin).unwrap();
    assert_eq!(m.skin.compatibility_mode, Some(1));
    assert!(m.skin.resources.iter().any(|r| r.name == "Schema"));
}

/// Testfall 7: Skripte, Sprachdateien, BMP und ACLIMG32 (mit `ifam`) bleiben bytegleich.
#[test]
fn bytes_preserved() {
    let bmp = bmp32(2, 2);
    let acl = aclimg(&[
        (b"bitz", bitz(3, 2, 1, &test_pixels(2, 1))),
        (b"draw", draw(5, 1)),
        (b"layt", layt(0, 2, [0; 4], [0; 4], 0, [0; 4])),
        (b"ifam", ifam(0, 2, &[(0, 2), (0xFF10_2030, 1)])),
    ]);
    let s = skin_of(
        ContainerFormat::Acs4,
        vec![
            (ResourceKind::Unclassified, "menu.bmp", bmp.clone()),
            (ResourceKind::Script, "Do.script", SCRIPT.to_vec()),
            (ResourceKind::Language, "Deutsch.lng", LNG.to_vec()),
            (ResourceKind::Image, "New.img", acl.clone()),
            (ResourceKind::Font, "F.ttf", vec![0, 1, 0, 0, 9]),
            (ResourceKind::Unclassified, "readme.txt", b"hi".to_vec()),
        ],
    );
    let m = migrate_skin(&s).unwrap();
    let get = |k, n| &m.skin.get(k, n).unwrap().data;
    assert_eq!(get(ResourceKind::Bitmap, "menu"), &bmp);
    assert_eq!(get(ResourceKind::Script, "Do"), SCRIPT);
    assert_eq!(get(ResourceKind::Language, "Deutsch"), LNG);
    assert_eq!(get(ResourceKind::Image, "New"), &acl, "ifam bytegleich");
    assert_eq!(get(ResourceKind::Font, "F"), &vec![0, 1, 0, 0, 9]);
    let order: Vec<_> = m.skin.resources.iter().map(|r| r.kind.code()).collect();
    assert_eq!(order, [Some(1), Some(4), Some(5), Some(6), Some(7), None]);
    // Schreiben: readme.txt ohne ACS5-Typ weggelassen, BMP als Typ 5
    let w = write_acs5(&m.skin, &[1u8; 16]).unwrap();
    assert_eq!(w.warnings.len(), 1);
    let back = read_skin(&w.data).unwrap().skin;
    assert_eq!(back.resources.len(), 5);
    assert_eq!(back.get(ResourceKind::Bitmap, "menu").unwrap().data, bmp);
    // ifam beim Lesen/Neuschreiben erhalten
    let img = read_image(&acl).unwrap();
    assert_eq!(img.ifam.as_ref().unwrap().entries.len(), 2);
    assert_eq!(jam_skin_format::image::write_aclimg32(&img).unwrap(), acl);
}

/// Robustheit: kaputte Dokumente und Bilder brechen die Umwandlung nicht ab.
#[test]
fn broken_resources_are_kept() {
    let s = skin_of(
        ContainerFormat::Acs4,
        vec![
            (
                ResourceKind::Layout,
                "Bad.xml",
                b"<layout><x></layout>".to_vec(),
            ),
            (ResourceKind::Image, "Bad.img", b"ASEIMG32\x01".to_vec()),
            (ResourceKind::Layout, "Dup", b"<layout/>".to_vec()),
            (ResourceKind::Layout, "dup.xml", b"<layout/>".to_vec()),
        ],
    );
    let m = migrate_skin(&s).unwrap();
    assert_eq!(
        m.skin.get(ResourceKind::Layout, "Bad").unwrap().data,
        s.resources[0].data
    );
    assert_eq!(
        m.skin.get(ResourceKind::Image, "Bad").unwrap().data,
        s.resources[1].data
    );
    assert_eq!(m.skin.resources.len(), 3);
    // Bad.xml, Bad.img, doppelter Name, kein Schema
    assert_eq!(m.warnings.len(), 4, "{:?}", m.warnings);
    // Text-XML-Ausgabe ist wieder lesbar
    let t = write_text_xml(&Element::new("a").attr("b", "c"));
    assert_eq!(read_text_xml(&t).unwrap().roots.len(), 1);
}

/// §4.7 (v0.2): Abschnitt `misc` nur mit vorhandenen Ressourcen, nur wenn er fehlt.
#[test]
fn schema_misc_section() {
    let bmp = bmp32(1, 1);
    let res = |schema: &str, extra: bool| {
        let mut v = vec![
            (ResourceKind::Layout, "Schema.xml", xml(schema)),
            (ResourceKind::Image, "FloatArrow.img", ase(1, 0, 0)),
            (ResourceKind::Unclassified, "trayicons.bmp", bmp.clone()),
        ];
        if extra {
            v.push((ResourceKind::Image, "FLOATARROWVERT", ase(1, 0, 0)));
        }
        v
    };
    let misc_of = |s: &Skin| {
        let m = migrate_skin(s).unwrap();
        let sc = doc(&m.skin, "Schema");
        let props = sc.children_named("properties").next().unwrap().clone();
        props
    };
    // ohne misc: am Ende von properties ergänzt, FloatArrowVert fehlt
    let s = skin_of(
        ContainerFormat::Acs4,
        res(r#"<skin><properties><menu/></properties></skin>"#, false),
    );
    let p = misc_of(&s);
    assert_eq!(p.children.len(), 2);
    assert_eq!(p.children[0].name, "menu");
    assert_eq!(
        p.children[1],
        Element::new("misc")
            .child(
                Element::new("property")
                    .attr("name", "FloatArrow")
                    .attr("value", "FloatArrow")
            )
            .child(
                Element::new("property")
                    .attr("name", "TrayIcons")
                    .attr("value", "TrayIcons")
            )
    );
    // alle drei vorhanden (Groß-/Kleinschreibung egal), Stufe 2
    let mut s = skin_of(
        ContainerFormat::Acs3B,
        res(r#"<skin><properties/></skin>"#, true),
    );
    let names: Vec<_> = misc_of(&s).children[0]
        .children
        .iter()
        .map(|c| c.get_attr("name").unwrap().to_owned())
        .collect();
    assert_eq!(names, ["FloatArrow", "FloatArrowVert", "TrayIcons"]);
    // vorhandenes misc bleibt unverändert
    s.resources[0].data =
        xml(r#"<skin><properties><misc><property name="X" value="Y"/></misc></properties></skin>"#);
    let p = misc_of(&s);
    assert_eq!(p.children.len(), 1);
    assert_eq!(p.children[0].children.len(), 1);
    // ohne passende Ressourcen kein misc; Schema ohne properties bleibt ohne
    let s = skin_of(
        ContainerFormat::Acs4,
        vec![(ResourceKind::Layout, "Schema.xml", xml("<skin/>"))],
    );
    let m = migrate_skin(&s).unwrap();
    assert!(doc(&m.skin, "Schema").children.is_empty());
}

/// §4.1/§4.5 (v0.3): Schnellsuche, `clNone`, Delphi-Sonderwerte; §5: ASEIMG32 mit Byte 44.
#[test]
fn quick_search_and_cl_none() {
    let layout = xml(concat!(
        r#"<layout><controls>"#,
        r#"<control link="PlaylistSearch"><properties><property name="Color" value="255"/><property name="Bindings"><link Source="A" SourcePin="B" TargetPin="C"/></property></properties></control>"#,
        r#"<control link="playlistsearch"/>"#,
        r#"<control link="Other"/>"#,
        r#"<control class="SpectrumDisplay" name="Sp"><properties><property name="Color" value="536870911"/><property name="PeakColor" value="520093696"/></properties></control>"#,
        r#"<control class="Label" name="L"><properties><property name="Font"><property name="Shadow"><property name="Color" value="536870911"/><property name="ColorAlpha" value="100"/></property></property></properties></control>"#,
        r#"</controls></layout>"#
    ));
    let mut img = ase(2, 0, 0);
    img[44] = 1; // Streckmodus Tile
    let s = skin_of(
        ContainerFormat::Acs3B,
        vec![
            (ResourceKind::Layout, "Main.xml", layout),
            (ResourceKind::Image, "Scroll.img", img),
        ],
    );
    let m = migrate_skin(&s).unwrap();
    let d = doc(&m.skin, "Main");
    let controls = &d.children[0].children;
    let q = &controls[0];
    assert_eq!(q.get_attr("link"), Some("PlaylistSearch"));
    assert_eq!(q.get_attr("class"), Some("SearchEdit"));
    assert_eq!(q.get_attr("name"), Some("QuickSearchEdit"));
    assert_eq!(prop(q, "Color").unwrap().get_attr("value"), Some("-65536"));
    let links: Vec<_> = prop(q, "Bindings").unwrap().children.clone();
    assert_eq!(
        links[0],
        Element::new("link")
            .attr("Source", "Playlist")
            .attr("SourcePin", "QuickSearch")
            .attr("TargetPin", "Action")
    );
    assert_eq!(
        links[1].get_attr("Source"),
        Some("A"),
        "vorhandene Links dahinter"
    );
    // ohne Bindings: wird angelegt
    let q2 = &controls[1];
    assert_eq!(q2.get_attr("class"), Some("SearchEdit"));
    assert_eq!(prop(q2, "Bindings").unwrap().children.len(), 1);
    assert_eq!(controls[2].get_attr("class"), None, "anderer link bleibt");
    // clNone → 0; anderer Sonderwert bleibt mit Warnung
    let sp = find(&d, "Sp").unwrap();
    assert_eq!(prop(sp, "Color").unwrap().get_attr("value"), Some("0"));
    assert_eq!(
        prop(sp, "PeakColor").unwrap().get_attr("value"),
        Some("520093696")
    );
    let shadow = &prop(find(&d, "L").unwrap(), "Font").unwrap().children[0];
    assert_eq!(shadow.children.len(), 1);
    assert_eq!(shadow.children[0].get_attr("value"), Some("0"));
    let special: Vec<_> = m
        .warnings
        .iter()
        .filter(|w| w.message.contains("Sonderwert"))
        .collect();
    assert_eq!(special.len(), 1, "{:?}", m.warnings);
    // Bild: draw (1, Byte 44), layt C = 0
    let i = read_image(&m.skin.get(ResourceKind::Image, "Scroll").unwrap().data).unwrap();
    assert_eq!(i.draw.unwrap().flags.0, 1);
    assert_eq!(i.draw.unwrap().stretch.to_byte(), 1);
    assert_eq!(i.layout.unwrap().tile_direction.to_byte(), 0);
}

/// §4.1 (v0.4): `ScrollBar` ohne `Orientation` → senkrecht; §4.8: Offsets → `layt` B des Bildes.
#[test]
fn scrollbar_orientation_and_offsets() {
    let layout = xml(concat!(
        r#"<layout><controls>"#,
        r#"<control class="ScrollBar" name="S1"><properties><property name="SkinThumb" value="Thumb.img"/><property name="SkinThumbOffsets" value="1,2,3,4"/></properties></control>"#,
        r#"<control class="ScrollBar" name="S2"><properties><property name="Orientation" value="oHorizontal"/></properties></control>"#,
        r#"<control class="ScrollBarVertical" name="S3"><properties><property name="SkinThumb" value="Thumb"/><property name="SkinThumbOffsets" value="9,9,9,9"/></properties></control>"#,
        r#"<control class="ScrollBarVertical" name="S4"><properties><property name="SkinThumb" value="Thumb2"/><property name="SkinThumbOffsets" value="5, 6, 7, 8"/></properties></control>"#,
        r#"<control class="CoverArtDisplay" name="C"><properties><property name="Skin" value="Cover"/><property name="ContentOffsets" value="-1,0,2,0"/></properties></control>"#,
        r#"<control class="CoverArtDisplay" name="Bad"><properties><property name="Skin" value="Cover"/><property name="ContentOffsets" value="1,2"/></properties></control>"#,
        r#"<control class="PlaylistTabs" name="T"><properties><property name="Skin" value="Tabs"/><property name="TextOffsets" value="1,1,1,1"/></properties></control>"#,
        r#"</controls></layout>"#
    ));
    // vorhandenes ACLIMG32 mit B ≠ 0 bleibt bytegleich
    let acl_set = aclimg(&[
        (b"bits", bits(3, 1, 1, &test_pixels(1, 1))),
        (b"layt", layt(0, 1, [0; 4], [7, 7, 7, 7], 0, [0; 4])),
    ]);
    let res = vec![
        (ResourceKind::Layout, "Main.xml", layout),
        (ResourceKind::Image, "Thumb.img", ase(1, 0, 0)),
        (ResourceKind::Image, "Thumb2.img", acl_set.clone()),
        (ResourceKind::Image, "Cover.img", ase(3, 0, 0)),
        (ResourceKind::Image, "Tabs.img", ase(1, 0, 0)),
    ];
    let s = skin_of(ContainerFormat::Acs3B, res.clone());
    let m = migrate_skin(&s).unwrap();
    let d = doc(&m.skin, "Main");
    let orient = |n: &str| {
        prop(find(&d, n).unwrap(), "Orientation")
            .and_then(|p| p.get_attr("value"))
            .map(str::to_owned)
    };
    assert_eq!(orient("S1").as_deref(), Some("oVertical"));
    assert_eq!(
        orient("S2").as_deref(),
        Some("oHorizontal"),
        "vorhandene bleibt"
    );
    // Eigenschaft am Element bleibt
    assert_eq!(
        prop(find(&d, "S1").unwrap(), "SkinThumbOffsets")
            .unwrap()
            .get_attr("value"),
        Some("1,2,3,4")
    );
    let b = |name: &str| {
        let i = read_image(&m.skin.get(ResourceKind::Image, name).unwrap().data).unwrap();
        let o = i.layout.unwrap().content_offsets;
        [o.left, o.top, o.right, o.bottom]
    };
    assert_eq!(b("Thumb"), [1, 2, 3, 4], "erstes Element gilt");
    assert_eq!(b("Cover"), [-1, 0, 2, 0]);
    assert_eq!(b("Tabs"), [0; 4], "TextOffsets bleibt unberührt");
    // B schon gesetzt: unverändert bis auf `ifam`, das die Umwandlung ergänzt (Antwort 569)
    let mut thumb2 = read_image(&m.skin.get(ResourceKind::Image, "Thumb2").unwrap().data).unwrap();
    assert!(thumb2.ifam.is_some(), "ifam ergänzt");
    thumb2.ifam = None;
    thumb2.chunk_order.retain(|c| c != b"ifam");
    assert_eq!(
        thumb2,
        read_image(&acl_set).unwrap(),
        "B schon gesetzt: unverändert"
    );
    let msgs: Vec<&str> = m.warnings.iter().map(|w| w.message.as_str()).collect();
    assert_eq!(msgs.len(), 4, "{msgs:?}"); // S3 abweichend, Thumb2 gesetzt, Bad, kein Schema
    assert!(msgs
        .iter()
        .any(|w| w.contains("„S3“") && w.contains("„S1“")));
    assert!(msgs.iter().any(|w| w.contains("schon gesetzt")));
    assert!(msgs.iter().any(|w| w.contains("„Bad“")));
    // Stufe 4: keine Offsets ins Bild (§4.8 nur Stufe 2), Orientation trotzdem
    let m4 = migrate_skin(&skin_of(ContainerFormat::Acs4, res)).unwrap();
    let t = read_image(&m4.skin.get(ResourceKind::Image, "Thumb").unwrap().data).unwrap();
    assert_eq!(t.layout.unwrap().content_offsets, Default::default());
    let d4 = doc(&m4.skin, "Main");
    assert!(prop(find(&d4, "S1").unwrap(), "Orientation").is_some());
}

/// H5b: `ResourceIndex` findet dasselbe wie `Skin::resolve`/`Skin::get` (exakt, ohne
/// Groß-/Kleinschreibung, ohne Endung; bei mehreren Treffern der erste, je Art).
#[test]
fn resource_index_matches_resolve() {
    let res = |kind, name: &str| Resource {
        kind,
        name: name.into(),
        data: name.as_bytes().to_vec(),
    };
    let mut s = Skin::new(None);
    s.resources = vec![
        res(ResourceKind::Layout, "Btn"),
        res(ResourceKind::Image, "btn.img"),
        res(ResourceKind::Image, "BTN"),
        res(ResourceKind::ImageSet, "Btn.imgset"),
        res(ResourceKind::Image, "Ärger.Skin.img"),
        res(ResourceKind::Image, "x.png"),
        res(ResourceKind::Script, "Btn"),
    ];
    let ix = ResourceIndex::new(&s);
    let kinds = [
        None,
        Some(ResourceKind::Image),
        Some(ResourceKind::ImageSet),
        Some(ResourceKind::Layout),
        Some(ResourceKind::Script),
        Some(ResourceKind::Font),
    ];
    let refs = [
        "Btn",
        "btn",
        "BTN",
        "btn.img",
        "Btn.IMG",
        "btn.imgset",
        "btn.xml",
        "ärger.skin",
        "ÄRGER.SKIN.IMG",
        "x.png",
        "X",
        "x",
        "fehlt",
        "",
    ];
    for k in kinds {
        for r in refs {
            let a = s.resolve(k, r).map(|x| x as *const Resource);
            let b = ix.resolve(&s, k, r).map(|x| x as *const Resource);
            assert_eq!(a, b, "resolve({k:?}, {r:?})");
            if let Some(k) = k {
                let a = s.get(k, r).map(|x| x as *const Resource);
                let b = ix.get(&s, k, r).map(|x| x as *const Resource);
                assert_eq!(a, b, "get({k:?}, {r:?})");
            }
        }
    }
}

/// `skin-migration.md` v0.5 §4.7 (Listen-Elemente in Layout-Dokumenten, R2d): eigenes ACS4-Muster
/// mit `MLTable` (alte `Style` mit fünf Farben, `StyleContent` mit Kopfschrift) und
/// `MLGroupingTree` (`StyleFilterBox` mit `StyleButton`, Hintergrund mit Farbgruppe, Kästchen,
/// `StyleTreeListContent`). Nach der Umwandlung und nach Schreiben/Wiederlesen (`--write-acs5`):
/// alte Gruppen heißen `_`, `StyleContent` → `Style` mit den Farben am Ende,
/// `StyleTreeListContent` → `StyleTreeList` mit Farben und `CheckMark`.
#[test]
fn list_styles_in_layouts() {
    let ml = r#"<layout><items><item class="LayoutContainer" name="Root"><controls>
<control link="MLTable" name="Tbl"><properties>
  <property name="Style">
    <property name="ColorBorder" value="$FF111111"/>
    <property name="ColorContent" ID="Dunkel"/>
    <property name="ColorContentDisabled" value="$FF222222"/>
    <property name="ColorText" value="$FFEEEEEE"/>
    <property name="ColorTextDisabled" value="$FF777777"/>
  </property>
  <property name="StyleContent">
    <property name="ColumnHeaderFont"><property name="Height" value="-17"/></property>
    <property name="BackgroundColor" value="$FF000000"/>
  </property>
</properties></control>
<control link="MLGroupingTree" name="Tree"><properties>
  <property name="StyleFilterBox">
    <property name="StyleButton"><property name="TextColor" value="1"/><property name="TextColorHover" value="2"/></property>
    <property name="StyleTreeListBackground">
      <property name="Colors">
        <property name="ColorBorder" value="$FF010101"/>
        <property name="ColorText" value="$FF020202"/>
      </property>
    </property>
    <property name="StyleTreeListCheckBox"><property name="Texture" value="Check"/></property>
    <property name="StyleTreeListContent"><property name="Font"><property name="Height" value="-12"/></property></property>
  </property>
</properties></control>
</controls></item></items></layout>"#;
    let check = ase(1, 0, 0);
    let file = acs4_of(&[
        ("MusicLibraryFrame.xml", ml.as_bytes()),
        ("Check.img", &check),
    ]);
    let src = read_skin(&file).unwrap().skin;
    let m = migrate_skin(&src).unwrap();
    let w = write_acs5(&m.skin, &[3u8; 16]).unwrap();
    let back = read_skin(&w.data).unwrap().skin;
    let names = |g: &Element| -> Vec<String> {
        g.children
            .iter()
            .map(|c| c.get_attr("name").unwrap_or("").to_owned())
            .collect()
    };
    for s in [&m.skin, &back] {
        let d = doc(s, "MusicLibraryFrame");
        let tbl = find(&d, "Tbl").unwrap();
        let groups: Vec<_> = props(tbl).into_iter().map(|(n, _)| n).collect();
        assert_eq!(groups, ["_", "Style"]);
        let old = prop(tbl, "_").unwrap();
        assert_eq!(names(old)[0], "ColorBorder", "alte Gruppe unverändert");
        let st = prop(tbl, "Style").unwrap();
        assert_eq!(
            names(st),
            [
                "ColumnHeaderFont",
                "BackgroundColor",
                "BorderColor",
                "BackgroundColorDisabled",
                "RowColorText",
                "RowColorDisabledText",
            ],
            "eigene BackgroundColor bleibt, die übrigen vier kommen ans Ende"
        );
        assert_eq!(st.children[2].get_attr("value"), Some("$FF111111"));
        assert_eq!(st.children[4].get_attr("value"), Some("$FFEEEEEE"));
        let tree = find(&d, "Tree").unwrap();
        let fb = prop(tree, "StyleFilterBox").unwrap();
        assert_eq!(names(fb), ["StyleButton", "_", "_", "StyleTreeList"]);
        assert_eq!(names(&fb.children[0]), ["ColorText", "ColorTextHover"]);
        let tl = &fb.children[3];
        assert_eq!(
            names(tl),
            ["Font", "BorderColor", "RowColorText", "CheckMark"]
        );
        assert_eq!(tl.children[1].get_attr("value"), Some("$FF010101"));
        assert_eq!(tl.children[3].get_attr("value"), Some("Check"));
    }
    // `ID` statt Wert wird unverändert übernommen
    let only_old = ml.replace(
        r#"<property name="BackgroundColor" value="$FF000000"/>"#,
        "",
    );
    let file = acs4_of(&[("MusicLibraryFrame.xml", only_old.as_bytes())]);
    let m = migrate_skin(&read_skin(&file).unwrap().skin).unwrap();
    let d = doc(&m.skin, "MusicLibraryFrame");
    let st = prop(find(&d, "Tbl").unwrap(), "Style").unwrap();
    let bc = st
        .children
        .iter()
        .find(|c| c.get_attr("name") == Some("BackgroundColor"))
        .unwrap();
    assert_eq!(bc.get_attr("ID"), Some("Dunkel"));
    assert_eq!(bc.get_attr("value"), None);
}

/// Antwort 569 (`skin-migration.md` §5, `skin-image-formats.md` §4.5 v1.12): Die Umwandlung
/// ACS3/ACS4 → ACS5 schreibt `ifam` wie die Referenz – einfarbige Einzelbilder X = Y = Farbe
/// (ARGB), sonst X = Y = Code der Deckkraft (0 durchsichtig, 1 teilweise, 2 deckend). Für
/// ASEIMG32 (umgewandelt) und ACLIMG32 ohne `ifam`; ein vorhandenes `ifam` bleibt bytegleich.
#[test]
fn conversion_writes_reference_ifam() {
    // 4 Einzelbilder je 2×1 nebeneinander: einfarbig deckend rot, einfarbig halbdurchsichtig,
    // zweifarbig deckend (Code 2), ganz durchsichtig (einfarbig, Farbe 0)
    let red = [0u8, 0, 255, 255];
    let half = [0u8, 0, 128, 128];
    let px: Vec<u8> = [
        red,
        red,
        half,
        half,
        red,
        [0, 255, 0, 255],
        [0, 0, 0, 0],
        [0, 0, 0, 0],
    ]
    .concat();
    let acl = aclimg(&[
        (b"bits", bits(3, 8, 1, &px)),
        (b"layt", layt(0, 4, [0; 4], [0; 4], 0, [0; 4])),
    ]);
    let ase = legacy_img(
        b"ASEIMG32",
        8,
        1,
        4,
        0,
        [0; 4],
        0,
        [0; 4],
        1,
        &px,
        &[2, 1, 2, 0],
    );
    let s = skin_of(
        ContainerFormat::Acs4,
        vec![
            (ResourceKind::Image, "A.img", acl),
            (ResourceKind::Image, "B.img", ase),
        ],
    );
    let m = migrate_skin(&s).unwrap();
    let expected = vec![
        (0xFFFF_0000, 0xFFFF_0000),
        (0x80FF_0000, 0x80FF_0000),
        (2, 2),
        (0, 0),
    ];
    for name in ["A", "B"] {
        let img = read_image(&m.skin.get(ResourceKind::Image, name).unwrap().data).unwrap();
        let f = img
            .ifam
            .as_ref()
            .unwrap_or_else(|| panic!("{name}: ifam fehlt"));
        assert_eq!(f.entries, expected, "{name}");
        assert_eq!(f.b, 4);
    }
    // ASEIMG32: `fram` bleibt neben `ifam` (§5)
    let b = read_image(&m.skin.get(ResourceKind::Image, "B").unwrap().data).unwrap();
    assert!(b.fram.is_some());
    // gemischte Deckkraft → Code 1
    let mixed: Vec<u8> = [red, [0, 0, 0, 0]].concat();
    let img = read_image(&aclimg(&[
        (b"bits", bits(3, 2, 1, &mixed)),
        (b"layt", layt(0, 1, [0; 4], [0; 4], 0, [0; 4])),
    ]))
    .unwrap();
    assert_eq!(img.reference_ifam().entries, vec![(1, 1)]);
}
