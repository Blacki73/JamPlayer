//! Skins der AIMP2-Generation, ACS3 Variante A (`docs/spec/skin-legacy-aimp2.md` v0.2),
//! Testfälle 1–4 und ein synthetischer ACS3-A-Container. Alle Daten synthetisch. Mit
//! `JAM_SKIN_TEST_OUT_ACS3A_FORM=<pfad>` wird der Container zusätzlich geschrieben.

mod common;

use common::*;
use jam_skin_format::image::{read_image, ImageFormat, StretchMode};
use jam_skin_format::legacy::{catalog_lookup, object_def, place_acs2, place_acs3a, Ini};
use jam_skin_format::migrate::migrate_skin;
use jam_skin_format::xml::{read_any, Element};
use jam_skin_format::{read_skin, ContainerFormat, ResourceKind, Skin};

fn utf16(text: &str) -> Vec<u8> {
    let mut v = vec![0xFF, 0xFE];
    for u in text.encode_utf16() {
        v.extend_from_slice(&u.to_le_bytes());
    }
    v
}

fn archive_of(res: &[(&str, &[u8])]) -> Vec<u8> {
    let mut area = Vec::new();
    let mut entries = Vec::new();
    for (n, d) in res {
        entries.push((*n, area.len() as u32, d.len() as u32));
        area.extend_from_slice(d);
    }
    archive(&entries, &area)
}

/// MySknImg mit n Einzelbildern nebeneinander, einfarbig (BGRA).
fn my_img(fw: u32, h: u32, n: u16, bgra: [u8; 4], byte44: u8) -> Vec<u8> {
    let w = fw * u32::from(n);
    let px: Vec<u8> = (0..w * h).flat_map(|_| bgra).collect();
    legacy_img(b"MySknImg", w, h, n, 0, [0; 4], byte44, [0; 4], 0, &px, &[])
}

fn doc(skin: &Skin, name: &str) -> Element {
    let r = skin
        .resources
        .iter()
        .find(|r| r.kind == ResourceKind::Layout && r.name == name)
        .unwrap_or_else(|| panic!("Dokument {name} fehlt"));
    read_any(&r.data).unwrap().1.roots.remove(0)
}

fn prop<'a>(el: &'a Element, name: &str) -> Option<&'a Element> {
    el.children_named("properties")
        .next()?
        .children
        .iter()
        .find(|p| p.get_attr("name") == Some(name))
}

fn value<'a>(el: &'a Element, name: &str) -> Option<&'a str> {
    prop(el, name)?.get_attr("value")
}

fn links(el: &Element) -> Vec<(String, String, String)> {
    prop(el, "Bindings")
        .map(|b| {
            b.children_named("link")
                .map(|l| {
                    let a = |n: &str| l.get_attr(n).unwrap_or_default().to_owned();
                    (a("Source"), a("SourcePin"), a("TargetPin"))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn controls(item: &Element) -> Vec<&Element> {
    item.children_named("controls")
        .flat_map(|c| c.children_named("control"))
        .collect()
}

fn items(item: &Element) -> Vec<&Element> {
    item.children_named("items")
        .flat_map(|c| c.children_named("item"))
        .collect()
}

const LAYOUT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Layout>
  <Item Class="TAIMPLayoutContainerItem" Name="MainFrame" Align="client" ClipChildrens="False" AlignLevel="1">
    <Item Class="TAIMPLayoutDockSiteItem" Name="Playlist" Align="client" ControlName="PlaylistFrame"/>
  </Item>
</Layout>"#;

fn place(margins: &str, w: u32, h: u32, z: u32) -> String {
    format!(
        "PlaceAnchors=1,1,0,0\r\nPlaceMargins={margins}\r\nPlaceWidth={w}\r\nPlaceHeight={h}\r\nZOrder={z}\r\n"
    )
}

/// Testfall 1: bekannte Objekte, Klon, `ClassNumLabel;4` mit `Reverse=1`; Klassen,
/// Verknüpfungen und Reihenfolge nach `ZOrder`.
#[test]
fn case1_classes_links_and_zorder() {
    let ini = format!(
        "[Parents]\r\nPlayBtn=MainFrame\r\nVolumeBar=MainFrame\r\nAIMPSlider3=MainFrame\r\n\
         MyPlay=MainFrame\r\nTime=mainframe\r\n\
         [Clones]\r\nMyPlay=PlayBtn\r\n\
         [CustomObjects]\r\nTime=ClassNumLabel;4\r\n\
         [PlayBtn]\r\n{}[VolumeBar]\r\n{}[AIMPSlider3]\r\n{}[MyPlay]\r\n{}[Time]\r\nReverse=1\r\n{}",
        place("1,1,1,1", 10, 10, 5),
        place("1,1,1,1", 10, 10, 1),
        place("1,1,1,1", 10, 10, 4),
        place("2,2,2,2", 10, 10, 2),
        place("3,3,3,3", 10, 10, 3),
    );
    let mut s = Skin::new(None);
    s.format = ContainerFormat::Acs3A;
    for (kind, name, data) in [
        (ResourceKind::Unclassified, "main.ini", utf16(&ini)),
        (
            ResourceKind::Layout,
            "MainFrame.xml",
            LAYOUT.as_bytes().to_vec(),
        ),
    ] {
        s.resources.push(jam_skin_format::Resource {
            kind,
            name: name.into(),
            data,
        });
    }
    let m = migrate_skin(&s).unwrap();
    let form = doc(&m.skin, "AIMPMainForm");
    assert_eq!(form.name, "item");
    assert_eq!(form.get_attr("class"), Some("Item"));
    let main = items(&form)[0];
    assert_eq!(main.get_attr("class"), Some("Container"));
    assert_eq!(value(main, "Texture"), Some("MainFrame"));
    assert_eq!(value(main, "ClipChildren"), Some("False"));
    assert_eq!(value(main, "AlignmentLevel"), Some("1"));
    assert_eq!(value(main, "Alignment"), Some("laclient"));
    let site = items(main)[0];
    assert_eq!(site.get_attr("class"), Some("DockSite"));
    assert_eq!(site.get_attr("name"), Some("PlaylistSite"));
    assert_eq!(value(site, "ClipChildren"), Some("True"));
    let af = prop(site, "AllowedForms").unwrap();
    assert_eq!(af.get_attr("default"), Some("PlaylistFrame"));
    assert_eq!(
        af.children_named("form").next().unwrap().get_attr("name"),
        Some("PlaylistFrame")
    );

    let cs = controls(main);
    let names: Vec<_> = cs.iter().map(|c| value(c, "Name").unwrap()).collect();
    assert_eq!(
        names,
        ["VolumeBar", "MyPlay", "Time", "AIMPSlider3", "PlayBtn"]
    );
    let by = |n: &str| *cs.iter().find(|c| value(c, "Name") == Some(n)).unwrap();
    let play = by("PlayBtn");
    assert_eq!(play.get_attr("class"), Some("Button"));
    assert_eq!(value(play, "Skin"), Some("PlayBtn"));
    assert_eq!(value(play, "FramesPerState"), Some("4"));
    assert_eq!(links(play), [("acPlayerPlay".into(), "".into(), "".into())]);
    let vol = by("VolumeBar");
    assert_eq!(vol.get_attr("class"), Some("Slider"));
    assert_eq!(
        links(vol),
        [("prvVolume".into(), "Action".into(), "Action".into())]
    );
    assert_eq!(value(vol, "Orientation"), Some("oHorizontal"));
    // SkinThumb nur, wenn das Bild existiert (§5)
    assert_eq!(value(vol, "SkinThumb"), None);
    let eq = by("AIMPSlider3");
    assert_eq!(eq.get_attr("class"), Some("Slider"));
    assert_eq!(
        links(eq),
        [("prvEqualizer".into(), "Band3".into(), "Action".into())]
    );
    assert_eq!(value(eq, "Orientation"), Some("oVertical"));
    // Klon: Klasse/Verknüpfungen des Vorbilds, eigene Lage
    let clone = by("MyPlay");
    assert_eq!(clone.get_attr("class"), Some("Button"));
    assert_eq!(links(clone), links(play));
    assert_eq!(value(clone, "Skin"), Some("MyPlay"));
    assert_eq!(
        prop(clone, "PlaceInfo").unwrap().get_attr("margins"),
        Some("2,2,2,2")
    );
    let time = by("Time");
    assert_eq!(time.get_attr("class"), Some("TimeDisplay"));
    assert_eq!(
        links(time),
        [(
            "prvPlayerState".into(),
            "TrackPositionRemaining".into(),
            "DisplayValue".into()
        )]
    );

    // Schema
    let schema = doc(&m.skin, "Schema");
    assert_eq!(schema.name, "skin");
    assert_eq!(schema.get_attr("CompatibilityMode"), Some("1"));
    assert_eq!(schema.get_attr("AllowColoration"), Some("1"));
    assert_eq!(schema.get_attr("ID"), Some(""));
    assert_eq!(m.skin.format, ContainerFormat::Acs5);
    assert_eq!(m.skin.compatibility_mode, Some(1));
    assert!(m.warnings.is_empty(), "{:?}", m.warnings);
}

/// Katalogsuche ohne Groß-/Kleinschreibung, Ziffern am Ende als `#`; `[CustomObjects]`-Codes und
/// Quelle `prvQFI` im Formular QFI (§3.1, §3.2).
#[test]
fn catalog_and_custom_objects() {
    assert_eq!(catalog_lookup("playbtn").unwrap().class, "Button");
    assert_eq!(
        catalog_lookup("CoverArt7").unwrap().class,
        "CoverArtDisplay"
    );
    assert!(catalog_lookup("GibtEsNicht").is_none());
    let ini = Ini::parse(
        "[CustomObjects]\nT=ClassNumLabel;4\nS=ClassNumLabel;4\nB=ClassNumLabel;5\n\
         St=ClassStatusLabel;2\nG=ClassLevelGauge\nR=ClassRating\nA=ClassAnimator\n\
         X=ClassUnbekannt\n[S]\nStatic=1\n[G]\nSource=1\n",
    );
    let pin = |n: &str, form: &str| {
        let d = object_def(n, &ini, form).unwrap();
        let l = &d.links[0];
        (
            d.class,
            l.get_attr("Source").unwrap().to_owned(),
            l.get_attr("SourcePin").unwrap().to_owned(),
        )
    };
    let t = |a: &str, b: &str, c: &str| (a.to_owned(), b.to_owned(), c.to_owned());
    assert_eq!(
        pin("T", "AIMPMainForm"),
        t("TimeDisplay", "prvPlayerState", "TrackPosition")
    );
    assert_eq!(
        pin("s", "AIMPMainForm"),
        t("TimeDisplay", "prvPlayerState", "TrackDuration")
    );
    assert_eq!(
        pin("B", "x"),
        t("DigitsDisplay", "prvPlayingFileInfo", "BitRate")
    );
    assert_eq!(
        pin("St", "x"),
        t("DigitsDisplay", "prvPlayerState", "State")
    );
    assert_eq!(pin("G", "x"), t("Gauge", "prvVisual", "LevelR"));
    assert_eq!(pin("R", "QFI"), t("Rating", "prvQFI", "Mark"));
    assert_eq!(object_def("R", &ini, "QFI").unwrap().links.len(), 2);
    assert_eq!(
        pin("R", "AIMPMainForm"),
        t("Rating", "prvPlayingFileInfo", "Mark")
    );
    let a = object_def("A", &ini, "x").unwrap();
    assert_eq!((a.class.as_str(), a.links.len()), ("Animator", 0));
    assert!(object_def("X", &ini, "x").is_none());
}

/// Testfall 2: Lage ACS3 A.
#[test]
fn case2_place_acs3a() {
    let ini = Ini::parse(
        "[PlayBtn]\nPlaceAnchors=1,1,0,0\nPlaceMargins=26,132,296,16\nPlaceWidth=44\nPlaceHeight=43\n",
    );
    let p = place_acs3a(&ini, "playbtn").unwrap();
    assert_eq!(p.get_attr("name"), Some("PlaceInfo"));
    assert_eq!(p.get_attr("anchors"), Some("1,1,0,0"));
    assert_eq!(p.get_attr("margins"), Some("26,132,296,16"));
    assert_eq!(p.get_attr("Size"), Some("44,43"));
}

/// Testfall 3: Lage ACS2 (nur die Formel; ACS2 selbst bleibt gesperrt).
#[test]
fn case3_place_acs2() {
    assert_eq!(
        place_acs2("194,119,246,133", "167,43,423,186", "0"),
        Some(("1,1,0,0".into(), "194,119,10,10".into(), "52,14".into()))
    );
    assert_eq!(place_acs2("0,0,1,1", "0,0,2,2", "3").unwrap().0, "0,1,0,0");
    assert_eq!(place_acs2("0,0,1,1", "0,0,2,2", "7"), None);
}

/// Testfall 4: unbekannter Objektname → Warnung, kein Absturz; das Objekt fehlt.
#[test]
fn case4_unknown_name_warns() {
    let ini = format!(
        "[Parents]\r\nGanzUnbekannt=MainFrame\r\nPlayBtn=MainFrame\r\nWaise=Nirgends\r\n\
         [GanzUnbekannt]\r\n{}[PlayBtn]\r\n{}[Waise]\r\n{}",
        place("0,0,0,0", 5, 5, 0),
        place("0,0,0,0", 5, 5, 0),
        place("0,0,0,0", 5, 5, 0),
    );
    let arc = archive_of(&[
        ("main.ini", &utf16(&ini)),
        ("MainFrame.xml", LAYOUT.as_bytes()),
        ("Unbekannt.xml", b"<?xml version=\"1.0\"?><x/>"),
    ]);
    let f = acs3_file(Variant::A, 7, None, 0, &zlib(&arc));
    let l = read_skin(&f).unwrap();
    let m = migrate_skin(&l.skin).unwrap();
    let text: Vec<String> = m.warnings.iter().map(|w| w.to_string()).collect();
    assert!(
        text.iter()
            .any(|w| w.contains("GanzUnbekannt") && w.contains("unbekannt")),
        "{text:?}"
    );
    assert!(text.iter().any(|w| w.contains("Waise")), "{text:?}");
    assert!(text.iter().any(|w| w.contains("Unbekannt.xml")), "{text:?}");
    let form = doc(&m.skin, "AIMPMainForm");
    let names: Vec<_> = controls(items(&form)[0])
        .iter()
        .map(|c| value(c, "Name").unwrap().to_owned())
        .collect();
    assert_eq!(names, ["PlayBtn"]);
}

/// Synthetischer ACS3-A-Container mit Layout-XML, zwei Bildern (+ `_thumb`) und
/// `[CustomObjects]`: Formular, Schema, Bilder ACLIMG32 mit `draw` nach §5.
#[test]
fn acs3a_container_migrates() {
    let ini = format!(
        "[FILE]\r\nSkinName=Probe\r\n[Parents]\r\nPlayBtn=MainFrame\r\nSeek=MainFrame\r\n\
         [CustomObjects]\r\nSeek=ClassSeekBar\r\n[PlayBtn]\r\n{}[Seek]\r\n{}",
        place("5,5,0,0", 10, 10, 1),
        place("5,20,0,0", 40, 6, 0),
    );
    let arc = archive_of(&[
        ("main.ini", &utf16(&ini)),
        ("MainFrame.xml", LAYOUT.as_bytes()),
        ("MainFrame.myimg", &my_img(60, 40, 1, [0, 0, 255, 255], 2)),
        ("PlayBtn.myimg", &my_img(10, 10, 4, [0, 255, 0, 255], 0)),
        ("Seek_thumb.myimg", &my_img(4, 6, 1, [255, 0, 0, 255], 1)),
        ("info.txt", &utf16("Probe")),
    ]);
    let f = acs3_file(Variant::A, 11, None, 0, &zlib(&arc));
    // für `skin-render <datei> AIMPMainForm`
    if let Ok(p) = std::env::var("JAM_SKIN_TEST_OUT_ACS3A_FORM") {
        std::fs::write(p, &f).unwrap();
    }
    let l = read_skin(&f).unwrap();
    assert_eq!(l.skin.format, ContainerFormat::Acs3A);
    let m = migrate_skin(&l.skin).unwrap();
    assert!(m.warnings.is_empty(), "{:?}", m.warnings);
    let names: Vec<(ResourceKind, &str)> = m
        .skin
        .resources
        .iter()
        .map(|r| (r.kind, r.name.as_str()))
        .collect();
    assert_eq!(
        names,
        [
            (ResourceKind::Image, "MainFrame"),
            (ResourceKind::Image, "PlayBtn"),
            (ResourceKind::Image, "Seek_thumb"),
            (ResourceKind::Layout, "AIMPMainForm"),
            (ResourceKind::Layout, "Schema"),
            (ResourceKind::from_code(8), "info"),
        ]
    );
    // §5: Byte 44 = 2 → draw (1, 1), sonst (1, 0)
    let img =
        |n: &str| read_image(&m.skin.resources.iter().find(|r| r.name == n).unwrap().data).unwrap();
    let main = img("MainFrame");
    assert_eq!(main.source, ImageFormat::Aclimg32);
    assert_eq!(main.draw.unwrap().stretch, StretchMode::Tile);
    assert_eq!(img("PlayBtn").draw.unwrap().stretch, StretchMode::Stretch);
    assert_eq!(img("PlayBtn").frame_count(), 4);
    let form = doc(&m.skin, "AIMPMainForm");
    let cs = controls(items(&form)[0]);
    assert_eq!(cs[0].get_attr("class"), Some("SeekBar"));
    assert_eq!(value(cs[0], "SkinThumb"), Some("Seek_thumb"));
    assert_eq!(
        links(cs[0]),
        [("prvPlayerState".into(), "Action".into(), "Action".into())]
    );
    assert_eq!(cs[1].get_attr("class"), Some("Button"));
    let schema = doc(&m.skin, "Schema");
    let forms: Vec<_> = schema
        .children_named("forms")
        .flat_map(|f| f.children_named("form"))
        .filter_map(|f| f.get_attr("name"))
        .collect();
    assert_eq!(forms, ["AIMPMainForm"]);
}
