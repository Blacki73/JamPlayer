//! J1: Format `.jamps` (`docs/spec/jamps-format.md` v0.2), Testfälle 1–6 auf Formatebene
//! (Bildvergleich und Anzeige der Pegelanzeige: Tests von Engine und Player).

use jam_skin_format::jamps::{
    extension_elements, parse_extensions, strip_for_acs5, unknown_optional_extensions, Acs5Export,
    JAMPS_VERSION,
};
use jam_skin_format::xml::{read_any, write_sxml, write_text_xml, Element};
use jam_skin_format::{
    detect_format, read_skin, write_acs5, write_jamps, ContainerFormat, Resource, ResourceKind,
    Skin, SkinInfo,
};

const KEY: [u8; 16] = [3, 1, 4, 1, 5, 9, 2, 6, 5, 3, 5, 8, 9, 7, 9, 3];

fn control(class: &str, name: &str) -> Element {
    Element::new("control")
        .attr("class", class)
        .attr("name", name)
        .child(Element::new("properties"))
}

fn main_layout(with_meter: bool) -> Element {
    let mut controls = Element::new("controls").child(control("Button", "Play"));
    if with_meter {
        controls = controls.child(control("jam.LevelMeter", "Pegel"));
    }
    Element::new("layout").child(
        Element::new("items").child(
            Element::new("item")
                .attr("class", "LayoutContainer")
                .attr("name", "Body")
                .child(controls),
        ),
    )
}

fn skin(meta: &[(&str, &str)], with_meter: bool) -> Skin {
    let mut s = Skin::new(Some(SkinInfo {
        name: "Probe".into(),
        author: "JamPlayer-Tests".into(),
        description: "selbst erzeugt".into(),
        preview: None,
        meta: meta
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect(),
    }));
    s.resources.push(Resource {
        kind: ResourceKind::Layout,
        name: "AIMPMainForm".into(),
        data: write_sxml(&main_layout(with_meter)).unwrap(),
    });
    s.resources.push(Resource {
        kind: ResourceKind::Layout,
        name: "Schema".into(),
        data: write_text_xml(&Element::new("skin")).into_bytes(),
    });
    s
}

/// Datei mit Signatur JAMS und gegebener Version (Kopf umgeschrieben; Verschleierung beginnt
/// erst hinter dem Schlüssel).
fn with_version(mut data: Vec<u8>, v: u32) -> Vec<u8> {
    data[5..9].copy_from_slice(&v.to_le_bytes());
    data
}

/// Testfall 1: JAMS Version 1 ohne Erweiterungen lädt mit demselben Inhalt wie als ACS5.
#[test]
fn jamps_loads_like_acs5() {
    let s = skin(&[], false);
    let j = write_jamps(&s, &KEY).unwrap().data;
    assert_eq!(&j[..4], b"JAMS");
    assert_eq!(
        u32::from_le_bytes(j[5..9].try_into().unwrap()),
        JAMPS_VERSION
    );
    assert_eq!(
        detect_format(&j),
        Some(ContainerFormat::Jamps { version: 1 })
    );
    let a = write_acs5(&s, &KEY).unwrap().data;
    let lj = read_skin(&j).unwrap();
    let la = read_skin(&a).unwrap();
    assert!(lj.warnings.is_empty(), "{:?}", lj.warnings);
    assert_eq!(lj.skin.format, ContainerFormat::Jamps { version: 1 });
    assert_eq!(lj.skin.resources, la.skin.resources);
    let info = lj.skin.info.as_ref().unwrap();
    assert_eq!(info.meta("JamFormat"), Some("1"));
    assert!(info.extensions().is_empty());
    // ACS5 kennt keine Metadaten
    assert!(la.skin.info.unwrap().meta.is_empty());
}

/// Testfall 2: Export nach ACS5 – Kopf ACS5/500, gleicher Inhalt, keine Metadaten.
#[test]
fn export_to_acs5_roundtrip() {
    let s = skin(
        &[("License", "GPL-3.0-or-later"), ("Version", "1.0")],
        false,
    );
    let loaded = read_skin(&write_jamps(&s, &KEY).unwrap().data)
        .unwrap()
        .skin;
    let Acs5Export::Ready(out, stripped) = strip_for_acs5(&loaded).unwrap() else {
        panic!("Export blockiert");
    };
    assert!(stripped.is_empty());
    let data = write_acs5(&out, &KEY).unwrap().data;
    assert_eq!(&data[..4], b"ACS5");
    assert_eq!(u32::from_le_bytes(data[5..9].try_into().unwrap()), 500);
    let back = read_skin(&data).unwrap().skin;
    assert_eq!(back.format, ContainerFormat::Acs5);
    assert_eq!(back.resources, loaded.resources);
    assert!(back.info.unwrap().meta.is_empty());
}

/// Testfall 3: Version 2 mit unbekannter erforderlicher Erweiterung → abgelehnt mit Meldung.
#[test]
fn unknown_required_extension_is_rejected() {
    let s = skin(&[("JamExtensions", "jam.Foo:required")], false);
    let data = with_version(write_jamps(&s, &KEY).unwrap().data, 2);
    let e = read_skin(&data).unwrap_err().to_string();
    assert!(e.contains("neuere JamPlayer-Version"), "{e}");
    assert!(e.contains("jam.Foo"), "{e}");
    // Export nach ACS5 ebenfalls nicht möglich
    let Acs5Export::Blocked(list) = strip_for_acs5(&s).unwrap() else {
        panic!("Export trotz erforderlicher Erweiterung");
    };
    assert_eq!(list, vec!["jam.Foo".to_owned()]);
}

/// Testfall 4: Version 2 mit optionaler unbekannter Erweiterung → geladen; das Element bleibt
/// im Dokument (die Engine übergeht es), die Erweiterung ist als unbekannt gemeldet.
#[test]
fn unknown_optional_extension_loads() {
    let mut s = skin(&[("JamExtensions", "jam.Foo")], false);
    s.resources[0].data = write_sxml(
        &Element::new("layout").child(
            Element::new("items").child(
                Element::new("item")
                    .attr("class", "LayoutContainer")
                    .attr("name", "Body")
                    .child(Element::new("controls").child(control("jam.Foo", "Neu"))),
            ),
        ),
    )
    .unwrap();
    let data = with_version(write_jamps(&s, &KEY).unwrap().data, 2);
    let l = read_skin(&data).unwrap();
    assert_eq!(l.skin.format, ContainerFormat::Jamps { version: 2 });
    assert_eq!(unknown_optional_extensions(&l.skin), vec!["jam.Foo"]);
    assert_eq!(
        extension_elements(&l.skin),
        vec!["AIMPMainForm: Neu (jam.Foo)".to_owned()]
    );
}

/// Testfall 5: `x.jamps` mit Signatur ACS5 → geladen (Erkennung nach Signatur).
#[test]
fn acs5_signature_behind_jamps_name() {
    let s = skin(&[], false);
    let data = write_acs5(&s, &KEY).unwrap().data;
    let dir = std::env::temp_dir().join(format!("jam-jamps-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("x.jamps");
    std::fs::write(&p, &data).unwrap();
    let l = read_skin(&std::fs::read(&p).unwrap()).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(l.skin.format, ContainerFormat::Acs5);
}

/// Testfall 6 (Formatteil): `jam.LevelMeter` ist bekannt; der Export entfernt das Element,
/// meldet es, und die ACS5-Datei lädt ohne `jam.`-Elemente.
#[test]
fn level_meter_is_stripped_for_acs5() {
    let s = skin(&[("JamExtensions", "jam.LevelMeter")], true);
    let l = read_skin(&write_jamps(&s, &KEY).unwrap().data).unwrap();
    assert!(unknown_optional_extensions(&l.skin).is_empty());
    let Acs5Export::Ready(out, stripped) = strip_for_acs5(&l.skin).unwrap() else {
        panic!("blockiert");
    };
    assert_eq!(
        stripped.elements,
        vec!["AIMPMainForm: Pegel (jam.LevelMeter)".to_owned()]
    );
    let back = read_skin(&write_acs5(&out, &KEY).unwrap().data)
        .unwrap()
        .skin;
    assert!(extension_elements(&back).is_empty());
    let (_, doc) = read_any(&back.resources[0].data).unwrap();
    let mut names = Vec::new();
    fn walk(e: &Element, out: &mut Vec<String>) {
        if let Some(n) = e.get_attr("name") {
            out.push(n.to_owned());
        }
        e.children.iter().for_each(|c| walk(c, out));
    }
    walk(doc.root().unwrap(), &mut names);
    assert_eq!(names, vec!["Body", "Play"]);
}

/// `JamExtensions`: Liste mit Leerraum, `:required`, leere Teile.
#[test]
fn extension_list_syntax() {
    let l = parse_extensions(" jam.A , jam.B:required,, jam.C : REQUIRED ");
    let v: Vec<(&str, bool)> = l.iter().map(|e| (e.name.as_str(), e.required)).collect();
    assert_eq!(v, vec![("jam.A", false), ("jam.B", true), ("jam.C", true)]);
    assert!(parse_extensions("").is_empty());
}

/// Kaputte Köpfe: kein Panik, Fehler.
#[test]
fn truncated_jamps_is_an_error() {
    let data = write_jamps(&skin(&[], false), &KEY).unwrap().data;
    for n in [4, 8, 11, 20, data.len() - 1] {
        assert!(read_skin(&data[..n]).is_err(), "Länge {n}");
    }
}
