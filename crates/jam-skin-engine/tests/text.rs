//! `docs/spec/skin-text.md` v0.7, Testfälle 1–16 und Ergänzungen, BUG-004. Schriftdateien kommen aus
//! den Systempaketen (`fonts-dejavu-core`, `fonts-liberation`, `fonts-wine`); fehlt eine, wird
//! der Test mit Hinweis übersprungen. Eingebettete Schriften werden im Test synthetisch
//! erzeugt (minimale TrueType-Datei).

use std::path::Path;

use jam_render::{Rect, Surface};
use jam_skin_engine::text::{self, FontDb, ShadowDir, TextLayout};
use jam_skin_engine::{FontSpec, Form, ShadowSpec};
use jam_skin_format::container::ContainerFormat;
use jam_skin_format::image::{
    write_aclimg32, ContentOffsets, Draw, DrawFlags, ImageFormat, Layout, Orientation, Pixels,
    SkinImage, StretchMode,
};
use jam_skin_format::migrate::migrate_skin;
use jam_skin_format::xml::{write_sxml, Element};
use jam_skin_format::{Resource, ResourceKind, Skin};

const TAHOMA: &str = "/usr/share/wine/fonts/tahoma.ttf";
const TAHOMA_BOLD: &str = "/usr/share/wine/fonts/tahomabd.ttf";
const DEJAVU: &str = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf";
const LIBERATION: &str = "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf";

/// Prüft, ob die Schriftdateien da sind; sonst Hinweis und `false`.
fn fonts_present(paths: &[&str]) -> bool {
    let missing: Vec<&&str> = paths.iter().filter(|p| !Path::new(p).exists()).collect();
    if missing.is_empty() {
        true
    } else {
        eprintln!("übersprungen: Schriftdatei(en) fehlen: {missing:?} (siehe Containerfile)");
        false
    }
}

fn prop(name: &str, value: &str) -> Element {
    Element::new("property")
        .attr("name", name)
        .attr("value", value)
}

fn nested(name: &str, children: Vec<Element>) -> Element {
    let mut p = Element::new("property").attr("name", name);
    p.children = children;
    p
}

/// Schriftangabe mit Unterwerten.
fn font(name: &str, list: &[(&str, &str)], extra: Vec<Element>) -> Element {
    let mut c: Vec<Element> = list.iter().map(|(n, v)| prop(n, v)).collect();
    c.extend(extra);
    nested(name, c)
}

fn control(class: &str, name: &str, place: (i32, i32, i32, i32), props: Vec<Element>) -> Element {
    let (x, y, w, h) = place;
    let mut p = Element::new("properties").child(
        Element::new("property")
            .attr("name", "PlaceInfo")
            .attr("anchors", "1,1,0,0")
            .attr("margins", format!("{x},{y},0,0"))
            .attr("Size", format!("{w},{h}")),
    );
    p.children.extend(props);
    Element::new("control")
        .attr("class", class)
        .attr("name", name)
        .child(p)
}

/// Formular mit einem `laClient`-Container und Steuerelementen.
fn form_doc(controls: Vec<Element>) -> Element {
    let mut items = Element::new("items");
    items.children = vec![Element::new("item")
        .attr("class", "LayoutContainer")
        .attr("name", "Root")
        .child(Element::new("properties").child(prop("Alignment", "laClient")))];
    let mut c = Element::new("controls");
    c.children = controls;
    Element::new("layout").child(items).child(c)
}

fn skin(doc: Element, schema_extra: Vec<Element>, extra: Vec<Resource>) -> Skin {
    let mut sk = Element::new("skin")
        .child(Element::new("forms").child(Element::new("form").attr("name", "Main")));
    sk.children.extend(schema_extra);
    let mut s = Skin::new(None);
    s.resources.push(Resource {
        kind: ResourceKind::Layout,
        name: "Schema".into(),
        data: write_sxml(&sk).unwrap(),
    });
    s.resources.push(Resource {
        kind: ResourceKind::Layout,
        name: "Main".into(),
        data: write_sxml(&doc).unwrap(),
    });
    s.resources.extend(extra);
    s
}

fn load(s: &Skin, size: (u32, u32)) -> (Form, Surface) {
    let mut f = Form::load(s, "Main").unwrap();
    f.layout(size);
    let mut sf = Surface::new(size.0, size.1).unwrap();
    f.render(&mut sf);
    (f, sf)
}

fn node(f: &Form, name: &str) -> usize {
    f.nodes()
        .iter()
        .position(|n| n.name.as_deref() == Some(name))
        .unwrap()
}

fn pixel(s: &Surface, x: i32, y: i32) -> [u8; 4] {
    let i = ((y as u32 * s.width() + x as u32) * 4) as usize;
    let d = s.data();
    [d[i], d[i + 1], d[i + 2], d[i + 3]]
}

// ---------------------------------------------------------------------------------------
// Minimale TrueType-Datei (synthetisch): Glyph 1 = Rechteck für 'A' und 'H', Familie frei.

fn be16(v: &mut Vec<u8>, x: u16) {
    v.extend_from_slice(&x.to_be_bytes());
}

fn be32(v: &mut Vec<u8>, x: u32) {
    v.extend_from_slice(&x.to_be_bytes());
}

/// TrueType mit unitsPerEm 1000, usWinAscent 800, usWinDescent 200; Zeichen 'A' und 'H' →
/// Rechteck x 100…500, y 0…700, Vorschub 600.
fn synthetic_ttf(family: &str, bold: bool) -> Vec<u8> {
    synthetic_ttf_ext(family, bold, (800, 200), Vec::new(), &[RECT_H])
}

/// Glyphe 1 der synthetischen Schrift: Rechteck 100…500 × 0…700.
const RECT_H: [i16; 4] = [100, 0, 500, 700];

/// Wie [`synthetic_ttf`] mit usWinAscent/usWinDescent `win`, weiteren Tabellen und Glyphe 1
/// aus den Rechtecken `glyph1` (x0, y0, x1, y1; je eine Kontur, keine Instruktionen).
fn synthetic_ttf_ext(
    family: &str,
    bold: bool,
    win: (u16, u16),
    extra: Vec<(&'static [u8; 4], Vec<u8>)>,
    glyph1: &[[i16; 4]],
) -> Vec<u8> {
    synthetic_ttf_chars(family, bold, win, extra, glyph1, [0x41, 0x48])
}

/// Wie [`synthetic_ttf_ext`], Glyphe 1 für die beiden Zeichen `chars` (aufsteigend) statt
/// 'A' und 'H' (BUG-098: Symbolschrift nur mit Zeichen des privaten Bereichs).
fn synthetic_ttf_chars(
    family: &str,
    bold: bool,
    win: (u16, u16),
    extra: Vec<(&'static [u8; 4], Vec<u8>)>,
    glyph1: &[[i16; 4]],
    chars: [u16; 2],
) -> Vec<u8> {
    let mut head = Vec::new();
    be32(&mut head, 0x0001_0000);
    be32(&mut head, 0x0001_0000);
    be32(&mut head, 0);
    be32(&mut head, 0x5F0F_3CF5);
    be16(&mut head, 0);
    be16(&mut head, 1000);
    head.extend_from_slice(&[0; 16]);
    for v in [0u16, 0, 600, 800] {
        be16(&mut head, v);
    }
    be16(&mut head, u16::from(bold)); // macStyle
    be16(&mut head, 8);
    be16(&mut head, 2);
    be16(&mut head, 0); // indexToLocFormat: kurz
    be16(&mut head, 0);

    let mut hhea = Vec::new();
    be32(&mut hhea, 0x0001_0000);
    be16(&mut hhea, 800);
    be16(&mut hhea, (-200i16) as u16);
    be16(&mut hhea, 0);
    be16(&mut hhea, 600);
    hhea.extend_from_slice(&[0; 22]);
    be16(&mut hhea, 2); // numberOfHMetrics

    let mut maxp = Vec::new();
    be32(&mut maxp, 0x0000_5000);
    be16(&mut maxp, 2);

    let mut os2 = vec![0u8; 86];
    os2[0..2].copy_from_slice(&1u16.to_be_bytes());
    os2[4..6].copy_from_slice(&(if bold { 700u16 } else { 400 }).to_be_bytes());
    os2[62..64].copy_from_slice(&(if bold { 0x20u16 } else { 0x40 }).to_be_bytes());
    os2[68..70].copy_from_slice(&800u16.to_be_bytes()); // sTypoAscender
    os2[70..72].copy_from_slice(&(-200i16).to_be_bytes());
    os2[74..76].copy_from_slice(&win.0.to_be_bytes()); // usWinAscent
    os2[76..78].copy_from_slice(&win.1.to_be_bytes()); // usWinDescent

    let fam: Vec<u8> = family
        .encode_utf16()
        .flat_map(|u| u.to_be_bytes())
        .collect();
    let mut name = Vec::new();
    be16(&mut name, 0);
    be16(&mut name, 1);
    be16(&mut name, 18);
    for v in [3u16, 1, 0x409, 1, fam.len() as u16, 0] {
        be16(&mut name, v);
    }
    name.extend_from_slice(&fam);

    let mut cmap = Vec::new();
    be16(&mut cmap, 0);
    be16(&mut cmap, 1);
    be16(&mut cmap, 3);
    be16(&mut cmap, 1);
    be32(&mut cmap, 12);
    // Format 4: Segmente 'A', 'H' (bzw. `chars`), 0xFFFF
    let segs: [(u16, u16); 3] = [(chars[0], chars[0]), (chars[1], chars[1]), (0xFFFF, 0xFFFF)];
    be16(&mut cmap, 4);
    be16(&mut cmap, (16 + 8 * segs.len()) as u16);
    be16(&mut cmap, 0);
    be16(&mut cmap, (segs.len() * 2) as u16);
    for v in [4u16, 1, 2] {
        be16(&mut cmap, v);
    }
    for s in segs {
        be16(&mut cmap, s.1);
    }
    be16(&mut cmap, 0);
    for s in segs {
        be16(&mut cmap, s.0);
    }
    for s in segs {
        let delta = if s.0 == 0xFFFF {
            1
        } else {
            1u16.wrapping_sub(s.0)
        };
        be16(&mut cmap, delta);
    }
    for _ in segs {
        be16(&mut cmap, 0);
    }

    let mut hmtx = Vec::new();
    for (adv, lsb) in [(500u16, 0u16), (600, 100)] {
        be16(&mut hmtx, adv);
        be16(&mut hmtx, lsb);
    }

    // Glyphe 0 (`.notdef`): niedriges Rechteck 50…450 × 0…300 (§3 v0.18 Ersatzglyphe)
    let mut glyf = Vec::new();
    be16(&mut glyf, 1);
    for v in [50i16, 0, 450, 300] {
        be16(&mut glyf, v as u16);
    }
    be16(&mut glyf, 3);
    be16(&mut glyf, 0);
    glyf.extend_from_slice(&[1, 1, 1, 1]);
    for v in [50i16, 400, 0, -400] {
        be16(&mut glyf, v as u16);
    }
    for v in [0i16, 0, 300, 0] {
        be16(&mut glyf, v as u16);
    }
    let notdef_end = glyf.len();
    be16(&mut glyf, glyph1.len() as u16);
    let bbox = [
        glyph1.iter().map(|r| r[0]).min().unwrap(),
        glyph1.iter().map(|r| r[1]).min().unwrap(),
        glyph1.iter().map(|r| r[2]).max().unwrap(),
        glyph1.iter().map(|r| r[3]).max().unwrap(),
    ];
    for v in bbox {
        be16(&mut glyf, v as u16);
    }
    for k in 0..glyph1.len() {
        be16(&mut glyf, (4 * k + 3) as u16);
    }
    be16(&mut glyf, 0);
    glyf.extend(std::iter::repeat_n(1u8, 4 * glyph1.len()));
    let pts: Vec<(i16, i16)> = glyph1
        .iter()
        .flat_map(|r| [(r[0], r[1]), (r[2], r[1]), (r[2], r[3]), (r[0], r[3])])
        .collect();
    let mut prev = 0i16;
    for p in &pts {
        be16(&mut glyf, (p.0 - prev) as u16);
        prev = p.0;
    }
    prev = 0;
    for p in &pts {
        be16(&mut glyf, (p.1 - prev) as u16);
        prev = p.1;
    }
    if glyf.len() % 2 == 1 {
        glyf.push(0);
    }
    let mut loca = Vec::new();
    for v in [0u16, (notdef_end / 2) as u16, (glyf.len() / 2) as u16] {
        be16(&mut loca, v);
    }

    let mut tables: Vec<(&[u8; 4], Vec<u8>)> = vec![
        (b"OS/2", os2),
        (b"cmap", cmap),
        (b"glyf", glyf),
        (b"head", head),
        (b"hhea", hhea),
        (b"hmtx", hmtx),
        (b"loca", loca),
        (b"maxp", maxp),
        (b"name", name),
    ];
    tables.extend(extra);
    tables.sort_by_key(|t| *t.0);
    let mut out = Vec::new();
    be32(&mut out, 0x0001_0000);
    be16(&mut out, tables.len() as u16);
    for v in [128u16, 3, 16] {
        be16(&mut out, v);
    }
    let mut offset = 12 + 16 * tables.len();
    let mut body = Vec::new();
    for (tag, data) in &tables {
        out.extend_from_slice(*tag);
        be32(&mut out, 0);
        be32(&mut out, offset as u32);
        be32(&mut out, data.len() as u32);
        body.extend_from_slice(data);
        while body.len() % 4 != 0 {
            body.push(0);
        }
        offset = 12 + 16 * tables.len() + body.len();
    }
    out.extend_from_slice(&body);
    out
}

fn font_resource(name: &str, family: &str) -> Resource {
    Resource {
        kind: ResourceKind::Font,
        name: name.into(),
        data: synthetic_ttf(family, false),
    }
}

// ---------------------------------------------------------------------------------------

/// Testfall 1: Höhe in Windows-Semantik.
#[test]
fn case1_height() {
    if !fonts_present(&[TAHOMA]) {
        return;
    }
    let m = FontDb::default().find("Tahoma", false, false).unwrap();
    assert!(m.file.origin.ends_with("tahoma.ttf"), "{}", m.file.origin);
    let fm = text::metrics(&m).unwrap();
    assert_eq!(
        (fm.units_per_em, fm.win_ascent, fm.win_descent),
        (2048.0, 2049.0, 423.0)
    );
    assert_eq!(fm.em_for_height(-20), 20.0);
    assert!((fm.em_for_height(20) - 16.57).abs() <= 0.01);
    let (_, _, h) = fm.line(20.0);
    assert!((h - 24.14).abs() <= 0.01, "{h}");
    // Höhe 0: Vorgabe −11
    assert_eq!(fm.em_for_height(0), 11.0);
}

/// TextDisplay 400×40 mit Text `H` in Tahoma −20.
fn case2_skin() -> Skin {
    let doc = form_doc(vec![control(
        "TextDisplay",
        "T",
        (0, 0, 400, 40),
        vec![
            prop("Template", "H"),
            font(
                "Font",
                &[("Name", "Tahoma"), ("Height", "-20"), ("Color", "-1")],
                vec![],
            ),
        ],
    )]);
    skin(doc, vec![], vec![])
}

/// Testfall 2: Lage ohne Ausrichtung.
#[test]
fn case2_position() {
    if !fonts_present(&[TAHOMA]) {
        return;
    }
    let (f, sf) = load(&case2_skin(), (400, 40));
    let (txt, t) = f.text_layout(node(&f, "T")).unwrap();
    assert_eq!(txt, "H");
    assert!((t.baseline - 28).abs() <= 1, "Grundlinie {}", t.baseline);
    let ink = t.ink().unwrap();
    assert!(ink.x <= 2, "{ink:?}");
    // H steht auf der Grundlinie
    assert!((ink.bottom() - t.baseline).abs() <= 1, "{ink:?}");
    // gezeichnet: weiße Pixel in der Tinte
    let mut white = false;
    for y in ink.y..ink.bottom() {
        for x in ink.x..ink.right() {
            white |= pixel(&sf, x, y) == [255, 255, 255, 255];
        }
    }
    assert!(white);
}

/// Bild w×h, ein Einzelbild, einfarbig, mit Content Offsets.
fn image(name: &str, w: u32, h: u32, offsets: ContentOffsets) -> Resource {
    let data: Vec<u8> = [40u8, 40, 40, 255].repeat((w * h) as usize);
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
            content_offsets: offsets,
            ..Layout::default()
        }),
        draw: Some(Draw {
            flags: DrawFlags(1),
            stretch: StretchMode::Stretch,
        }),
        fram: None,
        ifam: None,
        xdpi: Some(96),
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

/// Testfall 3: Button mit Content Offsets, Beschriftung waagerecht mittig im Rest.
#[test]
fn case3_button_content_offsets() {
    if !fonts_present(&[TAHOMA]) {
        return;
    }
    let doc = form_doc(vec![control(
        "Button",
        "B",
        (0, 0, 78, 26),
        vec![
            prop("Skin", "BtnImg"),
            prop("Caption", "MENU"),
            nested(
                "Fonts",
                vec![font(
                    "Normal",
                    &[("Name", "Tahoma"), ("Height", "-11"), ("Color", "-1")],
                    vec![],
                )],
            ),
        ],
    )]);
    let offsets = ContentOffsets {
        left: 25,
        top: 0,
        right: 0,
        bottom: 0,
    };
    let s = skin(doc, vec![], vec![image("BtnImg", 78, 26, offsets)]);
    let (f, _) = load(&s, (78, 26));
    let b = node(&f, "B");
    assert_eq!(f.text_rect(b), Rect::new(25, 0, 53, 26));
    let t = f.text_layout(b).unwrap().1;
    let ink = t.ink().unwrap();
    // v0.8 §5.1: mittig nach dem Textmaß M, nicht nach der Tinte. ppem 11: gehintet
    // M 9 + E 6 + N 8 + U 7 = 30, k = 3 → M = 33, Stift 25 + 10 = 35; die Bitmap-Tinte (27
    // breit) hat ihre Mitte deshalb bei 48,5, 3 links von 51,5 (Antwort 70 d, Rückfrage 72)
    assert_eq!((t.measure, t.pen), (33, 35), "{ink:?}");
    let mid = (ink.x * 2 + ink.w) as f32 / 2.0;
    assert!((mid - 51.5).abs() <= 3.0, "Mitte {mid}, {ink:?}");
    // senkrecht mittig
    let vmid = (ink.y * 2 + ink.h) as f32 / 2.0;
    assert!((vmid - 13.0).abs() <= 2.0, "{ink:?}");
}

/// Sprachtabelle als UTF-16LE mit BOM.
fn language(name: &str, body: &str) -> Resource {
    let mut data = vec![0xFF, 0xFE];
    data.extend(body.encode_utf16().flat_map(|u| u.to_le_bytes()));
    Resource {
        kind: ResourceKind::Language,
        name: name.into(),
        data,
    }
}

/// Testfall 4: `@Lng:N;` aus der Sprachtabelle, Vorgabe aus dem Schema.
#[test]
fn case4_localized_caption() {
    let doc = form_doc(vec![
        control(
            "Button",
            "B",
            (0, 0, 100, 20),
            vec![prop("Caption", "@Lng:2;")],
        ),
        control(
            "Button",
            "Mixed",
            (0, 20, 100, 20),
            vec![prop("Caption", "<@Lng:1;|@lng:9;|@Lng:x;>")],
        ),
        control(
            "Button",
            "Unknown",
            (0, 40, 100, 20),
            vec![prop("Caption", "@Lng:7;")],
        ),
    ]);
    let schema = vec![Element::new("localizations")
        .attr("default", "English")
        .child(Element::new("item").with_text("English"))];
    let s = skin(
        doc,
        schema,
        vec![language(
            "English",
            "[Info]\r\n1=nicht\r\n[SkinCustoms]\r\n1=MENU\r\n2=Music Library\r\n",
        )],
    );
    let (mut f, _) = load(&s, (100, 60));
    assert_eq!(f.localization().language(), "english");
    assert_eq!(f.text_of(node(&f, "B")).as_deref(), Some("Music Library"));
    assert_eq!(
        f.text_of(node(&f, "Mixed")).as_deref(),
        Some("<MENU||@Lng:x;>")
    );
    assert_eq!(f.text_of(node(&f, "Unknown")), None);
    // Sprache ohne eigene Tabelle: Vorgabe English
    f.set_language("russian.lng");
    assert_eq!(f.text_of(node(&f, "B")).as_deref(), Some("Music Library"));
    // ohne Vorgabe und ohne passende Tabelle: leer
    let s2 = skin(
        form_doc(vec![control(
            "Button",
            "B",
            (0, 0, 100, 20),
            vec![prop("Caption", "@Lng:2;")],
        )]),
        vec![],
        vec![language("English", "[SkinCustoms]\r\n2=Music Library\r\n")],
    );
    let (mut f2, _) = load(&s2, (100, 20));
    f2.set_language("Russian");
    assert_eq!(f2.text_of(node(&f2, "B")), None);
}

/// Testfall 5: Schriftsuche – eingebettete Familie vor allem anderen; Ersatz für `Segoe UI`
/// ist seit BUG-120 (`skin-text.md` v0.26) die mitgelieferte Selawik (vorher Liberation Sans,
/// das breiter läuft und M5-Beschriftungen abschnitt), übrige Familien bleiben bei Liberation.
#[test]
fn case5_font_lookup() {
    let s = skin(
        form_doc(vec![]),
        vec![],
        vec![font_resource("whatever.ttf", "Foo")],
    );
    let db = FontDb::from_skin(&s);
    assert_eq!(db.embedded().len(), 1);
    assert_eq!(db.embedded()[0].family, "foo");
    let m = db.find("foo", false, false).unwrap();
    assert_eq!(m.file.origin, "whatever.ttf");
    // fett gewünscht, kein fetter Schnitt: künstlich
    assert!(db.find("FOO", true, false).unwrap().synthetic_bold);
    // BUG-120: Segoe UI je Gewicht → Selawik (ins Programm gebunden, ohne Systemschriften)
    for (fam, bold, file) in [
        ("Segoe UI", false, "selawk.ttf"),
        ("Segoe UI Light", false, "selawkl.ttf"),
        ("Segoe UI Semilight", false, "selawksl.ttf"),
        ("Segoe UI Semibold", false, "selawksb.ttf"),
        ("Segoe UI Bold", false, "selawkb.ttf"),
        ("Segoe UI", true, "selawkb.ttf"),
    ] {
        let m = db.find(fam, bold, false).unwrap();
        assert_eq!(m.file.origin, file, "{fam} fett={bold}");
        assert!(!m.synthetic_bold);
    }
    assert!(db.find("Segoe UI", false, true).unwrap().synthetic_italic);
    if fonts_present(&[LIBERATION]) {
        let m = db.find("Arial", true, false).unwrap();
        assert!(
            m.file.origin.contains("LiberationSans-Bold"),
            "{}",
            m.file.origin
        );
        assert!(!m.synthetic_bold);
    }
    if fonts_present(&[TAHOMA, TAHOMA_BOLD]) {
        let m = db.find("tahoma", true, false).unwrap();
        assert!(m.file.origin.ends_with("tahomabd.ttf"), "{}", m.file.origin);
    }
}

/// Synthetische Schrift im Formular: Text „HH“ in `Foo`, Höhe −20 (em 20 → Rechteck 8×14).
fn foo_text_skin(
    font_extra: Vec<Element>,
    list: &[(&str, &str)],
    place: (i32, i32, i32, i32),
) -> Skin {
    let mut fl = vec![("Name", "Foo"), ("Height", "-20"), ("Color", "-1")];
    fl.extend(list.iter().copied());
    let doc = form_doc(vec![control(
        "TextDisplay",
        "T",
        place,
        vec![
            prop("Template", "HH"),
            font("Font", &fl, font_extra),
            prop("Alignment", "taLeftJustify"),
        ],
    )]);
    skin(doc, vec![], vec![font_resource("foo.ttf", "Foo")])
}

/// Geometrie mit der synthetischen Schrift: em 20, Aufstieg 16, Zeilenhöhe 20.
#[test]
fn synthetic_font_geometry() {
    let s = foo_text_skin(vec![], &[], (0, 0, 100, 40));
    let (f, sf) = load(&s, (100, 40));
    let (_, t) = f.text_layout(node(&f, "T")).unwrap();
    assert_eq!(t.font_origin, "foo.ttf");
    // Zeilenbox 20 hoch, mittig in 40: Oberkante 10, Grundlinie 10 + 16
    assert_eq!((t.line_top, t.baseline), (10, 26));
    // Rechteck 100…500 bei Vorschub 600 → x 2…10 und 14…22, y 26−14 = 12 … 26
    assert_eq!(t.ink(), Some(Rect::new(2, 12, 20, 14)));
    assert_eq!(pixel(&sf, 5, 20), [255, 255, 255, 255]);
    assert_eq!(pixel(&sf, 12, 20), [0, 0, 0, 0]);
}

/// Testfall 6: Schatten `mzBottom`, Size 3, Blur 0, rot, unter weißem Text.
#[test]
fn case6_shadow_bottom() {
    let shadow = font(
        "Shadow",
        &[
            ("Color", "4294901760"),
            ("Direction", "mzBottom"),
            ("Size", "3"),
            ("Blur", "0"),
        ],
        vec![],
    );
    let s = foo_text_skin(vec![shadow], &[], (0, 0, 100, 40));
    let (f, sf) = load(&s, (100, 40));
    let (_, t) = f.text_layout(node(&f, "T")).unwrap();
    // Block aus Zeile (20) und Schatten (3) = 23 in 40: Oberkante 8, Grundlinie 24 (§6 v0.6)
    assert_eq!((t.line_top, t.baseline), (8, 24));
    let text_ink = t.mask.ink().unwrap();
    assert_eq!(text_ink, Rect::new(2, 10, 20, 14));
    let red = [0, 0, 255, 255];
    // unter dem Text bis 3 Pixel unterhalb der Tinte rot, darunter nichts
    for dy in 0..3 {
        assert_eq!(pixel(&sf, 5, text_ink.bottom() + dy), red, "dy={dy}");
    }
    assert_eq!(pixel(&sf, 5, text_ink.bottom() + 3), [0, 0, 0, 0]);
    // Text liegt über dem Schatten
    assert_eq!(pixel(&sf, 5, text_ink.bottom() - 1), [255, 255, 255, 255]);
    // Hüllrechteck umfasst den Schatten
    assert_eq!(t.ink(), Some(Rect::new(2, 10, 20, 17)));
}

/// Schatten `mzClient`: ringsum um Size verbreitert.
#[test]
fn shadow_around() {
    let shadow = font(
        "Shadow",
        &[
            ("Color", "-16777216"),
            ("Direction", "mzClient"),
            ("Size", "1"),
        ],
        vec![],
    );
    let s = foo_text_skin(vec![shadow], &[], (0, 0, 100, 40));
    let (f, _) = load(&s, (100, 40));
    let (_, t) = f.text_layout(node(&f, "T")).unwrap();
    assert_eq!(t.ink(), Some(Rect::new(1, 11, 22, 16)));
    assert_eq!(
        text::ShadowDir::parse(Some("mzTop")),
        ShadowDir::Offset(0, -1)
    );
}

/// Testfall 7: `--dump-rects` enthält eine Zeile `text „H“ (…)` unter dem Element.
#[test]
fn case7_dump_rects() {
    if !fonts_present(&[TAHOMA]) {
        return;
    }
    let (f, _) = load(&case2_skin(), (400, 40));
    let dump = f.dump_rects();
    let lines: Vec<&str> = dump.lines().collect();
    let k = lines
        .iter()
        .position(|l| l.trim_start().starts_with("control TextDisplay „T“"))
        .unwrap();
    let t = lines[k + 1];
    assert!(t.trim_start().starts_with("text „H“ ("), "{dump}");
    let indent = |l: &str| l.len() - l.trim_start().len();
    assert_eq!(indent(t), indent(lines[k]) + 2);
    let ink = f.text_layout(node(&f, "T")).unwrap().1.ink().unwrap();
    assert!(t.ends_with(&format!("({},{},{},{})", ink.x, ink.y, ink.w, ink.h)));
}

/// Vorlagen mit Makro zeichnen nichts; wörtliche schon (§1).
#[test]
fn templates_with_macros_are_not_drawn() {
    let doc = form_doc(vec![
        control(
            "TextDisplay",
            "Lit",
            (0, 0, 100, 20),
            vec![prop("Template", "Kbps")],
        ),
        control(
            "TextDisplay",
            "Mac",
            (0, 20, 100, 20),
            vec![prop("Template", "%Title")],
        ),
        control(
            "TextDisplay",
            "Pct",
            (0, 40, 100, 20),
            vec![prop("Template", "100 %")],
        ),
    ]);
    let s = skin(doc, vec![], vec![]);
    let (f, _) = load(&s, (100, 60));
    assert_eq!(f.text_of(node(&f, "Lit")).as_deref(), Some("Kbps"));
    assert_eq!(f.text_of(node(&f, "Mac")), None);
    assert_eq!(f.text_of(node(&f, "Pct")).as_deref(), Some("100 %"));
}

/// Überlauf wird am Textrechteck abgeschnitten (§5); rechtsbündig.
#[test]
fn overflow_is_clipped_and_right_aligned() {
    let s = foo_text_skin(vec![], &[], (0, 0, 15, 40));
    let (f, _) = load(&s, (100, 40));
    let (_, t) = f.text_layout(node(&f, "T")).unwrap();
    assert_eq!(t.ink(), Some(Rect::new(2, 12, 13, 14)));
    let doc = form_doc(vec![control(
        "TextDisplay",
        "T",
        (0, 0, 100, 40),
        vec![
            prop("Template", "H"),
            font("Font", &[("Name", "Foo"), ("Height", "-20")], vec![]),
            prop("Alignment", "taRightJustify"),
            prop("AlignmentVertical", "taAlignTop"),
        ],
    )]);
    let s = skin(doc, vec![], vec![font_resource("foo.ttf", "Foo")]);
    let (f, sf) = load(&s, (100, 40));
    let (_, t) = f.text_layout(node(&f, "T")).unwrap();
    // Vorschub 12, M = 12 + k (ppem 20 → 6) = 18 (§5.1 v0.8): Stift 82, Rechteck x 84…92;
    // oben: Grundlinie 16
    assert_eq!((t.pen, t.measure), (82, 18));
    assert_eq!(t.ink(), Some(Rect::new(84, 2, 8, 14)));
    // ohne Farbe: schwarz, deckend
    assert_eq!(pixel(&sf, 86, 8), [0, 0, 0, 255]);
}

/// `gasp`: Liberation Sans mit Zellenhöhe 13 einfarbig, Tahoma em 20 geglättet (§6).
#[test]
fn gasp_controls_antialiasing() {
    if !fonts_present(&[TAHOMA, LIBERATION]) {
        return;
    }
    let cov = |name: &str, height: &str| {
        let doc = form_doc(vec![control(
            "TextDisplay",
            "T",
            (0, 0, 300, 40),
            vec![
                prop("Template", "HHxgp|ÄW"),
                font("Font", &[("Name", name), ("Height", height)], vec![]),
            ],
        )]);
        let s = skin(doc, vec![], vec![]);
        let (f, _) = load(&s, (300, 40));
        f.text_layout(node(&f, "T")).unwrap().1.mask.cov
    };
    let lib = cov("Liberation Sans", "13");
    assert!(lib.iter().all(|&c| c == 0.0 || c == 1.0));
    assert!(lib.contains(&1.0));
    let tah = cov("Tahoma", "-20");
    assert!(tah.iter().any(|&c| c > 0.0 && c < 1.0));
    // 16 Graustufen
    assert!(tah
        .iter()
        .all(|&c| ((c * 16.0).round() - c * 16.0).abs() < 1e-4));
}

/// Fett: eigener Schnitt, breiter (beobachtet 111 statt 95 bei `HHxgp|ÄW`).
#[test]
fn bold_is_wider() {
    if !fonts_present(&[TAHOMA, TAHOMA_BOLD]) {
        return;
    }
    let width = |style: &str| {
        let doc = form_doc(vec![control(
            "TextDisplay",
            "T",
            (0, 0, 400, 40),
            vec![
                prop("Template", "HHxgp|ÄW"),
                font(
                    "Font",
                    &[("Name", "Tahoma"), ("Height", "-20"), ("Style", style)],
                    vec![],
                ),
            ],
        )]);
        let s = skin(doc, vec![], vec![]);
        let (f, _) = load(&s, (400, 40));
        let (_, t) = f.text_layout(node(&f, "T")).unwrap();
        assert!(t.font_origin.ends_with(if style.is_empty() {
            "tahoma.ttf"
        } else {
            "tahomabd.ttf"
        }));
        t.ink().unwrap().w
    };
    let (n, b) = (width(""), width("fsBold"));
    assert!((n - 95).abs() <= 4, "normal {n}");
    assert!((b - 111).abs() <= 4, "fett {b}");
}

/// Nicht verfügbarer Knopf: Schrift `Disabled`, fehlt sie, `Normal`.
#[test]
fn disabled_button_font() {
    let fonts = |with_disabled: bool| {
        let mut states = vec![font(
            "Normal",
            &[("Name", "Foo"), ("Height", "-20"), ("Color", "-1")],
            vec![],
        )];
        if with_disabled {
            states.push(font(
                "Disabled",
                &[("Name", "Foo"), ("Height", "-10"), ("Color", "-8355712")],
                vec![],
            ));
        }
        nested("Fonts", states)
    };
    let mk = |with_disabled: bool| {
        let mut bind = Element::new("property").attr("name", "Bindings");
        bind.children = vec![Element::new("link")
            .attr("Source", "acPlayerRadioCapture")
            .attr("SourcePin", "Action")
            .attr("TargetPin", "Action")];
        let doc = form_doc(vec![control(
            "Button",
            "B",
            (0, 0, 100, 40),
            vec![prop("Caption", "H"), fonts(with_disabled), bind],
        )]);
        let s = skin(doc, vec![], vec![font_resource("foo.ttf", "Foo")]);
        let (f, _) = load(&s, (100, 40));
        let b = node(&f, "B");
        assert!(!f.nodes()[b].available);
        f.text_font_of(b)
    };
    assert_eq!(mk(true).height, Some(-10));
    assert_eq!(mk(false).height, Some(-20));
}

/// Zwei Einzelbilder 1×1 nebeneinander (BGRA).
fn two_frames(name: &str, c0: [u8; 4], c1: [u8; 4]) -> Resource {
    let data: Vec<u8> = [c0, c1].concat();
    let img = SkinImage {
        source: ImageFormat::Aclimg32,
        version: 1,
        pixels: Some(Pixels {
            format: Pixels::detect_format(&data),
            width: 2,
            height: 1,
            data,
            compressed: true,
        }),
        layout: Some(Layout {
            orientation: Orientation::Horizontal,
            frame_count: 2,
            ..Layout::default()
        }),
        draw: Some(Draw {
            flags: DrawFlags(1),
            stretch: StretchMode::Stretch,
        }),
        fram: None,
        ifam: None,
        xdpi: Some(96),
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

/// TextDisplay mit 2 Einzelbildern: Bild 1 ist der Hintergrund. Die Abdeckung mit Bild 2 (§6,
/// laut Hilfe) widerspricht der Beobachtung in `skin-data-providers.md` §10 v0.11 (AIMP zeigt
/// Bild 0, das weiße Bild 1 nicht) und entfällt (Rückfrage 71).
#[test]
fn text_display_glass_frame() {
    let glass = |c1: [u8; 4]| {
        let doc = form_doc(vec![control(
            "TextDisplay",
            "T",
            (0, 0, 100, 40),
            vec![
                prop("Skin", "Glass"),
                prop("Template", "HH"),
                font(
                    "Font",
                    &[("Name", "Foo"), ("Height", "-20"), ("Color", "-1")],
                    vec![],
                ),
            ],
        )]);
        let s = skin(
            doc,
            vec![],
            vec![
                font_resource("foo.ttf", "Foo"),
                two_frames("Glass", [255, 0, 0, 255], c1),
            ],
        );
        load(&s, (100, 40)).1
    };
    // durchsichtige Abdeckung: Hintergrund blau, Text weiß
    let sf = glass([0, 0, 0, 0]);
    assert_eq!(pixel(&sf, 50, 2), [255, 0, 0, 255]);
    assert_eq!(pixel(&sf, 5, 20), [255, 255, 255, 255]);
    // deckendes Bild 2 (grün) wird nicht gezeichnet: Text und Hintergrund bleiben
    let sf = glass([0, 255, 0, 255]);
    assert_eq!(pixel(&sf, 5, 20), [255, 255, 255, 255]);
    assert_eq!(pixel(&sf, 50, 2), [255, 0, 0, 255]);
}

/// Alle Pixel gleich?
fn uniform(s: &Surface) -> bool {
    s.data()
        .as_chunks::<4>()
        .0
        .iter()
        .all(|p| p == &s.data()[0..4])
}

/// Formular wie `form_doc`, Wurzel-Container mit Farbe (deckend blau).
fn colored_doc(controls: Vec<Element>) -> Element {
    let mut items = Element::new("items");
    items.children = vec![Element::new("item")
        .attr("class", "LayoutContainer")
        .attr("name", "Root")
        .child(
            Element::new("properties")
                .child(prop("Alignment", "laClient"))
                .child(prop("Color", "-16776961")),
        )];
    let mut c = Element::new("controls");
    c.children = controls;
    Element::new("layout").child(items).child(c)
}

fn render_with(s: &Skin, size: (u32, u32), text: bool) -> (Form, Surface) {
    let mut f = Form::load(s, "Main").unwrap();
    f.layout(size);
    f.set_text_enabled(text);
    let mut sf = Surface::new(size.0, size.1).unwrap();
    f.render(&mut sf);
    (f, sf)
}

/// Testfall 8: `--no-text` – Testfall 2 ohne Text ist ein einfarbiges Feld; ein Button mit
/// Textur zeigt nur die Textur; Textschatten fehlt ebenso; `--dump-rects` bleibt.
#[test]
fn case8_no_text() {
    // mit synthetischer Schrift (immer vorhanden), mit Schatten
    let shadow = font(
        "Shadow",
        &[
            ("Color", "4294901760"),
            ("Direction", "mzBottom"),
            ("Size", "3"),
        ],
        vec![],
    );
    let doc = colored_doc(vec![control(
        "TextDisplay",
        "T",
        (0, 0, 100, 40),
        vec![
            prop("Template", "HH"),
            font(
                "Font",
                &[("Name", "Foo"), ("Height", "-20"), ("Color", "-1")],
                vec![shadow],
            ),
        ],
    )]);
    let s = skin(doc, vec![], vec![font_resource("foo.ttf", "Foo")]);
    let (f, with) = render_with(&s, (100, 40), true);
    assert!(!uniform(&with));
    let (f2, without) = render_with(&s, (100, 40), false);
    assert!(!f2.text_enabled());
    assert!(uniform(&without));
    assert_eq!(pixel(&without, 5, 20), [255, 0, 0, 255]);
    // Rechteckliste unverändert, auch die Textzeilen
    assert_eq!(f.dump_rects(), f2.dump_rects());
    assert!(f2.dump_rects().contains("text „HH“ ("));

    // Testfall 2 (Tahoma −20) ohne Text
    if fonts_present(&[TAHOMA]) {
        let doc = colored_doc(vec![control(
            "TextDisplay",
            "T",
            (0, 0, 400, 40),
            vec![
                prop("Template", "H"),
                font(
                    "Font",
                    &[("Name", "Tahoma"), ("Height", "-20"), ("Color", "-1")],
                    vec![],
                ),
            ],
        )]);
        let s = skin(doc, vec![], vec![]);
        assert!(!uniform(&render_with(&s, (400, 40), true).1));
        assert!(uniform(&render_with(&s, (400, 40), false).1));
    }

    // Button mit Textur: nur die Textur
    let doc = form_doc(vec![control(
        "Button",
        "B",
        (0, 0, 78, 26),
        vec![
            prop("Skin", "BtnImg"),
            prop("Caption", "HH"),
            nested(
                "Fonts",
                vec![font(
                    "Normal",
                    &[("Name", "Foo"), ("Height", "-20"), ("Color", "-1")],
                    vec![],
                )],
            ),
        ],
    )]);
    let s = skin(
        doc,
        vec![],
        vec![
            image("BtnImg", 78, 26, ContentOffsets::default()),
            font_resource("foo.ttf", "Foo"),
        ],
    );
    assert!(!uniform(&render_with(&s, (78, 26), true).1));
    let sf = render_with(&s, (78, 26), false).1;
    assert!(uniform(&sf));
    assert_eq!(pixel(&sf, 39, 13), [40, 40, 40, 255]);
}

/// `--no-text` gilt auch für eingebettete Formulare (§7.12).
#[test]
fn no_text_in_docked_forms() {
    let mut main_items = Element::new("items");
    main_items.children = vec![Element::new("item")
        .attr("class", "LayoutDockSite")
        .attr("name", "Dock")
        .child(
            Element::new("properties")
                .child(prop("Alignment", "laClient"))
                .child(
                    Element::new("property")
                        .attr("name", "AllowedForms")
                        .attr("value", "Inner")
                        .attr("default", "Inner")
                        .child(Element::new("form").attr("name", "Inner")),
                ),
        )];
    let main = Element::new("layout").child(main_items);
    let inner = colored_doc(vec![control(
        "TextDisplay",
        "T",
        (0, 0, 100, 40),
        vec![
            prop("Template", "HH"),
            font(
                "Font",
                &[("Name", "Foo"), ("Height", "-20"), ("Color", "-1")],
                vec![],
            ),
        ],
    )]);
    let mut s = skin(main, vec![], vec![font_resource("foo.ttf", "Foo")]);
    s.resources.push(Resource {
        kind: ResourceKind::Layout,
        name: "Inner".into(),
        data: write_sxml(&inner).unwrap(),
    });
    let (_, with) = render_with(&s, (100, 40), true);
    assert!(!uniform(&with));
    let (f, without) = render_with(&s, (100, 40), false);
    assert!(uniform(&without));
    assert_eq!(pixel(&without, 5, 20), [255, 0, 0, 255]);
    let dock = f
        .nodes()
        .iter()
        .position(|n| n.class == "LayoutDockSite")
        .unwrap();
    assert!(!f.docked_form(dock).unwrap().text_enabled());
}

/// ACLIMG32 0×0 mit `n` Einzelbildern und `fram` (leer, transparent).
fn empty_image(name: &str, n: u32) -> Resource {
    let img = SkinImage {
        source: ImageFormat::Aclimg32,
        version: 1,
        pixels: Some(Pixels {
            format: 3,
            width: 0,
            height: 0,
            data: Vec::new(),
            compressed: false,
        }),
        layout: Some(Layout {
            orientation: Orientation::Horizontal,
            frame_count: n,
            ..Layout::default()
        }),
        draw: Some(Draw {
            flags: DrawFlags(1),
            stretch: StretchMode::Stretch,
        }),
        fram: Some(jam_skin_format::image::FrameValues {
            a: 0,
            b: 0,
            values: vec![0; n as usize],
        }),
        ifam: None,
        xdpi: Some(96),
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

/// Knopfbild 4 Einzelbilder zu 20×20 mit einem Symbol (weißes Quadrat 6…13) auf Grau.
fn symbol_image(name: &str) -> Resource {
    let (fw, fh, n) = (20u32, 20u32, 4u32);
    let mut data = Vec::new();
    for y in 0..fh {
        for x in 0..fw * n {
            let lx = x % fw;
            let on = (6..14).contains(&lx) && (6..14).contains(&y);
            data.extend_from_slice(if on {
                &[255, 255, 255, 255]
            } else {
                &[90, 90, 90, 255]
            });
        }
    }
    let img = SkinImage {
        source: ImageFormat::Aclimg32,
        version: 1,
        pixels: Some(Pixels {
            format: Pixels::detect_format(&data),
            width: fw * n,
            height: fh,
            data,
            compressed: true,
        }),
        layout: Some(Layout {
            orientation: Orientation::Horizontal,
            frame_count: n,
            ..Layout::default()
        }),
        draw: Some(Draw {
            flags: DrawFlags(1),
            stretch: StretchMode::Stretch,
        }),
        fram: None,
        ifam: None,
        xdpi: Some(96),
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

/// BUG-004: Eine leere Textur (0×0, 2 Einzelbilder, `fram`) an einer TextDisplay zeichnet
/// nichts; links daneben ein Knopf mit Symbol (Lage wie in der Meldung).
#[test]
fn bug004_empty_two_frame_texture_draws_nothing() {
    let make = |with_skin: bool| {
        let mut td = vec![prop("Template", "")];
        if with_skin {
            td.push(prop("Skin", "Empty"));
        }
        let doc = colored_doc(vec![
            control(
                "Button",
                "MenuBtn",
                (100, 15, 20, 20),
                vec![prop("Skin", "Menu")],
            ),
            control("TextDisplay", "TextDisplay27", (120, 15, 120, 20), td),
        ]);
        let s = skin(
            doc,
            vec![],
            vec![symbol_image("Menu"), empty_image("Empty", 2)],
        );
        let (f, sf) = render_with(&s, (260, 50), false);
        assert!(
            f.warnings().iter().all(|w| !w.contains("Empty")),
            "{:?}",
            f.warnings()
        );
        sf
    };
    let with = make(true);
    let without = make(false);
    for y in 0..50 {
        for x in 0..260 {
            assert_eq!(pixel(&with, x, y), pixel(&without, x, y), "({x},{y})");
        }
    }
    // Hintergrund im Rechteck der TextDisplay
    assert_eq!(pixel(&with, 121, 20), [255, 0, 0, 255]);
}

// ---------------------------------------------------------------------------------------
// skin-text.md v0.4 §2.1: Kurzform `Font="Name,Farbe,Höhe,Stil"`

/// Formular mit Hintergrundfarbe `color` (ARGB als Dezimalwert) und einer TextDisplay.
fn short_form_skin(
    font_el: Element,
    text: &str,
    root_color: &str,
    place: (i32, i32, i32, i32),
) -> Skin {
    let mut items = Element::new("items");
    items.children = vec![Element::new("item")
        .attr("class", "LayoutContainer")
        .attr("name", "Root")
        .child(
            Element::new("properties")
                .child(prop("Alignment", "laClient"))
                .child(prop("Color", root_color)),
        )];
    let mut c = Element::new("controls");
    c.children = vec![control(
        "TextDisplay",
        "T",
        place,
        vec![
            prop("Template", text),
            font_el,
            prop("Alignment", "taLeftJustify"),
        ],
    )];
    skin(Element::new("layout").child(items).child(c), vec![], vec![])
}

const BLACK: &str = "-16777216";
const GREY: &str = "-8355712";

fn layout_of(s: &Skin, size: (u32, u32)) -> (Form, Surface, TextLayout) {
    let (f, sf) = load(s, size);
    let (_, t) = f.text_layout(node(&f, "T")).unwrap();
    (f, sf, t)
}

#[test]
fn short_form_parsing() {
    let f = FontSpec::parse_short("Tahoma,5855577,13,2", None);
    assert_eq!(f.name.as_deref(), Some("Tahoma"));
    // 5855577 = 0x595959 → (89,89,89)
    assert_eq!(f.color, Some(0xFF59_5959));
    assert_eq!(f.height, Some(13));
    assert!(f.style.unwrap().bold && !f.style.unwrap().italic);
    assert_eq!(f.shadow, ShadowSpec::default());
    // Windows-Format 0x00BBGGRR
    assert_eq!(
        FontSpec::parse_short("A,255,1,0", None).color,
        Some(0xFFFF_0000)
    );
    assert_eq!(
        FontSpec::parse_short("A,65280,1,0", None).color,
        Some(0xFF00_FF00)
    );
    assert_eq!(
        FontSpec::parse_short("A,16711680,1,0", None).color,
        Some(0xFF00_00FF)
    );
    // Systemfarben → Schwarz
    assert_eq!(
        FontSpec::parse_short("A,-16777208,1,0", None).color,
        Some(0xFF00_0000)
    );
    assert_eq!(
        FontSpec::parse_short("A,-16777201,1,0", None).color,
        Some(0xFF00_0000)
    );
    // Stil-Bits
    let st = FontSpec::parse_short("A,0,1,15", None).style.unwrap();
    assert!(st.italic && st.bold && st.underline && st.strikeout);
    // weniger Felder: fehlend; weitere Felder ignoriert
    let f = FontSpec::parse_short("Arial,,", None);
    assert_eq!(
        (f.name.as_deref(), f.color, f.height, f.style),
        (Some("Arial"), None, None, None)
    );
    assert_eq!(
        FontSpec::parse_short("A,0,-20,0,99,x", None).height,
        Some(-20)
    );
    // Schatten aus `ShadowColor`
    let f = FontSpec::parse_short("A,0,1,0", Some("0"));
    assert_eq!(f.shadow.color, Some(0xFF00_0000));
    assert_eq!(
        (f.shadow.size, f.shadow.blur, f.shadow.offset),
        (Some(1), Some(0), Some((1, 1)))
    );
}

/// Wert ohne Komma (z. B. `Font.Main`) ist keine Kurzform (Rückfrage 62a).
#[test]
fn simple_value_without_comma_is_default_font() {
    let s = short_form_skin(prop("Font", "Font.Main"), "H", BLACK, (0, 0, 100, 40));
    let f = Form::load(&s, "Main").unwrap();
    let spec = f.font_of(node(&f, "T"), "Font").unwrap();
    assert_eq!(spec.name, None);
}

/// Testfall 9: `Tahoma,255,-20,0` auf Schwarz: roter Text, Tinte wie Testfall 2.
#[test]
fn case9_short_form_red() {
    if !fonts_present(&[TAHOMA]) {
        return;
    }
    let s = short_form_skin(
        prop("Font", "Tahoma,255,-20,0"),
        "H",
        BLACK,
        (0, 0, 400, 40),
    );
    let (_, sf, t) = layout_of(&s, (400, 40));
    assert!(t.font_origin.ends_with("tahoma.ttf"), "{}", t.font_origin);
    let (_, _, long) = layout_of(&case2_skin(), (400, 40));
    assert_eq!(t.mask, long.mask);
    let ink = t.ink().unwrap();
    let mut red = false;
    for y in ink.y..ink.bottom() {
        for x in ink.x..ink.right() {
            let p = pixel(&sf, x, y);
            red |= p == [0, 0, 255, 255];
            assert_eq!((p[0], p[1]), (0, 0), "nur Rot ({x},{y})");
        }
    }
    assert!(red);
}

/// Testfall 10: Stil 1, 2, 4, 8 wie `fsItalic`, `fsBold`, `fsUnderline`, `fsStrikeOut`.
#[test]
fn case10_short_form_styles() {
    if !fonts_present(&[TAHOMA, TAHOMA_BOLD]) {
        return;
    }
    let text = "HHxgp|ÄW";
    let short = |bits: u32| {
        let s = short_form_skin(
            prop("Font", &format!("Tahoma,16777215,-20,{bits}")),
            text,
            BLACK,
            (0, 0, 400, 40),
        );
        layout_of(&s, (400, 40)).2
    };
    let long = |style: &str| {
        let s = short_form_skin(
            font(
                "Font",
                &[
                    ("Name", "Tahoma"),
                    ("Height", "-20"),
                    ("Color", "-1"),
                    ("Style", style),
                ],
                vec![],
            ),
            text,
            BLACK,
            (0, 0, 400, 40),
        );
        layout_of(&s, (400, 40)).2
    };
    let plain = short(0);
    assert_eq!(plain.mask, long("").mask);
    for (bits, style) in [
        (1, "fsItalic"),
        (2, "fsBold"),
        (4, "fsUnderline"),
        (8, "fsStrikeOut"),
    ] {
        let t = short(bits);
        assert_eq!(t.mask, long(style).mask, "{style}");
        assert_ne!(t.mask, plain.mask, "{style}");
    }
    let b = short(2);
    assert!(b.font_origin.ends_with("tahomabd.ttf"));
    assert!((b.ink().unwrap().w - 111).abs() <= 4, "{:?}", b.ink());
}

/// Testfall 11: `Tahoma,16777215,-20,0` mit `ShadowColor="255"` in 400×36: weiße Tinte
/// y 7…28 (1 Pixel höher als ohne Schatten), roter Schatten um (+1, +1) versetzt.
#[test]
fn case11_short_form_shadow() {
    if !fonts_present(&[TAHOMA]) {
        return;
    }
    let text = "HHxgp|ÄW";
    let mk = |shadow: bool| {
        let mut el = prop("Font", "Tahoma,16777215,-20,0");
        if shadow {
            el = el.attr("ShadowColor", "255");
        }
        let s = short_form_skin(el, text, BLACK, (0, 0, 400, 36));
        layout_of(&s, (400, 36))
    };
    let (_, _, plain) = mk(false);
    let (_, sf, t) = mk(true);
    let ink = t.mask.ink().unwrap();
    let ink0 = plain.mask.ink().unwrap();
    assert_eq!(ink.y, ink0.y - 1, "{ink:?} / {ink0:?}");
    assert_eq!(ink.x, ink0.x);
    assert!(
        (ink.y - 7).abs() <= 1 && (ink.bottom() - 1 - 28).abs() <= 1,
        "{ink:?}"
    );
    let (sm, sc) = t.shadow.as_ref().unwrap();
    assert_eq!(
        sm.ink().unwrap(),
        Rect::new(ink.x + 1, ink.y + 1, ink.w, ink.h)
    );
    assert_eq!(*sc, 0xFFFF_0000);
    // rote Pixel rechts unten neben der Tinte, nichts weiter außen
    let mut red_edge = false;
    for y in ink.y..=ink.bottom() {
        for x in ink.x..=ink.right() {
            let p = pixel(&sf, x, y);
            if x == ink.right() || y == ink.bottom() {
                red_edge |= p[2] > 0 && p[0] == 0 && p[1] == 0;
            }
        }
        assert_eq!(pixel(&sf, ink.right() + 1, y), [0, 0, 0, 255]);
    }
    assert!(red_edge);
}

/// Testfall 12: Systemfarbe −16777208 (Fenstertext) auf Grau: schwarzer Text.
#[test]
fn case12_short_form_system_color() {
    if !fonts_present(&[TAHOMA]) {
        return;
    }
    let s = short_form_skin(
        prop("Font", "Tahoma,-16777208,-20,0"),
        "H",
        GREY,
        (0, 0, 400, 40),
    );
    let (_, sf, t) = layout_of(&s, (400, 40));
    assert_eq!(t.color, 0xFF00_0000);
    let ink = t.ink().unwrap();
    let mut black = false;
    for y in ink.y..ink.bottom() {
        for x in ink.x..ink.right() {
            black |= pixel(&sf, x, y) == [0, 0, 0, 255];
        }
    }
    assert!(black);
    assert_eq!(pixel(&sf, 300, 20), [128, 128, 128, 255]);
}

/// Kurzform in den `Fonts`-Zuständen eines Knopfs (§2.1).
#[test]
fn short_form_in_button_fonts() {
    let doc = form_doc(vec![control(
        "Button",
        "B",
        (0, 0, 100, 40),
        vec![
            prop("Caption", "HH"),
            nested("Fonts", vec![prop("Normal", "Foo,255,-20,0")]),
        ],
    )]);
    let s = skin(doc, vec![], vec![font_resource("foo.ttf", "Foo")]);
    let (f, _) = load(&s, (100, 40));
    let (_, t) = f.text_layout(node(&f, "B")).unwrap();
    assert_eq!(t.font_origin, "foo.ttf");
    assert_eq!(t.color, 0xFFFF_0000);
    assert_eq!(t.mask.ink().unwrap().h, 14);
}

// ---------------------------------------------------------------------------------------
// skin-text.md v0.5 §6: eingebettete Bitmaps (EBLC/EBDT)

/// Bitmuster des `H` im Strike ppem 11 (6×8, bearingX 1, bearingY 8, Vorschub 8); bewusst
/// unsymmetrisch, damit Spiegelungen auffallen.
const H11: [&str; 8] = [
    "110001", "110001", "110001", "111111", "110001", "110001", "110001", "110011",
];
/// Strike ppem 9 (5×6, bearingX 0, bearingY 6, Vorschub 6), über Indexformat 2/Bildformat 5.
const H9: [&str; 6] = ["10001", "10001", "11111", "10001", "10001", "10011"];

fn pack_bits(rows: &[&str]) -> Vec<u8> {
    let bits: Vec<bool> = rows
        .iter()
        .flat_map(|r| r.bytes().map(|b| b == b'1'))
        .collect();
    bits.chunks(8)
        .map(|c| {
            c.iter()
                .enumerate()
                .fold(0u8, |a, (i, &b)| a | (u8::from(b) << (7 - i)))
        })
        .collect()
}

/// EBLC/EBDT mit zwei Strikes für Glyph 1 (`A`, `H`): ppem 11 (Index 1, Bild 2, kleine
/// Metriken) und ppem 9 (Index 2, Bild 5, große Metriken in EBLC).
fn bitmap_tables() -> Vec<(&'static [u8; 4], Vec<u8>)> {
    let mut ebdt = Vec::new();
    be16(&mut ebdt, 2);
    be16(&mut ebdt, 0);
    let off11 = ebdt.len() as u32;
    ebdt.extend_from_slice(&[8, 6, 1, 8, 8]);
    ebdt.extend_from_slice(&pack_bits(&H11));
    let len11 = ebdt.len() as u32 - off11;
    let off9 = ebdt.len() as u32;
    let img9 = pack_bits(&H9);
    ebdt.extend_from_slice(&img9);

    let mut eblc = Vec::new();
    be16(&mut eblc, 2);
    be16(&mut eblc, 0);
    be32(&mut eblc, 2);
    let size = |eblc: &mut Vec<u8>, array: u32, ppem: u8| {
        be32(eblc, array);
        be32(eblc, 24);
        be32(eblc, 1);
        be32(eblc, 0);
        eblc.extend_from_slice(&[0; 24]);
        be16(eblc, 1);
        be16(eblc, 1);
        eblc.extend_from_slice(&[ppem, ppem, 1, 1]);
    };
    size(&mut eblc, 104, 11);
    size(&mut eblc, 128, 9);
    // ppem 11: Feld bei 104, Untertabelle bei 112
    for v in [1u16, 1] {
        be16(&mut eblc, v);
    }
    be32(&mut eblc, 8);
    be16(&mut eblc, 1);
    be16(&mut eblc, 2);
    be32(&mut eblc, off11);
    be32(&mut eblc, 0);
    be32(&mut eblc, len11);
    // ppem 9: Feld bei 128, Untertabelle bei 136
    assert_eq!(eblc.len(), 128);
    for v in [1u16, 1] {
        be16(&mut eblc, v);
    }
    be32(&mut eblc, 8);
    be16(&mut eblc, 2);
    be16(&mut eblc, 5);
    be32(&mut eblc, off9);
    be32(&mut eblc, img9.len() as u32);
    eblc.extend_from_slice(&[6, 5, 0, 6, 6, 0, 0, 0]);
    vec![(b"EBDT", ebdt), (b"EBLC", eblc)]
}

/// Schrift mit Bitmaps; usWinAscent/Descent 900/221 (Höhe 13 → em 11,6).
fn bitmap_font(name: &str, family: &str) -> Resource {
    Resource {
        kind: ResourceKind::Font,
        name: name.into(),
        data: synthetic_ttf_ext(family, false, (900, 221), bitmap_tables(), &[RECT_H]),
    }
}

fn bitmap_skin(font_list: &[(&str, &str)], family: &str) -> Skin {
    let doc = form_doc(vec![control(
        "TextDisplay",
        "T",
        (0, 0, 100, 40),
        vec![
            prop("Template", "HH"),
            font("Font", font_list, vec![]),
            prop("Alignment", "taLeftJustify"),
        ],
    )]);
    skin(doc, vec![], vec![bitmap_font("bm.ttf", family)])
}

/// Prüft, dass die Maske genau das Bitmuster zweimal (Abstand `adv`) enthält.
fn assert_bitmap(t: &TextLayout, rows: &[&str], bx: i32, by: i32, adv: i32) {
    let m = &t.mask;
    for y in m.rect.y..m.rect.bottom() {
        for x in m.rect.x..m.rect.right() {
            let c = m.cov[((y - m.rect.y) * m.rect.w + (x - m.rect.x)) as usize];
            let ry = y - (t.baseline - by);
            let set = (0..2).any(|k| {
                let rx = x - (k * adv + bx);
                ry >= 0
                    && (ry as usize) < rows.len()
                    && rx >= 0
                    && (rx as usize) < rows[0].len()
                    && rows[ry as usize].as_bytes()[rx as usize] == b'1'
            });
            assert_eq!(c, if set { 1.0 } else { 0.0 }, "({x},{y})");
        }
    }
}

/// Testfall 13: Strike ppem 11 bei −11 und bei 13 (em 11,6); −12 → Kontur, geglättet.
#[test]
fn case13_embedded_bitmaps() {
    let run = |height: &str| {
        let s = bitmap_skin(&[("Name", "Bm"), ("Height", height), ("Color", "-1")], "Bm");
        let (f, sf) = load(&s, (100, 40));
        let (_, t) = f.text_layout(node(&f, "T")).unwrap();
        (f, sf, t)
    };
    let (f, sf, t) = run("-11");
    assert_eq!(t.font_origin, "bm.ttf");
    assert!(t.bitmap);
    assert_bitmap(&t, &H11, 1, 8, 8);
    assert_eq!(pixel(&sf, 1, t.baseline - 8), [255, 255, 255, 255]);
    assert_eq!(pixel(&sf, 3, t.baseline - 8), [0, 0, 0, 0]);
    let dump = f.dump_rects();
    assert!(
        dump.contains("text „HH“ (") && dump.contains(") bitmap\n"),
        "{dump}"
    );

    // positive Höhe: ppem nach §4 v0.9 (Zelle/em = 13/11,6): Höhe 12 → ppem 11 (Strike),
    // Höhe 13 → ppem 12 (round(12 · 1,1207) = 13 ≤ 13), also kein Strike
    let (_, _, t12p) = run("12");
    assert!(t12p.bitmap);
    assert_bitmap(&t12p, &H11, 1, 8, 8);
    let (_, _, t13) = run("13");
    assert!((t13.em - 11.6).abs() < 0.01, "{}", t13.em);
    assert!(!t13.bitmap);

    let (f12, _, t12) = run("-12");
    assert!(!t12.bitmap);
    assert!(
        t12.mask.cov.iter().any(|&c| c > 0.0 && c < 1.0),
        "geglättet"
    );
    assert!(!f12.dump_rects().contains("bitmap"));

    // Indexformat 2 / Bildformat 5
    let (_, _, t9) = run("-9");
    assert!(t9.bitmap);
    assert_bitmap(&t9, &H9, 0, 6, 6);
}

/// Testfall 14: Schriftangabe ohne Name (§2.2) nutzt keine Bitmaps, auch wenn die
/// Vorgabeschrift (seit v0.16 `Liberation Sans`, hier eingebettet unter diesem Namen) einen
/// passenden Strike hat.
#[test]
fn case14_no_bitmaps_without_name() {
    let s = bitmap_skin(&[("Height", "-11"), ("Color", "-1")], "Liberation Sans");
    let (f, _) = load(&s, (100, 40));
    let (_, t) = f.text_layout(node(&f, "T")).unwrap();
    assert_eq!(t.font_origin, "bm.ttf");
    assert!(!t.bitmap);
    let s = bitmap_skin(
        &[
            ("Name", "Liberation Sans"),
            ("Height", "-11"),
            ("Color", "-1"),
        ],
        "Liberation Sans",
    );
    let (f, _) = load(&s, (100, 40));
    let (_, t) = f.text_layout(node(&f, "T")).unwrap();
    assert!(t.bitmap);
}

/// Wine-Tahoma (`fonts-wine`) hat Strikes für ppem 8–16 ohne 14: −11 und 20 (em 16,57 →
/// Strike 16) aus Bitmaps, −14 nicht.
#[test]
fn tahoma_strikes() {
    if !fonts_present(&[TAHOMA]) {
        return;
    }
    let run = |h: &str| {
        let doc = form_doc(vec![control(
            "TextDisplay",
            "T",
            (0, 0, 400, 40),
            vec![
                prop("Template", "HHxgp|ÄW"),
                font("Font", &[("Name", "Tahoma"), ("Height", h)], vec![]),
            ],
        )]);
        let (f, _) = load(&skin(doc, vec![], vec![]), (400, 40));
        f.text_layout(node(&f, "T")).unwrap().1
    };
    let t = run("-11");
    assert!(t.bitmap);
    assert!(t.mask.cov.iter().all(|&c| c == 0.0 || c == 1.0));
    assert!(run("20").bitmap);
    assert!(!run("-14").bitmap);
}

// ---------------------------------------------------------------------------------------
// skin-text.md v0.6 §6: Ausrichtung des Blocks aus Text und Schatten

fn shadow_el(direction: &str, size: &str) -> Element {
    font(
        "Shadow",
        &[
            ("Color", "4294901760"),
            ("Direction", direction),
            ("Size", size),
            ("Blur", "0"),
        ],
        vec![],
    )
}

/// Testfall 15: Tahoma −20, `H`, 400×40: Grundlinie 28 ohne Schatten, 26 mit `mzBottom` 3,
/// 28 mit `mzClient` 1, 29 mit `mzTop` 3.
#[test]
fn case15_alignment_with_shadow() {
    if !fonts_present(&[TAHOMA]) {
        return;
    }
    let baseline = |shadow: Option<(&str, &str)>| {
        let extra: Vec<Element> = shadow.map(|(d, n)| shadow_el(d, n)).into_iter().collect();
        let doc = form_doc(vec![control(
            "TextDisplay",
            "T",
            (0, 0, 400, 40),
            vec![
                prop("Template", "H"),
                font(
                    "Font",
                    &[("Name", "Tahoma"), ("Height", "-20"), ("Color", "-1")],
                    extra,
                ),
            ],
        )]);
        let (f, _) = load(&skin(doc, vec![], vec![]), (400, 40));
        let (_, t) = f.text_layout(node(&f, "T")).unwrap();
        (t.line_top, t.baseline)
    };
    assert_eq!(baseline(None), (8, 28));
    assert_eq!(baseline(Some(("mzBottom", "3"))), (6, 26));
    assert_eq!(baseline(Some(("mzClient", "1"))), (8, 28));
    assert_eq!(baseline(Some(("mzTop", "3"))), (9, 29));
}

/// Waagerecht (Rückfrage 65 b): mittig und rechtsbündig mit dem Block, linksbündig ohne
/// Wirkung. Synthetische Schrift: `HH` Vorschub 24, Tinte ab Stift + 2.
#[test]
fn horizontal_alignment_with_shadow() {
    let ink_x = |align: &str, shadow: Option<(&str, &str)>| {
        let extra: Vec<Element> = shadow.map(|(d, n)| shadow_el(d, n)).into_iter().collect();
        let doc = form_doc(vec![control(
            "TextDisplay",
            "T",
            (0, 0, 100, 40),
            vec![
                prop("Template", "HH"),
                font(
                    "Font",
                    &[("Name", "Foo"), ("Height", "-20"), ("Color", "-1")],
                    extra,
                ),
                prop("Alignment", align),
            ],
        )]);
        let s = skin(doc, vec![], vec![font_resource("foo.ttf", "Foo")]);
        let (f, _) = load(&s, (100, 40));
        let (_, t) = f.text_layout(node(&f, "T")).unwrap();
        t.mask.ink().unwrap().x
    };
    // Textmaß M = 24 + k (ppem 20 → 6) = 30 (§5.1 v0.8)
    // mittig: (100 − 30) / 2 = 35 → Tinte 37; Block 34 → 33 → Tinte 35
    assert_eq!(ink_x("taCenter", None), 37);
    assert_eq!(ink_x("taCenter", Some(("mzRight", "4"))), 35);
    assert_eq!(ink_x("taCenter", Some(("mzLeft", "4"))), 39);
    // rechtsbündig: 100 − 30 = 70 → Tinte 72; mit mzRight 4 → 66 → Tinte 68
    assert_eq!(ink_x("taRightJustify", None), 72);
    assert_eq!(ink_x("taRightJustify", Some(("mzRight", "4"))), 68);
    // linksbündig: unverändert
    assert_eq!(ink_x("taLeftJustify", Some(("mzLeft", "4"))), 2);
    assert_eq!(ink_x("taLeftJustify", Some(("mzClient", "2"))), 2);
}

// ---------------------------------------------------------------------------------------
// skin-text.md v0.7 §1.2: Ruhewerte gebundener Textanzeigen

fn display_binding(source: &str, pin: &str) -> Element {
    let mut b = Element::new("property").attr("name", "Bindings");
    b.children = vec![Element::new("link")
        .attr("Source", source)
        .attr("SourcePin", pin)
        .attr("TargetPin", "DisplayValue")];
    b
}

/// Text einer TextDisplay mit optionaler Bindung und Vorlage im Ruhezustand.
fn rest_text(binding: Option<(&str, &str)>, template: Option<&str>) -> (Option<String>, String) {
    let mut props = Vec::new();
    if let Some(t) = template {
        props.push(prop("Template", t));
    }
    if let Some((s, p)) = binding {
        props.push(display_binding(s, p));
    }
    let doc = form_doc(vec![control("TextDisplay", "T", (0, 0, 200, 20), props)]);
    let (f, _) = load(&skin(doc, vec![], vec![]), (200, 20));
    (f.text_of(node(&f, "T")), f.dump_rects())
}

/// Testfall 16 (v0.7).
#[test]
fn case16_bound_text_displays_at_rest() {
    // Dateiinfo ohne Datei: leer, auch der wörtliche Text der Vorlage entfällt
    let (t, dump) = rest_text(Some(("prvPlayingFileInfo", "FileInfo")), Some("T=[%T]"));
    assert_eq!(t, None);
    assert!(!dump.contains("text „"), "{dump}");
    assert_eq!(
        rest_text(Some(("prvQFI", "FileInfo")), Some("v=[%v]")).0,
        None
    );
    assert_eq!(rest_text(Some(("prvQFI", "FileName")), None).0, None);
    // Zeiten
    let pos = Some(("prvPlayerState", "TrackPosition"));
    assert_eq!(rest_text(pos, None).0.as_deref(), Some("00:00:00"));
    assert_eq!(
        rest_text(pos, Some("%time(HMS;:;Z)")).0.as_deref(),
        Some("0:00")
    );
    assert_eq!(
        rest_text(pos, Some("<%time(HMS;:;Z)>")).0.as_deref(),
        Some("<0:00>")
    );
    assert_eq!(
        rest_text(pos, Some("pv=[%v]")).0.as_deref(),
        Some("pv=[00:00:00]")
    );
    for pin in ["TrackDuration", "TrackPositionRemaining"] {
        assert_eq!(
            rest_text(Some(("prvPlayerState", pin)), None).0.as_deref(),
            Some("00:00:00")
        );
    }
    // Texte
    assert_eq!(
        rest_text(Some(("prvEqualizer", "Preset")), None)
            .0
            .as_deref(),
        Some("User defined preset")
    );
    assert_eq!(
        rest_text(Some(("prvPlaylistManager", "ActivePlaylistName")), None)
            .0
            .as_deref(),
        Some("Default")
    );
    for (s, p) in [
        ("prvSleepTime", "Time"),
        ("prvMusicLibraryManager", "BackgroundTask"),
        ("prvScheduler", "DisplayValue"),
        ("prvUnknown", "Whatever"),
    ] {
        assert_eq!(rest_text(Some((s, p)), None).0, None, "{s}.{p}");
    }
    // Playlist
    assert_eq!(
        rest_text(Some(("Playlist", "Count")), None).0.as_deref(),
        Some("0")
    );
    assert_eq!(
        rest_text(Some(("Playlist", "Duration")), None).0.as_deref(),
        Some("00:00:00:00")
    );
    assert_eq!(
        rest_text(Some(("Playlist", "Size")), None).0.as_deref(),
        Some("0 B")
    );
    // ohne Bindung: Vorlage mit Makro leer, ohne Makro wörtlich
    let (t, dump) = rest_text(None, Some("X=[%T]"));
    assert_eq!(t, None);
    assert!(!dump.contains("text „"), "{dump}");
    assert_eq!(rest_text(None, Some("Kbps")).0.as_deref(), Some("Kbps"));
}

/// Mit Tahoma: die gebundene Zeit erscheint als Text in `--dump-rects`.
#[test]
fn bound_time_is_drawn() {
    if !fonts_present(&[TAHOMA]) {
        return;
    }
    let (_, dump) = rest_text(
        Some(("prvPlayerState", "TrackPosition")),
        Some("%time(HMS;:;Z)"),
    );
    assert!(dump.contains("text „0:00“ ("), "{dump}");
}

// ---------------------------------------------------------------------------------------
// skin-text.md v0.8 §5.1: Textmaß M und Beschnitt

/// Satz einer Tahoma-Zeile in einer TextDisplay w×30.
fn tahoma_line(height: &str, text: &str, bold: bool, align: &str, w: i32) -> TextLayout {
    let mut fl = vec![("Name", "Tahoma"), ("Height", height), ("Color", "-1")];
    if bold {
        fl.push(("Style", "fsBold"));
    }
    let doc = form_doc(vec![control(
        "TextDisplay",
        "T",
        (0, 0, w, 30),
        vec![
            prop("Template", text),
            font("Font", &fl, vec![]),
            prop("Alignment", align),
        ],
    )]);
    let (f, _) = load(&skin(doc, vec![], vec![]), (w as u32, 30));
    f.text_layout(node(&f, "T")).unwrap().1
}

/// Testfall 17 (v0.8).
#[test]
fn case17_text_measure_and_clipping() {
    if !fonts_present(&[TAHOMA, TAHOMA_BOLD]) {
        return;
    }
    // ppem 12 normal, rechtsbündig in 200: M = 8·3 + 3 = 27, Stift 173, Bitmaps (Vorschub 2)
    let t = tahoma_line("-12", "iiiiiiii", false, "taRightJustify", 200);
    assert!(t.bitmap);
    assert_eq!((t.measure, t.pen), (27, 173));
    let ink = t.ink().unwrap();
    assert!(ink.x >= 173 && ink.right() <= 173 + 16, "{ink:?}");
    // fett, Höhe 12: M = 45, nur die Spalten 0…44 sichtbar. em 9,94 → ppem 10 (gerundet,
    // Antwort 70 a): gehintet 6·6 + 2·3 = 42, k = 3; Strike 9 (abgerundet, §6)
    let t = tahoma_line("12", "00:00:00", true, "taLeftJustify", 200);
    assert!(t.bitmap);
    assert_eq!((t.measure, t.pen), (45, 0));
    assert_eq!(t.ink().unwrap().right(), 45);
    // mittig in 120: Stift = floor((120 − M) / 2)
    let t = tahoma_line("12", "00:00:00", true, "taCenter", 120);
    assert_eq!(t.pen, (120 - 45) / 2);
    assert!(t.ink().unwrap().right() <= t.pen + 45);
}

/// Zuschlag k: normal floor((ppem − 1)/3), fett floor((ppem + 1)/3), unabhängig vom Text.
#[test]
fn measure_surcharge_k() {
    if !fonts_present(&[TAHOMA, TAHOMA_BOLD]) {
        return;
    }
    for (ppem, kn, kb) in [(8, 2, 3), (11, 3, 4), (13, 4, 4), (16, 5, 5)] {
        let h = format!("-{ppem}");
        let one = tahoma_line(&h, "i", false, "taLeftJustify", 300);
        let two = tahoma_line(&h, "ii", false, "taLeftJustify", 300);
        // M(ii) − M(i) = ein Vorschub; M(i) − Vorschub = k
        let adv = two.measure - one.measure;
        assert_eq!(one.measure - adv, kn, "normal ppem {ppem}");
        let one = tahoma_line(&h, "i", true, "taLeftJustify", 300);
        let two = tahoma_line(&h, "ii", true, "taLeftJustify", 300);
        let adv = two.measure - one.measure;
        assert_eq!(one.measure - adv, kb, "fett ppem {ppem}");
    }
}

/// Testfall 18 (v0.8): gebundene Vorlage ohne Makro, `Playlist.ContentInfo`,
/// `prvSleepTime.Time` in ACS3.
#[test]
fn case18_rest_text_supplements() {
    let info = Some(("prvPlayingFileInfo", "FileInfo"));
    // Vorlage ohne Makro: angezeigt, obwohl die Quelle keinen Wert liefert
    let (t, dump) = rest_text(info, Some("Kein Titel"));
    assert_eq!(t.as_deref(), Some("Kein Titel"));
    assert!(dump.contains("text „Kein Titel“"), "{dump}");
    // mit Makro: kein Text
    assert_eq!(rest_text(info, Some("T=[%T]")).0, None);
    // Inhaltsangabe der Playlist
    assert_eq!(
        rest_text(Some(("Playlist", "ContentInfo")), None)
            .0
            .as_deref(),
        Some("0 / 00:00:00:00 / 0 B")
    );
    // v0.10: Zeitplaner-Zeit unabhängig vom Format 00:00:00, Einschlafzeit leer
    let shown = |source: &str, format: Option<ContainerFormat>| {
        let doc = form_doc(vec![control(
            "TextDisplay",
            "T",
            (0, 0, 200, 20),
            vec![display_binding(source, "Time")],
        )]);
        let mut s = skin(doc, vec![], vec![]);
        if let Some(fmt) = format {
            s.format = fmt;
        }
        let (f, _) = load(&s, (200, 20));
        f.text_of(node(&f, "T"))
    };
    for fmt in [
        None,
        Some(ContainerFormat::Acs3A),
        Some(ContainerFormat::Acs3B),
    ] {
        assert_eq!(shown("prvScheduler", fmt).as_deref(), Some("00:00:00"));
        assert_eq!(shown("prvSleepTime", fmt), None);
    }
}

/// BUG-005: Gilly (ACS3) bindet `prvSleepTime.Time`; die Umwandlung benennt die Quelle in
/// `prvScheduler` um (`skin-migration.md` §4.6), und `prvScheduler.Time` zeigt `00:00:00`
/// (`skin-text.md` §1.2 v0.10). Das Ursprungsformat wird weiter durchgereicht.
#[test]
fn bug005_sleep_time_after_migration() {
    let mk = || {
        let doc = form_doc(vec![control(
            "TextDisplay",
            "T",
            (0, 0, 200, 20),
            vec![display_binding("prvSleepTime", "Time")],
        )]);
        skin(doc, vec![], vec![])
    };
    let mut s = mk();
    s.format = ContainerFormat::Acs3B;
    s.compatibility_mode = Some(2);
    let m = migrate_skin(&s).unwrap().skin;
    assert_eq!(m.format, ContainerFormat::Acs5);
    assert_eq!(m.source_format, Some(ContainerFormat::Acs3B));
    let (f, _) = load(&m, (200, 20));
    assert_eq!(f.text_of(node(&f, "T")).as_deref(), Some("00:00:00"));
    // nativer ACS5-Skin: keine Umbenennung, `prvSleepTime.Time` bleibt leer
    let m = migrate_skin(&mk()).unwrap().skin;
    assert_eq!(m.source_format, None);
    let (f, _) = load(&m, (200, 20));
    assert_eq!(f.text_of(node(&f, "T")), None);
}

/// §4 v0.9: ppem bei positiver Höhe, Tabelle für Tahoma und Tahoma Bold (Height 9 … 20).
#[test]
fn ppem_for_positive_height_table() {
    if !fonts_present(&[TAHOMA, TAHOMA_BOLD]) {
        return;
    }
    let table = [
        (9, 7),
        (10, 8),
        (11, 9),
        (12, 10),
        (13, 11),
        (14, 12),
        (15, 12),
        (16, 13),
        (17, 14),
        (18, 15),
        (19, 16),
        (20, 16),
    ];
    for bold in [false, true] {
        let m = FontDb::default().find("Tahoma", bold, false).unwrap();
        let fm = text::metrics(&m).unwrap();
        for (h, p) in table {
            assert_eq!(fm.ppem_for_height(h), p, "Höhe {h}, fett {bold}");
        }
        assert_eq!(fm.ppem_for_height(-11), 11);
        assert_eq!(fm.ppem_for_height(0), 11);
    }
    // Strike-Wahl folgt ppem: Tahoma 20 → Strike 16, Tahoma 12 fett → Strike 10
    assert!(tahoma_line("20", "HH", false, "taLeftJustify", 200).bitmap);
    assert!(tahoma_line("12", "00", true, "taLeftJustify", 200).bitmap);
}

/// §5.1 v0.9 mit `ShadowColor` (Schatten +1, +1): Block der Breite M + 1 wird ausgerichtet
/// und beschnitten. Tahoma Bold Höhe 12 (ppem 10, M = 45) mittig in 62 bzw. 56: Stift 8 bzw.
/// 5, sichtbar 46 Spalten (Text und Schatten zusammen).
#[test]
fn measure_with_short_form_shadow() {
    if !fonts_present(&[TAHOMA_BOLD]) {
        return;
    }
    for (w, pen) in [(62, 8), (56, 5)] {
        let doc = form_doc(vec![control(
            "TextDisplay",
            "T",
            (0, 0, w, 30),
            vec![
                prop("Template", "00:00:00"),
                prop("Font", "Tahoma,16777215,12,2").attr("ShadowColor", "0"),
                prop("Alignment", "taCenter"),
            ],
        )]);
        let (f, _) = load(&skin(doc, vec![], vec![]), (w as u32, 30));
        let t = f.text_layout(node(&f, "T")).unwrap().1;
        assert_eq!((t.measure, t.pen), (45, pen), "Breite {w}");
        let text_ink = t.ink().unwrap();
        let shadow_ink = t.shadow.as_ref().unwrap().0.ink().unwrap();
        let lo = text_ink.x.min(shadow_ink.x);
        let hi = text_ink.right().max(shadow_ink.right());
        assert!(lo >= pen && hi <= pen + 46, "{text_ink:?} {shadow_ink:?}");
        assert_eq!(hi - pen, 46, "{text_ink:?} {shadow_ink:?}");
    }
}

// ------------------------------------------------------------- skin-text v0.13 §6 Konturen

fn plain_style(family: &str, height: i32, bold: bool) -> text::TextStyle {
    text::TextStyle {
        family: family.into(),
        height,
        color: 0xFFFF_FFFF,
        bold,
        italic: false,
        underline: false,
        strikeout: false,
        shadow: None,
        halign: text::HAlign::Left,
        valign: text::VAlign::Top,
        bitmaps: false,
        // glattes Hinting-Ziel wie bei allen Elementen außer Textanzeigen (§6 v0.17)
        mono_hinting: false,
        embedded_fonts: true,
        smooth: false,
    }
}

/// §6 v0.13: Liberation Sans, Height 13 (ppem 12, em ≈ 11,64): Konturen bei ppem, gehintete
/// Vorschübe; `Quick search` → Summe der Vorschübe 71, Tinte höchstens so breit.
#[test]
fn outlines_at_ppem_with_hinted_advances() {
    if !fonts_present(&[LIBERATION]) {
        return;
    }
    let db = FontDb::default();
    let st = plain_style("Liberation Sans", 13, false);
    let l = text::layout_text(
        &db,
        &st,
        "Quick search",
        Rect::new(0, 0, 200, 30),
        Rect::new(0, 0, 200, 30),
    )
    .unwrap();
    assert!(
        l.font_origin.contains("LiberationSans-Regular"),
        "{}",
        l.font_origin
    );
    // SearchEdit-Fall (WMP8): glattes Hinting-Ziel auch bei einfarbiger Kontur (§6 v0.17,
    // Antwort 113) → Vorschübe 71 wie in v0.13. Tinte wie in 3s 69…72 (ist 69: einfarbige
    // Kontur nach `gasp` bei ppem 12; AIMP 71, innerhalb der Toleranz von §7).
    assert_eq!(l.advance, 71);
    let ink = l.mask.ink().unwrap();
    assert!((69..=72).contains(&ink.w), "{ink:?}");
}

/// Künstlich fett (kein fetter Schnitt): weiter +1 je Zeichen gegenüber normal.
#[test]
fn synthetic_bold_adds_one_per_char() {
    let s = skin(
        form_doc(vec![]),
        vec![],
        vec![font_resource("foo.ttf", "Foo")],
    );
    let db = FontDb::from_skin(&s);
    assert!(db.find("Foo", true, false).unwrap().synthetic_bold);
    let lay = |bold: bool| {
        text::layout_text(
            &db,
            &plain_style("Foo", -20, bold),
            "HH",
            Rect::new(0, 0, 200, 40),
            Rect::new(0, 0, 200, 40),
        )
        .unwrap()
    };
    let (n, b) = (lay(false), lay(true));
    assert_eq!(b.advance, n.advance + 2);
    // Vorschub 600/1000 · 20 = 12 je Zeichen
    assert_eq!(n.advance, 24);
}

// ------------------------------------------------------ skin-text v0.14 §4 Zeilenmaße

/// §4 v0.14: Zeilenmaße bei ppem. Liberation Sans Height 13: ppem 12 → a = round(1854 · 12 /
/// 2048) = 11, d = round(434 · 12 / 2048) = 3, h = 14 (nach em 11,64 wären es 13).
#[test]
fn line_metrics_at_ppem() {
    if !fonts_present(&[LIBERATION]) {
        return;
    }
    let db = FontDb::default();
    let mut st = plain_style("Liberation Sans", 13, false);
    assert_eq!(text::line_height(&db, &st), Some(14));
    // senkrecht mittig in 31: Oberkante floor((31 − 14) / 2) = 8 (nach em: 9), Grundlinie 8 + 11
    st.valign = text::VAlign::Center;
    let l = text::layout_text(
        &db,
        &st,
        "Quick",
        Rect::new(0, 0, 100, 31),
        Rect::new(0, 0, 100, 31),
    )
    .unwrap();
    assert_eq!((l.line_top, l.baseline), (8, 19));
}

// ---------------------------------------------------- skin-text v0.15 §2.2 fett ohne Name

const LIBERATION_BOLD: &str = "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf";

/// TextDisplay „AIMP Player“ mit `Font`-Angaben `list`; Satz des Texts.
fn player_text(list: &[(&str, &str)]) -> TextLayout {
    let doc = form_doc(vec![control(
        "TextDisplay",
        "T",
        (0, 0, 200, 20),
        vec![
            prop("Template", "AIMP Player"),
            font("Font", list, vec![]),
            prop("Alignment", "taLeftJustify"),
        ],
    )]);
    let (f, _) = load(&skin(doc, vec![], vec![]), (200, 20));
    f.text_layout(node(&f, "T")).unwrap().1
}

/// Testfall 19 (v0.15/v0.16): `Font` nur mit `Style` = `fsBold` → Liberation Sans Bold ppem 11,
/// geglättet (nach `gasp`: Bold ab ppem 11), Summe der Vorschübe 62. Mit `Name` Tahoma: Tahoma
/// fett. Ohne Namen nicht fett: Liberation Sans Regular.
#[test]
fn case19_bold_without_name() {
    if !fonts_present(&[LIBERATION_BOLD, TAHOMA, TAHOMA_BOLD]) {
        return;
    }
    let l = player_text(&[("Style", "fsBold")]);
    assert!(
        l.font_origin.contains("LiberationSans-Bold"),
        "{}",
        l.font_origin
    );
    assert_eq!(l.advance, 62);
    assert!(!l.bitmap);
    // geglättet: Zwischenstufen in der Abdeckung
    assert!(l.mask.cov.iter().any(|&c| c > 0.0 && c < 1.0));
    let t = player_text(&[("Name", "Tahoma"), ("Style", "fsBold")]);
    assert!(t.font_origin.ends_with("tahomabd.ttf"), "{}", t.font_origin);
    // ohne Stil ebenfalls Liberation Sans (v0.16, ersetzt „Tahoma −11“ aus v0.15)
    let n = player_text(&[("Color", "-1")]);
    assert!(
        n.font_origin.contains("LiberationSans-Regular"),
        "{}",
        n.font_origin
    );
}

/// Kurzform ohne Name mit Stil-Bit 2 (fett) → ebenso Liberation Sans Bold.
#[test]
fn bold_without_name_short_form() {
    if !fonts_present(&[LIBERATION_BOLD]) {
        return;
    }
    let doc = form_doc(vec![control(
        "TextDisplay",
        "T",
        (0, 0, 200, 20),
        vec![
            prop("Template", "AIMP Player"),
            prop("Font", ",-1,0,2"),
            prop("Alignment", "taLeftJustify"),
        ],
    )]);
    let (f, _) = load(&skin(doc, vec![], vec![]), (200, 20));
    let l = f.text_layout(node(&f, "T")).unwrap().1;
    assert!(
        l.font_origin.contains("LiberationSans-Bold"),
        "{}",
        l.font_origin
    );
    assert_eq!(l.advance, 62);
}

// ------------------------------------------- skin-text v0.16 §2.2 Vorgabeschrift ohne Name

/// TextDisplay `HHxgp|ÄW` mit `Font`-Angaben `list` (ohne Name).
fn sample_text(list: &[(&str, &str)]) -> TextLayout {
    let doc = form_doc(vec![control(
        "TextDisplay",
        "T",
        (0, 0, 300, 40),
        vec![
            prop("Template", "HHxgp|ÄW"),
            font("Font", list, vec![]),
            prop("Alignment", "taLeftJustify"),
        ],
    )]);
    let (f, _) = load(&skin(doc, vec![], vec![]), (300, 40));
    f.text_layout(node(&f, "T")).unwrap().1
}

fn graded(l: &TextLayout) -> bool {
    l.mask.cov.iter().any(|&c| c > 0.0 && c < 1.0)
}

/// Testfall 20 (v0.16): nur `Height` 12 → Liberation Sans ppem 11, einfarbig (gasp),
/// Vorschübe 52; nur `Height` 20 → ppem 18, geglättet, 89; nur `Color` → ppem 11 einfarbig;
/// fett ohne Höhe → Liberation Sans Bold ppem 11, geglättet (gasp).
#[test]
fn case20_default_font_liberation() {
    if !fonts_present(&[LIBERATION, LIBERATION_BOLD]) {
        return;
    }
    let l = sample_text(&[("Height", "12")]);
    assert!(
        l.font_origin.contains("LiberationSans-Regular"),
        "{}",
        l.font_origin
    );
    assert_eq!((l.ppem, l.advance), (11, 52));
    assert!(!graded(&l) && !l.bitmap);
    let l = sample_text(&[("Height", "20")]);
    assert_eq!((l.ppem, l.advance), (18, 89));
    assert!(graded(&l));
    let l = sample_text(&[("Color", "-16777216")]);
    assert_eq!(l.ppem, 11);
    assert!(!graded(&l));
    let l = sample_text(&[("Style", "fsBold")]);
    assert!(
        l.font_origin.contains("LiberationSans-Bold"),
        "{}",
        l.font_origin
    );
    assert_eq!(l.ppem, 11);
    assert!(graded(&l));
}

/// §2.2 v0.16, Tabelle `JAMTEST-FC5`: ppem und Summe der gehinteten Vorschübe je Height;
/// Glättung nach `gasp` (Graustufen bei ppem 8 und ab 18). Die Tinte wird mit ±1 geprüft.
#[test]
fn default_font_height_table() {
    if !fonts_present(&[LIBERATION]) {
        return;
    }
    let rows: [(&str, i32, u32, i32); 17] = [
        ("9", 39, 8, 39),
        ("10", 46, 9, 47),
        ("11", 49, 10, 50),
        ("12", 51, 11, 52),
        ("13", 56, 12, 58),
        ("14", 56, 12, 58),
        ("15", 63, 13, 64),
        ("16", 64, 14, 65),
        ("18", 75, 16, 76),
        ("20", 88, 18, 89),
        ("24", 103, 21, 104),
        ("-9", 46, 9, 47),
        ("-11", 51, 11, 52),
        ("-12", 56, 12, 58),
        ("-14", 64, 14, 65),
        ("-16", 75, 16, 76),
        ("-20", 96, 20, 97),
    ];
    let mut off = Vec::new();
    for (h, ink, ppem, adv) in rows {
        let l = sample_text(&[("Height", h), ("Color", "-16777216")]);
        assert_eq!((l.ppem, l.advance), (ppem, adv), "Height {h}");
        assert_eq!(graded(&l), ppem <= 8 || ppem >= 18, "Height {h}");
        let w = l.mask.ink().unwrap().w;
        if (w - ink).abs() > 1 {
            off.push((h, w, ink));
        }
    }
    assert!(off.is_empty(), "Tinte (Height, ist, soll): {off:?}");
}

// ---------------------------------------------------- skin-text v0.17 §6 Hinting-Ziel je Element

/// §6 v0.17: einfarbiges Hinting-Ziel nur für Textanzeigen. Liberation Sans ppem 11 `Quick`:
/// glatt 29, einfarbig 27. Ein SearchEdit hintet glatt (Hinweistext), ein TextDisplay einfarbig.
#[test]
fn hinting_target_per_element() {
    if !fonts_present(&[LIBERATION]) {
        return;
    }
    let db = FontDb::default();
    let mut st = plain_style("Liberation Sans", -11, false);
    let adv = |st: &text::TextStyle, t: &str| {
        text::layout_text(
            &db,
            st,
            t,
            Rect::new(0, 0, 300, 30),
            Rect::new(0, 0, 300, 30),
        )
        .unwrap()
        .advance
    };
    assert_eq!(adv(&st, "Quick"), 29);
    st.mono_hinting = true;
    assert_eq!(adv(&st, "Quick"), 27);
    // im Formular: TextDisplay einfarbig, SearchEdit glatt
    let lib = [("Name", "Liberation Sans"), ("Height", "-11")];
    let doc = form_doc(vec![
        control(
            "TextDisplay",
            "T",
            (0, 0, 200, 20),
            vec![prop("Template", "Quick"), font("Font", &lib, vec![])],
        ),
        control(
            "SearchEdit",
            "S",
            (0, 20, 200, 20),
            vec![font("Font", &lib, vec![])],
        ),
    ]);
    let (f, _) = load(&skin(doc, vec![], vec![]), (200, 40));
    assert_eq!(f.text_layout(node(&f, "T")).unwrap().1.advance, 27);
    let (txt, s) = f.text_layout(node(&f, "S")).unwrap();
    assert_eq!(txt, "Quick search");
    st.mono_hinting = false;
    assert_eq!(s.advance, adv(&st, "Quick search"));
    st.mono_hinting = true;
    assert_ne!(s.advance, adv(&st, "Quick search"));
}

// skin-text.md v0.18: Ersatzglyphe (§3) und Kürzung von Button-Beschriftungen (§5)

/// Button w×26 ohne Skin (keine Content Offsets) mit Beschriftung `caption`; Schatten mit
/// `shadow` = (Size, Blur), `None` für die Size-Angabe lässt sie weg.
fn button_text(
    w: i32,
    caption: &str,
    list: &[(&str, &str)],
    shadow: Option<(Option<&str>, &str)>,
    extra: Vec<Resource>,
) -> (String, TextLayout) {
    let shadow = shadow
        .map(|(size, blur)| {
            let mut l = vec![("Color", "4294901760"), ("Blur", blur)];
            if let Some(s) = size {
                l.push(("Size", s));
            }
            vec![font("Shadow", &l, vec![])]
        })
        .unwrap_or_default();
    let doc = form_doc(vec![control(
        "Button",
        "B",
        (0, 0, w, 26),
        vec![
            prop("Caption", caption),
            nested("Fonts", vec![font("Normal", list, shadow)]),
        ],
    )]);
    let (f, _) = load(&skin(doc, vec![], extra), (w as u32, 26));
    let b = node(&f, "B");
    assert_eq!(f.text_rect(b), Rect::new(0, 0, w, 26));
    f.text_layout(b).unwrap()
}

const SYM: [(&str, &str); 3] = [("Name", "Sym"), ("Height", "-24"), ("Color", "-1")];

fn sym_res() -> Vec<Resource> {
    vec![font_resource("sym.ttf", "Sym")]
}

/// Testfall 21 (v0.18/v0.21), synthetische Symbolschrift `Sym` (hat `H`, nicht „…“): ppem 24,
/// Vorschub 600 · 24/1000 → 14, k = 7, M = 21. Mit Shadow Blur 8 (Size fehlt → 1) ist
/// Z = 6, P = 27 > 26. Nach v0.18 ergäbe das nur „…“ (Kästchen der Referenzumgebung); nach
/// v0.21 (R2b) wird ein einzelnes Zeichen nie gekürzt, sondern mittig gezeichnet und
/// beschnitten, mit Schatten. Zwei Zeichen werden weiter gekürzt.
#[test]
fn case21_button_single_char_symbol_font() {
    let (txt, t) = button_text(26, "H", &SYM, Some((None, "8")), sym_res());
    assert_eq!(txt, "H");
    assert_eq!(t.measure, 21);
    // ganzes `H` (17 hoch), mittig: Mitte der Tinte bei 13 ± 1, im Knopf
    let ink = t.mask.ink().unwrap();
    assert!(ink.h >= 16, "{ink:?}");
    let mid = ink.x * 2 + ink.w;
    assert!((24..=28).contains(&mid), "{ink:?}");
    assert!(ink.x >= 0 && ink.x + ink.w <= 26, "{ink:?}");
    // Schatten mitgezeichnet
    assert!(t.shadow.is_some());
    for w in [26, 30] {
        let (txt, t) = button_text(w, "H", &SYM, None, sym_res());
        assert_eq!(txt, "H", "Breite {w}");
        assert_eq!(t.measure, 21);
        assert!(t.ink().unwrap().h >= 16);
    }
    // auch in 12 und mit Leerraum nicht gekürzt
    assert_eq!(button_text(12, "H", &SYM, None, sym_res()).0, "H");
    assert_eq!(
        button_text(20, " H ", &SYM, Some((None, "8")), sym_res()).0,
        " H "
    );
    // zwei Zeichen: weiter mit „…“ gekürzt
    let (txt, _) = button_text(26, "HH", &SYM, Some((None, "8")), sym_res());
    assert!(txt.ends_with('\u{2026}') && txt != "HH", "{txt}");
    // `HH`: Vorschub 28, M = 35; mit Blur 8 reichen 41
    assert_ne!(button_text(34, "HH", &SYM, None, sym_res()).0, "HH");
    assert_eq!(button_text(35, "HH", &SYM, None, sym_res()).0, "HH");
    assert_eq!(
        button_text(41, "HH", &SYM, Some((None, "8")), sym_res()).0,
        "HH"
    );
}

/// Testfall 21 (v0.18), Tahoma −11 `Podcasts` (M 49): in 48 → `Podca…`, in 49 vollständig;
/// mit Shadow Blur 8 (Z 6) in 54 gekürzt, in 55 vollständig.
#[test]
fn case21_button_ellipsis_tahoma() {
    if !fonts_present(&[TAHOMA]) {
        return;
    }
    let tah = [("Name", "Tahoma"), ("Height", "-11"), ("Color", "-1")];
    let (txt, t) = button_text(49, "Podcasts", &tah, None, vec![]);
    assert_eq!((txt.as_str(), t.measure), ("Podcasts", 49));
    assert_eq!(
        button_text(48, "Podcasts", &tah, None, vec![]).0,
        "Podca\u{2026}"
    );
    let blur8 = Some((None, "8"));
    assert_eq!(
        button_text(55, "Podcasts", &tah, blur8, vec![]).0,
        "Podcasts"
    );
    let (txt, _) = button_text(54, "Podcasts", &tah, blur8, vec![]);
    assert!(
        txt.ends_with('\u{2026}') && txt.chars().count() < 8,
        "{txt}"
    );
}

/// Schattenzuschlag Z (§5 v0.18) an der Grenze ohne Kürzung (P = 35 + Z für `HH`): Size 1/2/3 bei
/// Blur 0 → 2/4/6, Blur 1 → 6, Blur 16/32 → 8/12, Blur 4 mit Size 2 → 10, Blur 8 mit Size 3
/// → 14.
#[test]
fn button_shadow_allowance_table() {
    for (size, blur, z) in [
        ("1", "0", 2),
        ("2", "0", 4),
        ("3", "0", 6),
        ("1", "1", 6),
        ("1", "16", 8),
        ("1", "32", 12),
        ("2", "4", 10),
        ("3", "8", 14),
    ] {
        // R2b (v0.21): zwei Zeichen, weil ein einzelnes nie gekürzt wird (`HH`: M = 35)
        let fit =
            |w: i32| button_text(w, "HH", &SYM, Some((Some(size), blur)), sym_res()).0 == "HH";
        assert!(fit(35 + z), "Size {size} Blur {blur}");
        assert!(!fit(35 + z - 1), "Size {size} Blur {blur}");
    }
}

/// Testfall 22 (v0.18, weiter gültig nach §3 v0.24): TextDisplay mit einer Symbolschrift
/// (`Icons`: nur Zeichen des privaten Bereichs U+E700/U+E701, keine Glyphen für `A`–`Z`).
/// Fehlende Zeichen zeichnen die Ersatzglyphe der Schrift (Vorschub 500 → 10 bei ppem 20;
/// Rechteck 50…450 × 0…300 → 8 × 6, auf der Grundlinie); Symbolschriften bekommen keine
/// Ersatzschrift, auch wenn eine installierte Schrift das Zeichen hat.
#[test]
fn case22_missing_char_draws_notdef() {
    let res = vec![Resource {
        kind: ResourceKind::Font,
        name: "icons.ttf".into(),
        data: synthetic_ttf_chars(
            "Icons",
            false,
            (800, 200),
            Vec::new(),
            &[RECT_H],
            [0xE700, 0xE701],
        ),
    }];
    let doc = form_doc(vec![control(
        "TextDisplay",
        "T",
        (0, 0, 200, 40),
        vec![
            prop("Template", "B"),
            font(
                "Font",
                &[("Name", "Icons"), ("Height", "-20"), ("Color", "-1")],
                vec![],
            ),
            prop("Alignment", "taLeftJustify"),
        ],
    )]);
    let (f, _) = load(&skin(doc, vec![], res), (200, 40));
    let t = f.text_layout(node(&f, "T")).unwrap().1;
    assert_eq!(t.font_origin, "icons.ttf");
    let ink = t.ink().expect("Ersatzglyphe gezeichnet");
    assert_eq!((t.advance, t.measure), (10, 16));
    assert_eq!((ink.w, ink.h), (8, 6), "{ink:?}");
    assert_eq!(ink.y + ink.h, t.baseline, "{ink:?}");
}

/// BUG-098 (`skin-text.md` §3 v0.24): Textschrift `Sym` (hat `A` und `H`). Ein Zeichen, das
/// keine installierte Schrift hat, zeichnet weiter die Ersatzglyphe von `Sym`. Fehlt nur
/// einzelnen Zeichen die Glyphe, setzt eine Ersatzschrift **nur diese**: in „H★“ bleibt `H` in
/// `Sym` (Rechteck 2…10 × Grundlinie − 14), der Stern folgt nach dem Vorschub von `H` (12) auf
/// derselben Grundlinie; das Textmaß ist die Summe plus k von `Sym`.
#[test]
fn fallback_per_character() {
    let run = |text: &str| {
        let doc = form_doc(vec![control(
            "TextDisplay",
            "T",
            (0, 0, 200, 40),
            vec![
                prop("Template", text),
                font(
                    "Font",
                    &[("Name", "Sym"), ("Height", "-20"), ("Color", "-1")],
                    vec![],
                ),
                prop("Alignment", "taLeftJustify"),
            ],
        )]);
        let (f, _) = load(&skin(doc, vec![], sym_res()), (200, 40));
        f.text_layout(node(&f, "T")).unwrap().1
    };
    let h = run("H");
    assert_eq!(h.font_origin, "sym.ttf");
    assert_eq!((h.advance, h.measure), (12, 18));
    // Ein Zeichen, das keine Schrift hat, zeichnet die Ersatzglyphe von `Sym` (BUG-117:
    // nicht mehr am Beispiel des privaten Bereichs, der gar nicht gezeichnet wird)
    let none = run("\u{0D7F}");
    assert_eq!(none.font_origin, "sym.ttf");
    assert!(none.ink().is_some(), "Ersatzglyphe gezeichnet");
    if !fonts_present(&[DEJAVU]) {
        return;
    }
    let mixed = run("H\u{2605}");
    // Herkunft: erster Abschnitt (`H` in Sym)
    assert_eq!(mixed.font_origin, "sym.ttf");
    assert_eq!(mixed.baseline, h.baseline, "gleiche Grundlinie");
    assert_eq!(mixed.line_top, h.line_top);
    assert!(
        mixed.advance > h.advance + 8,
        "Stern nach H: {}",
        mixed.advance
    );
    assert_eq!(
        mixed.measure - mixed.advance,
        h.measure - h.advance,
        "k einmal"
    );
    let ink = mixed.ink().unwrap();
    let m = &mixed.mask;
    let at = |x: i32, y: i32| m.cov[((y - m.rect.y) * m.rect.w + (x - m.rect.x)) as usize];
    let col = |x: i32| {
        (ink.y..ink.bottom())
            .filter(|&y| at(x, y) > 0.0)
            .collect::<Vec<_>>()
    };
    // `H` aus Sym: linker Rand bei Vorschub 0 + lsb 2, Spalte 5 von Grundlinie − 14 bis zur
    // Grundlinie
    assert_eq!(ink.x, 2, "{ink:?}");
    let h_col = col(5);
    assert_eq!(
        (h_col.first().copied(), h_col.last().copied()),
        (Some(h.baseline - 14), Some(h.baseline - 1)),
        "{ink:?}"
    );
    // Stern gezeichnet: Tinte rechts über das `H` (bis 10) hinaus
    assert!(ink.right() > 14, "{ink:?}");
    // zwischen H und Stern nichts von `Sym`: Spalte 11 frei
    assert!(col(11).is_empty(), "Lücke nach H");
}

/// BUG-098 (D3): Gemischter Text („H★“, Stern aus der Ersatzschrift) wird auch in einen
/// skalierten Puffer (200 %) ganz gezeichnet: `H` aus `Sym` und der Stern in Gerätepixeln.
#[test]
fn fallback_per_character_scaled() {
    if !fonts_present(&[DEJAVU]) {
        return;
    }
    let db = FontDb::from_skin(&skin(form_doc(vec![]), vec![], sym_res()));
    let st = text::TextStyle {
        family: "Sym".into(),
        height: -20,
        color: 0xFFFF_FFFF,
        bold: false,
        italic: false,
        underline: false,
        strikeout: false,
        shadow: None,
        halign: text::HAlign::Left,
        valign: text::VAlign::Top,
        bitmaps: true,
        mono_hinting: false,
        embedded_fonts: true,
        smooth: false,
    };
    let r = Rect::new(0, 0, 60, 30);
    let l = text::layout_text(&db, &st, "H\u{2605}", r, r).unwrap();
    let mut sf = Surface::new_scaled(60, 30, 200).unwrap();
    text::draw_mask(&mut sf, &l.mask, l.color, &r);
    let lit = |x0: i32, x1: i32| {
        (x0..x1).any(|x| (0..60).any(|y| sf.device_pixel(x, y).is_some_and(|p| p[3] > 0)))
    };
    // `H`: logisch 2…10 → Gerät 4…20; Stern ab logisch 12 → Gerät ab 24
    assert!(lit(4, 20), "H fehlt");
    assert!(
        lit(26, 2 * l.advance),
        "Stern fehlt (Vorschub {})",
        l.advance
    );
    assert!(!lit(21, 23), "Lücke nach H");
}

/// BUG-098 (Messa): Die Bewertung „★★★☆☆“ in einer Schrift ohne ★/☆ zeigt keine Kästchen,
/// sondern Sterne aus der Ersatzschrift – über alle Wege, die Text messen und zeichnen
/// (Textmaß, gezeichnete Breite).
#[test]
fn stars_fall_back_to_system_font() {
    if !fonts_present(&[DEJAVU]) {
        return;
    }
    let db = FontDb::from_skin(&skin(form_doc(vec![]), vec![], sym_res()));
    let st = text::TextStyle {
        family: "Sym".into(),
        height: -20,
        color: -1i32 as u32,
        bold: false,
        italic: false,
        underline: false,
        strikeout: false,
        shadow: None,
        halign: text::HAlign::Left,
        valign: text::VAlign::Top,
        bitmaps: true,
        mono_hinting: false,
        embedded_fonts: true,
        smooth: false,
    };
    let l = text::layout_text(
        &db,
        &st,
        "\u{2605}\u{2605}\u{2605}\u{2606}\u{2606}",
        Rect::new(0, 0, 300, 40),
        Rect::new(0, 0, 300, 40),
    )
    .unwrap();
    assert!(l.font_origin.contains("DejaVuSans"), "{}", l.font_origin);
    // fünf Sterne, je deutlich breiter als die Ersatzglyphe (10) und hoch
    assert!(l.advance > 5 * 10, "{}", l.advance);
    let ink = l.ink().unwrap();
    assert!(ink.h > 10 && ink.w > 50, "{ink:?}");
    assert!(text::measure(&db, &st, "\u{2605}").is_some_and(|m| m > 10));
    let one = text::drawn_width(&db, &st, "\u{2605}").unwrap();
    assert!(one > 10, "{one}");
}

/// `skin-list-controls.md` v0.10 §2.4/§2.2: Das SearchEdit findet keine eingebetteten
/// Schriften. `Segoe UI` (hier synthetisch eingebettet) wird über die Ersatzschrift zu
/// Selawik (BUG-120; vorher Liberation Sans mit festen Breiten 83/152/45). Der Hinweistext
/// passt in seine eigene Breite und wird einen Pixel schmaler mit „…“ gekürzt, ganz schmal
/// bis auf „Qui…“. Eine TextDisplay mit derselben Schrift nutzt die eingebettete
/// (synthetisch: ppem 16).
#[test]
fn search_edit_ignores_embedded_fonts() {
    let segoe = [("Name", "Segoe UI"), ("Height", "16"), ("Color", "-1")];
    let run = |w: i32| {
        let doc = form_doc(vec![
            control(
                "SearchEdit",
                "S",
                (0, 0, w, 20),
                vec![font("Font", &segoe, vec![])],
            ),
            control(
                "TextDisplay",
                "T",
                (0, 20, 200, 20),
                vec![prop("Template", "HH"), font("Font", &segoe, vec![])],
            ),
        ]);
        let s = skin(doc, vec![], vec![font_resource("segoeui.ttf", "Segoe UI")]);
        let (f, _) = load(&s, (w.max(200) as u32, 40));
        let (txt, l) = f.text_layout(node(&f, "S")).unwrap();
        let (_, t) = f.text_layout(node(&f, "T")).unwrap();
        (txt, l, t)
    };
    let (txt, l, t) = run(300);
    assert_eq!(txt, "Quick search");
    assert_eq!(l.font_origin, "selawk.ttf", "Ersatz Selawik");
    // eingebettete synthetische Schrift (win 800 + 200 bei upem 1000): ppem 16; `H` vorhanden
    assert_eq!(t.ppem, 16);
    assert_eq!(t.advance, 2 * 10);
    let full = l.measure;
    let (txt, _, _) = run(full);
    assert_eq!(txt, "Quick search", "passt in M = {full}");
    let (txt, l, _) = run(full - 1);
    assert!(txt.ends_with('\u{2026}') && txt != "Quick search", "{txt}");
    assert!(l.measure < full);
    let (txt, l, _) = run(l.measure.min(45));
    assert!(txt.ends_with('\u{2026}'), "{txt}");
    assert!(l.measure <= 45);
}

/// Synthetische Schrift `Stripes` ohne Instruktionen: Glyphe für `A`/`H` aus drei waagerechten
/// Strichen 100…500 breit und 50 Einheiten (1 Pixel) hoch an Bruchteil-Lagen (bei ppem 20:
/// 2,6…3,6, 6,6…7,6 und 10,6…11,6 Pixel über der Grundlinie).
fn stripes_skin(height: &str) -> Skin {
    let doc = form_doc(vec![control(
        "TextDisplay",
        "T",
        (0, 0, 60, 40),
        vec![
            prop("Template", "H"),
            font(
                "Font",
                &[("Name", "Stripes"), ("Height", height), ("Color", "-1")],
                vec![],
            ),
            prop("Alignment", "taLeftJustify"),
        ],
    )]);
    let data = synthetic_ttf_ext(
        "Stripes",
        false,
        (800, 200),
        Vec::new(),
        &[
            [100, 130, 500, 180],
            [100, 330, 500, 380],
            [100, 530, 500, 580],
        ],
    );
    skin(
        doc,
        vec![],
        vec![Resource {
            kind: ResourceKind::Font,
            name: "stripes.ttf".into(),
            data,
        }],
    )
}

/// Deckung je Zeile in der Spalte `x` (absolut), von oben nach unten, nur Zeilen mit Tinte.
fn column_rows(t: &TextLayout, x: i32) -> Vec<(i32, f32)> {
    let r = t.mask.rect;
    (0..r.h)
        .map(|y| (r.y + y, t.mask.cov[(y * r.w + (x - r.x)) as usize]))
        .filter(|&(_, c)| c > 0.0)
        .collect()
}

/// `skin-text.md` v0.19 §6: Schriften ohne Instruktionen werden senkrecht am Pixelraster
/// ausgerichtet und weiter geglättet. Jeder der drei Striche (unausgerichtet je über zwei
/// Zeilen verteilt) liegt danach voll deckend auf genau einer Zeile.
#[test]
fn uninstructed_font_snaps_vertically() {
    let (f, _) = load(&stripes_skin("-20"), (60, 40));
    let (_, t) = f.text_layout(node(&f, "T")).unwrap();
    assert_eq!(t.ppem, 20);
    // Mitte des Strichs: Stift + 300 Einheiten = 6 Pixel
    let rows = column_rows(&t, t.pen + 6);
    assert_eq!(rows.len(), 3, "je Strich eine Zeile: {rows:?}");
    for (y, c) in &rows {
        assert!(*c >= 0.99, "Zeile {y}: {c} ({rows:?})");
    }
    // Abstand der Striche 200 Einheiten = 4 Pixel
    assert_eq!(rows[1].0 - rows[0].0, 4, "{rows:?}");
    assert_eq!(rows[2].0 - rows[1].0, 4, "{rows:?}");
    // waagerecht unverändert: Strich 100…500 → Spalten pen + 2 … pen + 9
    let row = rows[0].0 - t.mask.rect.y;
    let ink: Vec<i32> = (0..t.mask.rect.w)
        .filter(|&x| t.mask.cov[(row * t.mask.rect.w + x) as usize] > 0.0)
        .map(|x| x + t.mask.rect.x - t.pen)
        .collect();
    assert_eq!((ink[0], *ink.last().unwrap()), (2, 9), "{ink:?}");
    // weiter geglättet (keine `gasp`-Tabelle): Teilbedeckung an den senkrechten Kanten
    // möglich, keine Schwelle auf 0/1
    let t2 = {
        let (f, _) = load(&stripes_skin("-21"), (60, 40));
        f.text_layout(node(&f, "T")).unwrap().1
    };
    assert!(graded(&t2), "ppem 21: Graustufen erwartet");
}

/// BUG-117 (`skin-text.md` v0.25): `TextDisplay` mit Symbolschrift, die es nicht gibt
/// (`FluentSystemIcons-Filled`), und einem Zeichen des privaten Bereichs: keine Ersatzschrift,
/// keine Ersatzglyphe – es wird nichts gezeichnet (auch nicht bei `Segoe Fluent Icons` und in
/// der obersten Ebene). Normale Zeichen daneben bleiben.
#[test]
fn private_use_without_font_draws_nothing() {
    for (font_name, text) in [
        ("FluentSystemIcons-Filled", "\u{E700}"),
        ("Segoe Fluent Icons", "\u{F8FF}"),
        ("Segoe Fluent Icons", "\u{10FFFD}"),
    ] {
        let doc = form_doc(vec![control(
            "TextDisplay",
            "T",
            (0, 0, 60, 60),
            vec![
                prop("Template", text),
                font(
                    "Font",
                    &[
                        ("Name", font_name),
                        ("Height", "-48"),
                        ("Color", "-16777216"),
                    ],
                    vec![],
                ),
            ],
        )]);
        let (f, s) = load(&skin(doc, vec![], vec![]), (60, 60));
        assert!(
            f.text_layout(node(&f, "T")).is_none(),
            "{font_name}: kein Text"
        );
        assert!(s.data().iter().all(|&b| b == 0), "{font_name}: keine Pixel");
    }
    if !fonts_present(&[DEJAVU]) {
        return;
    }
    // gemischt: `H` bleibt (in der Rückfallschrift), das Symbol entfällt
    let doc = form_doc(vec![control(
        "TextDisplay",
        "T",
        (0, 0, 200, 40),
        vec![
            prop("Template", "H\u{E700}"),
            font(
                "Font",
                &[("Name", "FluentSystemIcons-Filled"), ("Height", "-20")],
                vec![],
            ),
        ],
    )]);
    let (f, _) = load(&skin(doc, vec![], vec![]), (200, 40));
    let (_, t) = f.text_layout(node(&f, "T")).unwrap();
    let only_h = {
        let doc = form_doc(vec![control(
            "TextDisplay",
            "T",
            (0, 0, 200, 40),
            vec![
                prop("Template", "H"),
                font(
                    "Font",
                    &[("Name", "FluentSystemIcons-Filled"), ("Height", "-20")],
                    vec![],
                ),
            ],
        )]);
        let (f, _) = load(&skin(doc, vec![], vec![]), (200, 40));
        f.text_layout(node(&f, "T")).unwrap().1
    };
    assert_eq!(t.advance, only_h.advance, "Symbol ohne Vorschub");
}

/// BUG-117: Ist die Symbolschrift da (eingebettet, `Icons` mit U+E700), wird das Zeichen in
/// ihr gezeichnet.
#[test]
fn private_use_in_own_font_drawn() {
    let res = vec![Resource {
        kind: ResourceKind::Font,
        name: "icons.ttf".into(),
        data: synthetic_ttf_chars(
            "Icons",
            false,
            (800, 200),
            Vec::new(),
            &[RECT_H],
            [0xE700, 0xE701],
        ),
    }];
    let doc = form_doc(vec![control(
        "TextDisplay",
        "T",
        (0, 0, 200, 40),
        vec![
            prop("Template", "\u{E700}"),
            font(
                "Font",
                &[("Name", "Icons"), ("Height", "-20"), ("Color", "-1")],
                vec![],
            ),
        ],
    )]);
    let (f, _) = load(&skin(doc, vec![], res), (200, 40));
    let t = f.text_layout(node(&f, "T")).unwrap().1;
    assert_eq!(t.font_origin, "icons.ttf");
    let ink = t.ink().expect("Symbol gezeichnet");
    assert_eq!((ink.w, ink.h), (8, 14), "{ink:?}");
}

/// BUG-117 (`skin-text.md` v0.25), berichtigt durch BUG-123 (v0.27): `BlendingModeOpacity`
/// wirkt nur zusammen mit einem `BlendingMode` ≠ `bmNormal` (hier `bmScreen`), dann als
/// Deckkraft des ganzen Elements: schwarze Fläche mit 10 über Weiß → 255 − 10 = 245, 255 voll,
/// 0 unsichtbar. Ohne `BlendingMode` bzw. mit `bmNormal` wird sie ignoriert (M5-Hauptfenster:
/// Fortschrittsleisten mit 0/10 ohne Modus sind sichtbar). Gilt auch für Text.
#[test]
fn blending_mode_opacity() {
    let panel = |name: &str, x: i32, opacity: Option<&str>, mode: Option<&str>| {
        let mut props = vec![nested("Color", vec![prop("Value", "4278190080")])];
        if let Some(o) = opacity {
            props.push(prop("BlendingModeOpacity", o));
        }
        if let Some(m) = mode {
            props.push(prop("BlendingMode", m));
        }
        control("Panel", name, (x, 0, 20, 20), props)
    };
    let white = control(
        "Panel",
        "W",
        (0, 0, 140, 20),
        vec![nested("Color", vec![prop("Value", "4294967295")])],
    );
    let screen = Some("bmScreen");
    let doc = form_doc(vec![
        white,
        panel("P10", 0, Some("10"), screen),
        panel("P255", 20, Some("255"), screen),
        panel("P0", 40, Some("0"), screen),
        panel("Pdef", 60, None, screen),
        // BUG-123: ohne Modus bzw. `bmNormal` ignoriert
        panel("N10", 80, Some("10"), None),
        panel("N0", 100, Some("0"), None),
        panel("Normal0", 120, Some("0"), Some("bmNormal")),
    ]);
    let (_, s) = load(&skin(doc, vec![], vec![]), (140, 20));
    assert_eq!(pixel(&s, 10, 10), [245, 245, 245, 255], "Deckkraft 10");
    assert_eq!(pixel(&s, 30, 10), [0, 0, 0, 255]);
    assert_eq!(pixel(&s, 50, 10), [255, 255, 255, 255], "Deckkraft 0");
    assert_eq!(pixel(&s, 70, 10), [0, 0, 0, 255], "Vorgabe 255");
    assert_eq!(
        pixel(&s, 90, 10),
        [0, 0, 0, 255],
        "ohne Modus: 10 ignoriert"
    );
    assert_eq!(
        pixel(&s, 110, 10),
        [0, 0, 0, 255],
        "ohne Modus: 0 ignoriert"
    );
    assert_eq!(pixel(&s, 130, 10), [0, 0, 0, 255], "bmNormal: ignoriert");
    if !fonts_present(&[DEJAVU]) {
        return;
    }
    // Text mit Deckkraft 10 (`bmScreen`): dunkelster Pixel fast weiß
    let doc = form_doc(vec![
        control(
            "Panel",
            "W",
            (0, 0, 80, 40),
            vec![nested("Color", vec![prop("Value", "4294967295")])],
        ),
        control(
            "TextDisplay",
            "T",
            (0, 0, 80, 40),
            vec![
                prop("Template", "HH"),
                prop("BlendingModeOpacity", "10"),
                prop("BlendingMode", "bmScreen"),
                font(
                    "Font",
                    &[
                        ("Name", "DejaVu Sans"),
                        ("Height", "-32"),
                        ("Color", "-16777216"),
                    ],
                    vec![],
                ),
            ],
        ),
    ]);
    let (_, s) = load(&skin(doc, vec![], vec![]), (80, 40));
    let darkest = s.data().chunks(4).map(|p| p[0]).min().unwrap();
    assert!((244..255).contains(&darkest), "{darkest}");
}
