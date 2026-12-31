//! BUG-141 (Prüfliste 0.14.3, M5 „Skin Settings“ bei 130 %): Bei Skalierung ≠ 100 % fehlten
//! die Steuerelemente in einem `LayoutScrollView` – die Panels erschienen als graue Flächen,
//! ihre Kinder (Schalter, Beschriftungen) nicht. Muster: ScrollView mit Inhalt (laTop, höher als
//! die Ansicht), darin ein graues `Panel` mit einem roten Kind (`Panel` mit Farbe) bei 100, 130
//! und 200 %; danach die Trefferprüfung bei 130 %. Alles synthetisch.

use jam_render::Surface;
use jam_skin_engine::Form;
use jam_skin_format::xml::{read_text_xml, write_sxml};
use jam_skin_format::{Resource, ResourceKind, Skin};

const GREY: u32 = 0xFF80_8080;
const RED: u32 = 0xFFFF_0000;

fn skin() -> Skin {
    let main = format!(
        r#"<layout><items>
  <item class="LayoutScrollView" name="SV"><properties><property name="Alignment" value="laClient"/></properties>
    <items><item class="LayoutContainer" name="Content"><properties><property name="Alignment" value="laTop"/><property name="SizeMinimal" value="0,300"/></properties>
      <controls>
        <control class="Panel" name="Block"><properties>
          <property name="PlaceInfo" anchors="1,1,0,0" margins="20,30,0,0" Size="100,60"/>
          <property name="Color"><property name="Value" value="{GREY}"/></property></properties>
          <controls><control class="Panel" name="Switch"><properties>
            <property name="PlaceInfo" anchors="1,1,0,0" margins="10,10,0,0" Size="30,30"/>
            <property name="Color"><property name="Value" value="{RED}"/></property></properties></control></controls>
        </control>
      </controls></item></items></item>
</items></layout>"#
    );
    let schema = r#"<skin><forms><form name="Main"/></forms></skin>"#;
    let mut s = Skin::new(None);
    for (name, text) in [("Schema", schema.to_owned()), ("Main", main)] {
        let doc = read_text_xml(&text).unwrap();
        s.resources.push(Resource {
            kind: ResourceKind::Layout,
            name: name.into(),
            data: write_sxml(&doc.roots[0]).unwrap(),
        });
    }
    s
}

/// BGRA (vormultipliziert, deckend) → ARGB.
fn argb(p: [u8; 4]) -> u32 {
    u32::from(p[3]) << 24 | u32::from(p[2]) << 16 | u32::from(p[1]) << 8 | u32::from(p[0])
}

#[test]
fn scroll_view_children_drawn_at_every_scale() {
    for (pct, free) in [
        (100u16, false),
        (130, false),
        (200, false),
        (100, true),
        (130, true),
        (200, true),
    ] {
        let mut f = Form::load(&skin(), "Main").unwrap();
        // eigene Fenster des Skins (M5 „Skin Settings“): ScrollView-Inhalt ohne Einfluss auf
        // die Größe (BUG-116/124)
        f.set_scroll_content_free(free);
        f.layout((200, 150));
        let r = f.find("Switch").unwrap().rect;
        assert_eq!((r.x, r.y, r.w, r.h), (30, 40, 30, 30), "Lage logisch");
        let mut s = Surface::new_scaled(200, 150, pct).unwrap();
        f.render(&mut s);
        // Mitte des Schalters (logisch) – rot; daneben im Panel grau
        let at = |x: i32, y: i32| s.pixel(x, y).map(argb);
        assert_eq!(
            at(45, 55),
            Some(RED),
            "{pct} %: Kind im ScrollView sichtbar"
        );
        assert_eq!(at(31, 41), Some(RED), "{pct} %: linke obere Ecke");
        assert_eq!(at(100, 80), Some(GREY), "{pct} %: Panel");
        // in Gerätepixeln an der skalierten Stelle
        let k = f32::from(pct) / 100.0;
        let dev = |v: i32| (v as f32 * k).round() as u32;
        let flat = s.flattened();
        assert_eq!(
            flat.pixel(dev(45) as i32, dev(55) as i32).map(argb),
            Some(RED),
            "{pct} %: Gerätepixel"
        );
    }
}

#[test]
fn scroll_view_hit_test_at_130_percent() {
    let mut f = Form::load(&skin(), "Main").unwrap();
    f.layout((200, 150));
    // die Formular-Koordinaten bleiben logisch; das Fenster rechnet Gerätepixel um
    let hit = f.hit_test(45, 55).expect("Treffer");
    assert_eq!(f.nodes()[hit.node].name.as_deref(), Some("Switch"));
    let hit = f.hit_test(100, 80).expect("Treffer");
    assert_eq!(f.nodes()[hit.node].name.as_deref(), Some("Block"));
}

/// BUG-141: gescrollt – das Kind des Panels bewegt sich mit dem Panel und bleibt sichtbar.
#[test]
fn scrolled_scroll_view_moves_panel_children() {
    for pct in [100u16, 130] {
        let mut f = Form::load(&skin(), "Main").unwrap();
        f.layout((200, 150));
        let sv = f
            .nodes()
            .iter()
            .position(|n| n.name.as_deref() == Some("SV"))
            .unwrap();
        assert!(f.set_scroll_view_offset(sv, 20));
        f.layout((200, 150));
        let p = f.find("Block").unwrap().rect;
        let c = f.find("Switch").unwrap().rect;
        assert_eq!((p.x, p.y), (20, 10), "{pct} %: Panel verschoben");
        assert_eq!((c.x, c.y), (30, 20), "{pct} %: Kind mit verschoben");
        let mut s = Surface::new_scaled(200, 150, pct).unwrap();
        f.render(&mut s);
        assert_eq!(s.pixel(45, 35).map(argb), Some(RED), "{pct} %");
    }
}

/// Zweifarbiges Bild w×h (links rot, rechts blau), ein Einzelbild, Streckmodus Strecken.
fn image(name: &str, w: u32, h: u32, dpi: u16) -> Resource {
    use jam_skin_format::image::*;
    let mut data = Vec::new();
    for _y in 0..h {
        for x in 0..w {
            data.extend_from_slice(if x < w / 2 {
                &[0, 0, 255, 255]
            } else {
                &[255, 0, 0, 255]
            });
        }
    }
    let img = SkinImage {
        source: ImageFormat::Aclimg32,
        version: 1,
        pixels: Some(Pixels {
            format: Pixels::detect_format(&data),
            width: w,
            height: h,
            data,
            compressed: true,
        }),
        layout: Some(Layout {
            orientation: Orientation::Horizontal,
            frame_count: 1,
            ..Layout::default()
        }),
        draw: Some(Draw {
            flags: DrawFlags(1),
            stretch: StretchMode::Stretch,
        }),
        fram: None,
        ifam: None,
        xdpi: Some(dpi),
        legacy: None,
        extra_chunks: Vec::new(),
        chunk_order: Vec::new(),
    };
    Resource {
        kind: ResourceKind::Image,
        name: name.into(),
        data: write_aclimg32(&img).unwrap(),
    }
}

/// Wie [`skin`], das Kind ein `Button` mit Bildsatz `Btn` (96 und 192 dpi) wie M5.
fn skin_with_image_set() -> Skin {
    let mut s = skin();
    for r in &mut s.resources {
        if r.name == "Main" {
            let text = r#"<layout><items>
  <item class="LayoutScrollView" name="SV"><properties><property name="Alignment" value="laClient"/></properties>
    <items><item class="LayoutContainer" name="Content"><properties><property name="Alignment" value="laTop"/><property name="SizeMinimal" value="0,300"/></properties>
      <controls>
        <control class="Panel" name="Block"><properties>
          <property name="PlaceInfo" anchors="1,1,0,0" margins="20,30,0,0" Size="100,60"/></properties>
          <controls><control class="Button" name="Switch"><properties>
            <property name="PlaceInfo" anchors="1,1,0,0" margins="10,10,0,0" Size="30,30"/>
            <property name="Skin" value="Btn"/></properties></control></controls>
        </control>
      </controls></item></items></item>
</items></layout>"#;
            r.data = write_sxml(&read_text_xml(text).unwrap().roots[0]).unwrap();
        }
    }
    s.resources.push(image("Btn@96", 30, 30, 96));
    s.resources.push(image("Btn@192", 60, 60, 192));
    let set = read_text_xml(
        r#"<imageSet><image dpi="96">Btn@96</image><image dpi="192">Btn@192</image></imageSet>"#,
    )
    .unwrap();
    s.resources.push(Resource {
        kind: ResourceKind::ImageSet,
        name: "Btn".into(),
        data: write_sxml(&set.roots[0]).unwrap(),
    });
    s
}

/// BUG-141: Knopf mit Bildsatz (dpi-Varianten) im ScrollView bei 100, 130, 200 %: sichtbar
/// an der skalierten Stelle (links rot, rechts blau).
#[test]
fn image_set_button_in_scroll_view_at_scale() {
    const BLUE: u32 = 0xFF00_00FF;
    for pct in [100u16, 130, 200] {
        let mut f = Form::load(&skin_with_image_set(), "Main").unwrap();
        f.set_scroll_content_free(true);
        f.layout((200, 150));
        let mut s = Surface::new_scaled(200, 150, pct).unwrap();
        f.render(&mut s);
        assert_eq!(
            s.pixel(35, 55).map(argb),
            Some(RED),
            "{pct} %: linke Hälfte"
        );
        assert_eq!(
            s.pixel(55, 55).map(argb),
            Some(BLUE),
            "{pct} %: rechte Hälfte"
        );
    }
}

/// Rahmenbild n×n (wie M5 `BackPanelSettLine`): Rand `a` Pixel deckend weiß, innen
/// durchsichtig; Ränder A = a, Strecken (9-Slice), `XDPI` = dpi.
fn frame(name: &str, n: u32, a: u32, dpi: u16) -> Resource {
    use jam_skin_format::image::*;
    let mut data = Vec::new();
    for y in 0..n {
        for x in 0..n {
            let edge = x < a || y < a || x >= n - a || y >= n - a;
            data.extend_from_slice(if edge {
                &[255, 255, 255, 255]
            } else {
                &[0, 0, 0, 0]
            });
        }
    }
    let img = SkinImage {
        source: ImageFormat::Aclimg32,
        version: 1,
        pixels: Some(Pixels {
            format: Pixels::detect_format(&data),
            width: n,
            height: n,
            data,
            compressed: true,
        }),
        layout: Some(Layout {
            orientation: Orientation::Horizontal,
            frame_count: 1,
            margins: Margins {
                left: a,
                top: a,
                right: a,
                bottom: a,
            },
            ..Layout::default()
        }),
        draw: Some(Draw::for_new_image(
            Margins {
                left: a,
                top: a,
                right: a,
                bottom: a,
            },
            false,
            StretchMode::Stretch,
        )),
        fram: None,
        ifam: Some(FrameColors {
            a: 0,
            b: 1,
            entries: vec![(1, 0)],
        }),
        xdpi: Some(dpi),
        legacy: None,
        extra_chunks: Vec::new(),
        chunk_order: Vec::new(),
    };
    Resource {
        kind: ResourceKind::Image,
        name: name.into(),
        data: write_aclimg32(&img).unwrap(),
    }
}

/// BUG-141 (Antwort 572): Block (grau, mit rotem Kind) und darüber ein gleich großes
/// Geschwister-Panel „…line“ mit eingefärbtem 9-Slice-Rahmen (`ColorMode` 0, `ColorID`,
/// `HitTestMode` 2) und dpi-Varianten 120/144/192 wie M5.
/// `color`: `ColorID` des Rahmens (eine unbekannte ID färbt nicht ein: dann gilt der Bildsatz
/// mit seinen Varianten).
fn skin_with_frame_panel_color(color: &str) -> Skin {
    let main = format!(
        r#"<layout><items>
  <item class="LayoutScrollView" name="SV"><properties><property name="Alignment" value="laClient"/></properties>
    <items><item class="LayoutContainer" name="Content"><properties><property name="Alignment" value="laTop"/><property name="SizeMinimal" value="0,300"/></properties>
      <controls>
        <control class="Panel" name="Block"><properties>
          <property name="PlaceInfo" anchors="1,1,0,0" margins="20,30,0,0" Size="100,60"/>
          <property name="Color"><property name="Value" value="{GREY}"/></property></properties>
          <controls><control class="Panel" name="Switch"><properties>
            <property name="PlaceInfo" anchors="1,1,0,0" margins="10,10,0,0" Size="30,30"/>
            <property name="Color"><property name="Value" value="{RED}"/></property></properties></control></controls>
        </control>
        <control class="Panel" name="Blockline"><properties>
          <property name="PlaceInfo" anchors="1,1,0,0" margins="20,30,0,0" Size="100,60"/>
          <property name="Skin" link="T.Line" HitTestMask="0" HitTestMode="2" ColorMode="0" ColorID="{color}"/></properties></control>
      </controls></item></items></item>
</items></layout>"#
    );
    let schema = r#"<skin><properties><resources>
  <item><property name="ID" value="C.Line"/><property name="ResourceClassName" value="TACLResourceColor"/>
    <property name="Resource"><property name="Value" value="4290822336"/></property></item>
  <item><property name="ID" value="T.Line"/><property name="ResourceClassName" value="TASETexture"/>
    <property name="Resource" value="Line"/></item>
</resources></properties><forms><form name="Main"/></forms></skin>"#;
    let mut s = Skin::new(None);
    for (name, text) in [("Schema", schema.to_owned()), ("Main", main)] {
        let doc = read_text_xml(&text).unwrap();
        s.resources.push(Resource {
            kind: ResourceKind::Layout,
            name: name.into(),
            data: write_sxml(&doc.roots[0]).unwrap(),
        });
    }
    for (n, size, a, dpi) in [
        ("Line@96", 30, 8, 96),
        ("Line@120", 38, 10, 120),
        ("Line@144", 45, 12, 144),
        ("Line@192", 60, 16, 192),
    ] {
        s.resources.push(frame(n, size, a, dpi));
    }
    let set = read_text_xml(
        r#"<imageSet><image dpi="96">Line@96</image><image dpi="120">Line@120</image><image dpi="144">Line@144</image><image dpi="192">Line@192</image></imageSet>"#,
    )
    .unwrap();
    s.resources.push(Resource {
        kind: ResourceKind::ImageSet,
        name: "Line".into(),
        data: write_sxml(&set.roots[0]).unwrap(),
    });
    s
}

/// BUG-141: Das eingefärbte Rahmen-Panel über dem Block deckt bei keiner Skalierung die Kinder
/// zu (Mitte des 9-Slice bleibt durchsichtig).
#[test]
fn frame_panel_keeps_children_visible_at_scale() {
    for (pct, color) in [100u16, 110, 125, 130, 150, 200]
        .into_iter()
        .flat_map(|p| [(p, "C.Line"), (p, "C.Fehlt")])
    {
        let mut f = Form::load(&skin_with_frame_panel_color(color), "Main").unwrap();
        f.set_scroll_content_free(true);
        f.layout((200, 150));
        let mut s = Surface::new_scaled(200, 150, pct).unwrap();
        f.render(&mut s);
        assert_eq!(
            s.pixel(45, 55).map(argb),
            Some(RED),
            "{pct} % {color}: Kind sichtbar"
        );
        assert_eq!(
            s.pixel(100, 70).map(argb),
            Some(GREY),
            "{pct} % {color}: Block sichtbar"
        );
        let edge = s.pixel(21, 31).map(argb).unwrap();
        assert_ne!(edge, GREY, "{pct} % {color}: Rahmen gezeichnet");
    }
}
