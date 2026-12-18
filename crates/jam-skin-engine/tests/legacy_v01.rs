//! Skins der AIMP2-Generation, ACS3 Variante A (`docs/spec/skin-legacy-aimp2.md` v0.2): ein
//! synthetischer Skin mit `main.ini`, Layout-XML, MySknImg-Bildern und `[CustomObjects]` wird
//! umgewandelt, als `AIMPMainForm` geladen und gerendert. Alle Daten synthetisch.

use jam_render::Surface;
use jam_skin_engine::Form;
use jam_skin_format::migrate::migrate_skin;
use jam_skin_format::{ContainerFormat, Resource, ResourceKind, Skin};

/// Deckende Farbe als BGRA-Pixel.
const fn px(r: u8, g: u8, b: u8) -> [u8; 4] {
    [b, g, r, 255]
}

const RED: [u8; 4] = px(255, 0, 0);
const GREEN: [u8; 4] = px(0, 160, 0);
const BLUE: [u8; 4] = px(0, 0, 255);

fn utf16(text: &str) -> Vec<u8> {
    let mut v = vec![0xFF, 0xFE];
    for u in text.encode_utf16() {
        v.extend_from_slice(&u.to_le_bytes());
    }
    v
}

/// MySknImg (`skin-image-formats.md` §5, fester 70-Byte-Kopf): n Einzelbilder nebeneinander,
/// einfarbig; `byte44` = Streckmodus.
fn my_img(fw: u32, h: u32, n: u16, bgra: [u8; 4], byte44: u8) -> Vec<u8> {
    let w = fw * u32::from(n);
    let mut b = b"MySknImg".to_vec();
    b.extend_from_slice(&1u32.to_le_bytes());
    b.extend_from_slice(&(w * h * 4).to_le_bytes());
    b.push(1); // 16
    b.push(0); // 17
    b.extend_from_slice(&n.to_le_bytes()); // 18
    b.extend_from_slice(&[0, 0]); // 20
    b.extend_from_slice(&[1, 4]); // 22, 23
    b.extend_from_slice(&[0, 0, 0]); // 24
    b.push(0); // 27: nebeneinander
    b.extend_from_slice(&[0; 16]); // 28: A
    b.push(byte44); // 44
    b.extend_from_slice(&[0; 16]); // 45: D
    b.push(0); // 61
    b.extend_from_slice(&w.to_le_bytes());
    b.extend_from_slice(&h.to_le_bytes());
    assert_eq!(b.len(), 70);
    for _ in 0..w * h {
        b.extend_from_slice(&bgra);
    }
    b
}

fn place(margins: &str, w: u32, h: u32, z: u32) -> String {
    format!(
        "PlaceAnchors=1,1,0,0\r\nPlaceMargins={margins}\r\nPlaceWidth={w}\r\n\
         PlaceHeight={h}\r\nZOrder={z}\r\n"
    )
}

const LAYOUT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Layout>
  <Item Class="TAIMPLayoutContainerItem" Name="MainFrame" Align="client">
    <Item Class="TAIMPLayoutDockSiteItem" Name="Playlist" Align="client" ControlName="PlaylistFrame"/>
  </Item>
</Layout>"#;

fn skin() -> Skin {
    let ini = format!(
        "[FILE]\r\nSkinName=Probe\r\n[Parents]\r\nPlayBtn=MainFrame\r\nSpec=MainFrame\r\n\
         Unbekannt=MainFrame\r\n[CustomObjects]\r\nSpec=ClassAnimator\r\n\
         [PlayBtn]\r\n{}[Spec]\r\n{}[Unbekannt]\r\n{}",
        place("5,5,0,0", 10, 10, 2),
        place("8,8,0,0", 20, 20, 1),
        place("0,0,0,0", 4, 4, 0),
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
        (
            ResourceKind::Image,
            "MainFrame.myimg",
            my_img(60, 40, 1, RED, 0),
        ),
        (
            ResourceKind::Image,
            "PlayBtn.myimg",
            my_img(10, 10, 4, GREEN, 0),
        ),
        (
            ResourceKind::Image,
            "Spec.myimg",
            my_img(20, 20, 1, BLUE, 0),
        ),
    ] {
        s.resources.push(Resource {
            kind,
            name: name.into(),
            data,
        });
    }
    s
}

/// Umgewandelter ACS3-A-Skin: `AIMPMainForm` wird gebaut und gerendert. Der Container zeigt
/// sein Bild, die Steuerelemente liegen nach `PlaceInfo` in der Reihenfolge nach `ZOrder`
/// (PlayBtn über Spec); das unbekannte Objekt fehlt mit Warnung.
#[test]
fn acs3a_main_form_renders() {
    let m = migrate_skin(&skin()).unwrap();
    let text: Vec<String> = m.warnings.iter().map(|w| w.to_string()).collect();
    assert!(text.iter().any(|w| w.contains("Unbekannt")), "{text:?}");
    let mut f = Form::load(&m.skin, "AIMPMainForm").unwrap();
    let size = f.initial_size();
    assert_eq!(size, (60, 40));
    f.layout(size);
    let mut s = Surface::new(size.0, size.1).unwrap();
    f.render(&mut s);
    let at = |x, y| s.pixel(x, y).unwrap();
    assert_eq!(at(1, 1), RED);
    assert_eq!(at(59, 39), RED);
    // PlayBtn 5..15, Spec 8..28; PlayBtn liegt oben (höhere ZOrder)
    assert_eq!(at(6, 6), GREEN);
    assert_eq!(at(12, 12), GREEN);
    assert_eq!(at(20, 20), BLUE);
    assert_eq!(at(30, 30), RED);
    let rects = f.dump_rects();
    assert!(rects.contains("PlayBtn"), "{rects}");
}
