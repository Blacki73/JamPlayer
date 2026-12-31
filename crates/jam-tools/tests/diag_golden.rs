//! N13: Golden-Tests der Diagnosebefehle `jam-theme layout` und `jam-theme res` mit dem
//! eigenen Muster-Skin `testdata/own/diagmuster` (gebaut wie `jam-theme build`).
//!
//! Neu schreiben (nach gewollten Änderungen der Ausgabe): `JAM_GOLDEN_UPDATE=1` setzen.

use std::path::{Path, PathBuf};

use jam_skin_format::Skin;
use jam_tools::diag::{layout_report, layout_report_with, res_report};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn muster() -> Skin {
    jam_tools::theme::build(&root().join("testdata/own/diagmuster"))
        .unwrap()
        .skin
}

/// `Btn.Delete@96` mit `fram` (A 1, B 0, Werte 2, 1) und `ifam` (A 0; Einzelbild 0: X = Y =
/// Farbe, Einzelbild 1: Codes 1, 2).
fn with_frame_chunks(mut skin: Skin) -> Skin {
    use jam_skin_format::image::{read_image, FrameColors, FrameValues};
    let r = skin
        .resources
        .iter_mut()
        .find(|r| r.name == "Btn.Delete@96")
        .unwrap();
    let mut img = read_image(&r.data).unwrap();
    img.fram = Some(FrameValues {
        a: 1,
        b: 0,
        values: vec![2, 1],
    });
    img.ifam = Some(FrameColors {
        a: 0,
        b: 2,
        entries: vec![(0xFFF5_622D, 0xFFF5_622D), (1, 2)],
    });
    r.data = jam_skin_format::image::write_aclimg32(&img).unwrap();
    skin
}

/// Einfarbiges Bild „Btn.Uni“ (2 Einzelbilder je 13×3 untereinander, Center) wie Charm
/// `Skin.Button.Delete.AccentResource`; `ifam` nach Wahl.
fn uniform_resource(ifam: Option<Vec<(u32, u32)>>) -> jam_skin_format::Resource {
    use jam_skin_format::image::*;
    // #DCFCFCFC vormultipliziert (BGRA)
    let c = (0xFC * 0xDC + 127) / 255;
    let data: Vec<u8> = (0..13 * 6)
        .flat_map(|_| [c as u8, c as u8, c as u8, 0xDC])
        .collect();
    let img = SkinImage {
        source: ImageFormat::Aclimg32,
        version: 1,
        pixels: Some(Pixels {
            format: Pixels::detect_format(&data),
            width: 13,
            height: 6,
            data,
            compressed: true,
        }),
        layout: Some(Layout {
            orientation: Orientation::Vertical,
            frame_count: 2,
            ..Layout::default()
        }),
        draw: Some(Draw {
            flags: DrawFlags(1),
            stretch: StretchMode::Center,
        }),
        fram: None,
        ifam: ifam.map(|entries| FrameColors {
            a: 0,
            b: entries.len() as u32,
            entries,
        }),
        xdpi: Some(96),
        legacy: None,
        extra_chunks: Vec::new(),
        chunk_order: Vec::new(),
    };
    jam_skin_format::Resource {
        kind: jam_skin_format::ResourceKind::Image,
        name: "Btn.Uni".into(),
        data: write_aclimg32(&img).unwrap(),
    }
}

fn with_uniform_image(mut skin: Skin) -> Skin {
    skin.resources.push(uniform_resource(Some(vec![
        (0xDCFC_FCFC, 0xFFFF_FFFF),
        (0xDCFC_FCFC, 0xDCFC_FCFC),
    ])));
    skin
}

fn check(name: &str, actual: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(name);
    if std::env::var_os("JAM_GOLDEN_UPDATE").is_some() {
        std::fs::write(&path, actual).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&path).unwrap_or_default();
    if expected != actual {
        for (k, (e, a)) in expected.lines().zip(actual.lines()).enumerate() {
            if e != a {
                panic!(
                    "{name}, Zeile {}:\n erwartet: {e}\n erhalten: {a}\n\nganz:\n{actual}",
                    k + 1
                );
            }
        }
        panic!("{name}: andere Zeilenzahl\n\nganz:\n{actual}");
    }
}

#[test]
fn layout_golden() {
    let skin = muster();
    let mut out = layout_report(&skin, "Main", None, 100).unwrap();
    // breiter: AutoHide greift nicht mehr, die Bindung blendet dmCompact aus; Gerätepixel
    out.push_str(&layout_report(&skin, "Main", Some((600, 200)), 150).unwrap());
    // N14 (`--playing`): Testtitel spielt; Bindungen und Provider mit Werten
    let playing = layout_report_with(&skin, "Main", Some((600, 200)), 100, true).unwrap();
    out.push_str(&playing);
    check("diag_layout.txt", &out);
    assert!(playing.contains("Wiedergabe (Testtitel"));
    assert!(playing.contains("Provider dmNotificator | StringOperatorConcatenatorNotificator |"));
    assert!(playing.contains("Result = „Morning Light“"), "{playing}");
    assert!(playing.contains("| Bindungen DisplayValue <- dmNotificator.Result = „Morning Light“"));
    // Gründe der Sichtbarkeit wie verlangt
    assert!(out.contains("Main/dmWide | LayoutContainer | 0,40,300,160 | nein (AutoHide)"));
    assert!(out.contains("Main/dmWide/dmWideButton | Button | 4,44,20,20 | nein (Eltern)"));
    assert!(out.contains("| nein (Bindung) |"));
    assert!(out.contains("Main/dmHidden | LayoutContainer | 0,0,0,0 | nein (Eigenschaft)"));
    assert!(out.contains("Main/PanelSite/[Panel]/pnBody/pnButton"));
    // BUG-138: Ereignis-Handler und Tag
    assert!(
        out.contains("| Ereignisse OnClick=dmHandler Tag=2"),
        "{out}"
    );
}

#[test]
fn res_golden() {
    let skin = muster();
    let mut out = res_report(&skin, "Skin.Button.Delete", Some((34, 34))).unwrap();
    out.push_str(&res_report(&skin, "Frame.Box", None).unwrap());
    out.push_str(&res_report(&skin, "Skin.Color.Accent", None).unwrap());
    // Nachtrag N13: `fram`/`ifam` je Einzelbild (eigene Werte; der Bau schreibt keine)
    let skin = with_frame_chunks(skin);
    let ifam = res_report(&skin, "Skin.Button.Delete", Some((34, 34))).unwrap();
    out.push_str(&ifam);
    // N14 (BUG-130, v1.12): einfarbige Einzelbilder – Farbfläche nur mit ifam X = Y; ohne
    // ifam nach Streckmodus; nach der Umwandlung (ACS3/ACS4, Antwort 569) mit `reference_ifam`
    let mut skin = with_uniform_image(skin);
    let uni = res_report(&skin, "Btn.Uni", Some((34, 34))).unwrap();
    out.push_str(&uni);
    skin.resources.retain(|r| r.name != "Btn.Uni");
    skin.resources.push(uniform_resource(None));
    let acs5 = res_report(&skin, "Btn.Uni", Some((34, 34))).unwrap();
    let converted = {
        let r = skin.resources.iter().find(|r| r.name == "Btn.Uni").unwrap();
        let mut img = jam_skin_format::image::read_image(&r.data).unwrap();
        img.ifam = Some(img.reference_ifam());
        img
    };
    skin.resources.retain(|r| r.name != "Btn.Uni");
    skin.resources.push(jam_skin_format::Resource {
        kind: jam_skin_format::ResourceKind::Image,
        name: "Btn.Uni".into(),
        data: jam_skin_format::image::write_aclimg32(&converted).unwrap(),
    });
    let acs4 = res_report(&skin, "Btn.Uni", Some((34, 34))).unwrap();
    out.push_str(&acs5);
    out.push_str(&acs4);
    check("diag_res.txt", &out);
    assert!(uni.contains("Einzelbild 0 | 0,0,13,3 | einfarbig ja"));
    assert!(uni.contains("Ziel 34x34: ganzes Einzelbild (Center) | ifam X #DCFCFCFC Y #FFFFFFFF"));
    assert!(uni
        .contains("Ziel 34x34: Farbfläche (einfarbig, ifam X = Y) | ifam X #DCFCFCFC Y #DCFCFCFC"));
    assert!(!acs5.contains("Farbfläche"));
    assert!(acs4.contains("Farbfläche (einfarbig, ifam X = Y)"));
    assert!(ifam.contains("| fram A 1 B 0 (2 Werte) | ifam A 0 B 2 (2 Paare)"));
    assert!(ifam.contains("| fram 2 | ifam X #FFF5622D Y #FFF5622D"));
    assert!(ifam.contains("| fram 1 | ifam X Code 1 Y Code 2"));
    assert!(out.contains("| fram - | ifam -"));
    // Kette bis zum Bild, Attribute, Regel für das Bild aus gleichen Zeilen (Center, ohne
    // Ränder: v1.11 – die Regel gilt nicht)
    assert!(out
        .contains("Kette | Skin.Button.Delete (TACLResourceTexture) | link=Skin.TextureEx.Delete"));
    assert!(out.contains("Kette | Skin.TextureEx.Delete (TASETexture) | value=Btn.Delete"));
    assert!(out.contains("Verweis | Main | dmTop (LayoutContainer)/dmDelete (Button) | Skin |"));
    assert!(out.contains("Zeilen gleich ja | Spalten gleich nein | Regel „gleiche Zeilen füllen“ gilt nicht | Ziel 34x34: ganzes Einzelbild (Center)"));
    assert!(out.contains("Ziel 48x48: 9-Slice (Strecken)"));
    // BUG-141: Deckkraft der Mitte eines 9-Slice je Variante
    assert!(out.contains("| Mitte 16x16 Alpha 255..255 |"), "{out}");
    assert!(out.contains("| Mitte 32x32 Alpha 255..255 |"), "{out}");
}

#[test]
fn layout_unknown_form_is_an_error() {
    assert!(layout_report(&muster(), "Fehlt", None, 100).is_err());
}

/// Der Befehl selbst: Hilfe nennt beide Unterbefehle; `layout` und `res` auf der gebauten
/// Datei geben dasselbe aus wie die Bibliothek.
#[test]
fn cli_layout_and_res_match_library() {
    let exe = env!("CARGO_BIN_EXE_jam-theme");
    let help = std::process::Command::new(exe)
        .arg("--help")
        .output()
        .unwrap();
    assert!(help.status.success());
    let help = String::from_utf8(help.stdout).unwrap();
    assert!(help.contains("jam-theme layout <skin> <formular>"));
    assert!(help.contains("jam-theme res <skin> <ID>"));
    let dir = std::env::temp_dir().join(format!("jam-diag-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("DiagMuster.jamps");
    jam_tools::theme::build_to(&root().join("testdata/own/diagmuster"), &file).unwrap();
    let run = |args: &[&str]| {
        let o = std::process::Command::new(exe).args(args).output().unwrap();
        assert!(
            o.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&o.stderr)
        );
        String::from_utf8(o.stdout).unwrap()
    };
    let f = file.to_str().unwrap();
    let skin = muster();
    assert_eq!(
        run(&["layout", f, "Main", "600", "200", "--scale=150"]),
        layout_report(&skin, "Main", Some((600, 200)), 150).unwrap()
    );
    assert_eq!(
        run(&["res", f, "Skin.Button.Delete", "34", "34"]),
        res_report(&skin, "Skin.Button.Delete", Some((34, 34))).unwrap()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// BUG-137: `--counter Name=Wert` stellt einen Zähler vor dem Layout (wie gespeichert); die
/// davon abhängigen Teile (hier `dmAlt` bei `dmLayout` = 1) erscheinen.
#[test]
fn layout_with_counter_position() {
    use jam_tools::diag::layout_report_counters;
    let skin = muster();
    let plain = layout_report(&skin, "Main", None, 100).unwrap();
    assert!(plain.contains("Main/dmAlt | LayoutContainer | 0,0,0,0 | nein (Bindung)"));
    let set =
        layout_report_counters(&skin, "Main", None, 100, false, &[("dmLayout".into(), 1)]).unwrap();
    assert!(set.contains("# Zähler dmLayout = 1 (vorgegeben)"));
    assert!(
        set.contains("Main/dmAlt | LayoutContainer |")
            && !set.contains("dmAlt | LayoutContainer | 0,0,0,0")
    );
    // Aufruf: fehlerhafte Angabe → Hinweis zum Aufruf (Rückgabe 2)
    let exe = env!("CARGO_BIN_EXE_jam-theme");
    let dir = std::env::temp_dir().join(format!("jam-diag-c-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("DiagMuster.jamps");
    jam_tools::theme::build_to(&root().join("testdata/own/diagmuster"), &file).unwrap();
    let f = file.to_str().unwrap();
    let o = std::process::Command::new(exe)
        .args(["layout", f, "Main", "--counter", "dmLayout=1"])
        .output()
        .unwrap();
    assert!(o.status.success());
    assert!(String::from_utf8_lossy(&o.stdout).contains("# Zähler dmLayout = 1"));
    let bad = std::process::Command::new(exe)
        .args(["layout", f, "Main", "--counter", "dmLayout"])
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(2));
    let _ = std::fs::remove_dir_all(&dir);
}

/// BUG-137 Teil 2: `layout --counter` mit einem Zählerskript, das ein Formular abdockt – die
/// Ausgabe nennt die Größe seines eigenen Fensters (Dock-Bereich + `ContentExtends`, wie im
/// Player) und listet es unter `(abgedockt)`.
#[test]
fn layout_lists_undocked_window_size() {
    use jam_skin_format::xml::{read_text_xml, write_sxml};
    use jam_skin_format::{Resource, ResourceKind};
    let docs = [
        (
            "Schema",
            r#"<skin><providers><provider name="Mode" class="ScriptableOperatorCounter"><properties>
<property name="Module" value="2"/><property name="Script" value="sMode"/></properties></provider></providers>
<forms><form name="Main"><properties><property name="InitialSize" value="400,300"/></properties></form>
<form name="Lib"/></forms></skin>"#,
        ),
        (
            "Main",
            r#"<layout><items><item class="LayoutDockSite" name="LibSite"><properties>
<property name="Alignment" value="laClient"/><property name="ContentExtends" value="9,9,9,9"/>
<property name="AllowedForms" value="Lib" default="Lib"><form name="Lib"/></property></properties></item></items></layout>"#,
        ),
        (
            "Lib",
            r#"<layout><items><item class="LayoutContainer" name="LibFrame"><properties>
<property name="Alignment" value="laClient"/><property name="AlignmentMargins" value="9,9,9,9"/></properties>
<items><item class="LayoutContainer" name="LibBody"><properties><property name="Alignment" value="laClient"/>
<property name="SizeMinimal" value="300,200"/></properties></item></items></item></items></layout>"#,
        ),
    ];
    let mut skin = Skin::new(None);
    for (name, text) in docs {
        let doc = read_text_xml(text).unwrap();
        skin.resources.push(Resource {
            kind: ResourceKind::Layout,
            name: name.into(),
            data: write_sxml(&doc.roots[0]).unwrap(),
        });
    }
    let script = "procedure Execute(var ALayout: Integer);
begin
  if ALayout = 1 then FindObject('Lib').Undock else FindObject('Lib').Dock;
end;";
    skin.resources.push(Resource {
        kind: ResourceKind::Script,
        name: "sMode".into(),
        data: jam_skin_format::script::write_fsxml(
            &jam_skin_format::script::source::compile(script).unwrap(),
        )
        .unwrap(),
    });
    let docked =
        jam_tools::diag::layout_report_counters(&skin, "Main", None, 100, false, &[]).unwrap();
    assert!(!docked.contains("# Fenster"), "{docked}");
    let out = jam_tools::diag::layout_report_counters(
        &skin,
        "Main",
        None,
        100,
        false,
        &[("Mode".into(), 1)],
    )
    .unwrap();
    assert!(
        out.contains("# Fenster Lib 418x318 (abgedockt, eigenes Fenster)"),
        "{out}"
    );
    assert!(
        out.contains("(abgedockt)/[Lib]/LibFrame | LayoutContainer | 9,9,400,300"),
        "{out}"
    );
}

/// BUG-141: `preview --hide Name` verbirgt ein Element (Ursache eingrenzen); ein unbekannter
/// Name wird gemeldet.
#[test]
fn preview_hides_elements() {
    let exe = env!("CARGO_BIN_EXE_jam-theme");
    let dir = std::env::temp_dir().join(format!("jam-diag-h-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("DiagMuster.jamps");
    jam_tools::theme::build_to(&root().join("testdata/own/diagmuster"), &file).unwrap();
    let f = file.to_str().unwrap();
    let png = |name: &str, hide: &[&str]| {
        let out = dir.join(name);
        let mut args = vec!["preview", f, "Main", out.to_str().unwrap()];
        for h in hide {
            args.push("--hide");
            args.push(h);
        }
        let o = std::process::Command::new(exe)
            .args(&args)
            .output()
            .unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        (
            std::fs::read(&out).unwrap(),
            String::from_utf8_lossy(&o.stderr).into_owned(),
        )
    };
    let (full, _) = png("full.png", &[]);
    let (hidden, warn) = png("hidden.png", &["dmTop"]);
    assert_ne!(full, hidden, "dmTop verborgen ändert das Bild");
    assert!(warn.is_empty(), "{warn}");
    let (_, warn) = png("none.png", &["gibtsnicht"]);
    assert!(warn.contains("„gibtsnicht“ nicht gefunden"), "{warn}");
    let _ = std::fs::remove_dir_all(&dir);
}
