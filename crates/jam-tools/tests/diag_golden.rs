//! N13: Golden-Tests der Diagnosebefehle `jam-theme layout` und `jam-theme res` mit dem
//! eigenen Muster-Skin `testdata/own/diagmuster` (gebaut wie `jam-theme build`).
//!
//! Neu schreiben (nach gewollten Änderungen der Ausgabe): `JAM_GOLDEN_UPDATE=1` setzen.

use std::path::{Path, PathBuf};

use jam_skin_format::Skin;
use jam_tools::diag::{layout_report, res_report};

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
    check("diag_layout.txt", &out);
    // Gründe der Sichtbarkeit wie verlangt
    assert!(out.contains("Main/dmWide | LayoutContainer | 0,40,300,160 | nein (AutoHide)"));
    assert!(out.contains("Main/dmWide/dmWideButton | Button | 4,44,20,20 | nein (Eltern)"));
    assert!(out.contains("| nein (Bindung) |"));
    assert!(out.contains("Main/dmHidden | LayoutContainer | 0,0,0,0 | nein (Eigenschaft)"));
    assert!(out.contains("Main/PanelSite/[Panel]/pnBody/pnButton"));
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
    check("diag_res.txt", &out);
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
