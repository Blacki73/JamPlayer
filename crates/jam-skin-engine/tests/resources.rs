//! Phase 5, Schritt 2: Ressourcen-Verzeichnis (`docs/spec/skin-resources.md` v0.1, Testfälle 1–6),
//! Sichtbarkeit über Bindings und Farbflächen (`skin-layout.md` v0.3 Testfälle 6–7),
//! Anfangsgröße (§7.3) und Änderungen zur Laufzeit (`skin-resources.md` §7).
//! Alle Daten synthetisch.

use jam_render::Surface;
use jam_skin_engine::{FontStyle, Form, ResourceEntry};
use jam_skin_format::image::{
    write_aclimg32, Draw, DrawFlags, ImageFormat, Layout, Margins, Orientation, Pixels, SkinImage,
    StretchMode,
};
use jam_skin_format::xml::{write_sxml, Element};
use jam_skin_format::{read_skin, write_acs5, Resource, ResourceKind, Skin};

// ------------------------------------------------------------------ Bausteine

fn prop(name: &str, value: &str) -> Element {
    Element::new("property")
        .attr("name", name)
        .attr("value", value)
}

/// Zusammengesetzte Eigenschaft mit Unterwerten.
fn nested(name: &str, subs: Vec<Element>) -> Element {
    let mut p = Element::new("property").attr("name", name);
    p.children = subs;
    p
}

fn properties(list: Vec<Element>) -> Element {
    let mut p = Element::new("properties");
    p.children = list;
    p
}

fn item(class: &str, name: &str, list: Vec<Element>) -> Element {
    Element::new("item")
        .attr("class", class)
        .attr("name", name)
        .child(properties(list))
}

fn with_items(mut el: Element, children: Vec<Element>) -> Element {
    let mut c = Element::new("items");
    c.children = children;
    el.children.push(c);
    el
}

fn with_controls(mut el: Element, children: Vec<Element>) -> Element {
    let mut c = Element::new("controls");
    c.children = children;
    el.children.push(c);
    el
}

fn control(class: &str, name: &str, place: (&str, &str, &str), mut list: Vec<Element>) -> Element {
    list.insert(
        0,
        Element::new("property")
            .attr("name", "PlaceInfo")
            .attr("anchors", place.0)
            .attr("margins", place.1)
            .attr("Size", place.2),
    );
    Element::new("control")
        .attr("class", class)
        .attr("name", name)
        .child(properties(list))
}

/// Verzeichniseintrag.
fn entry(id: &str, class: &str, resource: Element) -> Element {
    Element::new("item")
        .child(prop("ID", id))
        .child(prop("ResourceClassName", class))
        .child(resource)
}

fn color_entry(id: &str, subs: Vec<Element>) -> Element {
    entry(id, "TACLResourceColor", nested("Resource", subs))
}

fn binding(source: &str, pin: &str, target: &str, expr: &str) -> Element {
    Element::new("property").attr("name", "Bindings").child(
        Element::new("link")
            .attr("Source", source)
            .attr("SourcePin", pin)
            .attr("TargetPin", target)
            .attr("Expression", expr),
    )
}

#[derive(Default)]
struct SchemaSpec {
    resources: Vec<Element>,
    providers: Vec<Element>,
    form_props: Vec<Element>,
}

fn schema(spec: SchemaSpec) -> Element {
    let mut res = Element::new("resources");
    res.children = spec.resources;
    let mut provs = Element::new("providers");
    provs.children = spec.providers;
    Element::new("skin")
        .attr("target", "450")
        .child(Element::new("properties").child(res))
        .child(
            Element::new("forms").child(
                Element::new("form")
                    .attr("name", "Main")
                    .child(properties(spec.form_props)),
            ),
        )
        .child(provs)
}

fn skin(root: Element, spec: SchemaSpec, extra: Vec<Resource>) -> Skin {
    let mut s = Skin::new(None);
    s.resources.push(Resource {
        kind: ResourceKind::Layout,
        name: "Schema".into(),
        data: write_sxml(&schema(spec)).unwrap(),
    });
    s.resources.push(Resource {
        kind: ResourceKind::Layout,
        name: "Main".into(),
        data: write_sxml(&with_items(Element::new("layout"), vec![root])).unwrap(),
    });
    s.resources.extend(extra);
    s
}

/// Bild (BGRA, deckend) aus einer Pixelliste nebeneinander, ein Einzelbild.
fn image_row(px: &[[u8; 3]]) -> Vec<u8> {
    let mut data = Vec::new();
    for &[r, g, b] in px {
        data.extend_from_slice(&[b, g, r, 255]);
    }
    let img = SkinImage {
        source: ImageFormat::Aclimg32,
        version: 1,
        pixels: Some(Pixels {
            format: Pixels::detect_format(&data),
            width: px.len() as u32,
            height: 1,
            data,
            compressed: true,
        }),
        layout: Some(Layout {
            orientation: Orientation::Horizontal,
            frame_count: 1,
            margins: Margins::default(),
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
    write_aclimg32(&img).unwrap()
}

fn index(f: &Form, name: &str) -> usize {
    f.nodes()
        .iter()
        .position(|n| n.name.as_deref() == Some(name))
        .unwrap_or_else(|| panic!("{name}"))
}

fn render(f: &mut Form) -> Surface {
    let size = f.min_size();
    f.layout(size);
    let mut s = Surface::new(size.0, size.1).unwrap();
    f.render(&mut s);
    s
}

/// Über ACS5 schreiben und wieder lesen (prüft auch die Binärform der Dokumente).
fn via_acs5(s: &Skin) -> Skin {
    let file = write_acs5(s, &[7u8; 16]).unwrap().data;
    read_skin(&file).unwrap().skin
}

const BLUE: u32 = 0xFF00_00FF;
const BLUE_BGRA: [u8; 4] = [255, 0, 0, 255];
const HALF_BLUE_BGRA: [u8; 4] = [128, 0, 0, 128];

/// Je Kind ein `laLeft`-Streifen 10×10 mit dieser Farbe.
fn color_strips(colors: Vec<(&str, Element)>) -> Element {
    let n = colors.len() as i32;
    let kids = colors
        .into_iter()
        .map(|(name, c)| {
            item(
                "LayoutContainer",
                name,
                vec![prop("Alignment", "laLeft"), prop("SizeMinimal", "10,10"), c],
            )
        })
        .collect();
    with_items(
        item(
            "LayoutContainer",
            "Root",
            vec![prop("SizeMinimal", &format!("{},10", 10 * n))],
        ),
        kids,
    )
}

fn color_id(id: &str) -> Element {
    nested("Color", vec![prop("ID", id)])
}

// ------------------------------------------------------------------ skin-resources.md

/// Testfall 1: Vererbung mit Opacity, Groß-/Kleinschreibung der IDs.
#[test]
fn case1_inheritance_and_opacity() {
    let spec = SchemaSpec {
        resources: vec![
            color_entry("A", vec![prop("Value", "4278190335")]),
            color_entry("B", vec![prop("ID", "A"), prop("Opacity", "128")]),
            color_entry("C", vec![prop("ID", "B")]),
        ],
        ..Default::default()
    };
    let root = color_strips(vec![
        ("OA", color_id("A")),
        ("OB", color_id("B")),
        ("OC", color_id("C")),
        ("Oa", color_id("a")),
    ]);
    let sk = via_acs5(&skin(root, spec, vec![]));
    let mut f = Form::load(&sk, "Main").unwrap();
    assert_eq!(f.resources().len(), 3);
    assert_eq!(f.resources().color("A"), Some(BLUE));
    assert_eq!(f.resources().color("B"), Some(0x8000_00FF));
    assert_eq!(f.resources().color("C"), Some(0x8000_00FF));
    assert_eq!(f.resources().color("a"), None);
    let s = render(&mut f);
    assert_eq!(s.pixel(5, 5), Some(BLUE_BGRA));
    assert_eq!(s.pixel(15, 5), Some(HALF_BLUE_BGRA));
    assert_eq!(s.pixel(25, 5), Some(HALF_BLUE_BGRA));
    assert_eq!(
        s.pixel(35, 5),
        Some([0; 4]),
        "falsche Schreibung zeichnet nichts"
    );
}

/// Testfall 2: Elementfarbe im Attribut ist vorzeichenbehaftet.
#[test]
fn case2_attribute_signed() {
    let root = color_strips(vec![
        ("Neg", prop("Color", "-16776961")),
        ("Big", prop("Color", "4278190335")),
    ]);
    let mut f = Form::load(&skin(root, SchemaSpec::default(), vec![]), "Main").unwrap();
    assert!(
        f.warnings()
            .iter()
            .any(|w| w.contains("Big") && w.contains("2³¹")),
        "{:?}",
        f.warnings()
    );
    assert_eq!(f.color_of(index(&f, "Neg")), Some(BLUE));
    assert_eq!(f.color_of(index(&f, "Big")), None);
    let s = render(&mut f);
    assert_eq!(s.pixel(5, 5), Some(BLUE_BGRA));
    assert_eq!(s.pixel(15, 5), Some([0; 4]));
}

/// Testfall 3: Alpha 0, Opacity 0 und Opacity 128 auf halbtransparenter Farbe.
#[test]
fn case3_alpha_and_opacity() {
    let spec = SchemaSpec {
        resources: vec![
            color_entry("Neg", vec![prop("Value", "-16776961")]),
            // Opacity-Element nur mit AllowColoration: keine Deckkraft (§3.1)
            color_entry(
                "Col",
                vec![
                    prop("Value", "4278190335"),
                    Element::new("property")
                        .attr("name", "Opacity")
                        .attr("AllowColoration", "1"),
                ],
            ),
        ],
        ..Default::default()
    };
    let root = color_strips(vec![
        ("V255", nested("Color", vec![prop("Value", "255")])),
        (
            "Op0",
            nested(
                "Color",
                vec![prop("Value", "4278190335"), prop("Opacity", "0")],
            ),
        ),
        (
            "Op128",
            nested(
                "Color",
                vec![prop("Value", "2147483903"), prop("Opacity", "128")],
            ),
        ),
        (
            "Op255",
            nested("Color", vec![prop("ID", "A"), prop("Opacity", "255")]),
        ),
        // Opacity am Element wirkt auf die aufgelöste Farbe
        (
            "IdOp",
            nested("Color", vec![prop("ID", "Col"), prop("Opacity", "128")]),
        ),
    ]);
    let mut f = Form::load(&skin(root, spec, vec![]), "Main").unwrap();
    // negativer Value im Verzeichnis: Warnung, modulo 2³²
    assert!(
        f.warnings().iter().any(|w| w.contains("Neg")),
        "{:?}",
        f.warnings()
    );
    assert_eq!(f.resources().color("Neg"), Some(BLUE));
    assert_eq!(f.resources().color("Col"), Some(BLUE));
    assert_eq!(f.color_of(index(&f, "V255")), Some(255));
    assert_eq!(f.color_of(index(&f, "Op0")), Some(0x0000_00FF));
    assert_eq!(
        f.color_of(index(&f, "Op128")),
        Some(0x4000_00FF),
        "Alpha 64"
    );
    assert_eq!(f.color_of(index(&f, "Op255")), None, "unbekannte ID");
    assert_eq!(f.color_of(index(&f, "IdOp")), Some(0x8000_00FF));
    let s = render(&mut f);
    assert_eq!(s.pixel(5, 5), Some([0; 4]), "Value 255 ist durchsichtig");
    assert_eq!(s.pixel(15, 5), Some([0; 4]), "Opacity 0");
    assert_eq!(s.pixel(25, 5), Some([64, 0, 0, 64]), "Alpha 64");
    assert_eq!(s.pixel(45, 5), Some(HALF_BLUE_BGRA));
}

fn close(got: [u8; 4], want: [u8; 3], what: &str) {
    let rgb = [got[2], got[1], got[0]];
    for k in 0..3 {
        assert!(
            (i32::from(rgb[k]) - i32::from(want[k])).abs() <= 1,
            "{what}: {rgb:?} statt {want:?} (±1)"
        );
    }
    assert_eq!(got[3], 255, "{what}: Alpha bleibt");
}

/// Testfall 4: Einfärben in Modus 0, 1, 2 (Messpunkte §4.3, ±1).
#[test]
fn case4_tinting() {
    let src: [[u8; 3]; 4] = [
        [255, 182, 119],
        [127, 73, 25],
        [128, 128, 128],
        [16, 16, 16],
    ];
    let tex_entry = |id: &str, link: Option<&str>, value: Option<&str>, attrs: &[(&str, &str)]| {
        let mut r = Element::new("property").attr("name", "Resource");
        if let Some(v) = value {
            r = r.attr("value", v);
        }
        if let Some(l) = link {
            r = r.attr("link", l);
        }
        for (k, v) in attrs {
            r = r.attr(*k, *v);
        }
        entry(id, "TASETexture", r)
    };
    let spec = SchemaSpec {
        resources: vec![
            color_entry("Blue", vec![prop("Value", "4278190335")]),
            color_entry("HalfBlue", vec![prop("Value", "2147483903")]),
            color_entry("S50", vec![prop("Value", "4282400959")]), // 0xFF4040BF
            color_entry("Black50", vec![prop("Value", "2147483648")]), // 0x80000000
            tex_entry("T.Base", None, Some("Pix"), &[]),
            // Kette: Zusatzattribute im Eintrag, Bild über weiteren Eintrag
            tex_entry(
                "T.M1",
                Some("T.Base"),
                None,
                &[("ColorMode", "1"), ("ColorID", "Blue")],
            ),
            // Selbstverweis mit eigenem Bild
            tex_entry("T.Self", Some("T.Self"), Some("Pix"), &[]),
        ],
        ..Default::default()
    };
    let tex = |name: &str, el: Element| item("LayoutTexture", name, vec![el]);
    let texture = |value: Option<&str>, link: Option<&str>, attrs: &[(&str, &str)]| {
        let mut p = Element::new("property").attr("name", "Texture");
        if let Some(v) = value {
            p = p.attr("value", v);
        }
        if let Some(l) = link {
            p = p.attr("link", l);
        }
        for (k, v) in attrs {
            p = p.attr(*k, *v);
        }
        p
    };
    let rows = vec![
        tex("M0", texture(Some("Pix"), None, &[("ColorID", "Blue")])),
        tex("M1", texture(None, Some("T.M1"), &[])),
        tex(
            "M2",
            texture(
                Some("Pix"),
                None,
                &[("ColorMode", "2"), ("ColorID", "Blue")],
            ),
        ),
        tex(
            "M0Half",
            texture(
                Some("Pix"),
                None,
                &[("ColorMode", "0"), ("ColorID", "HalfBlue")],
            ),
        ),
        tex(
            "M1Half",
            texture(
                Some("Pix"),
                None,
                &[("ColorMode", "1"), ("ColorID", "HalfBlue")],
            ),
        ),
        tex(
            "M1S",
            texture(Some("Pix"), None, &[("ColorMode", "1"), ("ColorID", "S50")]),
        ),
        tex(
            "M2S",
            texture(Some("Pix"), None, &[("ColorMode", "2"), ("ColorID", "S50")]),
        ),
        tex(
            "Black",
            texture(
                Some("Pix"),
                None,
                &[("ColorMode", "0"), ("ColorID", "Black50")],
            ),
        ),
        // Zusatzattribute am Element überschreiben die des Eintrags (§4.1)
        tex("Over", texture(None, Some("T.M1"), &[("ColorMode", "2")])),
        tex(
            "NoColor",
            texture(
                Some("Pix"),
                None,
                &[("ColorMode", "1"), ("ColorID", "Fehlt")],
            ),
        ),
        tex(
            "BadMode",
            texture(
                Some("Pix"),
                None,
                &[("ColorMode", "3"), ("ColorID", "Blue")],
            ),
        ),
        tex("Self", texture(None, Some("T.Self"), &[])),
        tex("WrongCase", texture(None, Some("t.base"), &[])),
    ];
    let n = rows.len();
    let root = with_items(
        item(
            "LayoutContainer",
            "Root",
            vec![prop("SizeMinimal", &format!("4,{n}"))],
        ),
        rows,
    );
    let pix = Resource {
        kind: ResourceKind::Image,
        name: "Pix".into(),
        data: image_row(&src),
    };
    let sk = via_acs5(&skin(root, spec, vec![pix]));
    let mut f = Form::load(&sk, "Main").unwrap();
    let s = render(&mut f);
    let row = |name: &str| f.find(name).unwrap().rect.y;
    let check = |name: &str, want: [[u8; 3]; 4]| {
        let y = row(name);
        for (x, w) in want.iter().enumerate() {
            close(s.pixel(x as i32, y).unwrap(), *w, &format!("{name}[{x}]"));
        }
    };
    let blue = [0, 0, 255];
    check("M0", [blue; 4]);
    check(
        "M1",
        [
            [119, 119, 255],
            [26, 26, 126],
            [128, 128, 128],
            [16, 16, 16],
        ],
    );
    check(
        "M2",
        [[119, 119, 255], [0, 0, 152], [1, 1, 255], [0, 0, 32]],
    );
    check(
        "M0Half",
        [[127, 91, 187], [63, 36, 140], [64, 64, 191], [8, 8, 135]],
    );
    check(
        "M1Half",
        [
            [119, 119, 255],
            [26, 26, 126],
            [128, 128, 128],
            [16, 16, 16],
        ],
    );
    check(
        "M1S",
        [
            [153, 153, 221],
            [51, 51, 101],
            [128, 128, 128],
            [16, 16, 16],
        ],
    );
    check(
        "M2S",
        [[153, 153, 221], [38, 38, 114], [65, 65, 191], [8, 8, 24]],
    );
    check(
        "Black",
        [[127, 91, 59], [63, 36, 12], [64, 64, 64], [8, 8, 8]],
    );
    check(
        "Over",
        [[119, 119, 255], [0, 0, 152], [1, 1, 255], [0, 0, 32]],
    );
    check("NoColor", src);
    check("BadMode", src);
    check("Self", src);
    // unbekannte Textur-ID (falsche Schreibung): kein Bild
    assert_eq!(s.pixel(0, row("WrongCase")), Some([0; 4]));
}

/// Testfall 5: Selbstverweise und Zyklen ohne Endlosschleife.
#[test]
fn case5_self_reference() {
    let spec = SchemaSpec {
        resources: vec![
            color_entry("X", vec![prop("ID", "X"), prop("Value", "4278190335")]),
            color_entry("P", vec![prop("ID", "Q")]),
            color_entry("Q", vec![prop("ID", "P"), prop("Value", "4294901760")]),
            entry(
                "F",
                "TASEFont",
                nested("Resource", vec![prop("ID", "F"), prop("Height", "11")]),
            ),
        ],
        ..Default::default()
    };
    let root = color_strips(vec![("OX", color_id("X")), ("OP", color_id("P"))]);
    let f = Form::load(&skin(root, spec, vec![]), "Main").unwrap();
    assert_eq!(f.resources().color("X"), Some(BLUE));
    // P → Q → (P ignoriert) → eigener Wert von Q
    assert_eq!(f.resources().color("P"), Some(0xFFFF_0000));
    assert_eq!(f.resources().color("Q"), Some(0xFFFF_0000));
    assert_eq!(f.resources().font("F").unwrap().height, Some(11));
}

/// Testfall 6: Schriftvererbung und Überschreiben am Element.
#[test]
fn case6_fonts() {
    let spec = SchemaSpec {
        resources: vec![
            color_entry("Red", vec![prop("Value", "4294901760")]),
            entry(
                "F1",
                "TACLResourceFont",
                nested(
                    "Resource",
                    vec![
                        prop("Name", "Segoe UI"),
                        prop("Height", "13"),
                        prop("Color", "4294967295"),
                        prop("Quality", "fqClearType"),
                        nested(
                            "Shadow",
                            vec![prop("Blur", "2"), prop("Color", "4278190080")],
                        ),
                    ],
                ),
            ),
            entry(
                "F2",
                "TASEFont",
                nested("Resource", vec![prop("ID", "F1"), prop("Height", "16")]),
            ),
        ],
        ..Default::default()
    };
    let font = |subs: Vec<Element>| nested("Font", subs);
    let root = with_controls(
        item(
            "LayoutContainer",
            "Root",
            vec![prop("SizeMinimal", "10,10")],
        ),
        vec![
            control(
                "Label",
                "L",
                ("1,1,0,0", "0,0,0,0", "5,5"),
                vec![font(vec![prop("ID", "F2"), prop("Style", "fsBold")])],
            ),
            control(
                "Label",
                "L2",
                ("1,1,0,0", "0,0,0,0", "5,5"),
                vec![font(vec![
                    prop("ID", "F2"),
                    prop("Color", "4278190335"),
                    prop("ColorID", "Red"),
                    prop("Style", ""),
                    prop("Height", "-12"),
                ])],
            ),
        ],
    );
    let f = Form::load(&skin(root, spec, vec![]), "Main").unwrap();
    let fs = f.font_of(index(&f, "L"), "Font").unwrap();
    assert_eq!(fs.name.as_deref(), Some("Segoe UI"));
    assert_eq!(fs.height, Some(16));
    assert_eq!(fs.color, Some(0xFFFF_FFFF));
    assert_eq!(
        fs.style,
        Some(FontStyle {
            bold: true,
            ..FontStyle::default()
        })
    );
    assert_eq!(fs.quality.as_deref(), Some("fqClearType"));
    assert_eq!(fs.shadow.blur, Some(2));
    assert_eq!(fs.shadow.color, Some(0xFF00_0000));
    // ColorID vor Color derselben Stufe; leerer Stil; negative Höhe roh
    let fs2 = f.font_of(index(&f, "L2"), "Font").unwrap();
    assert_eq!(fs2.color, Some(0xFFFF_0000));
    assert_eq!(fs2.style, Some(FontStyle::default()));
    assert_eq!(fs2.height, Some(-12));
    assert_eq!(fs2.name.as_deref(), Some("Segoe UI"));
}

/// §7: Änderungen am Verzeichnis wirken ohne Neuladen des Formulars.
#[test]
fn runtime_resource_change() {
    let spec = SchemaSpec {
        resources: vec![color_entry("A", vec![prop("Value", "4278190335")])],
        ..Default::default()
    };
    let root = color_strips(vec![("OA", color_id("A"))]);
    let sk = skin(root, spec, vec![]);
    let mut f = Form::load(&sk, "Main").unwrap();
    assert_eq!(render(&mut f).pixel(5, 5), Some(BLUE_BGRA));
    let g = f.resources().generation();
    f.update_resources(&sk, |r| {
        r.set(ResourceEntry {
            id: "A".into(),
            class_name: "TACLResourceColor".into(),
            resource: nested("Resource", vec![prop("Value", "4294901760")]),
        });
        r.set(ResourceEntry {
            id: "B".into(),
            class_name: "TACLResourceColor".into(),
            resource: nested("Resource", vec![prop("ID", "A")]),
        });
    });
    assert_eq!(f.resources().generation(), g + 1, "eine Änderung je Block");
    assert_eq!(render(&mut f).pixel(5, 5), Some([0, 0, 255, 255]));
    assert_eq!(f.resources().color("B"), Some(0xFFFF_0000));
    f.update_resources(&sk, |r| {
        r.remove("A");
    });
    assert_eq!(render(&mut f).pixel(5, 5), Some([0; 4]));
}

// ------------------------------------------------------------------ skin-layout.md

fn counter(name: &str, module: &str, default: Option<&str>) -> Element {
    let mut list = vec![prop("Module", module)];
    if let Some(d) = default {
        list.push(prop("PositionDefault", d));
    }
    Element::new("provider")
        .attr("name", name)
        .attr("class", "LogicalOperatorCounter")
        .child(properties(list))
}

/// Layout-Testfall 6: Sichtbarkeit über Binding auf einen Zähler mit Anfangswert.
#[test]
fn layout_case6_visibility_binding() {
    let spec = SchemaSpec {
        providers: vec![counter("Z", "3", None)],
        ..Default::default()
    };
    let bottom = |name: &str, min: &str, expr: &str, color: &str| {
        item(
            "LayoutContainer",
            name,
            vec![
                prop("Alignment", "laBottom"),
                prop("SizeMinimal", min),
                prop("Color", color),
                binding("Z", "Position", "Visibility", expr),
            ],
        )
    };
    let root = with_items(
        item("LayoutContainer", "Root", vec![]),
        vec![
            bottom("K0", "100,10", "Value=0", "-65536"),
            bottom("K1", "300,10", "Value=1", "-16711936"),
            bottom("K2", "500,10", "Value=2", "-16776961"),
        ],
    );
    let sk = via_acs5(&skin(root, spec, vec![]));
    let mut f = Form::load(&sk, "Main").unwrap();
    assert!(f.warnings().is_empty(), "{:?}", f.warnings());
    let vis: Vec<bool> = ["K0", "K1", "K2"]
        .iter()
        .map(|n| f.find(n).unwrap().visible)
        .collect();
    assert_eq!(vis, [true, false, false]);
    assert_eq!(f.min_size(), (100, 10));
    let s = render(&mut f);
    for x in [0, 50, 99] {
        assert_eq!(s.pixel(x, 5), Some([0, 0, 255, 255]), "nur K0 (rot)");
    }
    // Zähler weiterschalten: jetzt K1
    f.update_providers(|p| assert!(p.signal("z")));
    assert_eq!(f.min_size(), (300, 10));
    assert_eq!(render(&mut f).pixel(150, 5), Some([0, 255, 0, 255]));
    // nach dem letzten Zustand wieder 0
    f.update_providers(|p| {
        p.signal("Z");
        p.signal("Z");
    });
    assert_eq!(f.min_size(), (100, 10));
}

/// Anfangswert `PositionDefault`, nicht angebotene Quellen und fehlerhafte Ausdrücke.
#[test]
fn visibility_sources() {
    let spec = SchemaSpec {
        providers: vec![counter("Z", "4", Some("2"))],
        ..Default::default()
    };
    let top = |name: &str, extra: Vec<Element>| {
        let mut list = vec![prop("SizeMinimal", "10,10")];
        list.extend(extra);
        item("LayoutContainer", name, list)
    };
    let root = with_items(
        item("LayoutContainer", "Root", vec![]),
        vec![
            top(
                "Two",
                vec![binding("Z", "Position", "Visibility", "Value = 2")],
            ),
            top(
                "NotTwo",
                vec![binding("Z", "Position", "Visibility", "Value <> 2")],
            ),
            // ohne Ausdruck: Position 2 ≠ 0 → sichtbar
            top("Raw", vec![binding("Z", "Position", "Visibility", "")]),
            // nicht angebotene Quelle: sichtbar (Übergangslösung §7.2), auch wenn Visible=False
            top(
                "Unknown",
                vec![binding("prvSleepTime", "Time", "Visibility", "Value=1")],
            ),
            // fehlerhafter Ausdruck: Verknüpfung ohne Ausdruck (Wert 2 → sichtbar)
            top(
                "Broken",
                vec![binding("Z", "Position", "Visibility", "Value +")],
            ),
            // Binding auf anderen Pin ändert die Sichtbarkeit nicht
            top(
                "Hidden",
                vec![
                    prop("Visible", "False"),
                    binding("Z", "Position", "State", "Value"),
                ],
            ),
        ],
    );
    let f = Form::load(&skin(root, spec, vec![]), "Main").unwrap();
    let vis = |n: &str| f.find(n).unwrap().visible;
    assert!(vis("Two"));
    assert!(!vis("NotTwo"));
    assert!(vis("Raw"));
    assert!(vis("Unknown"));
    assert!(vis("Broken"));
    assert!(!vis("Hidden"));
    let w = f.warnings();
    assert!(w.iter().any(|w| w.contains("prvSleepTime.Time")), "{w:?}");
    assert!(w.iter().any(|w| w.contains("Value +")), "{w:?}");
    assert_eq!(f.min_size(), (10, 40));
}

/// Layout-Testfall 7: Panel zeichnet Color als Fläche; Attribut ≥ 2³¹ zeichnet nichts.
#[test]
fn layout_case7_panel_color() {
    let root = with_controls(
        with_items(
            item(
                "LayoutContainer",
                "Root",
                vec![prop("SizeMinimal", "20,10")],
            ),
            vec![item(
                "LayoutContainer",
                "Bg",
                vec![
                    prop("Alignment", "laRight"),
                    prop("SizeMinimal", "10,10"),
                    prop("Color", "4278190335"),
                ],
            )],
        ),
        vec![control(
            "Panel",
            "P",
            ("1,1,0,0", "0,0,0,0", "10,10"),
            vec![nested("Color", vec![prop("Value", "4294901760")])],
        )],
    );
    let mut f = Form::load(&skin(root, SchemaSpec::default(), vec![]), "Main").unwrap();
    let s = render(&mut f);
    assert_eq!(s.pixel(5, 5), Some([0, 0, 255, 255]), "rote Fläche");
    assert_eq!(s.pixel(15, 5), Some([0; 4]), "keine Fläche");
}

/// §7.3: Anfangsgröße aus `InitialSize`, begrenzt auf Mindest- und Höchstgröße.
#[test]
fn initial_size() {
    let make = |form_props: Vec<Element>, root_props: Vec<Element>| {
        let spec = SchemaSpec {
            form_props,
            ..Default::default()
        };
        let sk = skin(item("LayoutContainer", "Root", root_props), spec, vec![]);
        Form::load(&sk, "Main").unwrap()
    };
    let f = make(
        vec![prop("InitialSize", "920,640")],
        vec![prop("SizeMinimal", "100,100"), prop("SizeMaximal", "369,0")],
    );
    assert_eq!(f.max_size(), (Some(369), None));
    assert_eq!(f.initial_size(), (369, 640));
    // kleiner als die Mindestgröße
    let f = make(
        vec![prop("InitialSize", "50,500")],
        vec![prop("SizeMinimal", "100,100")],
    );
    assert_eq!(f.initial_size(), (100, 500));
    // ohne InitialSize: Mindestgröße
    let f = make(vec![], vec![prop("SizeMinimal", "100,100")]);
    assert_eq!(f.initial_size(), (100, 100));
    // feste Höhe eines laClient-Objekts begrenzt die Formularhöhe (§7.11)
    let f = make(
        vec![prop("InitialSize", "300,300")],
        vec![
            prop("Alignment", "laClient"),
            prop("SizeMinimal", "100,100"),
            prop("AllowResizeByHeight", "False"),
        ],
    );
    assert_eq!(f.initial_size(), (300, 100));
    // laTop-Objekt: begrenzt nur die Breite, die Höhe bleibt frei (§7.11)
    let f = make(
        vec![prop("InitialSize", "300,300")],
        vec![
            prop("SizeMinimal", "100,100"),
            prop("AllowResizeByHeight", "False"),
        ],
    );
    assert_eq!(f.initial_size(), (300, 300));
}

/// Testfall 7 (v0.2): Wie 6, `F1` und `F2` der Klasse `TACLResourceFont`. Element mit `ID` `F2`
/// und `Color` Grün: Verweis samt Kette ignoriert → Liberation Sans ppem 11, Grün, nicht fett.
/// Ohne `Color`: Schwarz. Ketten zwischen Einträgen (`TASEFont` → `TACLResourceFont`) wirken.
#[test]
fn case7_element_ref_to_acl_font_ignored() {
    let green = 0xFF00_FF00u32;
    let spec = SchemaSpec {
        resources: vec![
            entry(
                "F1",
                "TACLResourceFont",
                nested(
                    "Resource",
                    vec![
                        prop("Name", "Segoe UI"),
                        prop("Height", "13"),
                        prop("Color", "4294967295"),
                        prop("Style", "fsBold"),
                    ],
                ),
            ),
            entry(
                "F2",
                "TACLResourceFont",
                nested("Resource", vec![prop("ID", "F1"), prop("Height", "16")]),
            ),
            entry("F3", "TASEFont", nested("Resource", vec![prop("ID", "F2")])),
        ],
        ..Default::default()
    };
    let font = |subs: Vec<Element>| nested("Font", subs);
    let label = |name: &str, subs: Vec<Element>| {
        control(
            "TextDisplay",
            name,
            ("1,1,0,0", "0,0,0,0", "200,20"),
            vec![prop("Template", "HHxgp"), font(subs)],
        )
    };
    let root = with_controls(
        item(
            "LayoutContainer",
            "Root",
            vec![prop("SizeMinimal", "200,60")],
        ),
        vec![
            label(
                "G",
                vec![prop("ID", "F2"), prop("Color", &green.to_string())],
            ),
            label("K", vec![prop("ID", "F2")]),
            label("C", vec![prop("ID", "F3")]),
        ],
    );
    let mut f = Form::load(&skin(root, spec, vec![]), "Main").unwrap();
    f.layout((200, 60));
    let g = f.font_of(index(&f, "G"), "Font").unwrap();
    assert_eq!(g.name, None);
    assert_eq!(g.height, None);
    assert_eq!(g.style, None);
    assert_eq!(g.color, Some(green));
    let k = f.font_of(index(&f, "K"), "Font").unwrap();
    assert_eq!((k.name.clone(), k.height, k.color), (None, None, None));
    // Kette TASEFont → TACLResourceFont → TACLResourceFont bleibt wie bisher
    let c = f.font_of(index(&f, "C"), "Font").unwrap();
    assert_eq!(c.name.as_deref(), Some("Segoe UI"));
    assert_eq!(c.height, Some(16));
    // gesetzt: Liberation Sans ppem 11, Grün bzw. Schwarz (soweit installiert)
    let lib = "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf";
    if std::path::Path::new(lib).exists() {
        let (_, l) = f.text_layout(index(&f, "G")).unwrap();
        assert!(
            l.font_origin.contains("LiberationSans-Regular"),
            "{}",
            l.font_origin
        );
        assert_eq!((l.ppem, l.color), (11, green));
        let (_, l) = f.text_layout(index(&f, "K")).unwrap();
        assert_eq!((l.ppem, l.color), (11, 0xFF00_0000));
    }
}

/// §5 v0.3: In Listen wirkt der Verweis auf `TACLResourceFont` normal (Bliss: `ColumnHeaderFont`
/// → Farbe 0xFF232323 → Spaltenköpfe in (35, 35, 35)); außerhalb (TextDisplay) nicht.
#[test]
fn acl_font_applies_in_lists_only() {
    let lib = "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf";
    if !std::path::Path::new(lib).exists() {
        eprintln!("übersprungen: {lib} fehlt");
        return;
    }
    let spec = SchemaSpec {
        resources: vec![entry(
            "Skin.Fonts.Column",
            "TACLResourceFont",
            nested("Resource", vec![prop("Color", &0xFF23_2323u32.to_string())]),
        )],
        ..Default::default()
    };
    let font_ref = || nested("ColumnHeaderFont", vec![prop("ID", "Skin.Fonts.Column")]);
    let table = control(
        "",
        "L",
        ("1,1,0,0", "0,0,0,0", "300,60"),
        vec![prop("Borders", ""), nested("Style", vec![font_ref()])],
    )
    .attr("link", "MLTable");
    let display = control(
        "TextDisplay",
        "D",
        ("1,1,0,0", "0,60,0,0", "300,20"),
        vec![
            prop("Template", "HH"),
            nested("Font", vec![prop("ID", "Skin.Fonts.Column")]),
        ],
    );
    let root = with_controls(
        item(
            "LayoutContainer",
            "Root",
            vec![prop("SizeMinimal", "300,80")],
        ),
        vec![table, display],
    );
    let mut f = Form::load(&skin(root, spec, vec![]), "Main").unwrap();
    f.layout((300, 80));
    let texts = f.texts();
    let head = texts.iter().find(|t| t.text == "#").expect("Spaltenkopf #");
    assert_eq!(head.layout.color, 0xFF23_2323);
    let d = texts.iter().find(|t| t.text == "HH").unwrap();
    assert_eq!(d.layout.color, 0xFF00_0000);
}

/// BUG-035 (kein Fehler, Abgleich des Koordinators): Mindest- und Höchstbreite gleich (wie das
/// Pandemic-Hauptfenster, 369) → die Breite bleibt fest, nur die Höhe folgt (50×50 → 369×476,
/// 600×700 → 369×700).
#[test]
fn fixed_width_from_form_limits() {
    let spec = SchemaSpec::default();
    let root = item(
        "LayoutContainer",
        "Root",
        vec![prop("SizeMinimal", "369,476"), prop("SizeMaximal", "369,0")],
    );
    let f = Form::load(&skin(root, spec, vec![]), "Main").unwrap();
    assert_eq!(f.min_size(), (369, 476));
    assert_eq!(f.max_size(), (Some(369), None));
    // Begrenzung wie das Fenster (`jam_render::window::clamp_size`)
    let clamp = |(w, h): (u32, u32)| {
        let (min, max) = (f.min_size(), f.max_size());
        let w = w.max(min.0).min(max.0.unwrap_or(u32::MAX));
        let h = h.max(min.1).min(max.1.unwrap_or(u32::MAX));
        (w, h)
    };
    assert_eq!(clamp((50, 50)), (369, 476));
    assert_eq!(clamp((600, 700)), (369, 700));
}
